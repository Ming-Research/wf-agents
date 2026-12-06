//! A work's entries, table by table: each list and each map of a [`Work`] is a table, read back in the order the
//! list or the map has.

use std::collections::{BTreeMap, BTreeSet};

use decide::{
    Abandoned, Answered, BlockId, CallsLine, CellId, Cleared, Done, Finished, Follow, FollowCause, HaltId, Halted,
    Heard, Held, Hurried, LetGo, MergeSent, MergeSettled, OutsideMerge, Pause, PutIn, Questioned, Reach, ReadMark,
    Returned, Round, RunId, Seq, Started, Write, Written, holds_nothing,
};
use rusqlite::types::ToSql;
use rusqlite::{Connection, OptionalExtension, Row, params, params_from_iter};
use serde::Serialize;
use serde::de::DeserializeOwned;
use work::timed::{Base, Job, Picked, Reading, Short, ShortHow, ShortOfTime, Source, Step, Test};
use work::{
    Acted, Ask, BeganOn, Filled, ForkBegan, Forked, Halt, KeptTime, LaunchId, LeftBehind, MadeAgain, Measured,
    Measures, Merged, Moment, Observed, OnFlow, Pinged, Pulled, Ran, RanOn, Remark, SaidSession, Session, Spent,
    Talked, Time, Timed, Took, Work,
};

use crate::{Divergence, Entry, Fault, WorkNumber, cached, execute};

/// The columns of a table that hold what a [`Took`] holds, in the order [`took_at`] reads them and [`took_params`] gives
/// them: every table that keeps what a call took has these, so that a kind of token is added to them in one place.
macro_rules! took_columns {
    () => {
        "usd_micros, uncached_tokens, cache_written_tokens, cached_tokens, output_tokens, unpriced"
    };
}

