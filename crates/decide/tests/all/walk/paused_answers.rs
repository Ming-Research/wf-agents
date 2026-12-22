//! A paused work still answers the owner's words to a cell: while it is paused, a run starts only for a cell
//! one of whose reasons is a message that runs it, written by a person since the cell last ran: since the run of its
//! record started, or with no record since its first run started; a cell no run of which has started waits. Nothing
//! else starts, whatever else a person writes and an answer to a question included, the order of the walk is kept, and
//! what that run writes waits for the work to be let on.

use decide::run::Hold;

use super::*;

/// A research that reads the background, which people write, the outside's main and a message to it, and an
/// implementation that reads the plan and a message to it; both ran once. Returns the plan and the code.
fn ran() -> (World, Seq, Seq) {
    let cells = vec![
        cell("research", &["background", "main", "to research"], &["plan"]),
        cell("implement", &["plan", "main", "to implement"], &["code"]),
    ];
    let mut w = World::with_gate(cells);
    w.words(&["to research", "to implement"]);
    w.person_writes("background");
    let plan = w.run("research", &[("plan", Matters)]);
    let code = w.run("implement", &[("code", Matters)]);
    assert_eq!(w.decide(), resting());
    (w, plan, code)
}

#[test]
fn a_paused_work_runs_a_cell_for_what_a_person_wrote_to_it_since_it_last_ran() {
    let (mut w, plan, code) = ran();
    w.pause();
    let to = w.person_writes("to implement");
    assert_eq!(
        w.decide(),
        runs(
            "implement",
            vec![changed("to implement", None, false)],
            &[
                ("plan", Some(plan)),
                ("main", None),
                ("to implement", Some(to)),
                ("code", Some(code))
            ]
        )
    );
}

#[test]
fn a_paused_work_does_not_answer_what_a_person_wrote_that_is_not_the_owners_words() {
    let (mut w, ..) = ran();
    w.pause();
    w.person_writes("background");
    assert!(matches!(w.decide(), Decision::Paused { .. }));
    // A message besides it is answered, and the run is for both.
    w.person_writes("to research");
    assert_eq!(
        reasons(&w.decide()),
        (
            "research".into(),
            vec![("background".into(), false), ("to research".into(), false)]
        )
    );
}

#[test]
fn a_paused_work_whose_cell_needs_to_run_for_what_no_person_wrote_is_paused() {
    let (mut w, ..) = ran();
    w.pause();
    w.outside_writes("main");
    assert!(matches!(w.decide(), Decision::Paused { .. }));
    w.resume();
    assert_eq!(reasons(&w.decide()), ("research".into(), vec![("main".into(), false)]));
}

#[test]
fn a_paused_work_engine_paused_still_answers_what_a_person_wrote() {
    let (mut w, ..) = ran();
    w.engine_pauses("the work spent more than it may");
    w.person_writes("to research");
    assert_eq!(
        reasons(&w.decide()),
        ("research".into(), vec![("to research".into(), false)])
    );
}

#[test]
fn once_the_run_for_what_a_person_wrote_finishes_a_paused_work_runs_nothing_for_what_it_wrote() {
    let (mut w, ..) = ran();
    w.pause();
    w.person_writes("to research");
    w.run("research", &[("plan", Matters)]);
    // The implementation reads the new plan, which a cell wrote: it waits for the work to be let on.
    assert!(matches!(w.decide(), Decision::Paused { .. }));
    w.resume();
    assert_eq!(reasons(&w.decide()), ("implement".into(), vec![("plan".into(), false)]));
}

#[test]
fn a_paused_work_whose_earlier_cell_needs_to_run_for_something_else_answers_a_later_cell_only_once_let_on() {
    let (mut w, ..) = ran();
    w.pause();
    w.outside_writes("main");
    w.person_writes("to implement");
    // The research comes first in the order, and runs for what no person wrote.
    assert!(matches!(w.decide(), Decision::Paused { .. }));
    w.resume();
    assert_eq!(reasons(&w.decide()), ("research".into(), vec![("main".into(), false)]));
}

#[test]
fn a_cell_whose_reasons_include_what_a_person_wrote_and_more_runs_while_the_work_is_paused() {
    let (mut w, ..) = ran();
    w.pause();
    w.outside_writes("main");
    w.person_writes("to research");
    assert_eq!(
        reasons(&w.decide()),
        (
            "research".into(),
            vec![("main".into(), false), ("to research".into(), false)]
        )
    );
}

