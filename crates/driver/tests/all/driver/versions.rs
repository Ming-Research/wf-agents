//! The versions of a flow the works run on: each work is added on the version installed, a work that ended stays on
//! the version it ended on, every other is put on the version installed as the engine starts, what it recorded before
//! read through the renumberings between the two, and the engine does not start on a table that would misread a version
//! a work is on (design tree, `decisions/engine/flow-versions.md`).

use std::collections::BTreeMap;

use decide::{BlockId, Seq};
use driver::{Asked, Misread};
use engine::Why;
use flow::Compiled;
use rusqlite::Connection;
use store::Storage;
use work::Measures;

use super::*;

/// The writer of the flow `staged`, run by the owner's start and a request.
const WRITE: &str = r#"
    title = "Write"
    kind = "agent"
    line = "main"
    task = "Write the text the request asks for."
    watches = ["start", "request"]
    outputs = ["text"]
    [kinds]
    start = "last_and_latest"
    request = "last_and_latest"
"#;

/// Its review of the text.
const REVIEW: &str = r#"
    title = "Review"
    kind = "agent"
    line = "main"
    task = "Review the text."
    watches = ["text"]
    outputs = ["reviewed"]
    [kinds]
    text = "last_and_latest"
"#;

/// A check of the text, which a later version adds before the review.
const CHECK: &str = r#"
    title = "Check"
    kind = "agent"
    line = "main"
    task = "Check the text."
    watches = ["text"]
    outputs = ["checked"]
    [kinds]
    text = "last_and_latest"
"#;

/// The merge, once the review has said it reviewed the text.
const MERGE: &str = r#"
    title = "Merge"
    kind = "engine"
    act = "merge"
    watches = ["reviewed"]
    outputs = ["merged"]
"#;

/// The merge of a version with no review, once the text is written.
const MERGE_TEXT: &str = r#"
    title = "Merge"
    kind = "engine"
    act = "merge"
    watches = ["text"]
    outputs = ["merged"]
"#;

/// A note after the merge, on a line of its own, which a later version adds after the last cell.
const NOTE: &str = r#"
    title = "Note"
    kind = "agent"
    line = "other"
    task = "Note what merged."
    watches = ["merged"]
    outputs = ["note"]
    [kinds]
    merged = "last_and_latest"
"#;

/// A review that runs only until it has handed its work in, as the datum `../data/of_a_cell/handed_in.toml` makes for
/// its cell says: `{cell}` stands for the cell's id in small letters.
const REVIEW_ONCE: &str = r#"
    title = "Review"
    kind = "agent"
    line = "main"
    task = "Review the text."
    when = { {cell}_handed_in = "no" }
    watches = ["text"]
    outputs = ["reviewed"]
    [kinds]
    text = "last_and_latest"
"#;

/// A keeping of the text the writer wrote: an agent's cell that takes no slot, and after which no cell ends the work,
/// as the keeping of a project's items. Its task is `{task}`, so that two versions can differ by it.
const KEEP: &str = r#"
    title = "Keep"
    kind = "agent"
    line = "main"
    task = "{task}"
    takes_slot = false
    watches = ["text"]
    outputs = ["kept"]
    [kinds]
    text = "last_and_latest"
"#;

/// A version of the flow `staged` with this table of earlier ids, these lines and these blocks beside the request, the
/// start and what merged, each shown, so that one no cell reads has a reader, and these cells in this order.
fn staged(table: &str, lines: &[&str], blocks: &[&str], cells: &[(&str, &str)]) -> Compiled {
    let order: Vec<String> = cells.iter().map(|(id, _)| format!("\"{id}\"")).collect();
    let flow = format!(
        "name = \"staged\"\norder = [{}]\nearlier_ids = {table}\n[limits]\nruns = 3\nreturns = 2\ncalls = 3\nleaves = 3\n",
        order.join(", ")
    );
    let lines: Vec<(String, &str)> = lines.iter().map(|l| (format!("lines/{l}.toml"), "")).collect();
    let blocks: Vec<(String, &str)> = (blocks.iter())
        .map(|b| (format!("blocks/{b}.toml"), "shown = true\n"))
        .collect();
    let mut parts = vec![
        ("blocks/request.toml", "from = \"owner\"\n"),
        ("blocks/merged.toml", "shown = true\n"),
        START_BLOCK,
        RUNNING_BLOCK,
    ];
    parts.extend(lines.iter().chain(&blocks).map(|(path, text)| (path.as_str(), *text)));
    compiled(&flow, &parts, cells)
}

/// The first version: a writer, its review and the merge.
fn first() -> Compiled {
    staged(
        "[]",
        &["main"],
        &["text", "reviewed"],
        &[("T1", WRITE), ("T2", REVIEW), ("M1", MERGE)],
    )
}

/// A version that renumbers the review T2 to T3, a new T2, a check, standing before it.
fn renumbered() -> Compiled {
    staged(
        "[{ ids = { T2 = \"T3\" } }]",
        &["main"],
        &["text", "reviewed", "checked"],
        &[("T1", WRITE), ("T2", CHECK), ("T3", REVIEW), ("M1", MERGE)],
    )
}

/// A proofing of the checked text, which a third version adds after the check.
const PROOF: &str = r#"
    title = "Proof"
    kind = "agent"
    line = "main"
    task = "Proof the checked text."
    watches = ["checked"]
    outputs = ["proofed"]
    [kinds]
    checked = "last_and_latest"
"#;

/// A third version, after [`renumbered`]: its table holds that version's renumbering and one after it, which moves the
/// review T3 on to T4, a new T3, a proofing, standing before it; the check stays T2.
fn renumbered_twice() -> Compiled {
    staged(
        "[{ ids = { T2 = \"T3\" } }, { ids = { T3 = \"T4\" } }]",
        &["main"],
        &["text", "reviewed", "checked", "proofed"],
        &[
            ("T1", WRITE),
            ("T2", CHECK),
            ("T3", PROOF),
            ("T4", REVIEW),
            ("M1", MERGE),
        ],
    )
}

/// The first version with a note after its last cell, on a line of its own.
fn followed() -> Compiled {
    staged(
        "[]",
        &["main", "other"],
        &["text", "reviewed", "note"],
        &[("T1", WRITE), ("T2", REVIEW), ("M1", MERGE), ("N1", NOTE)],
    )
}

/// A version that takes the review T2 out, the merge taking the text as it is written.
fn shortened() -> Compiled {
    staged(
        "[{ taken_out = [\"T2\"] }]",
        &["main"],
        &["text"],
        &[("T1", WRITE), ("M1", MERGE_TEXT)],
    )
}

