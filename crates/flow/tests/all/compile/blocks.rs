//! The blocks: each is declared, each a cell reads has a writer, each a cell writes has a reader, and a choice has
//! values.

use flow::{BlockPage, FLOW_FILE, FaultKind::*, Has, Outline, PageWritten};

use crate::support::{at, compiled, edit, faults, faults_with, has, set, unreadable, valid};

const PLAN_WATCHES: &str = r#"watches = ["request", "opinions"]"#;

// A block whose text is what the project's CI found of the tests says so in its file (`holds_test_results`), and is
// compiled so; a block that says nothing of it does not.
#[test]
fn a_block_that_holds_test_results_is_compiled_so() {
    let source = set(valid(), "blocks/design.toml", "holds_test_results = true\n");
    let compiled = compiled(&source);
    assert!(compiled.blocks[&"design".into()].holds_test_results);
    assert!(!compiled.blocks[&"plan".into()].holds_test_results);
}

// A text whose file says the most lines a version of it holds (`most_lines`) is compiled with it, and one that says
// nothing holds any number; a choice is refused it, since only a text is counted in lines, and so is a block no agent's
// cell writes, the owner's comments here, since only an agent's return is held to it; a bound of none cannot be read.
// Fails where the bound is lost on the way to the engine, or a bound no return is held to compiles.
#[test]
fn a_text_says_the_most_lines_a_version_holds_and_a_choice_is_refused_it() {
    let source = set(valid(), "blocks/design.toml", "most_lines = 20\n");
    let compiled = compiled(&source);
    let most = |block: &str| compiled.blocks[&block.into()].most_lines.map(|most| most.get());
    assert_eq!(most("design"), Some(20));
    assert_eq!(most("plan"), None);
    let choice = edit(
        valid(),
        "blocks/judging/needs_design.toml",
        "values = [\"yes\", \"no\"]",
        "values = [\"yes\", \"no\"]\nmost_lines = 20",
    );
    let what = LinesNotChecked {
        block: "needs_design".to_string(),
    };
    assert_eq!(
        faults(&choice),
        [at("blocks/judging/needs_design.toml", "most_lines", what)]
    );
    let owners = edit(
        valid(),
        "blocks/comments.toml",
        "from = \"owner\"",
        "from = \"owner\"\nmost_lines = 20",
    );
    let what = LinesNotChecked {
        block: "comments".to_string(),
    };
    assert_eq!(faults(&owners), [at("blocks/comments.toml", "most_lines", what)]);
    let none = set(valid(), "blocks/design.toml", "most_lines = 0\n");
    let message = unreadable(&none, "blocks/design.toml");
    assert!(message.contains("nonzero"), "{message}");
}

// A block's file may give the words the owner's page says a run's write of it in, and whether that write is big
// (`[page.written]`), so that the page names no block: the block is compiled with them, and the outline of its version
// keeps them, so that a work is drawn in the words of the version it is on. Empty words are refused, as the page would
// say nothing; so are words of a block no cell writes, the owner's comments here, which no run's write would show; and
// `big` with no words does not read. Fails where the words are lost on the way to the outline, or words the page cannot
// show compile.
#[test]
fn a_block_gives_the_words_the_page_says_a_runs_write_of_it_in() {
    let source = set(
        valid(),
        "blocks/design.toml",
        "[page.written]\nwords = \"Designed it\"\nbig = true\n",
    );
    let compiled = compiled(&source);
    let written = PageWritten {
        words: "Designed it".to_string(),
        big: true,
    };
    assert_eq!(compiled.blocks[&"design".into()].page.written, Some(written.clone()));
    assert_eq!(compiled.blocks[&"plan".into()].page, BlockPage::default());
    let outline = Outline::of(&compiled);
    assert_eq!(outline.page[&"design".into()].written, Some(written));
    assert!(
        !outline.page.contains_key(&"plan".into()),
        "a block that says nothing is kept"
    );
    assert_eq!(
        Outline::from_json(&outline.to_json()).as_ref(),
        Ok(&outline),
        "the words are not kept as written"
    );
    let empty = set(valid(), "blocks/design.toml", "[page.written]\nwords = \" \"\n");
    let what = PageWordsEmpty {
        block: "design".to_string(),
    };
    assert_eq!(faults(&empty), [at("blocks/design.toml", "page.written.words", what)]);
    let owners = set(
        valid(),
        "blocks/comments.toml",
        "from = \"owner\"\n\n[page.written]\nwords = \"Commented\"\n",
    );
    let what = WrittenByNoCell {
        block: "comments".to_string(),
    };
    assert_eq!(faults(&owners), [at("blocks/comments.toml", "page.written", what)]);
    let bare = set(valid(), "blocks/design.toml", "[page.written]\nbig = true\n");
    let message = unreadable(&bare, "blocks/design.toml");
    assert!(message.contains("words"), "{message}");
}

