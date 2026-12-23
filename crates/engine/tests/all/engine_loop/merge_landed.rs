//! A merge request the engine sent that landed on main ends its work as merged, whatever became of the round that made
//! the merge: the work has no merge left to make, and main moving with its own commit runs no cell before it.

use super::*;

const MERGED: Effect = Effect::Release {
    end: decide::End::Merged,
};

/// The work with its merge's round under way, and the run of the merge.
fn merging() -> (W, RunId) {
    let (mut w, write, _) = W::requested();
    w.lets_merge();
    let judge = round(&w.returns(write, hands_in(&[("text", None)]))).0;
    let merge = round(&w.returns(judge, hands_in(&[("verdict", Some("yes"))]))).0;
    (w, merge)
}

fn sent() -> Event {
    Event::MergeSent {
        pull: 616,
        checked: "c0ffee".to_string(),
    }
}

fn settled(landed: bool) -> Event {
    Event::MergeSettled {
        pull: 616,
        checked: "c0ffee".to_string(),
        landed,
    }
}

/// The round of the run fails in passing: the work waits to try it again.
fn failed_in_passing(run: RunId) -> Event {
    Event::Failed {
        run,
        why: "GitHub did not answer.".to_string(),
        failure: decide::run::Failure::Passing,
        resets: None,
        hindrance: None,
        spent: spent(1),
        stopped_after_ms: None,
    }
}

/// The round of the run fails in a way that pauses the work, as GitHub's refusal to close a pull request did.
fn refused(run: RunId) -> Event {
    Event::Failed {
        run,
        why: "HTTP 422: Validation Failed; This issue was closed by another request.".to_string(),
        failure: decide::run::Failure::Other,
        resets: None,
        hindrance: None,
        spent: spent(1),
        stopped_after_ms: None,
    }
}

/// The work with the merge's round failed after the merge landed, and what the failure gave.
fn landed_and_failed() -> (W, RunId, Vec<Effect>) {
    let (mut w, merge) = merging();
    w.on(sent());
    w.on(settled(true));
    assert!(
        !matches!(w.decision(), decide::Decision::Ended(_)),
        "the merge round is under way and is left to return"
    );
    let effects = w.on(refused(merge));
    (w, merge, effects)
}

// The order of work 683's records: the merge request kept and answered as landed, the round failed, the engine paused
// the work, and main moved with the merge's own commit. The work has ended as merged, its run abandoned, and the write
// of main runs no cell before the merge; the owner's letting it on, which 683 needed, is refused as it has ended. Fails
// where the failed round keeps the work from ending, which then runs the writer again for main's new head.
#[test]
fn a_work_whose_merge_landed_has_ended_as_merged_whatever_failed_after_it_and_main_moving_runs_no_cell() {
    let (mut w, merge, effects) = landed_and_failed();
    assert_eq!(effects, vec![MERGED], "what the work holds is let go at once");
    assert_eq!(w.decision(), decide::Decision::Ended(decide::End::Merged));
    assert_eq!(
        w.work.records.abandoned.iter().map(|a| a.run).collect::<Vec<_>>(),
        [merge]
    );
    assert!(
        decide::pause(&w.work.records).is_some(),
        "the failure paused the work as it does any"
    );
    let runs = w.work.records.started.len();
    w.on(wrote("main", Outsider::Outside, true, None));
    assert_eq!(w.work.records.started.len(), runs, "main's new head runs no cell");
    // Letting it on is refused: it has ended, and nothing of what it holds waits for it.
    assert_eq!(w.refused(Event::Resumed), Refused::HasEnded(decide::End::Merged));
    assert_eq!(w.decision(), decide::Decision::Ended(decide::End::Merged));
    assert_eq!(pending(&w.flow, &w.work), vec![MERGED]);
}

// The order of the records of works 807 and 1162: the request answered as landed, then the merge's round failed and
// its run abandoned. The merge is kept all the same, with the commit the request asked to merge as the one that landed.
// Fails where the merge is kept only by the round that made it.
#[test]
fn a_merge_that_landed_is_kept_though_its_round_failed_after_it() {
    let (w, ..) = landed_and_failed();
    let kept: Vec<(&str, &str)> = (w.work.merges.iter())
        .map(|m| (m.checked.as_str(), m.commit.as_str()))
        .collect();
    assert_eq!(kept, [("c0ffee", "c0ffee")]);
}

