//! How each round and each call of a tool went against the lines of its history: worked out from the records whenever
//! it is read, by the history as it stood when the thing began, and stopping nothing; and the line of the runs that
//! only ask for calls, which the walk stops at and each return of a round keeps.

use driver::history::Scope;
use driver::judged::Judged;
use engine::RanOn;
use flow::Compiled;
use work::Measures;
use work::timed::{Picked, Reading};

use super::test_times::reading;
use super::*;

/// The policy where every agent's round runs on one model, and a line is worked out from two values at least.
fn policy() -> driver::Policy {
    driver::Policy {
        samples: 2,
        program: Some("claude".to_string()),
        model_of: Box::new(|_, model| model.to_string()),
        new_session_at: Box::new(|_, _, _| None),
        model: Box::new(|_, _, _| Some(on().model)),
        changed: None,
        warm: Default::default(),
    }
}

/// What every agent's round runs on.
fn on() -> RanOn {
    RanOn {
        program: "claude".to_string(),
        level: "1".to_string(),
        model: "opus".to_string(),
        effort: None,
        directory: None,
        account: None,
    }
}

/// A driver with the plain flow, whose writer is an agent's cell and whose merge an act's, and the policy.
fn harness() -> H {
    H::with_policy(vec![plain()], SLOTS, Some(policy))
}

/// The writer's round of the work under way, which began as the last thing happened, ends `ms` after it began, at
/// least three seconds, with what came back: its one try ran on the model, its calls grew its context by 100 tokens
/// in two steps, and it cost `usd` millionths of a dollar.
fn ends(h: &mut H, work: WorkNumber, ms: u64, usd: u64, came: Came) -> Vec<Todo> {
    let began = h.clock;
    let (run, ..) = h.round(work);
    h.on(
        work,
        Event::Ran {
            run,
            attempt: 1,
            on: on(),
        },
    );
    let measures = Measures {
        model_calls: 3,
        added: 100,
        ..Measures::default()
    };
    h.on(
        work,
        Event::Measured {
            run,
            attempt: 1,
            measures,
        },
    );
    h.clock = began + ms - 1000;
    let spent = Spent {
        took: Took {
            usd_micros: usd,
            ..Took::NOTHING
        },
        ..Spent::NOTHING
    };
    h.on(work, Event::Returned { run, came, spent })
}

/// The merge's round of the work under way, which began as the last thing happened, hands in what it writes `ms`
/// after it began.
fn merges(h: &mut H, work: WorkNumber, ms: u64) {
    let began = h.clock;
    h.clock = began + ms - 1000;
    h.hands_in(work, &[("merged", None)]);
}

/// A work let on whose writer hands in its text `ms` after it began, having cost `usd`, and whose merge takes four
/// seconds: it merges.
fn through(h: &mut H, ms: u64, usd: u64) -> WorkNumber {
    let (_, work) = h.add_let_on(new_item("a", &[], "plain"));
    ends(h, work, ms, usd, hands_in(&[("text", None)]));
    merges(h, work, 4_000);
    assert_eq!(h.decision(work), Decision::Ended(End::Merged));
    work
}

/// The runs of the work's cell, in the order they started.
fn runs_of(h: &H, work: WorkNumber, cell: &str) -> Vec<RunId> {
    let kept = h.d().work(work).expect("the work");
    (kept.work.records.started.iter())
        .filter(|s| s.cell.as_str() == cell)
        .map(|s| s.run)
        .collect()
}

