//! A question a cell waits for holds the work at the cell (design document `data-and-context`, 33, 36): the cell is
//! entered for nothing and no later cell runs while it stands with no answer to its latest version.

use std::num::NonZeroU32;

use reading::{Reading, Reason};

use super::*;

/// A research that the brief and the owner's answers to it run, writing the plan, and an implementation of the plan;
/// the research ran once and asked the question `which`, waiting for it or not. Returns the question's version.
fn asked(waits: bool) -> (World, Seq) {
    let mut w = World::with_gate(vec![
        cell("research", &["brief", "research answered"], &["plan"]),
        cell("implement", &["plan"], &["code"]),
    ]);
    w.answering("research answered");
    w.person_writes("brief");
    w.run("research", &[("plan", Matters)]);
    let version = w.questions("research", "which", waits);
    (w, version)
}

/// The wait at the cell for the owner's answer to the question.
fn waits_for(at: &str, question: &str) -> Decision {
    Decision::Wait {
        at: at.into(),
        on: vec![Waited::Answer {
            question: question.to_string(),
        }],
    }
}

#[test]
fn a_question_the_cell_waits_for_holds_the_work_at_the_cell_and_no_later_cell_runs() {
    let (w, _) = asked(true);
    assert_eq!(w.decide(), waits_for("research", "which"));
}

#[test]
fn a_cell_held_by_its_question_is_entered_for_what_is_new_to_it_from_before_it_and_the_question_holds_again_after() {
    let (mut w, _) = asked(true);
    // The brief the question was asked on is written anew: the question may be out of date, and the cell runs for it.
    w.person_writes("brief");
    assert_eq!(
        reasons(&w.decide()),
        ("research".to_string(), vec![("brief".to_string(), false)])
    );
    w.start("research");
    w.finish("research", &[]);
    // The cell neither withdrew the question nor asked it again: it stands, and holds the work as before.
    assert_eq!(w.decide(), waits_for("research", "which"));
}

/// The research of [`asked`], also taking the messages of other agents to its line, given as a queue as every flow
/// that compiles declares it.
fn hearing_research() -> Cell {
    let mut research = cell("research", &["brief", "research answered", "messages"], &["plan"]);
    research.told_at_most = [("messages".into(), NonZeroU32::new(20).expect("twenty"))].into();
    research
}

#[test]
fn a_cell_held_by_its_question_is_entered_for_another_agents_message_to_its_line_and_stays_held() {
    let mut w = World::with_gate(vec![hearing_research(), cell("implement", &["plan"], &["code"])]);
    w.answering("research answered");
    w.written_outside("messages", "conversation");
    w.flow = w.flow.clone().with_line_inputs(["messages".into()]);
    w.person_writes("brief");
    w.run("research", &[("plan", Matters)]);
    w.questions("research", "which", true);
    w.architect_says("messages");
    assert_eq!(
        reasons(&w.decide()),
        ("research".to_string(), vec![("messages".to_string(), false)])
    );
    w.start("research");
    w.finish("research", &[]);
    // The run left the question as it was: it holds the work again.
    assert_eq!(w.decide(), waits_for("research", "which"));
}

/// The research and implementation of [`asked`], the research also taking the messages of other agents to its line, its
/// one run having dealt with these, and asked `which`, waiting for it.
fn asked_hearing(dealt_with: &[&str]) -> World {
    let mut w = World::with_gate(vec![hearing_research(), cell("implement", &["plan"], &["code"])]);
    w.answering("research answered");
    w.written_outside("messages", "conversation");
    w.flow = w.flow.clone().with_line_inputs(["messages".into()]);
    w.person_writes("brief");
    w.start("research");
    w.finish_dealing("research", dealt_with, &[("plan", Matters)]);
    w.questions("research", "which", true);
    w
}

#[test]
fn a_message_runs_the_held_cell_with_what_it_left_undealt_and_left_undealt_itself_does_not_run_it_again() {
    let mut w = asked_hearing(&[]);
    w.architect_says("messages");
    assert_eq!(
        reasons(&w.decide()),
        (
            "research".to_string(),
            vec![("brief".to_string(), false), ("messages".to_string(), false)]
        )
    );
    w.start("research");
    w.finish_dealing("research", &[], &[]);
    assert_eq!(w.decide(), waits_for("research", "which"));
}

