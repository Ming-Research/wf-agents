//! The switch by which the owner lets the architects answer the questions put to the owner ([`driver::ANSWERING`]): the
//! driver tells the work of each project's root how it stands, in a block the repository's file of it defines, as a
//! change of its meaning, and tells it nothing while the switch has never been turned on.

use flow::{Compiled, Has, Source, compile};

use super::entries::{entries, root};
use super::*;

/// What the repository's file of the datum says while the switch is on and while it is off.
const ON: &str = "The owner has switched on that you answer the questions put to the owner, as your rules say.";
const OFF: &str = "The owner has switched off that you answer the questions put to the owner: you answer only the question of how a work is split.";

/// The flow of a project's architect as far as these tests need it: its one cell, an agent's, watches the datum, which
/// the repository's file beside the flows defines, and takes no slot, as the architect's cells take none.
fn keeper() -> Compiled {
    let flow = r#"
        name = "keeper"
        root = true
        order = ["keep"]
        data = ["answering"]
        [limits]
        runs = 3
        returns = 2
        calls = 3
        leaves = 3
    "#;
    let parts = [
        ("lines/main.toml", ""),
        ("blocks/kept.toml", "shown = true\n"),
        (
            "../data/answering.toml",
            include_str!("../../../../../flow/data/answering.toml"),
        ),
    ];
    let keep = r#"
        title = "Keep the items"
        kind = "agent"
        effort = "high"
        line = "main"
        takes_slot = false
        task = "Keep the items."
        watches = ["answering"]
        outputs = ["kept"]

        [kinds]
        answering = "latest"
    "#;
    let source = Source {
        flow: flow.to_string(),
        cells: test_support::texts(&[("keep", keep)]),
        files: test_support::texts(&parts),
    };
    let has = Has {
        sources: [driver::ANSWERING].map(str::to_string).into(),
        texts: driver::texts(),
        ..Default::default()
    };
    compile(&source, &has).expect("the flow of the architect compiles")
}

// Turning the switch on tells the work of each project's root, once, and turning it on again tells nothing; turning it
// off tells it again. While the switch has never been turned on a root is told nothing, so that no round is run to be
// told it stands off. Fails where a root is told before the switch is turned, a repeat is told again, a change is not
// told to a root, or the words are not the file's.
#[test]
fn each_roots_work_is_told_a_change_of_the_switch_once_and_nothing_before_it_is_first_turned_on() {
    let mut h = H::with_slots(vec![keeper()], 0);
    let (_, ours) = h.add(root(PROJECT));
    let (_, theirs) = h.add(root("two"));
    assert_eq!(entries(&h, ours, "answering"), Vec::<String>::new());
    assert!(!h.d().architect_answers());
    h.set_architect_answers(true);
    assert!(h.d().architect_answers());
    assert_eq!(entries(&h, ours, "answering"), [ON]);
    assert_eq!(entries(&h, theirs, "answering"), [ON]);
    h.set_architect_answers(true);
    assert_eq!(entries(&h, ours, "answering"), [ON], "a repeat tells nothing");
    h.set_architect_answers(false);
    assert_eq!(entries(&h, ours, "answering"), [ON, OFF]);
    assert_eq!(entries(&h, theirs, "answering"), [ON, OFF]);
}

// A root added after the switch was turned on is told that it stands on, as the next call that keeps something finds
// it. Fails where a root added later is never told.
#[test]
fn a_root_added_after_the_switch_was_turned_on_is_told_it_stands_on() {
    let mut h = H::with_slots(vec![keeper()], 0);
    h.set_architect_answers(true);
    let (_, ours) = h.add(root(PROJECT));
    assert_eq!(entries(&h, ours, "answering"), [ON]);
}

// A change of the switch runs the cell that watches it: the work of the root, let on, has no round until the switch is
// turned on. Fails where the datum is written and the cell is not woken.
#[test]
fn a_change_of_the_switch_runs_the_cell_that_watches_it() {
    let mut h = H::with(vec![keeper()]);
    let (_, ours) = h.add(root(PROJECT));
    h.let_on(ours);
    let rounds = |h: &H| h.d().work(ours).expect("the work").work.records.rounds.len();
    assert_eq!(rounds(&h), 0, "nothing for the cell to do yet");
    h.set_architect_answers(true);
    assert_eq!(rounds(&h), 1, "the cell runs for the switch");
}