#[test]
fn a_round_is_judged_by_the_rounds_that_had_ended_as_it_began_and_going_past_its_lines_stops_nothing() {
    let mut h = harness();
    let first = through(&mut h, 10_000, 1_000);
    let second = through(&mut h, 20_000, 2_000);
    // The third writer takes far longer and costs far more than the two before it; its work goes on and merges all
    // the same.
    let third = through(&mut h, 100_000, 50_000);
    let now = Time(h.clock);
    let judged = h.d().judged(None, now);
    let write = runs_of(&h, third, "write")[0];
    let round = &judged.rounds[&(third, write, 1)];
    let cost = round.cost.expect("its cost is judged");
    assert_eq!(cost.value, 50_000.0);
    assert_eq!(
        (cost.line.value, cost.line.samples, cost.line.scope),
        (2.0 * 1_000.0 - 1_500.0, 2, Scope::Cell),
        "the two writers before it on its model, the dearer of them set aside"
    );
    assert!(cost.past());
    let time = round.time.expect("its time is judged");
    assert_eq!(time.value, 100_000.0);
    assert_eq!((time.line.value, time.line.samples), (2.0 * 10_000.0 - 15_000.0, 2));
    assert!(time.past());
    // Its merge took as long as the two before it: within the line they give, by the merges' rounds alone.
    let merge = runs_of(&h, third, "merge")[0];
    let merged = &judged.rounds[&(third, merge, 1)];
    assert_eq!(merged.cost, None, "an act costs nothing");
    let time = merged.time.expect("the merge's time is judged");
    assert_eq!(
        (time.value, time.line.value, time.line.samples, time.line.scope),
        (4_000.0, 4_000.0, 2, Scope::Cell)
    );
    assert!(!time.past());
    // The first two had too few rounds before them as they began, and still have, however the history grew since.
    for work in [first, second] {
        assert!(
            !judged.rounds.keys().any(|(w, ..)| *w == work),
            "work {} was judged by what came after it: {judged:?}",
            work.0
        );
    }
    // A work's own judgment is the same as everyone's.
    let own = h.d().judged(Some(third), now);
    assert_eq!(own.rounds[&(third, write, 1)], *round);
    assert!(own.rounds.keys().all(|(w, ..)| *w == third));
}

/// A work let on whose writer takes five seconds and whose merge takes `ms`: it merges.
fn through_merging(h: &mut H, ms: u64) -> WorkNumber {
    let (_, work) = h.add_let_on(new_item("a", &[], "plain"));
    ends(h, work, 5_000, 1_000, hands_in(&[("text", None)]));
    merges(h, work, ms);
    assert_eq!(h.decision(work), Decision::Ended(End::Merged));
    work
}

// The line a round of the engine's act is stopped at, as the driver gives it a round: drawn from how long the merge
// rounds of the flow's works took that came back, none from fewer than the policy's two, and none for an agent's cell,
// whose round the run guard judges. The arithmetic of the line is `history::tests`'; this is its wiring. Reference: the
// line of a history, `2 × x − median` with x the largest value left once the top one in twenty is set aside, at least
// one, worked out by hand: of 4 and 5 seconds it is 2 × 4 − 4.5 = 3.5 seconds. Fails where the wiring of the history to
// the round's lines is missing, or draws on another cell's rounds or on the writer's time.
#[test]
fn the_line_a_round_of_the_merge_is_stopped_at_is_drawn_from_the_merge_rounds_that_came_back() {
    let mut h = harness();
    let flow = plain();
    let find = |id: &str| flow.cells.iter().find(|c| c.id.as_str() == id).expect("the cell");
    let (merge, write) = (find("merge"), find("write"));
    through_merging(&mut h, 4_000);
    let (_, fresh) = h.add_let_on(new_item("a", &[], "plain"));
    assert_eq!(
        h.d().lines(fresh, merge).act_time,
        None,
        "one round is too few to draw a line from"
    );
    through_merging(&mut h, 5_000);
    assert_eq!(h.d().lines(fresh, merge).act_time, Some(3_500.0));
    assert_eq!(
        h.d().lines(fresh, write).act_time,
        None,
        "an agent's round is judged by the run guard, and has no line of an act's"
    );
}

// The machine of the work's build is in the lines of a round of the engine's act, where the check before a merge is
// placed by it, and in no agent's round, whose tools are given it by their own call. Reference: the machine the work's
// run of the fast workflow was placed on, which the test gives. Fails where the lines of the merge hold none, where an
// agent's cell holds it, or where a work with no placed run is given another work's machine.
#[test]
fn the_lines_of_an_engines_round_hold_the_machine_of_the_works_build_and_an_agents_hold_none() {
    let mut h = harness();
    let flow = plain();
    let find = |id: &str| flow.cells.iter().find(|c| c.id.as_str() == id).expect("the cell");
    let (merge, write) = (find("merge"), find("write"));
    let (_, placed) = h.add_let_on(new_item("a", &[], "plain"));
    let (_, bare) = h.add_let_on(new_item("b", &[], "plain"));
    h.on(
        placed,
        Event::Timed {
            reading: Reading {
                run: None,
                picked: Some(Picked {
                    machine: "nuc".to_string(),
                    why: "build_here".to_string(),
                }),
                ..reading("call/1")
            },
        },
    );
    assert_eq!(h.d().lines(placed, merge).built_on, Some("nuc".to_string()));
    assert_eq!(h.d().lines(placed, write).built_on, None, "an agent's round has none");
    assert_eq!(
        h.d().lines(bare, merge).built_on,
        None,
        "another work's machine is not this work's"
    );
}

