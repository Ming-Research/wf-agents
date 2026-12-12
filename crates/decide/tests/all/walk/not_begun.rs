//! A work none of whose cells that write what a precondition needs has run has not begun: it waits for the first version
//! of what runs its first cell, which only a person or a source outside the work writes, and no one is asked to rule.

use decide::{Test, TestKind, TestName};

use super::*;

/// A research that the owner's background runs, a review of its plan that writes the verdict, and a build that waits
/// for the verdict to be yes: a block the owner may write too, as a ruling.
fn reviewed() -> World {
    let cells = vec![
        cell("research", &["background"], &["plan"]),
        cell("review", &["plan"], &["verdict"]),
        requiring("approved", cell("build", &["plan"], &["code"])),
    ];
    let approved = Test {
        kind: TestKind::All,
        reads: vec!["verdict".into()],
        is: Some("yes".to_string()),
        answer: None,
    };
    let mut w = World::with_tests(cells, BTreeMap::from([(TestName::from("approved"), approved)]));
    w.written_outside("background", "background");
    w
}

/// What the work waits for before its first cell: the background, which a source outside the work writes.
fn first_background() -> Waited {
    Waited::First {
        block: "background".into(),
        by: vec![Maker::Outside {
            source: "background".to_string(),
        }],
    }
}

#[test]
fn a_work_with_no_background_waits_at_the_cell_it_runs_on_for_its_first_version_and_not_at_the_build_for_a_ruling() {
    let w = reviewed();
    assert_eq!(w.decide(), wait("research", vec![first_background()]));
}

#[test]
fn the_background_written_runs_the_cell_and_the_wait_for_it_is_gone() {
    let mut w = reviewed();
    w.outside_writes("background");
    assert!(matches!(w.decide(), Decision::Run { cell, .. } if cell.as_str() == "research"));
}

#[test]
fn a_verdict_standing_against_the_build_waits_at_the_build_for_the_owner_or_the_review() {
    let mut w = reviewed();
    w.outside_writes("background");
    w.run("research", &[("plan", Matters)]);
    w.run("review", &[("verdict", Value("no"))]);
    assert_eq!(
        w.decide(),
        wait(
            "build",
            vec![precondition("approved", vec![Maker::Owner, by_cell("review")])]
        )
    );
}

#[test]
fn a_cell_that_writes_the_precondition_having_run_the_work_waits_where_it_always_did_though_the_research_has_not() {
    // The review ran on a plan the owner wrote, the research never did: the work has begun.
    let mut w = reviewed();
    w.person_writes("plan");
    w.run("review", &[("verdict", Value("no"))]);
    assert_eq!(
        w.decide(),
        wait(
            "build",
            vec![precondition("approved", vec![Maker::Owner, by_cell("review")])]
        )
    );
}

#[test]
fn a_work_not_let_on_waits_at_the_cell_the_start_runs_and_once_let_on_at_the_cell_the_background_runs() {
    let cells = vec![
        cell("begin", &["start"], &["place"]),
        cell("research", &["background"], &["plan"]),
        cell("review", &["plan"], &["verdict"]),
        requiring("approved", cell("build", &["plan"], &["code"])),
    ];
    let approved = Test {
        kind: TestKind::All,
        reads: vec!["verdict".into()],
        is: Some("yes".to_string()),
        answer: None,
    };
    let mut w = World::with_tests(cells, BTreeMap::from([(TestName::from("approved"), approved)]));
    w.written_outside("start", "start");
    w.written_outside("background", "background");
    let start = Waited::First {
        block: "start".into(),
        by: vec![Maker::Outside {
            source: "start".to_string(),
        }],
    };
    assert_eq!(w.decide(), wait("begin", vec![start]));
    w.outside_writes("start");
    w.run("begin", &[("place", Matters)]);
    assert_eq!(w.decide(), wait("research", vec![first_background()]));
}

