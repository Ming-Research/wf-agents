//! A work that can go on by itself no further: it waits only for what cells write, and none of them will run. The walk
//! says where it stands, what it waits for, and why each cell that writes it does not run.

use decide::{Test, TestKind, TestName};

use super::*;

/// A cell that waits, by the named test of this name, until this block is yes; and the test.
fn waiting_for(test: &str, block: &str, c: Cell) -> (Cell, (TestName, Test)) {
    let named = Test {
        kind: TestKind::All,
        reads: vec![block.into()],
        is: Some("yes".to_string()),
        answer: None,
    };
    (requiring(test, c), (test.into(), named))
}

/// The research, which says whether a deeper look is needed and writes the plan; the implementation of the plan where
/// it is not; the check of the code, which alone writes whether it passed; and the merge, which waits for that.
fn research_to_merge() -> World {
    let (merge, named) = waiting_for("checked", "checked", cell("merge", &["checked"], &[]));
    let cells = vec![
        cell("research", &["background"], &["deep", "plan"]),
        when("deep", "no", cell("implement", &["plan"], &["code"])),
        cell("check", &["code"], &["checked"]),
        merge,
    ];
    let mut w = World::with_tests(cells, BTreeMap::from([named]));
    w.written_by_cells("checked");
    w.person_writes("background");
    w
}

#[test]
fn a_research_that_hands_in_its_choice_alone_stalls_the_work_at_the_merge_for_want_of_the_check() {
    let mut w = research_to_merge();
    w.run("research", &[("deep", Value("no"))]);
    // No plan: the implementation has nothing new, so neither has the check, and only the check makes the merge's
    // precondition hold.
    assert_eq!(
        w.decide(),
        stalled("merge", &["checked"], &[("check", Unrun::NothingNew)])
    );
    // The owner writes what runs the research again, and the work goes on.
    w.person_writes("background");
    assert!(matches!(w.decide(), Decision::Run { cell, .. } if cell.as_str() == "research"));
}

#[test]
fn an_implementation_that_hands_in_nothing_stalls_the_work_at_the_merge() {
    let mut w = research_to_merge();
    w.run("research", &[("deep", Value("no")), ("plan", Matters)]);
    w.run("implement", &[]);
    assert_eq!(
        w.decide(),
        stalled("merge", &["checked"], &[("check", Unrun::NothingNew)])
    );
}

/// The research to the merge, the check run by main as well, which a source outside the work writes.
fn checked_on_main() -> World {
    let (merge, named) = waiting_for("checked", "checked", cell("merge", &["checked"], &[]));
    let cells = vec![
        cell("research", &["background"], &["deep", "plan"]),
        when("deep", "no", cell("implement", &["plan"], &["code"])),
        cell("check", &["code", "main"], &["checked"]),
        merge,
    ];
    let mut w = World::with_tests(cells, BTreeMap::from([named]));
    w.written_by_cells("checked");
    w.person_writes("background");
    w.written_outside("main", "main");
    w
}

// A check whose run says that what it wrote waits for main, as one where what fails also fails on main, holds the
// work for main, not for the owner: the work waits for that source, with the run and what it wrote, until main has a
// new version, which runs the check again. Run so, a check that says nothing of it stalls the work as before.
#[test]
fn a_check_that_waits_for_main_has_the_work_wait_for_main_until_main_moves() {
    let mut w = checked_on_main();
    w.outside_writes("main");
    w.run("research", &[("deep", Value("no")), ("plan", Matters)]);
    w.run("implement", &[("code", Matters)]);
    let at = w.run_waiting_for("check", &[("checked", Value("no"))], "main");
    let run = (w.records.finished.iter())
        .find(|f| f.at == at)
        .expect("the check finished")
        .run;
    assert_eq!(
        w.decide(),
        wait(
            "merge",
            vec![Waited::Outside {
                source: "main".to_string(),
                run,
                block: "checked".into(),
            }]
        )
    );
    w.outside_writes("main");
    assert!(matches!(w.decide(), Decision::Run { cell, .. } if cell.as_str() == "check"));

    let mut w = checked_on_main();
    w.outside_writes("main");
    w.run("research", &[("deep", Value("no")), ("plan", Matters)]);
    w.run("implement", &[("code", Matters)]);
    w.run("check", &[("checked", Value("no"))]);
    assert_eq!(
        w.decide(),
        stalled("merge", &["checked"], &[("check", Unrun::NothingNew)])
    );
}

