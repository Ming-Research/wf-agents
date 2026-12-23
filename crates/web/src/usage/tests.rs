//! What a work used, on runs made by hand: the rules the Usage tab drew by, moved to the engine with their cases, and
//! the recent span of a work that never ends; and each round's session and model, worked out in one pass over records
//! made by hand.

use decide::Seq;

use super::*;
use crate::works::tests::{Stored, endless, flow};
use crate::works::{HaltRow, Judged, Round, RoundTry};

const MINUTE: u64 = 60_000;
const DAY: u64 = 24 * 60 * MINUTE;

/// What a round took: so many dollars over so many minutes, with its tokens.
fn spent(usd_micros: u64, minutes: u64) -> Spent {
    Spent {
        usd_micros,
        unpriced: 0,
        uncounted: 0,
        input_tokens: 100,
        cache_written_tokens: 0,
        unsplit_tokens: 0,
        cached_tokens: 300,
        output_tokens: 10,
        working_ms: minutes * MINUTE,
        rounds: 1,
    }
}

/// What a round ran on.
fn ran(model: &str, level: &str, effort: Option<&str>) -> RanOn {
    RanOn {
        level: level.to_string(),
        model: model.to_string(),
        effort: effort.map(str::to_string),
    }
}

/// A round of the engineer's line from this minute to that, which cost so many millionths of a dollar, in the line's
/// first session, on Sonnet at level 2 and high effort, its context 400 at its end.
fn round(number: usize, from: u64, to: u64, usd_micros: u64) -> Round {
    Round {
        number,
        began: from * MINUTE,
        ended: Some(to * MINUTE),
        given: Given::Task,
        back: None,
        spent: Some(spent(usd_micros, to - from)),
        context: Some(400),
        compactions: 0,
        session: Some(RoundSession {
            line: "engineer".to_string(),
            number: 0,
        }),
        tries: vec![RoundTry {
            attempt: 1,
            ran: ran("claude-sonnet-5-5", "2", Some("high")),
            filled: Vec::new(),
        }],
        missed: None,
        asked_to_end: None,
        sent: None,
        estimated: false,
        judged: Judged::default(),
    }
}

/// A run of this cell with these rounds and calls.
fn run(number: u64, cell: &str, rounds: Vec<Round>, halts: Vec<HaltRow>) -> Run {
    Run {
        run: number,
        cell: cell.to_string(),
        at: number,
        time: rounds[0].began,
        because: Vec::new(),
        basis: Vec::new(),
        rounds,
        halts,
        end: None,
        spent: Spent::default(),
    }
}

/// The runs of a work of the plain writer ([`flow`]) whose writer ran a round, was sent back and ran another in its
/// line's first session; whose line then began a session for its context ([`limited`]); whose writer ran again in it
/// on another model and called a tool; and whose merge, an act of the engine's, ran.
fn runs() -> Vec<Run> {
    let mut sent_back = round(2, 20, 25, 1_000_000);
    sent_back.given = Given::SentBack { unmet: Vec::new() };
    sent_back.context = Some(800);
    sent_back.compactions = 1;
    let mut later = round(1, 30, 40, 3_000_000);
    later.session = Some(RoundSession {
        line: "engineer".to_string(),
        number: 1,
    });
    later.tries[0].ran = ran("claude-opus-5-5", "3", None);
    let call = HaltRow {
        halt: 4,
        what: Halt::Tool {
            name: "shell".to_string(),
            input: "npm test".to_string(),
        },
        actor: None,
        made: 40 * MINUTE,
        done: Some(45 * MINUTE),
        chars: Some(3),
        unreadable: None,
        sent_in: None,
        time: None,
        size: None,
    };
    let mut merge = round(1, 50, 52, 0);
    (merge.session, merge.tries, merge.context) = (None, Vec::new(), None);
    vec![
        run(1, "write", vec![round(1, 0, 10, 1_000_000), sent_back], Vec::new()),
        run(2, "write", vec![later], vec![call]),
        run(3, "merge", vec![merge], Vec::new()),
    ]
}

