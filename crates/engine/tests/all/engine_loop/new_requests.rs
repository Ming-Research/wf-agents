//! A return that asks for calls and deals with nothing: the engine judges, as it takes the return, which of the requests
//! it asks, of the tools the flow says a new request is progress of, were new to its cell's row of calls, and keeps
//! that as evidence the deciding code reads (decision the-limit-of-calls-is-the-line-of-the-cells-history).

use decide::records::CallEvidence;

use super::*;

fn asking(name: &str, input: &str) -> Ask {
    Ask::Tool {
        name: name.to_string(),
        input: input.to_string(),
    }
}

/// A work whose flow says that a request of `query` and `version` new to its cell's row of calls is progress.
fn requested() -> (W, RunId, Seq) {
    let (mut w, write, request) = W::requested();
    w.flow.progress_tools = ["query", "version"].map(str::to_string).into();
    (w, write, request)
}

/// The runs that asked a request new to their rows, and the calls of those requests.
fn new_requests(w: &W) -> Vec<(RunId, Vec<HaltId>)> {
    (w.work.records.call_progress.iter())
        .filter_map(|entry| match &entry.evidence {
            CallEvidence::NewRequests { run, halts } => Some((*run, halts.clone())),
            _ => None,
        })
        .collect()
}

/// The calls have their results, and the cell is entered again for them: the run of that round.
fn answered(w: &mut W, calls: &[HaltId]) -> RunId {
    let mut effects = Vec::new();
    for call in calls {
        effects = w.done(*call);
    }
    round(&effects).0
}

fn halts_of(effects: &[Effect]) -> Vec<HaltId> {
    calls_of(effects).iter().map(|(halt, ..)| *halt).collect()
}

