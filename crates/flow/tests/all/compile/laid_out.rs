//! A flow laid out one thing to a file, read with what it may use beside the flows. A thing is named by its file, and a
//! second file of one name is refused; the engine's own data a flow names are its blocks; a line names only its sets of
//! rules; and each fault is in the file of the thing it is about.

use decide::BlockId;
use flow::FaultKind::*;
use flow::{FLOW_FILE, Fault, FaultKind, Has, Texts};

use crate::support::{at, compiled, edit, faults, faults_with, has, set, unknown_key, unreadable, valid};

fn twice(name: &str) -> FaultKind {
    Twice { name: name.to_string() }
}

fn defined_twice(name: &str, also: &str) -> FaultKind {
    DefinedTwice {
        name: name.to_string(),
        also: also.to_string(),
    }
}

#[test]
fn the_engine_s_own_data_a_flow_names_are_its_blocks_as_defined_beside_the_flows() {
    let source = edit(
        valid(),
        FLOW_FILE,
        "data = [\"request\", \"main\"]",
        "data = [\"request\", \"main\", \"notes\"]",
    );
    let compiled = compiled(&source);
    let notes = &compiled.blocks[&BlockId::from("notes")];
    assert_eq!(notes.what.as_deref(), Some("What the owner notes for the work."));
    assert_eq!(notes.words.as_deref(), Some("`notes`: your notes beside the owner's."));
    assert_eq!(notes.shape, None);
    assert!(notes.writers.people && notes.readers.shown);
    // A datum beside the flows that a flow does not name is none of its blocks.
    assert!(
        !crate::support::compiled(&valid())
            .blocks
            .contains_key(&BlockId::from("notes"))
    );
}

#[test]
fn a_datum_the_flow_names_that_is_not_beside_the_flows_named_twice_or_defined_by_the_flow_as_well_is_refused() {
    let source = edit(
        valid(),
        FLOW_FILE,
        "data = [\"request\", \"main\"]",
        "data = [\"request\", \"ghost\", \"request\", \"main\"]",
    );
    assert_eq!(
        faults(&source),
        [
            at(FLOW_FILE, "data[1]", NoSuchData { name: "ghost".into() }),
            at(FLOW_FILE, "data[2]", twice("request")),
        ]
    );
    let source = set(valid(), "blocks/request.toml", "from = \"owner\"");
    assert_eq!(
        faults(&source),
        [at(
            FLOW_FILE,
            "data[0]",
            defined_twice("request", "blocks/request.toml")
        )]
    );
}

#[test]
fn whether_a_datum_of_the_engine_s_is_written_and_read_is_the_flow_s_and_its_shape_is_its_own_file_s() {
    let source = edit(
        valid(),
        FLOW_FILE,
        "data = [\"request\", \"main\"]",
        "data = [\"request\", \"main\", \"unused\"]",
    );
    let source = set(source, "../data/unused.toml", "from = \"owner\"\nvalues = []");
    assert_eq!(
        faults(&source),
        [
            at(FLOW_FILE, "data[2]", NoReader { block: "unused".into() }),
            at("../data/unused.toml", "values", ValuesEmpty),
        ]
    );
}

#[test]
fn who_writes_a_block_from_outside_the_cells_is_said_by_from_the_owner_or_a_source_the_engine_has() {
    let compiled = compiled(&valid());
    let opinions = &compiled.blocks[&BlockId::from("opinions")];
    assert!(opinions.writers.people && opinions.writers.outside.is_none());
    let main = &compiled.blocks[&BlockId::from("main")];
    assert!(!main.writers.people);
    assert_eq!(main.writers.outside.as_deref(), Some("main"));
    // A source the engine does not have is refused where `from` names it.
    let source = edit(valid(), "blocks/check/ci.toml", "values", "from = \"mirror\"\nvalues");
    let what = UnknownSource {
        block: "ci".into(),
        source: "mirror".into(),
    };
    assert_eq!(faults(&source), [at("blocks/check/ci.toml", "from", what)]);
    // `people` and `outside` are no fields of a block: who writes it is said by `from` alone.
    unknown_key(
        &edit(valid(), "blocks/comments.toml", "from = \"owner\"", "people = true"),
        "blocks/comments.toml",
        "people",
    );
    unknown_key(
        &set(valid(), "../data/main.toml", "outside = \"main\""),
        "../data/main.toml",
        "outside",
    );
}