/// The records of the work of [`runs`] that the usage reads beside its runs: the new session its line began for its
/// context.
fn limited() -> work::Work {
    let mut work = work::Work::default();
    work.sessions.push(work::Session {
        at: Seq(9),
        line: "engineer".to_string(),
        why: work::Why::Limit {
            context: 900,
            limit: 500,
        },
    });
    work
}

/// What [`works::runs`] leaves out of the runs, read here from the rounds made by hand: each round's session, and what
/// its last try ran on.
fn placed(runs: &[Run]) -> Placed {
    let mut placed = Placed::default();
    for run in runs {
        for round in &run.rounds {
            if let Some(session) = &round.session {
                placed.sessions.insert((run.run, round.number), session.clone());
            }
            if let Some(tried) = round.tries.last() {
                placed.ran.insert((run.run, round.number), tried.ran.clone());
            }
        }
    }
    placed
}

/// What the work of these runs and records, on this flow, used as of `now`, with no ping or fork, its sessions' page
/// before the place asked for, or the latest.
fn on_flow(flow: &flow::Compiled, runs: &[Run], work: &work::Work, now: u64, before: Option<usize>) -> UsagePage {
    let stored = Stored::new(&flow.name);
    let on = driver::On::installed_flow(flow);
    let kept = stored.kept(flow, &on, work);
    UsagePage::from_runs(kept, runs, &placed(runs), Beside::default(), now, before, SESSIONS)
}

/// What the work of these runs used, as of `now`, with these pings and forks beside its rounds, its sessions' latest page.
fn used(runs: &[Run], beside: Beside, now: u64) -> UsagePage {
    let flow = flow();
    let stored = Stored::new(&flow.name);
    let on = driver::On::installed_flow(&flow);
    let work = limited();
    let kept = stored.kept(&flow, &on, &work);
    UsagePage::from_runs(kept, runs, &placed(runs), beside, now, None, SESSIONS)
}

// What a work used over its life: what its rounds took, its rounds, those of agents' cells, those sent back and its
// compactions, and how long it ran from its first round to its last. Fails where a round is counted twice or left out.
#[test]
fn what_a_work_used_sums_its_rounds_and_its_time_from_its_first_round_to_its_last() {
    let u = used(&runs(), Beside::default(), 0);
    assert_eq!((u.rounds, u.agent_rounds, u.sent_back, u.compactions), (4, 3, 1, 1));
    assert_eq!((u.spent.usd_micros, u.spent.cached_tokens), (5_000_000, 1200));
    assert_eq!((u.start, u.end), (0, 52 * MINUTE));
    assert_eq!(u.under_way, 32 * MINUTE);
}

// Its keep-warm pings and its forks count in what it spent, and not among its rounds or their time. Fails where a ping
// or a fork is counted as a round.
#[test]
fn what_a_work_used_counts_its_pings_and_forks_in_what_it_spent_and_not_among_its_rounds() {
    let beside = Beside {
        pinged: Spent {
            rounds: 2,
            ..spent(500_000, 0)
        },
        forked: Spent {
            rounds: 3,
            ..spent(300_000, 0)
        },
    };
    let u = used(&runs(), beside, 0);
    let alone = used(&runs(), Beside::default(), 0);
    assert_eq!(
        (u.spent.usd_micros, u.spent.cached_tokens, u.spent.rounds),
        (5_800_000, 1800, 4)
    );
    assert_eq!(u.spent.working_ms, alone.spent.working_ms);
    assert_eq!((u.pinged.rounds, u.forked.rounds), (2, 3));
}

