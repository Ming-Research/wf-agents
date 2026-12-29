//! A work's entries, table by table: each list and each map of a [`Work`] is a table, read back in the order the
//! list or the map has.

use std::collections::{BTreeMap, BTreeSet};
use std::ops::Bound::{Excluded, Included, Unbounded};
use std::sync::{Arc, OnceLock};

use decide::records::{CallProgress, OwnerWaitWithdrawal, SlotHold};
use decide::{
    Abandoned, Answered, BlockId, CallsLine, CellId, Cleared, Done, Ending, FailedAs, Finished, Follow, FollowCause,
    Gathered, HaltId, Halted, Heard, Held, Hurried, LetGo, List, Map, MergeSent, MergeSettled, OutsideMerge, Pause,
    PutIn, Questioned, Reach, ReadMark, Returned, Round, RunId, Seq, Started, Write, Written, holds_nothing,
};
use rusqlite::types::ToSql;
use rusqlite::{Connection, OptionalExtension, Row, params, params_from_iter};
use serde::Serialize;
use serde::de::DeserializeOwned;
use work::observations::Observations;
use work::remark::Awaits;
use work::talk::{ItemAnswer, ItemWithdrawal};
use work::timed::{
    Base, Job, MachineName, MeasuredRow, MeasuredRule, MeasuredSlice, NamedTest, Picked, Reading, Short, ShortHow,
    ShortOfTime, Source, Status, Step, Test,
};
use work::{
    Acted, Ask, BeganOn, EndAsked, Filled, ForkBegan, ForkPaid, Forked, Halt, KeptTime, Keyed, LaunchId, LeftBehind,
    LotCheck, LotChecked, LotOutcome, MadeAgain, MeasureCancelled, Measured, Measures, Merged, Moment, Observed,
    OnFlow, Pinged, Pulled, Queried, QueryOutcome, Ran, RanAs, RanOn, Remark, Restore, Restored, SaidSession, Session,
    Spent, Talked, Time, Timed, Took, Work,
};
use work::{HELD_RESULT_BYTES, Text, TextKey};

use crate::texts::TextsAt;
use crate::{Divergence, Entry, Fault, WorkNumber, cached, execute};

/// The columns of a table that hold what a [`Took`] holds, in the order [`took_at`] reads them and [`took_params`] gives
/// them: every table that keeps what a call took has these, so that a kind of token is added to them in one place.
macro_rules! took_columns {
    () => {
        "usd_micros, uncached_tokens, cache_written_tokens, cached_tokens, output_tokens, unpriced, uncounted, \
         cache_written_long_tokens"
    };
}

/// Everything kept of the work, its long texts left in the store where `source` reads them.
pub(crate) fn load(db: &Connection, work: WorkNumber, source: Option<&TextsAt>) -> Result<Work, Fault> {
    read(db, work, Part::Whole, source)
}

/// What is kept of the work at the places from `from` up to `to`, not including it ([`Part::Places`]).
pub(crate) fn part(db: &Connection, work: WorkNumber, from: Seq, to: Seq) -> Result<Work, Fault> {
    read(db, work, Part::Places { from, to }, None)
}

/// Which rows of a work a read takes.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Part {
    /// Every row.
    Whole,
    /// The rows where each table of the work ends in the store ([`End`]): of a table kept by place, the row of its
    /// latest place; of a map kept in the order its keys came, the row kept last; of the rows that belong to a row of
    /// another table, those of that table's row where it ends. Each is found by a search of an index, so that what is
    /// read does not grow with the work.
    Ends,
    /// The rows at the places from `from` up to `to`, not including it, each table's as its [`Placed`] says: of a table
    /// kept by place, its rows at those places; of the rows that belong to a row of another table, those of its rows
    /// at those places, a call's result with the call's answer; of a map kept by a round, the rows of each run with a
    /// round that began or ended there; of what each call is, the calls made there. Each is found by a search of an
    /// index by place, so that what is read grows with the rows at the places asked for, and with the rounds of each
    /// run that has one there, not with the work.
    Places { from: Seq, to: Seq },
}

impl Part {
    /// What the query of this part is bound to: the work's number, and for a part by place, where it begins and where
    /// it ends.
    fn values(self, work: u64) -> Vec<u64> {
        match self {
            Part::Whole | Part::Ends => vec![work],
            Part::Places { from, to } => vec![work, from.0, to.0],
        }
    }
}

/// Where the rows of a table of a work lie by place, as a read of [`Part::Places`] takes them.
#[derive(Clone, Copy)]
enum Placed {
    /// The row's own column of this name holds its place.
    Own(&'static str),
    /// The row belongs to the row of `table` it names by `column`, placed by its own `at`.
    Of { column: &'static str, table: &'static str },
    /// The row is kept by a run and a round: it lies wherever a round of its run began or ended.
    Round,
    /// The row is kept by a call: it lies where the call was made.
    Call,
}

impl Placed {
    /// The condition of a query that takes the rows at the places `?2` up to `?3`, of the work `?1`, each found by a
    /// search of an index by place.
    fn condition(self) -> String {
        let at = "at >= ?2 AND at < ?3";
        match self {
            Placed::Own(column) => format!("{column} >= ?2 AND {column} < ?3"),
            Placed::Of { column, table } => {
                format!("{column} IN (SELECT {column} FROM {table} WHERE work = ?1 AND {at})")
            }
            Placed::Round => format!(
                "run IN (SELECT run FROM rounds WHERE work = ?1 AND {at} \
                 UNION SELECT run FROM returned WHERE work = ?1 AND {at})"
            ),
            Placed::Call => format!("halt IN (SELECT halt FROM halted WHERE work = ?1 AND {at})"),
        }
    }
}

/// Where the rows of a table of a work end, as a read of [`Part::Ends`] takes them, and where they lie by place, as a
/// read of [`Part::Places`] takes them.
#[derive(Clone, Copy)]
enum End {
    /// The rows whose `column` holds what that column holds in the row of `table` with the latest value of `by`; lying
    /// by place as `placed` says.
    Row {
        column: &'static str,
        table: &'static str,
        by: &'static str,
        placed: Placed,
    },
    /// The latest message of the talk of the work's item; its messages lie by their places in the work.
    Talk,
}

impl End {
    /// The row of the latest place of the table, its column `at`.
    const fn at(table: &'static str) -> End {
        End::Row {
            column: "at",
            table,
            by: "at",
            placed: Placed::Own("at"),
        }
    }

    /// The row of the latest value of this column of the table, which holds the row's place.
    const fn latest(table: &'static str, column: &'static str) -> End {
        End::Row {
            column,
            table,
            by: column,
            placed: Placed::Own(column),
        }
    }

    /// The rows that belong to the latest row of the table by place, by this column, which both hold.
    const fn of(column: &'static str, table: &'static str) -> End {
        End::Row {
            column,
            table,
            by: "at",
            placed: Placed::Of { column, table },
        }
    }

    /// The row kept last of a map the table keeps in the order its keys came, its rows lying by place as `placed` says.
    const fn kept(table: &'static str, placed: Placed) -> End {
        End::Row {
            column: "rowid",
            table,
            by: "rowid",
            placed,
        }
    }

    /// The column of its own the table's rows are ordered by, where a read of [`Part::Places`] finds them by another
    /// table: a map kept in the order its keys came, or the observations in the order they were numbered. None of a
    /// table whose rows a part finds by their own place, and of the rows that belong to a row of another table, whose
    /// order is no index of their own.
    fn ordered_apart(self) -> Option<&'static str> {
        match self {
            End::Row { column, by, placed, .. } if column == by && !matches!(placed, Placed::Own(_)) => Some(by),
            End::Row { .. } | End::Talk => None,
        }
    }

    /// The condition of a query that takes the rows at the places `?2` up to `?3` ([`Placed`]).
    fn places(self) -> String {
        match self {
            End::Row { placed, .. } => placed.condition(),
            End::Talk => "t.place >= ?2 AND t.place < ?3".to_string(),
        }
    }

    /// The condition of a query that takes the rows where the table ends: the latest row is found by a search of the
    /// index of the table that orders the work's rows by `by`, as one row.
    fn condition(self) -> String {
        match self {
            End::Row { column, table, by, .. } => {
                format!("{column} = (SELECT {column} FROM {table} WHERE work = ?1 ORDER BY {by} DESC LIMIT 1)")
            }
            End::Talk => {
                "t.place = (SELECT place FROM item_talk WHERE item = w.item ORDER BY place DESC LIMIT 1)".to_string()
            }
        }
    }
}

/// The query of the rows of a table of a work, for each part ([`Part`]): the query of the whole, or that query also
/// asking, after its first condition, which is on the work (`?1`), for the rows where the table ends, or for those at the
/// places asked for (`?2` up to `?3`). The text of a part is built at the first read of that part and kept, as the
/// queries are fixed text: a read builds none.
struct Query {
    whole: &'static str,
    end: End,
    ends: OnceLock<String>,
    places: OnceLock<String>,
}

impl Query {
    const fn new(whole: &'static str, end: End) -> Query {
        Query {
            whole,
            end,
            ends: OnceLock::new(),
            places: OnceLock::new(),
        }
    }

    /// The text of the query for the part.
    fn of(&self, part: Part) -> &str {
        match part {
            Part::Whole => self.whole,
            Part::Ends => self.ends.get_or_init(|| {
                #[cfg(test)]
                crate::tests::BUILT.with(|built| built.set(built.get() + 1));
                self.whole
                    .replacen("?1", &format!("?1 AND {}", self.end.condition()), 1)
            }),
            Part::Places { .. } => self.places.get_or_init(|| {
                #[cfg(test)]
                crate::tests::BUILT.with(|built| built.set(built.get() + 1));
                let query = self.whole.replacen("?1", &format!("?1 AND {}", self.end.places()), 1);
                // A table whose rows are placed by what they are kept by is searched by that, and the few rows found
                // are sorted in the order they came: ordered by the index of that order, the read would visit every
                // row of the work.
                match self.end.ordered_apart() {
                    Some(by) => {
                        let order = format!("ORDER BY {by}");
                        debug_assert!(query.contains(&order), "{query} is ordered by {by}");
                        query.replacen(&order, &format!("ORDER BY +{by}"), 1)
                    }
                    None => query,
                }
            }),
        }
    }
}

/// The text of the query of a table's rows for the part (`$part`), from the query of the whole (`$sql`) and where the
/// table ends (`$end`): each use of the macro holds a [`Query`] of its own, which keeps the text it built.
macro_rules! query {
    ($part:expr, $sql:expr, $end:expr $(,)?) => {{
        static QUERY: Query = Query::new($sql, $end);
        QUERY.of($part)
    }};
}

