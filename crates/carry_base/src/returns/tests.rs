//! The reading of a return, on a small flow laid out one thing to a file: an agent cell, `write`, on the line
//! `engineer`, which watches what people ask for (`request`), its own questions (`write_questions`) and its line's owner
//! messages (`engineer_owner_messages`), and writes the plan, a choice `ok` it hands in every time and its questions,
//! and may ask for one tool, `query`; and the merge after it, which `ok` runs, so that the work does not end with a run
//! of `write`. What is written beside the flows is the repository's own.

mod adversarial;
mod checks;
mod groups;

use std::collections::{BTreeMap, BTreeSet};

use serde_json::json;

use super::*;

use crate::beside;

const FLOW: &str = r#"
name = "returning"
order = ["write", "merge"]
data = ["request"]
tools = ["query"]

[limits]
runs = 3
returns = 2
calls = 40
leaves = 3
"#;

const WRITE: &str = r#"
title = "Write"
kind = "agent"
line = "engineer"
task = "Write the plan from the request."
watches = ["request", "write_questions", "engineer_owner_messages"]
outputs = ["plan", "ok", "write_questions"]
must_write = ["ok"]

[kinds]
request = "latest"
write_questions = "all"
engineer_owner_messages = { new_entries = 3 }
"#;

const MERGE: &str = r#"
title = "Merge"
kind = "engine"
act = "merge"
watches = ["ok"]
"#;

/// The small flow, compiled against what it names. It is made of the same text every time, so a process compiles it
/// once, at its first use, and every later use takes a copy.
fn flow() -> Compiled {
    static ONCE: std::sync::OnceLock<Compiled> = std::sync::OnceLock::new();
    ONCE.get_or_init(|| compiled(FLOW, WRITE, &[])).clone()
}

/// A small flow of these definitions of the flow and of `write`, with the merge after it, the files of the small flow
/// and these beside them, compiled against what the small flow names.
fn compiled(flow: &str, write: &str, more: &[(&str, &str)]) -> Compiled {
    let files = [
        ("lines/engineer.toml", ""),
        ("blocks/plan.toml", "shown = true\n"),
        ("blocks/ok.toml", "values = [\"yes\", \"no\"]\nshown = true\n"),
        ("../data/request.toml", "from = \"owner\"\n"),
        (
            "../data/of_a_line/owner_messages.toml",
            include_str!("../../../../flow/data/of_a_line/owner_messages.toml"),
        ),
        (
            "../data/of_a_cell/questions.toml",
            concat!(
                "name = \"{cell}_questions\"\nfrom = \"answer\"\nrecords_entries = true\ninterrupts = true\n",
                "shown = true\n\n[shape]\ntype = \"array\"\n\n[writes]\n",
                "text = \"`{question}`, version {version}, answered:\\n- option {option}, {does}: {follows}\"\n",
                "why = \"\\nWhy: {why}\"\n",
                "asked = \"`{question}`, version {version}, asked: {ask}{options}{recommends}{waits}\"\n",
                "asked_anew = \"`{question}`, version {version}, asked anew in place of version {was}: {ask}{options}{recommends}{waits}\"\n",
                "option = \"\\n- option {option}, {does}: {follows}\"\n",
                "recommends = \"\\nRecommended: option {option}.\"\n",
                "waits = \"\\nThe work waits for the answer.\"\n",
                "goes_on = \"\\nThe work goes on by the recommendation.\"\n",
                "withdrawn = \"`{question}`, version {was}, withdrawn.{reason}\"\n",
            ),
        ),
        (
            "../agents/waits.toml",
            include_str!("../../../../flow/agents/waits.toml"),
        ),
    ];
    let source = flow::Source {
        flow: flow.to_string(),
        cells: BTreeMap::from([
            ("write".to_string(), write.to_string()),
            ("merge".to_string(), MERGE.to_string()),
        ]),
        files: (files.iter().chain(more))
            .map(|(path, text)| (path.to_string(), text.to_string()))
            .collect(),
    };
    let names = |names: &[&str]| names.iter().map(|n| n.to_string()).collect::<BTreeSet<_>>();
    let has = flow::Has {
        sources: names(&["answer", "conversation"]),
        acts: names(&["merge"]),
        tools: names(&["query"]),
        ..Default::default()
    };
    flow::compile(&source, &has)
        .unwrap_or_else(|faults| panic!("the small flow does not compile: {}", test_support::short(&faults)))
}

/// The cell `write`.
fn cell(flow: &Compiled) -> &CellSpec {
    (flow.cells.iter())
        .find(|c| c.id.as_str() == "write")
        .expect("the cell")
}

