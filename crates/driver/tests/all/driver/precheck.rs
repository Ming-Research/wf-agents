//! The check of a waiting work before its turn (decision a-waiting-work-is-checked-on-top-of-the-lot-being-checked):
//! each waiting work is asked once for its head on the works checked, as many at once as the project declares; a failure
//! sends it back only once those works have landed, and keeps it out of the next lot; a failure on works that will not
//! land is checked on main alone; and a check still running when its work's turn comes is withdrawn before the list.
//! Fails where a work is not asked, is asked twice, is sent back on works that have not landed, or a lot waits for a
//! check before a turn.

use decide::BlockId;
use engine::Came;
use flow::{Compiled, Source, compile};
use store::DeclarationReading;

use super::lots::{listed, lists, pauses};
use super::test_times::ENGINE;
use super::*;

/// The flow of [`super::lots`]'s tests with a cell before the check that checks a waiting work, as the engineer's flow
/// has.
fn flow() -> Compiled {
    let flow = r#"
        name = "lots"
        order = ["early", "before", "check", "land"]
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
    let before = r#"
        title = "Before the turn"
        kind = "engine"
        act = "precheck"
        watches = ["precheck"]
        outputs = ["precheck_run", "found"]
    "#;
    let check = r#"
        title = "Check"
        kind = "engine"
        act = "check"
        takes_turn = true
        watches = ["main", "lot"]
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
        (
            "blocks/main.toml",
            "from = \"main\"\nwrites = { text = \"Main is at {head}.\" }\n",
        ),
        ("blocks/head.toml", "from = \"head\"\nshown = true\n"),
        (
            "blocks/lot.toml",
            "from = \"lot\"\nstops_acts = true\nwrites = { text = \"Together: {works}.\", between = \", \" }\n",
        ),
        (
            "blocks/precheck.toml",
            "from = \"precheck\"\nstops_acts = true\n\
             writes = { run = \"Check {head} on {base} from {main}.\", deliver = \"Send {head} back on {base}.\", \
             follow = \"Follow {run} at {at}: {head} on {base} from {main}.\", \
             one = \"{work} at {head}\", alone = \"main\", between = \", \" }\n",
        ),
        (
            "blocks/precheck_run.toml",
            "values = [\"green\", \"red\", \"none\"]\nshown = true\n",
        ),
        (
            "blocks/ahead.toml",
            "from = \"ahead\"\nstops_acts = true\n\
             writes = { text = \"Checked now: {works}. Run ahead: {next}.\", between = \", \" }\n",
        ),
        ("blocks/ahead_run.toml", "shown = true\n"),
        ("blocks/found.toml", "shown = true\n"),
        ("blocks/verdict.toml", "values = [\"yes\", \"held\"]\n"),
        ("blocks/merged.toml", "shown = true\n"),
        RUNNING_BLOCK,
    ];
    let source = Source {
        flow: flow.to_string(),
        cells: test_support::texts(&[("early", early), ("before", before), ("check", check), ("land", land)]),
        files: beside_with(&parts),
    };
    let mut has = has();
    for source in [
        driver::lot::LOT,
        driver::precheck::PRECHECK,
        driver::ahead::AHEAD,
        "head",
    ] {
        has.sources.insert(source.to_string());
    }
    has.acts.insert("check".to_string());
    has.acts.insert("precheck".to_string());
    has.acts.insert("ahead".to_string());
    compile(&source, &has).expect("the flow compiles")
}

/// The project's declaration: one work to a lot, and `most` waiting works checked at once; none where `most` is 0.
fn declare(h: &mut H, most: usize, ahead: bool) {
    declare_lots(h, most, ahead, 1);
}