// Its time is cut into the models, the tools, the engine and the stretches nothing ran in, each stretch in order; a
// round under way counts to now. Fails where a stretch is left out, or a gap is drawn where something ran.
#[test]
fn what_a_work_used_cuts_its_time_into_models_tools_the_engine_and_what_nothing_ran_in() {
    let u = used(&runs(), Beside::default(), 0);
    let time = TimeSplit {
        model: 25 * MINUTE,
        tool: 5 * MINUTE,
        engine: 2 * MINUTE,
        not_running: 20 * MINUTE,
    };
    assert_eq!(u.recent.time, time);
    assert_eq!(u.recent.since, None);
    let drawn: Vec<String> = (u.recent.stretches.iter())
        .map(|s| format!("{:?} {}-{}", s.kind, s.start / MINUTE, s.end / MINUTE))
        .collect();
    assert_eq!(
        drawn,
        [
            "Model 0-10",
            "Gap 10-20",
            "Model 20-25",
            "Gap 25-30",
            "Model 30-40",
            "Tool 40-45",
            "Gap 45-50",
            "Tool 50-52"
        ]
    );
    let mut open = runs();
    (open[2].rounds[0].ended, open[2].rounds[0].spent) = (None, None);
    let u = used(&open, Beside::default(), 60 * MINUTE);
    assert_eq!((u.end, u.recent.time.engine), (60 * MINUTE, 10 * MINUTE));
}

// Its rounds are grouped by the model, level and effort they recorded, and its cost by cell, the dearest first; each
// tool says how long it ran and how often it was called. Fails where two models are one row or a cell is left out.
#[test]
fn what_a_work_used_groups_its_rounds_by_model_and_its_cost_by_cell_the_dearest_first() {
    let u = used(&runs(), Beside::default(), 0);
    let models: Vec<(String, String, Option<String>, usize, u64)> = (u.models.iter())
        .map(|m| {
            let ran = m.ran.clone().expect("each round recorded what it ran on");
            (ran.model, ran.level, ran.effort, m.spent.rounds, m.spent.usd_micros)
        })
        .collect();
    assert_eq!(
        models,
        [
            ("claude-opus-5-5".to_string(), "3".to_string(), None, 1, 3_000_000),
            (
                "claude-sonnet-5-5".to_string(),
                "2".to_string(),
                Some("high".to_string()),
                2,
                2_000_000
            ),
        ]
    );
    let cells: Vec<(&str, usize, u64)> = u
        .cells
        .iter()
        .map(|c| (c.cell.as_str(), c.rounds, c.usd_micros))
        .collect();
    assert_eq!(cells, [("write", 3, 5_000_000), ("merge", 1, 0)]);
    assert_eq!(
        u.tools,
        [ToolRow {
            name: "shell".to_string(),
            calls: 1,
            ms: 5 * MINUTE
        }]
    );
}

// Each session of a line, as the records count them, says why it began and what its rounds took, newest first, and
// the chart has each round's context by session. Fails where a session says the reason of another, or a point is lost.
#[test]
fn what_a_work_used_gives_each_session_why_it_began_and_the_context_after_each_round() {
    let u = used(&runs(), Beside::default(), 0);
    let why: Vec<(u32, Option<SessionWhy>)> = u.sessions.iter().map(|s| (s.number, s.why.clone())).collect();
    let limit = SessionWhy::Limit {
        context: 900,
        limit: 500,
    };
    assert_eq!(why, [(1, Some(limit)), (0, None)]);
    let took: Vec<(usize, Option<u64>, u64, u64)> = (u.sessions.iter())
        .map(|s| (s.spent.rounds, s.context, s.compactions, s.spent.usd_micros))
        .collect();
    assert_eq!(took, [(1, Some(400), 0, 3_000_000), (2, Some(800), 1, 2_000_000)]);
    assert_eq!((u.session_count, u.earlier), (2, 0));
    let first = &u.recent.context[0];
    let points: Vec<(usize, u64, bool)> = first.points.iter().map(|p| (p.at, p.context, p.compacted)).collect();
    assert_eq!((first.number, points), (0, vec![(0, 400, false), (1, 800, true)]));
}

// Its sessions are given a page at a time, newest first, back to the first, each page saying how many come before it.
// Fails where a session is lost or given twice between two pages.
#[test]
fn what_a_work_used_gives_its_sessions_a_page_at_a_time_newest_first() {
    let rounds: Vec<Round> = (0..25)
        .map(|n| {
            let mut one = round(n + 1, 10 * n as u64, 10 * n as u64 + 5, 1_000);
            one.session = Some(RoundSession {
                line: "engineer".to_string(),
                number: n as u32,
            });
            one
        })
        .collect();
    let runs = vec![run(1, "write", rounds, Vec::new())];
    let (flow, work) = (flow(), work::Work::default());
    let mut read: Vec<u32> = Vec::new();
    let mut before = None;
    loop {
        let page = on_flow(&flow, &runs, &work, 0, before);
        assert_eq!(page.session_count, 25);
        read.extend(page.sessions.iter().map(|s| s.number));
        if page.earlier == 0 {
            break;
        }
        before = Some(page.earlier);
    }
    assert_eq!(read, (0..25).rev().collect::<Vec<u32>>());
}

