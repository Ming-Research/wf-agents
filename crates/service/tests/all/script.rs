//! The script the test carriers follow: how it is read, checked against the flows, and what a round returns by it.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use decide::{BlockId, Decision, End, Outsider, Seq};
use engine::{Came, Effect, Event, handle};
use flow::{CellSpec, Compiled};
use service::Script;
use service::script::{CACHE_WRITTEN_TOKENS, Ends, INPUT_TOKENS, OUTPUT_TOKENS, ROUND_MS, TOOL_MS, USD_MICROS};
use work::{Ask, Handed, Spent, Time, Took, Work};

fn trial() -> Compiled {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/trial/flow");
    let source = flow::read(&dir).unwrap();
    let has = flow::Has {
        sources: BTreeSet::from([
            driver::DEPENDENCIES.to_string(),
            driver::RUNNING.to_string(),
            flow::ANSWER.to_string(),
        ]),
        acts: BTreeSet::from(["merge".to_string()]),
        ..Default::default()
    };
    flow::compile(&source, &has).unwrap()
}

/// The engineer's flow as the repository defines it, compiled against what the engine has.
fn engineer() -> Compiled {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../flow/engineer");
    let source = flow::read(&dir).unwrap();
    let names = |names: &[&str]| names.iter().map(|n| n.to_string()).collect();
    let has = flow::Has {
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
            "words",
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
    flow::compile(&source, &has).unwrap()
}

fn cell<'a>(flow: &'a Compiled, id: &str) -> &'a CellSpec {
    flow.cells.iter().find(|cell| cell.id.as_str() == id).unwrap()
}

fn handed(block: &str, content: &str, value: Option<&str>) -> Handed {
    Handed {
        block: block.into(),
        content: content.to_string(),
        matters: true,
        value: value.map(str::to_string),
    }
}

#[test]
fn the_trial_script_fits_the_trial_flow() {
    let text = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/trial/script.toml")).unwrap();
    assert_eq!(Script::read(&text).unwrap().check(&[trial()]), Vec::<String>::new());
}

#[test]
fn a_script_is_told_everything_it_names_that_the_flow_lacks() {
    let script = Script::read(
        r#"
        [flows.other]

        [flows.trial.values]
        plan = "x"
        verdict = "maybe"

        [[flows.trial.rounds]]
        cell = "bild"

        [[flows.trial.rounds]]
        cell = "build"
        run = 0

        [[flows.trial.rounds]]
        cell = "review"
        hands_in = [{ block = "kode" }]
        asks = [{ tool = "ci" }]

        [[flows.trial.rounds]]
        cell = "merge"
        asks = [{ tool = "ci" }]
        took = { usd_micros = 5 }

        [[flows.trial.rounds]]
        cell = "review"
        hands_in = []

        [[flows.trial.rounds]]
        cell = "build"
        run = 2
        at = "https://github.example/actions/runs/1"
        "#,
    )
    .unwrap();
    assert_eq!(
        script.check(&[trial()]),
        [
            "flows.other: no flow is named other",
            "flows.trial.values.plan: the block plan is no choice",
            "flows.trial.values.verdict: maybe is not one of the values of verdict",
            "flows.trial.rounds[0]: the flow trial has no cell bild",
            "flows.trial.rounds[1]: runs and rounds are counted from 1",
            "flows.trial.rounds[2]: a round either hands in or asks, not both",
            "flows.trial.rounds[2].hands_in[0]: the flow trial has no block kode",
            "flows.trial.rounds[3]: an act of the engine asks for nothing",
            "flows.trial.rounds[3]: an act of the engine takes no cost and no tokens",
            "flows.trial.rounds[4]: says again what flows.trial.rounds[2] says",
            "flows.trial.rounds[5]: only an act of the engine runs as a CI run",
        ]
    );
}