// The tests below read the rule of the design document `data-and-context`, 8, and the decision
// conditions-and-preconditions: a work whose precondition's writers never ran waits at the first cell before the held
// one that applies, no run of which has finished and which has no version of any block that runs it, for the first
// version of those of its blocks that a person or a source outside the work writes.

fn first(block: &str) -> Waited {
    Waited::First {
        block: block.into(),
        by: vec![Maker::Outside {
            source: block.to_string(),
        }],
    }
}

fn approved() -> BTreeMap<TestName, Test> {
    BTreeMap::from([(
        TestName::from("approved"),
        Test {
            kind: TestKind::All,
            reads: vec!["verdict".into()],
            is: Some("yes".to_string()),
            answer: None,
        },
    )])
}

#[test]
fn a_first_cell_that_does_not_apply_is_passed_and_the_work_waits_at_the_next_cell_with_no_version() {
    let cells = vec![
        when("deep", "yes", cell("survey", &["survey brief"], &["notes"])),
        cell("research", &["background"], &["plan"]),
        cell("review", &["plan"], &["verdict"]),
        requiring("approved", cell("build", &["plan"], &["code"])),
    ];
    let mut w = World::with_tests(cells, approved());
    w.written_outside("survey brief", "survey brief");
    w.written_outside("background", "background");
    w.person_sets("deep", "no");
    assert_eq!(w.decide(), wait("research", vec![first("background")]));
    // The cell applies: the work stands at it, for what runs it.
    w.person_sets("deep", "yes");
    assert_eq!(w.decide(), wait("survey", vec![first("survey brief")]));
}

#[test]
fn a_cell_before_whose_blocks_only_cells_write_is_passed_for_the_first_cell_a_person_or_a_source_writes_for() {
    let cells = vec![
        cell("prepare", &["late"], &["plan"]),
        cell("research", &["background"], &["notes"]),
        cell("review", &["notes", "plan"], &["verdict"]),
        requiring("approved", cell("build", &["notes"], &["code", "late"])),
    ];
    let mut w = World::with_tests(cells, approved());
    w.written_outside("background", "background");
    assert_eq!(w.decide(), wait("research", vec![first("background")]));
}

#[test]
fn a_cell_waits_only_for_the_first_version_of_those_of_its_blocks_a_person_or_a_source_writes() {
    let cells = vec![
        cell("research", &["background", "plan", "design brief"], &["notes"]),
        cell("review", &["notes"], &["verdict"]),
        requiring("approved", cell("build", &["notes"], &["code"])),
    ];
    let mut w = World::with_tests(cells, approved());
    w.written_outside("background", "background");
    w.written_outside("design brief", "design brief");
    w.written_by_cells("plan");
    assert_eq!(
        w.decide(),
        wait("research", vec![first("background"), first("design brief")])
    );
    // One of them written: the cell has a version of a block that runs it, and so runs for it.
    w.outside_writes("design brief");
    assert!(matches!(w.decide(), Decision::Run { cell, .. } if cell.as_str() == "research"));
}

#[test]
fn a_work_with_a_cell_that_has_run_before_the_held_one_waits_at_the_held_one_for_its_precondition() {
    // The research ran and wrote the plan; the review (which writes the verdict) was passed over as having nothing
    // to run for: no cell before the build lacks every input, so the wait is the precondition's, at the build.
    let cells = vec![
        cell("research", &["background"], &["plan"]),
        when("deep", "yes", cell("review", &["plan"], &["verdict"])),
        requiring("approved", cell("build", &["plan"], &["code"])),
    ];
    let mut w = World::with_tests(cells, approved());
    w.written_outside("background", "background");
    w.outside_writes("background");
    w.person_sets("deep", "no");
    w.run("research", &[("plan", Matters)]);
    assert_eq!(
        w.decide(),
        wait(
            "build",
            vec![precondition("approved", vec![Maker::Owner, by_cell("review")])]
        )
    );
}