// Of a work whose flow never ends, the time and the context over its latest seven days to now, a round across their
// edge cut at it and the time since its last round not running; its totals over its whole life. The same rounds on a
// flow that ends have their whole time. Fails where a work that never ends draws its whole life in its line of time, or
// leaves its earlier rounds out of what it spent, or where one that ends loses the start of its time.
#[test]
fn what_a_work_that_never_ends_used_has_its_time_over_its_latest_days_and_its_totals_over_its_life() {
    let rounds: Vec<Round> = [(0, DAY), (24 * DAY, 26 * DAY), (29 * DAY, 30 * DAY)]
        .into_iter()
        .zip(1..)
        .map(|((from, to), number)| {
            let mut one = round(number, 0, 0, 1_000_000);
            (one.began, one.ended) = (from, Some(to));
            one
        })
        .collect();
    let runs = vec![run(1, "write", rounds, Vec::new())];
    let work = work::Work::default();
    let u = on_flow(&endless(), &runs, &work, 32 * DAY, None);
    assert_eq!(
        (u.rounds, u.spent.usd_micros, u.start, u.end),
        (3, 3_000_000, 0, 30 * DAY)
    );
    assert_eq!(u.under_way, 4 * DAY);
    assert_eq!(
        (u.recent.start, u.recent.end, u.recent.since),
        (25 * DAY, 32 * DAY, Some(25 * DAY))
    );
    let time = TimeSplit {
        model: 2 * DAY,
        tool: 0,
        engine: 0,
        not_running: 5 * DAY,
    };
    assert_eq!(u.recent.time, time);
    let drawn: Vec<(StretchKind, u64, u64)> = (u.recent.stretches.iter())
        .map(|s| (s.kind, s.start / DAY, s.end / DAY))
        .collect();
    use StretchKind::{Gap, Model};
    assert_eq!(drawn, [(Model, 25, 26), (Gap, 26, 29), (Model, 29, 30), (Gap, 30, 32)]);
    assert_eq!(u.recent.rounds, 2);
    let at: Vec<usize> = u.recent.context[0].points.iter().map(|p| p.at).collect();
    assert_eq!(at, [0, 1]);
    let ends = on_flow(&flow(), &runs, &work, 32 * DAY, None);
    assert_eq!(
        (ends.recent.start, ends.recent.end, ends.recent.since),
        (0, 30 * DAY, None)
    );
    assert_eq!((ends.recent.time.model, ends.recent.rounds), (4 * DAY, 3));
}

