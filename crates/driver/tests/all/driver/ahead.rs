//! The early run of the next lot (decision the-next-lots-slowest-checks-start-early): as a lot is given the turn, the
//! works of the lot that would follow are asked to be run ahead, once, in the first of them; the request is withdrawn
//! where it is no longer of what is checked next; and a project that names no workflow to run ahead asks nothing.
//! Fails where a lot gets no early run, gets two, keeps one of works that are not checked next, or where asking or
//! withdrawing runs a check again.

use decide::BlockId;
use flow::{Compiled, Source, compile};
use store::DeclarationReading;

use super::lots::{begun, listed, lists};
use super::test_times::ENGINE;
use super::*;

/// The flow of [`super::lots`]'s tests with a cell before the check that starts the early run, as the engineer's flow
/// has: its check watches what the cell hands in.
fn flow() -> Compiled {
    let flow = r#"
        name = "lots"
        order = ["early", "check", "land"]
        [limits]
        runs = 5
        returns = 2
        calls = 3
        leaves = 3
    "#;
    let early = r#"
        title = "Early"
        kind = "engine"
        act = "ahead"
        watches = ["ahead"]
        outputs = ["ahead_run"]
    "#;
    let check = r#"
        title = "Check"
        kind = "engine"
        act = "check"
        takes_turn = true
        watches = ["main", "lot", "ahead_run"]
        outputs = ["verdict"]
    "#;
    let land = r#"
        title = "Land"
        kind = "engine"
        act = "merge"
        takes_turn = true
        requires = { verdict = "yes" }
        watches = ["verdict"]
        outputs = ["merged"]
    "#;
    let parts = [
        ("blocks/main.toml", "from = \"main\"\n"),
        (
            "blocks/lot.toml",
            "from = \"lot\"\nstops_acts = true\nwrites = { text = \"Together: {works}.\", between = \", \" }\n",
        ),
        (
            "blocks/ahead.toml",
            "from = \"ahead\"\nstops_acts = true\n\
             writes = { text = \"Checked now: {works}. Run ahead: {next}.\", between = \", \" }\n",
        ),
        ("blocks/ahead_run.toml", ""),
        ("blocks/verdict.toml", "values = [\"yes\", \"held\"]\n"),
        ("blocks/merged.toml", "shown = true\n"),
        RUNNING_BLOCK,
    ];
    let source = Source {
        flow: flow.to_string(),
        cells: test_support::texts(&[("early", early), ("check", check), ("land", land)]),
        files: beside_with(&parts),
    };
    let mut has = has();
    has.sources.insert(driver::lot::LOT.to_string());
    has.sources.insert(driver::ahead::AHEAD.to_string());
    has.acts.insert("check".to_string());
    has.acts.insert("ahead".to_string());
    compile(&source, &has).expect("the flow compiles")
}

/// The project's declaration: as many as `most` works in a lot, and, where `ahead`, a workflow to run ahead.
fn declare(h: &mut H, most: usize, ahead: bool) {
    let ahead = if ahead { "ahead = [\"proof.yml\"]\n" } else { "" };
    let text = format!(
        "{}\n[pull_request]\nmerge_method = \"merge\"\ndelete_branch = true\nlot_most = {most}\n\n\
         [ci.fast]\nworkflow = \"fast.yml\"\nrunners = [\"github\"]\ntoo_long = \"25m\"\n\n\
         [ci.full]\nworkflows = [\"ci.yml\", \"proof.yml\"]\nrunners = [\"github\"]\ntoo_long = \"2h\"\n{ahead}",
        include_str!("../../../../flow/tests/declaration/wf-agents.toml")
    );
    let read = DeclarationReading {
        project: PROJECT.to_string(),
        commit: "aaaaaaa".to_string(),
        text: Some(text),
        unusable: None,
        start: true,
    };
    let now = h.now();
    h.dm()
        .keep_declaration(now, ENGINE, &read)
        .expect("the reading is kept");
}

/// A driver with these works of the flow let on and main said to have moved; gives it, the works and what moving main
/// gave.
fn due(works: usize, most: usize, ahead: bool) -> (H, Vec<WorkNumber>, Vec<Todo>) {
    let mut h = H::with_slots(vec![flow()], 8);
    declare(&mut h, most, ahead);
    let added = (0..works)
        .map(|n| h.add_let_on(new_item(&format!("work {n}"), &[], "lots")).1)
        .collect();
    let todos = h.outside("main", "Main is at 1.");
    (h, added, todos)
}

/// What the driver writes to ask an early run of `next` beside the lot `turn`.
fn asked(turn: &[WorkNumber], next: &[WorkNumber]) -> String {
    let said = |works: &[WorkNumber]| {
        let works: Vec<String> = works.iter().map(WorkNumber::to_string).collect();
        works.join(", ")
    };
    format!("Checked now: {}. Run ahead: {}.", said(turn), said(next))
}

/// Each version of the early run's request written into the work, in order.
fn requests(h: &H, work: WorkNumber) -> Vec<String> {
    let kept = h.d().work(work).expect("the work is held");
    let block: BlockId = driver::ahead::AHEAD.into();
    (kept.work.records.written.iter())
        .filter(|written| written.block == block)
        .map(|written| {
            kept.work.contents[&(block.clone(), written.at)]
                .read()
                .expect("the text is held")
                .to_string()
        })
        .collect()
}

