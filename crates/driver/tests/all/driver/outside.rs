//! What a source outside the works says: the driver writes it into the block of that source of each work that has not
//! ended, where the block does not say it already.

use flow::{Compiled, Has, Source, compile};

use driver::NewItem;

use super::*;

/// A look at what the source `main` says, then the merge.
pub(super) fn watched() -> Compiled {
    let flow = r#"
        name = "watched"
        order = ["look", "merge"]
        [limits]
        runs = 3
        returns = 2
        calls = 3
        leaves = 3
    "#;
    let merge_act = flow::act_file("merge");
    let parts = [
        ("lines/main.toml", ""),
        ("blocks/main.toml", "from = \"main\"\n"),
        ("blocks/seen.toml", ""),
        ("blocks/merged.toml", "shown = true\n"),
        (merge_act.as_str(), "ends_work = true\n"),
        RUNNING_BLOCK,
    ];
    let look = r#"
        title = "Look"
        kind = "agent"
        line = "main"
        task = "Look at main."
        watches = ["main"]
        outputs = ["seen"]

        [kinds]
        main = "last_and_latest"
    "#;
    let merge = r#"
        title = "Merge"
        kind = "engine"
        act = "merge"
        watches = ["seen"]
        outputs = ["merged"]
    "#;
    let source = Source {
        flow: flow.to_string(),
        cells: [("look", look), ("merge", merge)]
            .iter()
            .map(|(id, text)| (id.to_string(), text.to_string()))
            .collect(),
        files: test_support::texts(&parts),
    };
    let has = Has {
        sources: [
            "dependencies".to_string(),
            driver::RUNNING.to_string(),
            "main".to_string(),
        ]
        .into(),
        acts: ["merge".to_string()].into(),
        ..Default::default()
    };
    compile(&source, &has).expect("the flow compiles")
}

/// What the work's block says now, and how many times it was written.
fn said(h: &H, work: WorkNumber, block: &str) -> (Option<String>, usize) {
    let kept = h.d().work(work).expect("the work is there");
    let versions = decide::versions(&kept.work.records);
    let Some(written) = versions.get(&block.into()) else {
        return (None, 0);
    };
    let now = written.last().and_then(|v| {
        kept.work
            .contents
            .get(&(block.into(), v.at))
            .map(|c| c.read().expect("the text is held").to_string())
    });
    (now, written.len())
}

#[test]
fn what_the_outside_says_is_written_into_each_work_whose_block_does_not_say_it() {
    let mut h = H::with(vec![watched(), short()]);
    let (_, a) = h.add(new_item("a", &[], "watched"));
    let (_, b) = h.add(new_item("b", &[], "watched"));
    // A work whose flow has no block of the source is written nothing.
    let (_, other) = h.add(new_item("c", &[], "short"));
    let before = h.d().work(other).unwrap().work.records.clone();
    assert_eq!(
        h.outside("main", "Main is at 1."),
        vec![],
        "the works stand outside the running scope"
    );
    for work in [a, b] {
        assert_eq!(said(&h, work, "main"), (Some("Main is at 1.".to_string()), 1));
    }
    assert_eq!(h.d().work(other).unwrap().work.records, before);
    // Said again, it is written nowhere; said anew, it is written again.
    h.outside("main", "Main is at 1.");
    assert_eq!(said(&h, a, "main").1, 1);
    h.outside("main", "Main is at 2.");
    assert_eq!(said(&h, a, "main"), (Some("Main is at 2.".to_string()), 2));
}

#[test]
fn a_work_let_on_runs_the_cell_that_reads_the_block_and_one_that_ended_is_written_nothing() {
    let mut h = H::with(vec![watched()]);
    let (_, work) = h.add(new_item("a", &[], "watched"));
    h.outside("main", "Main is at 1.");
    let todos = h.let_on(work);
    assert_eq!(rounds(&todos), [(work, "look".to_string(), 1)]);
    h.through(work);
    assert_eq!(h.decision(work), Decision::Ended(End::Merged));
    assert_eq!(h.outside("main", "Main is at 2."), vec![]);
    assert_eq!(said(&h, work, "main"), (Some("Main is at 1.".to_string()), 1));
}

// What the outside says of a project, such as the head of its main branch, is written only into the works of that
// project's items: each project's main is its own.
#[test]
fn what_the_outside_says_of_a_project_is_written_only_into_the_works_of_its_items() {
    let mut h = H::with(vec![watched()]);
    let (_, ours) = h.add(new_item("a", &[], "watched"));
    let (_, theirs) = h.add(NewItem {
        project: "two".to_string(),
        ..new_item("b", &[], "watched")
    });
    h.outside_of("two", "main", "Main of two is at 1.");
    assert_eq!(said(&h, ours, "main"), (None, 0));
    assert_eq!(said(&h, theirs, "main"), (Some("Main of two is at 1.".to_string()), 1));
    h.outside("main", "Main of one is at 1.");
    assert_eq!(said(&h, ours, "main"), (Some("Main of one is at 1.".to_string()), 1));
    assert_eq!(said(&h, theirs, "main").1, 1);
}

#[test]
fn the_drivers_own_source_is_not_written_from_outside() {
    let mut h = H::new();
    let (_, work) = h.add(new_item("a", &[], "short"));
    let before = h.dependencies(work);
    assert_eq!(h.outside(driver::DEPENDENCIES, "merged"), vec![]);
    assert_eq!(h.dependencies(work), before);
}