/// Everything kept of the work.
pub(crate) fn load(db: &Connection, work: WorkNumber) -> Result<Work, Fault> {
    let w = work.0;
    let mut out = Work::default();
    let r = &mut out.records;

    let mut basis: BTreeMap<RunId, BTreeMap<BlockId, Option<Seq>>> = BTreeMap::new();
    for (run, block, version) in rows(db, "SELECT run, block, version FROM basis WHERE work = ?1", w, |row| {
        Ok((
            RunId(row.get(0)?),
            BlockId(row.get(1)?),
            row.get::<_, Option<u64>>(2)?.map(Seq),
        ))
    })? {
        basis.entry(run).or_default().insert(block, version);
    }
    let started = rows(
        db,
        "SELECT at, run, cell, because FROM started WHERE work = ?1 ORDER BY at",
        w,
        |row| {
            Ok((
                Seq(row.get(0)?),
                RunId(row.get(1)?),
                CellId(row.get(2)?),
                row.get::<_, String>(3)?,
            ))
        },
    )?;
    for (at, run, cell, because) in started {
        r.started.push(Started {
            run,
            cell,
            at,
            because: parse("started", &because)?,
            // default: a run with no rows of basis has no basis, which is a legal list.
            basis: basis.remove(&run).unwrap_or_default(),
        });
    }

    r.rounds = rows(db, "SELECT at, run FROM rounds WHERE work = ?1 ORDER BY at", w, |row| {
        Ok(Round {
            at: Seq(row.get(0)?),
            run: RunId(row.get(1)?),
        })
    })?;
    r.returned = rows(
        db,
        "SELECT at, run, calls_allowed, calls_samples, calls_whole_flow FROM returned WHERE work = ?1 ORDER BY at",
        w,
        |row| {
            let allowed: Option<u32> = row.get(2)?;
            let samples: Option<u32> = row.get(3)?;
            let whole_flow: Option<bool> = row.get(4)?;
            Ok(Returned {
                at: Seq(row.get(0)?),
                run: RunId(row.get(1)?),
                calls_line: match (allowed, samples, whole_flow) {
                    (Some(allowed), Some(samples), Some(whole_flow)) => Some(CallsLine {
                        allowed,
                        samples,
                        whole_flow,
                    }),
                    // default: the schema holds the three null together, which no line is.
                    _ => None,
                },
            })
        },
    )?;

    let called = rows(
        db,
        "SELECT at, halt, run, who FROM halted WHERE work = ?1 ORDER BY at",
        w,
        |row| {
            Ok((
                Seq(row.get(0)?),
                HaltId(row.get(1)?),
                RunId(row.get(2)?),
                row.get::<_, Option<String>>(3)?,
            ))
        },
    )?;
    for (at, call, run, who) in called {
        let on = who.map(|who| from_name("halted", who)).transpose()?;
        r.halted.push(Halted {
            halt: call,
            run,
            on,
            at,
        });
    }

    r.done = rows(db, "SELECT at, halt FROM done WHERE work = ?1 ORDER BY at", w, |row| {
        Ok(Done {
            at: Seq(row.get(0)?),
            halt: HaltId(row.get(1)?),
        })
    })?;

    let held = rows(
        db,
        "SELECT at, halt, wait, obstacle FROM held WHERE work = ?1 ORDER BY at",
        w,
        |row| {
            Ok((
                Seq(row.get(0)?),
                HaltId(row.get(1)?),
                HaltId(row.get(2)?),
                row.get::<_, String>(3)?,
            ))
        },
    )?;
    for (at, call, wait, obstacle) in held {
        let obstacle = from_name("held", obstacle)?;
        r.held.push(Held {
            halt: call,
            wait,
            at,
            obstacle,
        });
    }

    let mut writes: BTreeMap<RunId, Vec<Write>> = BTreeMap::new();
    for (run, write) in rows(
        db,
        "SELECT run, block, matters, value, empty FROM writes WHERE work = ?1 ORDER BY run, n",
        w,
        |row| {
            let write = Write {
                block: BlockId(row.get(1)?),
                meaning_unchanged: !row.get::<_, bool>(2)?,
                value: row.get(3)?,
                empty: row.get(4)?,
            };
            Ok((RunId(row.get(0)?), write))
        },
    )? {
        writes.entry(run).or_default().push(write);
    }
    let finished = rows(
        db,
        "SELECT at, run, dealt_with, waits_for FROM finished WHERE work = ?1 ORDER BY at",
        w,
        |row| {
            Ok((
                Seq(row.get(0)?),
                RunId(row.get(1)?),
                row.get::<_, Option<String>>(2)?,
                row.get::<_, Option<String>>(3)?,
            ))
        },
    )?;
    for (at, run, dealt_with, waits_for) in finished {
        // default: a finish with no rows of writes wrote nothing, which is a legal list.
        let writes = writes.remove(&run).unwrap_or_default();
        let dealt_with = dealt_with.map(|names| parse("finished", &names)).transpose()?;
        r.finished.push(Finished {
            run,
            at,
            writes,
            dealt_with,
            waits_for: waits_for.map(BlockId),
        });
    }

    r.abandoned = rows(
        db,
        "SELECT at, run FROM abandoned WHERE work = ?1 ORDER BY at",
        w,
        |row| {
            Ok(Abandoned {
                at: Seq(row.get(0)?),
                run: RunId(row.get(1)?),
            })
        },
    )?;

    r.put_in = rows(
        db,
        "SELECT at, run, block, version FROM put_in WHERE work = ?1 ORDER BY at",
        w,
        |row| {
            Ok(PutIn {
                at: Seq(row.get(0)?),
                run: RunId(row.get(1)?),
                block: BlockId(row.get(2)?),
                version: Seq(row.get(3)?),
            })
        },
    )?;

    r.hurried = rows(
        db,
        "SELECT at, run, block, version FROM hurried WHERE work = ?1 ORDER BY at",
        w,
        |row| {
            Ok(Hurried {
                at: Seq(row.get(0)?),
                run: RunId(row.get(1)?),
                block: BlockId(row.get(2)?),
                version: Seq(row.get(3)?),
            })
        },
    )?;

    let written = rows(
        db,
        "SELECT at, block, writer, matters, value, said_to, empty FROM written WHERE work = ?1 ORDER BY at",
        w,
        |row| {
            Ok((
                Seq(row.get(0)?),
                BlockId(row.get(1)?),
                row.get::<_, String>(2)?,
                row.get::<_, bool>(3)?,
                row.get::<_, Option<String>>(4)?,
                row.get::<_, Option<String>>(5)?.map(CellId),
                row.get::<_, bool>(6)?,
            ))
        },
    )?;
    for (at, block, writer, matters, value, said_to, empty) in written {
        r.written.push(Written {
            block,
            by: from_name("written", writer)?,
            matters,
            value,
            empty,
            said_to,
            at,
        });
    }

    r.questions = rows(
        db,
        "SELECT at, name, cell, run, engine, waits, withdrawn FROM questions WHERE work = ?1 ORDER BY at",
        w,
        |row| {
            Ok(Questioned {
                at: Seq(row.get(0)?),
                name: row.get(1)?,
                cell: CellId(row.get(2)?),
                run: RunId(row.get(3)?),
                engine: row.get(4)?,
                waits: row.get(5)?,
                withdrawn: row.get(6)?,
            })
        },
    )?;
    r.answers = rows(
        db,
        "SELECT at, question, version, option, why FROM answers WHERE work = ?1 ORDER BY at",
        w,
        |row| {
            Ok(Answered {
                at: Seq(row.get(0)?),
                question: row.get(1)?,
                version: Seq(row.get(2)?),
                option: row.get(3)?,
                why: row.get(4)?,
            })
        },
    )?;

    r.let_go = rows(
        db,
        "SELECT at, cell FROM let_go WHERE work = ?1 ORDER BY at",
        w,
        |row| {
            Ok(LetGo {
                at: Seq(row.get(0)?),
                cell: CellId(row.get(1)?),
            })
        },
    )?;
    let follows = rows(
        db,
        "SELECT at, followed, cause, why, baseline FROM follows WHERE work = ?1 ORDER BY at",
        w,
        |row| {
            Ok((
                Seq(row.get(0)?),
                row.get::<_, bool>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, Option<String>>(3)?,
                row.get::<_, Option<u64>>(4)?.map(Seq),
            ))
        },
    )?;
    for (at, followed, cause, why, baseline) in follows {
        r.follows.push(Follow {
            at,
            followed,
            cause: match cause.as_str() {
                "added" => FollowCause::Added,
                "asked" => FollowCause::Asked { why },
                "upgraded" => FollowCause::Upgraded,
                "talked" => FollowCause::Talked,
                "said" => FollowCause::Said,
                other => {
                    return Err(Fault::Value {
                        table: "follows",
                        message: format!("not a cause: {other}"),
                    });
                }
            },
            baseline,
        });
    }
    let clears = rows(
        db,
        "SELECT at, upto, reaches FROM clears WHERE work = ?1 ORDER BY at",
        w,
        |row| Ok((Seq(row.get(0)?), Seq(row.get(1)?), row.get::<_, String>(2)?)),
    )?;
    for (at, upto, reach) in clears {
        r.clears.push(Cleared {
            at,
            upto,
            reach: match reach.as_str() {
                "everything" => Reach::Everything,
                "sections" => Reach::Sections,
                other => {
                    return Err(Fault::Value {
                        table: "clears",
                        message: format!("not a reach: {other}"),
                    });
                }
            },
        });
    }
    let marks = rows(
        db,
        "SELECT at, kind, block, reply_at, talk, read FROM read_marks WHERE work = ?1 ORDER BY at",
        w,
        |row| {
            Ok((
                Seq(row.get(0)?),
                row.get::<_, String>(1)?,
                row.get::<_, Option<String>>(2)?,
                row.get::<_, Option<u64>>(3)?,
                row.get::<_, Option<u64>>(4)?,
                row.get::<_, bool>(5)?,
            ))
        },
    )?;
    for (at, kind, block, reply_at, talk, read) in marks {
        let of = match (kind.as_str(), block, reply_at, talk) {
            ("reply", Some(block), Some(reply_at), None) => Heard::Reply {
                block: BlockId(block),
                at: Seq(reply_at),
            },
            ("talk", None, None, Some(n)) => Heard::Talk { n },
            _ => {
                return Err(Fault::Value {
                    table: "read_marks",
                    message: format!("not a message of the conversation, at place {}", at.0),
                });
            }
        };
        r.read_marks.push(ReadMark { at, of, read });
    }
    let pauses = rows(
        db,
        "SELECT at, paused, pauser, why, batch FROM pauses WHERE work = ?1 ORDER BY at",
        w,
        |row| {
            Ok((
                Seq(row.get(0)?),
                row.get::<_, bool>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, Option<String>>(3)?,
                row.get::<_, Option<u64>>(4)?,
            ))
        },
    )?;
    let waits = rows(
        db,
        "SELECT at, item FROM pause_waits WHERE work = ?1 ORDER BY at, item",
        w,
        |row| Ok((Seq(row.get(0)?), row.get::<_, u64>(1)?)),
    )?;
    for (at, paused, pauser, why, batch) in pauses {
        r.pauses.push(Pause {
            paused,
            at,
            by: from_name("pauses", pauser)?,
            why,
            waits_for: (waits.iter())
                .filter(|(of, _)| *of == at)
                .map(|(_, item)| *item)
                .collect(),
            batch,
        });
    }
    let cancels = rows(
        db,
        "SELECT at, why FROM cancelled WHERE work = ?1 ORDER BY at",
        w,
        |row| Ok((Seq(row.get(0)?), row.get::<_, Option<String>>(1)?)),
    )?;
    for (at, why) in cancels {
        r.cancels.push(at);
        if let Some(why) = why {
            out.why_cancelled.insert(at, why);
        }
    }
    r.outside_merges = rows(
        db,
        "SELECT at, pull, why FROM merged_outside WHERE work = ?1 ORDER BY at",
        w,
        |row| {
            Ok(OutsideMerge {
                at: Seq(row.get(0)?),
                pull: row.get(1)?,
                why: row.get(2)?,
            })
        },
    )?;
    let reopens = rows(
        db,
        "SELECT at, why FROM reopened WHERE work = ?1 ORDER BY at",
        w,
        |row| Ok((Seq(row.get(0)?), row.get::<_, String>(1)?)),
    )?;
    for (at, why) in reopens {
        r.reopens.push(at);
        out.why_reopened.insert(at, why);
    }
    r.releases = rows(db, "SELECT at FROM released WHERE work = ?1 ORDER BY at", w, |row| {
        Ok(Seq(row.get(0)?))
    })?;

    out.contents = rows(
        db,
        "SELECT block, version, content FROM contents WHERE work = ?1",
        w,
        |row| Ok(((BlockId(row.get(0)?), Seq(row.get(1)?)), row.get(2)?)),
    )?
    .into_iter()
    .collect();

    for (round, given) in rows(db, "SELECT run, round, given FROM given WHERE work = ?1", w, |row| {
        Ok(((RunId(row.get(0)?), row.get(1)?), row.get::<_, String>(2)?))
    })? {
        out.given.insert(round, parse("given", &given)?);
    }
    let filled = rows(
        db,
        "SELECT at, run, round, attempt, filled FROM filled WHERE work = ?1 ORDER BY at",
        w,
        |row| {
            Ok((
                Seq(row.get(0)?),
                RunId(row.get(1)?),
                row.get(2)?,
                row.get(3)?,
                row.get::<_, String>(4)?,
            ))
        },
    )?;
    for (at, run, round, attempt, fills) in filled {
        out.filled.push(Filled {
            at,
            run,
            round,
            attempt,
            fills: parse("filled", &fills)?,
        });
    }
    for (round, back) in rows(db, "SELECT run, round, back FROM back WHERE work = ?1", w, |row| {
        Ok(((RunId(row.get(0)?), row.get(1)?), row.get::<_, String>(2)?))
    })? {
        out.back.insert(round, parse("back", &back)?);
    }
    for (at, question) in rows(
        db,
        "SELECT at, question FROM asked_at_finish WHERE work = ?1",
        w,
        |row| Ok((Seq(row.get(0)?), row.get::<_, String>(1)?)),
    )? {
        out.asked_at_finish.insert(at, parse("asked_at_finish", &question)?);
    }

    for (call, what) in rows(db, "SELECT halt, what FROM halts WHERE work = ?1", w, |row| {
        Ok((HaltId(row.get(0)?), row.get::<_, String>(1)?))
    })? {
        out.halts.insert(call, parse("halts", &what)?);
    }
    out.results = rows(db, "SELECT halt, result FROM results WHERE work = ?1", w, |row| {
        Ok((HaltId(row.get(0)?), row.get(1)?))
    })?
    .into_iter()
    .collect();
    out.made_again = rows(
        db,
        "SELECT at, halt FROM made_again WHERE work = ?1 ORDER BY at",
        w,
        |row| {
            Ok(MadeAgain {
                at: Seq(row.get(0)?),
                halt: HaltId(row.get(1)?),
            })
        },
    )?;

    out.spent = rows(
        db,
        concat!(
            "SELECT run, round, ",
            took_columns!(),
            ", context_tokens, compactions FROM spent WHERE work = ?1"
        ),
        w,
        |row| {
            let spent = Spent {
                took: took_at(row, 2)?,
                context_tokens: row.get(8)?,
                compactions: row.get(9)?,
            };
            Ok(((RunId(row.get(0)?), row.get(1)?), spent))
        },
    )?
    .into_iter()
    .collect();

    out.sessions = rows(
        db,
        "SELECT at, line, why FROM sessions WHERE work = ?1 ORDER BY at",
        w,
        |row| Ok((Seq(row.get(0)?), row.get::<_, String>(1)?, row.get::<_, String>(2)?)),
    )?
    .into_iter()
    .map(|(at, line, why)| {
        Ok(Session {
            at,
            line,
            why: parse("sessions", &why)?,
        })
    })
    .collect::<Result<_, Fault>>()?;
    out.ran = rows(
        db,
        "SELECT at, run, round, attempt, level, model, effort, directory, account, program FROM ran WHERE work = ?1 \
         ORDER BY at",
        w,
        |row| {
            Ok(Ran {
                at: Seq(row.get(0)?),
                run: RunId(row.get(1)?),
                round: row.get(2)?,
                attempt: row.get(3)?,
                on: RanOn {
                    program: row.get(9)?,
                    level: row.get(4)?,
                    model: row.get(5)?,
                    effort: row.get(6)?,
                    directory: row.get(7)?,
                    account: row.get(8)?,
                },
            })
        },
    )?;
    for (measured, before) in rows(
        db,
        "SELECT at, run, round, attempt, input_tokens, cache_read_tokens, cache_written_tokens, thinking_tokens, turns, \
         model_calls, first_read, first_context, added, given, before, received, crossed, priced, compacted_first \
         FROM measured WHERE work = ?1 ORDER BY at",
        w,
        |row| {
            let measures = Measures {
                input_tokens: row.get(4)?,
                cache_read_tokens: row.get(5)?,
                cache_written_tokens: row.get(6)?,
                thinking_tokens: row.get(7)?,
                turns: row.get(8)?,
                model_calls: row.get(9)?,
                first_read: row.get(10)?,
                first_context: row.get(11)?,
                added: row.get(12)?,
                compacted_first: row.get(18)?,
                given: row.get(13)?,
                before: Default::default(),
                received: row.get(15)?,
                crossed: row.get(16)?,
                priced: row.get(17)?,
            };
            let measured = Measured {
                at: Seq(row.get(0)?),
                run: RunId(row.get(1)?),
                round: row.get(2)?,
                attempt: row.get(3)?,
                measures,
            };
            Ok((measured, row.get::<_, String>(14)?))
        },
    )? {
        let mut measured = measured;
        measured.measures.before = parse("measured", &before)?;
        out.measured.push(measured);
    }
    out.said_sessions = rows(
        db,
        "SELECT at, run, round, attempt, id FROM said_sessions WHERE work = ?1 ORDER BY at",
        w,
        |row| {
            Ok(SaidSession {
                at: Seq(row.get(0)?),
                run: RunId(row.get(1)?),
                round: row.get(2)?,
                attempt: row.get(3)?,
                id: row.get(4)?,
            })
        },
    )?;
    for (at, of, processes) in rows(
        db,
        "SELECT at, of, processes FROM left_behind WHERE work = ?1 ORDER BY at",
        w,
        |row| Ok((row.get::<_, u64>(0)?, row.get::<_, String>(1)?, row.get::<_, usize>(2)?)),
    )? {
        out.left_behind.push(LeftBehind {
            at: Seq(at),
            of: parse("left_behind", &of)?,
            processes,
        });
    }
    out.pinged = rows(
        db,
        concat!(
            "SELECT at, line, session, ",
            took_columns!(),
            ", context_tokens, compactions, failed FROM pinged WHERE work = ?1 ORDER BY at"
        ),
        w,
        |row| {
            Ok(Pinged {
                at: Seq(row.get(0)?),
                line: row.get(1)?,
                session: row.get(2)?,
                spent: Spent {
                    took: took_at(row, 3)?,
                    context_tokens: row.get(9)?,
                    compactions: row.get(10)?,
                },
                failed: row.get(11)?,
            })
        },
    )?;
    out.fork_began = rows(
        db,
        "SELECT at, run, round, n FROM fork_began WHERE work = ?1 ORDER BY at",
        w,
        |row| {
            Ok(ForkBegan {
                at: Seq(row.get(0)?),
                run: RunId(row.get(1)?),
                round: row.get(2)?,
                n: row.get(3)?,
            })
        },
    )?;
    out.began_on = rows(
        db,
        "SELECT at, run, round, head FROM began_on WHERE work = ?1 ORDER BY at",
        w,
        |row| {
            Ok(BeganOn {
                at: Seq(row.get(0)?),
                run: RunId(row.get(1)?),
                round: row.get(2)?,
                head: row.get(3)?,
            })
        },
    )?;
    out.forked = rows(
        db,
        concat!(
            "SELECT at, run, round, ",
            took_columns!(),
            " FROM forked WHERE work = ?1 ORDER BY at"
        ),
        w,
        |row| {
            Ok(Forked {
                at: Seq(row.get(0)?),
                run: RunId(row.get(1)?),
                round: row.get(2)?,
                took: took_at(row, 3)?,
            })
        },
    )?;
    out.merges = rows(
        db,
        "SELECT at, checked, commit_id FROM merges WHERE work = ?1 ORDER BY at",
        w,
        |row| {
            Ok(Merged {
                at: Seq(row.get(0)?),
                checked: row.get(1)?,
                commit: row.get(2)?,
            })
        },
    )?;
    out.records.merge_sent = rows(
        db,
        "SELECT at, pull, checked FROM merge_sent WHERE work = ?1 ORDER BY at",
        w,
        |row| {
            Ok(MergeSent {
                at: Seq(row.get(0)?),
                pull: row.get(1)?,
                checked: row.get(2)?,
            })
        },
    )?;
    out.records.merge_settled = rows(
        db,
        "SELECT at, sent, landed FROM merge_settled WHERE work = ?1 ORDER BY at",
        w,
        |row| {
            Ok(MergeSettled {
                at: Seq(row.get(0)?),
                sent: Seq(row.get(1)?),
                landed: row.get(2)?,
            })
        },
    )?;
    out.pulls = rows(
        db,
        "SELECT at, number, url FROM pulls WHERE work = ?1 ORDER BY at",
        w,
        |row| {
            Ok(Pulled {
                at: Seq(row.get(0)?),
                number: row.get(1)?,
                url: row.get(2)?,
            })
        },
    )?;
    let runs = rows(
        db,
        "SELECT at, asking, source, commit_id, workflow, again, base_commit, base_time, base_work, measure, \
         picked_machine, picked_why, slice FROM timed WHERE work = ?1 ORDER BY at",
        w,
        |row| {
            Ok((
                Seq(row.get(0)?),
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, String>(3)?,
                row.get::<_, String>(4)?,
                row.get::<_, u32>(5)?,
                row.get::<_, Option<String>>(6)?.zip(row.get::<_, Option<u64>>(7)?),
                row.get::<_, Option<u64>>(8)?,
                row.get::<_, String>(9)?,
                row.get::<_, Option<String>>(10)?.zip(row.get::<_, Option<String>>(11)?),
                row.get::<_, u32>(12)?,
            ))
        },
    )?;
    let mut jobs: BTreeMap<Seq, Vec<Job>> = BTreeMap::new();
    for (at, job) in rows(
        db,
        "SELECT at, name, millis, queued_millis, passed, named_check, machine, runner, created_at FROM timed_jobs \
         WHERE work = ?1 ORDER BY at, name",
        w,
        |row| {
            Ok((
                Seq(row.get(0)?),
                Job {
                    name: row.get(1)?,
                    millis: row.get(2)?,
                    queued_millis: row.get(3)?,
                    passed: row.get(4)?,
                    named_check: row.get(5)?,
                    machine: row.get(6)?,
                    runner: row.get(7)?,
                    created_at: row.get(8)?,
                },
            ))
        },
    )? {
        jobs.entry(at).or_default().push(job);
    }
    let mut tests: BTreeMap<Seq, Vec<Test>> = BTreeMap::new();
    for (at, test) in rows(
        db,
        "SELECT t.at, n.unit, n.name, t.passed, t.millis, m.name, t.over_line FROM timed_tests t \
         JOIN test_names n ON n.test = t.test LEFT JOIN machines m ON m.machine = t.machine \
         WHERE t.work = ?1 ORDER BY t.at, n.unit, n.name",
        w,
        |row| {
            Ok((
                Seq(row.get(0)?),
                Test {
                    unit: row.get(1)?,
                    name: row.get(2)?,
                    passed: row.get(3)?,
                    millis: row.get(4)?,
                    machine: row.get(5)?,
                    over_line: row.get(6)?,
                },
            ))
        },
    )? {
        tests.entry(at).or_default().push(test);
    }
    let mut steps: BTreeMap<Seq, Vec<Step>> = BTreeMap::new();
    for (at, step) in rows(
        db,
        "SELECT r.at, t.command, t.step, t.unit, m.name, t.millis FROM timed_steps t \
         JOIN timed r ON r.reading = t.reading LEFT JOIN machines m ON m.machine = t.machine \
         WHERE r.work = ?1 ORDER BY r.at, t.command, t.step, t.unit, m.name",
        w,
        |row| {
            Ok((
                Seq(row.get(0)?),
                Step {
                    command: row.get(1)?,
                    step: row.get(2)?,
                    unit: row.get(3)?,
                    machine: row.get(4)?,
                    millis: row.get(5)?,
                },
            ))
        },
    )? {
        steps.entry(at).or_default().push(step);
    }
    for (at, asking, source, commit, workflow, again, base, base_work, measure, picked, slice) in runs {
        let source = Source::named(&source).ok_or_else(|| Fault::Value {
            table: "timed",
            message: format!("{source:?} is no source of a run's times"),
        })?;
        out.timed.push(Timed {
            at,
            reading: Reading {
                asking,
                source,
                commit,
                workflow,
                again,
                measure,
                slice,
                base: base.map(|(commit, time)| Base {
                    commit,
                    time,
                    work: base_work,
                }),
                // default: a timed entry with no rows of steps has none, which is a legal list.
                steps: steps.remove(&at).unwrap_or_default(),
                // default: a timed entry with no rows of jobs has no jobs, which is a legal list.
                jobs: jobs.remove(&at).unwrap_or_default(),
                // default: a timed entry with no rows of tests has no tests, which is a legal list.
                tests: tests.remove(&at).unwrap_or_default(),
                picked: picked.map(|(machine, why)| Picked { machine, why }),
            },
        });
    }
    let mut short: BTreeMap<Seq, Vec<Short>> = BTreeMap::new();
    for (at, name, how, millis) in rows(
        db,
        "SELECT at, name, how, millis FROM short_tests WHERE work = ?1 ORDER BY at, n",
        w,
        |row| {
            Ok((
                Seq(row.get(0)?),
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, Option<u64>>(3)?,
            ))
        },
    )? {
        let how = ShortHow::named(&how).ok_or_else(|| Fault::Value {
            table: "short_tests",
            message: format!("{how:?} is nothing the budget did to a test"),
        })?;
        short.entry(at).or_default().push(Short { name, how, millis });
    }
    out.short_of_time = rows(
        db,
        "SELECT at, call, budget FROM short_of_time WHERE work = ?1 ORDER BY at",
        w,
        |row| {
            Ok(ShortOfTime {
                at: Seq(row.get(0)?),
                call: HaltId(row.get(1)?),
                budget: row.get(2)?,
                tests: Vec::new(),
            })
        },
    )?;
    for s in &mut out.short_of_time {
        // default: a short-of-time entry with no rows of tests has none, which is a legal list.
        s.tests = short.remove(&s.at).unwrap_or_default();
    }
    out.flows = rows(
        db,
        "SELECT at, version FROM on_flow WHERE work = ?1 ORDER BY at",
        w,
        |row| {
            Ok(OnFlow {
                at: Seq(row.get(0)?),
                version: row.get(1)?,
            })
        },
    )?;
    let kept_time = rows(
        db,
        "SELECT at, stretches, turn, separated FROM kept_time WHERE work = ?1 ORDER BY at",
        w,
        |row| {
            Ok((
                Seq(row.get(0)?),
                row.get::<_, String>(1)?,
                row.get::<_, Option<String>>(2)?,
                row.get::<_, bool>(3)?,
            ))
        },
    )?;
    for (at, stretches, turn, separated) in kept_time {
        out.kept_time.push(KeptTime {
            at,
            stretches: parse("kept_time", &stretches)?,
            turn: turn.map(|turn| parse("kept_time", &turn)).transpose()?,
            separated,
        });
    }

    out.moments = rows(
        db,
        "SELECT place, time, launch FROM moments WHERE work = ?1 ORDER BY place",
        w,
        |row| {
            Ok(Moment {
                from: Seq(row.get(0)?),
                at: Time(row.get(1)?),
                launch: row.get::<_, Option<u64>>(2)?.map(LaunchId),
            })
        },
    )?;
    // Who did each thing a person did, by the place its moment begins at.
    let acted = rows(
        db,
        "SELECT place, by, why FROM acted WHERE work = ?1 ORDER BY place",
        w,
        |row| {
            Ok((
                row.get::<_, u64>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, Option<String>>(2)?,
            ))
        },
    )?;
    for (place, by, why) in acted {
        out.acted.insert(
            Seq(place),
            Acted {
                by: parse("acted", &by)?,
                why,
            },
        );
    }
    // The messages of the talk of the work's item, which are entries of the work's.
    let talked = rows(
        db,
        "SELECT t.place, t.n, t.who, t.after, t.text FROM item_talk t JOIN works w ON w.item = t.item \
         WHERE w.number = ?1 ORDER BY t.n",
        w,
        |row| {
            Ok((
                Seq(row.get(0)?),
                row.get::<_, u64>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, u64>(3)?,
                row.get::<_, String>(4)?,
            ))
        },
    )?;
    for (at, n, who, after, text) in talked {
        out.talked.push(Talked {
            at,
            n,
            who: crate::talks::who_of(&who)?,
            after,
            text,
        });
    }
    out.remarks = rows(
        db,
        "SELECT at, question, version, text FROM remarks WHERE work = ?1 ORDER BY at",
        w,
        |row| {
            Ok(Remark {
                at: Seq(row.get(0)?),
                question: row.get(1)?,
                version: Seq(row.get(2)?),
                text: row.get(3)?,
            })
        },
    )?;
    // In the order they were kept, which their numbers keep.
    out.observed = rows(
        db,
        "SELECT run, round, n FROM observations WHERE work = ?1 ORDER BY number",
        w,
        |row| {
            Ok(Observed {
                run: RunId(row.get(0)?),
                round: row.get(1)?,
                n: row.get(2)?,
            })
        },
    )?;
    // Every entry has a time, as readers of the work take it: where one has none, it would be read as when nothing
    // happened or as now.
    if let Some(at) = out.untimed() {
        return Err(Fault::Value {
            table: "moments",
            message: format!("the entry at place {} of {work} has no moment that covers it", at.0),
        });
    }
    Ok(out)
}

