//! The named tests, worked out by the walk from the versions it reads: each kind on blocks unwritten, written, several
//! and rewritten; a test of what stands, by the writers' conditions; and the two histories of judges the merge waits
//! on.

use decide::{Outsiders, Test, TestKind, TestName};

use super::*;

/// A test of this kind, reading these blocks, for this value.
fn test(kind: TestKind, reads: &[&str], is: &str) -> Test {
    Test {
        kind,
        reads: reads.iter().map(|b| (*b).into()).collect(),
        is: Some(is.to_string()),
        answer: None,
    }
}

fn tests(named: &[(&str, Test)]) -> BTreeMap<TestName, Test> {
    named.iter().map(|(n, t)| (TestName::from(*n), t.clone())).collect()
}

/// Whether the test `t`, of this kind over `a` and `b` for yes, holds once people wrote these values in this order:
/// the cell it holds back runs, or the work waits before it for the owner.
fn holds(kind: TestKind, writes: &[(&str, &str)]) -> bool {
    let cells = vec![requiring("t", cell("c", &["brief"], &[])), Cell::new("merge")];
    let mut w = World::with_tests(cells, tests(&[("t", test(kind, &["a", "b"], "yes"))]));
    w.person_writes("brief");
    for (block, value) in writes {
        w.person_sets(block, value);
    }
    match w.decide() {
        Decision::Run { cell, .. } if cell.as_str() == "c" => true,
        d if d == wait("c", vec![precondition("t", vec![Maker::Owner])]) => false,
        other => panic!("the walk decides {other:?}"),
    }
}

#[test]
fn a_test_that_every_block_has_the_value_holds_only_when_each_has_it_now() {
    let all = |writes: &[(&str, &str)]| holds(TestKind::All, writes);
    assert!(!all(&[]));
    assert!(!all(&[("a", "yes")]));
    assert!(all(&[("a", "yes"), ("b", "yes")]));
    assert!(!all(&[("a", "yes"), ("b", "no")]));
    assert!(!all(&[("a", "yes"), ("b", "yes"), ("a", "no")]));
    assert!(all(&[("a", "no"), ("b", "yes"), ("a", "yes")]));
}

#[test]
fn a_test_that_one_block_has_the_value_holds_while_any_has_it_now() {
    let any = |writes: &[(&str, &str)]| holds(TestKind::Any, writes);
    assert!(!any(&[]));
    assert!(any(&[("a", "yes")]));
    assert!(any(&[("b", "yes")]));
    assert!(!any(&[("a", "no"), ("b", "no")]));
    assert!(any(&[("a", "no"), ("b", "yes")]));
    assert!(!any(&[("a", "yes"), ("a", "no")]));
}

#[test]
fn a_test_that_no_block_has_the_value_holds_while_none_has_it_now_an_unwritten_one_having_none() {
    let none = |writes: &[(&str, &str)]| holds(TestKind::None, writes);
    assert!(none(&[]));
    assert!(!none(&[("a", "yes")]));
    assert!(none(&[("a", "no"), ("b", "no")]));
    assert!(!none(&[("a", "no"), ("b", "yes")]));
    assert!(none(&[("a", "yes"), ("a", "no")]));
}

#[test]
fn a_test_of_what_stands_holds_as_one_that_no_block_has_the_value_where_people_wrote_every_block() {
    let standing = |writes: &[(&str, &str)]| holds(TestKind::NoneStanding, writes);
    assert!(standing(&[]));
    assert!(!standing(&[("a", "yes")]));
    assert!(standing(&[("a", "no"), ("b", "no")]));
    assert!(!standing(&[("a", "no"), ("b", "yes")]));
    assert!(standing(&[("a", "yes"), ("a", "no")]));
}

/// A planner writing a plan and its edits of the tree from a brief; a reviewer of the edits, run while they hold
/// anything, by a test of content; and the merge, run by the plan.
fn edited() -> World {
    let cells = vec![
        cell("planner", &["brief"], &["plan", "edits"]),
        on_test("edits_held", cell("reviewer", &["plan", "edits"], &["review"])),
        cell("merge", &["plan"], &[]),
    ];
    let content = Test {
        kind: TestKind::AnyContent,
        reads: vec!["edits".into()],
        is: None,
        answer: None,
    };
    World::with_tests(cells, tests(&[("edits_held", content)]))
}

/// The cell the walk runs next.
fn next(w: &World) -> String {
    reasons(&w.decide()).0
}

