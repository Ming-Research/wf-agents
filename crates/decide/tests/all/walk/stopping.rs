//! The owner turning to a cell (design document `data-and-context`, 35): a round under way of an agent's cell after it
//! is told to hand in what it has, the last cell of a work that no cell ends among them; an act of the engine's after
//! it, or a cell that ends the work, whose finish would end it, is stopped, consuming nothing; the cell turned to runs,
//! and the cell of the round runs again later, for what its round left undealt with.

use super::*;

/// A research that the brief and the owner's words to it run, writing the plan, and an implementation of the plan,
/// with the merge after them; the research and the implementation ran once, and the implementation's second run has
/// its round under way. Returns the first plan, the second, and that run.
fn implementing() -> (World, Seq, Seq, RunId) {
    let mut w = World::with_gate(vec![
        cell("research", &["brief", "spoken to research"], &["plan"]),
        cell("implement", &["plan"], &["code"]),
    ]);
    w.turning("spoken to research");
    w.person_writes("brief");
    let first = w.run("research", &[("plan", Matters)]);
    w.run("implement", &[("code", Matters)]);
    w.person_writes("brief");
    let second = w.run("research", &[("plan", Matters)]);
    let run = w.start("implement");
    (w, first, second, run)
}

/// The hurry the walk decides on for the run, for the owner's words at this version.
fn hurry(run: RunId, version: Seq) -> Decision {
    Decision::Hurry {
        cell: "implement".into(),
        run,
        turned_to: "research".into(),
        block: "spoken to research".into(),
        version,
    }
}

#[test]
fn the_owner_turning_to_an_earlier_cell_tells_the_round_of_a_later_agent_to_hand_in_what_it_has_once_for_a_version() {
    let (mut w, _, _, run) = implementing();
    let words = w.outside_writes("spoken to research");
    assert_eq!(w.decide(), hurry(run, words));
    assert_eq!(w.hurry().as_str(), "research");
    // Told once: the round is under way until it ends, and nothing else begins.
    assert_eq!(w.decide(), busy("implement", run));
    // A later version tells it again.
    let later = w.outside_writes("spoken to research");
    assert_eq!(w.decide(), hurry(run, later));
    w.hurry();
    assert_eq!(w.decide(), busy("implement", run));
}

#[test]
fn a_round_told_to_hand_in_what_it_has_is_taken_as_any_return_is_and_the_earlier_cell_runs_before_its_cell_again() {
    let (mut w, first, _, run) = implementing();
    let words = w.outside_writes("spoken to research");
    w.hurry();
    w.given_the_hurry("implement", "spoken to research", words);
    // It hands in what it has, dealing with nothing: the run finishes, and is not abandoned.
    let told = decide::told(&w.flow, &w.records, run).expect("the run started");
    assert!(told.hurried);
    w.finish_dealing("implement", &[], &[("code", Matters)]);
    assert!(w.records.abandoned.is_empty());
    // The earlier cell runs first, for the owner's words.
    let Decision::Run { cell, because, .. } = w.decide() else {
        panic!("nothing runs: {:?}", w.decide())
    };
    assert_eq!(cell.as_str(), "research");
    assert_eq!(because, vec![changed("spoken to research", None, false)]);
    // Then the later cell runs again, for the plan it did not deal with.
    w.run("research", &[("plan", Matters)]);
    let Decision::Run { cell, because, .. } = w.decide() else {
        panic!("nothing runs: {:?}", w.decide())
    };
    assert_eq!(cell.as_str(), "implement");
    assert!(because.contains(&changed("plan", Some(first), false)), "{because:?}");
}

#[test]
fn only_a_round_given_the_telling_after_it_began_is_hurried() {
    let (mut w, _, _, run) = implementing();
    let words = w.outside_writes("spoken to research");
    w.hurry();
    // The telling was decided on, and the round was not given it: it is held to what its cell must write.
    let told = decide::told(&w.flow, &w.records, run).expect("the run started");
    assert!(!told.hurried);
    // Given the telling after it began, it is hurried.
    w.given_the_hurry("implement", "spoken to research", words);
    assert!(decide::told(&w.flow, &w.records, run).expect("the run started").hurried);
    // A later round of the same run was not given it.
    w.returns("implement");
    let at = w.tick();
    w.records.push_rounds(Round { run, at });
    assert!(!decide::told(&w.flow, &w.records, run).expect("the run started").hurried);
}

#[test]
fn what_is_put_in_to_a_round_that_its_own_cell_runs_on_is_no_telling_to_hand_in() {
    let mut w = World::with_gate(vec![cell("research", &["brief", "spoken to research"], &["plan"])]);
    w.turning("spoken to research");
    w.person_writes("brief");
    let run = w.start("research");
    let words = w.outside_writes("spoken to research");
    w.given_the_hurry("research", "spoken to research", words);
    assert!(!decide::told(&w.flow, &w.records, run).expect("the run started").hurried);
}