// A block's file may give the words the owner's page draws of it in a section of the card, in place of the words it
// draws of every block: the line of its version, `{age}` how long ago it was written; and the button of its earlier
// versions, `{n}` how many. The block is compiled with them and the outline keeps them. Empty words are refused, and so is a place the key does not fill, which the page
// would show as written. Fails where the words are lost on the way to the outline, or words the page cannot fill
// compile.
#[test]
fn a_block_gives_the_words_the_page_draws_of_it_in_a_section_of_the_card() {
    // The card draws the design in a section, where its words for a section are shown.
    let drawn = || {
        let card = "data = [\"request\", \"main\"]\ncard = [{ title = \"Design\", data = [\"design\"] }]";
        edit(valid(), FLOW_FILE, "data = [\"request\", \"main\"]", card)
    };
    let words = "[page]\nversion = \"In force since {age}\"\nearlier = \"Earlier ones ({n})\"\n";
    let compiled = compiled(&set(drawn(), "blocks/design.toml", words));
    let page = BlockPage {
        version: Some("In force since {age}".to_string()),
        earlier: Some("Earlier ones ({n})".to_string()),
        ..BlockPage::default()
    };
    assert_eq!(compiled.blocks[&"design".into()].page, page);
    let outline = Outline::of(&compiled);
    assert_eq!(outline.page[&"design".into()], page);
    assert_eq!(
        Outline::from_json(&outline.to_json()).as_ref(),
        Ok(&outline),
        "the words are not kept as written"
    );
    let wrong = set(
        drawn(),
        "blocks/design.toml",
        "[page]\nversion = \"{n} ago\"\nearlier = \"{age}\"\n",
    );
    let place = |place: &str| PageWordsPlace {
        block: "design".to_string(),
        place: place.to_string(),
    };
    let empty = PageWordsEmpty {
        block: "design".to_string(),
    };
    assert_eq!(
        faults(&wrong),
        [
            at("blocks/design.toml", "page.version", place("n")),
            at("blocks/design.toml", "page.earlier", place("age")),
        ]
    );
    let blank = set(drawn(), "blocks/design.toml", "[page]\nversion = \" \"\n");
    assert_eq!(faults(&blank), [at("blocks/design.toml", "page.version", empty)]);
    // Drawn in no section, the words would be shown nowhere, and are refused.
    let unshown = set(valid(), "blocks/design.toml", words);
    let what = PageWordsUnshown {
        block: "design".to_string(),
    };
    assert_eq!(faults(&unshown), [at("blocks/design.toml", "page", what)]);
}

// A block whose lines name entries of the design tree says so in its file (`names_tree_entries`), and is compiled so.
// The engine gives it as the tree has the entries it names: a flow with no datum of the tree is refused it, and a cell
// is given it only as its latest version, since what changed in the names is not what changed in the entries' text.
#[test]
fn a_block_naming_entries_of_the_tree_needs_the_tree_and_is_given_only_as_its_latest_version() {
    let names = set(valid(), "blocks/design.toml", "names_tree_entries = true\n");
    let what = EntriesWithoutTree {
        block: "design".to_string(),
    };
    assert_eq!(faults(&names), [at("blocks/design.toml", "names_tree_entries", what)]);
    let with_tree = set(names, "blocks/tree.toml", "from = \"tree\"\nshown = true\n");
    let mut has = has();
    has.sources.insert("tree".to_string());
    let compiled = flow::compile(&with_tree, &has).expect("the flow compiles");
    assert!(compiled.blocks[&"design".into()].names_tree_entries);
    assert!(!compiled.blocks[&"plan".into()].names_tree_entries);
    let read = edit(
        with_tree,
        "cells/answer.toml",
        "outputs = [\"reply\"]",
        "reads = [\"design\"]\noutputs = [\"reply\"]",
    );
    let latest = edit(
        read.clone(),
        "cells/answer.toml",
        "plan = \"last_and_latest\"",
        "plan = \"last_and_latest\"\ndesign = \"latest\"",
    );
    assert!(flow::compile(&latest, &has).is_ok(), "given as its latest");
    for kind in ["last_and_latest", "all"] {
        let taken = edit(
            read.clone(),
            "cells/answer.toml",
            "plan = \"last_and_latest\"",
            &format!("plan = \"last_and_latest\"\ndesign = \"{kind}\""),
        );
        let what = EntriesNotLatest {
            block: "design".to_string(),
        };
        assert_eq!(
            faults_with(&taken, &has),
            [at("cells/answer.toml", "kinds.design", what)],
            "{kind}"
        );
    }
}