#[test]
fn a_test_of_content_holds_while_a_block_it_reads_holds_anything_one_never_written_holding_nothing() {
    // No edits written: the reviewer is skipped, and the merge runs for the plan.
    let mut w = edited();
    w.person_writes("brief");
    w.run("planner", &[("plan", Matters)]);
    assert_eq!(next(&w), "merge");
    // Edits that hold something run the reviewer.
    let mut w = edited();
    w.person_writes("brief");
    w.run("planner", &[("plan", Matters), ("edits", Matters)]);
    assert_eq!(next(&w), "reviewer");
    w.run("reviewer", &[("review", Matters)]);
    assert_eq!(next(&w), "merge");
    // Written again holding nothing, they run it no more, though the plan is new to it.
    w.person_writes("brief");
    w.run("planner", &[("plan", Matters), ("edits", Nothing)]);
    assert_eq!(next(&w), "merge");
    // And holding something again, they do.
    w.person_writes("brief");
    w.run("planner", &[("plan", Matters), ("edits", Matters)]);
    assert_eq!(next(&w), "reviewer");
}

/// A test of all the content: it holds only where every block it reads holds anything, so that one never written, or
/// written holding nothing, keeps it from holding whatever the others hold.
#[test]
fn a_test_of_all_content_holds_only_while_every_block_it_reads_holds_anything() {
    // A planner writing a plan and two kinds of notes from a brief; a reviewer, run only where both kinds hold anything;
    // and the merge, run by the plan.
    let annotated = || {
        let cells = vec![
            cell("planner", &["brief"], &["plan", "edits", "notes"]),
            on_test("both_held", cell("reviewer", &["plan", "edits", "notes"], &["review"])),
            cell("merge", &["plan"], &[]),
        ];
        let both = Test {
            kind: TestKind::AllContent,
            reads: vec!["edits".into(), "notes".into()],
            is: None,
            answer: None,
        };
        World::with_tests(cells, tests(&[("both_held", both)]))
    };
    let after = |writes: &[(&str, support::Says)]| {
        let mut w = annotated();
        w.person_writes("brief");
        w.run("planner", writes);
        next(&w)
    };
    // Neither written, or only one, or the other: the reviewer is skipped, and the merge runs for the plan.
    assert_eq!(after(&[("plan", Matters)]), "merge");
    assert_eq!(after(&[("plan", Matters), ("edits", Matters)]), "merge");
    assert_eq!(after(&[("plan", Matters), ("notes", Matters)]), "merge");
    // Both written, but one holding nothing: still skipped.
    assert_eq!(
        after(&[("plan", Matters), ("edits", Matters), ("notes", Nothing)]),
        "merge"
    );
    // Both holding something run it.
    assert_eq!(
        after(&[("plan", Matters), ("edits", Matters), ("notes", Matters)]),
        "reviewer"
    );
}

/// An asker writing whether a judge runs, from a brief; the judge, run only when asked to, writing a verdict; and the
/// merge, which waits while the verdict stands at no. The judge's condition is on the asker's choice, or a named test
/// of it where `by_test`.
fn judged(by_test: bool) -> World {
    let judge = cell("judge", &["code"], &["verdict"]);
    let judge = if by_test {
        on_test("asked", judge)
    } else {
        when("ask", "yes", judge)
    };
    let cells = vec![
        cell("asker", &["brief"], &["ask", "code"]),
        judge,
        requiring("unrefused", cell("merge", &["code"], &[])),
    ];
    let named = tests(&[
        ("asked", test(TestKind::Any, &["ask"], "yes")),
        ("unrefused", test(TestKind::NoneStanding, &["verdict"], "no")),
    ]);
    World::with_tests(cells, named)
}

/// The merge runs for the code, of this version, that is new to it.
fn merging(code: Seq) -> Decision {
    runs("merge", first(&["code"]), &[("code", Some(code))])
}

fn refused() -> Decision {
    wait(
        "merge",
        vec![precondition("unrefused", vec![Maker::Owner, by_cell("judge")])],
    )
}

#[test]
fn a_judges_no_holds_the_merge_while_the_judge_is_not_skipped_and_nothing_once_it_is() {
    for by_test in [false, true] {
        let mut w = judged(by_test);
        w.person_writes("brief");
        let code = w.run("asker", &[("ask", Value("yes")), ("code", Matters)]);
        w.run("judge", &[("verdict", Value("no"))]);
        assert_eq!(w.decide(), refused(), "by test: {by_test}");
        // The asker, run again for a new brief, no longer asks for the judge: its no stands no more.
        w.person_writes("brief");
        w.run("asker", &[("ask", Value("no"))]);
        assert_eq!(w.decide(), merging(code), "by test: {by_test}");
    }
}

