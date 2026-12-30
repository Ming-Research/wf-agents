//! What is kept of a version of a flow for reading a work on it later: its outline, made from the compiled flow, read
//! back as kept, a part an outline kept before lacks reading as absent; and how a work's records read on a later
//! version, through the renumberings after the one it was recorded on (decision
//! `a-version-is-kept-as-its-files-and-its-outline`).

use std::collections::BTreeMap;
use std::path::Path;

use decide::{BlockId, CellId};
use flow::outline::{Outline, OutlinedCell, OutlinedLine, taken_out};
use flow::{CardEntry, CardPart, Compiled, Has, Renumbering, reading};

/// The engineer's flow as the repository defines it, compiled against what the engine has for it.
fn engineer() -> Compiled {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../flow/engineer");
    let source = flow::read(&dir).expect("the engineer's flow is read");
    let names = |names: &[&str]| names.iter().map(|n| n.to_string()).collect();
    let has = Has {
        sources: names(&[
            "completion_hold",
            "reach_declaration",
            "answer",
            "asked",
            "dependencies",
            "handed_in",
            "main",
            "start",
            "running",
            "head",
            "test_times",
            "expected_files",
            "protected_reasons",
            "ahead",
            "precheck",
            "lot",
            "merge_mode",
            "batch_return",
            "merge_first",
            "fork_runs",
            "test_runs",
            "tree",
            "conversation",
        ]),
        acts: names(&[
            "start",
            "check",
            "mergeable",
            "enter",
            "reach",
            "ahead",
            "precheck",
            "landable",
            "merge",
            "deliver",
            "prepare_completion",
            "check_completion",
            "complete_unchanged",
        ]),
        tools: names(&["fork", "item_text", "query", "run_tests", "version", "conversation"]),
        system: names(&["guide", "constitution", "tree_rules", "how_you_work_here"]),
        ..Default::default()
    };
    flow::compile(&source, &has).expect("the engineer's flow compiles")
}

/// An outline of no cells, with this table of earlier ids and the data each cell has its own of the engineer's flow
/// makes.
fn tabled(earlier_ids: Vec<Renumbering>) -> Outline {
    Outline {
        name: "engineer".into(),
        cells: Vec::new(),
        lines: Vec::new(),
        groups: Vec::new(),
        card: Vec::new(),
        earlier_ids,
        own: vec!["{cell}_handed_in".into(), "{cell}_questions".into()],
        from: BTreeMap::new(),
        root: None,
        page: BTreeMap::new(),
    }
}

fn renumbering(ids: &[(&str, &str)], taken: &[&str]) -> Renumbering {
    Renumbering {
        ids: (ids.iter())
            .map(|(a, b)| (CellId::from(*a), CellId::from(*b)))
            .collect(),
        taken_out: taken.iter().map(|id| CellId::from(*id)).collect(),
    }
}

fn pairs<T: From<&'static str> + Ord>(pairs: &[(&'static str, &'static str)]) -> BTreeMap<T, T> {
    pairs.iter().map(|(a, b)| (T::from(*a), T::from(*b))).collect()
}