// Five works, two to a lot: as the first two are given the turn, the two after them are asked to be run ahead, in the
// first of those, which was never in a lot, and whose early cell begins. Fails where nothing is asked, the request is
// written into another work or twice, or names other works.
#[test]
fn a_lot_given_the_turn_asks_the_lot_after_it_to_be_run_ahead() {
    let (h, works, todos) = due(5, 2, true);
    let [a, b, c, d, e] = works[..] else {
        panic!("five works")
    };
    assert_eq!(requests(&h, c), [asked(&[a, b], &[c, d])]);
    for work in [a, b, d, e] {
        assert_eq!(requests(&h, work), Vec::<String>::new(), "{work}");
    }
    assert_eq!(lists(&h, c), Vec::<String>::new());
    let mut begun = begun(&todos);
    begun.sort();
    assert_eq!(begun, [(a, "check"), (b, "check"), (c, "early")]);
}

// A project that names no workflow to run ahead asks none. Fails where a request is written for it.
#[test]
fn a_project_that_names_no_workflow_to_run_ahead_asks_nothing() {
    let (h, works, _) = due(3, 1, false);
    for work in works {
        assert_eq!(requests(&h, work), Vec::<String>::new(), "{work}");
    }
}

// A work that comes to want the turn after the lot was given it changes no request. Fails where the newcomer is asked
// for, or the request is written again.
#[test]
fn a_work_that_comes_to_want_the_turn_later_asks_nothing_more() {
    let mut h = H::with_slots(vec![flow()], 8);
    declare(&mut h, 2, true);
    let [a, b, c, d] = [0, 1, 2, 3].map(|n| h.add_let_on(new_item(&format!("work {n}"), &[], "lots")).1);
    super::lots::pauses(&mut h, d);
    h.outside("main", "Main is at 1.");
    h.on(d, Event::Resumed);
    assert_eq!(requests(&h, c), [asked(&[a, b], &[c])]);
    assert_eq!(requests(&h, d), Vec::<String>::new());
}

// The lot that was asked for is the next to have the turn: the request stands as it comes to have it, and the lot after
// it is asked for in turn. Fails where the request is withdrawn as the lot it names is checked, or the third work is not
// asked for.
#[test]
fn the_request_stands_as_its_lot_takes_the_turn_and_the_lot_after_is_asked_for() {
    let (mut h, works, _) = due(3, 1, true);
    let [a, b, c] = works[..] else { panic!("three works") };
    h.hands_in(b, &[("ahead_run", None)]);
    h.hands_in(a, &[("verdict", Some("yes"))]);
    let todos = h.hands_in(a, &[("merged", None)]);
    let mut begun = begun(&todos);
    begun.sort();
    assert_eq!(begun, [(b, "check"), (c, "early")]);
    assert_eq!(requests(&h, b), [asked(&[a], &[b])]);
    assert_eq!(requests(&h, c), [asked(&[b], &[c])]);
}

// The work asked for stops waiting for the turn, as its own pause holds it: the request is withdrawn by an empty
// version. Fails where the request stands.
#[test]
fn the_request_is_withdrawn_where_a_work_it_names_no_longer_waits_for_the_turn() {
    let (mut h, works, _) = due(3, 1, true);
    let [a, b] = [works[0], works[1]];
    h.hands_in(b, &[("ahead_run", None)]);
    super::lots::pauses(&mut h, b);
    assert_eq!(requests(&h, b), [asked(&[a], &[b]), String::new()]);
}

// The lot that has the turn loses a work, so what follows is no longer what was asked for: the request is withdrawn,
// before the new list is written into the work that carried it, which checks it with the works that stay. Fails where
// the request stands, or is withdrawn after the list, whose check would then begin while the run goes on.
#[test]
fn the_request_is_withdrawn_before_the_new_list_of_a_lot_made_anew_is_written() {
    let (mut h, works, _) = due(4, 2, true);
    let [a, b, c, d] = works[..] else { panic!("four works") };
    h.hands_in(c, &[("ahead_run", None)]);
    super::lots::pauses(&mut h, a);
    h.hands_in(a, &[("verdict", Some("yes"))]);
    assert_eq!(requests(&h, c)[..2], [asked(&[a, b], &[c, d]), String::new()]);
    assert_eq!(lists(&h, c), [listed(&[b, c])]);
    let kept = h.d().work(c).expect("the work is held");
    let written = |block: &str, nth: usize| {
        (kept.work.records.written.iter())
            .filter(|written| written.block == BlockId::from(block))
            .nth(nth)
            .expect("a version")
            .at
    };
    assert!(written(driver::ahead::AHEAD, 1) < written("lot", 0));
}

// A work whose check is past is asked no early run though it is next: the second work's check passes as its pause holds
// it, it is let on again, and the project then lets one work be in a lot, so that the lot made anew at the third work's
// pause is followed by it. A check under way or being stopped holds the turn, so that its work is never next. Fails
// where a request is written into the work, at which its check would be made again.
#[test]
fn no_request_is_written_into_a_work_whose_check_is_past() {
    let (mut h, works, _) = due(3, 2, true);
    let [a, b, c] = works[..] else { panic!("three works") };
    h.hands_in(c, &[("ahead_run", None)]);
    super::lots::pauses(&mut h, b);
    h.hands_in(b, &[("verdict", Some("yes"))]);
    h.stops(a);
    h.on(b, Event::Resumed);
    declare(&mut h, 1, true);
    super::lots::pauses(&mut h, c);
    assert_eq!(lists(&h, a).last(), Some(&listed(&[a])));
    assert_eq!(requests(&h, b), Vec::<String>::new());
}