// A round is given only so many messages of a line's queue. One waiting behind them is told to no round, so it enters no
// held cell while the first is left undealt; once that is dealt with, the next enters it. Fails where the message a run
// was not told releases the question again and again.
#[test]
fn a_message_behind_what_a_round_is_given_runs_no_held_cell() {
    let mut w = asked_hearing(&["brief"]);
    w.told_at_most("research", "messages", 1);
    w.architect_says("messages");
    w.architect_says("messages");
    w.start("research");
    w.finish_dealing("research", &[], &[]);
    assert_eq!(w.decide(), waits_for("research", "which"));

    let mut w = asked_hearing(&["brief"]);
    w.told_at_most("research", "messages", 1);
    w.architect_says("messages");
    w.architect_says("messages");
    w.start("research");
    w.finish_dealing("research", &["messages"], &[]);
    assert_eq!(reasons(&w.decide()).0, "research");
}

// A message whose exchange is at the limit begins no run by itself: behind a message left undealt it releases nothing,
// though the run another sender's message begins is told it too. Fails where it enters the held cell again for itself.
#[test]
fn a_withheld_message_behind_an_undealt_one_runs_no_held_cell() {
    let mut research = hearing_research();
    research.limit = 2;
    let mut w = World::with_gate(vec![research, cell("implement", &["plan"], &["code"])]);
    w.answering("research answered");
    w.written_outside("messages", "conversation");
    w.flow = w.flow.clone().with_line_inputs(["messages".into()]);
    w.person_writes("brief");
    // The line reaches the cell by its first run; the two rounds after it use up what the other line may deliver.
    w.run("research", &[("plan", Matters)]);
    for _ in 0..2 {
        w.agent_says("messages", "other");
        w.start("research");
        w.finish_dealing("research", &["messages"], &[]);
    }
    w.questions("research", "which", true);
    w.architect_says("messages");
    let withheld = w.agent_says("messages", "other");
    assert_eq!(reasons(&w.decide()).0, "research");
    w.start("research");
    let told = w.records.started.iter().last().expect("the run").basis[&BlockId::from("messages")];
    assert_eq!(told, Some(withheld));
    w.finish_dealing("research", &[], &[]);
    assert_eq!(w.decide(), waits_for("research", "which"));
    // A new message of the exchange at its limit releases nothing either.
    w.agent_says("messages", "other");
    assert_eq!(w.decide(), waits_for("research", "which"));
}

// The walk goes on past a message at its limit, but not to a cell that takes the turn: a run at rest of one is not
// continued, and the work waits where the message does. Fails where the run goes on with the message unread.
#[test]
fn a_run_at_rest_of_a_cell_that_takes_the_turn_waits_for_a_message_at_its_limit() {
    let mut research = hearing_research();
    research.limit = 2;
    let mut check = cell("check", &["plan"], &["verdict"]);
    check.turn = true;
    let mut w = World::with_gate(vec![research, check]);
    w.answering("research answered");
    w.written_outside("messages", "conversation");
    w.flow = w.flow.clone().with_line_inputs(["messages".into()]);
    w.person_writes("brief");
    w.run("research", &[("plan", Matters)]);
    for _ in 0..2 {
        w.agent_says("messages", "other");
        w.start("research");
        w.finish_dealing("research", &["messages"], &[]);
    }
    let run = w.start("check");
    w.returns("check");
    assert_eq!(w.decide(), go_on("check", run));
    w.agent_says("messages", "other");
    let waits = w.decide();
    assert!(
        matches!(
            &waits,
            Decision::Wait { at, on } if at.as_str() == "research" && matches!(on.as_slice(), [Waited::Exchange { .. }])
        ),
        "{waits:?}"
    );
}

// As the test above, of a cell that ends the work and takes no turn: its run at rest is not continued either. Fails
// where only a cell that takes the turn is held.
#[test]
fn a_run_at_rest_of_a_cell_that_ends_the_work_waits_for_a_message_at_its_limit() {
    let mut research = hearing_research();
    research.limit = 2;
    let mut merge = cell("merge", &["plan"], &["verdict"]);
    merge.ends = true;
    let mut w = World::new(vec![research, merge]);
    w.answering("research answered");
    w.written_outside("messages", "conversation");
    w.flow = w.flow.clone().with_line_inputs(["messages".into()]);
    w.person_writes("brief");
    w.run("research", &[("plan", Matters)]);
    for _ in 0..2 {
        w.agent_says("messages", "other");
        w.start("research");
        w.finish_dealing("research", &["messages"], &[]);
    }
    let run = w.start("merge");
    w.returns("merge");
    assert_eq!(w.decide(), go_on("merge", run));
    w.agent_says("messages", "other");
    let waits = w.decide();
    assert!(
        matches!(
            &waits,
            Decision::Wait { at, on } if at.as_str() == "research" && matches!(on.as_slice(), [Waited::Exchange { .. }])
        ),
        "{waits:?}"
    );
}