#[test]
fn a_round_under_way_is_judged_by_how_long_it_has_taken_so_far_against_the_line_the_run_guard_got_for_it() {
    let mut h = harness();
    // Two writers before it, of forty and sixty seconds: the dearer of the two is set aside, and the line stands at
    // forty seconds less the ten by which the median is past it.
    through(&mut h, 40_000, 1_000);
    through(&mut h, 60_000, 2_000);
    let (_, work) = h.add_let_on(new_item("a", &[], "plain"));
    let began = h.clock;
    let flow = plain();
    let cell = flow
        .cells
        .iter()
        .find(|c| c.id.as_str() == "write")
        .expect("the writer");
    let guarded = h.d().lines(work, cell);
    let (run, ..) = h.round(work);
    h.on(
        work,
        Event::Ran {
            run,
            attempt: 1,
            on: on(),
        },
    );
    let at = |ms: u64| h.d().judged(Some(work), Time(began + ms)).rounds[&(work, run, 1)].clone();
    let early = at(20_000);
    let time = early.time.expect("its time is judged");
    assert_eq!((time.value, time.line.value), (20_000.0, 2.0 * 40_000.0 - 50_000.0));
    assert!(!time.past());
    assert_eq!(early.cost, None, "what it costs is not known until it ends");
    assert_eq!(
        guarded.time,
        Some(time.line),
        "the line its time is judged by is the one the run guard was given as the round began"
    );
    let late = at(40_000).time.expect("its time is judged");
    assert!(late.past(), "forty seconds is past the line of thirty");
}

/// The policy where no level has a model.
fn no_model() -> driver::Policy {
    driver::Policy {
        model: Box::new(|_, _, _| None),
        ..policy()
    }
}

// A cell whose level has no model is given no line, and the lines are not worked out from a model's name made up for it:
// its round's start is refused, so none is judged. Fails where the missing model is read as a model with no name, whose
// rounds are none, or as the one the other policy gives, whose history gives a line. Two works through the flow before.
#[test]
fn a_cell_whose_level_has_no_model_is_given_no_line_where_one_with_a_model_is_given_its_historys() {
    let lines_by = |make: fn() -> driver::Policy| {
        let mut h = H::with_policy(vec![plain()], SLOTS, Some(make));
        through(&mut h, 10_000, 1_000);
        through(&mut h, 20_000, 2_000);
        let (_, work) = h.add_let_on(new_item("a", &[], "plain"));
        let flow = plain();
        let cell = flow
            .cells
            .iter()
            .find(|c| c.id.as_str() == "write")
            .expect("the writer");
        h.d().lines(work, cell)
    };
    let with = lines_by(policy);
    assert!(with.time.is_some(), "{with:?}");
    let without = lines_by(no_model);
    assert!(
        without.time.is_none() && without.work_spent.is_none() && without.work_time.is_none(),
        "{without:?}"
    );
}

/// The call of a tool by a work let on, which has `result` as its result `ms` after it was made, or none.
fn call(h: &mut H, answered: Option<(u64, String)>) -> (WorkNumber, HaltId) {
    let (_, work) = h.add_let_on(new_item("a", &[], "plain"));
    let todos = ends(h, work, 3_000, 10, Came::asks(vec![tool("test")]));
    let call = (todos.iter())
        .find_map(|todo| match &todo.effect {
            Effect::Halt { halt: call, .. } => Some(*call),
            _ => None,
        })
        .expect("the tool is called");
    if let Some((ms, result)) = answered {
        h.clock += ms - 1000;
        h.on(work, Event::Done { halt: call, result });
    }
    (work, call)
}