/// A version of the flow `staged` that takes the engine's own data as the repository's flows do, so that a cell's
/// condition may name the datum `../data/of_a_cell/handed_in.toml` makes for it: with this table of earlier ids, the
/// engine's start and the owner's request, these blocks, each shown, and these cells in this order, on the line `main`.
fn staged_with_handed_in(table: &str, blocks: &[&str], cells: &[(&str, &str)]) -> Compiled {
    let order: Vec<String> = cells.iter().map(|(id, _)| format!("\"{id}\"")).collect();
    let flow = format!(
        "name = \"staged\"\norder = [{}]\ndata = [\"start\", \"request\"]\nearlier_ids = {table}\n\
         [limits]\nruns = 3\nreturns = 2\ncalls = 3\nleaves = 3\n",
        order.join(", ")
    );
    let mut files: BTreeMap<String, String> = [
        ("lines/main.toml", ""),
        (
            "../data/start.toml",
            include_str!("../../../../../flow/data/start.toml"),
        ),
        ("../data/request.toml", "from = \"owner\"\n"),
        (
            "../data/of_a_cell/handed_in.toml",
            include_str!("../../../../../flow/data/of_a_cell/handed_in.toml"),
        ),
    ]
    .iter()
    .map(|(path, text)| (path.to_string(), text.to_string()))
    .collect();
    files.insert(
        flow::waits_file(),
        include_str!("../../../../../flow/agents/waits.toml").to_string(),
    );
    files.insert(
        flow::act_file("merge"),
        include_str!("../../../../../flow/agents/acts/merge.toml").to_string(),
    );
    for block in blocks {
        files.insert(format!("blocks/{block}.toml"), "shown = true\n".to_string());
    }
    let source = flow::Source {
        flow,
        cells: (cells.iter())
            .map(|(id, text)| (id.to_string(), text.to_string()))
            .collect(),
        files,
    };
    let mut has = has();
    has.sources.insert("handed_in".to_string());
    flow::compile(&source, &has)
        .unwrap_or_else(|faults| panic!("the definition compiles: {}", test_support::short(&faults)))
}

/// A laid-out version whose review T2 runs only until it has handed its work in.
fn handing() -> Compiled {
    let review = REVIEW_ONCE.replace("{cell}", "t2");
    staged_with_handed_in(
        "[]",
        &["text", "reviewed", "merged"],
        &[("T1", WRITE), ("T2", &review), ("M1", MERGE)],
    )
}

/// That version with its review renumbered to T3, which runs only until it has handed its work in as T3, and a new
/// T2, a check, before it.
fn handing_renumbered() -> Compiled {
    let review = REVIEW_ONCE.replace("{cell}", "t3");
    staged_with_handed_in(
        "[{ ids = { T2 = \"T3\" } }]",
        &["text", "reviewed", "checked", "merged"],
        &[("T1", WRITE), ("T2", CHECK), ("T3", &review), ("M1", MERGE)],
    )
}

/// The round of the work under way hands in these blocks, its one try having run on a model and said what its calls
/// came to: a round that is history.
fn measured(h: &mut H, work: WorkNumber, blocks: &[(&str, Option<&str>)]) {
    let (run, ..) = h.round(work);
    let on = engine::RanOn {
        program: "claude".to_string(),
        level: "1".to_string(),
        model: "opus".to_string(),
        effort: None,
        directory: None,
        account: None,
    };
    h.on(work, Event::Ran { run, attempt: 1, on });
    let measures = Measures {
        model_calls: 3,
        added: 100,
        ..Measures::default()
    };
    h.on(
        work,
        Event::Measured {
            run,
            attempt: 1,
            measures,
        },
    );
    h.hands_in(work, blocks);
}

/// The cell of each round of the history of the flow `staged`, in order, as the flow installed names it.
fn history_cells(h: &H) -> Vec<Option<String>> {
    (h.d().history("staged").iter())
        .map(|s| s.cell.as_ref().map(|c| c.to_string()))
        .collect()
}

/// The version a work is on, as the driver holds it.
fn version_of(h: &H, work: WorkNumber) -> String {
    let kept = h.d().work(work).expect("the work is there");
    kept.on.version().expect("the work is on a version kept").to_string()
}

/// The ids of the cells the work's runs started at, as the driver reads them.
fn ran_at(h: &H, work: WorkNumber) -> Vec<String> {
    let kept = h.d().work(work).expect("the work is there");
    (kept.work.records.started.iter()).map(|s| s.cell.to_string()).collect()
}

/// The policy of the lines' sessions under which a new session of a line would begin otherwise than the line's first
/// session began only on the version [`renumbered`] makes: the carriers say so of that session alone, and only where
/// they are asked with that version's flow.
fn changed_on_the_renumbered_version() -> driver::Policy {
    let renumbered = work::version_of(&renumbered().files).version;
    driver::Policy {
        samples: 1,
        program: Some("claude".to_string()),
        model_of: Box::new(|_, model| model.to_string()),
        new_session_at: Box::new(|_, _, _| None),
        model: Box::new(|_, _, _| Some("opus".to_string())),
        changed: Some(Box::new(move |flow, _, _, _, session| {
            session == 0 && work::version_of(&flow.files).version == renumbered
        })),
        warm: Default::default(),
    }
}

/// Why the engine refuses to start on these flows, over the store of the harness.
fn refused_on(h: &H, flows: Vec<Compiled>) -> Fault {
    match open_on_flows(&h.db, Plan::Never, flows, Time(h.clock)).0 {
        Ok(_) => panic!("the engine started"),
        Err(fault) => fault,
    }
}

// Acceptance 1 and 10: a work that ended stays on the version it ended on, which is never compiled again.
#[test]
fn a_work_that_merged_stays_ended_on_its_version_when_a_cell_follows_its_last_and_its_files_no_longer_compile() {
    let mut h = H::with(vec![first()]);
    let (_, work) = h.add_let_on(new_item("a", &[], "staged"));
    h.through(work);
    let version = version_of(&h, work);
    // Its version's files are made so that they no longer compile: nothing compiles a kept version again.
    let db = Connection::open(&h.db.path).expect("the database opens");
    db.execute("UPDATE flow_files SET text = 'not a flow'", [])
        .expect("the files are spoilt");
    let todos = h.install(vec![followed()]);
    assert!(todos.is_empty(), "{todos:?}");
    assert_eq!(h.decision(work), Decision::Ended(End::Merged));
    let kept = h.d().work(work).expect("the work is there");
    assert!(!kept.on.installed());
    assert_eq!(version_of(&h, work), version);
}

/// A version of the flow `staged` none of whose cells ends its work: the writer, then the keeping, told this task.
fn unending(task: &str) -> Compiled {
    let keep = KEEP.replace("{task}", task);
    let flow = "name = \"staged\"\norder = [\"T1\", \"K1\"]\n[limits]\nruns = 3\nreturns = 2\ncalls = 3\nleaves = 3\n";
    let parts = [
        ("lines/main.toml", ""),
        ("blocks/request.toml", "from = \"owner\"\n"),
        ("blocks/text.toml", "shown = true\n"),
        ("blocks/kept.toml", "shown = true\n"),
        START_BLOCK,
    ];
    compiled(flow, &parts, &[("T1", WRITE), ("K1", keep.as_str())])
}

// Reference: the design `the-architect-in-the-flow` (the work of a project's root never ends) and decision
// `a-work-that-ended-stays-on-its-version`. A work whose flow has no cell that ends it has not ended once its last cell
// has finished, on the version it ran on as much as on the one installed: another version installed, it is put on that
// one and goes on. Fails where the end is read from the last cell of the version's outline, which would leave the work
// on that version for good.
#[test]
fn a_work_whose_cells_end_nothing_is_put_on_the_version_installed_after_its_last_cell_finished() {
    let mut h = H::with(vec![unending("Keep the text.")]);
    let (_, work) = h.add_let_on(new_item("a", &[], "staged"));
    let version = version_of(&h, work);
    h.hands_in(work, &[("text", None)]);
    h.hands_in(work, &[("kept", None)]);
    assert!(
        !matches!(h.decision(work), Decision::Ended(_)),
        "{:?}",
        h.decision(work)
    );
    h.install(vec![unending("Keep the text as it now stands.")]);
    let kept = h.d().work(work).expect("the work is there");
    assert!(kept.on.installed(), "the work is put on the version installed");
    assert_ne!(version_of(&h, work), version);
    assert!(
        !matches!(h.decision(work), Decision::Ended(_)),
        "{:?}",
        h.decision(work)
    );
}

