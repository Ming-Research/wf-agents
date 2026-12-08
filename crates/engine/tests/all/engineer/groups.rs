//! Cells of the engineer's flow that watch a group: the plan's second look (`R2`, watching `plan`) and the review
//! (`T1`, watching `change`). The agent is told the group ran its round and names it as dealt with, by its name; the
//! return is taken, the versions of the group's blocks that ran the round are consumed, and the cell does not run again
//! for them. And of every cell of the flow, each datum or group it watches named as dealt with is taken by the run's
//! check for any block of it that ran the round, and consumes that block. The implementation reads the plan's
//! conditions through the group but does not write them: its return that does is sent back, while the cells on the line
//! of the plan's writer write them.

use std::collections::BTreeMap;

use decide::run::{Log, Requires, Return, ReturnRules, Round, Step, Told, Unmet, next};
use decide::{BlockId, Decision, End, RunId};
use engine::{Effect, Given};

use super::engineer;
use super::single::W;

/// The runs of the cell that started, in order.
fn runs(w: &W, cell: &str) -> Vec<RunId> {
    (w.work.records.started.iter())
        .filter(|s| s.cell.as_str() == cell)
        .map(|s| s.run)
        .collect()
}

/// What the run, which finished, dealt with.
fn dealt_with(w: &W, run: RunId) -> Option<Vec<BlockId>> {
    (w.work.records.finished.iter())
        .find(|f| f.run == run)
        .unwrap_or_else(|| panic!("the run did not finish: {:?}", w.decision()))
        .dealt_with
        .clone()
}

/// Whether what the engine gave to be done sends a return of the run back.
fn sent_back(effects: &[Effect], run: RunId) -> bool {
    (effects.iter()).any(|e| matches!(e, Effect::Round { run: r, given: Given::SentBack(_), .. } if *r == run))
}

fn blocks(names: &[&str]) -> Option<Vec<BlockId>> {
    Some(names.iter().map(|&b| b.into()).collect())
}

/// The work from its start to the research's plan: no deeper look and no change of the tree.
fn planned() -> W {
    let mut w = W::started();
    w.hands_in("S1", &[("place", None)], Vec::new());
    w.hands_in("R0", &[("tree_entries", None)], Vec::new());
    w.hands_in(
        "R1",
        &[
            ("deep_needed", Some("no")),
            ("plan_owner", None),
            ("plan_agent", None),
            ("acceptance", None),
        ],
        Vec::new(),
    );
    w
}

/// From the reviews' yes, the check passes and the work merges.
fn merges(w: &mut W) {
    w.hands_in("M1", &[("checked", Some("yes"))], Vec::new());
    w.hands_in("M2", &[], Vec::new());
    w.hands_in("M3", &[("merged", None)], Vec::new());
    assert_eq!(w.decision(), Decision::Ended(End::Merged));
}

#[test]
fn the_plan_s_second_look_run_by_the_plan_s_group_deals_with_it_by_its_name_once() {
    let mut w = planned();
    let (run, cell) = w.round();
    assert_eq!(cell, "R2");
    assert_eq!(w.told(run, "R2"), ["plan"]);
    let effects = w.returns("R2", &["plan"], &[]);
    assert!(!sent_back(&effects, run), "the return is sent back: {effects:?}");
    // Each block of the plan the research wrote ran the round, and is dealt with.
    assert_eq!(dealt_with(&w, run), blocks(&["plan_owner", "plan_agent", "acceptance"]));
    // The plan's reviews run next, then the owner is asked of its choices and it is built, and the second look never
    // runs again.
    assert_eq!(w.round().1, "P1");
    w.hands_in("P1", &[("plan_ok", Some("yes"))], Vec::new());
    w.hands_in("P2", &[("tree_ok", Some("yes"))], Vec::new());
    w.hands_in("Q1", &[], Vec::new());
    w.hands_in("I1", &[("code", None), ("title", None), ("evidence", None)], Vec::new());
    w.reviews_pass();
    merges(&mut w);
    assert_eq!(runs(&w, "R2"), [run]);
}

#[test]
fn the_review_run_by_the_change_s_group_deals_with_it_by_its_name_once() {
    let mut w = planned();
    w.hands_in("R2", &[], Vec::new());
    w.hands_in("P1", &[("plan_ok", Some("yes"))], Vec::new());
    w.hands_in("P2", &[("tree_ok", Some("yes"))], Vec::new());
    w.hands_in("Q1", &[], Vec::new());
    w.hands_in("I1", &[("code", None), ("title", None), ("evidence", None)], Vec::new());
    let (run, cell) = w.round();
    assert_eq!(cell, "T1");
    assert_eq!(w.told(run, "T1"), ["change"]);
    let effects = w.returns("T1", &["change"], &[("review_ok", Some("yes"))]);
    assert!(!sent_back(&effects, run), "the return is sent back: {effects:?}");
    // Each block of the change the implementation wrote ran the round, and is dealt with.
    assert_eq!(dealt_with(&w, run), blocks(&["code", "title", "evidence"]));
    // The other reviews of the change run next, then the check and the merge; the review never again.
    w.hands_in(
        "T2",
        &[("test_ok", Some("yes")), ("needs_testing", Some("no"))],
        Vec::new(),
    );
    w.hands_in("T3", &[("design_ok", Some("yes"))], Vec::new());
    assert_eq!(w.round().1, "M1");
    merges(&mut w);
    assert_eq!(runs(&w, "T1"), [run]);
}

