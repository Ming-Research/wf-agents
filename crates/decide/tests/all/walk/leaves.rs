//! The limit of leaves: a cell's returns in a row that asked for no call and each left the same versions of what runs
//! it undealt with, with nothing new coming to it, which make the work wait for the owner instead of entering the cell
//! again.

use super::*;

/// A cell kept by what happened and by waits, which writes nothing; a person wrote one version of each.
fn keeping() -> World {
    let mut w = World::unending(vec![cell("keep", &["happened", "waits"], &[])]);
    w.person_writes("waits");
    w.person_writes("happened");
    w
}

/// The cell is entered for what is new to it, and its return deals with all of that but the waits.
fn leaves_the_waits(w: &mut World) {
    w.start("keep");
    let dealt: Vec<String> = w.ran_by("keep").into_iter().filter(|block| block != "waits").collect();
    let dealt: Vec<&str> = dealt.iter().map(String::as_str).collect();
    w.finish_dealing("keep", &dealt, &[]);
}

/// Whether the cell runs next.
fn runs(w: &World) -> bool {
    matches!(w.decide(), Decision::Run { cell, .. } if cell.as_str() == "keep")
}

/// The wait for the owner at the cell, for its last returns, this many, which left the waits.
fn left_the_waits(runs: u32) -> Decision {
    wait(
        "keep",
        vec![Waited::Left {
            blocks: vec!["waits".into()],
            runs,
        }],
    )
}

#[test]
fn a_cell_whose_last_three_returns_each_left_the_same_version_undealt_with_waits_for_the_owner_instead_of_being_entered_again()
 {
    let mut w = keeping();
    for _ in 0..3 {
        assert!(runs(&w));
        leaves_the_waits(&mut w);
    }
    assert_eq!(w.decide(), left_the_waits(3));
}

#[test]
fn a_cell_that_left_a_version_once_or_twice_is_entered_for_it_again() {
    let mut w = keeping();
    leaves_the_waits(&mut w);
    assert!(
        runs(&w),
        "dealing with what happened first and with the waits next is what leaving once is for"
    );
    leaves_the_waits(&mut w);
    assert!(runs(&w));
}

#[test]
fn a_new_version_of_what_it_left_or_of_what_else_runs_it_ends_the_wait() {
    let mut w = keeping();
    for _ in 0..3 {
        leaves_the_waits(&mut w);
    }
    assert_eq!(w.decide(), left_the_waits(3));
    w.person_writes("waits");
    assert!(runs(&w), "a version of what it left is new to it");

    let mut w = keeping();
    for _ in 0..3 {
        leaves_the_waits(&mut w);
    }
    w.person_writes("happened");
    assert!(runs(&w), "another block that runs it is new to it");
}

#[test]
fn a_run_that_asked_for_calls_between_neither_counts_nor_ends_the_row() {
    let mut w = keeping();
    leaves_the_waits(&mut w);
    w.start("keep");
    let call = w.asks("keep", None);
    w.done(call);
    // Entered for the call's result and for what it left: that return, the second that asked for no call, left it.
    w.start("keep");
    w.finish_dealing("keep", &[], &[]);
    assert!(runs(&w), "two returns that asked for no call left the waits");
    w.start("keep");
    w.finish_dealing("keep", &[], &[]);
    assert_eq!(w.decide(), left_the_waits(3));
}

#[test]
fn a_version_put_in_to_a_round_is_not_what_its_run_was_woken_for_and_does_not_count() {
    let mut w = World::unending(vec![cell("keep", &["happened", "waits"], &[])]);
    w.person_writes("happened");
    // The first run is woken for what happened; the waits are written while it runs, put in to its round, and left.
    w.start("keep");
    let waits = w.person_writes("waits");
    w.put_in("keep", "waits", waits);
    w.finish_dealing("keep", &["happened"], &[]);
    // The next two runs are woken for the waits and leave them.
    leaves_the_waits(&mut w);
    leaves_the_waits(&mut w);
    assert!(
        runs(&w),
        "two returns were woken for the waits and left them; the first was only told of them while it ran"
    );
    leaves_the_waits(&mut w);
    assert_eq!(w.decide(), left_the_waits(3));
}

#[test]
fn an_entering_for_the_result_of_a_call_is_not_held() {
    let mut w = keeping();
    for _ in 0..3 {
        leaves_the_waits(&mut w);
    }
    assert_eq!(w.decide(), left_the_waits(3));
    // New data reaches the cell, which is entered, deals with it and asks for a call: it is entered again for the result,
    // and for the waits, which its last three returns that asked for no call all left.
    w.person_writes("happened");
    w.start("keep");
    let call = w.asks_dealing("keep", &["happened"], None);
    w.done(call);
    assert!(
        runs(&w),
        "the result of its call is new to it, though the waits were left three times in a row"
    );
}

#[test]
fn the_owner_letting_the_cell_go_on_counts_its_returns_anew() {
    let mut w = keeping();
    for _ in 0..3 {
        leaves_the_waits(&mut w);
    }
    assert_eq!(w.decide(), left_the_waits(3));
    w.let_go("keep");
    for _ in 0..2 {
        assert!(runs(&w));
        leaves_the_waits(&mut w);
    }
    assert!(runs(&w), "two returns left it since the owner let the cell go on");
    leaves_the_waits(&mut w);
    assert_eq!(w.decide(), left_the_waits(3));
}

#[test]
fn a_return_of_a_round_told_to_hand_in_what_it_has_ends_the_row() {
    let mut w = World::with_gate(vec![
        cell("research", &["spoken"], &[]),
        cell("keep", &["happened", "waits"], &[]),
    ]);
    w.turning("spoken");
    w.person_writes("waits");
    w.person_writes("happened");
    leaves_the_waits(&mut w);
    leaves_the_waits(&mut w);
    // The third round is told to hand in what it has, and leaves the waits.
    w.start("keep");
    let words = w.outside_writes("spoken");
    assert_eq!(w.hurry().as_str(), "research");
    w.given_the_hurry("keep", "spoken", words);
    w.finish_dealing("keep", &[], &[]);
    w.run("research", &[]);
    assert!(
        runs(&w),
        "three returns left the waits, the last told to hand in what it had"
    );
}