#[test]
fn the_engineer_s_outline_holds_each_cell_in_order_with_what_reading_a_work_on_it_needs() {
    let flow = engineer();
    let outline = Outline::of(&flow);
    let ids: Vec<&str> = outline.cells.iter().map(|c| c.id.as_str()).collect();
    assert_eq!(
        ids,
        [
            "S1", "R0", "R1", "R2", "D1", "D2", "P1", "P2", "Q1", "Q2", "I1", "I2", "I3", "I4", "T1", "T2", "T3", "T4",
            "D3", "T5", "T6", "M1", "M2", "E1", "M3", "M4", "M5", "M6", "M7"
        ]
    );
    let cell = |id: &str| outline.cell(&CellId::from(id)).expect("the cell is outlined");
    assert_eq!(cell("T2").title, "Test review");
    assert_eq!(cell("T4").title, "Adversarial testing");
    assert!(cell("I1").agent && cell("I1").line.as_deref() == Some("engineer"));
    assert!(!cell("M1").agent && cell("M1").line.is_none());
    // The look at whether the work merges is an act of the engine's after the implementation, which it tells what it
    // found, and takes no turn of the project, so that it runs while the check waits for its own.
    let spec_of = |id: &str| flow.cells.iter().find(|s| s.id.as_str() == id).expect("the cell");
    let (look, implementation, check) = (spec_of("I2"), spec_of("I1"), spec_of("M5"));
    assert_eq!(look.act.as_deref(), Some("mergeable"));
    assert!(!look.takes_turn && check.takes_turn, "only the check takes the turn");
    assert_eq!(
        look.watches.iter().map(|w| w.name.as_str()).collect::<Vec<_>>(),
        ["head", "main"]
    );
    assert!(
        look.must_write.is_empty(),
        "the look writes only where it finds something"
    );
    // The look at whether the commit the check passed lands is an act of the engine's between the check and the merge,
    // which sends the work back to the check by a block the check watches, and takes no turn: it continues the check's.
    let (landing, merge) = (spec_of("M6"), spec_of("M7"));
    assert_eq!(landing.act.as_deref(), Some("landable"));
    assert_eq!(merge.act.as_deref(), Some("merge"));
    assert!(
        !landing.takes_turn && merge.takes_turn,
        "only the check and the merge take the turn"
    );
    assert_eq!(
        landing.watches.iter().map(|w| w.name.as_str()).collect::<Vec<_>>(),
        ["checked", "main"]
    );
    assert!(
        check.watches.iter().any(|w| w.name == "not_landed"),
        "the check runs again on what the look found"
    );
    assert!(
        implementation.watches.iter().any(|w| w.name == "mergeable_found"),
        "the implementation mends what the look found"
    );
    // What a cell is given, watches and reads is the compiled flow's.
    let spec = flow.cells.iter().find(|s| s.id.as_str() == "T2").expect("T2");
    let t2: &OutlinedCell = cell("T2");
    assert_eq!(t2.given.len(), spec.given.len());
    assert_eq!(
        t2.watches.iter().map(|w| w.name.as_str()).collect::<Vec<_>>(),
        [
            "change",
            "test_review",
            "code_reviewer_agent_messages",
            "expected_files"
        ]
    );
    assert_eq!(
        t2.reads.iter().map(|r| r.name.as_str()).collect::<Vec<_>>(),
        [
            "plan",
            "background",
            "tree",
            "tree_entries",
            "test_times",
            "test_runs",
            "fork_runs",
            "code_reviewer_fyi_messages",
            "needs_testing"
        ]
    );
    // The tests' times are read where the change and its tests are written and judged, and watched by no cell: what the
    // engine writes of them as a run reports them runs none.
    let reads_times = |id: &str| cell(id).reads.iter().any(|r| r.name == "test_times");
    assert!(reads_times("I1") && reads_times("T2"));
    assert!(
        (outline.cells.iter()).all(|c| c.watches.iter().all(|w| w.name != "test_times")),
        "no cell watches the tests' times"
    );
    // The calls of `run_tests` are read by the test review alone, and watched by no cell: what the engine writes of
    // them as a call ends runs none.
    let reads_runs = |id: &str| cell(id).reads.iter().any(|r| r.name == "test_runs");
    assert!(reads_runs("T2"));
    // The changed files of the project's expected values run the test review alone, and no cell reads them without
    // watching them.
    let watches = |id: &str, block: &str| cell(id).watches.iter().any(|w| w.name == block);
    assert!(watches("T2", "expected_files") && !watches("T1", "expected_files") && !watches("T3", "expected_files"));
    assert!(watches("T1", "protected_reasons") && !watches("T2", "protected_reasons"));
    assert!(
        (outline.cells.iter()).all(|c| c.reads.iter().all(|r| r.name != "expected_files")),
        "no cell reads the changed expected files without watching them"
    );
    // A version for each call, of which the latest five are given, so that a work of many calls does not give the
    // review more than an agent's program takes; the earlier ones are read by `version` or `query`. Fails where a datum
    // of the calls is given whole again, or is no record of entries, which the kind needs.
    let kind_of = |block: &str| (t2.given.iter()).find(|g| g.block.as_str() == block).map(|g| g.kind);
    let five = std::num::NonZeroU32::new(5).expect("five is not zero");
    for block in ["test_runs", "fork_runs"] {
        assert_eq!(
            kind_of(block),
            Some(flow::InputKind::LatestEntries(five)),
            "{block}: the latest five calls"
        );
        assert!(
            flow.flow.adds_entries(&BlockId::from(block)),
            "{block}: each call is an entry beside those before it"
        );
    }
    assert!(
        (outline.cells.iter())
            .filter(|c| c.id.as_str() != "T2")
            .all(|c| !reads_runs(c.id.as_str())),
        "no other cell reads the calls of `run_tests`"
    );
    assert!(
        (outline.cells.iter()).all(|c| c.watches.iter().all(|w| w.name != "test_runs")),
        "no cell watches the calls of `run_tests`"
    );
    // No cell has words of its own: the owner speaks to a line through its owner messages.
    assert!(outline.cells.iter().all(|c| c.words.is_none()));
    // A cell that may ask has questions of its own, of which the owner's answers are versions; a review has none.
    assert_eq!(cell("I1").questions, Some(BlockId::from("i1_questions")));
    assert!(cell("T1").questions.is_none());
    // Where each datum written from outside the work comes from, as its file says, and none for what a cell writes.
    let from = |block: &str| outline.from.get(&BlockId::from(block)).map(String::as_str);
    assert_eq!(from("background"), Some("owner"));
    assert_eq!(from("engineer_owner_messages"), Some("conversation"));
    assert_eq!(from("i1_questions"), Some("answer"));
    assert_eq!(from("test_times"), Some("test_times"));
    assert_eq!(from("test_runs"), Some("test_runs"));
    assert_eq!(from("expected_files"), Some("expected_files"));
    assert_eq!(from("plan_owner"), None);
    // Each line by its name; the groups, the card, the table and the data made for a cell.
    let lines: Vec<&str> = outline.lines.iter().map(|l| l.name.as_str()).collect();
    assert_eq!(
        lines,
        [
            "code_reviewer",
            "deep_researcher",
            "engineer",
            "plan_reviewer",
            "tester"
        ]
    );
    // A line's agents only read where its file says so, as a fork of one of its sessions must know.
    let reads_only = |name: &str| {
        (outline.lines.iter())
            .find(|l| l.name == name)
            .and_then(|l| l.reads_only)
    };
    assert_eq!(
        (reads_only("code_reviewer"), reads_only("engineer")),
        (Some(true), Some(false))
    );
    let groups: Vec<&str> = outline.groups.iter().map(|g| g.name.as_str()).collect();
    assert_eq!(groups, ["change", "plan"]);
    assert_eq!(
        outline.card,
        [
            CardEntry::Datum(BlockId::from("background")),
            CardEntry::Datum(BlockId::from("plan_owner"))
        ]
    );
    assert_eq!(
        outline.earlier_ids,
        [
            renumbering(&[("M2", "M3")], &[]),
            renumbering(&[("M1", "M3"), ("M2", "M4"), ("M3", "M5")], &[]),
            renumbering(&[("M3", "M4"), ("M4", "M5"), ("M5", "M6")], &[]),
            renumbering(&[("M4", "M5"), ("M5", "M6"), ("M6", "M7")], &[])
        ]
    );
    assert_eq!(outline.own, ["{cell}_handed_in", "{cell}_questions"]);
    // The merge and the completion without changes alone end a work, as their acts' files say, and every other cell
    // says that it does not; of the two, only the completion names the output its proof is written to. The engineer's
    // items stand under others, at no root.
    assert_eq!(outline.ending(), [CellId::from("M2"), CellId::from("M7")]);
    assert_eq!(outline.completing(), [CellId::from("M2")]);
    assert_eq!(cell("M2").completion_proof, Some(BlockId::from("completion_proof")));
    assert_eq!(cell("M7").completion_proof, None);
    for not_ending in ["M1", "M4", "M5", "M6"] {
        assert_eq!(cell(not_ending).ends, Some(false), "{not_ending}");
    }
    assert!(outline.root.is_none());
    // Kept as JSON, it reads back as it was.
    let kept = serde_json::to_string(&outline).expect("the outline is written");
    assert_eq!(serde_json::from_str::<Outline>(&kept).expect("and read"), outline);
}