// A work that ended on a version no longer installed refuses what cannot have happened to it by its end alone, and the
// refusal, which leaves the work as it was, reads nothing of the store (the document of `step` in the crate's root): with
// the store failing at every call, the driver does not stop. Fails where such a refusal reads the work back from the
// store, whose failure then stops the driver.
#[test]
fn a_refusal_of_a_work_that_ended_on_a_version_not_installed_reads_nothing_of_the_store() {
    let mut h = H::with(vec![first()]);
    let (_, work) = h.add_let_on(new_item("a", &[], "staged"));
    h.through(work);
    h.install(vec![followed()]);
    assert!(!h.d().work(work).expect("the work is there").on.installed());
    h.arm(Plan::Fail {
        op: None,
        n: 1,
        on: true,
    });
    let returned = Event::Returned {
        run: RunId(99),
        came: Came::asks(vec![]),
        spent: Spent::NOTHING,
    };
    let got = h.refused(|d, now| d.happened(now, work, returned).map(drop));
    assert_eq!(refusal(got), engine::Refused::NoRoundUnderWay(RunId(99)));
    assert_eq!(h.ops(), Vec::<Op>::new(), "the refusal called the store");
}

// Acceptance 2: a work going on is put on the version installed, what it recorded read through the renumbering.
#[test]
fn a_work_going_on_is_put_on_the_version_installed_its_runs_read_as_the_cells_they_ran_at_there() {
    let mut h = H::with(vec![first()]);
    let (_, work) = h.add_let_on(new_item("a", &[], "staged"));
    h.hands_in(work, &[("text", None)]);
    assert_eq!(h.round(work).1, "T2");
    let todos = h.install(vec![renumbered()]);
    let kept = h.d().work(work).expect("the work is there");
    assert!(kept.on.installed());
    assert_eq!(ran_at(&h, work), ["T1", "T3"]);
    // The store keeps every name as recorded.
    let stored = h.reader.load(work).expect("the work loads");
    assert_eq!(stored.records.started[1].cell.as_str(), "T2");
    // The round under way is given again at the cell it is at now.
    let at = |t: &Todo| matches!(&t.effect, Effect::Round { cell, .. } if cell.as_str() == "T3");
    assert!(todos.iter().any(at), "{todos:?}");
    h.open_what_the_start_closed();
    h.hands_in(work, &[("reviewed", None)]);
    // The new T2 has no record, and runs.
    assert_eq!(h.round(work).1, "T2");
    // What the work used, kept as its steps went before and after the move, each round's session read on the version
    // the work was on as it began, is what a reading of every entry on those versions gives.
    let kept = h.d().work(work).expect("the work is there");
    let was_on = kept.was_on();
    let line_was = |cell: &decide::CellId, at: Seq| was_on.cell(cell, at);
    let mut whole = driver::history::Tally::default();
    whole.catch_up((None, 0), kept.work, (&|_| None, &line_was), &|_| None, &|_, model| {
        model.to_string()
    });
    let used = h.d().tally(work).expect("the work has a tally").used();
    assert_eq!(*used, *whole.used());
    assert!(used.rounds >= 2 && !used.sessions.is_empty(), "{used:?}");
}

// Acceptance 12: a work put on the version installed is asked, with that version's flow, whether a new session of each
// of its lines would begin otherwise than the line's session began, and a line of which the carriers say so begins one
// before the work's round under way is given again. The tests of sessions show that check on a work that did not move;
// this one fails where a moved work is asked with another flow, of another session, or not at all. Runs in memory in
// milliseconds.
#[test]
fn a_work_put_on_the_version_installed_begins_anew_a_line_whose_session_began_otherwise_before_its_round_goes_on() {
    let mut h = H::with_policy(vec![first()], SLOTS, Some(changed_on_the_renumbered_version));
    let (_, work) = h.add_let_on(new_item("a", &[], "staged"));
    h.hands_in(work, &[("text", None)]);
    assert_eq!(h.round(work).1, "T2");
    let kept = h.d().work(work).expect("the work is there");
    assert!(kept.work.sessions.is_empty(), "{:?}", kept.work.sessions);
    let todos = h.install(vec![renumbered()]);
    let kept = h.d().work(work).expect("the work is there");
    let moved = kept.work.flows.last().expect("the work was moved").at;
    let begun: Vec<(&str, bool)> = (kept.work.sessions.iter())
        .map(|s| (s.line.as_str(), matches!(s.why, Why::Changed { .. }) && s.at > moved))
        .collect();
    assert_eq!(begun, [("main", true)]);
    let at = |t: &Todo| matches!(&t.effect, Effect::Round { cell, .. } if cell.as_str() == "T3");
    assert!(todos.iter().any(at), "{todos:?}");
}

// Acceptance 17: the engine does not start on a table that would misread a version a work is on.
#[test]
fn the_engine_does_not_start_on_a_table_that_misreads_a_version_a_work_is_on() {
    let mut h = H::with(vec![renumbered()]);
    let (_, work) = h.add(new_item("a", &[], "staged"));
    let version = version_of(&h, work);
    // The renumbering the version holds is rewritten.
    let rewritten = staged(
        "[{ ids = { T2 = \"T4\" } }]",
        &["main"],
        &["text", "reviewed", "checked"],
        &[("T1", WRITE), ("T2", CHECK), ("T4", REVIEW), ("M1", MERGE)],
    );
    let Fault::EarlierIds {
        flow,
        version: of,
        works,
        why,
    } = refused_on(&h, vec![rewritten])
    else {
        panic!("another fault")
    };
    assert_eq!(
        (flow.as_str(), of.as_str(), works, *why),
        ("staged", version.as_str(), vec![work], Misread::Rewritten)
    );

    let mut h = H::with(vec![first()]);
    let (_, work) = h.add(new_item("a", &[], "staged"));
    // T1 is given the id T2 where a T2 stands still: two of the version's cells would read as one.
    let two = staged(
        "[{ ids = { T1 = \"T2\" } }]",
        &["main"],
        &["text", "reviewed"],
        &[("T1", WRITE), ("T2", REVIEW), ("M1", MERGE)],
    );
    let Fault::EarlierIds { works, why, .. } = refused_on(&h, vec![two]) else {
        panic!("another fault")
    };
    assert_eq!(works, [work]);
    assert_eq!(
        *why,
        Misread::TwoAsOne {
            cells: vec!["T1".into(), "T2".into()],
            reads_as: "T2".into()
        }
    );
    // T2 is gone with no renumbering taking it out: it would read as a cell the flow has not.
    let lost = staged("[]", &["main"], &["text"], &[("T1", WRITE), ("M1", MERGE_TEXT)]);
    let Fault::EarlierIds { why, .. } = refused_on(&h, vec![lost]) else {
        panic!("another fault")
    };
    assert_eq!(
        *why,
        Misread::Lost {
            cell: "T2".into(),
            reads_as: "T2".into()
        }
    );
}