// A cell after where the work stands says that what it wrote waits for main: the work waits for main there, though that
// cell is held behind the cell the work stands at, and once main moves it is that held cell the work stalls on, not a
// wait with nothing to end it.
#[test]
fn a_wait_for_main_ends_once_main_moves_though_the_cell_that_waited_for_it_is_held() {
    let (gated, named) = waiting_for("ok", "ok", when("go", "yes", cell("gated", &["brief"], &["done"])));
    let cells = vec![gated, cell("later", &["main"], &["ok"]), cell("merge", &["done"], &[])];
    let mut w = World::with_tests(cells, BTreeMap::from([named]));
    w.written_by_cells("ok");
    w.written_outside("main", "main");
    w.person_writes("brief");
    w.outside_writes("main");
    // The gated cell does not apply yet: the later cell runs on main, and says that what it wrote waits for main.
    let at = w.run_waiting_for("later", &[("ok", Value("no"))], "main");
    let run = (w.records.finished.iter())
        .find(|f| f.at == at)
        .expect("the later cell finished")
        .run;
    w.person_sets("go", "yes");
    let outside = Waited::Outside {
        source: "main".to_string(),
        run,
        block: "ok".into(),
    };
    assert_eq!(w.decide(), wait("gated", vec![outside]));
    w.outside_writes("main");
    assert_eq!(w.decide(), stalled("gated", &["ok"], &[("later", Unrun::Held)]));
}

#[test]
fn a_cell_that_writes_what_the_work_waits_for_and_is_skipped_says_which_key_of_its_condition_does_not_hold() {
    let (merge, named) = waiting_for("ok", "ok", cell("merge", &["ok"], &[]));
    let cells = vec![
        cell("ask", &["topic"], &["more"]),
        when("more", "yes", cell("judge", &["topic"], &["ok"])),
        merge,
    ];
    let mut w = World::with_tests(cells, BTreeMap::from([named]));
    w.written_by_cells("ok");
    w.person_writes("topic");
    w.run("ask", &[("more", Value("no"))]);
    let skipped = Unrun::Skipped {
        on: vec![Condition::Is {
            block: "more".into(),
            value: "yes".into(),
        }],
    };
    assert_eq!(w.decide(), stalled("merge", &["ok"], &[("judge", skipped)]));
}

#[test]
fn a_cell_after_where_the_work_stands_that_writes_what_it_waits_for_is_held_there() {
    let (gated, named) = waiting_for("ok", "ok", cell("gated", &["ok"], &["done"]));
    let cells = vec![
        cell("first", &["brief"], &["ok"]),
        gated,
        cell("later", &["done"], &["ok"]),
        cell("merge", &["done"], &[]),
    ];
    let mut w = World::with_tests(cells, BTreeMap::from([named]));
    w.written_by_cells("ok");
    w.person_writes("brief");
    w.run("first", &[("ok", Value("no"))]);
    assert_eq!(
        w.decide(),
        stalled(
            "gated",
            &["ok"],
            &[("first", Unrun::NothingNew), ("later", Unrun::Held)]
        )
    );
}

