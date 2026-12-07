//! What a work used, on histories made by hand: the rules the Usage tab drew by, moved to the engine with their cases,
//! and the recent span of a work that never ends.

use super::*;
use crate::works::tests::{Stored, endless, flow};
use crate::works::{HaltRow, Judged, Round, RoundTry, Run};

const MINUTE: u64 = 60_000;
const DAY: u64 = 24 * 60 * MINUTE;

/// What a round took: so many dollars over so many minutes, with its tokens.
fn spent(usd_micros: u64, minutes: u64) -> Spent {
    Spent {
        usd_micros,
        unpriced: 0,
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
        estimated: false,
        judged: Judged::default(),
    }
}

/// A run of this cell with these rounds and calls.
fn run(number: u64, cell: &str, rounds: Vec<Round>, halts: Vec<HaltRow>) -> Step {
    Step::Run(Run {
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
    })
}

/// A work of the plain writer ([`flow`]) whose writer ran a round, was sent back and ran another in its line's first
/// session; whose line then began a session for its context; whose writer ran again in it on another model and called
/// a tool; and whose merge, an act of the engine's, ran.
fn steps() -> Vec<Step> {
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
        made: 40 * MINUTE,
        done: Some(45 * MINUTE),
        chars: Some(3),
        sent_in: None,
        time: None,
        size: None,
    };
    let mut merge = round(1, 50, 52, 0);
    (merge.session, merge.tries, merge.context) = (None, Vec::new(), None);
    vec![
        run(1, "write", vec![round(1, 0, 10, 1_000_000), sent_back], Vec::new()),
        Step::Session {
            at: 9,
            time: 26 * MINUTE,
            line: "engineer".to_string(),
            why: SessionWhy::Limit {
                context: 900,
                limit: 500,
            },
        },
        run(2, "write", vec![later], vec![call]),
        run(3, "merge", vec![merge], Vec::new()),
    ]
}

/// What the work used, as of `now`, with these pings and forks beside its rounds, its sessions' latest page.
fn used(steps: &[Step], beside: Beside, now: u64) -> UsagePage {
    let flow = flow();
    let stored = Stored::new(&flow.name);
    let on = driver::On::installed_flow(&flow);
    let work = work::Work::default();
    UsagePage::from_steps(stored.kept(&flow, &on, &work), steps, beside, now, None, SESSIONS)
}

// What a work used over its life: what its rounds took, its rounds, those of agents' cells, those sent back and its
// compactions, and how long it ran from its first round to its last. Fails where a round is counted twice or left out.
#[test]
fn what_a_work_used_sums_its_rounds_and_its_time_from_its_first_round_to_its_last() {
    let u = used(&steps(), Beside::default(), 0);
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
    let u = used(&steps(), beside, 0);
    let alone = used(&steps(), Beside::default(), 0);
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
    let u = used(&steps(), Beside::default(), 0);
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
    let mut open = steps();
    if let Step::Run(merge) = &mut open[3] {
        (merge.rounds[0].ended, merge.rounds[0].spent) = (None, None);
    }
    let u = used(&open, Beside::default(), 60 * MINUTE);
    assert_eq!((u.end, u.recent.time.engine), (60 * MINUTE, 10 * MINUTE));
}

// Its rounds are grouped by the model, level and effort they recorded, and its cost by cell, the dearest first; each
// tool says how long it ran and how often it was called. Fails where two models are one row or a cell is left out.
#[test]
fn what_a_work_used_groups_its_rounds_by_model_and_its_cost_by_cell_the_dearest_first() {
    let u = used(&steps(), Beside::default(), 0);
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
    let u = used(&steps(), Beside::default(), 0);
    let sessions: Vec<(u32, Option<SessionWhy>, usize, Option<u64>, u64, u64)> = (u.sessions.iter())
        .map(|s| {
            (
                s.number,
                s.why.clone(),
                s.spent.rounds,
                s.context,
                s.compactions,
                s.spent.usd_micros,
            )
        })
        .collect();
    let limit = SessionWhy::Limit {
        context: 900,
        limit: 500,
    };
    assert_eq!(
        sessions,
        [
            (1, Some(limit), 1, Some(400), 0, 3_000_000),
            (0, None, 2, Some(800), 1, 2_000_000)
        ]
    );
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
    let steps = vec![run(1, "write", rounds, Vec::new())];
    let flow = flow();
    let stored = Stored::new(&flow.name);
    let on = driver::On::installed_flow(&flow);
    let work = work::Work::default();
    let kept = stored.kept(&flow, &on, &work);
    let mut read: Vec<u32> = Vec::new();
    let mut before = None;
    loop {
        let page = UsagePage::from_steps(kept, &steps, Beside::default(), 0, before, SESSIONS);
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
    let steps = vec![run(1, "write", rounds, Vec::new())];
    let on_flow = |flow: &flow::Compiled| {
        let stored = Stored::new(&flow.name);
        let on = driver::On::installed_flow(flow);
        let work = work::Work::default();
        UsagePage::from_steps(
            stored.kept(flow, &on, &work),
            &steps,
            Beside::default(),
            32 * DAY,
            None,
            SESSIONS,
        )
    };
    let u = on_flow(&endless());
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
    let ends = on_flow(&flow());
    assert_eq!(
        (ends.recent.start, ends.recent.end, ends.recent.since),
        (0, 30 * DAY, None)
    );
    assert_eq!((ends.recent.time.model, ends.recent.rounds), (4 * DAY, 3));
}