// Another agent's message between a review's send-backs neither starts their count anew nor makes the run it is new to
// other than a way round, for the walk and for the independent reading. Fails where either of the two does.
#[test]
fn the_walk_and_the_reading_hold_a_send_back_limit_across_messages() {
    let mut implement = cell("implement", &["plan", "opinions", "messages"], &["code"]);
    implement.limit = 2;
    implement.told_at_most = [("messages".into(), NonZeroU32::new(20).expect("twenty"))].into();
    let mut w = World::with_gate(vec![implement, cell("review", &["code"], &["opinions"])]);
    w.written_outside("messages", "conversation");
    w.flow = w.flow.clone().with_line_inputs(["messages".into()]);
    w.person_writes("plan");
    w.run("implement", &[("code", Matters)]);
    w.run("review", &[("opinions", Matters)]);
    w.agent_says("messages", "other");
    w.run("implement", &[("code", Matters)]);
    w.run("review", &[("opinions", Matters)]);
    w.agent_says("messages", "other");
    assert_eq!(
        w.decide(),
        Decision::Wait {
            at: "implement".into(),
            on: vec![Waited::Limit {
                runs: 2,
                by: "review".into()
            }],
        }
    );
    let place = w.tick();
    let reading = Reading::new(&w.flow, &w.records);
    let reasons = reading.reasons(&w.flow.cells()[0], place);
    assert!(reading.at_limit(&w.flow, 0, &reasons), "{reasons:?}");
}

/// Whether the walk enters the research, the independent reading giving the same reasons, and none where it waits.
fn entered_by_walk_and_reading(w: &mut World) -> bool {
    let place = w.tick();
    let (enters, because) = match w.decide() {
        Decision::Run { cell, because, .. } if cell.as_str() == "research" => (true, because),
        Decision::Wait { .. } => (false, Vec::new()),
        other => panic!("neither runs the research nor waits: {other:?}"),
    };
    let research = (w.flow.cells().iter())
        .find(|c| c.id.as_str() == "research")
        .expect("a cell of the flow");
    let read = Reading::new(&w.flow, &w.records).entering(&w.flow, research, place);
    assert_eq!(read, differential::as_reasons(&because));
    enters
}

// The independent reading, on histories with messages to the line, which the random ones have none of: the first message
// enters the held cell, one left undealt does not again, and one behind what a round is given does not either. Fails
// where the two disagree on any of the three. The exchange's limit is not the reading's to model.
#[test]
fn the_walk_and_the_independent_reading_agree_on_what_a_message_enters_a_held_cell_for() {
    let mut w = asked_hearing(&["brief"]);
    w.architect_says("messages");
    assert!(entered_by_walk_and_reading(&mut w), "the first message");
    w.start("research");
    w.finish_dealing("research", &[], &[]);
    assert!(!entered_by_walk_and_reading(&mut w), "left undealt");

    let mut w = asked_hearing(&["brief"]);
    w.told_at_most("research", "messages", 1);
    w.architect_says("messages");
    w.architect_says("messages");
    assert!(entered_by_walk_and_reading(&mut w), "the first of two");
    w.start("research");
    w.finish_dealing("research", &[], &[]);
    assert!(!entered_by_walk_and_reading(&mut w), "the second is behind the first");
}

// The independent reading, on a history with a run that waits for a question by name, which the random ones have none
// of: the question, asked with no cell waiting for it, holds the cell that named it until it is answered.
#[test]
fn the_walk_and_the_independent_reading_agree_on_a_wait_for_a_question_by_name() {
    let mut w = World::with_gate(vec![hearing_research(), cell("implement", &["plan"], &["code"])]);
    w.answering("research answered");
    w.written_outside("messages", "conversation");
    w.flow = w.flow.clone().with_line_inputs(["messages".into()]);
    w.person_writes("brief");
    w.start("research");
    w.finish_dealing("research", &[], &[("plan", Matters)]);
    let version = w.questions("research", "which", false);
    w.records.change_in_place(|lists| {
        let finished = lists.finished.last_mut().expect("the run finished");
        finished.waits_for_questions = Some(vec!["which".to_string()]);
    });
    assert!(!entered_by_walk_and_reading(&mut w), "named");
    w.answers("which", version, 1);
    assert!(entered_by_walk_and_reading(&mut w), "answered");
}