// Acceptance 5: works kept before the versions are put on one at the first start, and a work added after is on the
// version installed from its first entry.
#[test]
fn a_work_kept_before_the_versions_is_put_on_none_where_it_ended_and_on_the_version_installed_otherwise() {
    let mut h = H::with(vec![first()]);
    let (_, merged) = h.add_let_on(new_item("a", &[], "staged"));
    h.through(merged);
    let (_, going) = h.add_let_on(new_item("b", &[], "staged"));
    // A work is added on the version installed, its first entry.
    let installed = version_of(&h, going);
    let flows = h.reader.load(going).expect("the work loads").flows;
    assert_eq!(flows.len(), 1);
    assert_eq!(
        (flows[0].at, flows[0].version.as_deref()),
        (Seq(0), Some(installed.as_str()))
    );
    // As kept before the versions: no work says which version it is on.
    let db = Connection::open(&h.db.path).expect("the database opens");
    db.execute("DELETE FROM on_flow", [])
        .expect("the entries are taken out");
    h.install(vec![first()]);
    let on = |h: &H, work| {
        h.reader
            .load(work)
            .expect("the work loads")
            .flows
            .last()
            .map(|on| on.version.clone())
    };
    assert_eq!(on(&h, merged), Some(None));
    assert_eq!(on(&h, going), Some(Some(installed.clone())));
    assert!(!h.d().work(merged).expect("the work is there").on.installed());
    // A later start with a cell after the last leaves the work on no version ended.
    h.install(vec![followed()]);
    assert_eq!(h.decision(merged), Decision::Ended(End::Merged));
    assert!(h.d().work(going).expect("the work is there").on.installed());
}

// Acceptance 6: a work reopened is put on the version installed, its records read through the renumberings since its
// version, or as recorded where it was on none.
#[test]
fn a_work_reopened_on_an_earlier_version_or_on_none_is_put_on_the_version_installed() {
    let mut h = H::with(vec![first()]);
    // Each ran at T1, and was at T2 as it was cancelled.
    let (earlier, on_earlier) = h.add_let_on(new_item("a", &[], "staged"));
    h.hands_in(on_earlier, &[("text", None)]);
    let (unkept, on_none) = h.add_let_on(new_item("b", &[], "staged"));
    h.hands_in(on_none, &[("text", None)]);
    for (item, work) in [(earlier, on_earlier), (unkept, on_none)] {
        let (run, ..) = h.round(work);
        h.changes(vec![(item, Asked::Cancel)]).expect("the item is cancelled");
        // The round under way, stopped, ends, and the work lets go of what it held.
        let spent = h.spent();
        let came = Came::default();
        let todos = h.on(work, Event::Returned { run, came, spent });
        h.released(todos);
    }
    let db = Connection::open(&h.db.path).expect("the database opens");
    db.execute("UPDATE on_flow SET version = NULL WHERE work = ?1", [on_none.0])
        .expect("the work is put on none");
    h.install(vec![renumbered()]);
    for work in [on_earlier, on_none] {
        assert!(!h.d().work(work).expect("the work is there").on.installed());
        assert_eq!(h.decision(work), Decision::Ended(End::Cancelled));
    }
    for item in [earlier, unkept] {
        h.changes(vec![(item, Asked::Reopen)]).expect("the item is reopened");
    }
    let installed = version_of(&h, on_earlier);
    // What the work on the earlier version recorded reads through the renumbering; what the work on none recorded, as
    // recorded, the nearest reading there is.
    assert_eq!(ran_at(&h, on_earlier)[..2], ["T1", "T3"]);
    assert_eq!(ran_at(&h, on_none)[..2], ["T1", "T2"]);
    for work in [on_earlier, on_none] {
        assert!(h.d().work(work).expect("the work is there").on.installed());
        let stored = h.reader.load(work).expect("the work loads");
        assert_eq!(
            stored.flows.last().and_then(|on| on.version.clone()),
            Some(installed.clone())
        );
    }
}

// Acceptance 13: a work keeps what its time went to as it ends, and a later install leaves it as it was.
#[test]
fn a_work_that_ends_keeps_what_its_time_went_to_which_a_later_install_leaves_as_it_was() {
    let mut h = H::with(vec![first()]);
    let (_, work) = h.add_let_on(new_item("a", &[], "staged"));
    h.through(work);
    let kept = h.d().work(work).expect("the work is there").work.kept_time.clone();
    assert_eq!(kept.len(), 1, "kept once, as it ended");
    assert!(!kept[0].stretches.is_empty());
    assert!(
        kept[0].separated,
        "what is kept now tells a wait for a slot apart from the others"
    );
    h.install(vec![followed()]);
    assert_eq!(h.d().work(work).expect("the work is there").work.kept_time, kept);
}

// A work cancelled as its round runs has not ended while that round is being stopped, and keeps what its time went to
// only once that round, stopped, has come back, so that what it keeps reaches the round's end; kept at the cancel, it
// would stop there. Runs in memory in milliseconds.
#[test]
fn a_work_cancelled_as_its_round_runs_keeps_what_its_time_went_to_once_the_round_has_come_back() {
    let mut h = H::with(vec![first()]);
    let (item, work) = h.add_let_on(new_item("a", &[], "staged"));
    let (run, ..) = h.round(work);
    h.changes(vec![(item, Asked::Cancel)]).expect("the item is cancelled");
    assert!(
        matches!(h.decision(work), Decision::Busy { .. }),
        "{:?}",
        h.decision(work)
    );
    let kept = |h: &H| h.d().work(work).expect("the work is there").work.kept_time.clone();
    assert!(kept(&h).is_empty(), "nothing is kept while the round is still stopping");
    let back = h.now();
    let returned = Event::Returned {
        run,
        came: Came::default(),
        spent: h.spent(),
    };
    let Outcome::Done(todos) = h.try_on(back, work, returned) else {
        panic!("the driver stopped")
    };
    h.released(todos);
    assert_eq!(h.decision(work), Decision::Ended(End::Cancelled));
    let kept = kept(&h);
    assert_eq!(kept.len(), 1, "kept once, as the round came back");
    assert_eq!(kept[0].stretches.iter().map(|s| s.until).max(), Some(back));
}

// A cell a work ran at, which the version it is on has taken out since, is read as the version the work was on before
// has it, so that whoever shows the work can title it; the version installed has no such cell. Fails where the cell
// taken out is looked for in the version the work is on alone, or in no version the work passed through. Runs in memory
// in milliseconds.
#[test]
fn a_cell_taken_out_since_a_work_ran_at_it_is_read_as_the_version_it_ran_on_has_it() {
    let mut h = H::with(vec![first()]);
    let (item, work) = h.add_let_on(new_item("a", &[], "staged"));
    h.hands_in(work, &[("text", None)]);
    let (run, ..) = h.round(work);
    h.changes(vec![(item, Asked::Cancel)]).expect("the item is cancelled");
    let spent = h.spent();
    let todos = h.on(
        work,
        Event::Returned {
            run,
            came: Came::default(),
            spent,
        },
    );
    h.released(todos);
    h.install(vec![shortened()]);
    h.changes(vec![(item, Asked::Reopen)]).expect("the item is reopened");
    assert_eq!(ran_at(&h, work)[..2], ["T1", "T2@1"]);
    let kept = h.d().work(work).expect("the work is there");
    assert!(kept.on.installed());
    let taken_out: decide::CellId = "T2@1".into();
    assert!(
        kept.cell(&taken_out).is_none(),
        "the version installed has no such cell"
    );
    let was = kept.came_from(&taken_out).expect("the cell taken out is read");
    assert_eq!(
        (was.id.as_str(), was.title.as_str(), was.line.as_deref(), was.agent),
        ("T2", "Review", Some("main"), true)
    );
}

