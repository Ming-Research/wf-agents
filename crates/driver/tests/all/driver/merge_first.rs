//! A work that main keeps sending back leads the merge queue: once its content is done and main has failed to merge
//! into it the flow's number of times, it heads the next lot it waits for, and keeps no other work from one. The driver
//! writes into the work from when it leads.

use decide::BlockId;
use driver::Asked;
use flow::{Compiled, Source, compile};

use super::lots::{begun, declare, kept_from, listed, lists};
use super::*;

/// The block the driver writes into a work that leads.
const FIRST: &str = "merge_first";

/// An agent's cell that mends the work as a note asks and says whether its content is done, then the check and the
/// merge, which take the turn. A work leads after `conflicts` conflicts.
fn first_flow(conflicts: usize) -> Compiled {
    flow_with(conflicts, "values = [\"leads\"]\nwrites = { leads = \"Leads.\" }")
}

/// The test flow with this as what the file of its `merge_first` block says after whom it is from.
fn flow_with(conflicts: usize, said: &str) -> Compiled {
    let flow = r#"
        name = "lots"
        order = ["mend", "check", "land"]
        [limits]
        runs = 20
        returns = 2
        calls = 3
        leaves = 3
        [merge_first]
        conflicts = CONFLICTS
        done = { block = "mended", value = "yes" }
    "#;
    let mend = r#"
        title = "Mend"
        kind = "agent"
        line = "main"
        task = "Mend what the note asks."
        watches = ["note"]
        outputs = ["mended"]

        [kinds]
        note = "last_and_latest"
    "#;
    let check = r#"
        title = "Check"
        kind = "engine"
        act = "check"
        takes_turn = true
        requires = { mended = "go" }
        watches = ["main", "lot", "mended"]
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
    let said = format!("from = \"merge_first\"\nshown = true\n{said}\n");
    let parts = [
        ("lines/main.toml", ""),
        ("blocks/note.toml", "from = \"owner\"\n"),
        ("blocks/mended.toml", "values = [\"yes\", \"go\"]\n"),
        ("blocks/main.toml", "from = \"main\"\n"),
        (
            "blocks/lot.toml",
            "from = \"lot\"\nstops_acts = true\nwrites = { text = \"Together: {works}.\", between = \", \" }\n",
        ),
        ("blocks/merge_first.toml", said.as_str()),
        ("blocks/verdict.toml", "values = [\"yes\", \"held\"]\n"),
        ("blocks/merged.toml", "shown = true\n"),
        RUNNING_BLOCK,
    ];
    let source = Source {
        flow: flow.replace("CONFLICTS", &conflicts.to_string()),
        cells: test_support::texts(&[("mend", mend), ("check", check), ("land", land)]),
        files: beside_with(&parts),
    };
    let mut has = has();
    has.sources.insert(driver::lot::LOT.to_string());
    has.sources.insert(flow::MERGE_FIRST.to_string());
    has.acts.insert("check".to_string());
    compile(&source, &has).expect("the flow compiles")
}

/// A driver with this many works of the test flow let on, whose project lets `most` works be in a lot; one conflict
/// after its content is done makes a work lead.
fn works(count: usize, most: usize) -> (H, Vec<(ItemNumber, WorkNumber)>) {
    works_needing(1, count, most)
}

/// As [`works`], where it takes `conflicts` of them.
fn works_needing(conflicts: usize, count: usize, most: usize) -> (H, Vec<(ItemNumber, WorkNumber)>) {
    let mut h = H::with_slots(vec![first_flow(conflicts)], 8);
    // The harness checks the driver against its store after every step, which costs most of a test's time: the setting up
    // goes without, and the steps the tests are of are checked.
    h.checking = false;
    declare(&mut h, most);
    let added = (0..count)
        .map(|n| h.add_let_on(new_item(&format!("work {n}"), &[], "lots")))
        .collect();
    h.checking = true;
    (h, added)
}

/// A note sends the work to its agent.
fn asked(h: &mut H, work: WorkNumber) -> Vec<Todo> {
    h.on(work, support::wrote("note", decide::Outsider::Person, None))
}

/// The work's agent runs a round whose start found main in conflict, and says its content is done.
fn conflicts(h: &mut H, work: WorkNumber) {
    asked(h, work);
    let (run, ..) = h.round(work);
    h.on(
        work,
        Event::MainConflicted {
            run,
            main: "c0ffee".to_string(),
            files: vec!["src/lib.rs".to_string()],
        },
    );
    h.hands_in(work, &[("mended", Some("yes"))]);
}

/// The work has the conflicts that make it lead where one does: one before its content was done, which does not
/// count, and one after.
fn kept_out(h: &mut H, work: WorkNumber) {
    let checking = h.checking;
    h.checking = false;
    conflicts(h, work);
    h.checking = checking;
    conflicts(h, work);
}

/// The work's agent sends it to its check.
fn go(h: &mut H, work: WorkNumber) -> Vec<Todo> {
    asked(h, work);
    h.hands_in(work, &[("mended", Some("go"))])
}