#[test]
fn every_block_a_cell_reads_or_writes_is_declared() {
    let source = edit(
        valid(),
        "cells/plan.toml",
        PLAN_WATCHES,
        r#"watches = ["request", "opinions", "nothing"]"#,
    );
    let source = edit(
        source,
        "cells/plan.toml",
        r#"outputs = ["plan"]"#,
        r#"outputs = ["plan", "nowhere"]"#,
    );
    let no_such = |block: &str| NoSuchBlock {
        block: block.to_string(),
    };
    assert_eq!(
        faults(&source),
        [
            at("cells/plan.toml", "watches[2]", no_such("nothing")),
            at("cells/plan.toml", "outputs[1]", no_such("nowhere")),
        ]
    );
}

#[test]
fn a_cell_names_a_block_once_among_what_it_watches_and_once_among_its_outputs() {
    let source = edit(
        valid(),
        "cells/plan.toml",
        PLAN_WATCHES,
        r#"watches = ["request", "opinions", "request"]"#,
    );
    let source = edit(
        source,
        "cells/plan.toml",
        r#"outputs = ["plan"]"#,
        r#"outputs = ["plan", "plan"]"#,
    );
    let twice = |name: &str| Twice { name: name.to_string() };
    assert_eq!(
        faults(&source),
        [
            at("cells/plan.toml", "watches[2]", twice("request")),
            at("cells/plan.toml", "outputs[1]", twice("plan")),
        ]
    );
}

#[test]
fn every_block_is_written_by_a_cell_people_or_the_outside() {
    let source = set(valid(), "blocks/notes.toml", "");
    let source = edit(
        source,
        "cells/plan.toml",
        PLAN_WATCHES,
        r#"watches = ["request", "opinions", "notes"]"#,
    );
    let source = edit(source, "cells/plan.toml", "[kinds]", "[kinds]\nnotes = \"latest\"");
    let what = NoWriter {
        block: "notes".to_string(),
    };
    assert_eq!(faults(&source), [at("blocks/notes.toml", "", what)]);
}

#[test]
fn a_block_shown_on_the_page_still_has_a_writer() {
    let source = set(valid(), "blocks/notes.toml", "shown = true\n");
    let what = NoWriter {
        block: "notes".to_string(),
    };
    assert_eq!(faults(&source), [at("blocks/notes.toml", "", what)]);
}

#[test]
fn a_block_a_cell_reads_may_be_written_by_a_cell_after_it() {
    let compiled = compiled(&valid());
    let plan = &compiled.flow.cells()[0];
    assert!(plan.runs_on.contains(&"opinions".into()));
    assert_eq!(compiled.blocks[&"opinions".into()].writers.cells, ["judge".into()]);
}

#[test]
fn every_block_is_read_by_a_cell_a_condition_the_page_or_a_named_test() {
    let source = set(valid(), "blocks/log.toml", "");
    let outputs = r#"outputs = ["needs_design", "opinions"]"#;
    let with_log = r#"outputs = ["needs_design", "opinions", "log"]"#;
    let source = edit(source, "cells/judge.toml", outputs, with_log);
    let what = NoReader {
        block: "log".to_string(),
    };
    assert_eq!(faults(&source), [at("blocks/log.toml", "", what)]);

    let shown = set(valid(), "blocks/log.toml", "shown = true\n");
    compiled(&edit(shown, "cells/judge.toml", outputs, with_log));

    // A choice that only a named test reads has a reader too.
    let commented = &compiled(&valid()).blocks[&"commented".into()];
    assert_eq!(
        (commented.readers.cells.len(), commented.readers.conditions.len()),
        (0, 0)
    );
    assert_eq!(commented.readers.tests, ["has_comment".into()]);
    assert!(!commented.readers.shown);
}