/// What the store keeps of the work, as the part says: the whole, or where each of its tables ends.
fn read(db: &Connection, work: WorkNumber, part: Part, source: Option<&TextsAt>) -> Result<Work, Fault> {
    let values = part.values(work.0);
    let mut out = Work::default();
    let r = &mut out.records;

    let mut basis: BTreeMap<RunId, BTreeMap<BlockId, Option<Seq>>> = BTreeMap::new();
    for (run, block, version) in rows(
        db,
        query!(
            part,
            "SELECT run, block, version FROM basis WHERE work = ?1",
            End::of("run", "started"),
        ),
        &values,
        |row| {
            Ok((
                RunId(row.get(0)?),
                BlockId(row.get(1)?),
                row.get::<_, Option<u64>>(2)?.map(Seq),
            ))
        },
    )? {
        basis.entry(run).or_default().insert(block, version);
    }
    let started = rows(
        db,
        query!(
            part,
            "SELECT at, run, cell, because FROM started WHERE work = ?1 ORDER BY at",
            End::at("started"),
        ),
        &values,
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
        r.push_started(Started {
            run,
            cell,
            at,
            because: parse("started", &because)?,
            // default: a run with no rows of basis has no basis, which is a legal list.
            basis: basis.remove(&run).unwrap_or_default(),
        });
    }

    r.extend_rounds(rows(
        db,
        query!(
            part,
            "SELECT at, run FROM rounds WHERE work = ?1 ORDER BY at",
            End::at("rounds"),
        ),
        &values,
        |row| {
            Ok(Round {
                at: Seq(row.get(0)?),
                run: RunId(row.get(1)?),
            })
        },
    )?);
    let returned = rows(
        db,
        query!(
            part,
            "SELECT at, run, calls_allowed, calls_samples, calls_whole_flow, ended, failure, obstacle, stopped_after_ms \
             FROM returned WHERE work = ?1 ORDER BY at",
            End::at("returned"),
        ),
        &values,
        |row| {
            let allowed: Option<u32> = row.get(2)?;
            let samples: Option<u32> = row.get(3)?;
            let whole_flow: Option<bool> = row.get(4)?;
            let returned = Returned {
                at: Seq(row.get(0)?),
                run: RunId(row.get(1)?),
                ended: Ending::CameBack,
                calls_line: match (allowed, samples, whole_flow) {
                    (Some(allowed), Some(samples), Some(whole_flow)) => Some(CallsLine {
                        allowed,
                        samples,
                        whole_flow,
                    }),
                    // default: the schema holds the three null together, which no line is.
                    _ => None,
                },
                failed: None,
            };
            let failed = (
                row.get::<_, Option<String>>(6)?,
                row.get::<_, Option<String>>(7)?,
                row.get::<_, Option<u64>>(8)?,
            );
            Ok((returned, row.get::<_, String>(5)?, failed))
        },
    )?;
    r.extend_returned(
        (returned.into_iter())
            .map(|(returned, ended, failed)| {
                let failed = failed_as(failed)?;
                match Ending::named(&ended) {
                    Some(ended) => Ok(Returned {
                        ended,
                        failed,
                        ..returned
                    }),
                    None => Err(Fault::Value {
                        table: "returned",
                        message: format!("{ended:?} is no way a round ends"),
                    }),
                }
            })
            .collect::<Result<Vec<_>, _>>()?,
    );

    let called = rows(
        db,
        query!(
            part,
            "SELECT at, halt, run, who FROM halted WHERE work = ?1 ORDER BY at",
            End::at("halted"),
        ),
        &values,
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
        r.push_halted(Halted {
            halt: call,
            run,
            on,
            at,
        });
    }

    r.extend_done(rows(
        db,
        query!(
            part,
            "SELECT at, halt FROM done WHERE work = ?1 ORDER BY at",
            End::at("done")
        ),
        &values,
        |row| {
            Ok(Done {
                at: Seq(row.get(0)?),
                halt: HaltId(row.get(1)?),
            })
        },
    )?);

    let held = rows(
        db,
        query!(
            part,
            "SELECT at, halt, wait, obstacle FROM held WHERE work = ?1 ORDER BY at",
            End::at("held"),
        ),
        &values,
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
        r.push_held(Held {
            halt: call,
            wait,
            at,
            obstacle,
        });
    }

    let mut writes: BTreeMap<RunId, Vec<Write>> = BTreeMap::new();
    for (run, write) in rows(
        db,
        query!(
            part,
            "SELECT run, block, matters, value, empty FROM writes WHERE work = ?1 ORDER BY run, n",
            End::of("run", "finished"),
        ),
        &values,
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
        query!(
            part,
            "SELECT at, run, dealt_with, waits_for, waits_for_questions FROM finished WHERE work = ?1 ORDER BY at",
            End::at("finished"),
        ),
        &values,
        |row| {
            Ok((
                Seq(row.get(0)?),
                RunId(row.get(1)?),
                row.get::<_, Option<String>>(2)?,
                row.get::<_, Option<String>>(3)?,
                row.get::<_, Option<String>>(4)?,
            ))
        },
    )?;
    for (at, run, dealt_with, waits_for, waits_for_questions) in finished {
        // default: a finish with no rows of writes wrote nothing, which is a legal list.
        let writes = writes.remove(&run).unwrap_or_default();
        let dealt_with = dealt_with.map(|names| parse("finished", &names)).transpose()?;
        r.push_finished(Finished {
            run,
            at,
            writes,
            dealt_with,
            waits_for: waits_for.map(BlockId),
            waits_for_questions: waits_for_questions.map(|names| parse("finished", &names)).transpose()?,
        });
    }

    r.extend_abandoned(rows(
        db,
        query!(
            part,
            "SELECT at, run, guarded, why FROM abandoned WHERE work = ?1 ORDER BY at",
            End::at("abandoned"),
        ),
        &values,
        |row| {
            Ok(Abandoned {
                at: Seq(row.get(0)?),
                run: RunId(row.get(1)?),
                guarded: row.get(2)?,
                why: row.get(3)?,
            })
        },
    )?);

    r.extend_put_in(rows(
        db,
        query!(
            part,
            "SELECT at, run, block, version, adopted_main FROM put_in WHERE work = ?1 ORDER BY at",
            End::at("put_in"),
        ),
        &values,
        |row| {
            Ok(PutIn {
                adopted_main: row.get(4)?,
                at: Seq(row.get(0)?),
                run: RunId(row.get(1)?),
                block: BlockId(row.get(2)?),
                version: Seq(row.get(3)?),
            })
        },
    )?);

    r.extend_hurried(rows(
        db,
        query!(
            part,
            "SELECT at, run, block, version FROM hurried WHERE work = ?1 ORDER BY at",
            End::at("hurried"),
        ),
        &values,
        |row| {
            Ok(Hurried {
                at: Seq(row.get(0)?),
                run: RunId(row.get(1)?),
                block: BlockId(row.get(2)?),
                version: Seq(row.get(3)?),
            })
        },
    )?);

    let written = rows(
        db,
        query!(
            part,
            "SELECT at, block, writer, matters, value, said_to, empty, message_sender, message_recipient FROM written WHERE work = ?1 ORDER BY at",
            End::at("written"),
        ),
        &values,
        |row| {
            Ok((
                Seq(row.get(0)?),
                BlockId(row.get(1)?),
                row.get::<_, String>(2)?,
                row.get::<_, bool>(3)?,
                row.get::<_, Option<String>>(4)?,
                row.get::<_, Option<String>>(5)?.map(CellId),
                row.get::<_, bool>(6)?,
                row.get::<_, Option<String>>(7)?,
                row.get::<_, Option<String>>(8)?,
            ))
        },
    )?;
    for (at, block, writer, matters, value, said_to, empty, sender, recipient) in written {
        r.push_written(Written {
            block,
            by: from_name("written", writer)?,
            matters,
            value,
            empty,
            said_to,
            exchange: sender
                .zip(recipient)
                .map(|(sender, recipient)| decide::Exchange { sender, recipient }),
            at,
        });
    }

    r.extend_questions(rows(
        db,
        query!(
            part,
            "SELECT at, name, cell, run, engine, waits, withdrawn FROM questions WHERE work = ?1 ORDER BY at",
            End::at("questions"),
        ),
        &values,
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
    )?);
    r.extend_answers(rows(
        db,
        query!(
            part,
            "SELECT at, question, version, option, why FROM answers WHERE work = ?1 ORDER BY at",
            End::at("answers"),
        ),
        &values,
        |row| {
            Ok(Answered {
                at: Seq(row.get(0)?),
                question: row.get(1)?,
                version: Seq(row.get(2)?),
                option: row.get(3)?,
                why: row.get(4)?,
            })
        },
    )?);

    r.extend_let_go(rows(
        db,
        query!(
            part,
            "SELECT at, cell FROM let_go WHERE work = ?1 ORDER BY at",
            End::at("let_go"),
        ),
        &values,
        |row| {
            Ok(LetGo {
                at: Seq(row.get(0)?),
                cell: CellId(row.get(1)?),
            })
        },
    )?);
    r.extend_exchange_releases(rows(
        db,
        query!(
            part,
            "SELECT at, sender, recipient, version FROM exchange_releases WHERE work = ?1 ORDER BY at",
            End::at("exchange_releases"),
        ),
        &values,
        |row| {
            Ok(decide::ExchangeRelease {
                at: Seq(row.get(0)?),
                wait: decide::ExchangeWait {
                    pair: decide::Exchange {
                        sender: row.get(1)?,
                        recipient: row.get(2)?,
                    },
                    version: Seq(row.get(3)?),
                },
            })
        },
    )?);
    let follows = rows(
        db,
        query!(
            part,
            "SELECT at, followed, cause, why, baseline FROM follows WHERE work = ?1 ORDER BY at",
            End::at("follows"),
        ),
        &values,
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
        r.push_follows(Follow {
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
        query!(
            part,
            "SELECT at, upto, reaches FROM clears WHERE work = ?1 ORDER BY at",
            End::at("clears"),
        ),
        &values,
        |row| Ok((Seq(row.get(0)?), Seq(row.get(1)?), row.get::<_, String>(2)?)),
    )?;
    for (at, upto, reach) in clears {
        r.push_clears(Cleared {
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
        query!(
            part,
            "SELECT at, kind, block, reply_at, talk, read FROM read_marks WHERE work = ?1 ORDER BY at",
            End::at("read_marks"),
        ),
        &values,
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
        r.push_read_marks(ReadMark { at, of, read });
    }
    let pauses = rows(
        db,
        query!(
            part,
            "SELECT at, paused, pauser, why, batch, waits_on_owner FROM pauses WHERE work = ?1 ORDER BY at",
            End::at("pauses"),
        ),
        &values,
        |row| {
            Ok((
                Seq(row.get(0)?),
                row.get::<_, bool>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, Option<String>>(3)?,
                row.get::<_, Option<u64>>(4)?,
                row.get::<_, bool>(5)?,
            ))
        },
    )?;
    let waits = rows(
        db,
        query!(
            part,
            "SELECT at, item FROM pause_waits WHERE work = ?1 ORDER BY at, item",
            End::at("pauses"),
        ),
        &values,
        |row| Ok((Seq(row.get(0)?), row.get::<_, u64>(1)?)),
    )?;
    for (at, paused, pauser, why, batch, waits_on_owner) in pauses {
        r.push_pauses(Pause {
            paused,
            at,
            by: from_name("pauses", pauser)?,
            why,
            waits_for: (waits.iter())
                .filter(|(of, _)| *of == at)
                .map(|(_, item)| *item)
                .collect(),
            batch,
            waits_on_owner,
        });
    }
    let withdrawals = rows(
        db,
        query!(
            part,
            "SELECT at, pause, item_question FROM owner_wait_withdrawals WHERE work = ?1 ORDER BY at",
            End::at("owner_wait_withdrawals"),
        ),
        &values,
        |row| {
            Ok(OwnerWaitWithdrawal {
                at: Seq(row.get(0)?),
                pause: Seq(row.get(1)?),
                item_question: row.get(2)?,
            })
        },
    )?;
    r.extend_owner_wait_withdrawals(withdrawals);
    let cancels = rows(
        db,
        query!(
            part,
            "SELECT at, why FROM cancelled WHERE work = ?1 ORDER BY at",
            End::at("cancelled"),
        ),
        &values,
        |row| Ok((Seq(row.get(0)?), row.get::<_, Option<String>>(1)?)),
    )?;
    for (at, why) in cancels {
        r.push_cancels(at);
        if let Some(why) = why {
            out.why_cancelled.insert(at, why);
        }
    }
    r.extend_outside_merges(rows(
        db,
        query!(
            part,
            "SELECT at, pull, why FROM merged_outside WHERE work = ?1 ORDER BY at",
            End::at("merged_outside"),
        ),
        &values,
        |row| {
            Ok(OutsideMerge {
                at: Seq(row.get(0)?),
                pull: row.get(1)?,
                why: row.get(2)?,
            })
        },
    )?);
    let reopens = rows(
        db,
        query!(
            part,
            "SELECT at, why FROM reopened WHERE work = ?1 ORDER BY at",
            End::at("reopened"),
        ),
        &values,
        |row| Ok((Seq(row.get(0)?), row.get::<_, String>(1)?)),
    )?;
    for (at, why) in reopens {
        r.push_reopens(at);
        out.why_reopened.insert(at, why);
    }
    r.extend_releases(rows(
        db,
        query!(
            part,
            "SELECT at FROM released WHERE work = ?1 ORDER BY at",
            End::at("released"),
        ),
        &values,
        |row| Ok(Seq(row.get(0)?)),
    )?);

    // Of a long text that is left in the store only its length is read.
    let sql = match source {
        Some(_) => query!(
            part,
            "SELECT block, version, octet_length(content), NULL FROM contents WHERE work = ?1",
            End::latest("contents", "version"),
        ),
        None => query!(
            part,
            "SELECT block, version, octet_length(content), content FROM contents WHERE work = ?1",
            End::latest("contents", "version"),
        ),
    };
    out.contents = rows(db, sql, &values, |row| {
        Ok((
            (BlockId(row.get(0)?), Seq(row.get(1)?)),
            row.get::<_, usize>(2)?,
            row.get::<_, Option<String>>(3)?,
        ))
    })?
    .into_iter()
    .map(|(key, len, content)| {
        let text = match (content, source) {
            (None, Some(source)) => {
                let named = TextKey::Version {
                    work: work.0,
                    block: key.0.clone(),
                    at: key.1,
                };
                Text::stored(named, len, source.clone())
            }
            // default: a row read without its text is left to the store above, so none here is an empty text.
            (content, _) => Text::from(content.unwrap_or_default()),
        };
        (key, text)
    })
    .collect();

    // The maps a work keeps in the order their keys came are read in the order the store kept them, which is that order
    // ([`work::Keyed`]): what a save writes after is found where the store holds the key it kept last.
    for (round, given) in rows(
        db,
        query!(
            part,
            "SELECT run, round, given FROM given WHERE work = ?1 ORDER BY rowid",
            End::kept("given", Placed::Round),
        ),
        &values,
        |row| Ok(((RunId(row.get(0)?), row.get(1)?), row.get::<_, String>(2)?)),
    )? {
        out.given.insert(round, parse("given", &given)?);
    }
    let filled = rows(
        db,
        query!(
            part,
            "SELECT at, run, round, attempt, filled FROM filled WHERE work = ?1 ORDER BY at",
            End::at("filled"),
        ),
        &values,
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
    for (round, back) in rows(
        db,
        query!(
            part,
            "SELECT run, round, back FROM back WHERE work = ?1 ORDER BY rowid",
            End::kept("back", Placed::Round),
        ),
        &values,
        |row| Ok(((RunId(row.get(0)?), row.get(1)?), row.get::<_, String>(2)?)),
    )? {
        let back = parse::<work::Back>("back", &back)?;
        if let Some(source) = source {
            for (index, text) in back.texts().enumerate() {
                let named = TextKey::Handed {
                    work: work.0,
                    run: round.0,
                    round: round.1,
                    index,
                };
                text.stow(named, source.clone());
            }
        }
        out.back.insert(round, Arc::new(back));
    }
    for (at, question) in rows(
        db,
        query!(
            part,
            "SELECT at, question FROM asked_at_finish WHERE work = ?1",
            End::at("asked_at_finish"),
        ),
        &values,
        |row| Ok((Seq(row.get(0)?), row.get::<_, String>(1)?)),
    )? {
        out.asked_at_finish.insert(at, parse("asked_at_finish", &question)?);
    }

    for (call, what) in rows(
        db,
        query!(
            part,
            "SELECT halt, what FROM halts WHERE work = ?1 ORDER BY rowid",
            End::kept("halts", Placed::Call),
        ),
        &values,
        |row| Ok((HaltId(row.get(0)?), row.get::<_, String>(1)?)),
    )? {
        out.halts.insert(call, parse("halts", &what)?);
    }
    // A call's result is kept where the call had it, which may be long after it was made.
    const ANSWERED: End = End::kept(
        "results",
        Placed::Of {
            column: "halt",
            table: "done",
        },
    );
    let sql = match source {
        // A short result is held: it may say where its text is, which its readers parse.
        Some(_) => query!(
            part,
            concat!(
                "SELECT halt, octet_length(result), CASE WHEN octet_length(result) <= ",
                work::held_result_bytes!(),
                " THEN result END FROM results WHERE work = ?1 ORDER BY rowid"
            ),
            ANSWERED,
        ),
        None => query!(
            part,
            "SELECT halt, octet_length(result), result FROM results WHERE work = ?1 ORDER BY rowid",
            ANSWERED,
        ),
    };
    out.results = rows(db, sql, &values, |row| {
        Ok((
            HaltId(row.get(0)?),
            row.get::<_, usize>(1)?,
            row.get::<_, Option<String>>(2)?,
        ))
    })?
    .into_iter()
    .map(|(call, len, result)| {
        let text = match (result, source) {
            (None, Some(source)) => Text::stored(TextKey::Result { work: work.0, call }, len, source.clone()),
            // default: a row read without its text is left to the store above, so none here is an empty text.
            (result, _) => Text::from(result.unwrap_or_default()),
        };
        (call, text)
    })
    .collect();
    out.made_again = rows(
        db,
        query!(
            part,
            "SELECT at, halt FROM made_again WHERE work = ?1 ORDER BY at",
            End::at("made_again"),
        ),
        &values,
        |row| {
            Ok(MadeAgain {
                at: Seq(row.get(0)?),
                halt: HaltId(row.get(1)?),
            })
        },
    )?
    .into();
    out.measures_cancelled = rows(
        db,
        query!(
            part,
            "SELECT at, call, place FROM measure_cancelled WHERE work = ?1 ORDER BY at",
            End::at("measure_cancelled"),
        ),
        &values,
        |row| {
            Ok(MeasureCancelled {
                at: Seq(row.get(0)?),
                call: HaltId(row.get(1)?),
                place: row.get(2)?,
            })
        },
    )?
    .into();
    out.end_asked = rows(
        db,
        query!(
            part,
            "SELECT at, run, round FROM end_asked WHERE work = ?1 ORDER BY at",
            End::at("end_asked"),
        ),
        &values,
        |row| {
            Ok(EndAsked {
                at: Seq(row.get(0)?),
                run: RunId(row.get(1)?),
                round: row.get(2)?,
            })
        },
    )?
    .into();

    for (call, first) in rows(
        db,
        query!(
            part,
            "SELECT halt, first_asked FROM tool_calls WHERE work = ?1 AND first_asked IS NOT NULL ORDER BY rowid",
            End::kept("tool_calls", Placed::Call),
        ),
        &values,
        |row| Ok((HaltId(row.get(0)?), HaltId(row.get(1)?))),
    )? {
        out.first_asked.insert(call, first);
    }
    out.query_outcomes = rows(
        db,
        query!(
            part,
            "SELECT at, halt, failed, reads FROM query_outcomes WHERE work = ?1 ORDER BY at",
            End::at("query_outcomes"),
        ),
        &values,
        |row| {
            Ok(Queried {
                at: Seq(row.get(0)?),
                halt: HaltId(row.get(1)?),
                outcome: QueryOutcome {
                    failed: row.get(2)?,
                    reads: row.get(3)?,
                },
            })
        },
    )?
    .into();

    out.spent = rows(
        db,
        query!(
            part,
            concat!(
                "SELECT run, round, ",
                took_columns!(),
                ", context_tokens, compactions FROM spent WHERE work = ?1 ORDER BY rowid"
            ),
            End::kept("spent", Placed::Round),
        ),
        &values,
        |row| {
            let spent = Spent {
                took: took_at(row, 2)?,
                context_tokens: row.get(10)?,
                compactions: row.get(11)?,
            };
            Ok(((RunId(row.get(0)?), row.get(1)?), spent))
        },
    )?
    .into_iter()
    .collect();
    out.waited = rows(
        db,
        query!(
            part,
            "SELECT run, round, millis FROM waited WHERE work = ?1 ORDER BY rowid",
            End::kept("waited", Placed::Round),
        ),
        &values,
        |row| Ok(((RunId(row.get(0)?), row.get(1)?), row.get(2)?)),
    )?
    .into_iter()
    .collect();

    out.sessions = rows(
        db,
        query!(
            part,
            "SELECT at, line, why FROM sessions WHERE work = ?1 ORDER BY at",
            End::at("sessions"),
        ),
        &values,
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
        query!(
            part,
            "SELECT at, run, round, attempt, level, model, effort, directory, account, program FROM ran \
             WHERE work = ?1 ORDER BY at",
            End::at("ran"),
        ),
        &values,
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
    )?
    .into();
    for (measured, before) in rows(
        db,
        query!(
            part,
            "SELECT at, run, round, attempt, input_tokens, cache_read_tokens, cache_written_tokens, thinking_tokens, \
             turns, model_calls, first_read, first_context, added, given, before, received, crossed, priced, \
             compacted_first FROM measured WHERE work = ?1 ORDER BY at",
            End::at("measured"),
        ),
        &values,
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
        query!(
            part,
            "SELECT at, run, round, attempt, id FROM said_sessions WHERE work = ?1 ORDER BY at",
            End::at("said_sessions"),
        ),
        &values,
        |row| {
            Ok(SaidSession {
                at: Seq(row.get(0)?),
                run: RunId(row.get(1)?),
                round: row.get(2)?,
                attempt: row.get(3)?,
                id: row.get(4)?,
            })
        },
    )?
    .into();
    for (at, of, processes) in rows(
        db,
        query!(
            part,
            "SELECT at, of, processes FROM left_behind WHERE work = ?1 ORDER BY at",
            End::at("left_behind"),
        ),
        &values,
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
        query!(
            part,
            concat!(
                "SELECT at, line, session, ",
                took_columns!(),
                ", context_tokens, compactions, failed, program, model, account FROM pinged WHERE work = ?1 ORDER BY at"
            ),
            End::at("pinged"),
        ),
        &values,
        |row| {
            Ok(Pinged {
                at: Seq(row.get(0)?),
                line: row.get(1)?,
                session: row.get(2)?,
                spent: Spent {
                    took: took_at(row, 3)?,
                    context_tokens: row.get(11)?,
                    compactions: row.get(12)?,
                },
                failed: row.get(13)?,
                on: ran_as_at(row, 14)?,
            })
        },
    )?
    .into();
    for (mut fork, reading) in rows(
        db,
        query!(
            part,
            "SELECT at, run, round, n, reading, payer FROM fork_began WHERE work = ?1 ORDER BY at",
            End::at("fork_began"),
        ),
        &values,
        |row| {
            Ok((
                ForkBegan {
                    at: Seq(row.get(0)?),
                    run: RunId(row.get(1)?),
                    round: row.get(2)?,
                    n: row.get(3)?,
                    payer: row.get(5)?,
                    reading: None,
                },
                row.get::<_, Option<String>>(4)?,
            ))
        },
    )? {
        fork.reading = reading.as_deref().map(|text| parse("fork_began", text)).transpose()?;
        out.fork_began.push(fork);
    }
    out.began_on = rows(
        db,
        query!(
            part,
            "SELECT at, run, round, head FROM began_on WHERE work = ?1 ORDER BY at",
            End::at("began_on"),
        ),
        &values,
        |row| {
            Ok(BeganOn {
                at: Seq(row.get(0)?),
                run: RunId(row.get(1)?),
                round: row.get(2)?,
                head: row.get(3)?,
            })
        },
    )?
    .into();
    out.main_conflicts = rows(
        db,
        query!(
            part,
            "SELECT at, run, main, files FROM main_conflicts WHERE work = ?1 ORDER BY at",
            End::at("main_conflicts"),
        ),
        &values,
        |row| {
            Ok((
                Seq(row.get(0)?),
                RunId(row.get(1)?),
                row.get::<_, String>(2)?,
                row.get::<_, String>(3)?,
            ))
        },
    )?
    .into_iter()
    .map(|(at, run, main, files)| {
        Ok::<_, Fault>(work::MainConflict {
            at,
            run,
            main,
            files: parse("main_conflicts", &files)?,
        })
    })
    .collect::<Result<Vec<_>, _>>()?
    .into();
    out.restores = rows(
        db,
        query!(
            part,
            "SELECT at, run, round, began, agents, files FROM restores WHERE work = ?1 ORDER BY at",
            End::at("restores"),
        ),
        &values,
        |row| {
            Ok((
                Seq(row.get(0)?),
                RunId(row.get(1)?),
                row.get(2)?,
                row.get::<_, Option<String>>(3)?,
                row.get::<_, Option<String>>(4)?,
                row.get::<_, String>(5)?,
            ))
        },
    )?
    .into_iter()
    .map(|(at, run, round, began, agents, files)| {
        Ok::<_, Fault>(Restore {
            at,
            run,
            round,
            began,
            agents,
            files: parse("restores", &files)?,
        })
    })
    .collect::<Result<Vec<Restore>, _>>()?
    .into();
    out.restored = rows(
        db,
        query!(
            part,
            "SELECT at, of_at, outcome FROM restored WHERE work = ?1 ORDER BY at",
            End::at("restored"),
        ),
        &values,
        |row| Ok((Seq(row.get(0)?), Seq(row.get(1)?), row.get::<_, String>(2)?)),
    )?
    .into_iter()
    .map(|(at, of, outcome)| {
        Ok::<_, Fault>(Restored {
            at,
            of,
            outcome: parse("restored", &outcome)?,
        })
    })
    .collect::<Result<Vec<Restored>, _>>()?
    .into();
    for (at, run, round, operation) in rows(
        db,
        query!(
            part,
            "SELECT at, run, round, operation FROM check_ci WHERE work = ?1 ORDER BY at",
            End::at("check_ci"),
        ),
        &values,
        |row| {
            Ok((
                Seq(row.get(0)?),
                RunId(row.get(1)?),
                row.get(2)?,
                row.get::<_, String>(3)?,
            ))
        },
    )? {
        out.keep_check_ci(work::CheckCi {
            at,
            run,
            round,
            operation: parse("check_ci", &operation)?,
        });
    }
    for (at, call, repository, run, state) in rows(
        db,
        query!(
            part,
            "SELECT at, call, repository, run, state FROM workflow_cancellations WHERE work = ?1 ORDER BY at",
            End::at("workflow_cancellations"),
        ),
        &values,
        |row| {
            Ok((
                Seq(row.get(0)?),
                HaltId(row.get(1)?),
                row.get(2)?,
                row.get(3)?,
                row.get::<_, String>(4)?,
            ))
        },
    )? {
        let state: work::WorkflowCancelState = parse("workflow_cancellations", &state)?;
        let key = work::WorkflowCancelKey { call, repository, run };
        out.workflow_cancellations
            .insert((key, state.answered()), work::WorkflowCancellation { at, state });
    }
    for (mut fork, reading) in rows(
        db,
        query!(
            part,
            concat!(
                "SELECT at, run, round, ",
                took_columns!(),
                ", reading, payer, program, model, account FROM forked WHERE work = ?1 ORDER BY at"
            ),
            End::at("forked"),
        ),
        &values,
        |row| {
            Ok((
                Forked {
                    at: Seq(row.get(0)?),
                    run: RunId(row.get(1)?),
                    round: row.get(2)?,
                    took: took_at(row, 3)?,
                    payer: row.get(12)?,
                    reading: None,
                    on: ran_as_at(row, 13)?,
                },
                row.get::<_, Option<String>>(11)?,
            ))
        },
    )? {
        fork.reading = reading.as_deref().map(|text| parse("forked", text)).transpose()?;
        out.forked.push(fork);
    }
    out.paid = rows(
        db,
        query!(
            part,
            concat!(
                "SELECT at, forked_work, run, round, ",
                took_columns!(),
                ", program, model, account FROM fork_paid WHERE work = ?1 ORDER BY at"
            ),
            End::at("fork_paid"),
        ),
        &values,
        |row| {
            Ok(ForkPaid {
                at: Seq(row.get(0)?),
                of: row.get(1)?,
                run: RunId(row.get(2)?),
                round: row.get(3)?,
                took: took_at(row, 4)?,
                on: ran_as_at(row, 12)?,
            })
        },
    )?
    .into();
    out.merges = rows(
        db,
        query!(
            part,
            "SELECT at, checked, commit_id FROM merges WHERE work = ?1 ORDER BY at",
            End::at("merges"),
        ),
        &values,
        |row| {
            Ok(Merged {
                at: Seq(row.get(0)?),
                checked: row.get(1)?,
                commit: row.get(2)?,
            })
        },
    )?
    .into();
    let lot_checks = rows(
        db,
        query!(
            part,
            "SELECT at, run, works, commit_id, judged, outcome, red, steps FROM lot_checks WHERE work = ?1 ORDER BY at",
            End::at("lot_checks"),
        ),
        &values,
        |row| {
            Ok((
                (Seq(row.get(0)?), RunId(row.get(1)?), row.get::<_, String>(2)?),
                (row.get::<_, String>(3)?, row.get::<_, String>(4)?),
                (
                    row.get::<_, String>(5)?,
                    row.get::<_, Option<u64>>(6)?,
                    row.get::<_, u32>(7)?,
                ),
            ))
        },
    )?;
    for ((at, run, works), (commit, judged), (outcome, red, steps)) in lot_checks {
        let fault = |message: String| Fault::Value {
            table: "lot_checks",
            message,
        };
        let works = (works.split(' '))
            .map(|work| {
                work.parse::<u64>()
                    .map_err(|_| fault(format!("{works:?} is no list of works")))
            })
            .collect::<Result<Vec<u64>, Fault>>()?;
        let outcome = match (outcome.as_str(), red) {
            ("passed", None) => LotOutcome::Passed,
            ("held", None) => LotOutcome::Held,
            ("failed", Some(red)) => LotOutcome::Failed { red },
            (other, _) => {
                return Err(fault(format!(
                    "{other:?} with the red work {red:?} is no outcome of a lot"
                )));
            }
        };
        let check = LotCheck {
            run,
            works,
            commit,
            judged,
            outcome,
            steps,
        };
        out.records.push_lot_checks(LotChecked { at, check });
    }
    out.records.extend_merge_sent(rows(
        db,
        query!(
            part,
            "SELECT at, pull, checked FROM merge_sent WHERE work = ?1 ORDER BY at",
            End::at("merge_sent"),
        ),
        &values,
        |row| {
            Ok(MergeSent {
                at: Seq(row.get(0)?),
                pull: row.get(1)?,
                checked: row.get(2)?,
            })
        },
    )?);
    out.records.extend_merge_settled(rows(
        db,
        query!(
            part,
            "SELECT at, sent, landed FROM merge_settled WHERE work = ?1 ORDER BY at",
            End::at("merge_settled"),
        ),
        &values,
        |row| {
            Ok(MergeSettled {
                at: Seq(row.get(0)?),
                sent: Seq(row.get(1)?),
                landed: row.get(2)?,
            })
        },
    )?);
    out.records.extend_slot_holds(rows(
        db,
        query!(
            part,
            "SELECT at, holds FROM slot_holds WHERE work = ?1 ORDER BY at",
            End::at("slot_holds"),
        ),
        &values,
        |row| {
            Ok(SlotHold {
                at: Seq(row.get(0)?),
                holds: row.get(1)?,
            })
        },
    )?);
    for (at, evidence) in rows(
        db,
        query!(
            part,
            "SELECT at, evidence FROM call_progress WHERE work = ?1 ORDER BY at",
            End::at("call_progress"),
        ),
        &values,
        |row| Ok((Seq(row.get(0)?), row.get::<_, String>(1)?)),
    )? {
        out.records.push_call_progress(CallProgress {
            at,
            evidence: parse("call_progress", &evidence)?,
        });
    }
    out.records.extend_gathered(rows(
        db,
        query!(
            part,
            "SELECT at, cell FROM gathered WHERE work = ?1 ORDER BY at",
            End::at("gathered"),
        ),
        &values,
        |row| {
            Ok(Gathered {
                at: Seq(row.get(0)?),
                cell: CellId(row.get(1)?),
            })
        },
    )?);
    out.pulls = rows(
        db,
        query!(
            part,
            "SELECT at, number, url FROM pulls WHERE work = ?1 ORDER BY at",
            End::at("pulls"),
        ),
        &values,
        |row| {
            Ok(Pulled {
                at: Seq(row.get(0)?),
                number: row.get(1)?,
                url: row.get(2)?,
            })
        },
    )?
    .into();
    let runs = rows(
        db,
        query!(
            part,
            "SELECT at, asking, source, commit_id, workflow, again, base_commit, base_time, base_work, measure, \
             picked_machine, picked_why, slice, run_id FROM timed WHERE work = ?1 ORDER BY at",
            End::at("timed"),
        ),
        &values,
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
                row.get::<_, Option<u64>>(13)?,
            ))
        },
    )?;
    let mut jobs: BTreeMap<Seq, Vec<Job>> = BTreeMap::new();
    for (at, job) in rows(
        db,
        query!(
            part,
            "SELECT at, name, millis, queued_millis, passed, named_check, machine, runner, created_at, failed_step, \
             cut_off, stopped_step FROM timed_jobs WHERE work = ?1 ORDER BY at, name",
            End::at("timed"),
        ),
        &values,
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
                    failed_step: row.get(9)?,
                    cut_off: row.get(10)?,
                    stopped_step: row.get(11)?,
                },
            ))
        },
    )? {
        jobs.entry(at).or_default().push(job);
    }
    let mut tests: BTreeMap<Seq, Vec<Test>> = BTreeMap::new();
    for (at, test) in rows(
        db,
        query!(
            part,
            "SELECT t.at, n.unit, n.name, t.passed, t.millis, m.name, t.over_line FROM timed_tests t \
             JOIN tests_ever_reported n ON n.test = t.test LEFT JOIN machines m ON m.machine = t.machine \
             WHERE t.work = ?1 ORDER BY t.at, n.unit, n.name",
            End::at("timed"),
        ),
        &values,
        |row| {
            Ok((
                Seq(row.get(0)?),
                Test {
                    test: NamedTest::of(row.get_ref(1)?.as_str()?, row.get_ref(2)?.as_str()?),
                    passed: row.get(3)?,
                    millis: row.get(4)?,
                    machine: row.get_ref(5)?.as_str_or_null()?.map(MachineName::of),
                    over_line: row.get(6)?,
                },
            ))
        },
    )? {
        tests.entry(at).or_default().push(test);
    }
    // A work's readings are held for as long as the engine runs, so their lists keep no spare room.
    tests.values_mut().for_each(Vec::shrink_to_fit);
    let mut steps: BTreeMap<Seq, Vec<Step>> = BTreeMap::new();
    for (at, step) in rows(
        db,
        query!(
            part,
            "SELECT r.at, t.command, t.step, t.unit, m.name, t.millis, t.job, t.job_passed, t.status FROM timed_steps t \
             JOIN timed r ON r.reading = t.reading LEFT JOIN machines m ON m.machine = t.machine \
             WHERE r.work = ?1 ORDER BY r.at, t.command, t.step, t.unit, m.name",
            End::at("timed"),
        ),
        &values,
        |row| {
            Ok((
                Seq(row.get(0)?),
                Step {
                    command: row.get(1)?,
                    step: row.get(2)?,
                    unit: row.get(3)?,
                    machine: row.get(4)?,
                    millis: row.get(5)?,
                    job: row.get(6)?,
                    job_passed: row.get(7)?,
                    status: crate::main_readings::status_of(row, 8)?,
                },
            ))
        },
    )? {
        steps.entry(at).or_default().push(step);
    }
    let mut slices: BTreeMap<Seq, MeasuredSlice> = BTreeMap::new();
    for (at, slice) in rows(
        db,
        query!(
            part,
            "SELECT at, names, reference, twin, too_long_ms, metrics FROM measurement_slices \
             CROSS JOIN measurement_columns ON list = columns WHERE work = ?1 ORDER BY at",
            End::at("timed"),
        ),
        &values,
        |row| {
            let rule = match row.get::<_, Option<String>>(2)? {
                Some(reference) => Some(MeasuredRule {
                    reference,
                    twin: row.get(3)?,
                    too_long_ms: row.get(4)?,
                    metrics: row.get(5)?,
                }),
                None => None,
            };
            Ok((Seq(row.get(0)?), (row.get::<_, String>(1)?, rule)))
        },
    )? {
        let (names, rule) = slice;
        let columns = serde_json::from_str(&names).map_err(|error| Fault::Value {
            table: "measurement_columns",
            message: format!("{names:?} is no list of names: {error}"),
        })?;
        let rows = Vec::new();
        slices.insert(at, MeasuredSlice { columns, rows, rule });
    }
    for (at, measured_row) in rows(
        db,
        query!(
            part,
            "SELECT at, side, round, piece, took, cells FROM measurement_rows WHERE work = ?1 ORDER BY at, line",
            End::at("timed"),
        ),
        &values,
        |row| {
            Ok((
                Seq(row.get(0)?),
                MeasuredRow {
                    side: row.get(1)?,
                    round: row.get(2)?,
                    piece: row.get(3)?,
                    took: row.get::<_, f64>(4)?.to_bits(),
                    cells: row.get(5)?,
                },
            ))
        },
    )? {
        let slice = slices.get_mut(&at).ok_or_else(|| Fault::Value {
            table: "measurement_rows",
            message: format!("a row at place {} has no slice", at.0),
        })?;
        slice.rows.push(measured_row);
    }
    for (at, asking, source, commit, workflow, again, base, base_work, measure, picked, slice, run) in runs {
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
                run,
                // default: a timed entry with no row of `measurement_slices` took no rows.
                measured_slice: slices.remove(&at),
            },
        });
    }
    let mut short: BTreeMap<Seq, Vec<Short>> = BTreeMap::new();
    for (at, name, how, millis) in rows(
        db,
        query!(
            part,
            "SELECT at, name, how, millis FROM short_tests WHERE work = ?1 ORDER BY at, n",
            End::at("short_of_time"),
        ),
        &values,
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
        query!(
            part,
            "SELECT at, call, budget FROM short_of_time WHERE work = ?1 ORDER BY at",
            End::at("short_of_time"),
        ),
        &values,
        |row| {
            Ok(ShortOfTime {
                at: Seq(row.get(0)?),
                call: HaltId(row.get(1)?),
                budget: row.get(2)?,
                tests: Vec::new(),
            })
        },
    )?
    .into();
    for s in &mut out.short_of_time {
        // default: a short-of-time entry with no rows of tests has none, which is a legal list.
        s.tests = short.remove(&s.at).unwrap_or_default();
    }
    out.flows = rows(
        db,
        query!(
            part,
            "SELECT at, version FROM on_flow WHERE work = ?1 ORDER BY at",
            End::at("on_flow"),
        ),
        &values,
        |row| {
            Ok(OnFlow {
                at: Seq(row.get(0)?),
                version: row.get(1)?,
            })
        },
    )?
    .into();
    let kept_time = rows(
        db,
        query!(
            part,
            "SELECT at, stretches, turn, separated FROM kept_time WHERE work = ?1 ORDER BY at",
            End::at("kept_time"),
        ),
        &values,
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
        query!(
            part,
            "SELECT place, time, launch, applied FROM moments WHERE work = ?1 ORDER BY place",
            End::latest("moments", "place"),
        ),
        &values,
        |row| {
            Ok(Moment {
                from: Seq(row.get(0)?),
                at: Time(row.get(1)?),
                launch: row.get::<_, Option<u64>>(2)?.map(LaunchId),
                applied: row.get::<_, Option<u64>>(3)?,
            })
        },
    )?
    .into();
    // Who did each thing a person did, by the place its moment begins at.
    let acted = rows(
        db,
        query!(
            part,
            "SELECT place, by, why FROM acted WHERE work = ?1 ORDER BY place",
            End::latest("acted", "place"),
        ),
        &values,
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
        query!(
            part,
            "SELECT t.place, t.n, t.who, t.after, t.text, t.recipient, t.question FROM item_talk t \
             JOIN works w ON w.item = t.item \
             WHERE w.number = ?1 ORDER BY t.n",
            End::Talk,
        ),
        &values,
        |row| {
            Ok((
                Seq(row.get(0)?),
                row.get::<_, u64>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, u64>(3)?,
                row.get::<_, String>(4)?,
                row.get::<_, String>(5)?,
                row.get::<_, Option<String>>(6)?,
            ))
        },
    )?;
    for (at, n, who, after, text, to, question) in talked {
        work::talk::keep_message(
            &mut out,
            Talked {
                at,
                n,
                who: crate::talks::who_of(&who)?,
                to: crate::talks::who_of(&to)?,
                after,
                text,
                question: question.as_deref().map(|text| parse("item_talk", text)).transpose()?,
            },
        );
    }
    for answer in rows(
        db,
        query!(
            part,
            "SELECT at, message, version, option FROM item_talk_answers WHERE work = ?1 ORDER BY at",
            End::at("item_talk_answers"),
        ),
        &values,
        |row| {
            Ok(ItemAnswer {
                at: Seq(row.get(0)?),
                message: row.get(1)?,
                version: row.get(2)?,
                option: row.get(3)?,
            })
        },
    )? {
        work::talk::keep_answer(&mut out, answer);
    }
    for withdrawal in rows(
        db,
        query!(
            part,
            "SELECT at, message, reason FROM item_talk_withdrawals WHERE work = ?1 ORDER BY at",
            End::at("item_talk_withdrawals"),
        ),
        &values,
        |row| {
            Ok(ItemWithdrawal {
                at: Seq(row.get(0)?),
                message: row.get(1)?,
                reason: row.get(2)?,
            })
        },
    )? {
        work::talk::keep_withdrawal(&mut out, withdrawal);
    }
    for (at, question, version, text, reservation, awaits) in rows(
        db,
        query!(
            part,
            "SELECT at, question, version, text, reservation, awaits FROM remarks WHERE work = ?1 ORDER BY at",
            End::at("remarks"),
        ),
        &values,
        |row| {
            Ok((
                row.get(0)?,
                row.get(1)?,
                row.get(2)?,
                row.get(3)?,
                row.get::<_, Option<String>>(4)?,
                row.get::<_, Option<String>>(5)?,
            ))
        },
    )? {
        work::remark::keep(
            &mut out,
            Remark {
                at: Seq(at),
                question,
                version: Seq(version),
                text,
                reservation: reservation.map(|kind| from_name("remarks", kind)).transpose()?,
                awaits: awaits.map(awaited).transpose()?,
            },
        );
    }
    for (at, item, version, remark, change) in rows(
        db,
        query!(
            part,
            "SELECT at, item, version, remark, change FROM wait_wakes WHERE work = ?1 ORDER BY at",
            End::at("wait_wakes"),
        ),
        &values,
        |row| {
            Ok((
                row.get(0)?,
                row.get(1)?,
                row.get(2)?,
                row.get(3)?,
                row.get::<_, String>(4)?,
            ))
        },
    )? {
        work::remark::keep_wake(
            &mut out,
            work::remark::Wake {
                at: Seq(at),
                mark: work::remark::WaitMark {
                    item,
                    version: Seq(version),
                    remark: Seq(remark),
                },
                change: parse("wait_wakes", &change)?,
            },
        );
    }
    // In the order they were kept, which their numbers keep.
    let observed = rows(
        db,
        query!(
            part,
            "SELECT run, round, n FROM observations WHERE work = ?1 ORDER BY number",
            End::Row {
                column: "number",
                table: "observations",
                by: "number",
                placed: Placed::Of {
                    column: "run",
                    table: "finished",
                },
            },
        ),
        &values,
        |row| {
            Ok(Observed {
                run: RunId(row.get(0)?),
                round: row.get(1)?,
                n: row.get(2)?,
            })
        },
    )?
    .into();
    out.observed = if part == Part::Whole {
        Observations::restore(observed, &out).map_err(|o| missing_observation_text(work, &o))?
    } else {
        Observations::for_part(observed)
    };
    // Every entry has a time, as readers of the work take it: where one has none, it would be read as when nothing
    // happened or as now. Where each table ends, each entry is the latest of its table, and the moment that covers it
    // may be an earlier one.
    if part == Part::Whole
        && let Some(at) = out.untimed()
    {
        return Err(Fault::Value {
            table: "moments",
            message: format!("the entry at place {} of {work} has no moment that covers it", at.0),
        });
    }
    if part == Part::Whole {
        for release in out.records.exchange_releases.iter() {
            check_exchange(&out, release)?;
        }
    }
    Ok(out)
}