/// Keeps what the given work has that the store does not hold yet, but the text of a result of a call of a tool that
/// `not_kept` names that brought in nothing the records hold nowhere else, which the work holds in memory alone (crate
/// `work`, module `made_again`); or, where what the store holds is not where the given work begins, keeps nothing and
/// says where. Everything is checked before anything is written.
pub(crate) fn save(db: &Connection, work: WorkNumber, given: &Work, not_kept: &BTreeSet<String>) -> Result<(), Fault> {
    let w = work.0;
    // What the store holds is read as the given work was, through the readings of its moves, so that like is compared
    // with like: the store keeps every name as it was recorded.
    let mut held = load(db, work)?;
    held.read_through(&given.readings);
    let (h, g) = (&held.records, &given.records);

    let started = grown("started", &h.started, &g.started, |e| Entry::At(e.at))?;
    let rounds = grown("rounds", &h.rounds, &g.rounds, |e| Entry::At(e.at))?;
    let returned = grown("returned", &h.returned, &g.returned, |e| Entry::At(e.at))?;
    let called = grown("halted", &h.halted, &g.halted, |e| Entry::At(e.at))?;
    let done = grown("done", &h.done, &g.done, |e| Entry::At(e.at))?;
    let held_calls = grown("held", &h.held, &g.held, |e| Entry::At(e.at))?;
    let finished = grown("finished", &h.finished, &g.finished, |e| Entry::At(e.at))?;
    let abandoned = grown("abandoned", &h.abandoned, &g.abandoned, |e| Entry::At(e.at))?;
    let put_in = grown("put_in", &h.put_in, &g.put_in, |e| Entry::At(e.at))?;
    let hurried = grown("hurried", &h.hurried, &g.hurried, |e| Entry::At(e.at))?;
    let written = grown("written", &h.written, &g.written, |e| Entry::At(e.at))?;
    let questions = grown("questions", &h.questions, &g.questions, |e| Entry::At(e.at))?;
    let answers = grown("answers", &h.answers, &g.answers, |e| Entry::At(e.at))?;
    let let_go = grown("let_go", &h.let_go, &g.let_go, |e| Entry::At(e.at))?;
    let pauses = grown("pauses", &h.pauses, &g.pauses, |e| Entry::At(e.at))?;
    let follows = grown("follows", &h.follows, &g.follows, |e| Entry::At(e.at))?;
    let clears = grown("clears", &h.clears, &g.clears, |e| Entry::At(e.at))?;
    let read_marks = grown("read_marks", &h.read_marks, &g.read_marks, |e| Entry::At(e.at))?;
    let outside_merges = grown("merged_outside", &h.outside_merges, &g.outside_merges, |e| {
        Entry::At(e.at)
    })?;
    // A cancel and a reopen are kept with why, which is theirs as much as their place.
    let with_why = |places: &[Seq], why: &BTreeMap<Seq, String>| -> Vec<(Seq, Option<String>)> {
        places.iter().map(|at| (*at, why.get(at).cloned())).collect()
    };
    let (held_cancels, given_cancels) = (
        with_why(&h.cancels, &held.why_cancelled),
        with_why(&g.cancels, &given.why_cancelled),
    );
    let cancels = grown("cancelled", &held_cancels, &given_cancels, |(at, _)| Entry::At(*at))?;
    let (held_reopens, given_reopens) = (
        with_why(&h.reopens, &held.why_reopened),
        with_why(&g.reopens, &given.why_reopened),
    );
    let reopens = grown("reopened", &held_reopens, &given_reopens, |(at, _)| Entry::At(*at))?;
    let releases = grown("released", &h.releases, &g.releases, |at| Entry::At(*at))?;
    let contents = gained("contents", &held.contents, &given.contents, |(block, at)| {
        Entry::Version {
            block: block.clone(),
            at: *at,
        }
    })?;
    let given_rounds = gained("given", &held.given, &given.given, round_entry)?;
    let filled = grown("filled", &held.filled, &given.filled, |f| Entry::At(f.at))?;
    let back = gained("back", &held.back, &given.back, round_entry)?;
    let asked_at_finish = gained("asked_at_finish", &held.asked_at_finish, &given.asked_at_finish, |at| {
        Entry::At(*at)
    })?;
    let calls = gained("halts", &held.halts, &given.halts, |c| Entry::Halt(*c))?;
    let results = gained("results", &held.results, &given.results, |c| Entry::Halt(*c))?;
    let results = (results.into_iter()).filter(|(call, _)| !of_tool_not_kept(given, **call, not_kept));
    let made_again = grown("made_again", &held.made_again, &given.made_again, |m| Entry::At(m.at))?;
    let spent = gained("spent", &held.spent, &given.spent, round_entry)?;
    let moments = grown("moments", &held.moments, &given.moments, |m| Entry::At(m.from))?;
    let acted = gained("acted", &held.acted, &given.acted, |place| Entry::At(*place))?;
    let sessions = grown("sessions", &held.sessions, &given.sessions, |s| Entry::At(s.at))?;
    let ran = grown("ran", &held.ran, &given.ran, |r| Entry::At(r.at))?;
    let observed = grown("observations", &held.observed, &given.observed, |o| Entry::Round {
        run: o.run,
        round: o.round,
    })?;
    let measured = grown("measured", &held.measured, &given.measured, |m| Entry::At(m.at))?;
    let left_behind = grown("left_behind", &held.left_behind, &given.left_behind, |l| {
        Entry::At(l.at)
    })?;
    let said_sessions = grown("said_sessions", &held.said_sessions, &given.said_sessions, |s| {
        Entry::At(s.at)
    })?;
    let pinged = grown("pinged", &held.pinged, &given.pinged, |p| Entry::At(p.at))?;
    let fork_began = grown("fork_began", &held.fork_began, &given.fork_began, |f| Entry::At(f.at))?;
    let began_on = grown("began_on", &held.began_on, &given.began_on, |b| Entry::At(b.at))?;
    let forked = grown("forked", &held.forked, &given.forked, |f| Entry::At(f.at))?;
    let pulls = grown("pulls", &held.pulls, &given.pulls, |p| Entry::At(p.at))?;
    let merges = grown("merges", &held.merges, &given.merges, |m| Entry::At(m.at))?;
    let merge_sent = grown("merge_sent", &h.merge_sent, &g.merge_sent, |m| Entry::At(m.at))?;
    let merge_settled = grown("merge_settled", &h.merge_settled, &g.merge_settled, |m| Entry::At(m.at))?;
    let timed = grown("timed", &held.timed, &given.timed, |t| Entry::At(t.at))?;
    let short_of_time = grown("short_of_time", &held.short_of_time, &given.short_of_time, |s| {
        Entry::At(s.at)
    })?;
    let on_flow = grown("on_flow", &held.flows, &given.flows, |f| Entry::At(f.at))?;
    let kept_time = grown("kept_time", &held.kept_time, &given.kept_time, |k| Entry::At(k.at))?;
    let remarks = grown("remarks", &held.remarks, &given.remarks, |r| Entry::At(r.at))?;
    let talked = grown("item_talk", &held.talked, &given.talked, |t| Entry::At(t.at))?;
    // A message was said at the time of the thing that happened its place belongs to, and is kept in the talk of the
    // work's item.
    let talked: Vec<(&Talked, Time)> = (talked.iter())
        .map(|t| {
            given.time_of(t.at).map(|said| (t, said)).ok_or_else(|| Fault::Value {
                table: "item_talk",
                message: format!(
                    "message {} is at place {}, which no thing that happened holds",
                    t.n, t.at.0
                ),
            })
        })
        .collect::<Result<_, _>>()?;
    let item: Option<u64> = match talked.is_empty() {
        true => None,
        false => Some(
            cached(db, "SELECT item FROM works WHERE number = ?1")?
                .query_row([w], |row| row.get(0))
                .optional()?
                .ok_or(Fault::NoSuchWork(work))?,
        ),
    };

    // Each table after those its rows name.
    for s in started {
        let because = json("started", &s.because)?;
        execute(
            db,
            "INSERT INTO started (work, at, run, cell, because) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![w, s.at.0, s.run.0, s.cell.0, because],
        )?;
        for (block, version) in &s.basis {
            execute(
                db,
                "INSERT INTO basis (work, run, block, version) VALUES (?1, ?2, ?3, ?4)",
                params![w, s.run.0, block.0, version.map(|v| v.0)],
            )?;
        }
    }
    for e in rounds {
        execute(
            db,
            "INSERT INTO rounds (work, at, run) VALUES (?1, ?2, ?3)",
            params![w, e.at.0, e.run.0],
        )?;
    }
    for e in returned {
        execute(
            db,
            "INSERT INTO returned (work, at, run, calls_allowed, calls_samples, calls_whole_flow) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                w,
                e.at.0,
                e.run.0,
                e.calls_line.map(|l| l.allowed),
                e.calls_line.map(|l| l.samples),
                e.calls_line.map(|l| l.whole_flow)
            ],
        )?;
    }
    for c in called {
        let who = c.on.as_ref().map(|who| name("halted", who)).transpose()?;
        execute(
            db,
            "INSERT INTO halted (work, at, halt, run, who) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![w, c.at.0, c.halt.0, c.run.0, who],
        )?;
    }
    for d in done {
        execute(
            db,
            "INSERT INTO done (work, at, halt) VALUES (?1, ?2, ?3)",
            params![w, d.at.0, d.halt.0],
        )?;
    }
    for h in held_calls {
        let obstacle = name("held", &h.obstacle)?;
        execute(
            db,
            "INSERT INTO held (work, at, halt, wait, obstacle) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![w, h.at.0, h.halt.0, h.wait.0, obstacle],
        )?;
    }
    for f in finished {
        let dealt_with = f.dealt_with.as_ref().map(|names| json("finished", names)).transpose()?;
        let waits_for = f.waits_for.as_ref().map(|block| block.0.as_str());
        execute(
            db,
            "INSERT INTO finished (work, at, run, dealt_with, waits_for) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![w, f.at.0, f.run.0, dealt_with, waits_for],
        )?;
        for (n, write) in (1..).zip(&f.writes) {
            execute(
                db,
                "INSERT INTO writes (work, run, n, block, matters, value, empty) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![
                    w,
                    f.run.0,
                    n,
                    write.block.0,
                    !write.meaning_unchanged,
                    write.value,
                    write.empty
                ],
            )?;
        }
    }
    for a in abandoned {
        execute(
            db,
            "INSERT INTO abandoned (work, at, run) VALUES (?1, ?2, ?3)",
            params![w, a.at.0, a.run.0],
        )?;
    }
    for d in put_in {
        execute(
            db,
            "INSERT INTO put_in (work, at, run, block, version) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![w, d.at.0, d.run.0, d.block.0, d.version.0],
        )?;
    }
    for d in hurried {
        execute(
            db,
            "INSERT INTO hurried (work, at, run, block, version) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![w, d.at.0, d.run.0, d.block.0, d.version.0],
        )?;
    }
    for e in written {
        let writer = name("written", &e.by)?;
        execute(
            db,
            "INSERT INTO written (work, at, block, writer, matters, value, said_to, empty) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                w,
                e.at.0,
                e.block.0,
                writer,
                e.matters,
                e.value,
                e.said_to.as_ref().map(|c| c.0.as_str()),
                e.empty
            ],
        )?;
    }
    for q in questions {
        execute(
            db,
            "INSERT INTO questions (work, at, name, cell, run, engine, waits, withdrawn) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![w, q.at.0, q.name, q.cell.0, q.run.0, q.engine, q.waits, q.withdrawn],
        )?;
    }
    // What the engine asked as a run finished after the version of the question it is, which it names.
    for (at, question) in asked_at_finish {
        execute(
            db,
            "INSERT INTO asked_at_finish (work, at, question) VALUES (?1, ?2, ?3)",
            params![w, at.0, json("asked_at_finish", question)?],
        )?;
    }
    for a in answers {
        execute(
            db,
            "INSERT INTO answers (work, at, question, version, option, why) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![w, a.at.0, a.question, a.version.0, a.option, a.why],
        )?;
    }
    for r in remarks {
        execute(
            db,
            "INSERT INTO remarks (work, at, question, version, text) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![w, r.at.0, r.question, r.version.0, r.text],
        )?;
    }
    for e in let_go {
        execute(
            db,
            "INSERT INTO let_go (work, at, cell) VALUES (?1, ?2, ?3)",
            params![w, e.at.0, e.cell.0],
        )?;
    }
    for e in follows {
        let (cause, why) = match &e.cause {
            FollowCause::Added => ("added", None),
            FollowCause::Asked { why } => ("asked", why.as_deref()),
            FollowCause::Upgraded => ("upgraded", None),
            FollowCause::Talked => ("talked", None),
            FollowCause::Said => ("said", None),
        };
        execute(
            db,
            "INSERT INTO follows (work, at, followed, cause, why, baseline) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![w, e.at.0, e.followed, cause, why, e.baseline.map(|b| b.0)],
        )?;
    }
    for e in clears {
        let reach = match e.reach {
            Reach::Everything => "everything",
            Reach::Sections => "sections",
        };
        execute(
            db,
            "INSERT INTO clears (work, at, upto, reaches) VALUES (?1, ?2, ?3, ?4)",
            params![w, e.at.0, e.upto.0, reach],
        )?;
    }
    for e in read_marks {
        let (kind, block, reply_at, talk) = match &e.of {
            Heard::Reply { block, at } => ("reply", Some(block.as_str()), Some(at.0), None),
            Heard::Talk { n } => ("talk", None, None, Some(*n)),
        };
        execute(
            db,
            "INSERT INTO read_marks (work, at, kind, block, reply_at, talk, read) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![w, e.at.0, kind, block, reply_at, talk, e.read],
        )?;
    }
    for e in outside_merges {
        execute(
            db,
            "INSERT INTO merged_outside (work, at, pull, why) VALUES (?1, ?2, ?3, ?4)",
            params![w, e.at.0, e.pull, e.why],
        )?;
    }
    for e in pauses {
        let pauser = name("pauses", &e.by)?;
        execute(
            db,
            "INSERT INTO pauses (work, at, paused, pauser, why, batch) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![w, e.at.0, e.paused, pauser, e.why, e.batch],
        )?;
        for item in &e.waits_for {
            execute(
                db,
                "INSERT INTO pause_waits (work, at, item) VALUES (?1, ?2, ?3)",
                params![w, e.at.0, item],
            )?;
        }
    }
    for (at, why) in cancels {
        execute(
            db,
            "INSERT INTO cancelled (work, at, why) VALUES (?1, ?2, ?3)",
            params![w, at.0, why],
        )?;
    }
    for (at, why) in reopens {
        execute(
            db,
            "INSERT INTO reopened (work, at, why) VALUES (?1, ?2, ?3)",
            params![w, at.0, why],
        )?;
    }
    for at in releases {
        execute(db, "INSERT INTO released (work, at) VALUES (?1, ?2)", params![w, at.0])?;
    }
    for ((block, version), content) in contents {
        execute(
            db,
            "INSERT INTO contents (work, block, version, content) VALUES (?1, ?2, ?3, ?4)",
            params![w, block.0, version.0, content],
        )?;
    }
    for ((run, round), what) in given_rounds {
        execute(
            db,
            "INSERT INTO given (work, run, round, given) VALUES (?1, ?2, ?3, ?4)",
            params![w, run.0, round, json("given", what)?],
        )?;
    }
    for f in filled {
        execute(
            db,
            "INSERT INTO filled (work, at, run, round, attempt, filled) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![w, f.at.0, f.run.0, f.round, f.attempt, json("filled", &f.fills)?],
        )?;
    }
    for ((run, round), what) in back {
        execute(
            db,
            "INSERT INTO back (work, run, round, back) VALUES (?1, ?2, ?3, ?4)",
            params![w, run.0, round, json("back", what)?],
        )?;
    }
    // Each observation after what came back, which it names, and numbered by the store as it is kept.
    for o in observed {
        execute(
            db,
            "INSERT INTO observations (work, run, round, n) VALUES (?1, ?2, ?3, ?4)",
            params![w, o.run.0, o.round, o.n],
        )?;
    }
    for (call, what) in calls {
        execute(
            db,
            "INSERT INTO halts (work, halt, what) VALUES (?1, ?2, ?3)",
            params![w, call.0, json("halts", what)?],
        )?;
    }
    for (call, result) in results {
        execute(
            db,
            "INSERT INTO results (work, halt, result) VALUES (?1, ?2, ?3)",
            params![w, call.0, result],
        )?;
    }
    for m in made_again {
        execute(
            db,
            "INSERT INTO made_again (work, at, halt) VALUES (?1, ?2, ?3)",
            params![w, m.at.0, m.halt.0],
        )?;
    }
    for ((run, round), s) in spent {
        execute(
            db,
            concat!(
                "INSERT INTO spent (work, run, round, ",
                took_columns!(),
                ", context_tokens, compactions) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)"
            ),
            params_from_iter(
                [&w as &dyn ToSql, &run.0, &round]
                    .into_iter()
                    .chain(took_params(&s.took))
                    .chain([&s.context_tokens as &dyn ToSql, &s.compactions]),
            ),
        )?;
    }
    for s in sessions {
        execute(
            db,
            "INSERT INTO sessions (work, at, line, why) VALUES (?1, ?2, ?3, ?4)",
            params![w, s.at.0, s.line, json("sessions", &s.why)?],
        )?;
    }
    for r in ran {
        execute(
            db,
            "INSERT INTO ran (work, at, run, round, attempt, level, model, effort, directory, account, program) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
            params![
                w,
                r.at.0,
                r.run.0,
                r.round,
                r.attempt,
                r.on.level,
                r.on.model,
                r.on.effort,
                r.on.directory,
                r.on.account,
                r.on.program,
            ],
        )?;
    }
    for m in measured {
        let n = &m.measures;
        execute(
            db,
            "INSERT INTO measured (work, at, run, round, attempt, input_tokens, cache_read_tokens, \
             cache_written_tokens, thinking_tokens, turns, model_calls, first_read, first_context, added, given, before, \
             received, crossed, priced, compacted_first) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20)",
            params![
                w,
                m.at.0,
                m.run.0,
                m.round,
                m.attempt,
                n.input_tokens,
                n.cache_read_tokens,
                n.cache_written_tokens,
                n.thinking_tokens,
                n.turns,
                n.model_calls,
                n.first_read,
                n.first_context,
                n.added,
                n.given,
                json("measured", &n.before)?,
                n.received,
                n.crossed,
                n.priced,
                n.compacted_first
            ],
        )?;
    }
    for s in said_sessions {
        execute(
            db,
            "INSERT INTO said_sessions (work, at, run, round, attempt, id) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![w, s.at.0, s.run.0, s.round, s.attempt, s.id],
        )?;
    }
    for l in left_behind {
        let of = json("left_behind", &l.of)?;
        execute(
            db,
            "INSERT INTO left_behind (work, at, of, processes) VALUES (?1, ?2, ?3, ?4)",
            params![w, l.at.0, of, l.processes],
        )?;
    }
    for p in pinged {
        let s = &p.spent;
        execute(
            db,
            concat!(
                "INSERT INTO pinged (work, at, line, session, ",
                took_columns!(),
                ", context_tokens, compactions, failed) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)"
            ),
            params_from_iter(
                [&w as &dyn ToSql, &p.at.0, &p.line, &p.session]
                    .into_iter()
                    .chain(took_params(&s.took))
                    .chain([&s.context_tokens as &dyn ToSql, &s.compactions, &p.failed]),
            ),
        )?;
    }
    for f in fork_began {
        execute(
            db,
            "INSERT INTO fork_began (work, at, run, round, n) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![w, f.at.0, f.run.0, f.round, f.n],
        )?;
    }
    for b in began_on {
        execute(
            db,
            "INSERT INTO began_on (work, at, run, round, head) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![w, b.at.0, b.run.0, b.round, b.head],
        )?;
    }
    for f in forked {
        execute(
            db,
            concat!(
                "INSERT INTO forked (work, at, run, round, ",
                took_columns!(),
                ") VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)"
            ),
            params_from_iter(
                [&w as &dyn ToSql, &f.at.0, &f.run.0, &f.round]
                    .into_iter()
                    .chain(took_params(&f.took)),
            ),
        )?;
    }
    for p in pulls {
        execute(
            db,
            "INSERT INTO pulls (work, at, number, url) VALUES (?1, ?2, ?3, ?4)",
            params![w, p.at.0, p.number, p.url],
        )?;
    }
    for m in merges {
        execute(
            db,
            "INSERT INTO merges (work, at, checked, commit_id) VALUES (?1, ?2, ?3, ?4)",
            params![w, m.at.0, m.checked, m.commit],
        )?;
    }
    for m in merge_sent {
        execute(
            db,
            "INSERT INTO merge_sent (work, at, pull, checked) VALUES (?1, ?2, ?3, ?4)",
            params![w, m.at.0, m.pull, m.checked],
        )?;
    }
    for m in merge_settled {
        execute(
            db,
            "INSERT INTO merge_settled (work, at, sent, landed) VALUES (?1, ?2, ?3, ?4)",
            params![w, m.at.0, m.sent.0, m.landed],
        )?;
    }
    for t in timed {
        let r = &t.reading;
        execute(
            db,
            "INSERT INTO timed (work, at, asking, source, commit_id, workflow, again, base_commit, base_time, base_work, \
             measure, picked_machine, picked_why, slice) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, \
             ?14)",
            params![
                w,
                t.at.0,
                r.asking,
                r.source.as_str(),
                r.commit,
                r.workflow,
                r.again,
                r.base.as_ref().map(|b| &b.commit),
                r.base.as_ref().map(|b| b.time),
                r.base.as_ref().and_then(|b| b.work),
                r.measure,
                r.picked.as_ref().map(|p| &p.machine),
                r.picked.as_ref().map(|p| &p.why),
                r.slice
            ],
        )?;
        // Before anything else is inserted: the steps of the run name it by the number the store gave it.
        let reading = db.last_insert_rowid();
        for step in &r.steps {
            if let Some(machine) = &step.machine {
                execute(
                    db,
                    "INSERT OR IGNORE INTO machines (name) VALUES (?1)",
                    params![machine],
                )?;
            }
            execute(
                db,
                "INSERT INTO timed_steps (reading, command, step, unit, machine, millis) \
                 VALUES (?1, ?2, ?3, ?4, (SELECT machine FROM machines WHERE name = ?5), ?6)",
                params![reading, step.command, step.step, step.unit, step.machine, step.millis],
            )?;
        }
        for job in &r.jobs {
            execute(
                db,
                "INSERT INTO timed_jobs (work, at, name, millis, queued_millis, passed, named_check, machine, runner, \
                 created_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
                params![
                    w,
                    t.at.0,
                    job.name,
                    job.millis,
                    job.queued_millis,
                    job.passed,
                    job.named_check,
                    job.machine,
                    job.runner,
                    job.created_at
                ],
            )?;
        }
        for test in &r.tests {
            execute(
                db,
                "INSERT OR IGNORE INTO test_names (unit, name) VALUES (?1, ?2)",
                params![test.unit, test.name],
            )?;
            if let Some(machine) = &test.machine {
                execute(
                    db,
                    "INSERT OR IGNORE INTO machines (name) VALUES (?1)",
                    params![machine],
                )?;
            }
            // A test that a run reports twice (as a run that ran it again) keeps its first reading.
            execute(
                db,
                "INSERT OR IGNORE INTO timed_tests (work, at, test, passed, millis, machine, over_line) \
                 VALUES (?1, ?2, (SELECT test FROM test_names WHERE unit = ?3 AND name = ?4), ?5, ?6, \
                         (SELECT machine FROM machines WHERE name = ?7), ?8)",
                params![
                    w,
                    t.at.0,
                    test.unit,
                    test.name,
                    test.passed,
                    test.millis,
                    test.machine,
                    test.over_line
                ],
            )?;
        }
    }
    for s in short_of_time {
        execute(
            db,
            "INSERT INTO short_of_time (work, at, call, budget) VALUES (?1, ?2, ?3, ?4)",
            params![w, s.at.0, s.call.0, s.budget],
        )?;
        for (n, test) in s.tests.iter().enumerate() {
            execute(
                db,
                "INSERT INTO short_tests (work, at, n, name, how, millis) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![w, s.at.0, n, test.name, test.how.as_str(), test.millis],
            )?;
        }
    }
    for f in on_flow {
        execute(
            db,
            "INSERT INTO on_flow (work, at, version) VALUES (?1, ?2, ?3)",
            params![w, f.at.0, f.version],
        )?;
    }
    for k in kept_time {
        execute(
            db,
            "INSERT INTO kept_time (work, at, stretches, turn, separated) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![
                w,
                k.at.0,
                json("kept_time", &k.stretches)?,
                k.turn.as_ref().map(|turn| json("kept_time", turn)).transpose()?,
                k.separated
            ],
        )?;
    }
    if let Some(item) = item {
        for (t, said) in talked {
            execute(
                db,
                "INSERT INTO item_talk (item, n, at, who, after, text, place) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![item, t.n, said.0, crate::talks::kept(t.who), t.after, t.text, t.at.0],
            )?;
        }
    }
    for m in moments {
        execute(
            db,
            "INSERT INTO moments (work, place, time, launch) VALUES (?1, ?2, ?3, ?4)",
            params![w, m.from.0, m.at.0, m.launch.map(|launch| launch.0)],
        )?;
    }
    for (place, acted) in acted {
        let by = serde_json::to_string(&acted.by).map_err(|e| Fault::Value {
            table: "acted",
            message: e.to_string(),
        })?;
        execute(
            db,
            "INSERT INTO acted (work, place, by, why) VALUES (?1, ?2, ?3, ?4)",
            params![w, place.0, by, acted.why],
        )?;
    }
    Ok(())
}