#[test]
fn a_block_the_outside_writes_names_a_source_the_engine_has() {
    let source = edit(valid(), "../data/main.toml", "from = \"main\"", "from = \"mirror\"");
    let what = UnknownSource {
        block: "main".to_string(),
        source: "mirror".to_string(),
    };
    assert_eq!(faults(&source), [at("../data/main.toml", "from", what)]);

    let what = UnknownSource {
        block: "main".to_string(),
        source: "main".to_string(),
    };
    let no_sources = Has {
        sources: Default::default(),
        ..has()
    };
    assert_eq!(
        faults_with(&valid(), &no_sources),
        [at("../data/main.toml", "from", what)]
    );

    // That the outside writes a block is said by naming what writes it.
    let source = edit(valid(), "../data/main.toml", "from = \"main\"", "from = true");
    assert!(!unreadable(&source, "../data/main.toml").is_empty());
}

// The texts the engine fills for the blocks of a source are given in the block's `writes`, which the compiler checks
// against what the engine has: a block that lacks some is refused, naming them in the order the engine lists them, at
// its `writes`, and one that gives them all compiles. A block of another source is not asked for them.
#[test]
fn a_block_of_a_source_the_engine_fills_texts_for_gives_each_text() {
    let wanting = |source: &str, keys: &[&str]| Has {
        texts: [(source.to_string(), keys.iter().map(|k| k.to_string()).collect())].into(),
        ..has()
    };
    let lacking = |keys: &[&str]| MissingText {
        block: "main".to_string(),
        source: "main".to_string(),
        keys: keys.iter().map(|k| k.to_string()).collect(),
    };
    let needs = wanting("main", &["text", "between"]);
    // The flow gives `text` for `main` and not `between`; with its `writes` taken out it gives neither.
    let none = edit(
        valid(),
        "../data/main.toml",
        "\n[writes]\ntext = \"The main branch {main} is at {head}.\"\n",
        "",
    );
    assert_eq!(
        faults_with(&none, &needs),
        [at("../data/main.toml", "writes", lacking(&["text", "between"]))]
    );
    // One given leaves the other lacking; both given compile.
    assert_eq!(
        faults_with(&valid(), &needs),
        [at("../data/main.toml", "writes", lacking(&["between"]))]
    );
    let both = edit(
        valid(),
        "../data/main.toml",
        "text = \"The main branch {main} is at {head}.\"\n",
        "text = \"The main branch {main} is at {head}.\"\nbetween = \", \"\n",
    );
    assert!(flow::compile(&both, &needs).is_ok());
    // A source whose blocks are not asked for texts is let be, and so is a text asked of a source no block has.
    assert!(flow::compile(&valid(), &wanting("tree", &["text"])).is_ok());
    // The texts asked only where a cell writes the block are not asked of a block no cell writes.
    let with_cells = Has {
        cell_texts: [("main".to_string(), vec!["text".to_string()])].into(),
        ..has()
    };
    assert!(flow::compile(&valid(), &with_cells).is_ok());
}

// The values the engine writes into the blocks of a source are offered by the block as a choice, which the compiler
// checks against what the engine has: a block that is no choice, or lacks some, is refused, naming them.
#[test]
fn a_block_of_a_source_the_engine_writes_values_into_offers_each_value() {
    let writing = |values: &[&str]| Has {
        values: [("main".to_string(), values.iter().map(|v| v.to_string()).collect())].into(),
        ..has()
    };
    let lacking = |values: &[&str]| MissingValue {
        block: "main".to_string(),
        source: "main".to_string(),
        values: values.iter().map(|v| v.to_string()).collect(),
    };
    // The block of main is a text, no choice: it offers none of them.
    assert_eq!(
        faults_with(&valid(), &writing(&["moved", "same"])),
        [at("../data/main.toml", "values", lacking(&["moved", "same"]))]
    );
    // As a choice it lacks the one it does not offer, and with both it compiles.
    let one = edit(
        valid(),
        "../data/main.toml",
        "from = \"main\"",
        "from = \"main\"\nvalues = [\"moved\"]",
    );
    assert_eq!(
        faults_with(&one, &writing(&["moved", "same"])),
        [at("../data/main.toml", "values", lacking(&["same"]))]
    );
    let both = edit(
        valid(),
        "../data/main.toml",
        "from = \"main\"",
        "from = \"main\"\nvalues = [\"moved\", \"same\"]",
    );
    assert!(flow::compile(&both, &writing(&["moved", "same"])).is_ok());
}

