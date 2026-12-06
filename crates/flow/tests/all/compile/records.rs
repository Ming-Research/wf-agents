//! How what a source outside the work writes of a block is read: whether each version is an entry beside those before
//! it, a record of entries (`records_entries`), and whether a new version is the owner turning to the cells it runs
//! (`interrupts`). The block's file says each, and no list of sources in the compiler does (principle
//! engine-knows-no-cell).

use flow::FaultKind::*;

use crate::support::{at, compiled, edit, faults, set, valid};

/// The file of the small flow's datum of main, which the source `main` writes.
const MAIN: &str = "../data/main.toml";

/// The small flow with its answering cell given main as its latest three entries, beside what it watches.
fn main_as_latest_entries(source: flow::Source) -> flow::Source {
    let file = "cells/answer.toml";
    let source = edit(
        source,
        file,
        "outputs = [\"reply\"]",
        "reads = [\"main\"]\noutputs = [\"reply\"]",
    );
    edit(
        source,
        file,
        "plan = \"last_and_latest\"",
        "plan = \"last_and_latest\"\nmain = { latest_entries = 3 }",
    )
}

// A block a source writes is a record of entries, and turns to the cells it runs, only where its file says so: main,
// whose file says neither, is neither, and is refused as the latest entries of a cell; its file saying both, it is
// both, and the flow that gives it as the latest entries compiles. Fails where the compiler takes either from the
// block's source, or leaves out what the file says.
#[test]
fn a_block_a_source_writes_is_a_record_and_turns_to_the_cells_only_where_its_file_says_so() {
    let main = "main".into();
    let plain = compiled(&valid());
    assert!(!plain.flow.adds_entries(&main), "main is a record");
    assert!(!plain.flow.interrupts(&main), "main turns to the cells");
    let what = NotARecord {
        block: "main".to_string(),
    };
    assert_eq!(
        faults(&main_as_latest_entries(valid())),
        [at("cells/answer.toml", "kinds.main", what)]
    );

    let said = edit(
        valid(),
        MAIN,
        "from = \"main\"",
        "from = \"main\"\nrecords_entries = true\ninterrupts = true",
    );
    let both = compiled(&said);
    assert!(both.flow.adds_entries(&main), "main is no record");
    assert!(both.flow.interrupts(&main), "main does not turn to the cells");
    compiled(&main_as_latest_entries(said));

    // Each key says its own meaning alone.
    let record = edit(
        valid(),
        MAIN,
        "from = \"main\"",
        "from = \"main\"\nrecords_entries = true",
    );
    let record = compiled(&record);
    assert!(record.flow.adds_entries(&main) && !record.flow.interrupts(&main));
    let turning = edit(valid(), MAIN, "from = \"main\"", "from = \"main\"\ninterrupts = true");
    let turning = compiled(&turning);
    assert!(!turning.flow.adds_entries(&main) && turning.flow.interrupts(&main));
}

// A block no source outside the work writes is refused each key that says how what such a source writes is read, where
// the key is written: a block the owner writes, and one only cells write. Fails where either is taken as a key that
// does nothing.
#[test]
fn a_block_no_source_writes_is_refused_the_keys_that_say_how_a_sources_versions_are_read() {
    let keys = "records_entries = true\ninterrupts = true";
    for (file, block, from, to) in [
        (
            "blocks/owner/confirmed.toml",
            "confirmed",
            "from = \"owner\"",
            format!("from = \"owner\"\n{keys}"),
        ),
        ("blocks/plan.toml", "plan", "", keys.to_string()),
    ] {
        let source = if from.is_empty() {
            set(valid(), file, &to)
        } else {
            edit(valid(), file, from, &to)
        };
        let without = |key: &str| KeyWithoutSource {
            block: block.to_string(),
            key: key.to_string(),
        };
        assert_eq!(
            faults(&source),
            [
                at(file, "records_entries", without("records_entries")),
                at(file, "interrupts", without("interrupts")),
            ],
            "{file}"
        );
    }
}