// Each round's session is worked out in one pass over the records, as the records count it for one round: of the
// writer's line `main`, run 1's round in its first session; the owner's new session, then run 2's two rounds in it, the
// session compacted between them, which counts no new one; a session begun for a flagged round, then the merge's round,
// on no line, and run 4's round in that session. What a round ran on is its last try's. Fails where a session with no
// id of its own is counted, a round takes a session recorded after it began, or a round takes an earlier try's model.
#[test]
fn each_rounds_session_and_model_are_worked_out_in_one_pass_as_the_records_count_them() {
    use decide::{Round as Began, RunId, Started};

    let flow = flow();
    let mut work = work::Work::default();
    let started = |run: u64, cell: &str, at: u64| Started {
        run: RunId(run),
        cell: cell.into(),
        at: Seq(at),
        because: Vec::new(),
        basis: BTreeMap::new(),
    };
    work.records.extend_started([
        started(1, "write", 1),
        started(2, "write", 4),
        started(3, "merge", 9),
        started(4, "write", 11),
    ]);
    work.records.extend_rounds(
        [(1, 2), (2, 5), (2, 7), (3, 10), (4, 12)]
            .into_iter()
            .map(|(run, at)| Began {
                run: RunId(run),
                at: Seq(at),
            }),
    );
    for (at, why) in [
        (3, work::Why::Owner),
        (6, work::Why::Compacted),
        (8, work::Why::Flagged),
    ] {
        work.sessions.push(work::Session {
            at: Seq(at),
            line: "main".to_string(),
            why,
        });
    }
    let tried = |run: u64, round: usize, attempt: usize, model: &str| work::Ran {
        at: Seq(0),
        run: RunId(run),
        round,
        attempt,
        on: work::RanOn {
            program: "claude".to_string(),
            level: "2".to_string(),
            model: model.to_string(),
            effort: None,
            directory: None,
            account: None,
        },
    };
    work.ran = vec![tried(2, 1, 1, "claude-sonnet-5-5"), tried(2, 1, 2, "claude-opus-5-5")].into();
    let stored = Stored::new(&flow.name);
    let on = driver::On::installed_flow(&flow);
    let kept = stored.kept(&flow, &on, &work);
    let placed = Placed::of(kept, &crate::works::tests::tally_of(kept));
    let on_line = |run: RunId, _: usize| run.0 != 3;
    for (run, number) in [(1, 1), (2, 1), (2, 2), (4, 1)] {
        let counted = work::sessions::of_round(&work, "main", on_line, RunId(run), number).0;
        let found = placed.sessions.get(&(run, number)).map(|session| session.number);
        assert_eq!(found, Some(counted), "round {number} of run {run}");
    }
    let numbers: Vec<((u64, usize), u32)> = (placed.sessions.iter())
        .map(|(key, session)| (*key, session.number))
        .collect();
    assert_eq!(numbers, [((1, 1), 0), ((2, 1), 1), ((2, 2), 1), ((4, 1), 2)]);
    let models: Vec<((u64, usize), &str)> = (placed.ran.iter())
        .map(|(key, ran)| (*key, ran.model.as_str()))
        .collect();
    assert_eq!(models, [((2, 1), "claude-opus-5-5")]);
}

// A version of the flow that moves a cell to another line moves none of the rounds that ran before it: the writer of
// the plain writer ([`flow`]) ran in the line `old` on the version the work was put on first, and runs in `main` on the
// version it is on now, which it was put on at place 5. Run 1's first round, before the move, is in `old`'s first
// session; its second round and run 2's, after the move, are in `main`'s second, the owner's new session of `main` at
// place 3 counted for both. A round before a version not kept is in no session. Fails where a round is put in the line
// the version the work is on now gives its cell, which renumbers the sessions the page has shown.
#[test]
fn a_rounds_line_is_its_cells_on_the_version_the_work_was_on_as_the_round_began() {
    use std::sync::Arc;

    use decide::{Round as Began, RunId, Started};

    let flow = flow();
    let mut work = work::Work::default();
    work.flows = [(0, "first"), (5, "now")]
        .into_iter()
        .map(|(at, version)| work::OnFlow {
            at: Seq(at),
            version: Some(version.to_string()),
        })
        .collect();
    let started = |run: u64, at: u64| Started {
        run: RunId(run),
        cell: "write".into(),
        at: Seq(at),
        because: Vec::new(),
        basis: BTreeMap::new(),
    };
    work.records.extend_started([started(1, 1), started(2, 6)]);
    work.records
        .extend_rounds([(1, 2), (1, 7), (2, 8)].into_iter().map(|(run, at)| Began {
            run: RunId(run),
            at: Seq(at),
        }));
    work.sessions.push(work::Session {
        at: Seq(3),
        line: "main".to_string(),
        why: work::Why::Owner,
    });
    let mut earlier = flow::Outline::of(&flow);
    for cell in (earlier.cells.iter_mut()).filter(|cell| cell.id.as_str() == "write") {
        cell.line = Some("old".to_string());
    }
    let passed = [Arc::new(earlier)];
    let stored = Stored::new(&flow.name);
    let on = driver::On::installed_flow(&flow);
    let kept = stored.kept(&flow, &on, &work);
    let lines = |kept: driver::Kept<'_>| -> Vec<((u64, usize), String, u32)> {
        (Placed::of(kept, &crate::works::tests::tally_of(kept))
            .sessions
            .into_iter())
        .map(|(key, session)| (key, session.line, session.number))
        .collect()
    };
    let session = |run: u64, round: usize, line: &str, number: u32| ((run, round), line.to_string(), number);
    assert_eq!(
        lines(driver::Kept {
            passed: &passed,
            ..kept
        }),
        [
            session(1, 1, "old", 0),
            session(1, 2, "main", 1),
            session(2, 1, "main", 1)
        ]
    );
    // The version the work was first on not kept, the round that ran on it is in no line's session.
    assert_eq!(lines(kept), [session(1, 2, "main", 1), session(2, 1, "main", 1)]);
}