#[test]
fn a_cell_that_never_ran_waits_for_the_work_to_be_let_on_though_a_person_wrote_a_message_it_reads() {
    let mut w = World::with_gate(vec![cell("research", &["to research"], &["plan"])]);
    w.words(&["to research"]);
    w.pause();
    w.person_writes("to research");
    // It runs because it has no record: the work, added paused, begins nothing before it is let on.
    assert!(matches!(w.decide(), Decision::Paused { .. }));
}

/// A research that ran once, and an implementation of the plan that reads a message to it, whose first run has started:
/// the plan and that run.
fn implementing() -> (World, Seq, RunId) {
    let mut w = World::with_gate(vec![
        cell("research", &["background"], &["plan"]),
        cell("implement", &["plan", "to implement"], &["code"]),
    ]);
    w.words(&["to implement"]);
    w.person_writes("background");
    let plan = w.run("research", &[("plan", Matters)]);
    let run = w.start("implement");
    (w, plan, run)
}

#[test]
fn a_cell_whose_first_run_rests_as_a_person_writes_to_it_goes_on_once_let_on_and_then_answers_the_message() {
    let (mut w, plan, run) = implementing();
    w.returns("implement");
    w.pause();
    let to = w.person_writes("to implement");
    // The run at rest, started for the plan, goes on, and the pause holds its rounds back.
    assert_eq!(w.decide(), go_on("implement", run));
    assert_eq!(decide::hold(&w.flow, &w.records, run), Hold::Rounds);
    w.resume();
    w.go_on("implement");
    let code = w.finish("implement", &[("code", Matters)]);
    w.pause();
    // The message was not told to that run: it stays new, and the paused work answers it.
    assert_eq!(
        w.decide(),
        runs(
            "implement",
            vec![changed("to implement", None, false)],
            &[("plan", Some(plan)), ("to implement", Some(to)), ("code", Some(code))]
        )
    );
}

#[test]
fn a_cell_whose_first_round_was_under_way_as_a_person_wrote_to_it_runs_again_for_it_while_the_work_is_paused() {
    let (mut w, plan, run) = implementing();
    w.pause();
    let to = w.person_writes("to implement");
    assert_eq!(w.decide(), busy("implement", run));
    let code = w.finish("implement", &[("code", Matters)]);
    assert_eq!(
        w.decide(),
        runs(
            "implement",
            vec![changed("to implement", None, false)],
            &[("plan", Some(plan)), ("to implement", Some(to)), ("code", Some(code))]
        )
    );
}

#[test]
fn a_paused_work_does_not_answer_a_message_written_before_the_cell_last_ran_that_a_changed_flow_gives_it() {
    let mut w = World::with_gate(vec![cell("implement", &["plan"], &["code"])]);
    // Each message to a line is an entry of its own, so a changed flow that brings one runs the cell.
    w.dialogue("to implement");
    w.person_writes("to implement");
    w.person_writes("plan");
    w.run("implement", &[("code", Matters)]);
    w.pause();
    // The changed flow gives the implementation the message, which a person wrote before it last ran.
    w.install(vec![cell("implement", &["plan", "to implement"], &["code"]), gate()]);
    assert!(matches!(w.decide(), Decision::Paused { .. }));
    // Written again by a person, it is answered.
    w.person_writes("to implement");
    assert_eq!(
        reasons(&w.decide()),
        ("implement".into(), vec![("to implement".into(), false)])
    );
}

#[test]
fn a_pause_holds_back_the_rounds_of_a_run_started_for_a_message_written_before_the_cell_last_ran() {
    let mut w = World::with_gate(vec![cell("implement", &["plan"], &["code"])]);
    // Each message to a line is an entry of its own, so a changed flow that brings one runs the cell.
    w.dialogue("to implement");
    w.person_writes("to implement");
    w.person_writes("plan");
    w.run("implement", &[("code", Matters)]);
    w.install(vec![cell("implement", &["plan", "to implement"], &["code"]), gate()]);
    let run = w.start("implement");
    w.returns("implement");
    w.pause();
    assert_eq!(decide::hold(&w.flow, &w.records, run), Hold::Rounds);
}