// An act of the engine takes no token of any kind, the ones written to the cache among them.
#[test]
fn an_act_of_the_engine_that_says_tokens_written_to_the_cache_is_told_it_takes_none() {
    let script = Script::read(
        r#"
        [[flows.trial.rounds]]
        cell = "merge"
        took = { cache_written_tokens = 5 }
        "#,
    )
    .unwrap();
    assert_eq!(
        script.check(&[trial()]),
        ["flows.trial.rounds[0]: an act of the engine takes no cost and no tokens"]
    );
}

#[test]
fn the_engineers_script_fits_the_engineers_flow() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../flow/scripts/engineer.toml");
    let text = std::fs::read_to_string(path).unwrap();
    assert_eq!(Script::read(&text).unwrap().check(&[engineer()]), Vec::<String>::new());
}

#[test]
fn a_script_is_told_a_commit_no_source_outside_the_work_writes_and_one_no_round_of_the_cells_work_makes() {
    let script = Script::read(
        r#"
        [[flows.engineer.rounds]]
        cell = "I1"
        hands_in = []
        commits = [{ block = "code", content = "4b8e2d1" }, { block = "hed", content = "4b8e2d1" }]

        [[flows.engineer.rounds]]
        cell = "I1"
        run = 2
        asks = [{ tool = "check" }]
        commits = [{ block = "head", content = "4b8e2d1" }]

        [[flows.engineer.rounds]]
        cell = "M1"
        commits = [{ block = "head", content = "4b8e2d1" }]
        "#,
    )
    .unwrap();
    assert_eq!(
        script.check(&[engineer()]),
        [
            "flows.engineer.rounds[0].commits[0]: no source outside the work writes code",
            "flows.engineer.rounds[0].commits[1]: the flow engineer has no block hed",
            "flows.engineer.rounds[1]: only a round that does the cell's work commits",
            "flows.engineer.rounds[2]: an act of the engine commits nothing",
        ]
    );
}

#[test]
fn a_round_hands_in_beside_its_blocks_what_its_entry_says_it_committed() {
    let flow = engineer();
    let script = Script::read(
        r#"
        [[flows.engineer.rounds]]
        cell = "I1"
        hands_in = [{ block = "code", content = "The fix." }]
        commits = [{ block = "head", content = "4b8e2d1" }]
        "#,
    )
    .unwrap();
    let came = Came {
        read: vec![handed("head", "4b8e2d1", None)],
        ..Came::hands_in(vec![handed("code", "The fix.", None)])
    };
    assert_eq!(
        script.round(&flow, cell(&flow, "I1"), 1, 1, &BTreeMap::new()).ends,
        Ends::came(came)
    );
}

#[test]
fn a_round_the_script_says_nothing_of_commits_where_it_hands_in_what_an_act_describes_the_work_by() {
    let flow = engineer();
    let Ends::Came(implemented) = Script::default()
        .round(&flow, cell(&flow, "I1"), 2, 1, &BTreeMap::new())
        .ends
    else {
        panic!("the round hands in");
    };
    let head = "The head as I1 committed it in its run 2, round 1.";
    assert_eq!(implemented.read, [handed("head", head, None)]);
    // The review only reads, and the research hands in no code.
    for of in ["T1", "R1"] {
        let Ends::Came(came) = Script::default()
            .round(&flow, cell(&flow, of), 1, 1, &BTreeMap::new())
            .ends
        else {
            panic!("the round hands in");
        };
        assert!(came.read.is_empty(), "{of}: {:?}", came.read);
    }
}

#[test]
fn a_round_the_script_says_nothing_of_hands_a_value_that_stands_alone_in_with_what_it_names_alone() {
    let flow = engineer();
    // The default return keeps the forward outputs the flow allows alongside `deep_needed` yes.
    let words = |block: &str| format!("The {block} as R1 wrote it in its run 1, round 1.");
    assert_eq!(
        Script::default()
            .round(&flow, cell(&flow, "R1"), 1, 1, &BTreeMap::new())
            .ends,
        Ends::came(Came::hands_in(vec![
            handed("deep_needed", &words("deep_needed"), Some("yes")),
            handed("found", &words("found"), None),
            handed("better_found", &words("better_found"), None),
            handed("plan_review", &words("plan_review"), None),
            handed("tree_review", &words("tree_review"), None),
            handed("plan_doubts", &words("plan_doubts"), None),
        ]))
    );
}