#[test]
fn a_held_cell_that_asks_again_without_waiting_lets_the_work_go_on() {
    let mut w = asked_hearing(&["brief"]);
    w.architect_says("messages");
    w.run("research", &[]);
    assert_eq!(w.decide(), waits_for("research", "which"));
    w.questions("research", "which", false);
    assert_eq!(reasons(&w.decide()).0, "implement");
}

#[test]
fn a_message_runs_no_held_cell_while_the_work_is_paused_or_waits_for_a_call() {
    let mut w = asked_hearing(&["brief"]);
    w.pause();
    w.architect_says("messages");
    assert_eq!(w.decide(), waits_for("research", "which"));
    w.resume();
    assert_eq!(reasons(&w.decide()).0, "research");
    w.start("research");
    w.asks("research", None);
    w.architect_says("messages");
    let on = match w.decide() {
        Decision::Wait { on, .. } => on,
        other => panic!("the held cell does not wait: {other:?}"),
    };
    assert!(on.iter().any(|waited| matches!(waited, Waited::Halt { .. })), "{on:?}");
}

#[test]
fn a_message_runs_no_held_cell_while_the_item_is_on_hold_or_out_of_scope() {
    for standing in ["on_hold", "out"] {
        let mut w = asked_hearing(&["brief"]);
        w.holding_rounds("running", "running");
        w.flow = w.flow.clone().with_line_inputs(["messages".into()]);
        w.outside_sets("running", standing);
        w.architect_says("messages");
        assert_eq!(
            w.decide(),
            Decision::Stopped {
                cell: "research".into(),
                value: standing.to_string()
            }
        );
    }
}

#[test]
fn a_cell_that_asked_and_dealt_with_nothing_stays_held_by_its_question_until_something_comes_after_what_it_was_told() {
    let mut w = World::with_gate(vec![
        cell("research", &["brief", "research answered"], &["plan"]),
        cell("implement", &["plan"], &["code"]),
    ]);
    w.answering("research answered");
    w.person_writes("brief");
    w.start("research");
    // The run asks and deals with nothing: the brief it was told is not consumed, yet the question stands on it.
    w.finish_dealing("research", &[], &[]);
    w.questions("research", "which", true);
    assert_eq!(w.decide(), waits_for("research", "which"));
    w.person_writes("brief");
    assert_eq!(
        reasons(&w.decide()),
        ("research".to_string(), vec![("brief".to_string(), false)])
    );
}

#[test]
fn a_cell_no_run_of_which_has_finished_stays_held_by_a_question_the_engine_asked_of_it_though_its_input_is_new() {
    let mut w = World::with_gate(vec![
        cell("research", &["brief"], &["plan"]),
        cell("implement", &["plan"], &["code"]),
    ]);
    w.person_writes("brief");
    w.start("research");
    // The engine asks as the research's round ends, of the implementation, which the plan written next is new to.
    w.engine_asks("research", "implement", "protected_files", true);
    w.finish("research", &[("plan", Matters)]);
    assert_eq!(w.decide(), waits_for("implement", "protected_files"));
}

#[test]
fn a_cell_held_by_its_question_is_entered_for_nothing_only_a_later_cell_wrote() {
    let mut w = World::with_gate(vec![
        cell("research", &["brief", "research answered", "opinion"], &["plan"]),
        cell("judge", &["plan"], &["opinion"]),
    ]);
    w.answering("research answered");
    w.person_writes("brief");
    w.run("research", &[("plan", Matters)]);
    w.run("judge", &[("opinion", Matters)]);
    // The cell takes the first opinion, which its second run is told, and the judge writes a second after it.
    w.run("research", &[("plan", Matters)]);
    w.run("judge", &[("opinion", Matters)]);
    // The judge's second opinion of what the cell wrote is new to it, as such an opinion is, and came after what its run
    // was told: the cell would run for it, were it not held by the question it asked on the plan, since only a cell
    // after it wrote it.
    assert_eq!(
        reasons(&w.decide()),
        ("research".to_string(), vec![("opinion".to_string(), true)])
    );
    w.questions("research", "which", true);
    assert_eq!(w.decide(), waits_for("research", "which"));
}

