//! A run that asks for calls and deals with nothing is not counted toward the limit of calls where a request it asked
//! was new to its cell's row of calls: the engine judges that as it takes the return and keeps it
//! ([`decide::records::CallEvidence::NewRequests`]); the walk reads only that (decision
//! the-limit-of-calls-is-the-line-of-the-cells-history).

use super::*;

/// A cell whose flow limit is high, so that the line a run is given is what stops it.
fn researching() -> World {
    let mut researching = cell("research", &["brief"], &["plan"]);
    researching.calls = 40;
    let mut w = World::with_gate(vec![researching]);
    w.person_writes("brief");
    w
}

/// The cell asks for a call, its history giving the line of four, and the call has its result.
fn asks(w: &mut World, anew: bool) {
    w.start("research");
    let call = if anew {
        w.asks_anew("research")
    } else {
        w.asks("research", None)
    };
    w.gives_line(4, false);
    w.done(call);
}

fn runs_on(w: &World) -> bool {
    matches!(w.decide(), Decision::Run { cell, .. } if cell.as_str() == "research")
}

#[test]
fn runs_each_asking_a_new_request_do_not_stop_the_cell_at_its_line() {
    let mut w = researching();
    for _ in 0..7 {
        asks(&mut w, true);
        assert!(runs_on(&w), "{:?}", w.decide());
    }
}

#[test]
fn runs_asking_no_new_request_stop_the_cell_at_the_first_past_its_line() {
    let mut w = researching();
    for _ in 0..4 {
        asks(&mut w, false);
        assert!(runs_on(&w), "a row as long as the line is let end");
    }
    asks(&mut w, false);
    assert_eq!(w.decide(), wait("research", vec![Waited::Calls { runs: 5 }]));
}

#[test]
fn a_run_that_asks_a_new_request_ends_the_count_of_those_before_it() {
    let mut w = researching();
    for _ in 0..4 {
        asks(&mut w, false);
    }
    asks(&mut w, true);
    assert!(runs_on(&w), "the run with a new request is no run that only asked");
    for _ in 0..3 {
        asks(&mut w, false);
        assert!(runs_on(&w), "three runs since are within the line");
    }
    asks(&mut w, false);
    assert!(runs_on(&w), "four runs since are as long as the line");
    asks(&mut w, false);
    assert_eq!(w.decide(), wait("research", vec![Waited::Calls { runs: 5 }]));
}

#[test]
fn the_runs_since_a_new_request_are_counted_even_where_none_of_them_is_new() {
    let mut w = researching();
    asks(&mut w, true);
    for _ in 0..5 {
        asks(&mut w, false);
    }
    assert_eq!(w.decide(), wait("research", vec![Waited::Calls { runs: 5 }]));
}

#[test]
fn rows_of_runs_are_ended_by_a_run_with_a_new_request_in_the_history_of_the_limit() {
    let mut w = researching();
    asks(&mut w, false);
    asks(&mut w, false);
    asks(&mut w, true);
    asks(&mut w, false);
    w.start("research");
    let ended = w.finish("research", &[("plan", Matters)]);
    assert_eq!(
        decide::streaks(&w.records),
        vec![
            decide::Streak {
                cell: "research".into(),
                runs: 2,
                at: w.records.finished[2].at,
            },
            decide::Streak {
                cell: "research".into(),
                runs: 1,
                at: ended,
            },
        ],
        "two runs that only asked, ended by the run with a new request; then one, ended by the run that wrote"
    );
}

#[test]
fn the_calls_the_cells_runs_asked_in_its_row_are_those_since_its_latest_run_that_dealt_with_something() {
    let mut w = researching();
    assert!(
        decide::asked_in_call_row(&w.records, &"research".into()).is_empty(),
        "a cell that has not run has asked nothing"
    );
    w.start("research");
    let first = w.asks("research", None);
    w.done(first);
    w.start("research");
    let second = w.asks_anew("research");
    w.done(second);
    assert_eq!(
        decide::asked_in_call_row(&w.records, &"research".into()),
        vec![second, first],
        "the latest run's calls first"
    );
    w.start("research");
    w.finish("research", &[("plan", Matters)]);
    assert!(
        decide::asked_in_call_row(&w.records, &"research".into()).is_empty(),
        "a run that wrote ends the row"
    );
    w.person_writes("brief");
    w.start("research");
    let third = w.asks("research", None);
    w.done(third);
    assert_eq!(decide::asked_in_call_row(&w.records, &"research".into()), vec![third]);
}

/// The cell's run asks for a call whose finish waits for its result, as a run of a cell that is given a datum its calls
/// can dispose of does ([`decide::records::CallEvidence::Track`]), the line given being four, and the call has its
/// result. The return asked a request new to the cell's row where `anew`.
fn asks_tracked(w: &mut World, anew: bool) {
    use decide::records::{CallEvidence, CallProgress};
    w.start("research");
    let run = w.open("research");
    w.returns("research");
    let call = HaltId(w.id());
    let at = w.tick();
    w.records.push_halted(decide::Halted {
        halt: call,
        run,
        on: None,
        at,
    });
    let at = w.tick();
    w.records.push_call_progress(CallProgress {
        at,
        evidence: CallEvidence::Track {
            run,
            block: "brief".into(),
            from: None,
            through: at,
        },
    });
    if anew {
        let at = w.tick();
        w.records.push_call_progress(CallProgress {
            at,
            evidence: CallEvidence::NewRequests { run, halts: vec![call] },
        });
    }
    w.finish_dealing("research", &[], &[]);
    w.gives_line(4, false);
    w.done(call);
}

#[test]
fn a_run_whose_finish_waits_for_its_results_is_counted_unless_it_asked_a_new_request() {
    let mut w = researching();
    for _ in 0..4 {
        asks_tracked(&mut w, false);
        assert!(runs_on(&w), "a row as long as the line is let end: {:?}", w.decide());
    }
    asks_tracked(&mut w, false);
    assert_eq!(w.decide(), wait("research", vec![Waited::Calls { runs: 5 }]));
    let mut w = researching();
    for _ in 0..7 {
        asks_tracked(&mut w, true);
        assert!(runs_on(&w), "{:?}", w.decide());
    }
}