// What every work shares is read from the works on an earlier version too, each by the outline of its own version: a
// usage limit met by a work that has ended on one still holds its account once another version is installed. Fails
// where a work no flow decides is left out of the shared waits. Runs in memory in milliseconds.
#[test]
fn a_usage_limit_met_by_a_work_that_ended_on_an_earlier_version_still_stands() {
    let mut h = H::with(vec![first()]);
    let (item, a) = h.add_let_on(new_item("a", &[], "staged"));
    let (_, b) = h.add_let_on(new_item("b", &[], "staged"));
    h.add_account("first");
    h.take_account("first");
    h.ran_under(a, "first");
    h.ran_under(b, "first");
    let resets = Time(h.clock + 3_600_000);
    let (run, ..) = h.round(a);
    let spent = h.spent();
    let failed = Event::Failed {
        run,
        why: "You've hit your limit".to_string(),
        failure: decide::run::Failure::UsageLimit,
        resets: Some(resets),
        hindrance: None,
        spent,
        stopped_after_ms: None,
    };
    h.on(a, failed);
    let (_, todos) = h.changes(vec![(item, Asked::Cancel)]).expect("the item is cancelled");
    h.released(todos);
    assert_eq!(h.decision(a), Decision::Ended(End::Cancelled));
    let limit = h.d().limits().get("first").copied().expect("the limit stands");
    assert_eq!(limit.resets, Some(resets));
    h.install(vec![followed()]);
    assert!(!h.d().work(a).expect("the work is there").on.installed());
    assert_eq!(h.d().limits().get("first"), Some(&limit));
    assert!(h.d().outage().expect("the wait stands").holds());
}

// Acceptance 4: a round counts in the history of the cell it is on the version installed, read through the
// renumberings since its own version; a round of a cell taken out since, or of a work on no version, counts in the
// flow's history alone.
#[test]
fn a_round_counts_in_the_history_of_the_cell_it_is_now_and_one_of_no_cell_there_in_the_flows_alone() {
    let mut h = H::with(vec![first()]);
    let mut works = Vec::new();
    for title in ["a", "b"] {
        let (_, work) = h.add_let_on(new_item(title, &[], "staged"));
        measured(&mut h, work, &[("text", None)]);
        measured(&mut h, work, &[("reviewed", None)]);
        h.through(work);
        works.push(work);
    }
    let t = |id: &str| Some(id.to_string());
    assert_eq!(history_cells(&h), [t("T1"), t("T2"), t("T1"), t("T2")]);
    // The second work is put on no version, as one kept before the versions that had ended.
    let db = Connection::open(&h.db.path).expect("the database opens");
    db.execute("UPDATE on_flow SET version = NULL WHERE work = ?1", [works[1].0])
        .expect("the work is put on none");
    h.install(vec![renumbered()]);
    assert_eq!(history_cells(&h), [t("T1"), t("T3"), None, None]);
    h.install(vec![shortened()]);
    assert_eq!(history_cells(&h), [t("T1"), None, None, None]);
}

// Acceptance 2: a datum the engine made for a cell follows its cell through a move, so that a condition on it reads on
// the version installed as it read on the version the work was on.
#[test]
fn a_datum_made_for_a_cell_follows_its_cell_through_the_renumbering_and_its_condition_reads_as_it_did() {
    let mut h = H::with(vec![handing()]);
    let (_, work) = h.add_let_on(new_item("a", &[], "staged"));
    h.hands_in(work, &[("text", None)]);
    assert_eq!(h.round(work).1, "T2");
    // The owner asks for more while the review is under way, so that the writer runs again once it has handed in.
    h.on(work, wrote("request", Outsider::Person, None));
    h.hands_in(work, &[("reviewed", None)]);
    assert_eq!(h.round(work).1, "T1");
    h.install(vec![handing_renumbered()]);
    let kept = h.d().work(work).expect("the work is there");
    let says_yes = |name: &str| {
        (kept.work.records.written.iter()).any(|w| w.block == BlockId::from(name) && w.value.as_deref() == Some("yes"))
    };
    assert!(says_yes("t3_handed_in"), "the review's datum reads as T3's");
    assert!(!says_yes("t2_handed_in"), "the check has handed nothing in");
    // The store keeps the datum as it was written.
    let stored = h.reader.load(work).expect("the work loads");
    assert!((stored.records.written.iter()).any(|w| w.block == BlockId::from("t2_handed_in")));
    h.open_what_the_start_closed();
    h.hands_in(work, &[("text", None)]);
    // The check, which has no record, runs on the new text.
    assert_eq!(h.round(work).1, "T2");
    h.hands_in(work, &[("checked", None)]);
    // The review handed its work in as T2, so it does not run again on the new text: the merge comes next.
    assert_eq!(h.round(work).1, "M1");
}

// A work moved at two starts in turn reads what it recorded on each version through the renumberings after that
// version's own, and only those: what it recorded on the first through both, what it recorded on the second through the
// second alone (decision `a-move-is-read-through-the-renumberings`). Fails where the moves kept in the store are not
// read as the work loads, or where a move is read from a version other than the one the work was on before it: the
// check, recorded at T2 of the second version, would then read as T4. Runs in memory in milliseconds.
#[test]
fn a_work_moved_at_two_starts_reads_what_it_recorded_on_each_version_through_the_renumberings_after_that_version() {
    let mut h = H::with(vec![first()]);
    let (_, work) = h.add_let_on(new_item("a", &[], "staged"));
    h.hands_in(work, &[("text", None)]);
    assert_eq!(h.round(work).1, "T2");
    h.install(vec![renumbered()]);
    h.open_what_the_start_closed();
    h.hands_in(work, &[("reviewed", None)]);
    // The check, new on the second version, runs at its T2.
    assert_eq!(h.round(work).1, "T2");
    assert_eq!(ran_at(&h, work), ["T1", "T3", "T2"]);
    let todos = h.install(vec![renumbered_twice()]);
    assert!(h.d().work(work).expect("the work is there").on.installed());
    // The review, recorded at T2 of the first version, reads as T4; the check, recorded at T2 of the second, as T2.
    assert_eq!(ran_at(&h, work), ["T1", "T4", "T2"]);
    let stored = h.reader.load(work).expect("the work loads");
    let recorded: Vec<&str> = stored.records.started.iter().map(|s| s.cell.as_str()).collect();
    assert_eq!(recorded, ["T1", "T2", "T2"], "the store keeps every name as recorded");
    assert_eq!(stored.flows.len(), 3, "added on the first version, moved twice");
    // The check's round under way is given again at the cell it is at now.
    let at = |t: &Todo| matches!(&t.effect, Effect::Round { cell, .. } if cell.as_str() == "T2");
    assert!(todos.iter().any(at), "{todos:?}");
    h.open_what_the_start_closed();
    h.hands_in(work, &[("checked", None)]);
    // The proofing, new at T3, has no record and runs on what the check wrote.
    assert_eq!(h.round(work).1, "T3");
}