#[test]
fn a_round_the_script_says_nothing_of_writes_what_only_a_cell_that_never_runs_beside_it_reads_before_it() {
    let flow = engineer();
    // The plan's second look, before the deep research, runs only where `deep_needed` is no and the deep research only
    // where it is yes, so the plan, which the second look reads, is no way back for the deep research: it writes it and
    // its answers in its dialogues, which only the research and the second look, as far apart, read before it. Its own
    // questions and words, which the reading of the tree reads, it writes not, nor the entries of the tree it names,
    // which the reading of the tree reads to hand them in as they stand.
    let words = |block: &str| format!("The {block} as D1 wrote it in its run 1, round 1.");
    let blocks = [
        "plan_owner",
        "plan_agent",
        "acceptance",
        "better_found",
        "plan_review",
        "tree_review",
        "plan_doubts",
    ];
    assert_eq!(
        Script::default()
            .round(&flow, cell(&flow, "D1"), 1, 1, &BTreeMap::new())
            .ends,
        Ends::came(Came::hands_in(
            blocks.iter().map(|b| handed(b, &words(b), None)).collect()
        ))
    );
}

#[test]
fn a_script_with_a_field_it_does_not_know_is_not_read() {
    assert!(Script::read("[took]\nseconds = 3\n").is_err());
    assert!(
        Script::read("[[flows.trial.rounds]]\ncell = \"plan\"\nasks = [{ tool = \"ci\", who = \"owner\" }]\n").is_err()
    );
}

// Each field a script has that its shape does not is named in one read, with its place in the script, so that a script
// is not mended one field at a time. Fails where only the first is named, or where one is named twice.
#[test]
fn every_field_a_script_does_not_know_is_named_at_once() {
    let said =
        Script::read("[took]\nseconds = 3\n[also]\nmore = 1\n[[flows.trial.rounds]]\ncell = \"plan\"\nextra = 2\n")
            .unwrap_err();
    for key in ["took.seconds", "also", "flows.trial.rounds.0.extra"] {
        assert_eq!(
            said.matches(&format!("{key}: unknown field")).count(),
            1,
            "{key}: {said}"
        );
    }
    assert_eq!(said.matches("unknown field").count(), 3, "{said}");
}

#[test]
fn a_script_cannot_ask_a_person_a_question_which_no_return_does() {
    let asked = "[[flows.trial.rounds]]\ncell = \"plan\"\nasks = [{ question = \"Which name?\" }]\n";
    assert!(Script::read(asked).is_err());
    let with_a_tool =
        "[[flows.trial.rounds]]\ncell = \"plan\"\nasks = [{ question = \"Which name?\" }, { tool = \"ci\" }]\n";
    assert!(Script::read(with_a_tool).is_err());
}

#[test]
fn a_round_the_script_says_nothing_of_hands_in_the_outputs_no_earlier_cell_reads() {
    let flow = trial();
    let planned = Script::default().round(&flow, cell(&flow, "review"), 2, 3, &BTreeMap::new());
    // The opinions, which the build before it reads, are a way back, and are not written.
    let verdict = "The verdict as review wrote it in its run 2, round 3.";
    assert_eq!(
        planned.ends,
        Ends::came(Came::hands_in(vec![handed("verdict", verdict, Some("yes"))]))
    );
    assert_eq!(planned.ms, ROUND_MS);
    assert_eq!(
        planned.spent,
        Spent {
            took: Took {
                usd_micros: USD_MICROS,
                uncached_tokens: INPUT_TOKENS + CACHE_WRITTEN_TOKENS,
                cache_written_tokens: Some(CACHE_WRITTEN_TOKENS),
                cached_tokens: 0,
                output_tokens: OUTPUT_TOKENS,
                ..Took::NOTHING
            },
            ..Spent::NOTHING
        }
    );
}