#[test]
fn the_answer_lets_the_cell_be_entered_and_the_work_go_on() {
    let (mut w, version) = asked(true);
    w.answers("which", version, 2);
    w.outside_writes("research answered");
    let Decision::Run { cell, because, .. } = w.decide() else {
        panic!("nothing runs: {:?}", w.decide())
    };
    assert_eq!(cell.as_str(), "research");
    assert_eq!(because, vec![changed("research answered", None, false)]);
    w.start("research");
    w.finish("research", &[]);
    assert!(matches!(w.decide(), Decision::Run { cell, .. } if cell.as_str() == "implement"));
}

#[test]
fn an_answer_to_an_earlier_version_of_the_question_answers_it_no_more() {
    let (mut w, first) = asked(true);
    w.answers("which", first, 1);
    w.questions("research", "which", true);
    assert_eq!(w.decide(), waits_for("research", "which"));
    w.answers("which", first, 2);
    assert_eq!(w.decide(), waits_for("research", "which"));
}

#[test]
fn a_question_withdrawn_holds_the_work_no_more() {
    let (mut w, _) = asked(true);
    w.withdraws("research", "which");
    assert!(matches!(w.decide(), Decision::Run { cell, .. } if cell.as_str() == "implement"));
}

#[test]
fn a_question_the_cell_waits_for_holds_the_work_no_more_while_the_cell_is_skipped_and_holds_it_again_once_it_applies() {
    // A question of a cell that is skipped is folded away: it holds the work at no place, as its cell does not run to
    // take the answer.
    let mut w = World::with_gate(vec![
        cell("research", &["brief"], &["plan"]),
        when("deep", "yes", cell("design", &["plan"], &["design"])),
        cell("implement", &["plan", "design"], &["code"]),
    ]);
    w.person_writes("brief");
    w.person_sets("deep", "yes");
    w.run("research", &[("plan", Matters)]);
    w.run("design", &[("design", Matters)]);
    let version = w.questions("design", "how", true);
    assert_eq!(w.decide(), waits_for("design", "how"));
    w.person_sets("deep", "no");
    // The cell is skipped now: its question stands, and the work goes on after it.
    assert!(matches!(w.decide(), Decision::Run { cell, .. } if cell.as_str() == "implement"));
    // The cell applies again: its question, which still stands unanswered, holds the work at it again.
    w.person_sets("deep", "yes");
    assert_eq!(w.decide(), waits_for("design", "how"));
    w.answers("how", version, 1);
    assert!(matches!(w.decide(), Decision::Run { cell, .. } if cell.as_str() == "implement"));
}

#[test]
fn a_merge_begun_while_the_asking_cell_was_skipped_ends_the_work_though_its_question_holds_the_work_again_by_then() {
    // The merge's round, once begun, is under way until it ends, and its finish ends the work: a question whose cell
    // applies again meanwhile holds back what begins after the round, and nothing begins after the merge.
    let mut w = World::with_gate(vec![
        cell("research", &["brief"], &["deep"]),
        when("deep", "yes", cell("design", &["brief"], &["design"])),
    ]);
    w.person_writes("brief");
    w.run("research", &[("deep", Value("yes"))]);
    w.run("design", &[("design", Matters)]);
    w.questions("design", "how", true);
    w.says("the merge may go", true);
    assert_eq!(w.decide(), waits_for("design", "how"));
    w.person_sets("deep", "no");
    let merge = w.start("merge");
    w.person_sets("deep", "yes");
    assert_eq!(w.decide(), busy("merge", merge));
    w.finish("merge", &[]);
    assert_eq!(w.decide(), Decision::Ended(End::Merged));
}

#[test]
fn a_question_the_cell_does_not_wait_for_holds_nothing() {
    let (w, _) = asked(false);
    assert!(matches!(w.decide(), Decision::Run { cell, .. } if cell.as_str() == "implement"));
}