#[test]
fn a_judge_that_applies_again_with_nothing_new_to_judge_has_its_old_no_stand_again() {
    let mut w = judged(false);
    w.person_writes("brief");
    w.run("asker", &[("ask", Value("yes")), ("code", Matters)]);
    w.run("judge", &[("verdict", Value("no"))]);
    w.person_writes("brief");
    w.run("asker", &[("ask", Value("no"))]);
    w.person_writes("brief");
    w.run("asker", &[("ask", Value("yes"))]);
    // The judge's record knows the code as it is: it runs not, and its no stands again.
    assert_eq!(w.decide(), refused());
}

#[test]
fn what_a_person_wrote_stands_whatever_the_cell() {
    let mut w = judged(false);
    w.person_writes("brief");
    let code = w.run("asker", &[("ask", Value("no")), ("code", Matters)]);
    // The judge is skipped, and the owner's no stands.
    w.person_sets("verdict", "no");
    assert_eq!(w.decide(), refused());
    w.person_sets("verdict", "yes");
    assert_eq!(w.decide(), merging(code));
    // Over a judge's no, the owner's yes lets the work go on while the judge runs.
    let mut w = judged(false);
    w.person_writes("brief");
    let code = w.run("asker", &[("ask", Value("yes")), ("code", Matters)]);
    w.run("judge", &[("verdict", Value("no"))]);
    w.person_sets("verdict", "yes");
    assert_eq!(w.decide(), merging(code));
}

#[test]
fn a_cell_that_names_a_test_the_flow_does_not_have_is_refused() {
    let cells = vec![requiring("nobody", cell("a", &[], &[])), Cell::new("merge")];
    assert_eq!(
        Flow::new(cells, BTreeMap::new(), BTreeMap::new()),
        Err(FlowFault::NoSuchTest("a".into(), "nobody".into()))
    );
    let cells = vec![on_test("nobody", cell("a", &[], &[])), Cell::new("merge")];
    assert_eq!(
        Flow::new(cells, BTreeMap::new(), BTreeMap::new()),
        Err(FlowFault::NoSuchTest("a".into(), "nobody".into()))
    );
}

#[test]
fn a_test_on_a_block_that_nothing_writes_is_refused_and_one_that_a_cell_people_or_the_outside_writes_is_not() {
    let named = || tests(&[("t", test(TestKind::All, &["x"], "yes"))]);
    let refused = Err(FlowFault::Unwritten("t".into(), "x".into()));
    let gated = vec![requiring("t", cell("a", &[], &[])), Cell::new("merge")];
    assert_eq!(Flow::new(gated.clone(), named(), BTreeMap::new()), refused);
    let conditioned = vec![on_test("t", cell("a", &[], &[])), Cell::new("merge")];
    assert_eq!(Flow::new(conditioned, named(), BTreeMap::new()), refused);
    let written = vec![
        cell("w", &[], &["x"]),
        requiring("t", cell("a", &[], &[])),
        Cell::new("merge"),
    ];
    assert!(Flow::new(written, named(), BTreeMap::new()).is_ok());
    let people = Outsiders {
        people: true,
        ..Outsiders::default()
    };
    let outside = Outsiders {
        outside: Some("source".to_string()),
        ..Outsiders::default()
    };
    for outsiders in [people, outside] {
        let declared = BTreeMap::from([("x".into(), outsiders)]);
        assert!(Flow::new(gated.clone(), named(), declared).is_ok());
    }
    // A block declared with no writer besides the cells, and no cell that writes it, is written by nothing.
    let declared = BTreeMap::from([("x".into(), Outsiders::default())]);
    assert_eq!(Flow::new(gated, named(), declared), refused);
}

/// A writer, a judge that decides whether a second judge runs, and the second; the merge waits while either
/// judge's verdict stands at no. Each judge reads what the writer wrote and its answer, and writes opinions for it.
fn two_judges() -> World {
    let cells = vec![
        cell("write", &["brief", "opinions"], &["code", "answer"]),
        cell("judge", &["code", "answer"], &["verdict", "deeper", "opinions"]),
        when(
            "deeper",
            "yes",
            cell("deep", &["code", "answer"], &["deep_verdict", "opinions"]),
        ),
        requiring("approved", cell("merge", &["code"], &[])),
    ];
    let named = tests(&[(
        "approved",
        test(TestKind::NoneStanding, &["verdict", "deep_verdict"], "no"),
    )]);
    World::with_tests(cells, named)
}

#[test]
fn the_second_judges_no_holds_nothing_once_the_first_finds_it_no_longer_needed() {
    let mut w = two_judges();
    w.person_writes("brief");
    w.run("write", &[("code", Matters)]);
    w.run("judge", &[("verdict", Value("yes")), ("deeper", Value("yes"))]);
    w.run("deep", &[("deep_verdict", Value("no")), ("opinions", Matters)]);
    // The writer fixes what the second judge found; the first judge looks again and needs the second no more.
    let code = w.run("write", &[("code", Matters), ("answer", Matters)]);
    w.run("judge", &[("verdict", Value("yes")), ("deeper", Value("no"))]);
    // The second judge is skipped, its no stands no more, and the work reaches the merge without the owner.
    assert_eq!(w.decide(), merging(code));
}