/// The trial flow with its review bound to write its opinions every time.
fn trial_reviewing_every_time() -> Compiled {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/trial/flow");
    let mut source = flow::read(&dir).unwrap();
    let review = source.cells.get_mut("review").unwrap();
    *review = review.replacen(
        "outputs = [\"opinions\", \"verdict\"]",
        "outputs = [\"opinions\", \"verdict\"]\nmust_write = [\"opinions\"]",
        1,
    );
    let has = flow::Has {
        sources: BTreeSet::from([
            driver::DEPENDENCIES.to_string(),
            driver::RUNNING.to_string(),
            flow::ANSWER.to_string(),
        ]),
        acts: BTreeSet::from(["merge".to_string()]),
        ..Default::default()
    };
    flow::compile(&source, &has).unwrap()
}

#[test]
fn a_round_the_script_says_nothing_of_hands_in_too_every_block_its_cell_must_write() {
    let flow = trial_reviewing_every_time();
    // The opinions are a way back, and are written all the same: the review must write them every time.
    let words = |block: &str, run| format!("The {block} as review wrote it in its run {run}, round 1.");
    assert_eq!(
        Script::default()
            .round(&flow, cell(&flow, "review"), 1, 1, &BTreeMap::new())
            .ends,
        Ends::came(Came::hands_in(vec![
            handed("opinions", &words("opinions", 1), None),
            handed("verdict", &words("verdict", 1), Some("yes")),
        ]))
    );
    // Once they have a version as the run starts, they are written as a change that does not matter.
    let basis = BTreeMap::from([
        (BlockId::from("opinions"), Some(Seq(7))),
        ("verdict".into(), Some(Seq(7))),
    ]);
    assert_eq!(
        Script::default().round(&flow, cell(&flow, "review"), 2, 1, &basis).ends,
        Ends::came(Came::hands_in(vec![
            Handed {
                matters: false,
                ..handed("opinions", &words("opinions", 2), None)
            },
            handed("verdict", &words("verdict", 2), Some("yes")),
        ]))
    );
}

#[test]
fn an_unscripted_trial_whose_review_must_write_its_opinions_reaches_the_merge() {
    let flow = trial_reviewing_every_time();
    let mut work = Work::default();
    let mut clock = 0;
    let mut take = |work: &mut Work, event: Event| {
        clock += 1000;
        handle(&flow, work, Time(clock).into(), event).expect("the loop takes it")
    };
    let wrote = |block: &str, by, value: Option<&str>| Event::Wrote {
        block: block.into(),
        by,
        content: format!("The {block}."),
        matters: true,
        value: value.map(str::to_string),
    };
    // The plan waits for the items its item depends on, and runs once they have ended.
    take(&mut work, wrote("request", Outsider::Person, None));
    let mut effects = take(&mut work, wrote("dependencies", Outsider::Outside, Some("merged")));
    for _ in 0..20 {
        let Some((run, cell, number)) = effects.iter().find_map(|effect| match effect {
            Effect::Round { run, cell, number, .. } => Some((*run, cell.clone(), *number)),
            _ => None,
        }) else {
            break;
        };
        let started = work.records.started.iter();
        let nth = started.clone().filter(|s| s.cell == cell && s.run <= run).count();
        let basis = started
            .clone()
            .find(|s| s.run == run)
            .expect("the run started")
            .basis
            .clone();
        let planned = Script::default().round(&flow, crate::script::cell(&flow, cell.as_str()), nth, number, &basis);
        let Ends::Came(came) = planned.ends else {
            panic!("an unscripted round fails nothing");
        };
        let returned = Event::Returned {
            run,
            came: *came,
            spent: planned.spent,
        };
        effects = take(&mut work, returned);
    }
    assert_eq!(decide::decide(&flow.flow, &work.records), Decision::Ended(End::Merged));
}