// A datum of the engine's has the shape its file gives what a cell writes of it.
#[test]
fn a_datum_of_the_engine_s_has_the_shape_its_file_gives_it() {
    let source = edit(
        valid(),
        FLOW_FILE,
        "data = [\"request\", \"main\"]",
        "data = [\"request\", \"main\", \"tally\"]",
    );
    let compiled = compiled(&source);
    let tally = &compiled.blocks[&BlockId::from("tally")];
    let Some(flow::Shape(shape)) = &tally.shape else {
        panic!("the tally has a shape of its own");
    };
    assert_eq!(shape["type"].as_str(), Some("array"));
}

#[test]
fn a_second_file_of_one_name_is_refused_on_the_second_naming_the_first() {
    // A block, wherever in `blocks/` it is.
    let source = set(valid(), "blocks/other/plan.toml", "");
    assert_eq!(
        faults(&source),
        [at(
            "blocks/plan.toml",
            "",
            defined_twice("plan", "blocks/other/plan.toml")
        )]
    );
    // A datum of the engine's.
    let source = set(valid(), "../data/more/request.toml", "from = \"owner\"");
    assert_eq!(
        faults(&source),
        [at(
            "../data/request.toml",
            "",
            defined_twice("request", "../data/more/request.toml")
        )]
    );
}

#[test]
fn a_line_names_only_the_sets_of_rules_beside_the_flows_each_once_and_none_of_the_engine_s_parts() {
    let source = set(valid(), "lines/engineer.toml", "rules = [\"engineering\", \"general\"]");
    let compiled = compiled(&source);
    let system = |id: &str| {
        let cell = compiled.cells.iter().find(|c| c.id.as_str() == id).expect("the cell");
        cell.system.clone()
    };
    for id in ["plan", "design", "answer"] {
        assert_eq!(system(id), ["engineering", "general"], "{id}");
    }
    assert_eq!(system("judge"), Vec::<String>::new());

    let source = set(
        valid(),
        "lines/review.toml",
        "rules = [\"style\", \"guide\", \"general\", \"general\"]",
    );
    let at_rules = |i: usize, what| at("lines/review.toml", &format!("rules[{i}]"), what);
    assert_eq!(
        faults(&source),
        [
            at_rules(0, NoSuchRules { name: "style".into() }),
            at_rules(1, EnginePart { name: "guide".into() }),
            at_rules(3, twice("general")),
        ]
    );
    // Which parts are the engine's is the engine's to say: where it places none, `guide` is a set the flow lacks.
    let places_none = Has {
        system: Default::default(),
        ..has()
    };
    let at_guide = at("lines/review.toml", "rules[1]", NoSuchRules { name: "guide".into() });
    assert!(faults_with(&source, &places_none).contains(&at_guide));
}

// A line names the kinds of the design tree's entries whose files its system prompt holds whole by their names in
// `tree.toml` beside the flows, each once; the compiled line keeps them in the order named, and a line that names none
// has none. Where nothing beside the flows names the kinds, a line that names one names one there is not.
#[test]
fn a_line_names_only_the_kinds_of_the_design_trees_entries_beside_the_flows_each_once() {
    let source = set(
        valid(),
        "lines/engineer.toml",
        "entry_kinds = [\"principle\", \"decision\"]",
    );
    let compiled = compiled(&source);
    assert_eq!(compiled.lines["engineer"].entry_kinds, ["principle", "decision"]);
    assert_eq!(compiled.lines["review"].entry_kinds, Vec::<String>::new());

    let source = set(
        valid(),
        "lines/review.toml",
        "entry_kinds = [\"principle\", \"rule\", \"principle\"]",
    );
    let at_kinds = |i: usize, what| at("lines/review.toml", &format!("entry_kinds[{i}]"), what);
    assert_eq!(
        faults(&source),
        [
            at_kinds(1, NoSuchEntryKind { name: "rule".into() }),
            at_kinds(2, twice("principle")),
        ]
    );
    let mut without = set(valid(), "lines/review.toml", "entry_kinds = [\"principle\"]");
    without.files.remove(&flow::tree_file());
    assert_eq!(
        faults(&without),
        [at_kinds(
            0,
            NoSuchEntryKind {
                name: "principle".into()
            }
        )]
    );
}

// The set of rules the architect keeps a project's items by is one a line may take, as the repository's `rules.toml`
// beside the flows names it.
#[test]
fn a_line_may_take_the_architects_rules() {
    let source = set(valid(), "lines/review.toml", "rules = [\"general\", \"architect\"]");
    let compiled = compiled(&source);
    let judge = compiled
        .cells
        .iter()
        .find(|c| c.id.as_str() == "judge")
        .expect("the cell");
    assert_eq!(judge.system, ["general", "architect"]);
}

