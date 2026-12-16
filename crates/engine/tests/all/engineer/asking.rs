//! The questions the owner is asked about a plan's choices, on single works of the engineer's flow taken through `handle`
//! step by step: one cell, on the line that wrote the plan, asks them once the plan's reviews passed it (decision
//! the-owner-is-asked-once-the-reviews-passed-the-plan). What an answer runs follows from the data alone (design
//! document `data-and-context`, 5, 9, 28, 31, 32): the option the plan goes by runs nothing; another runs the cell that
//! asked, which brings the plan to it, and the plan so changed runs its reviews, but never the cell that wrote it.

use decide::{CellId, Decision, Outsider, Pauser, RunId, Waited};
use engine::{Came, Effect, Event, Question, Spent, Way};
use flow::Compiled;

use super::single::{W, wrote};
use super::{compiled, engineer, engineer_source};

/// A question about a choice of the plan's, which recommends its first option, the plan's own.
pub(super) fn choice(name: &str, waits: bool) -> Question {
    let way = |does: &str| Way {
        does: does.to_string(),
        follows: format!("what follows from {does}"),
    };
    Question::Asked {
        name: name.to_string(),
        waits,
        recommends: Some(1),
        ask: format!("Which way for {name}?"),
        options: vec![way("the plan's way"), way("the other way")],
        about: None,
        reasons: Default::default(),
    }
}

/// The owner answers the latest version of the question with the option; gives what the engine gave to be done of it.
pub(super) fn answers(w: &mut W, name: &str, option: u64) -> Vec<Effect> {
    let version = {
        let questions = decide::questions::questions(&w.work.records);
        let asked = questions.get(name).expect("the question was asked");
        super::latest_number(&w.flow, &w.work.records, asked)
    };
    w.on(Event::Answer {
        question: name.to_string(),
        version,
        option,
        why: None,
    })
}

/// How many runs of the cell began.
fn runs(w: &W, cell: &str) -> usize {
    (w.work.records.started.iter())
        .filter(|s| s.cell.as_str() == cell)
        .count()
}

/// The cell whose round is under way, with what its round was told ran it, by the names its agent is told.
fn entered(w: &W) -> (String, Vec<String>) {
    let (run, cell) = w.round();
    let told = w.told(run, &cell);
    (cell, told)
}

/// The round of this run is told to hand in what it has, as these effects say, and hands in nothing, dealing with
/// nothing that ran it.
fn hands_in_what_it_has(w: &mut W, run: RunId, effects: &[Effect]) {
    let versions = (effects.iter())
        .find_map(|e| match e {
            Effect::Tell { run: told, telling } if *told == run && telling.hurry => Some(telling.versions.clone()),
            _ => None,
        })
        .unwrap_or_else(|| panic!("the round under way is not told to hand in what it has: {effects:?}"));
    w.on(Event::SaidToRound { run, versions });
    w.on(Event::Returned {
        run,
        came: Came::works(Vec::new(), Vec::new()),
        spent: Spent::NOTHING,
    });
}

/// The work from its start to the implementation's round, with a question about a choice of the plan's, `naming`, asked
/// before it that the work does not wait for; and the run of the implementation's round.
fn building_with_a_question() -> (W, RunId) {
    let mut w = W::passed_plan();
    w.asks("Q1", &[], vec![choice("naming", false)]);
    let (building, cell) = w.round();
    assert_eq!(cell, "I1", "a question the work does not wait for lets it go on");
    (w, building)
}

// The owner takes the option the plan goes by: nothing runs for it but the check, which waited for the answer as it
// waits for every question the owner was asked.
#[test]
fn the_merge_waits_for_a_question_of_the_plan_s_choices_and_the_plan_s_own_option_runs_no_cell_again() {
    let (mut w, _) = building_with_a_question();
    w.hands_in("I1", &[("code", None), ("title", None), ("evidence", None)], Vec::new());
    w.reviews_pass();
    let Decision::Wait { at, on } = w.decision() else {
        panic!("the work does not wait: {:?}", w.decision());
    };
    assert_eq!(at.as_str(), "M1");
    let unanswered = decide::Condition::Is {
        block: "asked".into(),
        value: "answered".into(),
    };
    let waits_for_the_answer = |w: &Waited| matches!(w, Waited::Precondition { on, .. } if *on == unanswered);
    assert!(on.iter().any(waits_for_the_answer), "{on:?}");
    answers(&mut w, "naming", 1);
    assert_eq!(w.round().1, "M1", "the answer runs the check");
    for cell in ["R1", "P1", "P2", "Q1", "I1", "T1", "T2", "T3"] {
        assert_eq!(runs(&w, cell), 1, "{cell}");
    }
}