#[test]
fn a_choice_is_handed_in_at_the_value_the_script_names_for_it() {
    let flow = trial();
    let script = Script::read("[flows.trial.values]\nverdict = \"no\"\n").unwrap();
    let Ends::Came(came) = script.round(&flow, cell(&flow, "review"), 1, 1, &BTreeMap::new()).ends else {
        panic!("the round hands in");
    };
    assert_eq!(came.writes[0].value.as_deref(), Some("no"));
}

#[test]
fn a_round_takes_what_its_entry_says_and_else_what_the_script_says() {
    let flow = trial();
    let script = Script::read(
        r#"
        [took]
        ms = 900
        usd_micros = 40

        [[flows.trial.rounds]]
        cell = "build"
        run = 2
        took = { ms = 50 }
        hands_in = [{ block = "code", matters = false }]
        observations = ["The greeting has no test."]

        [[flows.trial.rounds]]
        cell = "merge"
        "#,
    )
    .unwrap();
    let planned = script.round(&flow, cell(&flow, "build"), 2, 1, &BTreeMap::new());
    assert_eq!(planned.ms, 50);
    assert_eq!(planned.spent.took.usd_micros, 40);
    let mut came = Came::hands_in(vec![Handed {
        matters: false,
        ..handed("code", "The code as build wrote it in its run 2, round 1.", None)
    }]);
    came.said.observations = vec!["The greeting has no test.".into()];
    assert_eq!(planned.ends, Ends::came(came));
    // The engine's own act takes no cost, whatever the script says of rounds.
    let merge = script.round(&flow, cell(&flow, "merge"), 1, 1, &BTreeMap::new());
    assert_eq!((merge.ms, merge.spent), (900, Spent::NOTHING));
}

// The script's `input_tokens` are the tokens sent fresh, as the program's are; the round's record counts, among the
// tokens sent and not read from the cache, those it says were written to the cache, and tells them apart.
#[test]
fn a_round_the_script_says_wrote_tokens_to_the_cache_keeps_them_apart_from_those_sent_fresh() {
    let flow = trial();
    let script = Script::read(
        r#"
        [took]
        input_tokens = 300
        cache_written_tokens = 2000

        [[flows.trial.rounds]]
        cell = "build"
        run = 2
        took = { cache_written_tokens = 50 }
        "#,
    )
    .unwrap();
    let by_the_script = script.round(&flow, cell(&flow, "build"), 1, 1, &BTreeMap::new()).spent;
    assert_eq!(
        (
            by_the_script.took.uncached_tokens,
            by_the_script.took.cache_written_tokens
        ),
        (300 + 2000, Some(2000))
    );
    let by_its_entry = script.round(&flow, cell(&flow, "build"), 2, 1, &BTreeMap::new()).spent;
    assert_eq!(
        (
            by_its_entry.took.uncached_tokens,
            by_its_entry.took.cache_written_tokens
        ),
        (300 + 50, Some(50))
    );
}

#[test]
fn an_act_says_the_ci_run_it_runs_as_where_its_entry_says() {
    let flow = trial();
    let script = Script::read(
        r#"
        [[flows.trial.rounds]]
        cell = "merge"
        at = "https://github.example/actions/runs/1"
        "#,
    )
    .unwrap();
    let merge = script.round(&flow, cell(&flow, "merge"), 1, 1, &BTreeMap::new());
    assert_eq!(merge.at.as_deref(), Some("https://github.example/actions/runs/1"));
    let again = script.round(&flow, cell(&flow, "merge"), 2, 1, &BTreeMap::new());
    assert_eq!(again.at, None);
}