#[test]
fn a_block_people_write_still_has_a_reader() {
    let source = set(valid(), "blocks/notes.toml", "from = \"owner\"\n");
    let what = NoReader {
        block: "notes".to_string(),
    };
    assert_eq!(faults(&source), [at("blocks/notes.toml", "", what)]);
}

#[test]
fn a_block_that_nothing_writes_and_nothing_reads_has_both_faults_the_writer_first() {
    let source = set(valid(), "blocks/spare.toml", "");
    let block = || "spare".to_string();
    assert_eq!(
        faults(&source),
        [
            at("blocks/spare.toml", "", NoWriter { block: block() }),
            at("blocks/spare.toml", "", NoReader { block: block() }),
        ]
    );
}

#[test]
fn a_choice_has_values_each_given_once() {
    let ci = "values = [\"green\", \"red\"]";
    let source = edit(valid(), "blocks/check/ci.toml", ci, "values = []");
    // The test that reads ci then looks for a value it does not offer.
    let red = NotAValue {
        block: "ci".to_string(),
        is: "red".to_string(),
    };
    assert_eq!(
        faults(&source),
        [
            at("blocks/check/ci.toml", "values", ValuesEmpty),
            at("tests/may_merge.toml", "reads[0]", red),
        ]
    );

    let source = edit(
        valid(),
        "blocks/check/ci.toml",
        ci,
        "values = [\"green\", \"red\", \"green\"]",
    );
    let what = Twice {
        name: "green".to_string(),
    };
    assert_eq!(faults(&source), [at("blocks/check/ci.toml", "values[2]", what)]);
}