/// A release only authorizes the exchange named on the pending input.
/// A read of the last row of each table alone may lack either reference.
fn check_exchange(work: &Work, release: &decide::ExchangeRelease) -> Result<(), Fault> {
    let input = release.wait.version;
    let written = &work.records.written;
    let pos = written.partition_point_held(|e| e.at < input);
    if !written
        .get(pos)
        .is_some_and(|e| e.at == input && e.exchange.as_ref() == Some(&release.wait.pair))
    {
        return Err(Fault::Value {
            table: "exchange_releases",
            message: format!("no matching message at place {}", input.0),
        });
    }
    if !work
        .acted_for(release.at)
        .is_some_and(|act| act.by.is_owner_or_overseer())
    {
        return Err(Fault::Value {
            table: "exchange_releases",
            message: format!("no owner or overseer release at place {}", release.at.0),
        });
    }
    Ok(())
}

/// Keeps what the given work has that the store does not hold yet, but the text of a result of a call of a tool that
/// `not_kept` names that brought in nothing the records hold nowhere else, which the work holds in memory alone (crate
/// `work`, module `made_again`); or, where the given work lacks the entry a table of the store ends with or holds it
/// otherwise, keeps nothing and says where. Everything is checked before anything is written.
///
/// Of what the store holds it reads only where each table of the work ends ([`Part::Ends`]), and of the given work only
/// what comes after that, so that a work that never ends is saved at the same cost however long its history (principle
/// what-grows-is-read-in-bounded-parts): of a list kept by place, what comes after the entry of the table's latest
/// place; of a map kept by place, after that place; of a map whose keys are no place, which the work keeps in the order
/// its keys came ([`work::Keyed`]), after the key the store kept last. The given work only adds to what it held, so
/// that what comes after where the store ends is all it has that the store lacks, and an entry before then is not
/// looked at (decision a-save-writes-what-comes-after-where-the-store-ends): in memory the engine changes no entry once
/// added; a reading of a move of the flow renames the cells and blocks entries name, and the store is read through the
/// same readings; and the results the driver takes out of a work are those the store never keeps.
///
/// Says whether it kept a cancel or a reopen, which may change which dependency is the main one.
pub(crate) fn save(
    db: &Connection,
    work: WorkNumber,
    given: &Work,
    not_kept: &BTreeSet<String>,
    source: Option<&TextsAt>,
    wrote: &mut Vec<(TextKey, Text)>,
) -> Result<bool, Fault> {
    let w = work.0;
    // What the store holds where each table ends is read as the given work was, through the readings of its moves, so
    // that like is compared with like: the store keeps every name as it was recorded. That costs as many readings as
    // the work's flow has moved, each over what the store holds where its tables end, and not the work's history.
    let mut held = read(db, work, Part::Ends, source)?;
    held.read_as(&given.readings);
    let (h, g) = (&held.records, &given.records);

    let started = after("started", &h.started, &g.started, |e| e.at)?;
    let rounds = after("rounds", &h.rounds, &g.rounds, |e| e.at)?;
    let returned = after("returned", &h.returned, &g.returned, |e| e.at)?;
    let called = after("halted", &h.halted, &g.halted, |e| e.at)?;
    let done = after("done", &h.done, &g.done, |e| e.at)?;
    let held_calls = after("held", &h.held, &g.held, |e| e.at)?;
    let finished = after("finished", &h.finished, &g.finished, |e| e.at)?;
    let abandoned = after("abandoned", &h.abandoned, &g.abandoned, |e| e.at)?;
    let put_in = after("put_in", &h.put_in, &g.put_in, |e| e.at)?;
    let hurried = after("hurried", &h.hurried, &g.hurried, |e| e.at)?;
    let written = after("written", &h.written, &g.written, |e| e.at)?;
    let questions = after("questions", &h.questions, &g.questions, |e| e.at)?;
    let answers = after("answers", &h.answers, &g.answers, |e| e.at)?;
    let let_go = after("let_go", &h.let_go, &g.let_go, |e| e.at)?;
    let exchange_releases = after("exchange_releases", &h.exchange_releases, &g.exchange_releases, |e| {
        e.at
    })?;
    let pauses = after("pauses", &h.pauses, &g.pauses, |e| e.at)?;
    let withdrawals = after(
        "owner_wait_withdrawals",
        &h.owner_wait_withdrawals,
        &g.owner_wait_withdrawals,
        |e| e.at,
    )?;
    let follows = after("follows", &h.follows, &g.follows, |e| e.at)?;
    let clears = after("clears", &h.clears, &g.clears, |e| e.at)?;
    let read_marks = after("read_marks", &h.read_marks, &g.read_marks, |e| e.at)?;
    let outside_merges = after("merged_outside", &h.outside_merges, &g.outside_merges, |e| e.at)?;
    // A cancel and a reopen are kept with why, which is theirs as much as their place.
    let cancels = with_why(
        "cancelled",
        (&h.cancels, &held.why_cancelled),
        (&g.cancels, &given.why_cancelled),
    )?;
    let reopens = with_why(
        "reopened",
        (&h.reopens, &held.why_reopened),
        (&g.reopens, &given.why_reopened),
    )?;
    let cancelled_or_reopened = !cancels.is_empty() || !reopens.is_empty();
    let releases = after("released", &h.releases, &g.releases, |at| *at)?;
    let contents = contents_after(&held.contents, &given.contents)?;
    let given_rounds = after_key("given", &held.given, &given.given, round_entry)?;
    let filled = after("filled", &held.filled, &given.filled, |f| f.at)?;
    let back = after_key("back", &held.back, &given.back, round_entry)?;
    let asked_at_finish = placed_after("asked_at_finish", &held.asked_at_finish, &given.asked_at_finish)?;
    let calls = after_key("halts", &held.halts, &given.halts, |c| Entry::Halt(*c))?;
    let results = after_key("results", &held.results, &given.results, |c| Entry::Halt(*c))?;
    let results = (results.into_iter()).filter(|(call, _)| !of_tool_not_kept(given, **call, not_kept));
    let check_ci = after_key("check_ci", &held.check_ci, &given.check_ci, |(_, at)| Entry::At(*at))?;
    let workflow_cancellations = after_key(
        "workflow_cancellations",
        &held.workflow_cancellations,
        &given.workflow_cancellations,
        |(key, _)| Entry::Halt(key.call),
    )?;
    let made_again = after("made_again", &held.made_again, &given.made_again, |m| m.at)?;
    let end_asked = after("end_asked", &held.end_asked, &given.end_asked, |e| e.at)?;
    let measures_cancelled = after(
        "measure_cancelled",
        &held.measures_cancelled,
        &given.measures_cancelled,
        |e| e.at,
    )?;
    let query_outcomes = after("query_outcomes", &held.query_outcomes, &given.query_outcomes, |q| q.at)?;
    let spent = after_key("spent", &held.spent, &given.spent, round_entry)?;
    let waited = after_key("waited", &held.waited, &given.waited, round_entry)?;
    let moments = after("moments", &held.moments, &given.moments, |m| m.from)?;
    let acted = placed_after("acted", &held.acted, &given.acted)?;
    let sessions = after("sessions", &held.sessions, &given.sessions, |s| s.at)?;
    let ran = after("ran", &held.ran, &given.ran, |r| r.at)?;
    let observed = observed_after(held.observed.positions(), given.observed.positions())?;
    let measured = after("measured", &held.measured, &given.measured, |m| m.at)?;
    let left_behind = after("left_behind", &held.left_behind, &given.left_behind, |l| l.at)?;
    let said_sessions = after("said_sessions", &held.said_sessions, &given.said_sessions, |s| s.at)?;
    let pinged = after("pinged", &held.pinged, &given.pinged, |p| p.at)?;
    let fork_began = after("fork_began", &held.fork_began, &given.fork_began, |f| f.at)?;
    let began_on = after("began_on", &held.began_on, &given.began_on, |b| b.at)?;
    let main_conflicts = after("main_conflicts", &held.main_conflicts, &given.main_conflicts, |c| c.at)?;
    let restores = after("restores", &held.restores, &given.restores, |r| r.at)?;
    let restored = after("restored", &held.restored, &given.restored, |r| r.at)?;
    let forked = after("forked", &held.forked, &given.forked, |f| f.at)?;
    let paid = after("fork_paid", &held.paid, &given.paid, |p| p.at)?;
    let pulls = after("pulls", &held.pulls, &given.pulls, |p| p.at)?;
    let merges = after("merges", &held.merges, &given.merges, |m| m.at)?;
    let lot_checks = after("lot_checks", &h.lot_checks, &g.lot_checks, |c| c.at)?;
    let merge_sent = after("merge_sent", &h.merge_sent, &g.merge_sent, |m| m.at)?;
    let merge_settled = after("merge_settled", &h.merge_settled, &g.merge_settled, |m| m.at)?;
    let slot_holds = after("slot_holds", &h.slot_holds, &g.slot_holds, |s| s.at)?;
    let gathered = after("gathered", &h.gathered, &g.gathered, |e| e.at)?;
    let call_progress = after("call_progress", &h.call_progress, &g.call_progress, |e| e.at)?;
    let timed = after("timed", &held.timed, &given.timed, |t| t.at)?;
    let short_of_time = after("short_of_time", &held.short_of_time, &given.short_of_time, |s| s.at)?;
    let on_flow = after("on_flow", &held.flows, &given.flows, |f| f.at)?;
    let kept_time = after("kept_time", &held.kept_time, &given.kept_time, |k| k.at)?;
    let wait_wakes = after("wait_wakes", &held.wait_wakes, &given.wait_wakes, |r| r.at)?;
    let remarks = after("remarks", &held.remarks, &given.remarks, |r| r.at)?;
    let talked = after("item_talk", &held.talked, &given.talked, |t| t.at)?;
    let item_answers = after("item_talk_answers", &held.item_answers, &given.item_answers, |answer| {
        answer.at
    })?;
    let item_withdrawals = after(
        "item_talk_withdrawals",
        &held.item_withdrawals,
        &given.item_withdrawals,
        |withdrawal| withdrawal.at,
    )?;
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
            "INSERT INTO returned (work, at, run, calls_allowed, calls_samples, calls_whole_flow, ended, failure, \
             obstacle, stopped_after_ms) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
            params![
                w,
                e.at.0,
                e.run.0,
                e.calls_line.map(|l| l.allowed),
                e.calls_line.map(|l| l.samples),
                e.calls_line.map(|l| l.whole_flow),
                e.ended.as_str(),
                e.failed.map(|f| name("returned", &f.failure)).transpose()?,
                (e.failed.and_then(|f| f.obstacle))
                    .map(|obstacle| name("returned", &obstacle))
                    .transpose()?,
                e.failed.and_then(|f| f.stopped_after_ms),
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
        let waits_for_questions = (f.waits_for_questions.as_ref())
            .map(|names| json("finished", names))
            .transpose()?;
        execute(
            db,
            "INSERT INTO finished (work, at, run, dealt_with, waits_for, waits_for_questions) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![w, f.at.0, f.run.0, dealt_with, waits_for, waits_for_questions],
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
            "INSERT INTO abandoned (work, at, run, guarded, why) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![w, a.at.0, a.run.0, a.guarded, a.why],
        )?;
    }
    for d in put_in {
        execute(
            db,
            "INSERT INTO put_in (work, at, run, block, version, adopted_main) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![w, d.at.0, d.run.0, d.block.0, d.version.0, d.adopted_main],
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
            "INSERT INTO written (work, at, block, writer, matters, value, said_to, empty, message_sender, message_recipient) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
            params![
                w,
                e.at.0,
                e.block.0,
                writer,
                e.matters,
                e.value,
                e.said_to.as_ref().map(|c| c.0.as_str()),
                e.empty,
                e.exchange.as_ref().map(|p| p.sender.as_str()),
                e.exchange.as_ref().map(|p| p.recipient.as_str())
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
    for wake in wait_wakes {
        execute(
            db,
            "INSERT INTO wait_wakes (work, at, item, version, remark, change) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                w,
                wake.at.0,
                wake.mark.item,
                wake.mark.version.0,
                wake.mark.remark.0,
                json("wait_wakes", &wake.change)?
            ],
        )?;
    }
    for r in remarks {
        let reservation = r.reservation.as_ref().map(|kind| name("remarks", kind)).transpose()?;
        let awaits = r.awaits.as_ref().map(crate::awaits_words);
        execute(
            db,
            "INSERT INTO remarks (work, at, question, version, text, reservation, awaits) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![w, r.at.0, r.question, r.version.0, r.text, reservation, awaits],
        )?;
    }
    for e in let_go {
        execute(
            db,
            "INSERT INTO let_go (work, at, cell) VALUES (?1, ?2, ?3)",
            params![w, e.at.0, e.cell.0],
        )?;
    }
    for e in exchange_releases {
        check_exchange(given, e)?;
        execute(
            db,
            "INSERT INTO exchange_releases (work, at, sender, recipient, version) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![w, e.at.0, e.wait.pair.sender, e.wait.pair.recipient, e.wait.version.0],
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
            "INSERT INTO pauses (work, at, paused, pauser, why, batch, waits_on_owner) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![w, e.at.0, e.paused, pauser, e.why, e.batch, e.waits_on_owner],
        )?;
        for item in &e.waits_for {
            execute(
                db,
                "INSERT INTO pause_waits (work, at, item) VALUES (?1, ?2, ?3)",
                params![w, e.at.0, item],
            )?;
        }
    }
    for e in withdrawals {
        execute(
            db,
            "INSERT INTO owner_wait_withdrawals (work, at, pause, item_question) VALUES (?1, ?2, ?3, ?4)",
            params![w, e.at.0, e.pause.0, e.item_question],
        )?;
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
            params![w, block.0, version.0, &*read_text("contents", content)?],
        )?;
        let named = TextKey::Version {
            work: w,
            block: block.clone(),
            at: *version,
        };
        wrote.push((named, content.clone()));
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
            params![w, run.0, round, json("back", &**what)?],
        )?;
        for (index, text) in what.texts().enumerate() {
            let named = TextKey::Handed {
                work: w,
                run: *run,
                round: *round,
                index,
            };
            wrote.push((named, text.clone()));
        }
    }
    // Each observation after what came back, which it names, with its text, and numbered by the store as it is kept.
    for o in observed {
        let text = work::observations::text(given, o).ok_or_else(|| missing_observation_text(work, o))?;
        execute(
            db,
            "INSERT INTO observations (work, run, round, n, text) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![w, o.run.0, o.round, o.n, text],
        )?;
    }
    for (call, what) in calls {
        execute(
            db,
            "INSERT INTO halts (work, halt, what) VALUES (?1, ?2, ?3)",
            params![w, call.0, json("halts", what)?],
        )?;
        if let Halt::Asked(Ask::Tool { name, .. }) = what {
            execute(
                db,
                "INSERT INTO tool_calls (work, halt, tool, first_asked) VALUES (?1, ?2, ?3, ?4)",
                params![
                    w,
                    call.0,
                    tool_name(name),
                    given.first_asked.get(call).map(|first| first.0)
                ],
            )?;
        }
    }
    for (call, result) in results {
        execute(
            db,
            "INSERT INTO results (work, halt, result) VALUES (?1, ?2, ?3)",
            params![w, call.0, &*read_text("results", result)?],
        )?;
        if result.len() > HELD_RESULT_BYTES {
            wrote.push((TextKey::Result { work: w, call: *call }, result.clone()));
        }
    }
    for m in made_again {
        execute(
            db,
            "INSERT INTO made_again (work, at, halt) VALUES (?1, ?2, ?3)",
            params![w, m.at.0, m.halt.0],
        )?;
    }
    for e in measures_cancelled {
        execute(
            db,
            "INSERT INTO measure_cancelled (work, at, call, place) VALUES (?1, ?2, ?3, ?4)",
            params![w, e.at.0, e.call.0, e.place],
        )?;
    }
    for e in end_asked {
        execute(
            db,
            "INSERT INTO end_asked (work, at, run, round) VALUES (?1, ?2, ?3, ?4)",
            params![w, e.at.0, e.run.0, e.round],
        )?;
    }
    for q in query_outcomes {
        execute(
            db,
            "INSERT INTO query_outcomes (work, at, halt, failed, reads) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![w, q.at.0, q.halt.0, q.outcome.failed, q.outcome.reads],
        )?;
    }
    for ((run, round), s) in spent {
        execute(
            db,
            concat!(
                "INSERT INTO spent (work, run, round, ",
                took_columns!(),
                ", context_tokens, compactions) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)"
            ),
            params_from_iter(
                [&w as &dyn ToSql, &run.0, &round]
                    .into_iter()
                    .chain(took_params(&s.took))
                    .chain([&s.context_tokens as &dyn ToSql, &s.compactions]),
            ),
        )?;
    }
    for ((run, round), millis) in waited {
        execute(
            db,
            "INSERT INTO waited (work, run, round, millis) VALUES (?1, ?2, ?3, ?4)",
            params![w, run.0, round, millis],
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
        let on = ran_as_params(&p.on);
        execute(
            db,
            concat!(
                "INSERT INTO pinged (work, at, line, session, ",
                took_columns!(),
                ", context_tokens, compactions, failed, program, model, account) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18)"
            ),
            params_from_iter(
                [&w as &dyn ToSql, &p.at.0, &p.line, &p.session]
                    .into_iter()
                    .chain(took_params(&s.took))
                    .chain([&s.context_tokens as &dyn ToSql, &s.compactions, &p.failed])
                    .chain(on.iter().map(|value| value.as_ref())),
            ),
        )?;
    }
    for f in fork_began {
        let reading = f
            .reading
            .as_ref()
            .map(|reading| json("fork_began", reading))
            .transpose()?;
        execute(
            db,
            "INSERT INTO fork_began (work, at, run, round, n, reading, payer) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![w, f.at.0, f.run.0, f.round, f.n, reading, f.payer],
        )?;
    }
    for b in began_on {
        execute(
            db,
            "INSERT INTO began_on (work, at, run, round, head) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![w, b.at.0, b.run.0, b.round, b.head],
        )?;
    }
    for c in main_conflicts {
        let files = json("main_conflicts", &c.files)?;
        execute(
            db,
            "INSERT INTO main_conflicts (work, at, run, main, files) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![w, c.at.0, c.run.0, c.main, files],
        )?;
    }
    for r in restores {
        let files = json("restores", &r.files)?;
        execute(
            db,
            "INSERT INTO restores (work, at, run, round, began, agents, files) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![w, r.at.0, r.run.0, r.round, r.began, r.agents, files],
        )?;
    }
    for r in restored {
        let outcome = json("restored", &r.outcome)?;
        execute(
            db,
            "INSERT INTO restored (work, at, of_at, outcome) VALUES (?1, ?2, ?3, ?4)",
            params![w, r.at.0, r.of.0, outcome],
        )?;
    }
    for f in forked {
        let reading = f.reading.as_ref().map(|reading| json("forked", reading)).transpose()?;
        let on = ran_as_params(&f.on);
        execute(
            db,
            concat!(
                "INSERT INTO forked (work, at, run, round, ",
                took_columns!(),
                ", reading, payer, program, model, account) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17)"
            ),
            params_from_iter(
                [&w as &dyn ToSql, &f.at.0, &f.run.0, &f.round]
                    .into_iter()
                    .chain(took_params(&f.took))
                    .chain([&reading as &dyn ToSql, &f.payer])
                    .chain(on.iter().map(|value| value.as_ref())),
            ),
        )?;
    }
    for p in paid {
        let on = ran_as_params(&p.on);
        execute(
            db,
            concat!(
                "INSERT INTO fork_paid (work, at, forked_work, run, round, ",
                took_columns!(),
                ", program, model, account) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16)"
            ),
            params_from_iter(
                [&w as &dyn ToSql, &p.at.0, &p.of, &p.run.0, &p.round]
                    .into_iter()
                    .chain(took_params(&p.took))
                    .chain(on.iter().map(|value| value.as_ref())),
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
    for LotChecked { at, check: c } in lot_checks {
        let works: Vec<String> = c.works.iter().map(u64::to_string).collect();
        let (outcome, red) = match c.outcome {
            LotOutcome::Passed => ("passed", None),
            LotOutcome::Held => ("held", None),
            LotOutcome::Failed { red } => ("failed", Some(red)),
        };
        execute(
            db,
            "INSERT INTO lot_checks (work, at, run, works, commit_id, judged, outcome, red, steps) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![
                w,
                at.0,
                c.run.0,
                works.join(" "),
                c.commit,
                c.judged,
                outcome,
                red,
                c.steps
            ],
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
    for s in slot_holds {
        execute(
            db,
            "INSERT INTO slot_holds (work, at, holds) VALUES (?1, ?2, ?3)",
            params![w, s.at.0, s.holds],
        )?;
    }
    for (_, entry) in check_ci {
        execute(
            db,
            "INSERT INTO check_ci (work, at, run, round, operation) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![
                w,
                entry.at.0,
                entry.run.0,
                entry.round,
                json("check_ci", &entry.operation)?
            ],
        )?;
    }
    for ((key, answered), record) in workflow_cancellations {
        execute(
            db,
            "INSERT INTO workflow_cancellations (work, at, call, repository, run, answered, state) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                w,
                record.at.0,
                key.call.0,
                key.repository,
                key.run,
                answered,
                json("workflow_cancellations", &record.state)?
            ],
        )?;
    }
    for e in call_progress {
        execute(
            db,
            "INSERT INTO call_progress (work, at, evidence) VALUES (?1, ?2, ?3)",
            params![w, e.at.0, json("call_progress", &e.evidence)?],
        )?;
    }
    for e in gathered {
        execute(
            db,
            "INSERT INTO gathered (work, at, cell) VALUES (?1, ?2, ?3)",
            params![w, e.at.0, e.cell.0],
        )?;
    }
    for t in timed {
        let r = &t.reading;
        execute(
            db,
            "INSERT INTO timed (work, at, asking, source, commit_id, workflow, again, base_commit, base_time, base_work, \
             measure, picked_machine, picked_why, slice, run_id) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, \
             ?13, ?14, ?15)",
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
                r.slice,
                r.run
            ],
        )?;
        // Before anything else is inserted: the steps of the run name it by the number the store gave it.
        let reading = db.last_insert_rowid();
        for step in &r.steps {
            if let Some(machine) = &step.machine {
                execute(
                    db,
                    "INSERT INTO machines (name) VALUES (?1) ON CONFLICT DO NOTHING",
                    params![machine],
                )?;
            }
            execute(
                db,
                "INSERT INTO timed_steps (reading, command, step, unit, machine, millis, job, job_passed, status) \
                 VALUES (?1, ?2, ?3, ?4, (SELECT machine FROM machines WHERE name = ?5), ?6, ?7, ?8, ?9)",
                params![
                    reading,
                    step.command,
                    step.step,
                    step.unit,
                    step.machine,
                    step.millis,
                    step.job,
                    step.job_passed,
                    step.status.map(Status::as_str)
                ],
            )?;
        }
        if let Some(slice) = &r.measured_slice {
            keep_measured_slice(db, w, t.at.0, slice)?;
        }
        for job in &r.jobs {
            execute(
                db,
                "INSERT INTO timed_jobs (work, at, name, millis, queued_millis, passed, named_check, machine, runner, \
                 created_at, failed_step, cut_off, stopped_step) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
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
                    job.created_at,
                    job.failed_step,
                    job.cut_off,
                    job.stopped_step
                ],
            )?;
        }
        keep_tests(db, w, t.at.0, &r.tests)?;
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
            let question = t
                .question
                .as_ref()
                .map(|question| json("item_talk", question))
                .transpose()?;
            execute(
                db,
                "INSERT INTO item_talk (item, n, at, who, after, text, place, recipient, question) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                params![
                    item,
                    t.n,
                    said.0,
                    crate::talks::kept(&t.who),
                    t.after,
                    t.text,
                    t.at.0,
                    crate::talks::kept(&t.to),
                    question
                ],
            )?;
        }
    }
    for answer in item_answers {
        execute(
            db,
            "INSERT INTO item_talk_answers (work, at, message, version, option) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![w, answer.at.0, answer.message, answer.version, answer.option],
        )?;
    }
    for withdrawal in item_withdrawals {
        execute(
            db,
            "INSERT INTO item_talk_withdrawals (work, at, message, reason) VALUES (?1, ?2, ?3, ?4)",
            params![w, withdrawal.at.0, withdrawal.message, withdrawal.reason],
        )?;
    }
    for m in moments {
        execute(
            db,
            "INSERT INTO moments (work, place, time, launch, applied) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![w, m.from.0, m.at.0, m.launch.map(|launch| launch.0), m.applied],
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
    Ok(cancelled_or_reopened)
}

/// Keeps what a slice of a measurement measured: its list of column names, once however many slices have it, the slice
/// beside its run at `at`, and then each row in the file's order.
fn keep_measured_slice(db: &Connection, work: u64, at: u64, slice: &MeasuredSlice) -> Result<(), Fault> {
    let names = serde_json::to_string(&slice.columns).map_err(|e| Fault::Value {
        table: "measurement_columns",
        message: e.to_string(),
    })?;
    execute(
        db,
        "INSERT INTO measurement_columns (names) VALUES (?1) ON CONFLICT DO NOTHING",
        params![names],
    )?;
    let rule = slice.rule.as_ref();
    execute(
        db,
        "INSERT INTO measurement_slices (work, at, columns, reference, twin, too_long_ms, metrics) \
         VALUES (?1, ?2, (SELECT list FROM measurement_columns WHERE names = ?3), ?4, ?5, ?6, ?7)",
        params![
            work,
            at,
            names,
            rule.map(|r| &r.reference),
            rule.map(|r| &r.twin),
            rule.map(|r| r.too_long_ms),
            rule.map(|r| &r.metrics)
        ],
    )?;
    for (line, row) in slice.rows.iter().enumerate() {
        execute(
            db,
            "INSERT INTO measurement_rows (work, at, line, side, round, piece, took, cells) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                work,
                at,
                line as u64,
                row.side,
                row.round,
                row.piece,
                f64::from_bits(row.took),
                row.cells
            ],
        )?;
    }
    Ok(())
}