/// A work built entry by entry, each at the next place, each in a moment of its own a second after the one before
/// unless it falls in the moment before ([`Built::same`]).
#[derive(Default)]
struct Built {
    work: work::Work,
    place: u64,
    time: u64,
}

impl Built {
    /// The next place, in a moment of its own `ms` after the one before.
    fn after(&mut self, ms: u64) -> Seq {
        self.place += 1;
        self.time += ms;
        self.work.moments.push(work::Moment {
            from: Seq(self.place),
            at: Time(self.time),
            launch: None,
            applied: None,
        });
        Seq(self.place)
    }

    fn next(&mut self) -> Seq {
        self.after(1_000)
    }

    /// The next place, in the moment before.
    fn same(&mut self) -> Seq {
        self.place += 1;
        Seq(self.place)
    }

    fn start(&mut self, at: Seq, run: u64, cell: &str) {
        self.work.records.push_started(decide::Started {
            run: decide::RunId(run),
            cell: cell.into(),
            at,
            because: Vec::new(),
            basis: BTreeMap::new(),
        });
    }

    /// The run's next round begins at this place, given its task or, after the first, what the round before handed
    /// in, sent back.
    fn round(&mut self, at: Seq, run: u64) {
        let run = decide::RunId(run);
        self.work.records.push_rounds(decide::Round { run, at });
        let number = self.work.records.rounds.iter().filter(|r| r.run == run).count();
        let given = match number {
            1 => work::Given::Task,
            _ => work::Given::SentBack(Vec::new()),
        };
        self.work.given.insert((run, number), given);
    }

    /// A try of the run's round of this number on `model`.
    fn tried(&mut self, run: u64, round: usize, model: &str) {
        let at = self.next();
        self.work.ran.push(work::Ran {
            at,
            run: decide::RunId(run),
            round,
            attempt: 1,
            on: work::RanOn {
                program: "claude".to_string(),
                level: "2".to_string(),
                model: model.to_string(),
                effort: None,
                directory: None,
                account: None,
            },
        });
    }

    /// The run's latest round comes back, having cost so many millionths of a dollar, ending with this context and
    /// compacted so often.
    fn back(&mut self, run: u64, usd_micros: u64, context: Option<u64>, compactions: u32) {
        let at = self.next();
        let run = decide::RunId(run);
        self.work.records.push_returned(decide::Returned {
            run,
            at,
            calls_line: None,
            ended: decide::Ending::CameBack,
            failed: None,
        });
        let number = self.work.records.returned.iter().filter(|r| r.run == run).count();
        let mut took = work::Took::NOTHING;
        took.usd_micros = usd_micros;
        let spent = work::Spent {
            took,
            context_tokens: context,
            compactions,
        };
        self.work.spent.insert((run, number), spent);
    }

    /// The run calls this tool, `halt` naming the call.
    fn call(&mut self, run: u64, halt: u64, tool: &str) {
        let at = self.next();
        self.work.records.push_halted(decide::Halted {
            halt: decide::HaltId(halt),
            run: decide::RunId(run),
            on: None,
            at,
        });
        let ask = work::Ask::Tool {
            name: tool.to_string(),
            input: String::new(),
        };
        self.work.halts.insert(decide::HaltId(halt), work::Halt::Asked(ask));
    }

    fn done(&mut self, halt: u64) {
        let at = self.next();
        self.work.records.push_done(decide::Done {
            halt: decide::HaltId(halt),
            at,
        });
    }

