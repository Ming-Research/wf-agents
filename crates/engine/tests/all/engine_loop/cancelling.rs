//! A cancel: nothing of the work goes on. Each open run is abandoned, run by run in the order they started: its round
//! under way is stopped and the calls it rests at are withdrawn; and the calls a cell waits for the results of are
//! withdrawn as the work ends. Each is to be done until the driver says it was.

use super::*;

/// The runs recorded as abandoned, in order.
fn abandoned(w: &W) -> Vec<RunId> {
    w.work.records.abandoned.iter().map(|a| a.run).collect()
}

#[test]
fn a_cancel_stops_the_round_under_way_and_abandons_its_run() {
    let (mut w, write, _) = W::requested();
    let stop = vec![Effect::Stop { run: write }];
    assert_eq!(w.on(Event::Cancelled { why: None }), stop);
    assert_eq!(abandoned(&w), vec![write]);
    assert_eq!(pending(&w.flow, &w.work), stop);
}

#[test]
fn a_cancel_withdraws_the_calls_a_cell_waits_for_in_the_order_they_were_made() {
    let (mut w, write, _) = W::requested();
    let calls = calls_of(&w.returns(write, Came::asks(vec![tool("a"), tool("b"), tool("c")])));
    w.done(calls[0].0);
    let withdrawn = vec![
        Effect::Withdraw { halt: calls[1].0 },
        Effect::Withdraw { halt: calls[2].0 },
    ];
    assert_eq!(w.on(Event::Cancelled { why: None }), withdrawn);
    // The run that asked had finished: none is abandoned.
    assert_eq!(abandoned(&w), Vec::<RunId>::new());
    assert!(w.work.records.finished.iter().any(|f| f.run == write));
    assert_eq!(pending(&w.flow, &w.work), withdrawn);
}

/// The judge waits for a tool it asked for, and the writer, before it, runs again for a new request.
fn two_open() -> (W, RunId, HaltId, RunId) {
    let (mut w, write, _) = W::requested();
    let judge = round(&w.returns(write, hands_in(&[("text", None)]))).0;
    let call = calls_of(&w.returns(judge, Came::asks(vec![tool("a")])))[0].0;
    let (effects, _) = w.person_writes("request");
    let again = round(&effects).0;
    (w, judge, call, again)
}

#[test]
fn a_cancel_stops_every_open_run_in_the_order_the_runs_started_and_withdraws_the_calls_as_the_work_ends() {
    let (mut w, judge, call, again) = two_open();
    // The open run is stopped as it is abandoned. The work has not ended while that round is being stopped, so the call
    // the judge waits for is not withdrawn yet.
    assert_eq!(w.on(Event::Cancelled { why: None }), vec![Effect::Stop { run: again }]);
    assert_eq!(abandoned(&w), vec![again]);
    assert!(w.work.records.finished.iter().any(|f| f.run == judge));
    // What is pending is said run by run, in the order they started.
    let pending_now = pending(&w.flow, &w.work);
    let [Effect::Halt { halt: c, run, .. }, Effect::Stop { run: stopped }] = pending_now.as_slice() else {
        panic!("{pending_now:?}");
    };
    assert_eq!((*c, *run, *stopped), (call, judge, again));
    // The round has come back: the work has ended, and the call is withdrawn as it does.
    assert_eq!(
        w.returns(again, hands_in(&[("text", None)])),
        vec![Effect::Withdraw { halt: call }]
    );
}

#[test]
fn a_stop_and_a_withdrawal_are_pending_until_the_round_has_ended_and_the_call_has_its_result() {
    let (mut w, _, call, again) = two_open();
    w.on(Event::Cancelled { why: None });
    // The work has ended as its round came back, and withdraws the call it waited for the result of.
    assert_eq!(
        w.returns(again, hands_in(&[("text", None)])),
        vec![Effect::Withdraw { halt: call }]
    );
    assert_eq!(pending(&w.flow, &w.work), vec![Effect::Withdraw { halt: call }]);
    // Nothing of it is under way then, and what it holds is let go.
    let release = vec![Effect::Release {
        end: decide::End::Cancelled,
    }];
    assert_eq!(w.done(call), release);
    assert_eq!(pending(&w.flow, &w.work), release);
}

#[test]
fn what_a_stopped_round_returns_and_a_withdrawn_calls_result_change_nothing_but_saying_they_were_done() {
    let (mut w, _, call, again) = two_open();
    w.on(Event::Cancelled { why: None });
    let before = w.work.clone();
    w.returns(again, hands_in(&[("text", None)]));
    w.done(call);
    let mut after = w.work.clone();
    // What changed is the round's end and the call's result, and nothing else.
    let returned = after.records.change_in_place(|r| r.returned.pop());
    assert_eq!(returned.map(|r| r.run), Some(again));
    let done = after.records.change_in_place(|r| r.done.pop());
    assert_eq!(done.map(|d| d.halt), Some(call));
    assert!(after.results.remove(&call).is_some());
    // And when each was taken, and what the stopped round took.
    assert_eq!(after.moments.len(), before.moments.len() + 2);
    after.moments.truncate(before.moments.len());
    assert!(after.spent.remove(&(again, 1)).is_some());
    assert_eq!(after, before);
    assert_eq!(w.decision(), decide::Decision::Ended(decide::End::Cancelled));
}

#[test]
fn a_second_cancel_gives_nothing_and_changes_nothing() {
    let (mut w, ..) = two_open();
    w.on(Event::Cancelled { why: None });
    let before = w.work.clone();
    assert_eq!(w.on(Event::Cancelled { why: None }), vec![]);
    assert_eq!(w.work, before);
}

#[test]
fn a_cancel_withdraws_the_owners_call_at_a_limit() {
    let (mut w, write, _) = W::requested();
    w.returns(write, wanting());
    w.returns(write, wanting());
    let call = calls_of(&w.returns(write, wanting()))[0].0;
    assert_eq!(
        w.on(Event::Cancelled { why: None }),
        vec![Effect::Withdraw { halt: call }]
    );
}