/// Keeps the tests of one reading of a run. Their numbers are found first, the names not there yet added, and the rows
/// are then written in the order of the numbers: the index by test is then written through once, page after page, where
/// rows in the order of the names would come back to the same pages over and over. A test that a run reports twice (as a
/// run that ran it again) keeps its first reading, which the sort, being stable, keeps first.
fn keep_tests(db: &Connection, work: u64, at: u64, tests: &[Test]) -> Result<(), Fault> {
    let mut machines: BTreeMap<&str, i64> = BTreeMap::new();
    let mut rows: Vec<(i64, Option<i64>, &Test)> = Vec::with_capacity(tests.len());
    for test in tests {
        let known = cached(db, "SELECT test FROM tests_ever_reported WHERE unit = ?1 AND name = ?2")?
            .query_row(params![test.test.unit, test.test.name], |row| row.get(0))
            .optional()?;
        let number = match known {
            Some(number) => number,
            None => {
                execute(
                    db,
                    "INSERT INTO tests_ever_reported (unit, name) VALUES (?1, ?2)",
                    params![test.test.unit, test.test.name],
                )?;
                db.last_insert_rowid()
            }
        };
        let machine = match test.machine.map(MachineName::name) {
            None => None,
            Some(name) => match machines.get(name) {
                Some(&machine) => Some(machine),
                None => {
                    execute(
                        db,
                        "INSERT INTO machines (name) VALUES (?1) ON CONFLICT DO NOTHING",
                        params![name],
                    )?;
                    let machine = cached(db, "SELECT machine FROM machines WHERE name = ?1")?
                        .query_row(params![name], |row| row.get(0))?;
                    machines.insert(name, machine);
                    Some(machine)
                }
            },
        };
        rows.push((number, machine, test));
    }
    rows.sort_by_key(|(number, _, _)| *number);
    for (number, machine, test) in rows {
        execute(
            db,
            "INSERT INTO timed_tests (work, at, test, passed, millis, machine, over_line) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7) ON CONFLICT DO NOTHING",
            params![work, at, number, test.passed, test.millis, machine, test.over_line],
        )?;
    }
    Ok(())
}