#[test]
fn a_work_s_records_read_through_each_renumbering_after_the_one_they_were_recorded_on_in_turn() {
    // T2 moved to T4, a new T2 standing where it was; then T4 moved to T5 and T3 was taken out.
    let to = tabled(vec![
        renumbering(&[("T2", "T4")], &[]),
        renumbering(&[("T4", "T5")], &["T3"]),
    ]);
    // Recorded before both: T2 reads as T5, T3 as the cell taken out at the second, and their data follow.
    let read = reading(&to, 0);
    assert_eq!(read.cells, pairs(&[("T2", "T5"), ("T3", "T3@2"), ("T4", "T5")]));
    assert_eq!(read.cell(&CellId::from("T3")), taken_out(&CellId::from("T3"), 2));
    assert_eq!(
        read.block(&BlockId::from("t2_handed_in")),
        BlockId::from("t5_handed_in")
    );
    assert_eq!(
        read.block(&BlockId::from("t3_questions")),
        BlockId::from("t3@2_questions")
    );
    assert!(read.renames(&BlockId::from("t2_questions")));
    // A datum made for no cell, and a cell no renumbering moved, read as recorded.
    assert!(!read.renames(&BlockId::from("plan_owner")));
    assert_eq!(read.cell(&CellId::from("I1")), CellId::from("I1"));
    // Recorded on the version that held the first renumbering already: only the second is read through.
    let read = reading(&to, 1);
    assert_eq!(read.cells, pairs(&[("T3", "T3@2"), ("T4", "T5")]));
    assert_eq!(read.blocks.get(&BlockId::from("t2_handed_in")), None);
    // Recorded on the version installed: nothing reads otherwise.
    assert!(reading(&to, 2).is_empty());
}