/// As [`declare`], with `lot_most` works to a lot.
fn declare_lots(h: &mut H, most: usize, ahead: bool, lot_most: usize) {
    let ahead = if ahead { "ahead = [\"proof.yml\"]\n" } else { "" };
    let precheck = match most {
        0 => String::new(),
        most => format!("precheck = [\"proof.yml\"]\nprecheck_most = {most}\n"),
    };
    let text = format!(
        "{}\n[pull_request]\nmerge_method = \"merge\"\ndelete_branch = true\nlot_most = {lot_most}\n\n\
         [ci.fast]\nworkflow = \"fast.yml\"\nrunners = [\"github\"]\ntoo_long = \"25m\"\n\n\
         [ci.full]\nworkflows = [\"ci.yml\", \"proof.yml\"]\nrunners = [\"github\"]\ntoo_long = \"2h\"\n{precheck}{ahead}",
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

fn head(work: WorkNumber) -> String {
    format!("h{}", work.0)
}

/// A driver with these works, each with its head written, and main said to have moved: the first has the turn.
fn due<const N: usize>(most: usize) -> (H, [WorkNumber; N]) {
    due_ahead(most, false)
}

/// As [`due`], of a project that also runs a workflow of the next lot ahead where `ahead`.
fn due_ahead<const N: usize>(most: usize, ahead: bool) -> (H, [WorkNumber; N]) {
    let mut h = H::with_slots(vec![flow()], 8);
    declare(&mut h, most, ahead);
    let works: [WorkNumber; N] = std::array::from_fn(|n| h.add_let_on(new_item(&format!("work {n}"), &[], "lots")).1);
    for work in works {
        h.on(
            work,
            Event::Wrote {
                block: "head".into(),
                by: decide::Outsider::Outside,
                content: head(work),
                matters: true,
                value: None,
            },
        );
    }
    h.outside("main", "Main is at 1.");
    (h, works)
}

fn run(work: WorkNumber, base: &[WorkNumber]) -> String {
    run_from(work, base, 1)
}

/// The ask of a run whose commits are made on the main of this number.
fn run_from(work: WorkNumber, base: &[WorkNumber], main: u32) -> String {
    format!("Check {} on {} from {main}.", head(work), said(base))
}

/// How the ask that has the work's check follow its run ends; the run and the version it names are left out.
fn follow(work: WorkNumber, base: &[WorkNumber]) -> String {
    format!(": {} on {} from 1.", head(work), said(base))
}

/// Fails unless the work was asked the run and then, in place of it, to have it followed.
fn followed(h: &H, work: WorkNumber, base: &[WorkNumber]) {
    let requests = requests(h, work);
    assert_eq!(requests.len(), 2, "{requests:?}");
    assert_eq!(requests[0], run(work, base));
    assert!(
        requests[1].starts_with("Follow ") && requests[1].ends_with(&follow(work, base)),
        "{requests:?}"
    );
}

fn delivery(work: WorkNumber, base: &[WorkNumber]) -> String {
    format!("Send {} back on {}.", head(work), said(base))
}

fn said(base: &[WorkNumber]) -> String {
    let works: Vec<String> = base.iter().map(|work| format!("{work} at {}", head(*work))).collect();
    match works.is_empty() {
        true => "main".to_string(),
        false => works.join(", "),
    }
}

/// Each version of the driver's block of the check before a turn written into the work, in order.
fn requests(h: &H, work: WorkNumber) -> Vec<String> {
    versions(h, work, driver::precheck::PRECHECK)
}

/// Each version of the block written into the work, in order.
fn versions(h: &H, work: WorkNumber, block: &str) -> Vec<String> {
    let kept = h.d().work(work).expect("the work is held");
    let block: BlockId = block.into();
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

// Three works, one to a lot, one checked at once: the second is asked on the first, and its result makes room for the
// third. Fails where more are asked than declared, the work with the turn is asked, a pause withdraws a run that goes
// on, or a work that has its result is asked again.
#[test]
fn each_waiting_work_is_asked_once_on_the_works_checked_as_many_at_once_as_declared() {
    let (mut h, [a, b, c]) = due(1);
    assert_eq!(requests(&h, a), Vec::<String>::new());
    assert_eq!(requests(&h, b), [run(b, &[a])]);
    assert_eq!(requests(&h, c), Vec::<String>::new());
    // Paused while its run goes on, the second keeps its ask and its place among those checked at once.
    pauses(&mut h, b);
    assert_eq!(requests(&h, b), [run(b, &[a])]);
    assert_eq!(requests(&h, c), Vec::<String>::new());
    h.hands_in(b, &[("precheck_run", Some("green"))]);
    assert_eq!(requests(&h, c), [run(c, &[a])]);
    // With its result, the third is not asked for the same head on the same works again.
    h.hands_in(c, &[("precheck_run", Some("green"))]);
    assert_eq!(requests(&h, c), [run(c, &[a])]);
}

// A project that declares no workflow to run on waiting works writes none. Fails where a request is written.
#[test]
fn a_project_that_checks_no_waiting_work_asks_nothing() {
    let (h, works) = due::<3>(0);
    for work in works {
        assert_eq!(requests(&h, work), Vec::<String>::new(), "{work}");
    }
}

// A failure on the work being checked sends nothing back until that work lands; then the failed work, next in line, is
// asked to be sent back and is put in no lot. Fails where it is sent back early, or is put in the lot.
#[test]
fn a_failure_sends_the_work_back_as_the_works_beneath_it_land_and_keeps_it_out_of_the_next_lot() {
    let (mut h, [a, b]) = due(1);
    h.hands_in(b, &[("precheck_run", Some("red"))]);
    assert_eq!(requests(&h, b), [run(b, &[a])]);
    h.hands_in(a, &[("verdict", Some("yes"))]);
    h.hands_in(a, &[("merged", None)]);
    assert_eq!(requests(&h, b), [run(b, &[a]), delivery(b, &[a])]);
    assert_eq!(lists(&h, b), Vec::<String>::new());
}

// The turn comes to a work whose check before it is still running, the works beneath having landed: the run is followed,
// which the lot's check begins beside. Fails where it is withdrawn, or the ask is written after the list.
#[test]
fn a_run_going_as_its_work_takes_the_turn_is_followed() {
    let (mut h, [a, b]) = due(1);
    h.hands_in(a, &[("verdict", Some("yes"))]);
    h.hands_in(a, &[("merged", None)]);
    followed(&h, b, &[a]);
    let kept = h.d().work(b).expect("the work is held");
    let written = |block: &str, nth: usize| {
        (kept.work.records.written.iter())
            .filter(|written| written.block == BlockId::from(block))
            .nth(nth)
            .expect("a version")
            .at
    };
    assert!(written(driver::precheck::PRECHECK, 1) < written("lot", 0));
}

// The check that follows a run makes its commits again from the records of each work beneath and of its own, which the
// engine hands its round (acceptance: the runs are found again from the records, after a restart too). A work beneath
// has landed by then, and of a work that settled the engine holds only what is left, after a while and after a restart.
// Fails where the records of a landed work beneath are not handed.
#[test]
fn a_check_that_follows_a_run_is_handed_the_records_of_the_landed_work_beneath() {
    let (mut h, [a, b]) = due(1);
    h.hands_in(a, &[("verdict", Some("yes"))]);
    let merged = h.hands_in(a, &[("merged", None)]);
    h.released(merged);
    followed(&h, b, &[a]);
    let handed = |h: &mut H| {
        h.driver.as_mut().expect("the driver is open").rest_with(0);
        assert!(h.d().settled_ended_at(a).is_some(), "the work beneath has not settled");
        assert_eq!(h.d().settled_whole(), 0, "the records of a settled work are still held");
        h.d().ahead_works(b).into_keys().collect::<Vec<_>>()
    };
    assert_eq!(handed(&mut h), [a, b]);
    h.restart();
    followed(&h, b, &[a]);
    assert_eq!(handed(&mut h), [a, b]);
}

// The run going as the turn comes was made on main alone, after the works it had failed on could not land: it has no
// work beneath, and is followed. Fails where it is withdrawn.
#[test]
fn a_run_on_main_alone_is_followed_at_the_turn() {
    let (mut h, [a, b]) = due(1);
    h.hands_in(b, &[("precheck_run", Some("red"))]);
    moves(&mut h, a, "another");
    held_for_main(&mut h, a);
    let requests = requests(&h, b);
    assert_eq!(requests.len(), 3, "{requests:?}");
    assert!(
        requests[2].starts_with("Follow ") && requests[2].ends_with(&follow(b, &[])),
        "{requests:?}"
    );
}

// A work leaves the lot and another stays, so the list is written again: the run followed of the one that stays is kept
// and not asked again. Fails where its ask is written again or withdrawn, or the list is not written without the other.
#[test]
fn a_followed_run_is_kept_as_its_lot_is_listed_again() {
    let (mut h, [a, b, c]) = due(2);
    declare_lots(&mut h, 2, false, 2);
    h.hands_in(a, &[("verdict", Some("yes"))]);
    h.hands_in(a, &[("merged", None)]);
    followed(&h, c, &[a]);
    // The run before the turn of the other is stopped, and its check gives the turn up.
    h.stops(b);
    h.hands_in(b, &[]);
    held_for_main(&mut h, b);
    assert_eq!(lists(&h, c).last(), Some(&listed(&[c])));
    followed(&h, c, &[a]);
}

// The work beneath gives up the turn without landing, so that the run was made on what is not on main: it is withdrawn.
// Fails where it is followed.
#[test]
fn a_run_on_works_that_did_not_land_is_withdrawn_at_the_turn() {
    let (mut h, [a, b]) = due(1);
    held_for_main(&mut h, a);
    assert_eq!(requests(&h, b), [run(b, &[a]), String::new()]);
}

// The head of a work whose run is followed moves: nothing reads the run, which is withdrawn. Fails where it stays.
#[test]
fn a_followed_run_of_a_head_that_moved_is_withdrawn() {
    let (mut h, [a, b]) = due(1);
    h.hands_in(a, &[("verdict", Some("yes"))]);
    h.hands_in(a, &[("merged", None)]);
    moves(&mut h, b, "another");
    let requests = requests(&h, b);
    assert_eq!(requests.get(2), Some(&String::new()), "{requests:?}");
}

// A followed run takes a place among those checked at once, and no run is asked for one already followed. Fails where a
// third work is asked beside it.
#[test]
fn a_followed_run_counts_among_those_checked_at_once() {
    let (mut h, [a, b, c]) = due(1);
    h.hands_in(a, &[("verdict", Some("yes"))]);
    h.hands_in(a, &[("merged", None)]);
    h.outside("main", "Main is at 2.");
    followed(&h, b, &[a]);
    assert_eq!(requests(&h, c), Vec::<String>::new());
}

// A work lands: the commits of a run asked afterwards leave it out, so none is asked before main is read again, and then
// on the head read. Fails where it is asked on the head from before the landing, or not at all.
#[test]
fn after_a_work_lands_a_run_is_asked_only_on_main_read_since() {
    let (mut h, [a, b, c]) = due(2);
    h.hands_in(b, &[("precheck_run", Some("green"))]);
    h.hands_in(a, &[("verdict", Some("yes"))]);
    h.hands_in(a, &[("merged", None)]);
    h.hands_in(c, &[("precheck_run", Some("green"))]);
    assert_eq!(requests(&h, c), [run(c, &[a])]);
    h.outside("main", "Main is at 2.");
    assert_eq!(requests(&h, c), [run(c, &[a]), run_from(c, &[b], 2)]);
    // With its result, a later move of main asks no run again.
    h.hands_in(c, &[("precheck_run", Some("green"))]);
    h.outside("main", "Main is at 3.");
    assert_eq!(requests(&h, c), [run(c, &[a]), run_from(c, &[b], 2)]);
}

// The work being checked gets another head, so what a later work failed on will not land: that work is checked on main
// alone. Fails where it is sent back on the failure, or asked on the same works again.
#[test]
fn a_failure_on_works_that_will_not_land_is_checked_again_on_main_alone() {
    let (mut h, [a, b]) = due(1);
    h.hands_in(b, &[("precheck_run", Some("red"))]);
    h.on(
        a,
        Event::Wrote {
            block: "head".into(),
            by: decide::Outsider::Outside,
            content: "another".to_string(),
            matters: true,
            value: None,
        },
    );
    assert_eq!(requests(&h, b), [run(b, &[a]), run(b, &[])]);
    // It passes there: nothing is sent back, and it is asked on the works that have the turn now.
    h.hands_in(b, &[("precheck_run", Some("green"))]);
    let now = format!("Check {} on {a} at another from 1.", head(b));
    assert_eq!(requests(&h, b), [run(b, &[a]), run(b, &[]), now]);
}

/// What the driver writes to ask an early run of `next` beside the lot of `turn`.
fn early(turn: WorkNumber, next: WorkNumber) -> String {
    format!("Checked now: {turn}. Run ahead: {next}.")
}

// The second work is asked an early run and then checked before its turn; paused, it is no longer next, but the
// withdrawal of its early run waits for the check's result. Fails where the withdrawal is written while the check runs,
// or never.
#[test]
fn the_early_run_is_not_withdrawn_from_a_work_whose_check_before_its_turn_runs() {
    let (mut h, [a, b]) = due_ahead(1, true);
    h.hands_in(b, &[("ahead_run", None)]);
    pauses(&mut h, b);
    assert_eq!(versions(&h, b, driver::ahead::AHEAD), [early(a, b)]);
    h.hands_in(b, &[("precheck_run", Some("green"))]);
    assert_eq!(versions(&h, b, driver::ahead::AHEAD), [early(a, b), String::new()]);
}

// As the second work, which passed its check before its turn and so keeps its place, takes the turn, the third is next,
// and its check still runs on the work that landed. Fails where the pass costs the second its place, an early run is
// asked in the third, or its check is stopped.
#[test]
fn no_early_run_is_asked_in_a_work_whose_check_before_its_turn_runs() {
    let (mut h, [a, b, c]) = due_ahead(2, true);
    h.hands_in(b, &[("precheck_run", Some("green"))]);
    h.hands_in(a, &[("verdict", Some("yes"))]);
    h.hands_in(a, &[("merged", None)]);
    assert_eq!(lists(&h, b), [listed(&[b])]);
    assert_eq!(versions(&h, c, driver::ahead::AHEAD), Vec::<String>::new());
    assert_eq!(requests(&h, c), [run(c, &[a])]);
}

/// Writes the head of the branch of the work.
fn moves(h: &mut H, work: WorkNumber, head: &str) {
    h.on(
        work,
        Event::Wrote {
            block: "head".into(),
            by: decide::Outsider::Outside,
            content: head.to_string(),
            matters: true,
            value: None,
        },
    );
}

// The work a failure was found on top of lands with another head, so what failed may not be on main: nothing is sent
// back. Fails where the work is sent back on the failure.
#[test]
fn a_failure_on_a_head_that_did_not_land_sends_nothing_back() {
    let (mut h, [a, b]) = due(1);
    h.hands_in(b, &[("precheck_run", Some("red"))]);
    pauses(&mut h, b);
    moves(&mut h, a, "another");
    h.hands_in(a, &[("verdict", Some("yes"))]);
    h.hands_in(a, &[("merged", None)]);
    assert_eq!(requests(&h, b), [run(b, &[a])]);
}

// A run replaced before it had a result was not asked: where the works checked are again what it was on, it is asked
// again. Fails where the work is never checked on them.
#[test]
fn a_run_replaced_before_its_result_is_asked_again() {
    let (mut h, [a, b]) = due(1);
    moves(&mut h, a, "another");
    moves(&mut h, a, &head(a));
    let other = format!("Check {} on {a} at another from 1.", head(b));
    assert_eq!(requests(&h, b), [run(b, &[a]), other, run(b, &[a])]);
}

// A work paused before its check began holds no place among those checked at once: its ask is withdrawn and the next
// work is asked. Fails where the next one waits for the paused one.
#[test]
fn a_paused_work_whose_check_has_not_begun_gives_up_its_place() {
    let (mut h, [a, b, c]) = due_ahead(1, true);
    pauses(&mut h, b);
    h.hands_in(b, &[("ahead_run", None)]);
    assert_eq!(requests(&h, b), [run(b, &[a]), String::new()]);
    assert_eq!(requests(&h, c), [run(c, &[a])]);
}

// A work whose item is closed to the running scope once it is in line goes on to merge but is not asked, and takes no
// place of one that is. Fails where it is asked.
#[test]
fn a_work_outside_the_running_scope_is_not_asked() {
    let mut h = H::with_slots(vec![flow()], 8);
    declare(&mut h, 0, false);
    let added: [_; 3] = std::array::from_fn(|n| h.add_let_on(new_item(&format!("work {n}"), &[], "lots")));
    let [a, b, c] = added.map(|(_, work)| work);
    for work in [a, b, c] {
        moves(&mut h, work, &head(work));
    }
    h.outside("main", "Main is at 1.");
    h.close(added[1].0);
    declare(&mut h, 1, false);
    h.outside("main", "Main is at 2.");
    assert_eq!(requests(&h, b), Vec::<String>::new());
    assert_eq!(requests(&h, c), [run_from(c, &[a], 2)]);
}

/// The work's check does not pass it, and the work waits for main to move.
fn held_for_main(h: &mut H, work: WorkNumber) {
    at(h, work, "check");
    let came = Came {
        waits_for: Some(BlockId::from("main")),
        ..support::hands_in(&[("verdict", Some("held"))])
    };
    h.returns(work, came);
}

/// The round of the work under way is of this cell.
fn at(h: &H, work: WorkNumber, cell: &str) {
    let decision = h.decision(work);
    assert!(
        matches!(&decision, Decision::Busy { cell: busy, .. } if busy.0 == cell),
        "{work} is not at {cell}: {decision:?}"
    );
}

// A work that was listed alone before waits again, is checked before its turn, and is given the turn with the same list:
// no list is written, and its check before the turn is still withdrawn so that its check begins (the acceptance of the
// change: a work whose check before its turn is running when its turn comes has it cancelled, and its check does not wait
// for it). Fails where the check of the work waits for the check before its turn.
#[test]
fn a_work_given_the_turn_on_the_list_it_has_waits_for_no_check_before_it() {
    let (mut h, [a, b]) = due(1);
    held_for_main(&mut h, a);
    // The second has the turn: its check before it is withdrawn and ends, the act is told nothing is asked, and its
    // check finds what the first's did.
    h.stops(b);
    h.hands_in(b, &[]);
    held_for_main(&mut h, b);
    // Main moves: one has the turn again, and the other waits, checked before its turn on top of it.
    h.outside("main", "Main is at 2.");
    let (first, next) = match requests(&h, a).is_empty() {
        true => (a, b),
        false => (b, a),
    };
    at(&h, next, "before");
    let asked = requests(&h, next);
    assert_eq!(asked.last(), Some(&run_from(next, &[first], 2)), "{asked:?}");
    held_for_main(&mut h, first);
    // The next has the turn, on the list it had.
    assert_eq!(lists(&h, next), [listed(&[next])]);
    assert_eq!(requests(&h, next).last(), Some(&String::new()), "{next}");
}

// The work to be sent back on what its check before the turn found is in no next lot (decision
// a-waiting-work-is-checked-on-top-of-the-lot-being-checked), so no early run is asked of it as a work of the next lot.
// Fails where the slowest workflows are run ahead for the work that is being sent back.
#[test]
fn no_early_run_is_asked_of_a_work_being_sent_back() {
    let (mut h, [a, b, c]) = due_ahead(2, true);
    h.hands_in(b, &[("ahead_run", None)]);
    h.hands_in(c, &[("precheck_run", Some("red"))]);
    h.hands_in(a, &[("verdict", Some("yes"))]);
    h.hands_in(a, &[("merged", None)]);
    assert_eq!(lists(&h, b), [listed(&[b])]);
    assert_eq!(requests(&h, c), [run(c, &[a]), delivery(c, &[a])]);
    assert_eq!(versions(&h, c, driver::ahead::AHEAD), Vec::<String>::new());
}

// The engine is asked to stop while a work waits whose check before its turn failed on the works checked: as those land,
// it is still asked to be sent back, for it goes into no lot and the stop waits for the works in line. Fails where
// nothing is asked of it until the engine starts again.
#[test]
fn a_failure_is_sent_back_while_the_engine_stops() {
    let (mut h, [a, b]) = due(1);
    h.hands_in(b, &[("precheck_run", Some("red"))]);
    let now = h.now();
    (h.dm().ask_to_stop(now, false, store::OnRestart::Held)).expect("the stop is kept");
    h.hands_in(a, &[("verdict", Some("yes"))]);
    h.hands_in(a, &[("merged", None)]);
    assert_eq!(requests(&h, b), [run(b, &[a]), delivery(b, &[a])]);
}
