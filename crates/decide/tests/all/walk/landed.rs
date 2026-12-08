//! A work whose merge request landed, on records shaped as the engine kept them before a landed merge ended a work, and
//! at the places the decision reads: what the decision says is taken from the design tree
//! (`design/decisions/engine/walk.md`, decisions a-landed-merge-ends-the-work-as-merged and
//! a-work-is-ended-only-when-no-round-of-it-is-under-way), never from the deciding code.

use super::*;

use decide::Started;

/// The records of work 683 as the engine kept them, in their order: the merge request kept and answered as landed, the
/// merge round failed and the engine paused the work, a person let it on, and main moved: a cell before the merge ran
/// again and finished, a later round of it failed and paused the work, and the merge's run rested all along. The cell
/// `a` stands for the merge, and `b` for the cells before it.
fn work_683() -> World {
    let mut w = World::with_gate(vec![cell("b", &["brief"], &[]), cell("a", &["brief"], &[])]);
    w.person_writes("brief");
    w.run("b", &[]);
    w.start("a");
    let sent = w.merge_is_sent(616);
    w.merge_is_settled(sent, true);
    w.fails("a", "HTTP 422: This issue was closed by another request");
    w.resume();
    w.person_writes("brief");
    // The engine of that time ran what main's new head ran, whatever had been kept of the merge.
    w.run_unchecked("b");
    w.finish("b", &[]);
    w.run_unchecked("b");
    w.fails("b", "the round of the check failed");
    w
}

impl World {
    /// Starts a run of the cell with no decision to run it, as the engine did before it ended a work whose merge landed.
    fn run_unchecked(&mut self, cell: &str) {
        let run = RunId(self.id());
        let at = self.tick();
        self.records.push_started(Started {
            run,
            cell: cell.into(),
            at,
            because: Vec::new(),
            basis: BTreeMap::new(),
        });
        let at = self.tick();
        self.records.push_rounds(Round { run, at });
    }
}

// Records an engine kept before it ended such a work hold runs begun and finished after the landing and failures after
// them; the work ends all the same, each run of it that is open abandoned in turn, and it ended after every pause its
// records hold, so that none of them is read as the failure of letting go of what the work holds (as the engine reads a
// pause after the end). Fails where the end is placed at a finish before a later pause.
#[test]
fn the_records_of_683_end_as_merged_after_every_pause_they_hold() {
    let mut w = work_683();
    let mut abandoned = 0;
    while matches!(w.decide(), Decision::Abandon { .. }) {
        assert_eq!(w.abandon(), Abandoning::MergeLanded);
        abandoned += 1;
        assert!(abandoned < 10, "the walk goes on abandoning");
    }
    assert_eq!(abandoned, 2, "the merge's run and the run that failed, both at rest");
    assert_eq!(w.decide(), Decision::Ended(End::Merged));
    let last_pause = w.records.pauses.iter().map(|p| p.at).max().expect("pauses");
    let ended = decide::ended_at(End::Merged, &w.records).expect("it ended");
    assert!(
        ended > last_pause,
        "the work ended at {ended:?}, before a pause at {last_pause:?}"
    );
}

// A pause of every work going on, which the engine gave at its start while the merge round was under way, or one a
// person gave, is before the end of a landed work, which is at its run's abandon: neither is read as a failure to let go.
#[test]
fn a_pause_of_every_work_that_came_while_the_merge_round_was_under_way_is_before_the_end_of_a_landed_work() {
    for by_person in [false, true] {
        let mut w = World::with_gate(vec![cell("a", &["brief"], &[])]);
        w.person_writes("brief");
        w.start("a");
        let sent = w.merge_is_sent(616);
        w.merge_is_settled(sent, true);
        if by_person {
            w.pause_in_batch(1);
        } else {
            w.engine_pauses_in_batch("the engine started", 1);
        }
        w.fails("a", "HTTP 422");
        assert_eq!(w.abandon(), Abandoning::MergeLanded);
        assert_eq!(w.decide(), Decision::Ended(End::Merged));
        let last_pause = w.records.pauses.iter().map(|p| p.at).max().expect("pauses");
        assert!(decide::ended_at(End::Merged, &w.records).expect("it ended") > last_pause);
    }
}

// A person's pause stops no abandon of the run of a work whose merge landed: the work ends as merged paused, as it ends
// where nothing paused it.
#[test]
fn a_work_whose_merge_landed_is_abandoned_and_ended_whether_or_not_a_person_paused_it() {
    let mut w = World::with_gate(vec![cell("a", &["brief"], &[])]);
    w.person_writes("brief");
    w.start("a");
    let sent = w.merge_is_sent(616);
    w.merge_is_settled(sent, true);
    w.returns("a");
    w.pause();
    assert!(
        matches!(
            w.decide(),
            Decision::Abandon {
                because: Abandoning::MergeLanded,
                ..
            }
        ),
        "{:?}",
        w.decide()
    );
    w.abandon();
    assert_eq!(w.decide(), Decision::Ended(End::Merged));
}

// A request answered as landed after a request answered as not landed (the second try of a merge) ends the work from the
// landing; the earlier answer says nothing against it.
#[test]
fn a_landing_after_a_request_that_did_not_land_ends_the_work() {
    let mut w = World::with_gate(vec![cell("a", &["brief"], &[])]);
    w.person_writes("brief");
    w.start("a");
    let first = w.merge_is_sent(616);
    w.merge_is_settled(first, false);
    w.returns("a");
    assert!(
        !matches!(w.decide(), Decision::Abandon { .. } | Decision::Ended(_)),
        "{:?}",
        w.decide()
    );
    w.go_on("a");
    let second = w.merge_is_sent(616);
    let landed = w.merge_is_settled(second, true);
    assert_eq!(w.records.merge_landed(), Some(landed));
    w.returns("a");
    assert_eq!(w.abandon(), Abandoning::MergeLanded);
    assert_eq!(w.decide(), Decision::Ended(End::Merged));
}

// A cancel of a work that sent no merge request ends it as cancelled: only a request that landed ends a work as merged.
#[test]
fn a_cancel_of_a_work_that_sent_no_merge_request_ends_it_as_cancelled() {
    let mut w = World::with_gate(vec![cell("a", &["brief"], &[])]);
    w.person_writes("brief");
    w.start("a");
    w.returns("a");
    w.cancel();
    assert_eq!(w.abandon(), Abandoning::Cancelled);
    assert_eq!(w.decide(), Decision::Ended(End::Cancelled));
}
