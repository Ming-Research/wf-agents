//! A merge outside the engine: the work's item was done in a session and its pull request merged there, so nothing of
//! the work goes on. As a cancel does, it abandons each open run, stopping the round under way, withdraws the calls a
//! cell waits for, and lets go of what the work holds once nothing is under way; but it ends as that and not as a
//! cancel, and a work takes only one of the two.

use super::*;

const MERGED_OUTSIDE: Effect = Effect::Release {
    end: decide::End::MergedOutside,
};

/// The merge outside the engine of pull request 559, with its reason.
fn outside() -> Event {
    Event::MergedOutside {
        pull: 559,
        why: Some("Done in a session.".to_string()),
    }
}

/// The runs recorded as abandoned, in order.
fn abandoned(w: &W) -> Vec<RunId> {
    w.work.records.abandoned.iter().map(|a| a.run).collect()
}

#[test]
fn a_merge_outside_the_engine_stops_the_round_under_way_abandons_its_run_and_keeps_the_pull_request_and_why() {
    let (mut w, write, _) = W::requested();
    let stop = vec![Effect::Stop { run: write }];
    assert_eq!(w.on(outside()), stop);
    assert_eq!(abandoned(&w), vec![write]);
    assert_eq!(pending(&w.flow, &w.work), stop);
    let kept = w.work.records.merged_outside().expect("the merge is kept");
    assert_eq!((kept.pull, kept.why.as_deref()), (559, Some("Done in a session.")));
    assert_eq!(w.work.records.cancelled(), None, "it is no cancel");
}

/// The judge waits for a tool it asked for, and the writer, before it, runs again for a new request.
fn two_open() -> (W, HaltId, RunId) {
    let (mut w, write, _) = W::requested();
    let judge = round(&w.returns(write, hands_in(&[("text", None)]))).0;
    let call = calls_of(&w.returns(judge, Came::asks(vec![tool("a")])))[0].0;
    let (effects, _) = w.person_writes("request");
    (w, call, round(&effects).0)
}

#[test]
fn a_merge_outside_the_engine_ends_every_open_run_withdraws_the_calls_and_lets_go_once_nothing_is_under_way() {
    let (mut w, call, again) = two_open();
    // The work has not ended while its round is being stopped: the call is withdrawn as it ends.
    assert_eq!(w.on(outside()), vec![Effect::Stop { run: again }]);
    // The round stopped has returned, and the call has no result yet: it is withdrawn, and still to be.
    assert_eq!(
        w.returns(again, hands_in(&[("text", None)])),
        vec![Effect::Withdraw { halt: call }]
    );
    assert_eq!(pending(&w.flow, &w.work), vec![Effect::Withdraw { halt: call }]);
    // Nothing is under way then, and what the work holds is let go as one that did not merge.
    assert_eq!(w.done(call), vec![MERGED_OUTSIDE]);
    assert_eq!(w.decision(), decide::Decision::Ended(decide::End::MergedOutside));
    assert_eq!(pending(&w.flow, &w.work), vec![MERGED_OUTSIDE]);
}

#[test]
fn a_merge_outside_the_engine_is_refused_for_a_work_cancelled_already_and_leaves_it_as_it_was() {
    let (mut w, ..) = W::requested();
    w.on(Event::Cancelled { why: None });
    assert_eq!(w.refused(outside()), Refused::AlreadyStopped);
}

#[test]
fn a_merge_outside_the_engine_is_refused_for_a_work_whose_merge_has_a_run_under_way_or_ended() {
    let (mut w, write, _) = W::requested();
    w.lets_merge();
    let judge = round(&w.returns(write, hands_in(&[("text", None)]))).0;
    let merge = round(&w.returns(judge, hands_in(&[("verdict", Some("yes"))]))).0;
    // The merge's run is under way: the work merges as it finishes, or not at all.
    assert_eq!(w.refused(outside()), Refused::AlreadyStopped);
    w.returns(merge, hands_in(&[("merged", None)]));
    assert_eq!(w.decision(), decide::Decision::Ended(decide::End::Merged));
    assert_eq!(w.refused(outside()), Refused::AlreadyStopped);
}