/// What came back, read against the cell `write`.
fn read(r: &Value) -> Result<Came, String> {
    let flow = flow();
    came(r, &flow, cell(&flow), &beside()).map(|reading| reading.came)
}

fn handed(block: &str, content: &str, matters: bool, value: Option<&str>) -> Handed {
    Handed {
        block: block.into(),
        content: content.to_string(),
        matters,
        value: value.map(str::to_string),
    }
}

/// A return that does the cell's work: it dealt with what people asked for, and writes the plan and its choice.
fn work() -> Value {
    json!({"outcome": {
        "dealt_with": ["request"],
        "outputs": {"plan": "Greet by name.", "ok": {"value": "yes", "why": "It says how."}},
    }})
}

/// What [`work`] is read as.
fn worked() -> Came {
    Came {
        dealt_with: Some(vec!["request".into()]),
        writes: vec![
            handed("plan", "Greet by name.", true, None),
            handed("ok", "It says how.", true, Some("yes")),
        ],
        ..Came::default()
    }
}

#[test]
fn what_the_cell_watches_and_its_tools_are_those_of_the_flow() {
    let flow = flow();
    let write = cell(&flow);
    let watches: Vec<&str> = write.watches.iter().map(|w| w.name.as_str()).collect();
    assert_eq!(watches, ["request", "write_questions", "engineer_owner_messages"]);
    assert_eq!(write.tools, ["query"]);
    assert_eq!(write.must_write, [BlockId::from("ok")]);
}

#[test]
fn a_return_of_the_work_is_read_what_it_dealt_with_as_its_blocks_a_choice_s_why_as_its_content() {
    assert_eq!(read(&work()), Ok(worked()));
}

#[test]
fn a_block_named_as_written_with_its_meaning_unchanged_runs_no_cell() {
    let mut r = work();
    r["outcome"]["meaning_unchanged"] = json!(["plan"]);
    let mut expected = worked();
    expected.writes[0].matters = false;
    assert_eq!(read(&r), Ok(expected));
}

// Whether the line replied to the owner's messages a return names is what the driver knows from the item's
// conversation (`Unmet::NotReplied`); the reading only says what the return named.
#[test]
fn a_return_that_names_the_lines_owner_messages_is_read_as_naming_them_and_leaves_the_reply_to_the_driver() {
    let mut r = work();
    r["outcome"]["dealt_with"] = json!(["request", "engineer_owner_messages"]);
    let came = read(&r).expect("it is read");
    assert_eq!(came.found, []);
    assert_eq!(
        came.dealt_with,
        Some(vec!["request".into(), "engineer_owner_messages".into()])
    );
}

// What a cell may write is its outputs, and nothing else: a block that is not among them is sent back, a cell's
// questions and its line's owner messages as any other, and none of it is taken, no question kept nor message written.
#[test]
fn a_block_that_is_not_among_the_cell_s_outputs_is_found_the_questions_and_the_record_alike() {
    // The cell writes neither: both are still the flow's, written by their sources, and given to it.
    let narrow = compiled(
        FLOW,
        &WRITE.replace(
            r#"outputs = ["plan", "ok", "write_questions"]"#,
            r#"outputs = ["plan", "ok"]"#,
        ),
        &[],
    );
    let mut r = work();
    r["outcome"]["outputs"]["engineer_owner_messages"] = json!("By first name.");
    r["outcome"]["outputs"]["write_questions"] = json!([
        {"name": "which", "waits": true, "recommends": 1, "ask": "Which name?",
            "options": [{"does": "first name", "follows": "warmer"}]},
    ]);
    r["outcome"]["outputs"]["nowhere"] = json!("x");
    let came = came(&r, &narrow, cell(&narrow), &beside()).expect("it is read").came;
    let not = |block: &str| Unmet::NotAnOutput { block: block.into() };
    let found = [not("engineer_owner_messages"), not("nowhere"), not("write_questions")];
    assert_eq!(came.found, found);
    assert_eq!(came.writes, worked().writes);
    assert!(came.said.questions.is_empty(), "{:?}", came.said);
    // The cell that writes its questions takes them; the owner's messages no cell writes.
    let came = read(&r).expect("it is read");
    assert_eq!(came.found, [not("engineer_owner_messages"), not("nowhere")]);
    assert_eq!(came.said.questions.len(), 1);
    assert_eq!(came.writes, worked().writes);
}

// The work's questions are a list of questions: written as anything else, as a text, the return is not of its form.
#[test]
fn the_work_s_questions_not_written_as_a_list_of_questions_are_not_of_the_form() {
    for questions in [json!("None."), json!({"name": "q"}), json!([{"name": "q"}])] {
        let mut r = work();
        r["outcome"]["outputs"]["write_questions"] = questions.clone();
        assert!(read(&r).is_err(), "{questions} is taken");
    }
    let mut r = work();
    r["outcome"]["outputs"]["write_questions"] = json!([]);
    assert_eq!(read(&r), Ok(worked()), "none asked");
}

