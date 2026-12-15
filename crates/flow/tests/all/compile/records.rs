//! How what a source outside the work writes of a block is read: whether each version is an entry beside those before
//! it, a record of entries (`records_entries`), and whether a new version is the owner turning to the cells it runs
//! (`interrupts`). The block's file says each, and no list of sources in the compiler does (principle
//! engine-knows-no-cell).

use flow::FLOW_FILE;
use flow::FaultKind::*;

use crate::support::{at, compiled, edit, faults, set, unknown_key, valid};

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
    let keys = "records_entries = true\nverifies_dispositions = true\ninterrupts = true";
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
                at(file, "verifies_dispositions", without("verifies_dispositions")),
                at(file, "interrupts", without("interrupts")),
            ],
            "{file}"
        );
    }
}

// A block a source writes says its entries are waits whose disposition the engine verifies (`verifies_dispositions`)
// only as a record of entries, which main is not: refused at the key; as a record it compiles. The name the key had
// before it said the second thing too is no key. Fails where the key is taken without a record, or the old name is
// still read.
#[test]
fn a_block_verifies_dispositions_only_as_a_record_and_the_old_name_is_no_key() {
    let said = edit(
        valid(),
        MAIN,
        "from = \"main\"",
        "from = \"main\"\nverifies_dispositions = true",
    );
    let what = NotARecord {
        block: "main".to_string(),
    };
    assert_eq!(faults(&said), [at(MAIN, "verifies_dispositions", what)]);

    let record = edit(
        valid(),
        MAIN,
        "from = \"main\"",
        "from = \"main\"\nrecords_entries = true\nverifies_dispositions = true",
    );
    assert!(compiled(&record).blocks[&decide::BlockId::from("main")].verifies_dispositions);

    let old = edit(
        valid(),
        MAIN,
        "from = \"main\"",
        "from = \"main\"\nrecords_entries = true\nverifies_call_progress = true",
    );
    unknown_key(&old, MAIN, "verifies_call_progress");
}

// A block a source writes names an item in each version only where its file says so (`names_item`), and only where a
// text its source writes it in holds the place of the item: main, whose text has no such place, is refused it there;
// its text holding the place, it compiles so, and a version made of that text is read for the item it names, while one
// made of other words, and every version of a block that says nothing of it, name none. A block no source writes is
// refused the key. Fails where the key is taken from the source, or kept where no text can say the item.
#[test]
fn a_block_names_an_item_in_each_version_only_where_its_file_says_so_and_its_text_holds_the_item() {
    let main = decide::BlockId::from("main");
    let said = edit(valid(), MAIN, "from = \"main\"", "from = \"main\"\nnames_item = true");
    let what = MissingPlaceholder {
        placeholder: "{item}".to_string(),
    };
    assert_eq!(faults(&said), [at(MAIN, "writes", what)]);

    let placed = edit(said, MAIN, "is at {head}.", "is at {head}, for {item}.");
    let with_item = compiled(&placed);
    let block = &with_item.blocks[&main];
    assert!(block.names_item, "main names no item");
    assert_eq!(
        block.item_named("The main branch main is at c0ffee, for #721.\n"),
        Some("#721")
    );
    assert_eq!(block.item_named("Main moved."), None);
    let plain = compiled(&valid());
    assert!(!plain.blocks[&main].names_item, "main names an item by its source");
    assert_eq!(
        plain.blocks[&main].item_named("The main branch main is at c0ffee."),
        None
    );

    let owners = edit(
        valid(),
        "blocks/owner/confirmed.toml",
        "from = \"owner\"",
        "from = \"owner\"\nnames_item = true",
    );
    let without = KeyWithoutSource {
        block: "confirmed".to_string(),
        key: "names_item".to_string(),
    };
    let placeholder = MissingPlaceholder {
        placeholder: "{item}".to_string(),
    };
    assert_eq!(
        faults(&owners),
        [
            at("blocks/owner/confirmed.toml", "names_item", without),
            at("blocks/owner/confirmed.toml", "writes", placeholder),
        ]
    );
}

/// The small flow with main a record of entries, interrupting the cells it runs too where `interrupts` says so, and its
/// answering cell taking it as its new entries, three at most, as it names it: it `watches` it, `reads` it, or watches
/// it and `writes` it too.
fn main_as_new_entries(interrupts: bool, names: &str) -> flow::Source {
    let keys = match interrupts {
        true => "records_entries = true\ninterrupts = true",
        false => "records_entries = true",
    };
    let source = edit(valid(), MAIN, "from = \"main\"", &format!("from = \"main\"\n{keys}"));
    let file = "cells/answer.toml";
    let watches = |source| {
        edit(
            source,
            file,
            "watches = [\"comments\", \"plan\"]",
            "watches = [\"comments\", \"plan\", \"main\"]",
        )
    };
    let source = match names {
        "watches" => watches(source),
        "writes" => edit(
            watches(source),
            file,
            "outputs = [\"reply\"]",
            "outputs = [\"reply\", \"main\"]",
        ),
        _ => edit(
            source,
            file,
            "outputs = [\"reply\"]",
            "reads = [\"main\"]\noutputs = [\"reply\"]",
        ),
    };
    edit(
        source,
        file,
        "plan = \"last_and_latest\"",
        "plan = \"last_and_latest\"\nmain = { new_entries = 3 }",
    )
}

// A record taken as the entries new to a cell is a queue the walk tells a run of up to its bound: the cell's file
// watching it, the flow compiles with the bound in the cell the walk reads. A record the cell only reads, one it writes
// too, one that reaches a round under way, and one every agent cell reads, are refused it, since entries would be
// skipped: a datum only read is given from the latest at each run, a cell's own entries move the version it last
// worked from past the one its run was told of, and a version put into a round under way is told past those given.
// Fails where any of them compiles, or the walk's cell lacks the bound.
#[test]
fn the_new_entries_are_taken_only_of_a_record_the_cell_watches_that_reaches_no_round_under_way() {
    let watched = compiled(&main_as_new_entries(false, "watches"));
    let answer = (watched.flow.cells().iter())
        .find(|c| c.id.as_str() == "answer")
        .expect("the flow has the answering cell");
    let bound = answer
        .told_at_most
        .get(&decide::BlockId::from("main"))
        .map(|most| most.get());
    assert_eq!(bound, Some(3));
    let queue = || CannotQueue {
        block: "main".to_string(),
    };
    assert_eq!(
        faults(&main_as_new_entries(false, "reads")),
        [at("cells/answer.toml", "kinds.main", queue())]
    );
    assert_eq!(
        faults(&main_as_new_entries(false, "writes")),
        [at("cells/answer.toml", "kinds.main", queue())]
    );
    assert_eq!(
        faults(&main_as_new_entries(true, "watches")),
        [at("cells/answer.toml", "kinds.main", queue())]
    );
    let mut every = edit(
        valid(),
        MAIN,
        "from = \"main\"",
        "from = \"main\"\nrecords_entries = true",
    );
    every
        .flow
        .push_str("\n[every_agent]\nreads = [\"main\"]\n\n[every_agent.kinds]\nmain = { new_entries = 3 }\n");
    assert_eq!(faults(&every), [at(FLOW_FILE, "every_agent.kinds.main", queue())]);
}