/// The [`Took`] in the six columns of a row from this one on ([`took_columns`]).
fn took_at(row: &Row<'_>, first: usize) -> rusqlite::Result<Took> {
    Ok(Took {
        usd_micros: row.get(first)?,
        uncached_tokens: row.get(first + 1)?,
        cache_written_tokens: row.get(first + 2)?,
        cached_tokens: row.get(first + 3)?,
        output_tokens: row.get(first + 4)?,
        unpriced: row.get(first + 5)?,
    })
}

/// What a [`Took`] gives for the six columns of [`took_columns`], in their order.
fn took_params(took: &Took) -> [&dyn ToSql; 6] {
    [
        &took.usd_micros,
        &took.uncached_tokens,
        &took.cache_written_tokens,
        &took.cached_tokens,
        &took.output_tokens,
        &took.unpriced,
    ]
}

/// The rows the query finds for the work, each as the closure reads it.
fn rows<T>(
    db: &Connection,
    sql: &str,
    work: u64,
    read: impl FnMut(&Row<'_>) -> rusqlite::Result<T>,
) -> Result<Vec<T>, Fault> {
    let mut query = cached(db, sql)?;
    let rows = query.query_map([work], read)?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// The entries of the given list after those held, where the held ones are where the list begins.
fn grown<'a, T: PartialEq>(
    table: &'static str,
    held: &[T],
    given: &'a [T],
    entry: impl Fn(&T) -> Entry,
) -> Result<&'a [T], Fault> {
    for (i, h) in held.iter().enumerate() {
        match given.get(i) {
            Some(g) if g == h => {}
            Some(_) => return Err(diverged(table, entry(h), Divergence::Changed)),
            None => return Err(diverged(table, entry(h), Divergence::Missing)),
        }
    }
    Ok(&given[held.len()..])
}