// The start check reads every version a work is on, one a work ended on too, whose cells are read through the table
// installed wherever the work is shown and counted. Fails where only the works the start moves are checked. Runs in
// memory in milliseconds.
#[test]
fn the_engine_does_not_start_on_a_table_that_misreads_the_version_a_work_ended_on() {
    let mut h = H::with(vec![first()]);
    let (_, work) = h.add_let_on(new_item("a", &[], "staged"));
    h.through(work);
    let version = version_of(&h, work);
    h.install(vec![followed()]);
    assert!(!h.d().work(work).expect("the work is there").on.installed());
    // T1 is given the id T2 where a T2 stands still: the merged work's T1 and T2 would read as one.
    let two = staged(
        "[{ ids = { T1 = \"T2\" } }]",
        &["main"],
        &["text", "reviewed"],
        &[("T1", WRITE), ("T2", REVIEW), ("M1", MERGE)],
    );
    let Fault::EarlierIds {
        flow,
        version: of,
        works,
        why,
    } = refused_on(&h, vec![two])
    else {
        panic!("another fault")
    };
    assert_eq!(
        (flow.as_str(), of.as_str(), works),
        ("staged", version.as_str(), vec![work])
    );
    assert_eq!(
        *why,
        Misread::TwoAsOne {
            cells: vec!["T1".into(), "T2".into()],
            reads_as: "T2".into()
        }
    );
}

/// A work of the flow `staged` on its first version, handed in the text and at its review T2, then put on
/// [`renumbered`], where the review is T3, and let on again: what it recorded reads at T3 there.
fn moved_to_the_renumbered_version() -> (H, WorkNumber) {
    let mut h = H::with(vec![first()]);
    let (_, work) = h.add_let_on(new_item("a", &[], "staged"));
    h.hands_in(work, &[("text", None)]);
    assert_eq!(h.round(work).1, "T2");
    h.install(vec![renumbered()]);
    h.open_what_the_start_closed();
    assert_eq!(ran_at(&h, work), ["T1", "T3"]);
    (h, work)
}

// What the store keeps is every name as recorded, and the work in memory reads it through the moves (decision
// `a-move-is-read-through-the-renumberings`): where a save is not taken as the work was held, the work is brought to
// what the store keeps and read through them again. Fails where the work comes back reading T2, the name it was
// recorded under, for the review it now is at T3: the harness's check of every call finds the driver's work and the
// store's, read through the moves, to differ. Runs in memory in milliseconds.
#[test]
fn a_save_the_store_did_not_take_leaves_a_moved_work_read_through_its_moves() {
    let (mut h, work) = moved_to_the_renumbered_version();
    h.arm(Plan::Diverge { n: 1 });
    let now = h.now();
    let event = Event::Paused {
        by: Pauser::Person,
        why: Some("Wait for me.".to_string()),
        waits_for: Vec::new(),
        batch: None,
    };
    let got = h
        .dm()
        .happened(now, work, event)
        .expect_err("the store did not take it");
    assert_eq!(got, Failed::Unsaved(divergence()));
    assert_eq!(ran_at(&h, work), ["T1", "T3"]);
    h.check();
}

// The pause the engine puts on a work whose save was not taken is itself kept through a store that may not take it, and
// the work is then held at fault as the store keeps it: that work too is read through its moves. Fails where it is
// held reading the names it was recorded under. Runs in memory in milliseconds.
#[test]
fn a_moved_work_whose_pause_the_store_did_not_take_is_held_at_fault_read_through_its_moves() {
    let (mut h, work) = moved_to_the_renumbered_version();
    let old = h.d().revision(work);
    assert!(
        !h.d()
            .attention()
            .unwrap()
            .iter()
            .any(|line| line.heed == (driver::attention::Heed::Fault { work }))
    );
    h.arm(Plan::Diverge { n: 1 });
    let now = h.now();
    h.dm()
        .pause_unsaved(now, work, &divergence(), "engine")
        .expect("the driver goes on");
    let hold = h.d().fault_hold(work).expect("the driver stopped the work");
    assert_eq!(
        (hold.since, &hold.cause),
        (now, &Some(driver::FaultCause::Unsaved(divergence())))
    );
    assert_ne!(h.d().revision(work), old);
    assert!(
        h.d()
            .attention()
            .unwrap()
            .iter()
            .any(|line| { line.heed == (driver::attention::Heed::Fault { work }) && line.since == now })
    );
    assert_eq!(ran_at(&h, work), ["T1", "T3"]);
    // The work held is the work the store keeps, read through its moves.
    let held = h.d().work(work).expect("the work is there");
    let mut stored = h.reader.load(work).expect("the work loads");
    stored.read_through(&held.work.readings);
    assert_eq!(&stored, held.work);
}

// A work cancelled, whose round has come back, has ended and is let go of by the engine once the carrier says so; where
// the engine starts again on another version of its flow in between, it stays on the version it ended on, and is asked
// again to be let go of, takes the word that it is, and takes no more asking for it. What the owner asks of it, a pause,
// is refused for its end whatever version it ended on, and the engine's own adds nothing (decision
// `a-work-that-ended-stays-on-its-version`). Fails where the work is not asked to be let go of at the start, where the
// word that it is is refused, or where it is asked again after. Runs in memory in milliseconds.
#[test]
fn a_work_that_ended_on_an_earlier_version_before_it_was_let_go_of_is_asked_to_be_after_a_start_and_takes_the_word() {
    let mut h = H::with(vec![first()]);
    let (item, work) = h.add_let_on(new_item("a", &[], "staged"));
    h.hands_in(work, &[("text", None)]);
    let (run, ..) = h.round(work);
    h.changes(vec![(item, Asked::Cancel)]).expect("the item is cancelled");
    let spent = h.spent();
    let todos = h.on(
        work,
        Event::Returned {
            run,
            came: Came::default(),
            spent,
        },
    );
    let release = |t: &Todo| t.work == work && matches!(t.effect, Effect::Release { end: End::Cancelled });
    assert!(todos.iter().any(release), "{todos:?}");
    let todos = h.install(vec![followed()]);
    assert!(!h.d().work(work).expect("the work is there").on.installed());
    assert!(todos.iter().any(release), "{todos:?}");
    let owner = Event::Paused {
        by: Pauser::Person,
        why: Some("Wait for me.".to_string()),
        waits_for: Vec::new(),
        batch: None,
    };
    let got = h.refused(|d, now| d.happened(now, work, owner).map(drop));
    assert_eq!(refusal(got), engine::Refused::HasEnded(End::Cancelled));
    let engine = Event::Paused {
        by: Pauser::Engine,
        why: Some("The engine says.".to_string()),
        waits_for: Vec::new(),
        batch: None,
    };
    assert_eq!(h.on(work, engine), Vec::<Todo>::new());
    assert!(h.on(work, Event::Released).is_empty());
    assert!(
        !h.install(vec![followed()]).iter().any(release),
        "asked again to be let go of after it was"
    );
}

// What a work's time went to is kept as it ends and kept again as it ends again once it has been reopened, and a start
// keeps nothing more of a work that has kept it (decision `a-work-keeps-what-its-time-went-to`). Fails where a start
// keeps it again, where a work reopened and ended again keeps none, or where the first is kept over. Runs in memory in
// milliseconds.
#[test]
fn a_work_reopened_and_ended_again_keeps_what_its_time_went_to_once_more_and_a_start_keeps_none_besides() {
    let mut h = H::with(vec![first()]);
    let (item, work) = h.add_let_on(new_item("a", &[], "staged"));
    let (run, ..) = h.round(work);
    h.changes(vec![(item, Asked::Cancel)]).expect("the item is cancelled");
    let spent = h.spent();
    let todos = h.on(
        work,
        Event::Returned {
            run,
            came: Came::default(),
            spent,
        },
    );
    h.released(todos);
    let kept = |h: &H| h.d().work(work).expect("the work is there").work.kept_time.clone();
    let first_time = kept(&h);
    assert_eq!(first_time.len(), 1);
    h.install(vec![first()]);
    assert_eq!(kept(&h), first_time, "a start kept it again");
    h.changes(vec![(item, Asked::Reopen)]).expect("the item is reopened");
    assert_eq!(kept(&h), first_time, "a work reopened keeps nothing until it ends");
    let (_, todos) = h
        .changes(vec![(item, Asked::Cancel)])
        .expect("the item is cancelled again");
    h.released(todos);
    assert_eq!(h.decision(work), Decision::Ended(End::Cancelled));
    let again = kept(&h);
    assert_eq!(again.len(), 2, "kept once more as it ended again");
    assert_eq!(again[0], first_time[0]);
    h.install(vec![first()]);
    assert_eq!(kept(&h), again, "a start kept it again");
}