/// The [`Took`] in the eight columns of a row from this one on ([`took_columns`]).
fn took_at(row: &Row<'_>, first: usize) -> rusqlite::Result<Took> {
    Ok(Took {
        usd_micros: row.get(first)?,
        uncached_tokens: row.get(first + 1)?,
        cache_written_tokens: row.get(first + 2)?,
        cache_written_long_tokens: row.get(first + 7)?,
        cached_tokens: row.get(first + 3)?,
        output_tokens: row.get(first + 4)?,
        unpriced: row.get(first + 5)?,
        uncounted: row.get(first + 6)?,
    })
}

/// What a ping or a fork ran on, in the three columns `program`, `model` and `account` of a row from this one on; none
/// where the row was kept before these were.
fn ran_as_at(row: &Row<'_>, first: usize) -> rusqlite::Result<Option<RanAs>> {
    let (program, model): (Option<String>, Option<String>) = (row.get(first)?, row.get(first + 1)?);
    let account = row.get(first + 2)?;
    Ok(program.zip(model).map(|(program, model)| RanAs {
        program,
        model,
        account,
    }))
}

/// What a [`RanAs`] gives for the three columns [`ran_as_at`] reads.
fn ran_as_params(on: &Option<RanAs>) -> [Box<dyn ToSql + '_>; 3] {
    let on = on.as_ref();
    [
        Box::new(on.map(|on| &on.program)),
        Box::new(on.map(|on| &on.model)),
        Box::new(on.and_then(|on| on.account.as_ref())),
    ]
}