#[test]
fn what_a_return_says_beside_its_work_is_kept() {
    let mut r = work();
    r["outcome"]["observations"] = json!(["The greeting has no test."]);
    r["outcome"]["outputs"]["write_questions"] = json!([
        {"name": "which_name", "waits": true, "recommends": 1, "ask": "Which name?",
            "options": [{"does": "first name", "follows": "warmer"}]},
        {"withdraw": "old", "why": "Settled by the request."},
    ]);
    let said = *read(&r).expect("it is read").said;
    assert_eq!(
        said,
        Said {
            questions: vec![
                Question::Asked {
                    name: "which_name".to_string(),
                    waits: true,
                    recommends: Some(1),
                    ask: "Which name?".to_string(),
                    options: vec![Way {
                        does: "first name".to_string(),
                        follows: "warmer".to_string(),
                    }],
                    about: None,
                    reasons: BTreeMap::new(),
                },
                Question::Withdrawn {
                    name: "old".to_string(),
                    why: "Settled by the request.".to_string(),
                },
            ],
            observations: vec!["The greeting has no test.".into()],
            waits_for_questions: None,
        }
    );
    assert!(said.waits());
}

#[test]
fn a_question_is_kept_as_the_agent_wrote_it_and_asks_for_no_call_whether_or_not_it_waits() {
    let mut r = work();
    r["outcome"]["outputs"]["write_questions"] = json!([
        {"name": "which_name", "waits": true, "recommends": 2, "ask": "Which name? {options}",
            "options": [{"does": "the first", "follows": "warmer {ask}"}, {"does": "the full", "follows": "formal"}]},
        {"name": "later", "waits": false, "recommends": 1, "ask": "Which colour?",
            "options": [{"does": "blue", "follows": "calm"}]},
    ]);
    let came = read(&r).expect("it is read");
    assert_eq!(came.asks, [], "a question is no call");
    assert_eq!(came.writes, worked().writes, "it does the cell's work beside");
    let Question::Asked { ask, recommends, .. } = &came.said.questions[0] else {
        panic!("the question is asked: {:?}", came.said.questions);
    };
    assert_eq!((ask.as_str(), *recommends), ("Which name? {options}", Some(2)));
    assert_eq!(came.said.questions.len(), 2);
    assert!(came.found.is_empty(), "{:?}", came.found);
}

// A session begun while questions said whether the option taken goes into the design tree has that mark in its form: a
// question its return marks is read, and kept as one that says nothing of it.
#[test]
fn a_question_a_session_of_before_marks_for_the_design_tree_is_kept_without_the_mark() {
    let option = json!([{"does": "blue", "follows": "calm"}]);
    let asked = |marked: Option<serde_json::Value>| {
        let mut question = json!({"name": "q", "waits": false, "recommends": 1, "ask": "Which?", "options": option});
        if let Some(mark) = marked {
            question["tree"] = mark;
        }
        let mut r = work();
        r["outcome"]["outputs"]["write_questions"] = json!([question]);
        read(&r).expect("it is read")
    };
    let unmarked = asked(None);
    assert_eq!(unmarked.said.questions.len(), 1);
    for mark in [json!(true), json!(false), json!(null)] {
        assert_eq!(asked(Some(mark)), unmarked);
    }
}

#[test]
fn a_question_that_recommends_none_of_its_options_or_has_the_name_of_the_engine_s_own_is_found() {
    let mut r = work();
    let option = json!([{"does": "blue", "follows": "calm"}]);
    r["outcome"]["outputs"]["write_questions"] = json!([
        {"name": "none", "waits": false, "recommends": 0, "ask": "Which?", "options": option},
        {"name": "past", "waits": false, "recommends": 2, "ask": "Which?", "options": option},
        {"name": "empty", "waits": true, "recommends": 1, "ask": "Which?", "options": []},
        {"name": "protected_files", "waits": false, "recommends": 1, "ask": "Which?", "options": option},
        {"withdraw": "protected_files", "why": "Settled."},
    ]);
    let found = read(&r).expect("it is read").found;
    let named = |name: &str| name.to_string();
    assert_eq!(
        found,
        [
            Unmet::NotAnOption { name: named("none") },
            Unmet::NotAnOption { name: named("past") },
            Unmet::NotAnOption { name: named("empty") },
            Unmet::QuestionTaken {
                name: named("protected_files")
            },
            Unmet::QuestionTaken {
                name: named("protected_files")
            },
        ]
    );
}