/// The entries of the given map whose keys are not held, where every held entry is in it as it is held.
fn gained<'a, K: Ord, V: PartialEq>(
    table: &'static str,
    held: &BTreeMap<K, V>,
    given: &'a BTreeMap<K, V>,
    entry: impl Fn(&K) -> Entry,
) -> Result<Vec<(&'a K, &'a V)>, Fault> {
    for (k, h) in held {
        match given.get(k) {
            Some(g) if g == h => {}
            Some(_) => return Err(diverged(table, entry(k), Divergence::Changed)),
            None => return Err(diverged(table, entry(k), Divergence::Missing)),
        }
    }
    Ok(given.iter().filter(|(k, _)| !held.contains_key(k)).collect())
}

/// Whether the call is of a tool whose results are not kept, one of the names in `not_kept`, and its result brought in
/// nothing the records hold nowhere else (`Work::brought`).
fn of_tool_not_kept(work: &Work, call: HaltId, not_kept: &BTreeSet<String>) -> bool {
    !work.brought.contains(&call)
        && matches!(work.halts.get(&call), Some(Halt::Asked(Ask::Tool { name, .. })) if not_kept.contains(name))
}

fn round_entry(&(run, round): &(RunId, usize)) -> Entry {
    Entry::Round { run, round }
}