#[test]
fn each_datum_or_group_a_cell_watches_named_as_dealt_with_is_taken_for_any_block_of_it_that_ran_the_round() {
    let flow = engineer();
    let choices = BTreeMap::new();
    for (spec, cell) in flow.cells.iter().zip(flow.flow.cells()) {
        for watched in &spec.watches {
            let (named, none) = spec.dealt_with(std::slice::from_ref(&watched.name));
            assert!(none.is_empty(), "{} {}", spec.id, watched.name);
            for block in &watched.blocks {
                let told = Told {
                    ran_by: vec![block.clone()],
                    ..Told::default()
                };
                // Its agent is told it ran the round.
                assert!(
                    spec.ran(&told.ran_by).any(|t| t.name == watched.name),
                    "{} is not told {} ran a round {block} ran",
                    spec.id,
                    watched.name
                );
                // This test's returns write no choice and must write nothing, which a value that stands with nothing
                // but some blocks, or an answer to the owner alone, would bear on.
                let rules = ReturnRules {
                    verdicts: cell.verdicts.clone(),
                    ..ReturnRules::default()
                };
                let requires = Requires {
                    outputs: &cell.outputs,
                    groups: &cell.groups,
                    rules: &rules,
                    choices: &choices,
                    returns: 3,
                    told: &told,
                    // What answers an act is another rule's, and this test's returns write nothing but a maker's
                    // answer.
                    answered_by: &BTreeMap::new(),
                    dialogues: &cell.dialogues,
                    judges: &cell.judges,
                    questions: None,
                    words: None,
                    stuck: None,
                    asked: None,
                };
                // A maker woken by a point in its dialogue answers it there (design document `data-and-context`, 41).
                let writes: Vec<decide::Write> = (cell.dialogues.contains_key(block))
                    .then(|| decide::Write {
                        block: block.clone(),
                        meaning_unchanged: false,
                        value: None,
                        empty: false,
                    })
                    .into_iter()
                    .collect();
                let log = Log {
                    rounds: vec![Round {
                        returned: Some(Return::Came {
                            dealt_with: named.clone(),
                            writes: writes.clone(),
                            calls: 0,
                            found: Vec::new(),
                            waits: false,
                            questions: Vec::new(),
                            read: Vec::new(),
                            seen: Vec::new(),
                            protected: Default::default(),
                        }),
                        sent_back: Vec::new(),
                    }],
                    ..Log::default()
                };
                let finish = Step::Finish {
                    dealt_with: vec![block.clone()],
                    writes,
                };
                assert_eq!(
                    next(&log, requires, decide::run::Hold::Nothing),
                    finish,
                    "{} naming {} where {block} ran it",
                    spec.id,
                    watched.name
                );
            }
        }
    }
}

/// The unmet needs that sent a return of the run back, where one was.
fn unmet_of(effects: &[Effect], run: RunId) -> Option<Vec<Unmet>> {
    effects.iter().find_map(|e| match e {
        Effect::Round {
            run: r,
            given: Given::SentBack(unmet),
            ..
        } if *r == run => Some(unmet.clone()),
        _ => None,
    })
}

#[test]
fn a_return_of_the_implementation_that_writes_the_acceptance_is_sent_back() {
    let mut w = planned();
    w.hands_in("R2", &[], Vec::new());
    w.hands_in("P1", &[("plan_ok", Some("yes"))], Vec::new());
    w.hands_in("P2", &[("tree_ok", Some("yes"))], Vec::new());
    w.hands_in("Q1", &[], Vec::new());
    let (run, cell) = w.round();
    assert_eq!(cell, "I1");
    let told = w.told(run, "I1");
    let told: Vec<&str> = told.iter().map(String::as_str).collect();
    let effects = w.returns(
        "I1",
        &told,
        &[
            ("code", None),
            ("title", None),
            ("evidence", None),
            ("acceptance", None),
        ],
    );
    let unmet = unmet_of(&effects, run).expect("the return is sent back");
    assert!(
        unmet.contains(&Unmet::NotAnOutput {
            block: "acceptance".into()
        }),
        "{unmet:?}"
    );
    // The same return without the acceptance is taken.
    let effects = w.returns("I1", &told, &[("code", None), ("title", None), ("evidence", None)]);
    assert_eq!(unmet_of(&effects, run), None, "{effects:?}");
}

#[test]
fn a_return_of_the_research_that_writes_the_acceptance_is_not_sent_back() {
    let mut w = W::started();
    w.hands_in("S1", &[("place", None)], Vec::new());
    w.hands_in("R0", &[("tree_entries", None)], Vec::new());
    let (run, cell) = w.round();
    assert_eq!(cell, "R1");
    let told = w.told(run, "R1");
    let told: Vec<&str> = told.iter().map(String::as_str).collect();
    let writes = [
        ("deep_needed", Some("no")),
        ("plan_owner", None),
        ("plan_agent", None),
        ("acceptance", None),
    ];
    let effects = w.returns("R1", &told, &writes);
    assert_eq!(unmet_of(&effects, run), None, "{effects:?}");
}