#[test]
fn a_round_under_way_is_not_hurried_for_what_is_not_the_owner_turning_to_an_earlier_cell() {
    // A person writes the brief, which runs the research too.
    let (mut w, _, _, run) = implementing();
    w.person_writes("brief");
    assert_eq!(w.decide(), busy("implement", run));
    // The owner turns to the cell whose round is under way, or to one after it: nothing is stopped.
    let mut w = World::with_gate(vec![
        cell("research", &["brief"], &["plan"]),
        cell("implement", &["plan", "spoken to implement"], &["code"]),
    ]);
    w.turning("spoken to implement");
    w.person_writes("brief");
    let research = w.start("research");
    w.outside_writes("spoken to implement");
    assert_eq!(w.decide(), busy("research", research));
}

#[test]
fn a_round_under_way_is_not_hurried_for_an_earlier_cell_that_could_not_run() {
    // The research waits on a precondition that does not hold.
    let mut w = World::with_gate(vec![
        requiring("ready", cell("research", &["brief", "spoken to research"], &["plan"])),
        cell("implement", &["plan"], &["code"]),
    ]);
    w.turning("spoken to research");
    w.person_writes("brief");
    w.run("research", &[("plan", Matters)]);
    let run = w.start("implement");
    w.says("ready", false);
    w.outside_writes("spoken to research");
    assert_eq!(w.decide(), busy("implement", run));
    // The precondition holds again: the round is told to hand in what it has.
    w.says("ready", true);
    assert!(matches!(w.decide(), Decision::Hurry { .. }));
}

#[test]
fn a_round_of_an_act_of_the_engine_cannot_be_told_and_is_stopped_for_the_owner_turning_to_an_earlier_cell() {
    let mut act = cell("check", &["plan"], &["checked"]);
    act.slot = false;
    act.agent = false;
    let mut w = World::with_gate(vec![cell("research", &["brief", "spoken to research"], &["plan"]), act]);
    w.turning("spoken to research");
    w.person_writes("brief");
    w.run("research", &[("plan", Matters)]);
    w.person_writes("brief");
    w.run("research", &[("plan", Matters)]);
    let run = w.start("check");
    w.outside_writes("spoken to research");
    let stopped = Abandoning::Stopped {
        cell: "research".into(),
        block: "spoken to research".into(),
    };
    assert_eq!(w.decide(), abandon("check", run, stopped));
    w.abandon();
    // Nothing begins until the stopped round has ended; the cell it was stopped for then runs first.
    assert_eq!(w.decide(), busy("check", run));
    w.stopped(run);
    let Decision::Run { cell, .. } = w.decide() else {
        panic!("nothing runs: {:?}", w.decide())
    };
    assert_eq!(cell.as_str(), "research");
}

#[test]
fn a_round_of_a_cell_that_ends_the_work_cannot_be_told_to_hand_in_for_its_finish_would_end_it_and_is_stopped() {
    let mut w = World::new(vec![
        cell("research", &["brief", "spoken to research"], &["plan"]),
        cell("implement", &["plan"], &["code"]),
    ]);
    w.turning("spoken to research");
    w.person_writes("brief");
    w.run("research", &[("plan", Matters)]);
    w.person_writes("brief");
    w.run("research", &[("plan", Matters)]);
    let run = w.start("implement");
    w.outside_writes("spoken to research");
    let stopped = Abandoning::Stopped {
        cell: "research".into(),
        block: "spoken to research".into(),
    };
    assert_eq!(w.decide(), abandon("implement", run, stopped));
}