fn diverged(table: &'static str, entry: Entry, how: Divergence) -> Fault {
    Fault::Diverged { table, entry, how }
}

/// The value as JSON.
fn json<T: Serialize>(table: &'static str, value: &T) -> Result<String, Fault> {
    serde_json::to_string(value).map_err(|e| Fault::Value {
        table,
        message: e.to_string(),
    })
}

/// The value the JSON is.
fn parse<T: DeserializeOwned>(table: &'static str, text: &str) -> Result<T, Fault> {
    serde_json::from_str(text).map_err(|e| Fault::Value {
        table,
        message: e.to_string(),
    })
}

/// The name of a variant that carries no data, such as a person or a writer.
pub(crate) fn name<T: Serialize>(table: &'static str, value: &T) -> Result<String, Fault> {
    match serde_json::to_value(value) {
        Ok(serde_json::Value::String(name)) => Ok(name),
        Ok(other) => Err(Fault::Value {
            table,
            message: format!("not a name: {other}"),
        }),
        Err(e) => Err(Fault::Value {
            table,
            message: e.to_string(),
        }),
    }
}

/// The variant of this name.
pub(crate) fn from_name<T: DeserializeOwned>(table: &'static str, name: String) -> Result<T, Fault> {
    serde_json::from_value(serde_json::Value::String(name)).map_err(|e| Fault::Value {
        table,
        message: e.to_string(),
    })
}