// The owner takes another option while the change is being built: the cell that asked runs, and brings the plan to it;
// its reviews judge the plan so changed, and the change is built on it. The cell that asked is not run by the plan it
// wrote itself.
#[test]
fn another_option_has_the_cell_that_asked_bring_the_plan_to_it_and_its_reviews_judge_it_before_it_is_built() {
    let (mut w, building) = building_with_a_question();
    let effects = answers(&mut w, "naming", 2);
    hands_in_what_it_has(&mut w, building, &effects);
    let (cell, told) = entered(&w);
    assert_eq!((cell.as_str(), told), ("Q1", vec!["q1_questions".to_string()]));
    w.hands_in("Q1", &[("plan_owner", None), ("plan_agent", None)], Vec::new());
    for (review, verdict) in [("P1", "plan_ok"), ("P2", "tree_ok")] {
        let (cell, told) = entered(&w);
        assert_eq!((cell.as_str(), told), (review, vec!["plan".to_string()]));
        w.hands_in(review, &[(verdict, Some("yes"))], Vec::new());
    }
    let (cell, told) = entered(&w);
    assert_eq!((cell.as_str(), told), ("I1", vec!["plan".to_string()]));
    w.hands_in("I1", &[("code", None), ("title", None), ("evidence", None)], Vec::new());
    w.reviews_pass();
    assert_eq!(w.round().1, "M1");
    assert_eq!((runs(&w, "R1"), runs(&w, "Q1")), (1, 2));
}

// A review fails the plan as the cell that asked brought it to the owner's option: its point goes to the plan's writer,
// nothing is asked while the plan does not pass, and the cell that asks looks at the plan the writer changed once the
// reviews passed it. It asks nothing more, and the work goes on: the two settle.
#[test]
fn a_review_that_fails_the_plan_brought_to_an_option_goes_to_its_writer_and_what_it_changes_is_looked_at_once_it_passes()
 {
    let (mut w, building) = building_with_a_question();
    let effects = answers(&mut w, "naming", 2);
    hands_in_what_it_has(&mut w, building, &effects);
    w.hands_in("Q1", &[("plan_owner", None), ("plan_agent", None)], Vec::new());
    w.hands_in("P1", &[("plan_ok", Some("no")), ("plan_review", None)], Vec::new());
    let (cell, told) = entered(&w);
    assert_eq!((cell.as_str(), told), ("R1", vec!["plan_review".to_string()]));
    let answer = [("deep_needed", Some("no")), ("plan_agent", None), ("plan_review", None)];
    w.hands_in("R1", &answer, Vec::new());
    w.hands_in("P1", &[("plan_ok", Some("yes"))], Vec::new());
    w.hands_in("P2", &[("tree_ok", Some("no")), ("tree_review", None)], Vec::new());
    assert_eq!(
        w.round().1,
        "R1",
        "nor is anything asked while the tree's review fails the plan"
    );
    let answer = [("deep_needed", Some("no")), ("plan_agent", None), ("tree_review", None)];
    w.hands_in("R1", &answer, Vec::new());
    w.hands_in("P1", &[("plan_ok", Some("yes"))], Vec::new());
    w.hands_in("P2", &[("tree_ok", Some("yes"))], Vec::new());
    let (cell, told) = entered(&w);
    assert_eq!((cell.as_str(), told), ("Q1", vec!["plan".to_string()]));
    w.hands_in("Q1", &[], Vec::new());
    assert_eq!(w.round().1, "I1");
    assert_eq!(runs(&w, "Q1"), 3);
}

// A question the work waits for holds it at the cell that asked, before the change is built; whichever option the owner
// takes runs that cell (31), which finds the plan as it was.
#[test]
fn a_question_of_the_plan_s_choices_that_waits_holds_the_work_before_it_is_built_until_it_is_answered() {
    let mut w = W::passed_plan();
    w.asks("Q1", &[], vec![choice("naming", true)]);
    let answer = Waited::Answer {
        question: "naming".to_string(),
    };
    assert_eq!(
        w.decision(),
        Decision::Wait {
            at: "Q1".into(),
            on: vec![answer]
        }
    );
    answers(&mut w, "naming", 1);
    let (cell, told) = entered(&w);
    assert_eq!((cell.as_str(), told), ("Q1", vec!["q1_questions".to_string()]));
    w.hands_in("Q1", &[], Vec::new());
    assert_eq!(w.round().1, "I1");
}