    /// A session of the line begins for this reason.
    fn session(&mut self, line: &str, why: work::Why) {
        let at = self.next();
        self.work.sessions.push(work::Session {
            at,
            line: line.to_string(),
            why,
        });
    }
}

/// What the work kept used, read from its tally caught up with its records, held to what reading every run gives.
fn kept_as_whole(kept: driver::Kept<'_>, tally: &Tally, now: u64) -> UsagePage {
    let page = UsagePage::kept(kept, tally, now, None, SESSIONS).expect("the usage is read from what is kept");
    let runs = works::runs(kept, tally).expect("the runs are read");
    let beside = works::spent_beside_rounds(kept.work, &|_| true).expect("the calls beside the rounds are read");
    let whole = UsagePage::from_runs(kept, &runs, &Placed::of(kept, tally), beside, now, None, SESSIONS);
    assert_eq!(page, whole);
    page
}

// The usage read from what the driver keeps as the work's records grow, its tally caught up after each entry, is what
// reading every run gives after it, its rows in their order: of a work of the plain writer ([`flow`]) whose writer ran
// in the line `old` on the version the work was first on and runs in `main` on the one it is on now. Run 1's round in
// `old` begins before the move and comes back after run 2's round in `main`, so that the two lines overlap and an open
// first round stands ahead of a later session that has come back; the merge's round and a round of a cell the version
// does not name begin in one moment, of runs started in the other order, each costing nothing, as does a round of
// that cell with no try; two tools' calls take the same time, and one call has no result; a flagged round's new
// session, a compaction and a round sent back. Fails where a row is kept otherwise than the whole reading gives it, or
// in another order.
#[test]
fn the_usage_kept_as_the_work_grows_is_what_reading_every_run_gives_after_each_entry() {
    use std::sync::Arc;

    let flow = flow();
    let mut earlier = flow::Outline::of(&flow);
    for cell in (earlier.cells.iter_mut()).filter(|cell| cell.id.as_str() == "write") {
        cell.line = Some("old".to_string());
    }
    let passed = [Arc::new(earlier)];
    // The place the work was put on the version it is on now, found by a first pass over the steps: the work's records
    // say it from the first, as the driver holds them once the work has moved.
    let moved = std::cell::Cell::new(0);
    type Step<'a> = Box<dyn Fn(&mut Built) + 'a>;
    let steps: Vec<Step<'_>> = vec![
        Box::new(|b: &mut Built| {
            let at = b.next();
            b.start(at, 1, "write");
        }),
        Box::new(|b: &mut Built| {
            let at = b.next();
            b.round(at, 1);
        }),
        Box::new(|b: &mut Built| b.tried(1, 1, "opus")),
        Box::new(|b: &mut Built| b.session("main", work::Why::Owner)),
        Box::new(|b: &mut Built| moved.set(b.next().0)),
        Box::new(|b: &mut Built| {
            let at = b.next();
            b.start(at, 2, "write");
        }),
        Box::new(|b: &mut Built| {
            let at = b.next();
            b.round(at, 2);
        }),
        Box::new(|b: &mut Built| b.tried(2, 1, "opus")),
        Box::new(|b: &mut Built| b.call(2, 101, "run_tests")),
        Box::new(|b: &mut Built| b.call(2, 102, "look")),
        Box::new(|b: &mut Built| b.done(101)),
        Box::new(|b: &mut Built| b.done(102)),
        Box::new(|b: &mut Built| b.back(2, 2_000, Some(5_000), 1)),
        Box::new(|b: &mut Built| {
            let at = b.next();
            b.start(at, 3, "merge");
            let at = b.next();
            b.start(at, 4, "ghost");
        }),
        // The round of the run started later is recorded first, in the moment of the other's.
        Box::new(|b: &mut Built| {
            let at = b.next();
            b.round(at, 4);
            let at = b.same();
            b.round(at, 3);
        }),
        Box::new(|b: &mut Built| b.tried(4, 1, "haiku")),
        Box::new(|b: &mut Built| b.back(3, 0, None, 0)),
        Box::new(|b: &mut Built| b.back(4, 0, None, 0)),
        Box::new(|b: &mut Built| b.back(1, 500, Some(9_000), 0)),
        Box::new(|b: &mut Built| b.session("main", work::Why::Flagged)),
        Box::new(|b: &mut Built| {
            let at = b.next();
            b.round(at, 2);
        }),
        Box::new(|b: &mut Built| b.tried(2, 2, "sonnet")),
        Box::new(|b: &mut Built| b.call(2, 103, "run_tests")),
        Box::new(|b: &mut Built| {
            let at = b.next();
            b.start(at, 5, "ghost");
            let at = b.next();
            b.round(at, 5);
        }),
    ];
    let mut first_pass = Built::default();
    for step in &steps {
        step(&mut first_pass);
    }
    let stored = Stored::new(&flow.name);
    let on = driver::On::installed_flow(&flow);
    let mut built = Built::default();
    built.work.flows = [(0, "first"), (moved.get(), "now")]
        .into_iter()
        .map(|(at, version)| work::OnFlow {
            at: Seq(at),
            version: Some(version.to_string()),
        })
        .collect();
    let mut tally = Tally::default();
    for (n, step) in steps.iter().enumerate() {
        step(&mut built);
        let kept = driver::Kept {
            passed: &passed,
            ..stored.kept(&flow, &on, &built.work)
        };
        crate::works::tests::tally_up(&mut tally, kept);
        let page = kept_as_whole(kept, &tally, built.time + 500);
        if n + 1 == steps.len() {
            let sessions: Vec<(&str, u32)> = (page.sessions.iter())
                .map(|session| (session.line.as_str(), session.number))
                .collect();
            assert_eq!(sessions, [("main", 2), ("main", 1), ("old", 0)], "newest first");
            assert_eq!(page.cells.len(), 3);
            assert_eq!(page.tools.len(), 2);
        }
    }
}