#[test]
fn a_question_of_a_later_cell_holds_the_work_at_that_cell_and_lets_an_earlier_one_run() {
    let (mut w, _) = asked(false);
    w.run("implement", &[("code", Matters)]);
    w.questions("implement", "how", true);
    assert_eq!(w.decide(), waits_for("implement", "how"));
    // The research runs for what is new to it; the implementation's question still holds the work there after it.
    w.person_writes("brief");
    w.run("research", &[("plan", DoesNotMatter)]);
    assert_eq!(w.decide(), waits_for("implement", "how"));
}

#[test]
fn an_answer_to_a_version_no_question_has_is_a_fault_of_the_records() {
    let (mut w, version) = asked(true);
    let at = w.answers("which", Seq(version.0 + 100), 1);
    assert_eq!(w.decide(), Decision::Fault(RecordFault::AnswerNoVersion(at)));
}

#[test]
fn the_owner_speaking_to_a_cell_held_by_its_question_enters_it_and_it_goes_on_waiting() {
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
    w.questions("research", "which", true);
    w.outside_writes("spoken to research");
    let Decision::Run { cell, because, .. } = w.decide() else {
        panic!("nothing runs: {:?}", w.decide())
    };
    assert_eq!(cell.as_str(), "research");
    assert_eq!(because, vec![changed("spoken to research", None, false)]);
    // The round answers the owner and is held to nothing its cell must write, since the cell still waits.
    let answering = w.start("research");
    let told = decide::told(&w.flow, &w.records, answering).expect("the run started");
    assert!(told.waits);
    w.finish("research", &[]);
    assert_eq!(w.decide(), waits_for("research", "which"));
}

#[test]
fn a_line_has_reached_the_cell_running_or_holding_the_work_on_it_and_else_the_one_that_ran_last() {
    let mut w = World::with_gate(vec![
        cell("research", &["brief"], &["plan"]),
        cell("better", &["plan"], &["better"]),
        cell("deep", &["better"], &["solution"]),
        cell("implement", &["solution"], &["code"]),
    ]);
    let line: Vec<decide::CellId> = vec!["research".into(), "better".into(), "implement".into()];
    let reached = |w: &World| decide::reached(&w.flow, &w.records, &line);
    // No cell of the line ran, and the work stands at none of them.
    assert_eq!(reached(&w), None);
    w.person_writes("brief");
    w.start("research");
    assert_eq!(reached(&w), Some("research".into()), "running");
    w.finish("research", &[("plan", Matters)]);
    w.run("better", &[("better", Matters)]);
    // A cell of another line runs: the line is at its cell that ran last.
    w.start("deep");
    assert_eq!(reached(&w), Some("better".into()), "ran last");
    w.finish("deep", &[("solution", Matters)]);
    w.run("implement", &[("code", Matters)]);
    assert_eq!(
        reached(&w),
        Some("implement".into()),
        "ran last, by the order of the runs"
    );
    // The work held at a cell of the line by its question: there, though another cell of the line ran after it.
    w.questions("better", "which", true);
    w.person_writes("brief");
    w.run("research", &[("plan", DoesNotMatter)]);
    assert_eq!(w.decide(), waits_for("better", "which"));
    assert_eq!(reached(&w), Some("better".into()), "holding the work");
}

/// A research its question `which` holds, which the owner's words entered: gives the run they entered it with.
fn spoken_to_while_held() -> (World, decide::RunId, Seq) {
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
    let version = w.questions("research", "which", true);
    w.outside_writes("spoken to research");
    let run = w.start("research");
    (w, run, version)
}

#[test]
fn a_cell_held_by_its_question_that_asked_for_a_tool_answering_the_owner_is_entered_for_its_result() {
    let (mut w, _, _) = spoken_to_while_held();
    let call = w.asks("research", None);
    assert_eq!(
        w.decide(),
        Decision::Wait {
            at: "research".into(),
            on: vec![
                Waited::Answer {
                    question: "which".to_string()
                },
                Waited::Halt { halt: call, on: None }
            ],
        }
    );
    w.done(call);
    let Decision::Run { cell, because, .. } = w.decide() else {
        panic!("nothing runs: {:?}", w.decide())
    };
    assert_eq!(cell.as_str(), "research");
    assert_eq!(
        because,
        vec![
            changed("spoken to research", None, false),
            Cause::Results { halts: vec![call] }
        ]
    );
    // The run given the result answers the owner and goes on waiting, held to nothing its cell must write.
    let given = w.start("research");
    assert!(decide::told(&w.flow, &w.records, given).expect("the run started").waits);
    w.finish("research", &[]);
    assert_eq!(w.decide(), waits_for("research", "which"));
}