// The deep research takes the plan over while a question about the first plan that the work waits for stands with no
// answer: the cell that asked it no longer applies, so the question holds nothing from then on (32), and the work goes
// past that cell to the build of the new plan. The owner's answer then reaches the cell that asks on the deep research's
// line (28), before the build's round under way, and the cell that asked it does not run.
#[test]
fn an_answer_about_a_plan_the_deep_research_took_over_reaches_the_cell_that_asks_on_its_line() {
    let mut w = W::passed_plan();
    w.asks("Q1", &[], vec![choice("naming", true)]);
    assert!(matches!(w.decision(), Decision::Wait { at, .. } if at.as_str() == "Q1"));
    w.on(wrote("background", Outsider::Person, None));
    w.hands_in("R0", &[("tree_entries", None)], Vec::new());
    w.hands_in("R1", &[("deep_needed", Some("yes")), ("found", None)], Vec::new());
    assert!(!decide::applies(&w.flow.flow, &w.work.records, &CellId::from("Q1")));
    let plan = [("plan_owner", None), ("plan_agent", None), ("acceptance", None)];
    w.hands_in("D1", &plan, Vec::new());
    w.hands_in("D2", &[], Vec::new());
    w.hands_in("P1", &[("plan_ok", Some("yes"))], Vec::new());
    w.hands_in("P2", &[("tree_ok", Some("yes"))], Vec::new());
    let (cell, told) = entered(&w);
    assert_eq!((cell.as_str(), told), ("Q2", vec!["plan".to_string()]));
    w.hands_in("Q2", &[], Vec::new());
    let (building, cell) = w.round();
    assert_eq!(
        cell, "I1",
        "the question of the cell that no longer applies holds nothing"
    );
    let effects = answers(&mut w, "naming", 2);
    hands_in_what_it_has(&mut w, building, &effects);
    let (cell, told) = entered(&w);
    assert_eq!((cell.as_str(), told), ("Q2", vec!["q1_questions".to_string()]));
    w.hands_in("Q2", &[], Vec::new());
    assert_eq!(w.round().1, "I1");
    assert_eq!(runs(&w, "Q1"), 1);
}

/// The engineer's flow without the cells that ask about the plan's choices, the implementation requiring the plan's
/// verdicts itself, as it was before them.
fn before_the_questions() -> Compiled {
    let mut source = engineer_source();
    let with = r#""P2", "Q1", "Q2", "I1""#;
    assert!(
        source.flow.contains(with),
        "the flow's order is not as this test knows it"
    );
    source.flow = source.flow.replace(with, r#""P2", "I1""#);
    for cell in ["Q1", "Q2"] {
        source.cells.remove(cell).expect("the cell is in the flow");
    }
    let build = source.cells.get_mut("I1").expect("the cell is in the flow");
    let watches = "\nwatches = [\n";
    assert_eq!(
        build.matches(watches).count(),
        1,
        "I1's file is not as this test knows it"
    );
    let required = "\nrequires = { plan_ok = \"yes\", tree_ok = \"yes\" }";
    *build = build.replace(watches, &format!("{required}{watches}"));
    compiled(&source)
}

// The flow with the cells that ask is installed while a work's change is being reviewed: a new cell has no record and
// runs when the walk reaches it (design document `changed-flow-walks-the-records`, 1), once, on the plan; no cell the
// work has passed runs again, and the work merges.
#[test]
fn a_work_past_its_plans_reviews_as_the_flow_is_installed_is_asked_about_once_and_runs_no_cell_again() {
    let mut w = W::started_on(before_the_questions());
    w.hands_in("S1", &[("place", None)], Vec::new());
    w.hands_in("R0", &[("tree_entries", None)], Vec::new());
    let plan = [
        ("deep_needed", Some("no")),
        ("plan_owner", None),
        ("plan_agent", None),
        ("acceptance", None),
    ];
    w.hands_in("R1", &plan, Vec::new());
    w.hands_in("R2", &[], Vec::new());
    w.hands_in("P1", &[("plan_ok", Some("yes"))], Vec::new());
    w.hands_in("P2", &[("tree_ok", Some("yes"))], Vec::new());
    w.hands_in("I1", &[("code", None), ("title", None), ("evidence", None)], Vec::new());
    w.on(Event::Paused {
        by: Pauser::Person,
        why: None,
        waits_for: Vec::new(),
        batch: None,
        waits_on_owner: false,
    });
    w.hands_in("T1", &[("review_ok", Some("yes"))], Vec::new());
    w.flow = engineer();
    w.on(Event::Look);
    assert_eq!(w.decision(), Decision::Paused { cell: "Q1".into() });
    w.on(Event::Resumed);
    let (cell, told) = entered(&w);
    assert_eq!((cell.as_str(), told), ("Q1", vec!["plan".to_string()]));
    w.hands_in("Q1", &[], Vec::new());
    w.hands_in(
        "T2",
        &[("test_ok", Some("yes")), ("needs_testing", Some("no"))],
        Vec::new(),
    );
    w.hands_in("T3", &[("design_ok", Some("yes"))], Vec::new());
    w.hands_in("M1", &[("checked", Some("yes"))], Vec::new());
    w.hands_in("M2", &[], Vec::new());
    w.hands_in("M3", &[("merged", None)], Vec::new());
    assert_eq!(w.decision(), Decision::Ended(decide::End::Merged));
    for cell in ["R1", "R2", "P1", "P2", "Q1", "I1", "T1", "T2", "T3", "M1"] {
        assert_eq!(runs(&w, cell), 1, "{cell}");
    }
}