#[test]
fn a_cell_that_writes_its_questions_watches_them_and_its_lines_owner_messages() {
    let asks = "from = \"answer\"\nrecords_entries = true\ninterrupts = true\nshown = true\n";
    let source = set(valid(), "blocks/asks.toml", asks);
    let outputs = r#"outputs = ["plan", "asks"]"#;
    let source = edit(source, "cells/plan.toml", r#"outputs = ["plan"]"#, outputs);
    let mut has = has();
    has.sources.insert("answer".to_string());
    has.sources.insert("conversation".to_string());
    let no_answer = AsksWithNoAnswer {
        block: "asks".to_string(),
    };
    let not_spoken_to = AsksAndCannotBeSpokenTo {
        block: "asks".to_string(),
    };
    // Watched by no cell of its line, its questions have no answer to run a cell; whether a cell is spoken to is asked
    // only of the cells that watch them.
    assert_eq!(
        faults_with(&source, &has),
        [at("cells/plan.toml", "outputs[1]", no_answer)]
    );

    // Watching its questions alone, it can ask and cannot be spoken to about what it asks: refused still.
    let watches = r#"watches = ["request", "opinions", "asks"]"#;
    let source = edit(source, "cells/plan.toml", PLAN_WATCHES, watches);
    let source = edit(source, "cells/plan.toml", "[kinds]", "[kinds]\nasks = \"all\"");
    assert_eq!(
        faults_with(&source, &has),
        [at("cells/plan.toml", "outputs[1]", not_spoken_to)]
    );

    // Watching its line's owner messages as well, it is spoken to.
    let source = set(
        source,
        "../data/of_a_line/owner_messages.toml",
        super::watching::OWNER_MESSAGES,
    );
    let spoken = r#"watches = ["request", "opinions", "asks", "engineer_owner_messages"]"#;
    let source = edit(source, "cells/plan.toml", watches, spoken);
    let source = edit(
        source,
        "cells/plan.toml",
        "[kinds]",
        "[kinds]\nengineer_owner_messages = { new_entries = 3 }",
    );
    let compiled = flow::compile(&source, &has);
    assert!(compiled.is_ok(), "{:?}", compiled.err());
}

// Each cell's questions and each line's owner messages record entries and turn to the cells they run; each line's
// agent messages record entries and do not. Test and fork calls also record entries, so the test review can take a
// bounded number of them. Every line takes its agent messages, and only the lines that may ask the owner take the
// owner's (principle who-asks-can-be-spoken-to): a cell that takes either takes it as a queue, and no other line's.
// Fails where a line that reviews or tests takes the owner's messages.
#[test]
fn the_engineer_s_flow_records_calls_and_dialogues_and_turns_only_on_dialogues() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../flow/engineer");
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
            "prepare_completion",
            "check_completion",
            "complete_unchanged",
        ]),
        tools: names(&["fork", "item_text", "query", "run_tests", "version", "conversation"]),
        ..Default::default()
    };
    let compiled = flow::compile(&source, &has).expect("the engineer's flow compiles");
    let records: Vec<&str> = (compiled.blocks.keys())
        .filter(|b| compiled.flow.adds_entries(b))
        .map(|b| b.as_str())
        .collect();
    let own = [
        "d1_questions",
        "i1_questions",
        "q1_questions",
        "q2_questions",
        "r1_questions",
    ];
    let mut recorded = own.to_vec();
    let lines = [
        "code_reviewer",
        "deep_researcher",
        "engineer",
        "plan_reviewer",
        "tester",
    ];
    let asking = ["deep_researcher", "engineer"];
    let owner_messages = asking.map(|name| format!("{name}_owner_messages"));
    let messages = lines.map(|name| format!("{name}_agent_messages"));
    let fyi = lines.map(|name| format!("{name}_fyi_messages"));
    recorded.extend(owner_messages.iter().chain(&messages).chain(&fyi).map(String::as_str));
    recorded.extend(["fork_runs", "test_runs"]);
    recorded.sort_unstable();
    assert_eq!(records, recorded);
    let turning: Vec<&str> = (compiled.blocks.keys())
        .filter(|b| compiled.flow.interrupts(b))
        .map(|b| b.as_str())
        .collect();
    let mut interrupts = own.to_vec();
    interrupts.extend(owner_messages.iter().map(String::as_str));
    interrupts.sort_unstable();
    assert_eq!(turning, interrupts);
    for cell in &compiled.cells {
        let Some(line) = &cell.line else { continue };
        let deciding = &compiled.flow.cells()[compiled.flow.place(&cell.id).unwrap()];
        let queues = &deciding.told_at_most;
        let receives = (deciding.runs_on).contains(&decide::BlockId(format!("{line}_agent_messages")));
        for other in lines {
            for (source, takes) in [("owner_messages", asking.contains(&other)), ("agent_messages", true)] {
                let block = decide::BlockId(format!("{other}_{source}"));
                assert_eq!(
                    queues.contains_key(&block),
                    receives && line == other && takes,
                    "{:?} {block:?}",
                    cell.id
                );
            }
        }
    }
}

// A datum of a cell's own that a cell names only in its condition is made for that cell: the better-way cells'
// `handed_in`, which the engine writes and no cell watches, reads or writes, and of no other cell.
#[test]
fn a_datum_of_a_cell_s_own_named_only_in_a_condition_is_made_for_that_cell() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../flow/engineer");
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
            "prepare_completion",
            "check_completion",
            "complete_unchanged",
        ]),
        tools: names(&["fork", "item_text", "query", "run_tests", "version", "conversation"]),
        ..Default::default()
    };
    let compiled = flow::compile(&source, &has).expect("the engineer's flow compiles");
    let made: Vec<(String, Option<String>, Option<String>, bool)> = (compiled.blocks.iter())
        .filter(|(_, block)| block.writers.outside.as_deref() == Some("handed_in"))
        .map(|(name, block)| {
            let whose = block.of_cell.as_ref().map(|c| c.0.clone());
            let named = !block.readers.cells.is_empty() || !block.writers.cells.is_empty();
            (name.to_string(), whose, block.default.clone(), named)
        })
        .collect();
    let made_for = |cell: &str| {
        let name = format!("{}_handed_in", cell.to_lowercase());
        (name, Some(cell.to_string()), Some("no".to_string()), false)
    };
    assert_eq!(made, [made_for("D2"), made_for("R2"), made_for("T1")]);
}