fn leads(h: &H, work: WorkNumber) -> bool {
    h.d().leads(work)
}

/// The stretches kept of the work's turn, from its records.
fn spans(h: &H, work: WorkNumber) -> Vec<work::TurnSpan> {
    (h.d().turn_spans().into_iter())
        .find(|(_, number, _)| *number == work)
        // default: a work that never stood as to the turn has no stretch.
        .map_or_else(Vec::new, |(_, _, spans)| spans)
}

/// The values the driver has written of the work's leading, in order.
fn said(h: &H, work: WorkNumber) -> Vec<String> {
    let kept = h.d().work(work).expect("the work is held");
    let block: BlockId = FIRST.into();
    (kept.work.records.written.iter())
        .filter(|written| written.block == block)
        .filter_map(|written| written.value.clone())
        .collect()
}

/// The work's check passes it and its merge lands.
fn lands(h: &mut H, work: WorkNumber) -> Vec<Todo> {
    h.returns(work, support::hands_in(&[("verdict", Some("yes"))]));
    h.hands_in(work, &[("merged", None)])
}

// Each take-in of main that conflicts is kept with its run, main's head and the files, once for each run. The work
// leads at the second conflict after its content was done, and not before: one conflict before the verdict and one
// after do not make it. Fails where a conflict is kept twice or not at all, or where the count begins before the
// content was done.
#[test]
fn a_work_leads_at_the_flows_number_of_conflicts_after_its_content_was_done() {
    let (mut h, added) = works_needing(2, 1, 3);
    let a = added[0].1;
    conflicts(&mut h, a);
    conflicts(&mut h, a);
    assert!(!leads(&h, a), "one conflict after the content was done");
    asked(&mut h, a);
    let (run, ..) = h.round(a);
    let conflict = Event::MainConflicted {
        run,
        main: "decade".to_string(),
        files: vec!["src/lib.rs".to_string(), "README.md".to_string()],
    };
    h.on(a, conflict.clone());
    assert!(leads(&h, a));
    assert_eq!(said(&h, a), ["leads"]);
    h.on(a, conflict);
    let kept = h.d().work(a).expect("the work is held");
    let conflicts: Vec<_> = (kept.work.main_conflicts.iter())
        .map(|c| (c.run, c.main.clone(), c.files.len()))
        .collect();
    assert_eq!(conflicts.len(), 3, "once for each run: {conflicts:?}");
    assert_eq!(conflicts[2], (run, "decade".to_string(), 2));
}

// A work that leads and does not want the turn keeps no other work from it. Fails where the others wait for it.
#[test]
fn a_work_that_leads_and_is_not_in_the_queue_keeps_no_other_waiting() {
    let (mut h, added) = works(2, 3);
    let [a, b] = [added[0].1, added[1].1];
    kept_out(&mut h, a);
    assert!(leads(&h, a));
    assert_eq!(begun(&go(&mut h, b)), [(b, "check")]);
    assert_eq!(kept_from(&h, b), None);
}

// A work that leads and comes to the turn while a lot is checked heads the next list, ahead of the work that has waited
// longer, which is listed behind it and checked with it. Fails where it is listed alone, or behind the other.
#[test]
fn a_work_that_leads_heads_the_next_list_with_the_others_behind_it() {
    let (mut h, added) = works(3, 3);
    h.checking = false;
    let [a, b, c] = [added[0].1, added[1].1, added[2].1];
    kept_out(&mut h, a);
    go(&mut h, b);
    go(&mut h, c);
    assert_eq!(begun(&go(&mut h, a)), []);
    assert_eq!(kept_from(&h, a), Some(b));
    let said = h.d().merge_first_said_since(Time(0))[0].at;
    let led = spans(&h, a).last().expect("the work waits").leads_since;
    assert!(led.is_some_and(|since| since <= said), "{led:?}");
    let todos = lands(&mut h, b);
    assert_eq!(begun(&todos), [(a, "check"), (c, "check")]);
    assert_eq!(lists(&h, a), [listed(&[a, c])]);
    // The store is compared with the driver once, as the test ends ([`H`]'s drop).
    h.checking = true;
}

// Of two works that lead, the one that reached the count first is listed first, though the other has waited longer.
// Fails where they are listed in the order they came to the turn.
#[test]
fn of_two_works_that_lead_the_one_that_reached_the_count_first_is_listed_first() {
    let (mut h, added) = works(3, 3);
    h.checking = false;
    let [a, b, c] = [added[0].1, added[1].1, added[2].1];
    kept_out(&mut h, a);
    kept_out(&mut h, b);
    go(&mut h, c);
    go(&mut h, b);
    go(&mut h, a);
    lands(&mut h, c);
    assert_eq!(lists(&h, a), [listed(&[a, b])]);
    // The store is compared with the driver once, as the test ends ([`H`]'s drop).
    h.checking = true;
}