#[test]
fn a_judge_that_still_says_no_with_nothing_new_to_say_holds_the_merge_for_the_owner() {
    let mut w = two_judges();
    w.person_writes("brief");
    let code = w.run("write", &[("code", Matters)]);
    w.run(
        "judge",
        &[("verdict", Value("no")), ("deeper", Value("no")), ("opinions", Matters)],
    );
    // The writer answers without changing what was judged; the judge looks again and still says no, and has nothing
    // new to say: the writer has nothing to run for.
    w.run("write", &[("answer", Matters)]);
    w.run("judge", &[("verdict", Value("no"))]);
    // Only the first judge's verdict holds the merge: the second never wrote one.
    let approved = wait(
        "merge",
        vec![precondition("approved", vec![Maker::Owner, by_cell("judge")])],
    );
    assert_eq!(w.decide(), approved);
    // The owner writes the judge's verdict as yes, and the work goes on.
    w.person_sets("verdict", "yes");
    assert_eq!(w.decide(), merging(code));
}

/// Whether a test of this kind over `ask` for yes holds before the cell that waits on it, once the cell that wrote
/// `ask` as yes is skipped: an asker chooses whether a writer runs, the writer writes `ask`, and the asker, run again
/// for a new brief, then chooses that it does not.
fn after_the_writer_is_skipped(kind: TestKind) -> bool {
    let cells = vec![
        cell("asker", &["brief"], &["more"]),
        when("more", "yes", cell("writer", &["brief"], &["ask"])),
        requiring("t", cell("c", &["brief"], &[])),
        Cell::new("merge"),
    ];
    let mut w = World::with_tests(cells, tests(&[("t", test(kind, &["ask"], "yes"))]));
    w.person_writes("brief");
    w.run("asker", &[("more", Value("yes"))]);
    w.run("writer", &[("ask", Value("yes"))]);
    w.person_writes("brief");
    w.run("asker", &[("more", Value("no"))]);
    match w.decide() {
        Decision::Run { cell, .. } if cell.as_str() == "c" => true,
        d if d == wait("c", vec![precondition("t", vec![Maker::Owner, by_cell("writer")])]) => false,
        other => panic!("the walk decides {other:?}"),
    }
}

#[test]
fn for_every_kind_but_what_stands_what_a_cell_skipped_now_wrote_still_counts() {
    assert!(after_the_writer_is_skipped(TestKind::All));
    assert!(after_the_writer_is_skipped(TestKind::Any));
    assert!(!after_the_writer_is_skipped(TestKind::None));
    // Only a test of what stands leaves out the skipped writer's yes.
    assert!(after_the_writer_is_skipped(TestKind::NoneStanding));
}

/// A cell that decides which of two cells is in charge of the research, its condition a test of the choice it alone
/// writes (design document `data-and-context`, 44): it applies while the choice is not yes, unwritten counting as
/// not yes; the deep research applies once it is.
fn in_charge() -> World {
    let cells = vec![
        on_test("in_charge", cell("research", &["brief"], &["deep", "plan"])),
        when("deep", "yes", cell("deep_research", &["brief"], &["plan"])),
        cell("merge", &["plan"], &[]),
    ];
    World::with_tests(cells, tests(&[("in_charge", test(TestKind::None, &["deep"], "yes"))]))
}

/// The cell the walk runs next.
fn running(w: &World) -> String {
    match w.decide() {
        Decision::Run { cell, .. } => cell.to_string(),
        other => panic!("the walk decides {other:?}"),
    }
}

#[test]
fn a_cell_whose_condition_reads_its_own_choice_runs_until_it_hands_the_work_to_another() {
    let mut w = in_charge();
    w.person_writes("brief");
    assert_eq!(running(&w), "research");
    w.run("research", &[("deep", Value("no")), ("plan", Matters)]);
    assert_eq!(running(&w), "merge");

    let mut w = in_charge();
    w.person_writes("brief");
    w.run("research", &[("deep", Value("yes"))]);
    assert_eq!(running(&w), "deep_research");
    w.run("deep_research", &[("plan", Matters)]);
    assert_eq!(running(&w), "merge");
    // A new brief runs the deep research, which is in charge now; the cell that handed it over no longer applies.
    w.person_writes("brief");
    assert_eq!(running(&w), "deep_research");
}