#[test]
fn a_pause_holds_back_nothing_of_a_run_for_what_a_person_wrote_but_a_round_after_one_whose_failure_paused_it() {
    let (mut w, ..) = ran();
    // Started during the work's own pause: nothing is held, a round that failed without pausing the work included.
    w.pause();
    w.person_writes("to implement");
    let during = w.start("implement");
    w.returns("implement");
    assert_eq!(decide::hold(&w.flow, &w.records, during), Hold::Nothing);
    assert_eq!(w.decide(), go_on("implement", during));
    w.go_on("implement");
    // Its round fails, and the engine pauses the work for it: the round after it waits for the work to be let on.
    w.fails("implement", "it could not start");
    assert_eq!(decide::hold(&w.flow, &w.records, during), Hold::Retry);
    // Let on, nothing is held any more.
    w.resume();
    assert_eq!(decide::hold(&w.flow, &w.records, during), Hold::Nothing);
    w.go_on("implement");
    w.finish("implement", &[("code", Matters)]);
    // Started with no pause, and the engine paused the work as its round ended, as for its failure.
    w.person_writes("to implement");
    let after = w.start("implement");
    w.returns("implement");
    assert_eq!(decide::hold(&w.flow, &w.records, after), Hold::Nothing);
    w.engine_pauses("the round failed");
    assert_eq!(decide::hold(&w.flow, &w.records, after), Hold::Retry);
}

#[test]
fn a_pause_the_engine_made_while_a_messages_round_was_under_way_holds_back_the_round_after_its_failure() {
    let (mut w, ..) = ran();
    w.pause();
    w.person_writes("to implement");
    let run = w.start("implement");
    // The round takes the work over its budget: the engine pauses it before the round's end comes, and the round has
    // failed.
    w.engine_pauses("over its budget");
    w.returns("implement");
    assert_eq!(decide::hold(&w.flow, &w.records, run), Hold::Retry);
    w.resume();
    assert_eq!(decide::hold(&w.flow, &w.records, run), Hold::Nothing);
}

// The engine's pause of the works going on as it starts is no pause for a failure: a run for a message whose round ended
// before it holds nothing back and is not given its round again as one whose failure paused the work is. Fails where a
// pause of a batch is read as the pause of a failure.
#[test]
fn the_engines_pause_in_a_batch_is_no_failure_that_holds_back_the_round_after_a_messages_run() {
    let (mut w, ..) = ran();
    w.person_writes("to implement");
    let run = w.start("implement");
    w.returns("implement");
    w.engine_pauses_in_batch("The engine paused every work.", 1);
    assert_eq!(decide::hold(&w.flow, &w.records, run), Hold::Nothing);
    // The same pause for a failure holds it.
    let (mut w, ..) = ran();
    w.person_writes("to implement");
    let run = w.start("implement");
    w.returns("implement");
    w.engine_pauses("the round failed");
    assert_eq!(decide::hold(&w.flow, &w.records, run), Hold::Retry);
}

/// How many of the work's lettings on are its own ([`decide::lettings_on`]), the latest of them, read alone, being the
/// last of those.
fn own_lettings_on(records: &decide::Records) -> usize {
    let own = decide::lettings_on(records);
    assert_eq!(
        decide::latest_letting_on(records),
        own.last().copied(),
        "the latest letting on"
    );
    own.len()
}

// Of the lettings on of a work, only those of a pause of its own count: Start all after a batch, and a work let on from
// a batch by itself, are none, and the first letting on of a work added paused is one. The latest of them, read alone,
// is the last of those. Fails where a letting on of a batch's counts, or where the latest read alone is another.
#[test]
fn a_letting_on_of_a_pause_written_in_a_batch_is_no_letting_on_of_the_work() {
    let (mut w, ..) = ran();
    assert_eq!(own_lettings_on(&w.records), 0);
    w.pause();
    w.resume();
    let own = own_lettings_on(&w.records);
    assert_eq!(own, 1);
    w.pause_in_batch(1);
    w.resume();
    assert_eq!(own_lettings_on(&w.records), own, "the batch's is none");
    w.engine_pauses_in_batch("The engine paused every work.", 2);
    w.resume();
    assert_eq!(own_lettings_on(&w.records), own);
    // A pause for a failure laid over a batch is lifted by the owner, and that is a letting on.
    w.pause_in_batch(3);
    w.engine_pauses("the round failed");
    w.resume();
    assert_eq!(own_lettings_on(&w.records), own + 1);
    w.pause();
    w.resume();
    assert_eq!(own_lettings_on(&w.records), own + 2);
    // A pause by hand laid over a batch's is lifted by the owner, and that is a letting on too.
    w.pause_in_batch(4);
    w.pause();
    w.resume();
    assert_eq!(own_lettings_on(&w.records), own + 3);
}