/// The step of the migration that says whether a version holds anything: fills the tables `writes` and `written` that
/// its SQL made anew, from the rows it put aside in `writes_before_18` and `written_before_18`. Each row is carried
/// whole, with `empty` set from the content its version has, by the test the engine applies as it writes one; no row
/// is changed where it stands. The old tables are then taken out. A version with no content, or a write of a run that
/// did not finish, is a fault that says which, not a version that holds something.
pub(crate) fn fill_empty(db: &Connection) -> Result<(), Fault> {
    let mut query = db.prepare(
        "SELECT w.work, w.at, w.block, w.writer, w.matters, w.value, w.said_to, c.content FROM written_before_18 w \
         LEFT JOIN contents c ON c.work = w.work AND c.block = w.block AND c.version = w.at",
    )?;
    let mut rows = query.query([])?;
    while let Some(row) = rows.next()? {
        let (work, at, block): (i64, i64, String) = (row.get(0)?, row.get(1)?, row.get(2)?);
        let value: Option<String> = row.get(5)?;
        let content: String = row.get::<_, Option<String>>(7)?.ok_or_else(|| {
            Fault::Database(format!(
                "the migration of the writes: the content of the version of {block} written at \
                 {at} of {} is missing",
                WorkNumber(work.unsigned_abs())
            ))
        })?;
        db.execute(
            "INSERT INTO written (work, at, block, writer, matters, value, said_to, empty) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                work,
                at,
                block,
                row.get::<_, String>(3)?,
                row.get::<_, bool>(4)?,
                value,
                row.get::<_, Option<String>>(6)?,
                holds_nothing(value.as_deref(), &content)
            ],
        )?;
    }
    drop(rows);
    drop(query);
    let mut query = db.prepare(
        "SELECT w.work, w.run, w.n, w.block, w.matters, w.value, f.at, c.content FROM writes_before_18 w \
         LEFT JOIN finished f ON f.work = w.work AND f.run = w.run \
         LEFT JOIN contents c ON c.work = w.work AND c.block = w.block AND c.version = f.at",
    )?;
    let mut rows = query.query([])?;
    while let Some(row) = rows.next()? {
        let (work, run, n, block): (i64, i64, i64, String) = (row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?);
        let value: Option<String> = row.get(5)?;
        let at: i64 = row.get::<_, Option<i64>>(6)?.ok_or_else(|| {
            Fault::Database(format!(
                "the migration of the writes: the write of {block} by run {run} of {} has \
                 no finished run to take its place from",
                WorkNumber(work.unsigned_abs())
            ))
        })?;
        let content: String = row.get::<_, Option<String>>(7)?.ok_or_else(|| {
            Fault::Database(format!(
                "the migration of the writes: the content of the version of {block} written by \
                 run {run} at {at} of {} is missing",
                WorkNumber(work.unsigned_abs())
            ))
        })?;
        db.execute(
            "INSERT INTO writes (work, run, n, block, matters, value, empty) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                work,
                run,
                n,
                block,
                row.get::<_, bool>(4)?,
                value,
                holds_nothing(value.as_deref(), &content)
            ],
        )?;
    }
    drop(rows);
    drop(query);
    db.execute_batch("DROP TABLE writes_before_18; DROP TABLE written_before_18;")?;
    Ok(())
}