#[test]
fn a_work_waiting_at_its_first_cell_is_not_a_wait_for_the_owners_ruling_nor_stalled_nor_idle_by_the_cells() {
    // The work that waits for the background does so for a source outside, never as one that cells alone leave stalled.
    let w = reviewed();
    let Decision::Wait { at, on } = w.decide() else {
        panic!("the work does not wait: {:?}", w.decide())
    };
    assert_eq!(at.as_str(), "research");
    assert!(on.iter().all(|waited| matches!(waited, Waited::First { .. })), "{on:?}");
}

// Each condition of the rule has a test that fails without it: a precondition no cell writes, a cell that ran for what
// runs it no longer, a first version that changes nothing, a run at rest, and a question beside the precondition each
// leave the work where it always stood.

#[test]
fn a_precondition_no_cell_writes_waits_at_its_cell_for_the_owner_though_an_earlier_cell_has_no_input() {
    let cells = vec![
        cell("research", &["background"], &["plan"]),
        requiring("approved", cell("build", &["plan"], &["code"])),
    ];
    let mut w = World::with_tests(cells, approved());
    w.written_outside("background", "background");
    assert_eq!(
        w.decide(),
        wait("build", vec![precondition("approved", vec![Maker::Owner])])
    );
}

#[test]
fn a_cell_that_ran_before_the_flow_changed_what_runs_it_is_no_cell_the_work_waits_for_a_first_version_at() {
    let mut w = reviewed();
    w.outside_writes("background");
    w.run("research", &[("plan", DoesNotMatter)]);
    // The research now runs on a block that has no version yet.
    w.install(vec![
        cell("research", &["brief"], &["plan"]),
        cell("review", &["plan"], &["verdict"]),
        requiring("approved", cell("build", &["plan"], &["code"])),
    ]);
    w.written_outside("brief", "brief");
    assert_eq!(
        w.decide(),
        wait(
            "build",
            vec![precondition("approved", vec![Maker::Owner, by_cell("review")])]
        )
    );
}

#[test]
fn a_cell_whose_only_version_changes_nothing_is_no_cell_the_work_waits_for_a_first_version_at() {
    let mut w = reviewed();
    w.outside_writes_not_mattering("background");
    assert_eq!(
        w.decide(),
        wait(
            "build",
            vec![precondition("approved", vec![Maker::Owner, by_cell("review")])]
        )
    );
}

#[test]
fn a_cell_with_a_run_at_rest_held_by_a_precondition_holds_the_work_there_though_the_cells_that_write_it_have_not_run() {
    let cells = vec![
        cell("research", &["background"], &["notes"]),
        cell("review", &["draft"], &["verdict"]),
        requiring("approved", cell("build", &["plan"], &["code"])),
    ];
    let mut w = World::with_tests(cells, approved());
    w.written_outside("background", "background");
    w.person_sets("verdict", "yes");
    w.person_writes("plan");
    w.start("build");
    w.returns("build");
    w.person_sets("verdict", "no");
    assert_eq!(
        w.decide(),
        wait(
            "build",
            vec![precondition("approved", vec![Maker::Owner, by_cell("review")])]
        )
    );
}

#[test]
fn a_question_the_cell_waits_for_beside_the_precondition_holds_the_work_at_the_cell_for_both() {
    let cells = vec![
        cell("begin", &["start"], &["place"]),
        cell("research", &["background"], &["plan"]),
        cell("review", &["plan"], &["verdict"]),
        requiring("approved", cell("build", &["plan"], &["code"])),
    ];
    let mut w = World::with_tests(cells, approved());
    w.written_outside("start", "start");
    w.written_outside("background", "background");
    w.outside_writes("start");
    w.run("begin", &[("place", Matters)]);
    w.engine_asks("begin", "build", "scope", true);
    let Decision::Wait { at, on } = w.decide() else {
        panic!("the work does not wait: {:?}", w.decide())
    };
    assert_eq!(at.as_str(), "build", "{on:?}");
    assert!(
        on.contains(&Waited::Answer {
            question: "scope".to_string()
        }) && on.iter().any(|waited| matches!(waited, Waited::Precondition { .. })),
        "{on:?}"
    );
}