#[test]
fn an_outline_kept_before_a_part_was_added_reads_with_that_part_absent() {
    // The outline kept as the first version of its form, checked in so that a change of the form that would not read it
    // fails here.
    let kept = include_str!("../outline/kept.json");
    let outline: Outline = serde_json::from_str(kept).expect("the outline kept reads with today's reader");
    assert_eq!(outline.ending(), [CellId::from("M1")]);
    assert!(outline.root.is_none());
    // Its card, kept as names before a card could name a part, reads as data.
    assert_eq!(
        outline.card,
        [
            CardEntry::Datum(BlockId::from("background")),
            CardEntry::Datum(BlockId::from("plan_owner"))
        ]
    );
    let cell = outline.cell(&CellId::from("R1")).expect("R1");
    assert_eq!(cell.title, "Initial research");
    assert_eq!(cell.words.as_ref().map(|w| w.block.as_str()), Some("r1_words"));
    // A cell with no part but its id, title, line and whether an agent runs it reads with each other part absent.
    let bare: OutlinedCell =
        serde_json::from_str(r#"{"id": "M1", "title": "Merge", "line": null, "agent": false}"#).expect("it reads");
    assert!(bare.given.is_empty() && bare.watches.is_empty() && bare.reads.is_empty() && bare.words.is_none());
    assert!(bare.questions.is_none() && bare.ends.is_none());
    let bare: Outline = serde_json::from_str(r#"{"name": "engineer", "cells": []}"#).expect("it reads");
    assert!(bare.lines.is_empty() && bare.earlier_ids.is_empty() && bare.own.is_empty() && bare.card.is_empty());
    assert!(bare.from.is_empty() && bare.root.is_none() && bare.page.is_empty());
    // A line kept with its name alone reads with whether its agents only read not known, and as compacted: no line
    // said otherwise before lines could.
    let line: OutlinedLine = serde_json::from_str(r#"{"name": "engineer"}"#).expect("it reads");
    assert_eq!(line.reads_only, None);
    assert!(!line.anew_at_limit);
}

// The card is kept as the names the flow writes, a datum by its name and a part by its mark and word, so that the card
// of an outline is kept alike before and after a card could name a part. Read back, a marked name is the part again,
// and a marked name that is no part is refused rather than read as a datum. Fails where a part is kept in another form
// than its name, reads back as a datum, or an unknown part reads at all.
#[test]
fn an_outline_keeps_its_card_as_the_names_the_flow_writes() {
    let mut outline = tabled(Vec::new());
    outline.card = vec![
        CardEntry::Datum(BlockId::from("background")),
        CardEntry::Part(CardPart::Talk),
    ];
    let kept = serde_json::to_value(&outline).expect("the outline is written");
    assert_eq!(kept["card"], serde_json::json!(["background", "@talk"]));
    let read: Outline = serde_json::from_value(kept).expect("and read");
    assert_eq!(read.card, outline.card);
    let unknown = serde_json::from_str::<Outline>(r#"{"name": "engineer", "cells": [], "card": ["@later"]}"#);
    assert!(unknown.is_err(), "a marked name that is no part reads");
}

// A section of the card is kept as its table, beside the names, and read back the same; a card kept as names alone, as
// every outline was before cards named sections, reads as it did. Fails where a section is kept as a name, loses its
// data or its fold, or a card of names reads otherwise.
#[test]
fn an_outline_keeps_a_section_of_its_card_as_its_table() {
    let mut outline = tabled(Vec::new());
    outline.card = vec![
        CardEntry::Part(CardPart::Talk),
        CardEntry::Section(flow::CardSection {
            title: "Policy".to_string(),
            data: vec![BlockId::from("policy"), BlockId::from("policy_draft")],
            folded: true,
        }),
        CardEntry::Datum(BlockId::from("notes")),
    ];
    let kept = serde_json::to_value(&outline).expect("the outline is written");
    assert_eq!(
        kept["card"],
        serde_json::json!(["@talk", {"title": "Policy", "data": ["policy", "policy_draft"], "folded": true}, "notes"])
    );
    let read: Outline = serde_json::from_value(kept).expect("and read");
    assert_eq!(read.card, outline.card);
    let names: Outline = serde_json::from_str(r#"{"name": "engineer", "cells": [], "card": ["background", "@talk"]}"#)
        .expect("a card of names reads");
    assert_eq!(
        names.card,
        [
            CardEntry::Datum(BlockId::from("background")),
            CardEntry::Part(CardPart::Talk)
        ]
    );
}

// A card kept while it could name what the work does now and every round it ran, parts the page shows no more, reads
// each of those names as naming nothing, and the rest as it was kept, so that the work it was kept for still reads;
// what the work did is a part. Fails where a kept outline that names a part shown no more is refused, or the name is
// read as a datum.
#[test]
fn an_outline_kept_while_its_card_named_parts_shown_no_more_reads_them_as_naming_nothing() {
    let kept = r#"{"name": "architect", "cells": [], "card": ["@now", "@rounds", "policy", "@did", "@talk"]}"#;
    let outline: Outline = serde_json::from_str(kept).expect("an outline that names a part shown no more reads");
    assert_eq!(
        outline.card,
        [
            CardEntry::Datum(BlockId::from("policy")),
            CardEntry::Part(CardPart::Did),
            CardEntry::Part(CardPart::Talk)
        ]
    );
    assert_eq!(CardPart::named("@now"), None);
    assert_eq!(CardPart::named("@rounds"), None);
}

// A version kept before its cells said whether a finished run of them ends a work ran as the engine then read every
// flow: its last cell ended the work. It is read so still, whatever its last cell is (principle the-past-as-it-ran). A
// version kept since says it of each cell, and is read by what it says: by the cell it marks, wherever that stands, and
// by none where it marks none, so that its work never ends by a run. Fails where an outline with no mark is read as
// ending nowhere, or one with marks is read by its last cell.
#[test]
fn an_outline_kept_before_cells_said_whether_they_end_a_work_reads_its_last_cell_as_ending_and_a_later_one_its_marks() {
    let bare = |id: &str, ends: Option<bool>| OutlinedCell {
        ends,
        completes: false,
        completion_proof: None,
        ..serde_json::from_str(&format!(
            r#"{{"id": "{id}", "title": "{id}", "line": null, "agent": true}}"#
        ))
        .expect("a cell reads")
    };
    let outline = |cells: Vec<OutlinedCell>| Outline {
        cells,
        ..serde_json::from_str(r#"{"name": "kept", "cells": []}"#).expect("an outline reads")
    };
    let unmarked = outline(vec![bare("A1", None), bare("K1", None)]);
    assert_eq!(unmarked.ending(), [CellId::from("K1")]);
    let marked = outline(vec![bare("A1", Some(true)), bare("K1", Some(false))]);
    assert_eq!(marked.ending(), [CellId::from("A1")]);
    let never = outline(vec![bare("A1", Some(false)), bare("K1", Some(false))]);
    assert_eq!(never.ending(), Vec::<CellId>::new());
    // Kept as JSON and read back, a mark of no end stays one: it is not taken for an outline kept before marks.
    let kept = serde_json::to_string(&never).expect("the outline is written");
    let read: Outline = serde_json::from_str(&kept).expect("and read");
    assert_eq!(read.ending(), Vec::<CellId>::new());
}

// The three reviews of the change are cells of one line that only reads, so that they share a session and none of them
// can change the work; the adversarial testing runs on a line of its own.
#[test]
fn the_three_reviews_of_the_change_share_one_line_that_only_reads_and_the_adversarial_testing_has_its_own() {
    let compiled = engineer();
    let cell =
        |id: &str| (compiled.cells.iter().find(|c| c.id.as_str() == id)).unwrap_or_else(|| panic!("the cell {id}"));
    for id in ["T1", "T2", "T3"] {
        assert_eq!(cell(id).line.as_deref(), Some("code_reviewer"), "{id}");
        assert!(cell(id).reads_only, "{id} may change the work");
    }
    let testing = cell("T4");
    assert!(testing.line.is_some(), "the adversarial testing has a line");
    assert_ne!(testing.line.as_deref(), Some("code_reviewer"));
}