#[test]
fn a_request_is_new_the_first_time_its_cell_asks_it_and_the_same_one_is_not_new_again_in_the_row() {
    let (mut w, write, _) = requested();
    let first = halts_of(&w.returns(
        write,
        Came::asks(vec![asking("query", r#"{"sql": "select 1", "rows": 3}"#)]),
    ));
    assert_eq!(new_requests(&w), vec![(write, first.clone())]);
    // The evidence is kept before the run's finish, as the return is taken.
    let finished = w.work.records.finished.last().expect("the run finished").at;
    assert!(w.work.records.call_progress.iter().all(|entry| entry.at < finished));
    let again = answered(&mut w, &first);
    // The same request, its keys in another order and spaced otherwise, is the same.
    let second = halts_of(&w.returns(
        again,
        Came::asks(vec![asking("query", r#"{"rows":3,"sql":"select 1"}"#)]),
    ));
    assert_eq!(new_requests(&w).len(), 1, "the same request was judged new");
    let third_run = answered(&mut w, &second);
    // It asks it once more, and a request of another tool beside it: only that one is new.
    let third = halts_of(&w.returns(
        third_run,
        Came::asks(vec![
            asking("query", r#"{"sql": "select 1", "rows": 3}"#),
            asking("version", r#"{"block": "request", "version": 1}"#),
        ]),
    ));
    assert_eq!(new_requests(&w).len(), 2);
    assert_eq!(new_requests(&w)[1], (third_run, vec![third[1]]));
}

#[test]
fn a_request_is_new_again_once_its_cell_has_handed_something_in() {
    let (mut w, write, _) = requested();
    let query = r#"{"sql": "select 1"}"#;
    let calls = halts_of(&w.returns(write, Came::asks(vec![asking("query", query)])));
    let write = answered(&mut w, &calls);
    let judge = round(&w.returns(write, hands_in(&[("text", None)]))).0;
    let (write, cell, ..) = round(&w.returns(judge, hands_in(&[("opinions", None)])));
    assert_eq!(cell, "write");
    let again = halts_of(&w.returns(write, Came::asks(vec![asking("query", query)])));
    let evidence = new_requests(&w);
    assert_eq!(
        evidence.len(),
        2,
        "the same request after the cell handed something in is new"
    );
    assert_eq!(evidence[1], (write, again));
}

#[test]
fn a_tool_that_does_not_say_a_new_request_is_progress_gets_no_evidence() {
    let (mut w, write, _) = requested();
    w.returns(write, Came::asks(vec![asking("run_tests", "{}"), asking("fork", "{}")]));
    assert_eq!(new_requests(&w), vec![]);
}

#[test]
fn a_flow_that_says_no_tool_gives_no_evidence() {
    let (mut w, write, _) = W::requested();
    w.returns(write, Came::asks(vec![asking("query", r#"{"sql": "select 1"}"#)]));
    assert_eq!(new_requests(&w), vec![]);
}

#[test]
fn a_run_that_hands_something_in_gets_no_evidence() {
    let (mut w, write, _) = requested();
    w.returns(write, hands_in(&[("text", None)]));
    assert_eq!(new_requests(&w), vec![]);
}

#[test]
fn a_cell_asking_a_new_request_in_each_run_is_not_stopped_and_one_asking_the_same_one_is() {
    assert_new_requests_break_the_streak("query", |n| format!(r#"{{"sql": "select {n}"}}"#));
}

#[test]
fn new_item_text_pages_break_the_streak_and_repeating_a_page_reaches_the_limit() {
    assert_new_requests_break_the_streak("item_text", |n| {
        format!(r#"{{"item":7,"block":"conclusion","version":4,"from":{n}}}"#)
    });
}

fn assert_new_requests_break_the_streak(tool: &str, request: impl Fn(u64) -> String) {
    let (mut w, mut write, _) = W::requested();
    w.flow.progress_tools = repo_flows::beside().progress_tools();
    // More runs than the flow's three that only ask, each asking something new.
    for n in 0..6 {
        let calls = halts_of(&w.returns(write, Came::asks(vec![asking(tool, &request(n))])));
        write = answered(&mut w, &calls);
    }
    assert_eq!(new_requests(&w).len(), 6);
    // Then the same request, asked before, again and again: the third such run is past the limit of three.
    let mut runs = 0;
    loop {
        let calls = halts_of(&w.returns(write, Came::asks(vec![asking(tool, &request(0))])));
        runs += 1;
        let effects = w.done(calls[0]);
        if effects.is_empty() {
            break;
        }
        write = round(&effects).0;
    }
    assert_eq!(runs, 3);
    assert_eq!(new_requests(&w).len(), 6);
    assert_eq!(
        w.decision(),
        decide::Decision::Wait {
            at: "write".into(),
            on: vec![decide::Waited::Calls { runs: 3 }],
        }
    );
}

#[test]
fn a_view_asked_again_to_check_an_act_in_the_next_run_is_a_repeat_and_counts_toward_the_limit() {
    let (mut w, write, _) = requested();
    w.flow.progress_tools = ["act", "look"].map(str::to_string).into();
    let act = r#"{"acts": [{"act": "tell", "to": 3, "words": "go"}]}"#;
    let look = r#"[{"item": 7}]"#;
    let calls = halts_of(&w.returns(write, Came::asks(vec![asking("act", act), asking("look", look)])));
    assert_eq!(new_requests(&w), vec![(write, calls.clone())]);
    let mut write = answered(&mut w, &calls);
    // The same view alone in each run after: none is new, and the third such run is past the limit of three.
    let mut runs = 0;
    loop {
        let calls = halts_of(&w.returns(write, Came::asks(vec![asking("look", look)])));
        runs += 1;
        let effects = w.done(calls[0]);
        if effects.is_empty() {
            break;
        }
        write = round(&effects).0;
    }
    assert_eq!(runs, 3);
    assert_eq!(new_requests(&w).len(), 1, "the same view was judged new");
    assert_eq!(
        w.decision(),
        decide::Decision::Wait {
            at: "write".into(),
            on: vec![decide::Waited::Calls { runs: 3 }],
        }
    );
}

/// A return that asks for a run of the tests, its round having ended with the work's branch at this tree.
fn tested_at(tree: &str) -> Came {
    Came {
        branch_tree: Some(tree.to_string()),
        ..Came::asks(vec![asking("run_tests", "{}")])
    }
}

/// Has the cell ask for a run of the tests at each tree in turn, each answered, until the walk runs it no more: how many
/// of the trees it asked at.
fn tested_in_turn(w: &mut W, write: &mut RunId, trees: &[&str]) -> usize {
    for (n, tree) in trees.iter().enumerate() {
        let calls = halts_of(&w.returns(*write, tested_at(tree)));
        let effects = w.done(calls[0]);
        if effects.is_empty() {
            return n + 1;
        }
        *write = round(&effects).0;
    }
    trees.len()
}

/// The walk holds the work at the flow's limit of three runs that only asked for calls.
fn assert_held_at_three(w: &W) {
    assert_eq!(
        w.decision(),
        decide::Decision::Wait {
            at: "write".into(),
            on: vec![decide::Waited::Calls { runs: 3 }],
        }
    );
}

// The same words run the tests of changed code, which the branch shows: a run that ends at a tree new to its row is not
// one that only asked for calls. A tree the row had is not new again. Fails where changed code counts toward the limit,
// or a change undone counts as progress.
#[test]
fn a_run_ending_on_a_branch_tree_new_to_its_row_breaks_the_streak_and_one_had_before_does_not() {
    let (mut w, mut write, _) = W::requested();
    let changing = ["a", "b", "c", "d", "e", "f"];
    assert_eq!(tested_in_turn(&mut w, &mut write, &changing), 6);
    assert_eq!(tested_in_turn(&mut w, &mut write, &["a", "b", "a", "c"]), 3);
    assert_held_at_three(&w);
}

#[test]
fn a_cell_testing_one_tree_again_and_again_is_stopped_at_the_limit() {
    let (mut w, mut write, _) = W::requested();
    assert_eq!(tested_in_turn(&mut w, &mut write, &["a"; 5]), 3);
    assert_held_at_three(&w);
}

// A request of the tests that names another commit is new whether the branch moved or not, as the shipped flow says; the
// same words at the same tree are not. Fails where the shipped flow does not say a new run of the tests is progress.
#[test]
fn a_run_of_the_tests_naming_a_new_commit_breaks_the_streak_with_the_branch_still() {
    let (mut w, mut write, _) = W::requested();
    w.flow.progress_tools = repo_flows::beside().progress_tools();
    for n in 0..6 {
        let came = Came {
            branch_tree: Some("a".to_string()),
            ..Came::asks(vec![asking("run_tests", &format!(r#"{{"commit":"c{n}"}}"#))])
        };
        let calls = halts_of(&w.returns(write, came));
        write = answered(&mut w, &calls);
    }
    let again = [r#"{"commit":"c0"}"#; 5];
    let mut runs = 0;
    for request in again {
        let came = Came {
            branch_tree: Some("a".to_string()),
            ..Came::asks(vec![asking("run_tests", request)])
        };
        let calls = halts_of(&w.returns(write, came));
        runs += 1;
        let effects = w.done(calls[0]);
        if effects.is_empty() {
            break;
        }
        write = round(&effects).0;
    }
    assert_eq!(runs, 3);
    assert_held_at_three(&w);
}

/// The call that first asked each call's request, as the work keeps it.
fn first_of(w: &W, calls: &[HaltId]) -> Vec<Option<HaltId>> {
    calls.iter().map(|call| w.work.first_asked.get(call).copied()).collect()
}

// Every call of a tool keeps the call that first asked its request, of its tool, in its cell's row and its return:
// itself where new, whatever the flow says of progress. Fails where a repeat is kept as new or names a later call, a
// tool the flow says nothing of is not judged, or the row is not ended by handing something in.
#[test]
fn every_call_keeps_the_call_that_first_asked_its_request_in_the_row() {
    let (mut w, write, _) = requested();
    w.flow.progress_tools.clear();
    let query = r#"{"sql": "select 1", "rows": 3}"#;
    let first = halts_of(&w.returns(
        write,
        Came::asks(vec![
            asking("query", query),
            asking("query", r#"{"rows":3,"sql":"select 1"}"#),
            asking("run_tests", query),
        ]),
    ));
    assert_eq!(first_of(&w, &first), [Some(first[0]), Some(first[0]), Some(first[2])]);
    let again = answered(&mut w, &first);
    let second = halts_of(&w.returns(again, Came::asks(vec![asking("query", query)])));
    assert_eq!(first_of(&w, &second), [Some(first[0])]);
    let write = answered(&mut w, &second);
    let judge = round(&w.returns(write, hands_in(&[("text", None)]))).0;
    let (write, ..) = round(&w.returns(judge, hands_in(&[("opinions", None)])));
    let after = halts_of(&w.returns(write, Came::asks(vec![asking("query", query)])));
    assert_eq!(
        first_of(&w, &after),
        [Some(after[0])],
        "handing something in ends the row"
    );
    assert_eq!(new_requests(&w), vec![], "no tool says a new request is progress");
}

// What came of an answer to a query is kept at the place its answer was taken, and of no other result. Fails where it
// is dropped, kept at another place, or kept for a result that says nothing of what came of it.
#[test]
fn what_came_of_an_answer_to_a_query_is_kept_where_the_answer_was_taken() {
    let (mut w, write, _) = requested();
    let calls = halts_of(&w.returns(write, Came::asks(vec![asking("query", "a"), asking("version", "b")])));
    let outcome = work::QueryOutcome {
        failed: true,
        reads: "{}".to_string(),
    };
    w.on(Event::Queried {
        halt: calls[0],
        result: "The query failed.".to_string(),
        outcome: outcome.clone(),
    });
    w.done(calls[1]);
    let done = w.work.records.done_at(calls[0]).expect("answered");
    let kept: Vec<_> = w.work.query_outcomes.iter().cloned().collect();
    assert_eq!(
        kept,
        [work::Queried {
            at: done,
            halt: calls[0],
            outcome
        }]
    );
}