// A head of main the watch could not read is kept, with since when and why, as what the outside said at a moment: it
// writes nothing into any work's block and holds no work, so that the block keeps the last head read, and a head read
// after ends it. The time is that of the first look of a run of looks that could not.
#[test]
fn a_head_of_main_that_cannot_be_read_is_kept_since_its_first_look_and_ended_by_a_head_read() {
    let mut h = H::with(vec![watched()]);
    let (_, work) = h.add(new_item("a", &[], "watched"));
    h.outside("main", "Main is at 1.");
    let before = h.d().work(work).unwrap().work.records.clone();
    assert_eq!(h.d().unreadable_main(), vec![], "a head read says nothing is unread");
    let first = h.now();
    h.dm().main_unreadable(first, PROJECT, "GitHub could not be reached");
    let second = h.now();
    h.dm().main_unreadable(second, PROJECT, "GitHub answered 502");
    assert_eq!(
        h.d().unreadable_main(),
        vec![driver::UnreadableMain {
            project: PROJECT.to_string(),
            since: first,
            why: "GitHub answered 502".to_string()
        }],
        "since the first look, why the latest"
    );
    assert_eq!(
        h.d().work(work).unwrap().work.records,
        before,
        "nothing is written into the work"
    );
    assert_eq!(
        said(&h, work, "main"),
        (Some("Main is at 1.".to_string()), 1),
        "the block keeps the last head"
    );
    // The head of another project, or another source, ends nothing of this project's.
    h.outside_of("two", "main", "Main of two is at 1.");
    assert_eq!(h.d().unreadable_main().len(), 1);
    h.outside("main", "Main is at 2.");
    assert_eq!(h.d().unreadable_main(), vec![], "a head read ends it");
    assert_eq!(said(&h, work, "main"), (Some("Main is at 2.".to_string()), 2));
}

// A head of main the watch could not read holds back no work and is in no line for the planner, and `wf-agents wait`
// lists nothing for it: what the driver is to do, what it says to the planner, the work's records and decision, what holds
// its next round back, what every work waits for at once (the works paused in a batch, a stop, the agents' wait and the acts'
// host wait, a taking in of main, the turn) and what the work and the installation wait on the owner for, which is what
// `wf-agents wait` lists ([`owner::waits`]), all stand as they did, and nothing of the failure is written into the work.
// Fails where the failure is written into the work (as a head was), where it holds the work back, where it makes a line,
// or where it starts a wait of any work or of all.
#[test]
fn a_head_of_main_that_cannot_be_read_holds_back_no_work_and_is_in_no_line_for_the_planner() {
    let mut h = H::with(vec![watched()]);
    let (_, work) = h.add_let_on(new_item("a", &[], "watched"));
    h.outside("main", "Main is at 1.");
    let standing = |h: &H| {
        let at_once = h.d().at_once();
        let view = h.d().view(work).expect("the work is shown");
        let held = h.d().held(work);
        (
            h.d().pending(),
            h.d().attention().expect("the planner's lines are given"),
            h.d().work(work).unwrap().work.records.clone(),
            h.d().work(work).unwrap().decision(),
            held,
            h.d().wake(),
            format!("{at_once:?}"),
            h.d().waits_on_owner_at(work, &view, held, &at_once),
        )
    };
    let before = standing(&h);
    assert!(
        !before.0.is_empty(),
        "the work has a round to do, which is what a hold would take away"
    );
    let now = h.now();
    h.dm().main_unreadable(now, PROJECT, "GitHub could not be reached");
    assert_eq!(standing(&h), before);
    assert_eq!(
        h.d().unreadable_main().len(),
        1,
        "the failure is kept, as it is said on the System view"
    );
}

/// How many works the driver goes over as the head of main is said again, and as it moves, where this many works ran a
/// round and ended.
fn visits_where_ended(ended: usize) -> (u64, u64) {
    let mut h = H::with(vec![watched()]);
    h.checking = false;
    let (_, target) = h.add(new_item("target", &[], "watched"));
    h.outside("main", "Main is at 1.");
    h.let_on(target);
    for n in 0..ended {
        // Under the home of the target, so that no home of its own, which never ends, is added beside it.
        let (_, work) = h.add(NewItem {
            under: vec![ItemNumber(2)],
            ..new_item(&format!("ended {n}"), &[], "watched")
        });
        h.outside("main", "Main is at 1.");
        h.let_on(work);
        h.on(work, Event::Cancelled { why: None });
        let todos = h.stops(work);
        h.released(todos);
    }
    h.outside("main", "Main is at 2.");
    let before = h.d().works_visited();
    assert!(h.outside("main", "Main is at 2.").is_empty());
    let again = h.d().works_visited() - before;
    let before = h.d().works_visited();
    h.outside("main", "Main is at 3.");
    (again, h.d().works_visited() - before)
}

#[test]
fn a_head_of_main_said_goes_over_no_ended_work_and_one_said_again_asks_no_work_to_begin() {
    // Under a second on a store on disk: two histories, the second with one work more; a count of the works gone over
    // does not grow with works held only if it is read from two histories.
    let none = visits_where_ended(0);
    assert_eq!(visits_where_ended(1), none);
    // A head said again is compared with what each work going on holds, and no more: asking which may begin a round
    // goes over them many times, as a head that moved does.
    let (again, moved) = none;
    assert!(again * 4 < moved, "said again {again}, moved {moved}");
}