/// A work of the endless writer ([`endless`]) that runs its writer once a day for `days` days, each run one round that
/// costs a dollar: how many entries of its records, its index and the runs read in detail a read of its usage visits,
/// with what it read.
fn read_for_the_usage(days: u64) -> (u64, UsagePage) {
    let flow = endless();
    let mut built = Built::default();
    for run in 1..=days {
        let at = built.after(DAY);
        built.start(at, run, "write");
        let at = built.next();
        built.round(at, run);
        built.back(run, 1_000_000, Some(1_000), 0);
    }
    let stored = Stored::new(&flow.name);
    let on = driver::On::installed_flow(&flow);
    let kept = stored.kept(&flow, &on, &built.work);
    let tally = crate::works::tests::tally_of(kept);
    assert!(built.work.records.orderly(), "the records' index is built");
    let now = built.time + 500;
    let whole_reads = crate::works::WHOLE_READS.with(std::cell::Cell::get);
    let before = decide::entries_read() + crate::works::DETAIL_READ.with(std::cell::Cell::get) as u64;
    let page = UsagePage::kept(kept, &tally, now, None, SESSIONS).expect("the usage is read");
    let read = decide::entries_read() + crate::works::DETAIL_READ.with(std::cell::Cell::get) as u64 - before;
    assert_eq!(
        crate::works::WHOLE_READS.with(std::cell::Cell::get),
        whole_reads,
        "no run is read whole"
    );
    (read, page)
}

// The usage of a work that never ends, running once a day for a year, visits as many entries as that of one running for
// ten days: its totals as kept, the runs of its latest week read alone, and its one session; and it counts the whole
// year in its totals. Fails where the usage reads every run, every round or every try of the work's life.
#[test]
fn the_usage_of_a_year_reads_as_many_entries_as_that_of_a_week() {
    let (year, of_year) = read_for_the_usage(365);
    let (week, of_week) = read_for_the_usage(10);
    assert_eq!((of_year.rounds, of_week.rounds), (365, 10));
    assert_eq!(
        of_year.spent.usd_micros, 365_000_000,
        "the whole year counts in what it spent"
    );
    assert_eq!(of_year.recent.rounds, of_week.recent.rounds);
    assert_eq!(year, week);
}