/// The architect's flow as the repository defines it, compiled against what the engine has for it.
fn architect() -> Compiled {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../flow/architect");
    let source = flow::read(&dir).expect("the architect's flow is read");
    let names = |names: &[&str]| names.iter().map(|n| n.to_string()).collect::<BTreeSet<_>>();
    let has = flow::Has {
        sources: names(&[
            "answer",
            "answering",
            "architects",
            "happened",
            "main",
            "owner_waits",
            "session",
            "start",
            "running",
            "talks",
            "tree",
            "conversation",
        ]),
        acts: names(&["place", "adopt"]),
        tools: names(&["act", "item_text", "look", "query", "version", "conversation"]),
        ..Default::default()
    };
    flow::compile(&source, &has).unwrap_or_else(|faults| {
        panic!(
            "the architect's flow does not compile: {}",
            test_support::short(&faults)
        )
    })
}

// The question a test of an answer names is the engine's to ask from the first round of the cell it is asked in, before
// the engine has asked it once: a return of the architect's P1 that asks or withdraws `follow`, the question of the
// test `followed`, is found to take its name, whatever its form. Fails where only the engine's question of a protected
// change is refused as the return is read, so that P1's first draft could ask `follow` itself.
#[test]
fn a_question_a_test_of_an_answer_names_is_found_taken_before_the_engine_first_asks_it() {
    let flow = architect();
    let p1 = (flow.cells.iter())
        .find(|c| c.id.as_str() == "P1")
        .expect("the cell P1");
    let option = json!([{"does": "Follow", "follows": "it is the policy"}, {"does": "Do not", "follows": "it is not"}]);
    let r = json!({"outcome": {
        "dealt_with": ["policy_change"],
        "outputs": {
            "policy_draft": "Red items first.",
            "p1_questions": [
                {"name": "follow", "waits": false, "recommends": 1, "ask": "Follow it?", "options": option},
                {"name": "follow", "withdrawn": "Drafted anew."},
            ],
        },
    }});
    let found = came(&r, &flow, p1, &beside()).expect("it is read").came.found;
    let taken = Unmet::QuestionTaken {
        name: "follow".to_string(),
    };
    assert_eq!(found, [taken.clone(), taken]);
}