/// The walk's decision to run the research, as `reasons` shows it and whole, and the reasons the independent reading
/// gives for entering it.
fn run_and_reading(w: &mut World) -> (Vec<(String, bool)>, Vec<Cause>, Vec<Reason>) {
    let place = w.tick();
    let decision = w.decide();
    let (cell, shown) = reasons(&decision);
    assert_eq!(cell, "research");
    let Decision::Run { because, .. } = decision else {
        unreachable!("`reasons` gives only the reasons of a run")
    };
    let research = (w.flow.cells().iter())
        .find(|c| c.id.as_str() == cell)
        .expect("a cell of the flow");
    let read = Reading::new(&w.flow, &w.records).entering(&w.flow, research, place);
    (shown, because, read)
}

// Design document `data-and-context`, 32: input from before the cell enters it though its question stands, and the
// results the cell is owed are in: it is entered for both, as it is where no question holds it, since a run begun
// without them would leave them owed for one more round.
#[test]
fn a_cell_held_by_its_question_is_given_the_results_all_in_that_it_is_owed_when_input_from_before_it_enters_it() {
    let (mut w, _, _) = spoken_to_while_held();
    let call = w.asks("research", None);
    w.done(call);
    w.person_writes("brief");
    let (shown, because, read) = run_and_reading(&mut w);
    assert_eq!(
        shown,
        vec![
            ("brief".to_string(), false),
            ("spoken to research".to_string(), false),
            ("results".to_string(), false)
        ]
    );
    assert_eq!(because.last(), Some(&results(&[call])));
    assert_eq!(read, differential::as_reasons(&because));
}

// A result still to come keeps the cell waiting for it and for the answer, whatever from before the cell is new.
#[test]
fn a_cell_held_by_its_question_and_owed_a_result_still_to_come_is_entered_for_nothing_from_before_it() {
    let (mut w, _, _) = spoken_to_while_held();
    let call = w.asks("research", None);
    w.person_writes("brief");
    let wait = Decision::Wait {
        at: "research".into(),
        on: vec![
            Waited::Answer {
                question: "which".to_string(),
            },
            Waited::Halt { halt: call, on: None },
        ],
    };
    assert_eq!(w.decide(), wait);
    let place = w.tick();
    let research = (w.flow.cells().iter())
        .find(|c| c.id.as_str() == "research")
        .expect("a cell of the flow");
    assert_eq!(
        Reading::new(&w.flow, &w.records).entering(&w.flow, research, place),
        vec![]
    );
}

#[test]
fn a_round_entered_for_the_owners_words_is_judged_as_its_cell_stood_when_it_began_though_its_question_is_answered_meanwhile()
 {
    let (mut w, run, version) = spoken_to_while_held();
    w.answers("which", version, 2);
    w.outside_writes("research answered");
    let told = decide::told(&w.flow, &w.records, run).expect("the run started");
    assert!(
        told.waits,
        "held to nothing its cell must write, as it was entered for the words while it waited"
    );
}

// The tests below read the rule of the design document `data-and-context`, 32: a cell its question holds is entered for
// what has come to it from before it or from outside the work after the latest version of that block a run of it was
// told, and for nothing else but the owner's words or answer and the results of calls.

#[test]
fn a_cell_is_held_by_its_question_against_what_a_later_run_of_it_was_told_though_an_earlier_run_was_told_less() {
    let mut w = World::with_gate(vec![
        cell("research", &["brief", "research answered"], &["plan"]),
        cell("implement", &["plan"], &["code"]),
    ]);
    w.answering("research answered");
    w.person_writes("brief");
    w.start("research");
    w.finish_dealing("research", &[], &[]);
    // The second brief is after what the first run was told, and is what the second run is told.
    w.person_writes("brief");
    w.start("research");
    w.finish_dealing("research", &[], &[]);
    w.questions("research", "which", true);
    assert_eq!(w.decide(), waits_for("research", "which"));
    // A third brief is after both.
    w.person_writes("brief");
    assert_eq!(reasons(&w.decide()).0, "research");
}