// The last cell of a work that no cell ends, as the keeping of a project's items is, has no finish that ends anything:
// its round is an agent's like any other, and is told to hand in what it has when the owner turns to a cell before it,
// once for a version, not stopped. The cell turned to runs once the round has ended, and the last cell runs again for
// what it left. A cell that takes no slot is told as well: telling is for an agent's round, whatever its slot. Fails
// where the round is stopped, its work lost, as the last cell's round was while every work ended at its last cell.
#[test]
fn a_round_of_the_last_cell_of_a_work_that_does_not_end_is_told_to_hand_in_when_the_owner_turns_to_a_cell_before_it() {
    let mut keep = cell("keep", &["happened"], &["notes"]);
    keep.slot = false;
    let mut w = World::unending(vec![cell("learn", &["session", "spoken to learn"], &["notes"]), keep]);
    w.written_outside("session", "session");
    w.written_outside("happened", "happened");
    w.turning("spoken to learn");
    w.outside_writes("session");
    w.run("learn", &[("notes", Matters)]);
    w.outside_writes("happened");
    let run = w.start("keep");
    let words = w.outside_writes("spoken to learn");
    assert_eq!(
        w.decide(),
        Decision::Hurry {
            cell: "keep".into(),
            run,
            turned_to: "learn".into(),
            block: "spoken to learn".into(),
            version: words,
        }
    );
    assert_eq!(w.hurry().as_str(), "learn");
    assert_eq!(w.decide(), busy("keep", run));
    // It hands in what it has, dealing with nothing; nothing is abandoned and the work goes on.
    w.given_the_hurry("keep", "spoken to learn", words);
    w.finish_dealing("keep", &[], &[]);
    assert!(w.records.abandoned.is_empty());
    let Decision::Run { cell, .. } = w.decide() else {
        panic!("nothing runs: {:?}", w.decide())
    };
    assert_eq!(cell.as_str(), "learn");
    w.run("learn", &[("notes", Matters)]);
    let Decision::Run { cell, because, .. } = w.decide() else {
        panic!("nothing runs: {:?}", w.decide())
    };
    assert_eq!(cell.as_str(), "keep");
    assert!(because.contains(&changed("happened", None, false)), "{because:?}");
}

#[test]
fn the_owner_turning_to_a_cell_that_waits_for_the_results_of_its_calls_enters_it_and_it_goes_on_waiting() {
    let mut w = World::with_gate(vec![cell("research", &["brief", "spoken to research"], &["plan"])]);
    w.turning("spoken to research");
    let brief = w.person_writes("brief");
    w.start("research");
    let call = w.asks("research", None);
    assert_eq!(
        w.decide(),
        wait("research", vec![Waited::Halt { halt: call, on: None }])
    );
    let words = w.outside_writes("spoken to research");
    // Entered for the words alone: the brief it has not dealt with is no reason while it waits.
    assert_eq!(
        w.decide(),
        runs(
            "research",
            vec![changed("spoken to research", None, false)],
            &[
                ("brief", Some(brief)),
                ("spoken to research", Some(words)),
                ("plan", None)
            ]
        )
    );
    let answering = w.start("research");
    // The round answers the owner and the cell goes on waiting: it is held to nothing its cell must write.
    let told = decide::told(&w.flow, &w.records, answering).expect("the run started");
    assert!(told.waits);
    assert_eq!(
        decide::owed(&w.flow, &w.records),
        BTreeMap::from([("research".into(), vec![call])])
    );
    w.finish("research", &[]);
    assert_eq!(
        w.decide(),
        wait("research", vec![Waited::Halt { halt: call, on: None }])
    );
    w.done(call);
    assert_eq!(
        w.decide(),
        runs(
            "research",
            vec![changed("brief", None, false), results(&[call])],
            &[
                ("brief", Some(brief)),
                ("spoken to research", Some(words)),
                ("plan", None)
            ]
        )
    );
    // The run entered for the results is the cell's work again, held to what it must write.
    let given = w.start("research");
    let told = decide::told(&w.flow, &w.records, given).expect("the run started");
    assert!(!told.waits);
}

#[test]
fn a_run_for_the_owner_that_asks_for_calls_in_turn_leaves_the_owners_words_for_the_run_their_results_begin() {
    let mut w = World::with_gate(vec![cell("research", &["brief", "spoken to research"], &["plan"])]);
    w.turning("spoken to research");
    w.person_writes("brief");
    w.start("research");
    let first = w.asks("research", None);
    w.outside_writes("spoken to research");
    w.start("research");
    // The run entered for the words asks for a call of its own, dealing with nothing: it is not entered again for
    // the same words while its calls have no results.
    let second = w.asks("research", None);
    assert_eq!(
        w.decide(),
        wait(
            "research",
            vec![
                Waited::Halt { halt: first, on: None },
                Waited::Halt { halt: second, on: None }
            ]
        )
    );
    // Once they have, the run their results begin deals with the words as well.
    w.done(first);
    w.done(second);
    let Decision::Run { because, .. } = w.decide() else {
        panic!("nothing runs: {:?}", w.decide())
    };
    assert!(
        because.contains(&changed("spoken to research", None, false)),
        "{because:?}"
    );
    assert!(because.contains(&results(&[first, second])), "{because:?}");
}