#[test]
fn a_pause_holds_back_every_round_of_a_run_for_what_no_person_wrote() {
    let (mut w, ..) = ran();
    w.outside_writes("main");
    let research = w.start("research");
    w.returns("research");
    w.pause();
    assert_eq!(decide::hold(&w.flow, &w.records, research), Hold::Rounds);
    let mut first = World::with_gate(vec![cell("research", &["to research"], &["plan"])]);
    first.words(&["to research"]);
    first.person_writes("to research");
    let run = first.start("research");
    first.returns("research");
    first.pause();
    assert_eq!(decide::hold(&first.flow, &first.records, run), Hold::Rounds);
}

#[test]
fn a_persons_choice_runs_nothing_while_the_work_is_paused() {
    let (mut w, _) = chosen();
    w.pause();
    // A person writes the choice as it stands: its meaning does not change, and no cell has a reason to run.
    w.person_confirms("choice", "yes");
    assert_eq!(w.decide(), resting());
    // Changed by the person, the choice is a reason of the cell that reads it, and no message: it waits.
    w.person_sets("choice", "no");
    assert!(matches!(w.decide(), Decision::Paused { .. }));
    w.resume();
    assert_eq!(reasons(&w.decide()), ("use".into(), vec![("choice".into(), false)]));
}

/// A research that the brief, the owner's answers to its questions and the owner's words to it run, which ran and asked
/// the questions `which` and `how`, waiting for each, and an implementation of its plan. Returns the versions of the
/// two questions.
fn asked() -> (World, Seq, Seq) {
    let mut w = World::with_gate(vec![
        cell(
            "research",
            &["brief", "research answered", "spoken to research"],
            &["plan"],
        ),
        cell("implement", &["plan"], &["code"]),
    ]);
    w.answering("research answered");
    w.turning("spoken to research");
    w.person_writes("brief");
    w.run("research", &[("plan", Matters)]);
    let which = w.questions("research", "which", true);
    let how = w.questions("research", "how", true);
    (w, which, how)
}

// An answer is the owner's act on the questions, not words to the cell: a paused work records it and keeps it for when
// it is let on, then runs the cell once for every answer given meanwhile. Fails where an answer passes the pause.
#[test]
fn a_paused_work_keeps_an_answer_and_runs_the_cell_once_for_every_answer_when_it_is_let_on() {
    let (mut w, which, how) = asked();
    w.answers("which", which, 1);
    w.outside_writes("research answered");
    w.pause();
    w.answers("how", how, 2);
    w.outside_writes("research answered");
    assert_eq!(
        w.decide(),
        Decision::Paused {
            cell: "research".into()
        }
    );
    w.resume();
    assert_eq!(
        reasons(&w.decide()),
        ("research".into(), vec![("research answered".into(), false)])
    );
}

#[test]
fn a_paused_work_answers_the_owners_words_to_a_cell_that_also_has_answers_waiting_and_runs_it_for_both() {
    let (mut w, which, _) = asked();
    w.pause();
    w.answers("which", which, 1);
    w.outside_writes("research answered");
    assert_eq!(
        w.decide(),
        Decision::Paused {
            cell: "research".into()
        }
    );
    w.outside_writes("spoken to research");
    assert_eq!(
        reasons(&w.decide()),
        (
            "research".into(),
            vec![
                ("research answered".into(), false),
                ("spoken to research".into(), false)
            ]
        )
    );
}

// The pause holds back the rounds of a run started for an answer as it does those of any run that no person's words
// started: here the work was not paused as the run began.
#[test]
fn a_pause_holds_back_the_rounds_of_a_run_started_for_an_answer() {
    let (mut w, which, _) = asked();
    w.answers("which", which, 1);
    w.outside_writes("research answered");
    let run = w.start("research");
    w.returns("research");
    assert_eq!(decide::hold(&w.flow, &w.records, run), Hold::Nothing);
    w.pause();
    assert_eq!(decide::hold(&w.flow, &w.records, run), Hold::Rounds);
}