#[test]
fn a_call_of_a_tool_is_judged_by_the_calls_of_its_tool_that_had_their_results_as_it_was_made() {
    let mut h = harness();
    let mut calls = Vec::new();
    for ms in [5_000, 10_000, 60_000] {
        calls.push(call(&mut h, Some((ms, "result".to_string()))));
    }
    let judged: Judged = h.d().judged(None, Time(h.clock));
    assert!(
        !judged.calls.contains_key(&calls[0]) && !judged.calls.contains_key(&calls[1]),
        "too few calls of the tool had their results as the first two were made: {judged:?}"
    );
    let against = judged.calls[&calls[2]].time.expect("its time is judged");
    assert_eq!(against.value, 60_000.0);
    assert_eq!(
        (against.line.value, against.line.samples, against.line.scope),
        (2.0 * 5_000.0 - 7_500.0, 2, Scope::Tool)
    );
    assert!(against.past());
    let size = judged.calls[&calls[2]].size.expect("its size is judged");
    assert!(!size.past(), "the results are alike in size: {size:?}");
}

// The time a call was held, because the host could not carry it out for now, until a wait of the engine's was over is
// no time of the call's own: a call that took a minute, fifty seconds of them held, took what is left, and is judged
// so.
#[test]
fn the_time_a_call_was_held_is_left_out_of_the_time_it_is_judged_by() {
    let mut h = harness();
    let mut calls = Vec::new();
    for ms in [5_000, 10_000] {
        calls.push(call(&mut h, Some((ms, "result".to_string()))));
    }
    let (work, held) = call(&mut h, None);
    h.clock += 4_000;
    let todos = h.on(
        work,
        Event::Held {
            halt: held,
            obstacle: decide::Obstacle::Limit,
            retry: None,
        },
    );
    let wait = (todos.iter())
        .find_map(|todo| match &todo.effect {
            Effect::Halt {
                halt: call,
                what: Halt::Wait { .. },
                ..
            } => Some(*call),
            _ => None,
        })
        .expect("the engine makes a wait");
    h.clock += 50_000;
    h.on(
        work,
        Event::Done {
            halt: wait,
            result: "over".to_string(),
        },
    );
    h.clock += 5_000;
    h.on(
        work,
        Event::Done {
            halt: held,
            result: "result".to_string(),
        },
    );
    let judged: Judged = h.d().judged(None, Time(h.clock));
    let against = judged.calls[&(work, held)].time.expect("its time is judged");
    assert!(
        against.value < 15_000.0,
        "the fifty seconds it was held are left out: {against:?}"
    );
}

#[test]
fn the_size_of_a_calls_result_is_judged_by_the_sizes_of_the_results_of_its_tool_as_it_was_made() {
    let mut h = harness();
    let mut calls = Vec::new();
    for bytes in [5_000, 10_000, 60_000] {
        calls.push(call(&mut h, Some((2_000, "x".repeat(bytes)))));
    }
    let under_way = call(&mut h, None);
    let judged: Judged = h.d().judged(None, Time(h.clock + 600_000));
    assert!(
        !judged.calls.contains_key(&calls[0]) && !judged.calls.contains_key(&calls[1]),
        "too few results of the tool were there as the first two were made: {judged:?}"
    );
    let against = judged.calls[&calls[2]];
    let size = against.size.expect("its size is judged");
    assert_eq!(size.value, 60_000.0);
    assert_eq!(
        (size.line.value, size.line.samples, size.line.scope),
        (2.0 * 5_000.0 - 7_500.0, 2, Scope::Tool)
    );
    assert!(size.past());
    assert!(
        !against.time.expect("its time is judged").past(),
        "the calls took as long as one another"
    );
    assert_eq!(
        judged.calls.get(&under_way).and_then(|call| call.size),
        None,
        "a call without its result has no size"
    );
}