// Why a return says the work changes each file the project protects is taken from the return that does the cell's
// work, as it wrote it, for the engine's look at the branch.
#[test]
fn why_a_return_changes_each_protected_file_is_read_for_the_look_at_the_branch() {
    let flow = flow();
    let reading = |r: &Value| came(r, &flow, cell(&flow), &beside()).expect("it is read");
    let mut r = work();
    r["outcome"]["protected_changes"] = json!({"AGENTS.md": "The guide must say it.", "flow/cell.toml": " Needed. "});
    let said = reading(&r);
    let expected = BTreeMap::from([
        ("AGENTS.md".to_string(), "The guide must say it.".to_string()),
        ("flow/cell.toml".to_string(), " Needed. ".to_string()),
    ]);
    assert_eq!(said.protected, expected);
    // Nothing else of the reading changes.
    assert_eq!(said.came, worked(), "it changes nothing else of the reading");
    // Left out, null, or written as a string that holds it.
    assert_eq!(reading(&work()).protected, BTreeMap::new());
    r["outcome"]["protected_changes"] = Value::Null;
    assert_eq!(reading(&r).protected, BTreeMap::new());
    r["outcome"]["protected_changes"] = json!(r#"{"AGENTS.md": "The guide must say it."}"#);
    assert_eq!(
        reading(&r).protected,
        BTreeMap::from([expected.into_iter().next().unwrap()])
    );
    // A reason that is no text is not of the form.
    r["outcome"]["protected_changes"] = json!({"AGENTS.md": 3});
    assert!(came(&r, &flow, cell(&flow), &beside()).is_err());
    let tools = json!({"tools": {"query": [{"sql": "select 1"}]}});
    assert_eq!(reading(&tools).protected, BTreeMap::new());
}

// A return that asks for tools may say why the work changes the files the engine asks the reason of, under the same two
// fields: they are read for the look at the branch and are no tool it asks for. Fails where they are read as tools,
// which the cell may not ask for, or where they are left unread.
#[test]
fn why_a_return_that_asks_for_tools_changes_files_is_read_beside_its_calls() {
    let flow = flow();
    let reading = |r: &Value| came(r, &flow, cell(&flow), &beside()).expect("it is read");
    let said = reading(&json!({"tools": {
        "query": [{"sql": "select 1"}],
        "protected_changes": {"AGENTS.md": "The guide must say it."},
        "expected_changes": r#"{"data/a.txt": "The plan says two."}"#,
    }}));
    let protected = BTreeMap::from([("AGENTS.md".to_string(), "The guide must say it.".to_string())]);
    let expected = BTreeMap::from([("data/a.txt".to_string(), "The plan says two.".to_string())]);
    assert_eq!((said.protected, said.expected), (protected.clone(), expected));
    let asked = Came::asks(vec![Ask::Tool {
        name: "query".to_string(),
        input: r#"{"sql":"select 1"}"#.to_string(),
    }]);
    assert_eq!(said.came, asked);
    // A reason that is no text is not of the form.
    let not_text = json!({"tools": {"protected_changes": {"AGENTS.md": 3}}});
    assert!(came(&not_text, &flow, cell(&flow), &beside()).is_err());
}

#[test]
fn a_return_of_both_kinds_is_found_so_whatever_each_holds() {
    let r = json!({"outcome": {"observations": ["x"]}, "tools": {}});
    assert_eq!(read(&r).expect("it is read").found, [Unmet::AsksAndWorks]);
}

#[test]
fn why_what_came_back_cannot_be_read_is_said_in_the_words_of_the_files() {
    let unreadable = beside().sent_back.unreadable_why;
    let why = read(&json!("does the work")).unwrap_err();
    let (opening, _) = unreadable
        .not_of_its_form
        .split_once("{error}")
        .expect("the words say what the reading said");
    assert!(why.starts_with(opening), "{why}");
    let why = read(&json!({"tools": {"query": {"sql": "select 1"}}})).unwrap_err();
    assert_eq!(why, unreadable.requests_not_a_list.replace("{name}", "query"));
}

#[test]
fn a_return_that_asks_for_tools_asks_one_call_for_each_request_and_deals_with_nothing() {
    let r = json!({"tools": {"query": [{"sql": "select 1"}, {"sql": "select 2"}]}});
    let asks = vec![
        Ask::Tool {
            name: "query".to_string(),
            input: r#"{"sql":"select 1"}"#.to_string(),
        },
        Ask::Tool {
            name: "query".to_string(),
            input: r#"{"sql":"select 2"}"#.to_string(),
        },
    ];
    assert_eq!(read(&r), Ok(Came::asks(asks)));
}

#[test]
fn what_only_the_reading_can_see_wrong_is_found_in_the_order_of_the_return() {
    let r = json!({
        "outcome": {
            "dealt_with": ["request", "on_nothing"],
            "meaning_unchanged": ["ghost"],
            "outputs": {
                "plan": {"value": "yes", "why": "no"},
                "ok": 3,
                "nowhere": "x",
            },
        },
        "tools": {"browse": [{"url": "x"}]},
    });
    let came = read(&r).expect("it is read");
    assert_eq!(
        came.found,
        [
            Unmet::NotWatched {
                name: "on_nothing".to_string()
            },
            Unmet::NoValue { block: "ok".into() },
            Unmet::NotAnOutput {
                block: "nowhere".into()
            },
            Unmet::UnchangedNotWritten { block: "ghost".into() },
            Unmet::NotATool {
                name: "browse".to_string()
            },
            Unmet::AsksAndWorks,
        ]
    );
    // A block that is no choice written as one is handed in so, for the run's check to find.
    assert_eq!(came.writes, [handed("plan", "no", true, Some("yes"))]);
    assert_eq!(came.dealt_with, Some(vec!["request".into()]));
}

// What a return names that the cell is given but that did not run its round, or names twice, is the run's check to
// read (crate `decide`, `standing_names`): the reading finds nothing wrong with it and keeps each name as written.
#[test]
fn a_name_the_cell_is_given_is_read_as_written_however_often_it_is_named() {
    let r = json!({"outcome": {"dealt_with": ["request", "request", "engineer_owner_messages", "write_questions"]}});
    let came = read(&r).expect("it is read");
    assert_eq!(came.found, []);
    let names: Vec<BlockId> = ["request", "request", "engineer_owner_messages", "write_questions"]
        .into_iter()
        .map(BlockId::from)
        .collect();
    assert_eq!(came.dealt_with, Some(names));
}

// A block the cell writes, named as written with its meaning unchanged and not written, changes nothing and is not
// found; a name that is none of the cell's outputs is, as a block's name written wrong.
#[test]
fn a_block_the_cell_writes_named_as_unchanged_and_not_written_is_read_as_nothing() {
    let mut r = work();
    r["outcome"]["outputs"] = json!({"ok": {"value": "yes", "why": "It says how."}});
    r["outcome"]["meaning_unchanged"] = json!(["plan"]);
    let came = read(&r).expect("it is read");
    assert_eq!(came.found, []);
    assert_eq!(came.writes, [handed("ok", "It says how.", true, Some("yes"))]);
    r["outcome"]["meaning_unchanged"] = json!(["plan", "ghost"]);
    assert_eq!(
        read(&r).expect("it is read").found,
        [Unmet::UnchangedNotWritten { block: "ghost".into() }]
    );
}

#[test]
fn a_form_written_as_a_string_or_wrapped_in_one_key_is_read() {
    let text = work().to_string();
    for r in [
        json!(text),
        json!(format!("{text}}}")),
        json!(format!("{text}\n]}}")),
        json!({"return": work()}),
        json!({"return": text}),
        json!({"outcome": work()["outcome"].to_string()}),
    ] {
        assert_eq!(read(&r), Ok(worked()), "{r}");
    }
    assert!(read(&json!(format!("{text} and more"))).is_err());
    assert!(read(&json!({"return": work(), "more": 1})).is_err());
}

#[test]
fn a_block_the_cell_writes_beside_outputs_is_read_as_written_in_them() {
    let outcome = |outputs: Value, beside: Value| {
        let mut outcome = json!({"dealt_with": ["request"], "outputs": outputs});
        outcome
            .as_object_mut()
            .unwrap()
            .extend(beside.as_object().unwrap().clone());
        json!({"outcome": outcome})
    };
    let plan = json!("Greet by name.");
    let ok = json!({"value": "yes", "why": "It says how."});
    for r in [
        outcome(json!({}), json!({"plan": plan, "ok": ok})),
        outcome(json!({"plan": plan}), json!({"ok": ok})),
        outcome(json!({"ok": ok}).to_string().into(), json!({"plan": plan})),
        outcome(json!(null), json!({"plan": plan, "ok": ok})),
    ] {
        assert_eq!(read(&r), Ok(worked()), "{r}");
    }
    // The cell's questions are read as they are in `outputs`, whatever shape they are written in.
    let question =
        json!({"name": "q", "waits": false, "recommends": 1, "ask": "Which?", "options": [], "withdrawn": null});
    let inside = read(&outcome(
        json!({"plan": plan, "ok": ok, "write_questions": [question]}),
        json!({}),
    ));
    for questions in [json!([question]), json!([question]).to_string().into()] {
        let beside = read(&outcome(
            json!({"plan": plan, "ok": ok}),
            json!({"write_questions": questions}),
        ));
        assert!(beside.is_ok());
        assert_eq!(beside, inside);
    }
}

#[test]
fn a_block_that_is_none_of_the_cell_s_outputs_beside_outputs_is_not_read() {
    for beside in [
        json!({"reply": "Yes."}),
        json!({"request": "Greet."}),
        json!({"merge": "x"}),
    ] {
        let mut r = work();
        r["outcome"]
            .as_object_mut()
            .unwrap()
            .extend(beside.as_object().unwrap().clone());
        assert!(read(&r).is_err(), "{r} is taken");
    }
}

#[test]
fn a_block_written_both_beside_outputs_and_in_them_is_not_read_and_left_as_written() {
    let mut r = work();
    r["outcome"]["plan"] = json!("Greet at noon.");
    let error = read(&r).expect_err("it is taken");
    assert!(error.contains("plan"), "{error}");
    let outputs = ["plan", "ok", "write_questions"];
    let normal = normalised(&r, &["write_questions"], &outputs);
    assert_eq!(normal["outcome"]["plan"], json!("Greet at noon."));
    assert_eq!(normal["outcome"]["outputs"], r["outcome"]["outputs"]);
}

#[test]
fn outputs_that_is_not_an_object_is_left_as_written_with_a_block_beside_it() {
    let r = json!({"outcome": {"dealt_with": [], "plan": "Greet.", "outputs": "not a table"}});
    let outputs = ["plan", "ok", "write_questions"];
    let normal = normalised(&r, &["write_questions"], &outputs);
    assert_eq!(normal["outcome"]["outputs"], json!("not a table"));
    assert_eq!(normal["outcome"]["plan"], json!("Greet."));
    let error = read(&r).expect_err("it is taken");
    assert!(!error.contains("missing field"), "{error}");
}

#[test]
fn a_block_beside_outputs_is_moved_as_it_was_written() {
    let r = json!({"outcome": {"dealt_with": [], "ok": {"value": "yes"}, "outputs": {"plan": "Greet."}}});
    let outputs = ["plan", "ok", "write_questions"];
    let moved = normalised(&r, &["write_questions"], &outputs);
    assert_eq!(
        moved["outcome"]["outputs"],
        json!({"plan": "Greet.", "ok": {"value": "yes"}})
    );
    assert!(moved["outcome"].get("ok").is_none());
    // The choice is as short as it was written, so it is still found to have no why.
    assert!(!read(&r).expect("it is read").found.is_empty());
}

#[test]
fn a_list_or_the_blocks_left_out_null_or_written_as_a_string_is_read() {
    let r = json!({"outcome": {
        "dealt_with": "[\"request\"]",
        "meaning_unchanged": null,
        "observations": null,
        "outputs": work()["outcome"]["outputs"].to_string(),
    }});
    assert_eq!(read(&r), Ok(worked()));
    // So are the work's questions, among the blocks.
    for questions in [json!(null), json!("[]")] {
        let mut r = work();
        r["outcome"]["outputs"]["write_questions"] = questions;
        assert_eq!(read(&r), Ok(worked()));
    }
    let nothing = Came {
        dealt_with: Some(Vec::new()),
        ..Came::default()
    };
    assert_eq!(read(&json!({})), Ok(nothing.clone()));
    assert_eq!(read(&json!({"outcome": {}})), Ok(nothing.clone()));
    assert_eq!(read(&json!({"outcome": null})), Ok(nothing.clone()));
    assert_eq!(read(&json!({"tools": {"query": null}})), Ok(nothing));
}

#[test]
fn a_null_of_the_other_shape_of_a_question_is_left_out() {
    let r = json!({"outcome": {"outputs": {"write_questions": [
        {"name": "q", "waits": false, "recommends": 1, "ask": "Which?", "options": [], "withdrawn": null},
        {"name": "p", "withdrawn": "No longer.", "waits": null, "ask": null},
        {"withdraw": "p", "why": "No longer.", "name": null, "ask": null},
        {"name": "q", "waits": false, "recommends": 1, "ask": "Which?", "options": [], "withdraw": null, "why": null},
    ]}}});
    let questions = read(&r).expect("it is read").said.questions;
    assert!(matches!(&questions[0], Question::Asked { name, .. } if name == "q"));
    assert!(matches!(&questions[1], Question::Withdrawn { name, .. } if name == "p"));
    assert_eq!(questions[1], questions[2]);
    assert_eq!(questions[0], questions[3]);
}

#[test]
fn what_an_item_requires_is_never_made_up() {
    for r in [
        json!({"outcome": {"outputs": {"write_questions": [{"name": "q", "waits": false, "recommends": 1, "options": []}]}}}),
        json!({"outcome": {"outputs": {"write_questions": [{"name": "q", "waits": null, "recommends": 1, "ask": "Which?",
            "options": []}]}}}),
        json!({"outcome": {"outputs": {"write_questions": [{"name": null, "withdrawn": "No longer."}]}}}),
        json!({"outcome": {"outputs": {"write_questions": [{"withdraw": "q"}]}}}),
        json!({"outcome": {"outputs": {"write_questions": [{"name": "q", "why": "No longer."}]}}}),
        json!({"outcome": {"outputs": {"write_questions": [{"withdraw": "q", "withdrawn": "No longer."}]}}}),
        json!({"outcome": {"outputs": {"write_questions": [{"withdraw": "q", "why": "Done.", "name": "q"}]}}}),
        json!({"outcome": {"outputs": {"write_questions": [{"name": "q", "waits": false, "recommends": 1, "ask": "Which?",
            "options": [{"does": "this"}]}]}}}),
    ] {
        assert!(read(&r).is_err(), "{r} is taken");
    }
}

// Why a return says the work changes each file of the project's expected values is taken from the return that does the
// cell's work, as it wrote it, for the engine's look at the branch; a return of a session begun before the form had the
// field has none to say.
#[test]
fn why_a_return_changes_each_expected_file_is_read_for_the_look_at_the_branch() {
    let flow = flow();
    let reading = |r: &Value| came(r, &flow, cell(&flow), &beside()).expect("it is read");
    let mut r = work();
    r["outcome"]["expected_changes"] = json!({"data/a.txt": "The plan says two."});
    let said = reading(&r);
    let expected = BTreeMap::from([("data/a.txt".to_string(), "The plan says two.".to_string())]);
    assert_eq!(said.expected, expected);
    assert_eq!(said.protected, BTreeMap::new(), "it is no reason for a protected file");
    assert_eq!(said.came, worked(), "it changes nothing else of the reading");
    // Left out, as a form without the field has it, or null.
    assert_eq!(reading(&work()).expected, BTreeMap::new());
    r["outcome"]["expected_changes"] = Value::Null;
    assert_eq!(reading(&r).expected, BTreeMap::new());
    // A reason that is no text is not of the form.
    r["outcome"]["expected_changes"] = json!({"data/a.txt": 3});
    assert!(came(&r, &flow, cell(&flow), &beside()).is_err());
    let tools = json!({"tools": {"query": [{"sql": "select 1"}]}});
    assert_eq!(reading(&tools).expected, BTreeMap::new());
}

#[test]
fn a_return_in_its_form_is_read_as_it_was() {
    let r = json!({"outcome": {
        "dealt_with": ["request"],
        "meaning_unchanged": [],
        "observations": [],
        "protected_changes": {"AGENTS.md": "The guide must say it."},
        "expected_changes": {"data/a.txt": "The plan says two."},
        "outputs": {"plan": "Greet.", "write_questions": []},
    }});
    let outputs = ["plan", "ok", "write_questions"];
    assert_eq!(normalised(&r, &["write_questions"], &outputs), r);
    let tools = json!({"tools": {"query": [{"sql": "select 1"}]}});
    assert_eq!(normalised(&tools, &["write_questions"], &outputs), tools);
}

// Left out, `waits_for_questions` keeps the names of a wait that stands, and the empty list ends it, so the two are
// read apart; a flow that does not say `named_waits` has no such field.
#[test]
fn the_questions_a_return_waits_for_are_read_apart_where_left_out_and_where_empty() {
    let flow = compiled(&format!("named_waits = true\n{FLOW}"), WRITE, &[]);
    let waited = |waits_for: Option<Value>| {
        let mut r = work();
        if let Some(waits_for) = waits_for {
            r["outcome"]["waits_for_questions"] = waits_for;
        }
        let reading = came(&r, &flow, cell(&flow), &beside()).expect("it is read");
        reading.came.said.waits_for_questions
    };
    assert_eq!(waited(None), None);
    assert_eq!(waited(Some(json!(null))), None);
    assert_eq!(waited(Some(json!([]))), Some(vec![]));
    assert_eq!(waited(Some(json!(["way"]))), Some(vec!["way".into()]));
    let mut r = work();
    r["outcome"]["waits_for_questions"] = json!(["way"]);
    assert!(read(&r).is_err(), "a flow with no named waits takes the field");
}

#[test]
fn a_return_not_of_its_form_is_not_read() {
    for r in [
        json!({"outcome": {}, "more": 1}),
        json!({"outcome": {"dealt_with": [], "more": 1}}),
        json!({"outcome": {"dealt_with": [1]}}),
        json!({"outcome": {"outputs": ["plan"]}}),
        json!({"tools": {"query": {"sql": "select 1"}}}),
        json!({"tools": []}),
        json!({"outcome": {"reply": "Yes."}}),
        json!("does the work"),
    ] {
        assert!(read(&r).is_err(), "{r} is taken");
    }
}

// A return asks a tool at most as often as the tool's file lets one return ask it (`requests`): one more is found,
// saying how often and the bound, and the reading still lists every call, for the run's check to send the return back.
// Fails where the bound is not read from the tool's file, or where a return at the bound is found wrong.
#[test]
fn a_tool_asked_more_often_than_its_file_lets_one_return_ask_it_is_found() {
    let most = beside().tools["query"].requests;
    let asking = |count: usize| {
        let requests: Vec<Value> = (0..count).map(|n| json!({"sql": format!("select {n}")})).collect();
        read(&json!({"tools": {"query": requests}})).expect("it is read")
    };
    assert_eq!(asking(most).found, []);
    let over = asking(most + 1);
    assert_eq!(
        over.found,
        [Unmet::TooManyRequests {
            name: "query".to_string(),
            count: most + 1,
            most,
        }]
    );
    assert_eq!(over.asks.len(), most + 1);
}

// A text its block's file bounds in lines (`most_lines`) is taken within the bound, the whitespace at its end not
// counted, and found and not taken past it, saying how many lines it holds and the bound. Fails where a line past the
// bound is taken, or where the blank end of a text at the bound counts.
#[test]
fn a_text_past_the_most_lines_its_block_holds_is_found_and_not_taken() {
    let flow = compiled(FLOW, WRITE, &[("blocks/plan.toml", "shown = true\nmost_lines = 3\n")]);
    let writing = |plan: &str| {
        let r = json!({"outcome": {
            "dealt_with": ["request"],
            "outputs": {"plan": plan, "ok": {"value": "yes", "why": "It says how."}},
        }});
        came(&r, &flow, cell(&flow), &beside()).expect("it is read").came
    };
    let within = writing("One.\n\nThree.\n\n");
    assert_eq!(within.found, []);
    assert!(within.writes.iter().any(|w| w.block.as_str() == "plan"));
    let past = writing("One.\nTwo.\nThree.\nFour.");
    assert_eq!(
        past.found,
        [Unmet::TooManyLines {
            block: "plan".into(),
            lines: 4,
            most: 3,
        }]
    );
    assert!(!past.writes.iter().any(|w| w.block.as_str() == "plan"));
}