/// What a [`Took`] gives for the eight columns of [`took_columns`], in their order.
fn took_params(took: &Took) -> [&dyn ToSql; 8] {
    [
        &took.usd_micros,
        &took.uncached_tokens,
        &took.cache_written_tokens,
        &took.cached_tokens,
        &took.output_tokens,
        &took.unpriced,
        &took.uncounted,
        &took.cache_written_long_tokens,
    ]
}

/// The rows the query finds bound to these values, the work's number first, each as the closure reads it.
fn rows<T>(
    db: &Connection,
    sql: &str,
    values: &[u64],
    read: impl FnMut(&Row<'_>) -> rusqlite::Result<T>,
) -> Result<Vec<T>, Fault> {
    let mut query = cached(db, sql)?;
    let rows = query.query_map(params_from_iter(values), read)?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// The entries of the given list after the one the store holds where its table ends (`held`, which holds that one or
/// none), found from the list's end, as entries are added in the order of their places: what the save writes. Every
/// entry where the store holds none. Refused where the list holds no entry at that place, or one that differs.
fn after<'a, T: PartialEq>(
    table: &'static str,
    held: &List<T>,
    given: &'a List<T>,
    place: impl Fn(&T) -> Seq,
) -> Result<&'a [T], Fault> {
    let Some(end) = held.last() else {
        return Ok(given.after(0));
    };
    let at = place(end);
    // Read from the list's end back to the entry at that place, each entry counted once as it is read.
    match given.back_to(|entry| place(entry) <= at) {
        (Some(entry), after) if place(entry) == at && entry == end => Ok(after),
        (Some(entry), _) if place(entry) == at => Err(diverged(table, Entry::At(at), Divergence::Changed)),
        _ => Err(diverged(table, Entry::At(at), Divergence::Missing)),
    }
}