/// The second version of a flow whose review is renamed in its title: a version [`renumbered`] makes into the third.
fn re_reviewed() -> Compiled {
    let review = REVIEW.replace("title = \"Review\"", "title = \"Second review\"");
    staged(
        "[{ ids = { T2 = \"T3\" } }]",
        &["main"],
        &["text", "reviewed", "checked"],
        &[("T1", WRITE), ("T2", CHECK), ("T3", &review), ("M1", MERGE)],
    )
}

/// The third version: the review T3 is taken out, the merge taking the text as it is written.
fn without_the_review() -> Compiled {
    staged(
        "[{ ids = { T2 = \"T3\" } }, { taken_out = [\"T3\"] }]",
        &["main"],
        &["text", "checked"],
        &[("T1", WRITE), ("T2", CHECK), ("M1", MERGE_TEXT)],
    )
}

// A cell a work ran at that no version has since is read as the latest version the work passed through that had it
// has it, and the versions it passed through are known as the engine starts again, from the moves the store kept
// (decision `a-move-is-read-through-the-renumberings`). The review of the first version, T2 there, is the review of the
// second, T3, under a title of its own, and is taken out by the third: it is read as the second has it, titled so, and
// is so after a start. Fails where the first version is taken for it, or where the versions passed through are not read
// at the start. Runs in memory in milliseconds.
#[test]
fn a_cell_taken_out_is_read_as_the_latest_version_the_work_passed_through_has_it_also_after_a_start() {
    let mut h = H::with(vec![first()]);
    let (item, work) = h.add_let_on(new_item("a", &[], "staged"));
    h.hands_in(work, &[("text", None)]);
    assert_eq!(h.round(work).1, "T2");
    // It ends on each version in turn, and is reopened on the next installed.
    let end_and_reopen = |h: &mut H, flows: Vec<Compiled>| {
        let (_, todos) = h.changes(vec![(item, Asked::Cancel)]).expect("the item is cancelled");
        h.released(todos);
        h.install(flows);
        assert!(!h.d().work(work).expect("the work is there").on.installed());
        h.changes(vec![(item, Asked::Reopen)]).expect("the item is reopened");
    };
    let (run, ..) = h.round(work);
    h.changes(vec![(item, Asked::Cancel)]).expect("the item is cancelled");
    let spent = h.spent();
    let todos = h.on(
        work,
        Event::Returned {
            run,
            came: Came::default(),
            spent,
        },
    );
    h.released(todos);
    h.install(vec![re_reviewed()]);
    h.changes(vec![(item, Asked::Reopen)]).expect("the item is reopened");
    assert_eq!(ran_at(&h, work), ["T1", "T3"]);
    end_and_reopen(&mut h, vec![without_the_review()]);
    let ran = ran_at(&h, work);
    assert_eq!(ran[0], "T1");
    let taken_out: decide::CellId = ran[1].as_str().into();
    assert!(taken_out.as_str().contains('@'), "the review is taken out: {ran:?}");
    for start in 0..2 {
        if start == 1 {
            h.install(vec![without_the_review()]);
        }
        let kept = h.d().work(work).expect("the work is there");
        assert_eq!(kept.passed.len(), 2, "start {start}");
        let was = kept.came_from(&taken_out).expect("the cell taken out is read");
        assert_eq!(
            (was.id.as_str(), was.title.as_str()),
            ("T3", "Second review"),
            "start {start}"
        );
    }
}

// The start that moves the works is a series of calls of the store, and the process may stop after any of them
// (principle `effects-known-as-done`): the start after it, on the same flows, finds each work moved once and none
// twice, and reads what each recorded through its move. A call that only reads leaves the store as the call before it
// left it, so the start is cut after each call that writes, on a copy of one store each, and the start that is not cut
// stands for the cut before the first write. Fails where a work is moved twice, or a move that was kept is not read, by
// the start after it. Runs in memory in tens of milliseconds in all: the store is built once and copied for each cut.
#[test]
fn a_start_that_stopped_after_any_call_of_the_store_while_it_moved_the_works_is_finished_by_the_next() {
    let mut h = H::with(vec![first()]);
    let (_, a) = h.add_let_on(new_item("a", &[], "staged"));
    h.hands_in(a, &[("text", None)]);
    let (_, b) = h.add_let_on(new_item("b", &[], "staged"));
    h.driver = None;
    let clock = Time(h.clock);
    let source = Connection::open(&h.db.path).expect("the database opens");
    let copy_of_the_store = || {
        let copy = Db::new();
        let at = copy.path.to_str().expect("the path is text");
        source.execute("VACUUM INTO ?1", [at]).expect("the store is copied");
        copy
    };
    // What the start after a cut, or the start that is not cut, leaves: each work moved once and none twice, and what
    // `a` recorded read through its move.
    let moved_once = |db: &Db, driver: &Driver, at: &str| {
        let reader = db.open();
        for work in [a, b] {
            let moves = reader.load(work).expect("the work loads").flows.len();
            assert_eq!(moves, 2, "{at}: the work {work:?} was added and moved once");
            assert!(driver.work(work).expect("the work is there").on.installed());
        }
        let kept = driver.work(a).expect("the work is there");
        let ran: Vec<String> = (kept.work.records.started.iter()).map(|s| s.cell.to_string()).collect();
        assert_eq!(ran, ["T1", "T3"], "{at}");
    };
    // The start that is not cut, whose calls tell which write: it is also the start after a cut before its first write.
    let whole = copy_of_the_store();
    let (opened, calls) = open_on_flows(&whole, Plan::Never, vec![renumbered()], clock);
    let (driver, _) = opened.expect("the start opens");
    moved_once(&whole, &driver, "no cut");
    let ops = calls.lock().expect("the calls are noted").ops.clone();
    let writes = |op: &Op| matches!(op, Op::Add | Op::Change | Op::Save | Op::Scope | Op::PullClosing);
    let cuts: Vec<usize> = (ops.iter().enumerate())
        .filter(|(_, op)| writes(op))
        .map(|(call, _)| call + 1)
        .collect();
    assert!(!cuts.is_empty(), "the start made no call that writes: {ops:?}");
    for cut in cuts {
        let copy = copy_of_the_store();
        let (opened, _) = open_on_flows(&copy, Plan::DieAfter { n: cut }, vec![renumbered()], clock);
        drop(opened);
        let (again, _) = open_on_flows(&copy, Plan::Never, vec![renumbered()], clock);
        let (driver, _) = again.expect("the start after it opens");
        moved_once(&copy, &driver, &format!("cut after call {cut}"));
    }
}