/// The step of the migration that keeps what the owner follows and clears: follows each work with a reply the owner had
/// not read, as of the table `owner_read` the SQL put aside as `owner_read_before_41`, and takes the table out. A reply
/// is a version a run wrote with something in it to a cell's words block after the first version written there from
/// outside with something in it, a block being a cell's words by the outline of a version of the flow the work ran on,
/// as the engine reads them, and leaving out a version whose answer says nothing, as the item window left it out of the
/// talk. The follow is an entry at the first place after the work's latest, `upgraded`, with its baseline just before
/// the earliest reply unread, so that this reply and what follows it are new. A work with no such reply is not
/// followed, and what it holds is read.
pub(crate) fn follow_what_has_unread_replies(db: &Connection) -> Result<(), Fault> {
    // The blocks the outlines of the versions of each work declare as words, and the text each cell puts its answer in
    // (`reply`) where its outline says one, that of the version the work was on last first.
    let mut words: BTreeMap<i64, BTreeSet<String>> = BTreeMap::new();
    let mut templates: BTreeMap<(i64, String), String> = BTreeMap::new();
    let mut query = db.prepare(
        "SELECT o.work, f.outline FROM on_flow o JOIN flows f ON f.version = o.version ORDER BY o.work, o.at DESC",
    )?;
    let mut found = query.query([])?;
    while let Some(row) = found.next()? {
        let (work, outline): (i64, String) = (row.get(0)?, row.get(1)?);
        let outline: serde_json::Value = parse("flows", &outline)?;
        for cell in outline["cells"].as_array().into_iter().flatten() {
            let Some(block) = cell["words"]["block"].as_str() else {
                continue;
            };
            words.entry(work).or_default().insert(block.to_string());
            let reply = (cell["words"]["writes"].as_array().into_iter().flatten())
                .find(|write| write[0].as_str() == Some("reply"))
                .and_then(|write| write[1].as_str());
            if let Some(text) = reply {
                templates
                    .entry((work, block.to_string()))
                    .or_insert_with(|| text.to_string());
            }
        }
    }
    drop(found);
    drop(query);
    for (work, blocks) in words {
        // The first version of each block written from outside with something in it: the owner's speaking to the cell.
        let mut query =
            db.prepare("SELECT block, min(at) FROM written WHERE work = ?1 AND empty = 0 GROUP BY block")?;
        let spoken: BTreeMap<String, i64> = query
            .query_map([work], |row| Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?)))?
            .collect::<Result<_, _>>()?;
        drop(query);
        let mut query = db.prepare("SELECT block, version FROM owner_read_before_41 WHERE work = ?1")?;
        let read: BTreeSet<(String, i64)> = query
            .query_map([work], |row| Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?)))?
            .collect::<Result<_, _>>()?;
        drop(query);
        let mut query = db.prepare(
            "SELECT w.block, f.at, c.content FROM writes w JOIN finished f ON f.work = w.work AND f.run = w.run \
             LEFT JOIN contents c ON c.work = w.work AND c.block = w.block AND c.version = f.at \
             WHERE w.work = ?1 AND w.empty = 0",
        )?;
        let unread = query
            .query_map([work], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, i64>(1)?,
                    row.get::<_, Option<String>>(2)?,
                ))
            })?
            .collect::<Result<Vec<_>, _>>()?
            .into_iter()
            .filter(|(block, at, _)| blocks.contains(block) && spoken.get(block).is_some_and(|spoken| at > spoken))
            .filter(|(block, at, content)| {
                let template = templates.get(&(work, block.clone())).map(String::as_str);
                content
                    .as_deref()
                    .is_some_and(|content| !answer_of(template, content).trim().is_empty())
                    && !read.contains(&(block.clone(), *at))
            })
            .map(|(_, at, _)| at)
            .min();
        drop(query);
        let Some(earliest) = unread else {
            continue;
        };
        // The place after the latest entry of the work, over the tables of the file before the talks were kept that
        // hold a place. The file is still at the schema of its time, where the halts of a run were kept in `called`.
        let latest: i64 = db.query_row(
            "SELECT max(at) FROM (\
             SELECT at FROM on_flow WHERE work = ?1 UNION ALL SELECT at FROM kept_time WHERE work = ?1 UNION ALL \
             SELECT at FROM started WHERE work = ?1 UNION ALL SELECT at FROM rounds WHERE work = ?1 UNION ALL \
             SELECT at FROM returned WHERE work = ?1 UNION ALL SELECT at FROM called WHERE work = ?1 UNION ALL \
             SELECT at FROM done WHERE work = ?1 UNION ALL SELECT at FROM held WHERE work = ?1 UNION ALL \
             SELECT at FROM finished WHERE work = ?1 UNION ALL SELECT at FROM abandoned WHERE work = ?1 UNION ALL \
             SELECT at FROM put_in WHERE work = ?1 UNION ALL SELECT at FROM hurried WHERE work = ?1 UNION ALL \
             SELECT at FROM written WHERE work = ?1 UNION ALL SELECT at FROM questions WHERE work = ?1 UNION ALL \
             SELECT at FROM answers WHERE work = ?1 UNION ALL SELECT at FROM let_go WHERE work = ?1 UNION ALL \
             SELECT at FROM pauses WHERE work = ?1 UNION ALL SELECT at FROM cancelled WHERE work = ?1 UNION ALL \
             SELECT at FROM reopened WHERE work = ?1 UNION ALL SELECT at FROM released WHERE work = ?1 UNION ALL \
             SELECT at FROM filled WHERE work = ?1 UNION ALL SELECT at FROM sessions WHERE work = ?1 UNION ALL \
             SELECT at FROM ran WHERE work = ?1 UNION ALL SELECT at FROM measured WHERE work = ?1 UNION ALL \
             SELECT at FROM left_behind WHERE work = ?1 UNION ALL SELECT at FROM pinged WHERE work = ?1 UNION ALL \
             SELECT at FROM forked WHERE work = ?1 UNION ALL SELECT at FROM pulls WHERE work = ?1 UNION ALL \
             SELECT at FROM timed WHERE work = ?1 UNION ALL SELECT at FROM short_of_time WHERE work = ?1 UNION ALL \
             SELECT at FROM owner_read_before_41 WHERE work = ?1)",
            [work],
            |row| row.get(0),
        )?;
        db.execute(
            "INSERT INTO follows (work, at, followed, cause, why, baseline) VALUES (?1, ?2, 1, 'upgraded', NULL, ?3)",
            params![work, latest + 1, earliest - 1],
        )?;
    }
    db.execute_batch("DROP TABLE owner_read_before_41;")?;
    Ok(())
}

/// The step of the migration that places each message of a talk: carries each message of the talks kept before into the
/// table that gives it a place, `item_talk_placed`, and puts that table in the place of the one kept before. The
/// messages of an item are placed after the latest entry of its work, over the tables of the file before the messages
/// were placed that hold a place, one after another in the order of their numbers. A message of an item that has no
/// work is no entry of any work, and is refused: an item is added with its work.
pub(crate) fn place_the_talks_messages(db: &Connection) -> Result<(), Fault> {
    let mut query = db.prepare(
        "SELECT t.item, (SELECT w.number FROM works w WHERE w.item = t.item) FROM item_talk t \
         GROUP BY t.item ORDER BY t.item",
    )?;
    let items: Vec<(i64, Option<i64>)> = query
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect::<Result<_, _>>()?;
    drop(query);
    for (item, work) in items {
        let Some(work) = work else {
            return Err(Fault::Value {
                table: "item_talk",
                message: format!("item {item} has a talk and no work to place its messages in"),
            });
        };
        // The file is still at the schema of its time, where the halts of a run were kept in `called`.
        let latest: Option<i64> = db.query_row(
            "SELECT max(at) FROM (\
             SELECT at FROM on_flow WHERE work = ?1 UNION ALL SELECT at FROM kept_time WHERE work = ?1 UNION ALL \
             SELECT at FROM started WHERE work = ?1 UNION ALL SELECT at FROM rounds WHERE work = ?1 UNION ALL \
             SELECT at FROM returned WHERE work = ?1 UNION ALL SELECT at FROM called WHERE work = ?1 UNION ALL \
             SELECT at FROM done WHERE work = ?1 UNION ALL SELECT at FROM held WHERE work = ?1 UNION ALL \
             SELECT at FROM finished WHERE work = ?1 UNION ALL SELECT at FROM abandoned WHERE work = ?1 UNION ALL \
             SELECT at FROM put_in WHERE work = ?1 UNION ALL SELECT at FROM hurried WHERE work = ?1 UNION ALL \
             SELECT at FROM written WHERE work = ?1 UNION ALL SELECT at FROM questions WHERE work = ?1 UNION ALL \
             SELECT at FROM answers WHERE work = ?1 UNION ALL SELECT at FROM let_go WHERE work = ?1 UNION ALL \
             SELECT at FROM pauses WHERE work = ?1 UNION ALL SELECT at FROM cancelled WHERE work = ?1 UNION ALL \
             SELECT at FROM reopened WHERE work = ?1 UNION ALL SELECT at FROM released WHERE work = ?1 UNION ALL \
             SELECT at FROM filled WHERE work = ?1 UNION ALL SELECT at FROM sessions WHERE work = ?1 UNION ALL \
             SELECT at FROM ran WHERE work = ?1 UNION ALL SELECT at FROM measured WHERE work = ?1 UNION ALL \
             SELECT at FROM left_behind WHERE work = ?1 UNION ALL SELECT at FROM pinged WHERE work = ?1 UNION ALL \
             SELECT at FROM forked WHERE work = ?1 UNION ALL SELECT at FROM pulls WHERE work = ?1 UNION ALL \
             SELECT at FROM timed WHERE work = ?1 UNION ALL SELECT at FROM short_of_time WHERE work = ?1 UNION ALL \
             SELECT at FROM follows WHERE work = ?1 UNION ALL SELECT at FROM clears WHERE work = ?1 UNION ALL \
             SELECT at FROM merged_outside WHERE work = ?1)",
            [work],
            |row| row.get(0),
        )?;
        db.execute(
            "INSERT INTO item_talk_placed (item, n, at, who, after, text, place) \
             SELECT item, n, at, who, after, text, ?2 + row_number() OVER (ORDER BY n) FROM item_talk WHERE item = ?1",
            // default: a work with no entries at all is placed after place 0, the start; an item with a talk and no
            // work is refused with a Fault.
            params![item, latest.unwrap_or(0)],
        )?;
    }
    db.execute_batch("DROP TABLE item_talk; ALTER TABLE item_talk_placed RENAME TO item_talk;")?;
    Ok(())
}

/// What a cell's answer says, out of the content the engine wrote of it as a version of the cell's words: the content is
/// the answer put in the cell's `reply` text, `{reply}` standing where the answer does, and a content that does not read
/// so is the answer whole. This is the rule the page applied when the migration was written (`driver::news`), kept
/// here as it was: a step of a migration is fixed to the rules of its time.
fn answer_of<'a>(template: Option<&str>, content: &'a str) -> &'a str {
    let Some((before, after)) = template.and_then(|text| text.split_once("{reply}")) else {
        return content;
    };
    (content.strip_prefix(before))
        .and_then(|rest| rest.strip_suffix(after))
        // default: a content that does not read as the cell's reply template is the answer whole, as the doc says the
        // rule was.
        .unwrap_or(content)
}