/// The cancels or the reopens of the given work after the one the store holds where its table ends, each with why
/// (`why`), which is the entry's as much as its place: refused where the given work lacks that one, or says another why
/// of it.
fn with_why(
    table: &'static str,
    (held, held_why): (&List<Seq>, &Map<Seq, String>),
    (given, why): (&List<Seq>, &Map<Seq, String>),
) -> Result<Vec<(Seq, Option<String>)>, Fault> {
    let places = after(table, held, given, |at| *at)?;
    if let Some(end) = held.last()
        && held_why.get(end) != why.get(end)
    {
        return Err(diverged(table, Entry::At(*end), Divergence::Changed));
    }
    Ok(places.iter().map(|at| (*at, why.get(at).cloned())).collect())
}

/// The entries of the given map kept by place after the one the store holds where its table ends (`held`): a range of
/// the map. Refused where the map holds no entry at that place, or one that differs.
fn placed_after<'a, V: PartialEq>(
    table: &'static str,
    held: &Map<Seq, V>,
    given: &'a Map<Seq, V>,
) -> Result<Vec<(&'a Seq, &'a V)>, Fault> {
    let Some((at, value)) = held.last_key_value() else {
        return Ok(given.iter().collect());
    };
    match given.get(at) {
        None => Err(diverged(table, Entry::At(*at), Divergence::Missing)),
        Some(kept) if kept != value => Err(diverged(table, Entry::At(*at), Divergence::Changed)),
        Some(_) => Ok(given.range((Excluded(*at), Unbounded)).collect()),
    }
}