#[test]
fn each_fault_is_in_the_file_of_the_thing_it_is_about_flow_toml_first_then_the_cells_in_order_then_the_rest() {
    let source = edit(valid(), "tests/may_merge.toml", "reads = [\"ci\"]", "reads = []");
    let source = edit(
        source,
        "cells/judge.toml",
        "watches = [\"plan\"]",
        "watches = [\"plan\", \"ghost\"]",
    );
    let source = edit(source, FLOW_FILE, "calls = 40", "calls = 0");
    let source = edit(
        source,
        "blocks/judging/opinions.toml",
        "from = \"owner\"",
        "from = \"owner\"\nnote = true\nvalues = [\"a\"]",
    );
    let source = set(
        source,
        "cells/extra.toml",
        "title = \"Extra\"\nkind = \"engine\"\nact = \"check\"",
    );
    assert_eq!(
        faults(&source),
        [
            at(FLOW_FILE, "limits.calls", LimitOutOfRange { value: 0 }),
            at("cells/judge.toml", "watches[1]", NoSuchBlock { block: "ghost".into() }),
            at(
                "blocks/judging/opinions.toml",
                "note",
                NoteIsAChoice {
                    block: "opinions".into()
                }
            ),
            at("cells/extra.toml", "", NotInOrder { cell: "extra".into() }),
            at(
                "tests/may_merge.toml",
                "reads",
                ReadsEmpty {
                    test: "may_merge".into()
                }
            ),
        ]
    );
}

#[test]
fn a_file_that_cannot_be_read_is_reported_by_its_path() {
    unreadable(&set(valid(), "cells/judge.toml", "title = "), "cells/judge.toml");
    unknown_key(
        &edit(valid(), "blocks/check/ci.toml", "values", "look = \"prose\"\nvalues"),
        "blocks/check/ci.toml",
        "look",
    );
    // A block's own shape is a table of the form's, never a word.
    let message = unreadable(
        &edit(valid(), "blocks/check/ci.toml", "values", "shape = \"prose\"\nvalues"),
        "blocks/check/ci.toml",
    );
    assert!(message.contains("shape"), "{message}");
    unknown_key(
        &set(valid(), "../data/main.toml", "from = \"main\"\nwhen = \"now\""),
        "../data/main.toml",
        "when",
    );
    // A line names its rules, not the parts of its system prompt.
    unknown_key(
        &set(valid(), "lines/review.toml", "system = [\"general\"]"),
        "lines/review.toml",
        "system",
    );
    // The `flow.toml` holds no line, block or test.
    for table in ["blocks.plan", "lines.engineer", "tests.may_merge"] {
        let source = edit(valid(), FLOW_FILE, "[limits]", &format!("[{table}]\n\n[limits]"));
        unknown_key(&source, FLOW_FILE, table.split('.').next().unwrap());
    }
}

#[test]
fn only_the_files_that_cannot_be_read_are_reported_when_one_cannot() {
    let source = set(valid(), "tests/may_merge.toml", "says = ");
    let source = edit(
        source,
        "cells/judge.toml",
        "watches = [\"plan\"]",
        "watches = [\"ghost\"]",
    );
    let files: Vec<String> = faults(&source).into_iter().map(|f: Fault| f.file).collect();
    assert_eq!(files, ["tests/may_merge.toml"]);
}

#[test]
fn what_a_source_of_the_engine_s_writes_into_a_block_is_compiled_text_by_text_in_the_order_written() {
    let main = "from = \"main\"\n\n[writes]\ntext = \"Main is at {head}.\"\nafter = \"then\"\n";
    let source = set(valid(), "../data/main.toml", main);
    let request = "from = \"owner\"\n\n[writes]\nz = \"last\"\na = \"first\"\n";
    let source = set(source, "../data/request.toml", request);
    let compiled = compiled(&source);
    let texts = |pairs: &[(&str, &str)]| Texts(pairs.iter().map(|(n, t)| (n.to_string(), t.to_string())).collect());
    assert_eq!(
        compiled.blocks[&BlockId::from("main")].writes,
        texts(&[("text", "Main is at {head}."), ("after", "then")])
    );
    // The order is the file's, not that of the names.
    assert_eq!(
        compiled.blocks[&BlockId::from("request")].writes,
        texts(&[("z", "last"), ("a", "first")])
    );
    assert_eq!(compiled.blocks[&BlockId::from("plan")].writes, Texts::default());
}