// A start refuses a work on a version the store does not keep, and a version whose outline cannot be read, and writes
// no move for the works it was to move: the refusal comes before any is moved. Fails where either is let go, or a work
// is moved before the refusal. Runs in memory in milliseconds.
#[test]
fn a_start_refuses_a_version_that_is_not_kept_or_whose_outline_cannot_be_read_and_moves_no_work() {
    let mut h = H::with(vec![first()]);
    let (_, work) = h.add_let_on(new_item("a", &[], "staged"));
    h.hands_in(work, &[("text", None)]);
    let (_, other) = h.add_let_on(new_item("b", &[], "staged"));
    let before = version_of(&h, work);
    h.install(vec![renumbered()]);
    // Both works are on the second version, the first of them having been moved there from `before`.
    let moves = |h: &H, work| h.reader.load(work).expect("the work loads").flows.len();
    assert_eq!((moves(&h, work), moves(&h, other)), (2, 2));
    let db = Connection::open(&h.db.path).expect("the database opens");
    // The store holds each move to a version kept; the test takes the version out from under them, as a store that lost
    // it would hold them.
    db.execute_batch("PRAGMA foreign_keys = OFF")
        .expect("the keys are not held");
    db.execute(
        "UPDATE flows SET outline = 'not an outline' WHERE version = ?1",
        [&before],
    )
    .expect("the outline is spoilt");
    match refused_on(&h, vec![renumbered()]) {
        Fault::Outline { version, .. } => assert_eq!(version, before),
        other => panic!("another fault: {other:?}"),
    }
    db.execute("DELETE FROM flows WHERE version = ?1", [&before])
        .expect("the version is taken out");
    match refused_on(&h, vec![renumbered()]) {
        Fault::NoSuchVersion { work: of, version } => assert_eq!((of, version), (work, before)),
        other => panic!("another fault: {other:?}"),
    }
    assert_eq!(
        (moves(&h, work), moves(&h, other)),
        (2, 2),
        "a refused start moved a work"
    );
}

// The files of the version installed are kept, each under the digest of its text, and the version under the digest of
// those, so that a version is read back from them whatever the code is then (decision
// `a-version-is-kept-as-its-files-and-its-outline`). Fails where a file is kept under another text or another digest.
#[test]
fn the_files_of_the_version_installed_are_kept_each_under_the_digest_of_its_text() {
    let flow = first();
    let files = flow.files.clone();
    let h = H::with(vec![flow]);
    let db = Connection::open(&h.db.path).expect("the database opens");
    let mut texts = db
        .prepare("SELECT digest, text FROM flow_files")
        .expect("the files are read");
    let kept: BTreeMap<String, String> = texts
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))
        .expect("the files are read")
        .collect::<Result<_, _>>()
        .expect("the files are read");
    for (path, text) in &files {
        assert_eq!(kept.get(&work::digest(text)), Some(text), "{path}");
    }
    let (version, listed): (String, String) = db
        .query_row("SELECT version, files FROM flows WHERE name = 'staged'", [], |row| {
            Ok((row.get(0)?, row.get(1)?))
        })
        .expect("the version is read");
    let made = work::version_of(&files);
    assert_eq!(version, made.version);
    for (path, digest) in &made.files {
        assert!(
            listed.contains(&format!("\"{path}\":\"{digest}\"")),
            "{path} is not listed: {listed}"
        );
    }
}

// A work kept before the versions were, ended outside the engine, is read as that: it ended on none kept, and the end
// is the one the records say, not a merge by the engine nor a cancel. Fails where it reads as merged. Runs in memory in
// milliseconds.
#[test]
fn a_work_kept_before_the_versions_that_was_ended_as_merged_outside_the_engine_reads_so() {
    let mut h = H::with(vec![first()]);
    let (item, work) = h.add(new_item("a", &[], "staged"));
    let (_, todos) = h
        .changes(vec![(item, Asked::MergedOutside(9))])
        .expect("the item is ended");
    h.released(todos);
    assert_eq!(h.decision(work), Decision::Ended(End::MergedOutside));
    let db = Connection::open(&h.db.path).expect("the database opens");
    db.execute("DELETE FROM on_flow", [])
        .expect("the entries are taken out");
    // The first start reads the work once by the flow installed, and puts it on none; the next reads it from that move,
    // by its records alone.
    for start in 0..2 {
        h.install(vec![first()]);
        let kept = h.d().work(work).expect("the work is there");
        assert!(!kept.on.installed(), "start {start}");
        assert_eq!(kept.on.end(), Some(End::MergedOutside), "start {start}");
        assert_eq!(h.decision(work), Decision::Ended(End::MergedOutside), "start {start}");
    }
    let moves = h.reader.load(work).expect("the work loads").flows;
    assert_eq!(moves.len(), 1, "a start moved the work again");
    assert_eq!(moves[0].version, None);
}

#[test]
fn an_upgrade_at_the_first_review_installs_reach_before_the_first_walk() {
    let old = staged(
        "[]",
        &["main"],
        &["text", "reviewed"],
        &[("I1", WRITE), ("T1", REVIEW), ("M1", MERGE)],
    );
    let mut h = H::with(vec![old]);
    let (_, work) = h.add_let_on(new_item("a", &[], "staged"));
    let now = h.now();
    h.dm().ask_to_stop(now, false, store::OnRestart::GoOn).unwrap();
    h.hands_in(work, &[("text", None)]);
    h.driver = None;

    let mut available = has();
    available.sources.insert("reach_declaration".into());
    available.acts.insert("reach".into());
    let source = flow::Source {
        flow:
            "name = 'staged'\norder = ['I1','I4','T1','M1']\n[limits]\nruns = 3\nreturns = 2\ncalls = 3\nleaves = 3\n"
                .into(),
        files: beside_with(&[
            START_BLOCK,
            RUNNING_BLOCK,
            ("lines/main.toml", ""),
            ("blocks/request.toml", "from = 'owner'"),
            ("blocks/text.toml", "shown = true"),
            ("blocks/reviewed.toml", "shown = true"),
            ("blocks/merged.toml", "shown = true"),
            ("blocks/failure.toml", "shown = true"),
            ("blocks/rule.toml", "from = 'reach_declaration'"),
            (
                "tests/declared.toml",
                "says = 'Reach is declared'\nkind = 'all_content'\nreads = ['rule']",
            ),
            (&flow::act_file("reach"), ""),
        ]),
        cells: test_support::texts(&[
            ("I1", WRITE),
            (
                "I4",
                "title = 'Reach'\nkind = 'engine'\nact = 'reach'\nwhen = { test = 'declared' }\nwatches = ['text','rule']\noutputs = ['failure']",
            ),
            ("T1", REVIEW),
            ("M1", MERGE),
        ]),
    };
    let upgraded = flow::compile(&source, &available).unwrap();
    let read = store::DeclarationReading {
        project: PROJECT.into(),
        commit: "aaaaaaa".into(),
        start: true,
        unusable: None,
        text: Some(format!(
            "{}\n[ci.fast]\nworkflow = 'fast.yml'\nrunners = ['github']\ntoo_long = '5m'\n\
        [pull_request]\nmerge_method = 'merge'\ndelete_branch = true\nbatches = true\n\
        [ci.full]\nworkflows = ['ci.yml']\nrunners = ['github']\ntoo_long = '2h'",
            include_str!("../../../../flow/tests/declaration/wf-agents.toml")
        )),
    };
    let launch = driver::Launch::new("test", &["claude", "codex"]).with_declarations(&[read]);
    let (_, todos) = Driver::open(
        Box::new(h.db.open()),
        with_homes(vec![upgraded]),
        h.slots.clone(),
        None,
        Time(h.clock),
        launch,
    )
    .unwrap();
    assert_eq!(rounds(&todos), [(work, "I4".into(), 1)]);
}