#[test]
fn the_engineers_flow_is_refused_where_a_cell_that_asks_cannot_be_spoken_to() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../flow/engineer");
    let mut source = flow::read(&dir).expect("the engineer's flow is read");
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
            "prepare_completion",
            "check_completion",
            "complete_unchanged",
        ]),
        tools: names(&["fork", "item_text", "query", "run_tests", "version", "conversation"]),
        ..Default::default()
    };
    let compiled = flow::compile(&source, &has);
    assert!(compiled.is_ok(), "{:?}", compiled.err());
    // R1, which may ask the owner and wait, as the work-4 case, and which alone of its line watches its questions: not
    // watching its line's owner messages, through which the owner's messages reach it.
    let r1 = source.cells.get_mut("R1").expect("the flow has R1");
    let (with, without) = ("  \"engineer_owner_messages\",\n", "");
    assert!(r1.contains(with), "{r1}");
    *r1 = (r1.lines())
        .filter(|line| !line.starts_with("engineer_owner_messages = "))
        .collect::<Vec<_>>()
        .join("\n")
        .replace(with, without);
    let refused = flow::compile(&source, &has).expect_err("R1 asks and cannot be spoken to");
    let what = AsksAndCannotBeSpokenTo {
        block: "r1_questions".to_string(),
    };
    assert!(
        refused.iter().any(|f| f.file == "cells/R1.toml" && f.what == what),
        "{refused:?}"
    );
    assert_eq!(refused.len(), 1, "{refused:?}");
}

// A datum a source outside the work writes may say that a new version of it stops a round under way of an act of the
// engine's (`stops_acts`), and is compiled so; a block a cell writes may not, since what stops the act is the outside
// saying the act is for something else. Fails where the key is taken on a block of no source, or dropped from a datum.
#[test]
fn only_a_datum_of_a_source_outside_the_work_stops_the_engines_acts() {
    let stopping = set(valid(), "blocks/plan.toml", "stops_acts = true\n");
    let what = KeyWithoutSource {
        block: "plan".to_string(),
        key: "stops_acts".to_string(),
    };
    assert_eq!(faults(&stopping), [at("blocks/plan.toml", "stops_acts", what)]);
    let main = format!("{}/main.toml", flow::DATA_DIR);
    let datum = edit(valid(), &main, "from = \"main\"", "from = \"main\"\nstops_acts = true");
    let compiled = compiled(&datum);
    assert!(compiled.flow.stops_acts(&"main".into()));
    assert!(compiled.flow.source_stops_acts("main"));
    assert!(!compiled.flow.stops_acts(&"plan".into()));
    assert!(
        !flow::compile(&valid(), &has())
            .expect("the small flow compiles")
            .flow
            .source_stops_acts("main")
    );
}

// Such a datum may say instead that a new version of it stops only a lot's check with no verdict yet
// (`stops_acts = "lot_check"`), and is compiled so; a block no source writes may not, and no other word is taken. Fails
// where the value is read as stopping every act, or as none, or where a mistyped one is taken as saying nothing.
#[test]
fn a_datum_may_stop_only_a_lots_check() {
    let main = format!("{}/main.toml", flow::DATA_DIR);
    let datum = edit(
        valid(),
        &main,
        "from = \"main\"",
        "from = \"main\"\nstops_acts = \"lot_check\"",
    );
    let compiled = compiled(&datum);
    assert!(compiled.flow.stops_lot_check(&"main".into()));
    assert!(!compiled.flow.stops_acts(&"main".into()));
    assert!(!compiled.flow.source_stops_acts("main"));
    assert!(!compiled.flow.stops_lot_check(&"plan".into()));

    let stopping = set(valid(), "blocks/plan.toml", "stops_acts = \"lot_check\"\n");
    let what = KeyWithoutSource {
        block: "plan".to_string(),
        key: "stops_acts".to_string(),
    };
    assert_eq!(faults(&stopping), [at("blocks/plan.toml", "stops_acts", what)]);

    let mistyped = edit(
        valid(),
        &main,
        "from = \"main\"",
        "from = \"main\"\nstops_acts = \"lot\"",
    );
    let refused = format!("{:?}", faults(&mistyped));
    assert!(refused.contains("lot_check"), "{refused}");
}