#[test]
fn a_wait_on_what_only_a_cell_writes_beside_a_call_for_a_person_is_no_stall_until_the_call_has_its_result() {
    let (gated, named) = waiting_for("ok", "ok", cell("gated", &["ok"], &[]));
    let mut w = World::with_tests(vec![cell("first", &["brief"], &["ok"]), gated], BTreeMap::from([named]));
    w.written_by_cells("ok");
    w.person_writes("brief");
    w.run("first", &[("ok", Value("yes"))]);
    // The gated cell starts while its precondition holds, and its run rests at a question for the owner; then the
    // first cell runs again and says no.
    w.start("gated");
    let call = w.calls("gated", Some(Who::Owner));
    w.person_writes("brief");
    w.run("first", &[("ok", Value("no"))]);
    // The owner's answer may come: the work waits for it, and for the first cell beside it.
    assert_eq!(
        w.decide(),
        wait(
            "gated",
            vec![
                Waited::Halt {
                    halt: call,
                    on: Some(Who::Owner)
                },
                precondition("ok", vec![by_cell("first")])
            ]
        )
    );
    // Answered, the work waits only for the first cell, which has nothing new.
    w.done(call);
    assert_eq!(w.decide(), stalled("gated", &["ok"], &[("first", Unrun::NothingNew)]));
}

#[test]
fn a_stalled_work_is_stalled_whether_or_not_it_is_paused() {
    let mut w = research_to_merge();
    w.run("research", &[("deep", Value("no"))]);
    let stalled = w.decide();
    assert!(matches!(stalled, Decision::Stalled { .. }), "{stalled:?}");
    w.engine_pauses("it can go on by itself no further");
    assert_eq!(w.decide(), stalled);
}

/// The work at its last cell, which only a new version of `words` would run: the first cell has run, and `words` has no
/// version.
fn at_the_last_cell_for_words() -> World {
    let mut w = World::new(vec![cell("first", &["brief"], &["b0"]), cell("last", &["words"], &[])]);
    w.person_writes("brief");
    w
}

#[test]
fn a_work_at_its_last_cell_waits_for_a_new_version_of_a_block_the_owner_writes_and_is_not_stalled() {
    let mut w = at_the_last_cell_for_words();
    w.written_outside_by_owner("words", "words");
    w.run("first", &[("b0", Matters)]);
    assert_eq!(
        w.decide(),
        wait(
            "last",
            vec![Waited::New {
                block: "words".into(),
                by: vec![Maker::Owner]
            }]
        )
    );
}

#[test]
fn a_work_at_its_last_cell_waits_for_a_source_outside_the_work_that_writes_the_block_that_runs_it() {
    let mut w = at_the_last_cell_for_words();
    w.written_outside("words", "dependencies");
    w.run("first", &[("b0", Matters)]);
    assert_eq!(
        w.decide(),
        wait(
            "last",
            vec![Waited::New {
                block: "words".into(),
                by: vec![Maker::Outside {
                    source: "dependencies".into()
                }]
            }]
        )
    );
}

#[test]
fn a_work_at_its_last_cell_names_each_block_that_runs_it_and_who_writes_it_cells_among_them() {
    let mut w = World::new(vec![
        cell("first", &["brief"], &["b0"]),
        cell("second", &["b0"], &["b1"]),
        cell("last", &["b1", "words"], &[]),
    ]);
    w.written_outside("words", "dependencies");
    w.person_writes("brief");
    w.run("first", &[("b0", Matters)]);
    // The second cell hands in nothing, so b1 has no version and neither has `words`.
    w.run("second", &[]);
    assert_eq!(
        w.decide(),
        wait(
            "last",
            vec![
                Waited::New {
                    block: "b1".into(),
                    by: vec![by_cell("second")]
                },
                Waited::New {
                    block: "words".into(),
                    by: vec![Maker::Outside {
                        source: "dependencies".into()
                    }]
                }
            ]
        )
    );
}

#[test]
fn a_work_at_its_last_cell_whose_blocks_only_cells_write_is_stalled_and_names_each_cell_that_writes_them() {
    let mut w = World::new(vec![
        cell("first", &["brief"], &["b0"]),
        cell("second", &["b0"], &["b1"]),
        cell("last", &["b1"], &[]),
    ]);
    w.person_writes("brief");
    w.run("first", &[("b0", Matters)]);
    w.run("second", &[]);
    assert_eq!(w.decide(), stalled("last", &[], &[("second", Unrun::NothingNew)]));
}