#[test]
fn a_round_asks_for_what_its_entry_says() {
    let flow = trial();
    let script = Script::read(
        r#"
        [[flows.trial.rounds]]
        cell = "plan"
        asks = [{ tool = "check" }, { tool = "ci", input = "main" }]

        [[flows.trial.rounds]]
        cell = "plan"
        round = 2
        asks = []
        "#,
    )
    .unwrap();
    assert_eq!(
        script.round(&flow, cell(&flow, "plan"), 1, 1, &BTreeMap::new()).ends,
        Ends::came(Came::asks(vec![
            Ask::Tool {
                name: "check".to_string(),
                input: String::new()
            },
            Ask::Tool {
                name: "ci".to_string(),
                input: "main".to_string()
            },
        ]))
    );
    // A round that asks for nothing returns nothing.
    assert_eq!(
        script.round(&flow, cell(&flow, "plan"), 1, 2, &BTreeMap::new()).ends,
        Ends::came(Came::asks(vec![]))
    );
}

#[test]
fn a_round_fails_where_its_entry_says_and_takes_what_it_says() {
    let flow = trial();
    let script = Script::read(
        r#"
        [[flows.trial.rounds]]
        cell = "plan"
        took = { ms = 70, usd_micros = 9 }
        fails = "The agent could not start."
        "#,
    )
    .unwrap();
    let planned = script.round(&flow, cell(&flow, "plan"), 1, 1, &BTreeMap::new());
    assert_eq!(
        planned.ends,
        Ends::Fails {
            why: "The agent could not start.".to_string(),
            failure: decide::run::Failure::Other,
            resets: None,
        }
    );
    assert_eq!((planned.ms, planned.spent.took.usd_micros), (70, 9));
    // The round after it, given the same once the work is let on, does what the script says of it: by default it hands
    // in.
    assert!(matches!(
        script.round(&flow, cell(&flow, "plan"), 1, 2, &BTreeMap::new()).ends,
        Ends::Came(ref came) if came.asks.is_empty()
    ));
}

#[test]
fn a_round_that_hands_in_names_what_it_dealt_with_or_else_deals_with_all_that_ran_it() {
    let flow = trial();
    let script = Script::read(
        r#"
        [[flows.trial.rounds]]
        cell = "plan"
        dealt_with = []
        hands_in = [{ block = "plan", content = "A plan." }]

        [[flows.trial.rounds]]
        cell = "plan"
        round = 2
        hands_in = [{ block = "plan", content = "A plan." }]
        "#,
    )
    .unwrap();
    assert_eq!(
        script.round(&flow, cell(&flow, "plan"), 1, 1, &BTreeMap::new()).ends,
        Ends::came(Came::works(Vec::new(), vec![handed("plan", "A plan.", None)]))
    );
    assert_eq!(
        script.round(&flow, cell(&flow, "plan"), 1, 2, &BTreeMap::new()).ends,
        Ends::came(Came::hands_in(vec![handed("plan", "A plan.", None)]))
    );
}

#[test]
fn a_round_that_does_not_hand_in_is_told_it_says_nothing_of_what_it_dealt_with() {
    let script = Script::read(
        r#"
        [[flows.trial.rounds]]
        cell = "plan"
        dealt_with = []
        asks = []
        "#,
    )
    .unwrap();
    assert_eq!(
        script.check(&[trial()]),
        ["flows.trial.rounds[0]: only a round that hands in says what it dealt with"]
    );
}

#[test]
fn a_round_that_fails_is_told_it_neither_hands_in_nor_asks() {
    let script = Script::read(
        r#"
        [[flows.trial.rounds]]
        cell = "plan"
        fails = "No."
        asks = [{ tool = "ci" }]

        [[flows.trial.rounds]]
        cell = "build"
        fails = "No."
        hands_in = []
        "#,
    )
    .unwrap();
    assert_eq!(
        script.check(&[trial()]),
        [
            "flows.trial.rounds[0]: a round that fails neither hands in nor asks",
            "flows.trial.rounds[1]: a round that fails neither hands in nor asks",
        ]
    );
}

#[test]
fn a_tool_answers_what_the_script_says_or_what_it_ran_on() {
    let script = Script::read("[tools.ci]\nanswer = \"Green.\"\nms = 30\n").unwrap();
    assert_eq!(script.tool("ci", "main"), ("Green.".to_string(), 30));
    assert_eq!(script.tool("lint", "main"), ("lint ran on: main".to_string(), TOOL_MS));
}