// A choice a source outside the work writes may say that while its value is not its default the work's rounds are held
// back (`holds_rounds`), and is compiled so, with no cell to read it, as the walk of the work reads it; a block no such
// source writes may not, nor a choice with no default, which would have no value that says the work runs. Fails where
// the key is taken on either, dropped from the datum, or the datum is refused for want of a cell that reads it.
#[test]
fn only_a_choice_of_a_source_outside_the_work_with_a_default_holds_back_rounds() {
    let holding = set(valid(), "blocks/plan.toml", "holds_rounds = true\n");
    let without = KeyWithoutSource {
        block: "plan".to_string(),
        key: "holds_rounds".to_string(),
    };
    let plan_default = HoldsRoundsWithoutDefault {
        block: "plan".to_string(),
    };
    assert_eq!(
        faults(&holding),
        [
            at("blocks/plan.toml", "holds_rounds", without),
            at("blocks/plan.toml", "holds_rounds", plan_default)
        ]
    );
    let running = format!("{}/running.toml", flow::DATA_DIR);
    let datum = "what = \"Whether the work runs.\"\nfrom = \"running\"\nvalues = [\"running\", \"out\"]\n\
                 default = \"running\"\nholds_rounds = true\n";
    let source = edit(valid(), FLOW_FILE, r#""main"]"#, r#""main", "running"]"#);
    let source = set(source, &running, datum);
    let has = Has {
        sources: crate::support::names(&["main", "running"]),
        ..has()
    };
    let compiled = flow::compile(&source, &has).expect("the flow with the datum compiles");
    let holds = |flow: &flow::Compiled| {
        (flow.flow.holds_rounds()).map(|(block, default)| (block.to_string(), default.map(str::to_string)))
    };
    let said = Some(("running".to_string(), Some("running".to_string())));
    assert_eq!(holds(&compiled), said);
    let unread = set(source.clone(), &running, &datum.replace("holds_rounds = true\n", ""));
    let what = NoReader {
        block: "running".to_string(),
    };
    assert_eq!(faults_with(&unread, &has), [at(FLOW_FILE, "data[2]", what)]);
    let defaultless = set(source, &running, &datum.replace("default = \"running\"\n", ""));
    let no_default = HoldsRoundsWithoutDefault {
        block: "running".to_string(),
    };
    assert_eq!(
        faults_with(&defaultless, &has),
        [at(&running, "holds_rounds", no_default)]
    );
    let small = flow::compile(&valid(), &has).expect("the small flow compiles");
    assert_eq!(holds(&small), None);
}

/// Every block file of the repository's flows and of the data beside them, by its path, as the TOML reader alone reads
/// it.
fn repository_blocks() -> Vec<(std::path::PathBuf, toml::Table)> {
    fn walk(dir: &std::path::Path, found: &mut Vec<std::path::PathBuf>) {
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                walk(&path, found);
            } else if path.extension().is_some_and(|e| e == "toml") {
                found.push(path);
            }
        }
    }
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../flow");
    let mut files = Vec::new();
    for entry in std::fs::read_dir(&root).unwrap() {
        let dir = entry.unwrap().path();
        // The data beside the flows are blocks each, and a flow's own blocks are in its `blocks/`.
        let blocks = match dir.ends_with("data") {
            true => dir,
            false => dir.join("blocks"),
        };
        if blocks.is_dir() {
            walk(&blocks, &mut files);
        }
    }
    files.sort();
    (files.into_iter())
        .map(|path| {
            let text = std::fs::read_to_string(&path).unwrap();
            let table: toml::Table = text.parse().unwrap_or_else(|e| panic!("{}: {e}", path.display()));
            (path, table)
        })
        .collect()
}

// What a block of the repository says it is, `what`, names the most lines its file lets a version hold, where it says
// one (`most_lines`), in the same number, so that the words an agent reads and the bound the engine holds it to cannot
// drift apart. Fails where a block's `what` names no bound or another, or where no block of the repository has one.
#[test]
fn a_block_that_bounds_its_lines_names_the_same_bound_in_what_it_is() {
    let mut bounded = 0;
    for (path, block) in repository_blocks() {
        let Some(most) = block.get("most_lines").and_then(toml::Value::as_integer) else {
            continue;
        };
        bounded += 1;
        let what = block.get("what").and_then(toml::Value::as_str).unwrap_or_default();
        assert!(
            what.contains(&format!("at most {most} lines")),
            "{}: {what}",
            path.display()
        );
    }
    assert!(bounded > 0, "no block of the repository bounds its lines");
}