// The size of a result is the bytes the engine keeps of it, not its characters: results of two-byte letters, half as
// many, are judged as the same bytes of the letter `x` are.
#[test]
fn the_size_of_a_result_is_counted_in_the_bytes_the_engine_keeps_and_not_in_characters() {
    let mut h = harness();
    let mut calls = Vec::new();
    for letters in [2_500, 5_000, 30_000] {
        calls.push(call(&mut h, Some((2_000, "é".repeat(letters)))));
    }
    let judged: Judged = h.d().judged(None, Time(h.clock + 600_000));
    let size = judged.calls[&calls[2]].size.expect("its size is judged");
    assert_eq!(size.value, 60_000.0);
    assert_eq!(
        (size.line.value, size.line.samples),
        (2.0 * 5_000.0 - 7_500.0, 2),
        "the line of the two results before it, of 5000 and 10000 bytes"
    );
    assert!(size.past());
}

#[test]
fn a_call_withdrawn_with_its_work_is_neither_judged_nor_part_of_its_tool_s_history() {
    let mut h = harness();
    call(&mut h, Some((5_000, "x".repeat(5_000))));
    call(&mut h, Some((10_000, "x".repeat(10_000))));
    // The third work's item is cancelled while its call waits for its result: the call is withdrawn, and is not
    // judged however long the withdrawal takes, nor once it has its result.
    let (cancelled, withdrawn) = call(&mut h, None);
    h.on(cancelled, Event::Cancelled { why: None });
    assert!(
        (h.d().pending().iter())
            .any(|todo| matches!(todo.effect, Effect::Withdraw { halt: call } if call == withdrawn)),
        "the call is withdrawn"
    );
    let judged = h.d().judged(None, Time(h.clock + 600_000));
    assert!(!judged.calls.contains_key(&(cancelled, withdrawn)), "{judged:?}");
    let result = "w".repeat(1_000_000);
    h.on(
        cancelled,
        Event::Done {
            halt: withdrawn,
            result,
        },
    );
    // The call after it is judged by the two that had their results, the withdrawn one being none of them.
    let last = call(&mut h, Some((60_000, "x".repeat(60_000))));
    let judged = h.d().judged(None, Time(h.clock));
    assert!(!judged.calls.contains_key(&(cancelled, withdrawn)), "{judged:?}");
    let against = judged.calls[&last];
    let time = against.time.expect("its time is judged");
    assert_eq!((time.line.value, time.line.samples), (2.0 * 5_000.0 - 7_500.0, 2));
    let size = against.size.expect("its size is judged");
    assert_eq!((size.line.value, size.line.samples), (2.0 * 5_000.0 - 7_500.0, 2));
}

#[test]
fn a_call_withdrawn_with_its_work_merged_outside_the_engine_is_not_judged_either() {
    let mut h = harness();
    call(&mut h, Some((5_000, "x".repeat(5_000))));
    call(&mut h, Some((10_000, "x".repeat(10_000))));
    // The third work's item is ended as merged outside the engine while its call waits for its result: the call is
    // withdrawn as a cancel's is, and is not judged however long the withdrawal takes, nor once it has its result.
    let (merged, withdrawn) = call(&mut h, None);
    h.on(merged, Event::MergedOutside { pull: 559, why: None });
    assert!(
        (h.d().pending().iter())
            .any(|todo| matches!(todo.effect, Effect::Withdraw { halt: call } if call == withdrawn)),
        "the call is withdrawn"
    );
    let judged = h.d().judged(None, Time(h.clock + 600_000));
    assert!(!judged.calls.contains_key(&(merged, withdrawn)), "{judged:?}");
    h.on(
        merged,
        Event::Done {
            halt: withdrawn,
            result: "w".repeat(1_000_000),
        },
    );
    let judged = h.d().judged(None, Time(h.clock));
    assert!(!judged.calls.contains_key(&(merged, withdrawn)), "{judged:?}");
}

#[test]
fn nothing_is_judged_without_a_policy() {
    let mut h = H::with(vec![plain()]);
    for ms in [10_000, 20_000, 100_000] {
        let (_, work) = h.add_let_on(new_item("a", &[], "plain"));
        let began = h.clock;
        h.clock = began + ms - 1000;
        h.hands_in(work, &[("text", None)]);
        merges(&mut h, work, 4_000);
    }
    assert_eq!(h.d().judged(None, Time(h.clock)), Judged::default());
}