// A work that leads and was sent back from its check leads again as it comes back, with no new conflicts and nothing
// written anew. Fails where it waits its turn behind the others, or is said to lead again.
#[test]
fn a_work_sent_back_leads_again_as_it_comes_back() {
    let (mut h, added) = works(3, 3);
    h.checking = false;
    let [a, b, c] = [added[0].1, added[1].1, added[2].1];
    kept_out(&mut h, a);
    assert_eq!(begun(&go(&mut h, a)), [(a, "check")]);
    asked(&mut h, a);
    h.hands_in(a, &[("verdict", Some("yes"))]);
    h.hands_in(a, &[("mended", Some("yes"))]);
    assert_eq!(begun(&go(&mut h, b)), [(b, "check")]);
    go(&mut h, c);
    go(&mut h, a);
    lands(&mut h, b);
    assert_eq!(lists(&h, a), [listed(&[a]), listed(&[a, c])]);
    assert_eq!(said(&h, a), ["leads"]);
    // The store is compared with the driver once, as the test ends ([`H`]'s drop).
    h.checking = true;
}

// A cancel ends it for good: the work reopened leads from a new beginning in its records, with the conflicts counted so
// far. Fails where a cancelled work leads, or the reopened one is not said to.
#[test]
fn a_cancelled_work_reopened_leads_from_a_new_beginning() {
    let (mut h, added) = works(1, 3);
    let (ia, a) = added[0];
    kept_out(&mut h, a);
    let cancelled = h.changes(vec![(ia, Asked::Cancel)]).expect("the cancel is taken").1;
    assert!(!leads(&h, a));
    h.released(cancelled);
    h.changes(vec![(ia, Asked::Reopen)]).expect("the reopen is taken");
    assert_eq!(said(&h, a), ["leads", "leads"]);
    assert!(leads(&h, a));
}

// A driver opened again, its works going on or held, has the work lead still and writes nothing; its merge ends that,
// and writes nothing either. Fails where it is lost or said anew, or a merged work leads.
#[test]
fn a_driver_opened_again_has_the_work_lead_still() {
    let (mut h, added) = works(1, 3);
    let a = added[0].1;
    // The store is compared with the driver once, as the test ends ([`H`]'s drop): each step's comparing costs time.
    h.checking = false;
    kept_out(&mut h, a);
    h.restart();
    assert_eq!(said(&h, a), ["leads"]);
    assert!(leads(&h, a));
    h.open_what_the_start_closed();
    go(&mut h, a);
    lands(&mut h, a);
    assert!(!leads(&h, a), "merged");
    assert_eq!(said(&h, a), ["leads"]);
    h.checking = true;
}

// What is told of a work that leads is its beginning, once, and nothing before the time asked from. Fails where it is
// missing, told twice, or told again from a later time.
#[test]
fn a_work_coming_to_lead_is_told_once_from_its_time() {
    let (mut h, added) = works(1, 3);
    let a = added[0].1;
    kept_out(&mut h, a);
    let all = h.d().merge_first_said_since(Time(0));
    let [said] = &all[..] else {
        panic!("one is told: {}", all.len());
    };
    assert_eq!((said.work, said.words.as_str()), (a, "Leads."));
    let after = Time(said.at.0 + 1);
    assert_eq!(h.d().merge_first_said_since(after).len(), 0);
}

// A work a driver of the rule before left merging first, its records saying `open`, leads once these flows are
// installed, holds no other work back, and nothing faults; the time before reads as it ran. Fails where the others still
// wait for it, the old value stops the driver, or that time no longer says it held them.
#[test]
fn a_work_left_merging_first_by_the_rule_before_leads_and_holds_no_work_back() {
    let before = flow_with(
        100,
        "values = [\"open\", \"timeout\", \"stopped\"]\nwrites = { open = \"Merges first.\", timeout = \"No.\", stopped = \"No.\" }",
    );
    let mut h = H::with_slots(vec![before], 8);
    // The harness checks the driver against its store after every step, which costs most of a test's time: here the
    // store is compared once, as the test ends ([`H`]'s drop).
    h.checking = false;
    declare(&mut h, 3);
    let a = h.add_let_on(new_item("work 0", &[], "lots")).1;
    let b = h.add_let_on(new_item("work 1", &[], "lots")).1;
    kept_out(&mut h, a);
    h.on(a, support::wrote(FIRST, decide::Outsider::Outside, Some("open")));
    // Time passes before the new program is installed, so that the stretch under the old rule has a length.
    h.clock += 60_000;
    h.install(vec![first_flow(1)]);
    h.open_what_the_start_closed();
    assert_eq!(said(&h, a), ["open", "leads"]);
    assert!(leads(&h, a));
    // The time its records said `open` is kept as one in which it held the others, which a past time is read by.
    let held = |span: &work::TurnSpan| span.first && span.until.is_some();
    assert!(spans(&h, a).iter().any(held), "{:?}", spans(&h, a));
    assert_eq!(begun(&go(&mut h, b)), [(b, "check")]);
    h.checking = true;
}