#[test]
fn the_owners_words_told_to_a_run_that_was_abandoned_enter_the_waiting_cell_again() {
    let mut w = World::with_gate(vec![cell("research", &["brief", "spoken to research"], &["plan"])]);
    w.turning("spoken to research");
    w.person_writes("brief");
    w.start("research");
    let call = w.asks("research", None);
    w.outside_writes("spoken to research");
    let answering = w.start("research");
    // The run entered for the words is abandoned with its round under way, and nothing it returned is taken.
    let at = w.tick();
    w.records.push_abandoned(decide::Abandoned {
        run: answering,
        at,
        guarded: false,
        why: None,
    });
    w.stopped(answering);
    let Decision::Run { because, .. } = w.decide() else {
        panic!("nothing runs: {:?}", w.decide())
    };
    assert_eq!(because, [changed("spoken to research", None, false)]);
    // Seen by a run that asked for calls in turn, they wait for the results.
    w.start("research");
    let second = w.asks("research", None);
    assert_eq!(
        w.decide(),
        wait(
            "research",
            vec![
                Waited::Halt { halt: call, on: None },
                Waited::Halt { halt: second, on: None }
            ]
        )
    );
}

#[test]
fn a_run_at_rest_is_not_hurried_and_the_earlier_cell_the_owner_turned_to_runs_first() {
    let (mut w, _, _, _) = implementing();
    // Its round ended without finishing: the run rests, and nothing is under way to be told.
    w.returns("implement");
    w.outside_writes("spoken to research");
    let Decision::Run { cell, because, .. } = w.decide() else {
        panic!("nothing runs: {:?}", w.decide())
    };
    assert_eq!(cell.as_str(), "research");
    assert_eq!(because, vec![changed("spoken to research", None, false)]);
}

#[test]
fn a_paused_work_still_tells_the_round_under_way_to_hand_in_for_the_owner_turning_to_an_earlier_cell() {
    let (mut w, _, _, run) = implementing();
    w.pause();
    let words = w.outside_writes("spoken to research");
    assert_eq!(w.decide(), hurry(run, words));
}

#[test]
fn a_round_under_way_is_not_hurried_for_an_earlier_cell_that_is_skipped() {
    let mut w = World::with_gate(vec![
        when(
            "more",
            "yes",
            cell("research", &["brief", "spoken to research"], &["plan"]),
        ),
        cell("implement", &["brief"], &["code"]),
    ]);
    w.turning("spoken to research");
    w.person_sets("more", "no");
    w.person_writes("brief");
    let run = w.start("implement");
    w.outside_writes("spoken to research");
    assert_eq!(w.decide(), busy("implement", run));
}

#[test]
fn the_owner_turning_to_two_earlier_cells_tells_the_round_once_and_names_the_first_of_them() {
    let mut w = World::with_gate(vec![
        cell("a", &["brief", "to a"], &["pa"]),
        cell("b", &["brief", "to b"], &["pb"]),
        cell("c", &["pa", "pb"], &["code"]),
    ]);
    w.turning("to a");
    w.turning("to b");
    w.person_writes("brief");
    w.run("a", &[("pa", Matters)]);
    w.run("b", &[("pb", Matters)]);
    w.run("c", &[("code", Matters)]);
    w.person_writes("brief");
    w.run("a", &[("pa", Matters)]);
    w.run("b", &[("pb", Matters)]);
    let run = w.start("c");
    w.outside_writes("to b");
    let to_a = w.outside_writes("to a");
    assert_eq!(
        w.decide(),
        Decision::Hurry {
            cell: "c".into(),
            run,
            turned_to: "a".into(),
            block: "to a".into(),
            version: to_a,
        }
    );
    assert_eq!(w.hurry().as_str(), "a");
    // Told once: the round is told to hand in what it has, whatever else the owner wrote meanwhile.
    assert_eq!(w.decide(), busy("c", run));
}

// An answer to an earlier cell is held by the pause as the cell's own run is, so it tells no round under way to hand in
// what it has; let on, the work turns to the cell and tells it. Fails where an answer passes the pause.
#[test]
fn a_paused_work_does_not_tell_the_round_under_way_to_hand_in_for_an_answer_to_an_earlier_cell() {
    let mut w = World::with_gate(vec![
        cell("research", &["brief", "research answered"], &["plan"]),
        cell("implement", &["plan"], &["code"]),
    ]);
    w.answering("research answered");
    w.person_writes("brief");
    w.run("research", &[("plan", Matters)]);
    w.run("implement", &[("code", Matters)]);
    w.person_writes("brief");
    w.run("research", &[("plan", Matters)]);
    let which = w.questions("research", "which", false);
    let run = w.start("implement");
    w.pause();
    w.answers("which", which, 1);
    let answer = w.outside_writes("research answered");
    assert_eq!(w.decide(), busy("implement", run));
    w.resume();
    assert_eq!(
        w.decide(),
        Decision::Hurry {
            cell: "implement".into(),
            run,
            turned_to: "research".into(),
            block: "research answered".into(),
            version: answer,
        }
    );
}