#[test]
fn a_return_keeps_the_line_of_calls_the_history_of_the_rows_of_runs_that_only_asked_for_calls_gave() {
    let mut h = harness();
    let mut first = None;
    // Two works whose writer asks for calls once and then hands in its text: two rows of one run each.
    for _ in 0..2 {
        let (work, _) = call(&mut h, Some((2_000, "result".to_string())));
        first.get_or_insert(work);
        ends(&mut h, work, 3_000, 10, hands_in(&[("text", None)]));
        merges(&mut h, work, 4_000);
        assert_eq!(h.decision(work), Decision::Ended(End::Merged));
    }
    let line_of = |h: &H, work: WorkNumber, nth: usize| {
        let kept = h.d().work(work).expect("the work");
        kept.work.records.returned[nth].calls_line
    };
    let first = first.expect("a work");
    assert_eq!(
        line_of(&h, first, 0),
        None,
        "the history had no row as the first return came"
    );
    // The third work asks for calls as two rows of one run are history: its return keeps the line they give, which
    // is one run, drawn from the cell's own rows.
    let (third, _) = call(&mut h, None);
    assert_eq!(
        line_of(&h, third, 0),
        Some(decide::CallsLine {
            allowed: 1,
            samples: 2,
            whole_flow: false
        })
    );
}

/// The call a round that came back asked for, from what the driver gave to be done.
fn call_of(todos: &[Todo]) -> HaltId {
    (todos.iter())
        .find_map(|todo| match &todo.effect {
            Effect::Halt { halt: call, .. } => Some(*call),
            _ => None,
        })
        .expect("the tool is called")
}

/// Two works whose writer asks for calls once and then hands in its text: two rows of one run each.
fn two_rows_of_one_run(h: &mut H) {
    for _ in 0..2 {
        let (work, _) = call(h, Some((2_000, "result".to_string())));
        ends(h, work, 3_000, 10, hands_in(&[("text", None)]));
        merges(h, work, 4_000);
        assert_eq!(h.decision(work), Decision::Ended(End::Merged));
    }
}

// The line is the cell's limit in place of the flow's, which is 3 here: a row of two runs is past the line of one, and
// the cell waits for the owner at the second run, with the count the line allows kept on the return that gave it. A
// row the owner lets the cell go on after is no history: it was stopped by the line, and a line that its own stops
// drew from would never reach past what it was, so the next work's return keeps the line of the two rows as before.
#[test]
fn a_cell_asking_for_calls_a_second_time_waits_at_the_line_of_the_history_and_the_row_let_go_on_is_no_value_of_it() {
    let mut h = harness();
    two_rows_of_one_run(&mut h);
    let (third, first_call) = call(&mut h, None);
    h.on(
        third,
        Event::Done {
            halt: first_call,
            result: "result".to_string(),
        },
    );
    assert!(
        matches!(h.decision(third), Decision::Busy { ref cell, .. } if cell.as_str() == "write"),
        "a row of one run is as long as the line, so the cell runs again: {:?}",
        h.decision(third)
    );
    let todos = ends(&mut h, third, 3_000, 10, Came::asks(vec![tool("test")]));
    h.on(
        third,
        Event::Done {
            halt: call_of(&todos),
            result: "result".to_string(),
        },
    );
    assert_eq!(
        h.decision(third),
        Decision::Wait {
            at: "write".into(),
            on: vec![Waited::Calls { runs: 2 }]
        },
        "two runs in a row are past the line of one, though the flow allows three"
    );
    let line = Some(decide::CallsLine {
        allowed: 1,
        samples: 2,
        whole_flow: false,
    });
    let kept = h.d().work(third).expect("the work");
    assert_eq!(kept.work.records.returned.last().expect("a return").calls_line, line);
    h.on(third, Event::LetGo { cell: "write".into() });
    ends(&mut h, third, 3_000, 10, hands_in(&[("text", None)]));
    merges(&mut h, third, 4_000);
    assert_eq!(h.decision(third), Decision::Ended(End::Merged));
    let (fourth, _) = call(&mut h, None);
    let kept = h.d().work(fourth).expect("the work");
    assert_eq!(
        kept.work.records.returned[0].calls_line, line,
        "the row of two that was let go on is not a third row of the history"
    );
}