/// The work with its merge's round under way, and the run of the merge.
fn merging() -> (W, RunId) {
    let (mut w, write, _) = W::requested();
    w.lets_merge();
    let judge = round(&w.returns(write, hands_in(&[("text", None)]))).0;
    let merge = round(&w.returns(judge, hands_in(&[("verdict", Some("yes"))]))).0;
    (w, merge)
}

/// The round of the run fails in passing: the work waits to try it again.
fn failed_in_passing(run: RunId) -> Event {
    Event::Failed {
        run,
        why: "GitHub did not answer.".to_string(),
        failure: decide::run::Failure::Passing,
        resets: None,
        hindrance: None,
        outside: Vec::new(),
        spent: spent(1),
        stopped_after_ms: None,
    }
}

// A work whose merge's round failed and waits to try again takes a merge outside the engine, which abandons the run:
// the run being open is no reason to refuse it. Fails where a merge outside is refused for an open run of the last
// cell alone.
#[test]
fn a_merge_outside_the_engine_is_taken_by_a_work_whose_merge_round_failed_and_waits_to_try_again() {
    let (mut w, merge) = merging();
    w.on(failed_in_passing(merge));
    w.on(outside());
    assert!(w.work.records.merged_outside().is_some(), "the merge outside is kept");
    assert!(abandoned(&w).contains(&merge), "the run of the merge is abandoned");
}

// The same work whose merge request the engine sent and has no answer to takes it too: it is the owner's word that the
// pull request merged. Once the engine's own request is known to have landed, the work has ended as merged, not as
// merged outside, and it is refused, changing nothing.
#[test]
fn a_merge_outside_the_engine_is_refused_once_the_engines_own_merge_landed_and_not_while_it_has_no_answer() {
    let sent = Event::MergeSent {
        pull: 7,
        checked: "c0ffee".to_string(),
    };
    let landed = Event::MergeSettled {
        pull: 7,
        checked: "c0ffee".to_string(),
        landed: true,
    };
    let (mut w, merge) = merging();
    w.on(sent.clone());
    w.on(failed_in_passing(merge));
    w.on(outside());
    assert!(w.work.records.merged_outside().is_some(), "the merge outside is kept");
    let (mut w, merge) = merging();
    w.on(sent);
    w.on(landed);
    w.on(failed_in_passing(merge));
    assert_eq!(w.decision(), decide::Decision::Ended(decide::End::Merged));
    assert_eq!(w.refused(outside()), Refused::AlreadyStopped);
}

#[test]
fn after_a_merge_outside_the_engine_a_cancel_a_second_merge_and_a_reopen_are_refused_and_change_nothing() {
    let (mut w, ..) = W::requested();
    w.on(outside());
    assert_eq!(w.refused(Event::Cancelled { why: None }), Refused::AlreadyStopped);
    assert_eq!(w.refused(outside()), Refused::AlreadyStopped);
    let reopened = Event::Reopened {
        why: "It was wanted after all.".to_string(),
    };
    assert_eq!(w.refused(reopened), Refused::NotCancelled);
}

#[test]
fn what_could_not_be_let_go_of_a_work_merged_outside_the_engine_pauses_it_and_letting_it_on_tries_again() {
    let (mut w, write, _) = W::requested();
    w.on(outside());
    assert_eq!(w.returns(write, hands_in(&[("text", None)])), vec![MERGED_OUTSIDE]);
    assert_eq!(
        w.on(Event::NotReleased {
            why: "the worktree is locked".to_string()
        }),
        vec![]
    );
    let pause = decide::pause(&w.work.records).expect("the work is paused");
    assert_eq!(pause.by, Pauser::Engine);
    assert_eq!(pending(&w.flow, &w.work), vec![], "it waits for the owner");
    assert_eq!(w.on(Event::Resumed), vec![MERGED_OUTSIDE], "let on, it is tried again");
    assert_eq!(w.on(Event::Released), vec![]);
    assert!(w.work.records.released().is_some());
}