/// Versions of blocks, each by its block and the place of the entry that wrote it, with its content.
type Versions<'a> = Vec<(&'a (BlockId, Seq), &'a Text)>;

/// The versions of the given contents written after the latest the store holds (`held`, the versions of every block
/// written then): each version is named by the place of the entry that wrote it, so they are those of a later place,
/// read block by block, a range of each. Refused where the given contents lack a version the store holds there, or hold
/// it otherwise.
fn contents_after<'a>(
    held: &Map<(BlockId, Seq), Text>,
    given: &'a Map<(BlockId, Seq), Text>,
) -> Result<Versions<'a>, Fault> {
    for (key, content) in held {
        let entry = || Entry::Version {
            block: key.0.clone(),
            at: key.1,
        };
        match given.get(key) {
            None => return Err(diverged("contents", entry(), Divergence::Missing)),
            Some(kept) if kept != content => return Err(diverged("contents", entry(), Divergence::Changed)),
            Some(_) => {}
        }
    }
    let from = held.keys().map(|(_, at)| *at).max();
    let mut found = Vec::new();
    let mut block = given.first_key_value().map(|((block, _), _)| block.clone());
    while let Some(name) = block {
        let last = (name.clone(), Seq(u64::MAX));
        let later = match from {
            Some(from) => (Excluded((name, from)), Included(last.clone())),
            None => (Included((name, Seq(0))), Included(last.clone())),
        };
        found.extend(given.range(later));
        block = given
            .range((Excluded(last), Unbounded))
            .next()
            .map(|((block, _), _)| block.clone());
    }
    Ok(found)
}

/// The name of a tool as the records of the calls keep it: only what a tool is named, lowercase letters and `_`, at
/// most 32 of them, so that no words an agent wrote are kept there as a name.
fn tool_name(name: &str) -> Option<&str> {
    let named = !name.is_empty() && name.len() <= 32 && name.bytes().all(|b| b.is_ascii_lowercase() || b == b'_');
    named.then_some(name)
}

/// The entries of the given map, which keeps the order its keys came in ([`work::Keyed`]), after the key the store kept
/// last (`held`, which holds that key's entry or none): the store numbers a table's rows in the order they are kept, so
/// that its last is the last of the work's keys it holds. Every entry where the store holds none. Refused where the map
/// does not hold that key, or holds it otherwise.
fn after_key<'a, K: Ord + Clone, V: PartialEq>(
    table: &'static str,
    held: &Keyed<K, V>,
    given: &'a Keyed<K, V>,
    entry: impl Fn(&K) -> Entry,
) -> Result<Vec<(&'a K, &'a V)>, Fault> {
    let Some((key, value)) = held.last_came() else {
        return Ok(given.in_order().collect());
    };
    match (given.get(key), given.after(key)) {
        (Some(kept), Some(later)) if kept == value => Ok(later.collect()),
        (Some(_), _) => Err(diverged(table, entry(key), Divergence::Changed)),
        (None, _) => Err(diverged(table, entry(key), Divergence::Missing)),
    }
}

/// The observations the given work kept after the one the store numbered last of it (`held`, which holds that one or
/// none), found from the list's end. Refused where the list does not hold that one.
fn observed_after<'a>(held: &List<Observed>, given: &'a List<Observed>) -> Result<&'a [Observed], Fault> {
    let Some(last) = held.last() else {
        return Ok(given.as_slice());
    };
    let (found, after) = given.back_to(|o| o == last);
    match found {
        Some(_) => Ok(after),
        None => Err(diverged(
            "observations",
            Entry::Round {
                run: last.run,
                round: last.round,
            },
            Divergence::Missing,
        )),
    }
}

/// The text to be written, read where the work does not hold it.
fn read_text(table: &'static str, text: &Text) -> Result<Arc<str>, Fault> {
    text.read().map_err(|unreadable| Fault::Value {
        table,
        message: unreadable.to_string(),
    })
}

fn missing_observation_text(work: WorkNumber, o: &Observed) -> Fault {
    Fault::Value {
        table: "observations",
        message: format!(
            "the text {} of the observations of what came back of {}, run {}, round {}, is not in the work",
            o.n, work, o.run.0, o.round
        ),
    }
}

/// Whether the call is of a tool whose results are not kept, one of the names in `not_kept`, and its result brought in
/// nothing the records hold nowhere else (`Work::brought`).
fn of_tool_not_kept(work: &Work, call: HaltId, not_kept: &BTreeSet<String>) -> bool {
    !work.brought.contains_key(&call)
        && matches!(work.halts.get(&call), Some(Halt::Asked(Ask::Tool { name, .. })) if not_kept.contains(name))
}

fn round_entry(&(run, round): &(RunId, usize)) -> Entry {
    Entry::Round { run, round }
}

fn diverged(table: &'static str, entry: Entry, how: Divergence) -> Fault {
    Fault::Diverged { table, entry, how }
}

/// The value as JSON.
pub(crate) fn json<T: Serialize>(table: &'static str, value: &T) -> Result<String, Fault> {
    serde_json::to_string(value).map_err(|e| Fault::Value {
        table,
        message: e.to_string(),
    })
}

/// The value the JSON is.
pub(crate) fn parse<T: DeserializeOwned>(table: &'static str, text: &str) -> Result<T, Fault> {
    serde_json::from_str(text).map_err(|e| Fault::Value {
        table,
        message: e.to_string(),
    })
}

/// How a round that failed is told apart, as the columns of `returned` keep it: none where the round came back, or was
/// kept before the engine kept it.
fn failed_as(columns: (Option<String>, Option<String>, Option<u64>)) -> Result<Option<FailedAs>, Fault> {
    let (failure, obstacle, stopped_after_ms) = columns;
    let Some(failure) = failure else {
        return Ok(None);
    };
    Ok(Some(FailedAs {
        failure: from_name("returned", failure)?,
        obstacle: obstacle.map(|o| from_name("returned", o)).transpose()?,
        stopped_after_ms,
    }))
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

/// What a remark awaits, from the words the store keeps.
fn awaited(words: String) -> Result<Awaits, Fault> {
    Awaits::read(&words).ok_or_else(|| Fault::Value {
        table: "remarks",
        message: format!("\"{words}\" names nothing to await"),
    })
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