#[test]
fn a_cell_held_by_its_question_is_entered_for_what_a_cell_before_it_wrote_after_it_was_told() {
    let mut w = World::with_gate(vec![
        cell("intake", &["request"], &["brief"]),
        cell("research", &["brief", "research answered"], &["plan"]),
        cell("implement", &["plan"], &["code"]),
    ]);
    w.answering("research answered");
    w.person_writes("request");
    w.run("intake", &[("brief", Matters)]);
    w.run("research", &[("plan", Matters)]);
    w.questions("research", "which", true);
    assert_eq!(w.decide(), waits_for("research", "which"));
    // The request changes, the intake writes a new brief the question was not asked on.
    w.person_writes("request");
    w.run("intake", &[("brief", Matters)]);
    assert_eq!(
        reasons(&w.decide()),
        ("research".to_string(), vec![("brief".to_string(), false)])
    );
}

#[test]
fn a_cell_held_by_its_question_is_entered_for_a_version_from_outside_though_a_later_cell_wrote_an_older_one() {
    // `opinion` is written by the judge, after the cell, and by a source outside the work: the version from outside came
    // after what the run was told, and enters the cell though the judge's, which came after it too, is no reason to.
    let mut w = World::with_gate(vec![
        cell("research", &["brief", "research answered", "opinion"], &["plan"]),
        cell("judge", &["plan"], &["opinion"]),
    ]);
    w.answering("research answered");
    w.written_outside("opinion", "reviewers");
    w.person_writes("brief");
    w.run("research", &[("plan", Matters)]);
    w.run("judge", &[("opinion", Matters)]);
    w.run("research", &[("plan", Matters)]);
    w.run("judge", &[("opinion", Matters)]);
    w.outside_writes("opinion");
    w.questions("research", "which", true);
    assert_eq!(reasons(&w.decide()).0, "research");
}

#[test]
fn a_cell_entered_past_its_question_that_withdraws_it_lets_the_work_go_on() {
    let (mut w, _) = asked(true);
    w.person_writes("brief");
    w.start("research");
    w.finish("research", &[("plan", Matters)]);
    w.withdraws("research", "which");
    assert!(matches!(w.decide(), Decision::Run { cell, .. } if cell.as_str() == "implement"));
}

#[test]
fn a_cell_entered_past_its_question_that_asks_it_again_holds_the_work_on_the_new_question_only() {
    let (mut w, _) = asked(true);
    w.person_writes("brief");
    w.start("research");
    w.finish("research", &[("plan", Matters)]);
    let again = w.questions("research", "which", true);
    assert_eq!(w.decide(), waits_for("research", "which"));
    w.answers("which", again, 2);
    assert!(!matches!(w.decide(), Decision::Wait { .. }));
}

#[test]
fn a_run_abandoned_that_a_held_cell_was_entered_for_saw_nothing_and_the_cell_is_entered_again() {
    let mut w = World::with_gate(vec![
        when(
            "deep",
            "yes",
            cell("research", &["brief", "research answered"], &["plan"]),
        ),
        cell("implement", &["plan"], &["code"]),
    ]);
    w.answering("research answered");
    w.person_sets("deep", "yes");
    w.person_writes("brief");
    w.run("research", &[("plan", Matters)]);
    w.questions("research", "which", true);
    w.person_writes("brief");
    // The cell is entered for the new brief; its round ends, and then the cell no longer applies: the run is abandoned.
    w.start("research");
    w.returns("research");
    w.person_sets("deep", "no");
    w.abandon();
    w.person_sets("deep", "yes");
    // The abandoned run saw no brief: the question holds the cell against none, and the brief enters it again.
    assert_eq!(
        reasons(&w.decide()),
        ("research".to_string(), vec![("brief".to_string(), false)])
    );
}

#[test]
fn a_cell_that_does_not_apply_is_entered_for_nothing_new_though_its_question_stands() {
    let mut w = World::with_gate(vec![
        cell("research", &["brief"], &["plan"]),
        when("deep", "yes", cell("design", &["plan"], &["design"])),
        cell("implement", &["plan", "design"], &["code"]),
    ]);
    w.person_writes("brief");
    w.person_sets("deep", "yes");
    w.run("research", &[("plan", Matters)]);
    w.run("design", &[("design", Matters)]);
    w.questions("design", "how", true);
    w.person_sets("deep", "no");
    w.person_writes("brief");
    w.run("research", &[("plan", Matters)]);
    // The design is skipped: the plan new to it enters it no more than before.
    assert!(matches!(w.decide(), Decision::Run { cell, .. } if cell.as_str() == "implement"));
}