/// The flow `plain` as a first version, with its cells numbered.
fn plain_numbered() -> Compiled {
    plain_as(["W1", "M1"], "")
}

/// The flow `plain` as a later version, whose two cells are renumbered to stages of their own and nothing else differs.
fn plain_renumbered() -> Compiled {
    plain_as(["V1", "N1"], r#"earlier_ids = [{ ids = { W1 = "V1", M1 = "N1" } }]"#)
}

/// The cell of the flow with this id.
fn cell_of<'a>(compiled: &'a Compiled, id: &str) -> &'a flow::CellSpec {
    (compiled.cells.iter()).find(|c| c.id.as_str() == id).expect("the cell")
}

// What works that ended on an earlier version add to the histories their flow's lines are drawn from is counted for the
// cells they are now, read through the renumbering since (decision `a-move-is-read-through-the-renumberings`, principle
// the-past-as-it-ran): the rounds each of them was judged by, the rows of runs that only asked for calls, and the rounds
// of the engine's act that came back. Three works go through the writer, which asks for a tool once, and the merge; the
// flow then gets a version that renumbers both cells. Reference: what each read gave as the works were on the version
// they ran, and the line of the history by hand: three merges of four seconds are a line of four seconds, and a row of
// one run each is a line of one. Fails where a cell is read under the id the work recorded, which the flow installed has
// no longer: the third work is judged by nothing, the writer has no line of calls, and the merge has no line of time.
#[test]
fn what_works_ended_on_an_earlier_version_add_to_the_histories_counts_for_the_cells_they_are_now() {
    let mut h = H::with_policy(vec![plain_numbered()], SLOTS, Some(policy));
    // The works are built as the other tests of this module build theirs, and what this one is about is what a start
    // makes of them: the harness checks all the store holds once, as the engine starts on the later version, and not
    // after each of the calls that build the works.
    h.checking = false;
    let mut third = None;
    for (ms, usd) in [(10_000, 1_000), (20_000, 2_000), (100_000, 50_000)] {
        let (work, _) = call(&mut h, Some((2_000, "result".to_string())));
        ends(&mut h, work, ms, usd, hands_in(&[("text", None)]));
        merges(&mut h, work, 4_000);
        assert_eq!(h.decision(work), Decision::Ended(End::Merged));
        third = Some(work);
    }
    let third = third.expect("a work");
    let (_, fresh) = h.add_let_on(new_item("a", &[], "plain"));
    let now = Time(h.clock);
    let judged_of = |h: &H| -> Vec<String> {
        (h.d().judged(None, now).rounds.iter())
            .filter(|((work, ..), _)| *work == third)
            .map(|(key, round)| format!("{key:?} {round:?}"))
            .collect()
    };
    let before = judged_of(&h);
    assert!(
        before.len() >= 3 && before.iter().any(|round| round.contains("Some(Against")),
        "the third work's writer rounds and merge are judged by those before it: {before:?}"
    );
    let line = decide::CallsLine {
        allowed: 1,
        samples: 3,
        whole_flow: false,
    };
    assert_eq!(h.d().calls_line(fresh, &"W1".into()), Some(line));
    let numbered = plain_numbered();
    assert_eq!(h.d().lines(fresh, cell_of(&numbered, "M1")).act_time, Some(4_000.0));

    h.checking = true;
    h.install(vec![plain_renumbered()]);
    // The work every other stands under is of the flow that is the same in both versions, and stays on it.
    let ended: Vec<_> = (h.d().works())
        .filter(|k| k.head.flow == "plain" && k.head.number != fresh)
        .collect();
    assert_eq!(ended.len(), 3, "the three works that merged");
    for work in ended {
        assert!(!work.on.installed(), "work {} ended on its version", work.head.number.0);
    }
    assert_eq!(
        judged_of(&h),
        before,
        "the third work is judged as it was by the rounds of the same cells"
    );
    assert_eq!(h.d().calls_line(fresh, &"V1".into()), Some(line));
    let renumbered = plain_renumbered();
    assert_eq!(h.d().lines(fresh, cell_of(&renumbered, "N1")).act_time, Some(4_000.0));
}