// The same, with nobody to let the work on: the pause the failure gave stands, and what the work holds is let go all the
// same, as a work that has ended has nothing to wait for. Fails where the pause is read as a failure to let go.
#[test]
fn the_pause_a_failed_merge_round_gave_a_work_that_merged_does_not_keep_it_from_letting_go() {
    let (w, _, effects) = landed_and_failed();
    assert_eq!(effects, vec![MERGED]);
    let pause = decide::pause(&w.work.records).expect("the work is paused");
    assert_eq!(pause.by, Pauser::Engine);
    assert!(
        decide::ended_at(decide::End::Merged, &w.work.records).expect("it ended") > pause.at,
        "it ended after the pause the failure gave"
    );
}

// The owner's word that the pull request merged outside the engine finds the work ended as merged, and is refused.
#[test]
fn a_work_whose_merge_landed_takes_no_merge_outside_the_engine() {
    let (mut w, _, _) = landed_and_failed();
    let outside = Event::MergedOutside { pull: 616, why: None };
    assert_eq!(w.refused(outside), Refused::AlreadyStopped);
}

// A work whose merge landed while its merge run rests at the wait before the round is tried again, as a work found in the
// state work 683 was left in, abandons that run and withdraws its wait; it has ended, and lets go once the wait has its
// result. Fails where the wait stays open and the work with it.
#[test]
fn a_work_whose_merge_landed_abandons_a_run_resting_at_a_wait_and_withdraws_it_before_it_has_ended() {
    let (mut w, merge) = merging();
    w.on(sent());
    w.on(failed_in_passing(merge));
    let wait = w
        .work
        .records
        .halted
        .last()
        .expect("the failed round makes a wait")
        .halt;
    assert!(w.work.records.abandoned.is_empty() && !matches!(w.decision(), decide::Decision::Ended(_)));
    assert_eq!(w.on(settled(true)), vec![Effect::Withdraw { halt: wait }]);
    assert_eq!(
        w.work.records.abandoned.iter().map(|a| a.run).collect::<Vec<_>>(),
        [merge]
    );
    assert_eq!(w.decision(), decide::Decision::Ended(decide::End::Merged));
    assert_eq!(w.done(wait), vec![MERGED]);
}

// A merge request with no answer, or one answered as not landed, ends nothing: the failed round pauses the work as any,
// and nothing is let go of. Fails where a request that may not have landed ends the work.
#[test]
fn a_work_whose_merge_request_has_no_answer_or_did_not_land_has_not_ended_when_its_merge_round_fails() {
    for answered in [None, Some(false)] {
        let (mut w, merge) = merging();
        w.on(sent());
        if let Some(landed) = answered {
            w.on(settled(landed));
        }
        let effects = w.on(refused(merge));
        assert!(!effects.contains(&MERGED), "answered {answered:?}: {effects:?}");
        assert!(
            !matches!(w.decision(), decide::Decision::Ended(_)),
            "answered {answered:?}: {:?}",
            w.decision()
        );
        assert!(w.work.records.abandoned.is_empty(), "answered {answered:?}");
    }
}

// A merge that landed and whose round returned what it writes ends the work from the run's finish, as a merge always
// has: the landing moves nothing. Fails where the finish is no longer what ends it.
#[test]
fn a_merge_that_landed_and_whose_round_returned_ends_the_work_at_the_runs_finish() {
    let (mut w, merge) = merging();
    w.on(sent());
    w.on(settled(true));
    let effects = w.returns(merge, hands_in(&[("merged", None)]));
    assert_eq!(effects, vec![MERGED]);
    assert_eq!(w.decision(), decide::Decision::Ended(decide::End::Merged));
    assert!(
        w.work.records.abandoned.is_empty(),
        "the run finished, and was not abandoned"
    );
    let finish = w.work.records.finished.last().expect("the merge finished");
    assert_eq!(finish.run, merge);
    assert!(finish.writes.iter().any(|write| write.block == BlockId::from("merged")));
    assert_eq!(
        decide::ended_at(decide::End::Merged, &w.work.records),
        Some(w.last_finished())
    );
}
