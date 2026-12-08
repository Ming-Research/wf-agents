//! The look at whether the commit the check passed lands, between the check and the merge, as the repository's
//! engineer's flow defines it (`flow/engineer`): where it says the commit cannot land, the work goes back to the check,
//! which makes it again on main's head, with no round of the merge tried again and the project's turn kept; where the
//! check passes again, the merge follows, with no wait for main to move. The reference is the design tree's decision
//! `a-commit-that-cannot-land-is-made-again-by-the-check`.

use decide::{Decision, End, Outsider};

use super::single::{W, wrote};

/// Whether the work holds the project's turn as its walk stands.
fn holds_the_turn(w: &W) -> bool {
    decide::keeps_turn(&w.flow.flow, &w.work.records)
}

/// The work from its start to a check that passed, the cell after it being the look.
fn checked() -> W {
    let mut w = W::reviewed();
    assert_eq!(w.round().1, "M1");
    w.hands_in("M1", &[("checked", Some("yes"))], Vec::new());
    assert_eq!(w.round().1, "M2", "the look comes after the check");
    w
}

// A commit the check passed that cannot land, with main as it was (the commit a check made before the commit that lands
// was made on main's head, which main does not move away from): the look says so, the work goes back to the check at
// once, and the merge's round is not tried. The check that follows passes, and the merge runs, with no wait for main to
// move: nothing would move it. Fails where the check does not watch what the look writes (the work goes to the merge),
// where the work lets go of the project's turn on its way back (a cell that takes a slot answers the look), and where
// the look runs again after the second check (the merge does not follow).
#[test]
fn a_commit_that_cannot_land_with_main_unmoved_sends_the_work_back_to_the_check_and_then_to_the_merge() {
    let mut w = checked();
    w.hands_in("M2", &[("not_landed", None)], Vec::new());
    assert!(
        holds_the_turn(&w),
        "the work keeps the project's turn through the check"
    );
    assert_eq!(
        w.round().1,
        "M1",
        "the check runs again on main's head, and no merge is tried"
    );
    w.hands_in("M1", &[("checked", Some("yes"))], Vec::new());
    assert_eq!(
        w.round().1,
        "M3",
        "the check passed again with main unmoved: the merge follows, and waits for nothing"
    );
    w.hands_in("M3", &[("merged", None)], Vec::new());
    assert_eq!(w.decision(), Decision::Ended(End::Merged));
}

// Main moved while the look was under way, and the watch has written its new head: the look, which read the old one,
// hands in nothing, and the check runs again, before the merge, which is not tried; once it passes, the look looks at
// the new commit, finds it lands, writes nothing, and the merge follows.
#[test]
fn main_moved_while_the_look_was_under_way_runs_the_check_again_before_the_merge() {
    let mut w = checked();
    w.on(wrote("main", Outsider::Outside, None));
    w.hands_in("M2", &[], Vec::new());
    w.looks();
    assert_eq!(
        w.round().1,
        "M1",
        "the check runs again before the merge, and no merge is tried"
    );
    w.hands_in("M1", &[("checked", Some("yes"))], Vec::new());
    w.looks();
    assert_eq!(w.round().1, "M2", "the look comes again, main being new to it");
    w.hands_in("M2", &[], Vec::new());
    assert_eq!(
        w.round().1,
        "M3",
        "a look that finds nothing hands in nothing and lets the merge follow"
    );
    w.hands_in("M3", &[("merged", None)], Vec::new());
    assert_eq!(w.decision(), Decision::Ended(End::Merged));
}
