//! The system prompt of each line of the engineer's flow as the repository defines it (`flow/engineer`), made from
//! the files beside it (`flow/agents`) and the project's declaration (`wf-agents.toml`).

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use flow::agents::{self, Agents, Declaration};
use flow::system::{self, Of, Part, Piece, Settings};
use flow::{CellSpec, Compiled, Has, Kind};

/// The directory that holds the repository's flows.
fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../flow")
}

/// The engineer's flow, compiled against what the engine has for it.
fn engineer() -> Compiled {
    compiled(&flow::read(&root().join("engineer")).expect("the engineer's flow is read"))
}

// The engineer's flow says when a work leads the merge queue: after ten conflicts with main once its code review has
// passed (flow/engineer/flow.toml). Fails where the flow says otherwise or not at all.
#[test]
fn the_engineers_flow_leads_after_ten_conflicts_once_the_review_has_passed() {
    let said = engineer().merge_first.expect("the flow says when a work leads");
    assert_eq!(
        (said.conflicts, said.done.as_str(), said.value.as_str()),
        (10, "review_ok", "yes")
    );
}

/// The engineer's flow with its line `engineer` taking the project's principles whole, compiled as [`engineer`] is.
fn engineer_taking_principles() -> Compiled {
    let mut source = flow::read(&root().join("engineer")).expect("the engineer's flow is read");
    let line = (source.files.get_mut("lines/engineer.toml")).expect("the line engineer has its file");
    line.push_str("\nentry_kinds = [\"principle\"]\n");
    compiled(&source)
}

/// A flow compiled against what the engine has for the engineer's flow.
fn compiled(source: &flow::Source) -> Compiled {
    let names = |names: &[&str]| names.iter().map(|n| n.to_string()).collect::<BTreeSet<_>>();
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
        ..Default::default()
    };
    flow::compile(source, &has).expect("the flow compiles")
}

fn beside() -> Agents {
    crate::support::read_beside()
}

/// The repository's declaration, read as the engine reads a project's.
fn declaration(agents: &Agents) -> Declaration {
    let text = std::fs::read_to_string(root().join("../wf-agents.toml")).expect("the declaration is read");
    Declaration::read(&text, "wf-agents.toml", agents).expect("the declaration is a declaration")
}

/// Each file of the project, by its path, as a text that says which it is.
fn project(path: &str) -> Result<Option<String>, String> {
    Ok(Some(format!("The text of {path}.\n")))
}

/// The files under a directory of the project: none, as for a project whose design tree has no such directory.
fn nothing_under(_: &str) -> Result<Vec<String>, String> {
    Ok(Vec::new())
}

/// The agent cells of the line.
fn cells<'a>(flow: &'a Compiled, line: &str) -> Vec<&'a CellSpec> {
    (flow.cells.iter())
        .filter(|c| c.kind == Kind::Agent && c.line.as_deref() == Some(line))
        .collect()
}

/// The text of the pieces, each place by its name, as the files write it.
fn as_written(pieces: &[Piece]) -> String {
    (pieces.iter())
        .map(|piece| match piece {
            Piece::Text { text } => text.clone(),
            Piece::Slot { name } => format!("{{{name}}}"),
        })
        .collect()
}

/// The settings the texts name, each with a value.
fn settings(agents: &Agents) -> Settings {
    Settings::of(Some(&declaration(agents)), &agents.installation, |name| {
        Some(format!("the value of {name}"))
    })
}

/// The system prompt as it is sent, its places filled as the engine fills them.
fn sent(parts: &[Part], agents: &Agents) -> String {
    let fill = |name: &str| match name {
        "your_line" => Some("YOUR LINE".to_string()),
        "store" => Some(String::new()),
        "named_checks" => Some("THE CHECKS".to_string()),
        "measure" => Some("THE MEASURE".to_string()),
        _ => None,
    };
    system::prompt(parts, &settings(agents), fill).expect("the prompt is made")
}

// The system prompt is the line's: every cell of a line is given the same parts, and the same bytes, made again as
// another session of the line begins.
#[test]
fn the_system_prompt_is_the_same_bytes_for_every_cell_of_a_line_and_every_session_of_it() {
    let (flow, agents) = (engineer(), beside());
    let lines: BTreeSet<&str> = flow.cells.iter().filter_map(|c| c.line.as_deref()).collect();
    assert!(lines.contains("engineer") && lines.len() > 1, "{lines:?}");
    for line in lines {
        let of_cell = |cell: &CellSpec| {
            system::parts(
                &agents,
                Some(&declaration(&agents)),
                &flow,
                cell,
                project,
                nothing_under,
            )
            .expect("the parts are made")
        };
        let cells = cells(&flow, line);
        let first = sent(&of_cell(cells[0]), &agents);
        for cell in &cells {
            assert_eq!(of_cell(cell), of_cell(cells[0]), "{line}: {}", cell.id.as_str());
            assert_eq!(sent(&of_cell(cell), &agents), first, "{line}: {}", cell.id.as_str());
        }
        // Another session of the line, from the same files read again, begins with the same bytes.
        let again = beside();
        let parts = system::parts(
            &again,
            Some(&declaration(&again)),
            &flow,
            cells[0],
            project,
            nothing_under,
        )
        .expect("the parts are made");
        assert_eq!(sent(&parts, &again), first, "{line}");
    }
    assert!(cells(&flow, "engineer").len() > 1);
}

// The parts stand in the order `session.toml` names them: the project's files, each headed by its path; the tree's
// rules, which are the engine's words; the sets of rules the line takes, in its order; the engine's words; how a cell
// returns.
#[test]
fn a_lines_system_prompt_holds_the_parts_session_toml_names_in_its_order() {
    let (flow, agents) = (engineer(), beside());
    let parts = system::parts(
        &agents,
        Some(&declaration(&agents)),
        &flow,
        cells(&flow, "engineer")[0],
        project,
        nothing_under,
    )
    .unwrap();
    let named: Vec<(Of, &str, &str)> = (parts.iter())
        .map(|p| (p.of, p.name.as_str(), p.source.as_str()))
        .collect();
    assert_eq!(
        named,
        [
            (Of::Project, "guide", "AGENTS.md"),
            (Of::Project, "constitution", "design/constitution.md"),
            (Of::Words, "tree_rules.md", "flow/agents/tree_rules.md"),
            (Of::Rules, "general", "flow/agents/rules/general.md"),
            (Of::Rules, "engineering", "flow/agents/rules/engineering.md"),
            (Of::Words, "how_you_work_here.md", "flow/agents/how_you_work_here.md"),
            (Of::Returns, "how_you_return", "flow/agents/return/return.toml"),
        ]
    );
    // The guide is the first part, read as the project's file, under the path of its file (design document
    // `data-and-context`, 24).
    assert_eq!(as_written(&parts[0].pieces), "# `AGENTS.md`\n\nThe text of AGENTS.md.");
    assert_eq!(as_written(&parts[3].pieces), agents.rules["general"].text.trim_end());
    assert_eq!(
        as_written(&parts[5].pieces),
        agents.words["how_you_work_here.md"].trim_end()
    );
    // Each line is given the sets of rules its file names, in their order, and no other.
    for cell in flow.cells.iter().filter(|c| c.kind == Kind::Agent) {
        let parts = system::parts(
            &agents,
            Some(&declaration(&agents)),
            &flow,
            cell,
            project,
            nothing_under,
        )
        .unwrap();
        let rules: Vec<&String> = (parts.iter()).filter(|p| p.of == Of::Rules).map(|p| &p.name).collect();
        assert_eq!(rules, cell.system.iter().collect::<Vec<_>>(), "{}", cell.id.as_str());
    }
    // As sent, the engine's words have their place filled, and the settings the texts name, but for the project's
    // files, their values beside them.
    let sent = sent(&parts, &agents);
    assert!(sent.starts_with("# `AGENTS.md`\n\nThe text of AGENTS.md.\n\n# `design/constitution.md`"));
    assert!(sent.contains("You work in the current directory. YOUR LINE"), "{sent}");
    assert!(
        sent.contains("`agents.subagents.most` (the value of agents.subagents.most)"),
        "{sent}"
    );
    assert!(
        sent.contains("`owner.language` (the value of owner.language)"),
        "{sent}"
    );
    assert!(!sent.contains("{your_line}") && !sent.contains("{store}"), "{sent}");
}

/// The files under a directory of the project as a checkout would list them, out of order and with a file that is not
/// Markdown among them: the principles of the project's design tree, a concept's file and its subdirectory's among
/// them.
fn principles_under(dir: &str) -> Result<Vec<String>, String> {
    let files = ["b.md", "notes.txt", "a/x.md", "a.md"];
    Ok(files.iter().map(|file| format!("{dir}{file}")).collect())
}

// A line whose file names the principles among the kinds of the design tree's entries it takes whole is given, after
// the constitution, every Markdown file under the principles' directory of the project's tree, each whole under its
// path, in the byte order of the paths, which puts a concept's file before its subdirectory's; what such a file names
// is given as the project wrote it. Every line that names no kind is given what it was given before.
#[test]
fn a_line_that_takes_the_principles_holds_each_of_their_files_whole_in_order_and_the_other_lines_are_unchanged() {
    let (agents, plain, taking) = (beside(), engineer(), engineer_taking_principles());
    let declared = declaration(&agents);
    let read = |path: &str| match path {
        "design/principles/a/x.md" => Ok(Some("# X\n\nIn `owner.language`.\n\n".to_string())),
        _ => project(path),
    };
    let listed = |dir: &str| {
        assert_eq!(
            dir, "design/principles/",
            "the principles' directory under the project's tree"
        );
        principles_under(dir)
    };
    let cell = cells(&taking, "engineer")[0];
    let parts = system::parts(&agents, Some(&declared), &taking, cell, read, listed).expect("the parts are made");
    let named: Vec<(Of, &str, &str)> = (parts.iter())
        .map(|p| (p.of, p.name.as_str(), p.source.as_str()))
        .collect();
    assert_eq!(
        named,
        [
            (Of::Project, "guide", "AGENTS.md"),
            (Of::Project, "constitution", "design/constitution.md"),
            (Of::EntryKind, "principle", "design/principles/"),
            (Of::Words, "tree_rules.md", "flow/agents/tree_rules.md"),
            (Of::Rules, "general", "flow/agents/rules/general.md"),
            (Of::Rules, "engineering", "flow/agents/rules/engineering.md"),
            (Of::Words, "how_you_work_here.md", "flow/agents/how_you_work_here.md"),
            (Of::Returns, "how_you_return", "flow/agents/return/return.toml"),
        ]
    );
    let principles = "# `design/principles/a.md`\n\nThe text of design/principles/a.md.\n\n\
                      # `design/principles/a/x.md`\n\n# X\n\nIn `owner.language`.\n\n\
                      # `design/principles/b.md`\n\nThe text of design/principles/b.md.";
    assert_eq!(as_written(&parts[2].pieces), principles);
    let told = sent(&parts, &agents);
    let constitution = "# `design/constitution.md`\n\nThe text of design/constitution.md.";
    assert!(
        told.contains(&format!("{constitution}\n\n{principles}\n\n# The design tree")),
        "{told}"
    );
    // Every line that names no kind is given the same bytes as in the flow where no line names one.
    let lines: BTreeSet<&str> = plain.cells.iter().filter_map(|c| c.line.as_deref()).collect();
    assert!(lines.len() > 1, "{lines:?}");
    for line in lines.into_iter().filter(|line| *line != "engineer") {
        let of = |flow: &Compiled| {
            let parts = system::parts(&agents, Some(&declared), flow, cells(flow, line)[0], read, listed);
            sent(&parts.expect("the parts are made"), &agents)
        };
        assert_eq!(of(&taking), of(&plain), "{line}");
    }
    let parts = system::parts(
        &agents,
        Some(&declared),
        &plain,
        cells(&plain, "engineer")[0],
        read,
        listed,
    )
    .unwrap();
    assert!(!parts.iter().any(|p| p.of == Of::EntryKind), "{parts:?}");
}

// The architect's rules name the settings of the installation they need, each one `installation.toml` lists, so that
// each is given with its value beside it: a setting it does not list would be given bare, with no value, unseen.
#[test]
fn the_architects_rules_name_installation_settings_each_given_with_its_value() {
    let agents = beside();
    let rules = &agents.rules["architect"].text;
    let settings = Settings::of(None, &agents.installation, |name| Some(format!("the value of {name}")));
    let named = settings.named_in(rules).expect("every setting named has a value");
    for name in [
        "owner.language",
        "items.children_warn",
        "items.title_max",
        "agents.levels",
        "engine.project",
    ] {
        assert!(named.contains(&format!("`{name}` (the value of {name})")), "{name}");
    }
}

// A message to the owner is written in the owner's language: the words of the tool `conversation` name
// `owner.language`, and the prompt of every line, the tester's too, whose read-only cell writes no block the owner reads,
// gives its value beside it. Fails where the tool's words say nothing of the language, or where a line's prompt gives
// the name bare.
#[test]
fn every_lines_prompt_tells_it_to_write_to_the_owner_in_the_owners_language_with_its_value() {
    let (flow, agents) = (engineer(), beside());
    let lines: BTreeSet<&str> = (flow.cells.iter())
        .filter(|c| c.kind == Kind::Agent)
        .filter_map(|c| c.line.as_deref())
        .collect();
    assert!(lines.contains("tester"), "{lines:?}");
    for line in lines {
        let cell = cells(&flow, line)[0];
        let parts = system::parts(
            &agents,
            Some(&declaration(&agents)),
            &flow,
            cell,
            project,
            nothing_under,
        )
        .expect("the parts are made");
        let sent = sent(&parts, &agents);
        let told = "project architect sends through `act`. Write to `owner` plainly, in `owner.language` (the value of \
                    owner.language).";
        assert!(sent.contains(told), "{line}:\n{sent}");
    }
}

// A line that names a kind of entries `tree.toml` does not have makes no prompt, and says which; the compile refuses
// such a line, so the files beside the flows are made to lack the kind by hand.
#[test]
fn a_kind_of_entries_the_tree_rules_lack_makes_no_prompt_and_is_said() {
    let (mut agents, taking) = (beside(), engineer_taking_principles());
    let declared = declaration(&agents);
    let cell = cells(&taking, "engineer")[0];
    agents.acts.tree.format.kinds.retain(|kind| kind.kind != "principle");
    let wrong = system::parts(&agents, Some(&declared), &taking, cell, project, principles_under).unwrap_err();
    assert_eq!(
        wrong,
        ["agents/tree.toml has no kind of entries `principle`, which a line takes"]
    );
}

// The prompt says where the text of an earlier version came from and how to get it again. A return carries no
// number and a summary need not include the text.
#[test]
fn the_prompt_says_where_an_earlier_version_came_from_and_how_to_get_it_again() {
    let (flow, agents) = (engineer(), beside());
    let parts = system::parts(
        &agents,
        Some(&declaration(&agents)),
        &flow,
        cells(&flow, "engineer")[0],
        project,
        nothing_under,
    )
    .unwrap();
    let sent = sent(&parts, &agents).split_whitespace().collect::<Vec<_>>().join(" ");
    let told = "Its text was in the message that gave it or your return that handed it in without a number. \
                The tool `version` gives it again.";
    assert!(sent.contains(told), "{sent}");
    assert!(!sent.contains("by its block's name and its number"), "{sent}");
}

// How a cell returns holds the words of every field of the engine's and of every tool the flow names, each as its file
// writes it.
#[test]
fn how_you_return_holds_each_fields_and_each_flow_tools_words() {
    let (flow, agents) = (engineer(), beside());
    let told = as_written(&system::how_you_return(&agents, &flow).unwrap());
    assert!(told.starts_with(&agents.returns.how_you_return.heading), "{told}");
    assert!(!agents.fields.is_empty());
    for (name, field) in &agents.fields {
        assert!(told.contains(field.words.trim_end()), "{name}:\n{told}");
    }
    let tools = flow::form::tools(&flow);
    assert_eq!(
        tools,
        ["fork", "query", "run_tests", "version", "conversation", "item_text"]
    );
    for name in tools {
        assert!(told.contains(agents.tools[name].words.trim_end()), "{name}:\n{told}");
    }
    // What a cell that writes a block is told of writing it is no part of what the line shares: a cell's questions and
    // its words among them.
    let words: Vec<(&str, &str)> = (flow.blocks.iter())
        .filter_map(|(name, b)| b.words.as_deref().map(|w| (name.as_str(), w)))
        .collect();
    assert!(words.iter().any(|(name, _)| *name == "r1_questions"), "{words:?}");
    for (name, words) in words {
        assert!(!told.contains(words.trim()), "{name}:\n{told}");
    }
}

#[test]
fn how_you_return_of_a_flow_with_no_named_waits_says_nothing_of_the_field() {
    let (flow, agents) = (architect(), beside());
    let told = as_written(&system::how_you_return(&agents, &flow).unwrap());
    let words = agents.fields["waits_for_questions"].words.trim_end();
    assert!(!told.contains(words), "{told}");
    assert!(!told.contains("waits_for_questions"), "{told}");
}

#[test]
fn the_system_prompt_says_how_many_requests_each_tool_takes_per_return() {
    let (flow, mut agents) = (engineer(), beside());
    agents.tools.get_mut("fork").expect("the fork tool is defined").requests = 6;
    let declared = declaration(&agents);
    let parts = system::parts(
        &agents,
        Some(&declared),
        &flow,
        cells(&flow, "engineer")[0],
        project,
        nothing_under,
    )
    .expect("the parts are made");
    let prompt = sent(&parts, &agents);
    let heading = "## What you may ask the engine for";
    let (_, tools) = prompt.split_once(heading).expect("the tool instructions are sent");
    let expected = format!(
        "Maximum requests per return: `fork` 6, `query` {}, `run_tests` {}, `version` {}, `conversation` {}, \
         `item_text` {}.",
        agents.tools["query"].requests,
        agents.tools["run_tests"].requests,
        agents.tools["version"].requests,
        agents.tools["conversation"].requests,
        agents.tools["item_text"].requests,
    );
    assert!(
        tools.lines().any(|line| line == expected),
        "expected {expected:?} below {heading}"
    );
}

/// The architect's flow, compiled against what the engine has for it.
fn architect() -> Compiled {
    let source = flow::read(&root().join("architect")).expect("the architect's flow is read");
    let names = |names: &[&str]| names.iter().map(|n| n.to_string()).collect::<BTreeSet<_>>();
    let has = Has {
        sources: names(&[
            "completion_hold",
            "answer",
            "answering",
            "architects",
            "happened",
            "owner_waits",
            "main",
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
    flow::compile(&source, &has).expect("the architect's flow compiles")
}

// What the architect's prompt says of the tools: the introduction in its words, one line of the limits of the tools the
// flow names in its order, and a complete `look` example that is one request of two views, as the form holds a return
// of `look`: a list of requests, each a list of at most ten views. Fails where the prompt lacks the limits line, says
// the example as one list of views, or the example is not a return's `tools`.
#[test]
fn the_architects_prompt_says_each_tools_limit_and_gives_look_as_one_request_of_two_views() {
    let (flow, agents) = (architect(), beside());
    let declared = declaration(&agents);
    let cell = cells(&flow, "project_architect")[0];
    let parts =
        system::parts(&agents, Some(&declared), &flow, cell, project, nothing_under).expect("the parts are made");
    let prompt = sent(&parts, &agents);
    let heading = "## What you may ask the engine for";
    let (_, tools) = prompt.split_once(heading).expect("the tool instructions are sent");
    let introduction = format!(
        "\n\nEach `tools` field lists its tool's requests. Requests run together. The cell resumes with their results.\n\
         Maximum requests per return: `look` {}, `act` {}, `query` {}, `version` {}, `conversation` {}, \
         `item_text` {}.\n\n",
        agents.tools["look"].requests,
        agents.tools["act"].requests,
        agents.tools["query"].requests,
        agents.tools["version"].requests,
        agents.tools["conversation"].requests,
        agents.tools["item_text"].requests,
    );
    assert!(tools.starts_with(&introduction), "{tools}");
    let (_, look) = tools.split_once("`look`:").expect("the look instructions are sent");
    let (_, example) = look.split_once("Example: `").expect("look opens with its example");
    let (example, _) = example.split_once('`').expect("the example is in backquotes");
    let returned: serde_json::Value = serde_json::from_str(example).expect("the example is a return");
    let requests = returned["tools"]["look"]
        .as_array()
        .expect("look holds a list of requests");
    assert_eq!(requests.len(), 1, "{example}");
    assert!(requests.len() <= agents.tools["look"].requests, "{example}");
    let views = requests[0].as_array().expect("a request is a list of views");
    assert_eq!(
        views,
        &[serde_json::json!({"item": 721}), serde_json::json!({"items": 0})]
    );
}

// A text the session names that the files read do not hold is a fault of what was given, said with its name, and is no
// empty part of the prompt. The files are made to disagree by hand, since reading them gives each text the session names.
// Fails where the missing text is taken as an empty one.
#[test]
fn a_text_the_session_names_that_was_not_read_is_a_fault_and_not_an_empty_part() {
    let (flow, mut agents) = (engineer(), beside());
    let declared = declaration(&agents);
    let cell = cells(&flow, "engineer")[0];
    assert!(system::parts(&agents, Some(&declared), &flow, cell, project, nothing_under).is_ok());
    agents.words.clear();
    let wrong = system::parts(&agents, Some(&declared), &flow, cell, project, nothing_under).unwrap_err();
    assert!(
        wrong
            .iter()
            .any(|said| said.ends_with(": the text the session names is not among those read")),
        "{wrong:?}"
    );
}

// A field the form names that no file defines is a fault of what was given, said with the list that names it, and is no
// field left out of what a cell is told of how it returns. Fails where the field is left out unsaid.
#[test]
fn a_field_the_form_names_that_no_file_defines_is_a_fault_and_not_left_out_of_how_you_return() {
    let (flow, mut agents) = (engineer(), beside());
    let name = agents
        .returns
        .form
        .outcome
        .first()
        .expect("the form names a field")
        .clone();
    assert!(system::how_you_return(&agents, &flow).is_ok());
    agents.fields.remove(&name);
    let wrong = system::how_you_return(&agents, &flow).unwrap_err();
    assert!(
        wrong
            .iter()
            .any(|said| said.contains(&format!("names `{name}`, which agents/return/fields/ does not define"))),
        "{wrong:?}"
    );
}

// A field the tool kind holds beside its requests is such a field too: one no file defines would be left out of the form,
// and an agent could not give the reason the engine asks for. Fails where the name is taken unsaid.
#[test]
fn a_field_the_kind_that_asks_for_tools_names_that_no_file_defines_is_a_fault() {
    let (flow, mut agents) = (engineer(), beside());
    assert!(system::how_you_return(&agents, &flow).is_ok());
    agents.returns.form.tools.push("misspelled".to_string());
    let wrong = system::how_you_return(&agents, &flow).unwrap_err();
    let named = "the form's tools names `misspelled`, which agents/return/fields/ does not define";
    assert!(wrong.iter().any(|said| said.contains(named)), "{wrong:?}");
}

// Every setting the texts of every line name has a value where the installation gives each it names one: the prompt is
// made; with one given none, it is not, and the setting is said with the file that holds the words that name it, a
// tool's own file for the words of a tool.
#[test]
fn a_setting_the_texts_name_with_no_value_makes_no_prompt() {
    let (flow, mut agents) = (engineer(), beside());
    let parts = system::parts(
        &agents,
        Some(&declaration(&agents)),
        &flow,
        cells(&flow, "engineer")[0],
        project,
        nothing_under,
    )
    .unwrap();
    let fills = |name: &str| ["your_line", "store", "named_checks", "measure"].contains(&name);
    assert_eq!(system::check(&parts, &settings(&agents), fills), Vec::<String>::new());
    // The way the project names its tests, which the words of `run_tests` name, given as the installation's here, with
    // no value; and the subagents an agent may start.
    let mut declared = declaration(&agents);
    declared.project.remove("test_names");
    agents.installation.names.push("project.test_names".to_string());
    let lacking = Settings::of(Some(&declared), &agents.installation, |name| {
        (!["agents.subagents.most", "project.test_names"].contains(&name)).then(|| "a value".to_string())
    });
    let fill = |name: &str| Some(name.to_string());
    let wrong = system::prompt(&parts, &lacking, fill).unwrap_err();
    assert_eq!(
        wrong,
        [
            "flow/agents/rules/general.md: names the setting `agents.subagents.most`, which has no value",
            "flow/agents/return/return.toml: names the setting `project.test_names`, which has no value"
        ]
    );
    assert_eq!(
        system::check(&parts, &lacking, fills),
        [
            "flow/agents/rules/general.md: names the setting `agents.subagents.most`, which has no value",
            "flow/agents/tools/run_tests.toml: names the setting `project.test_names`, which has no value"
        ]
    );
}

// What fills the place of a tool's words is the tool's own words for each way the installation runs it, which the
// start checks with the tool's file: the words of `run_tests` say which checks an agent may name by a place, not by a
// setting.
#[test]
fn a_tools_place_is_filled_from_its_own_file() {
    let (flow, agents) = (engineer(), beside());
    let run_tests = &agents.tools["run_tests"];
    assert!(
        run_tests.words.contains("checks among {named_checks};"),
        "{}",
        run_tests.words
    );
    let ways: Vec<&str> = run_tests.places["named_checks"].keys().map(String::as_str).collect();
    assert_eq!(ways, ["batch", "named", "none_named", "whole"]);
    assert!(!agents.installation.names.iter().any(|n| n.starts_with("github.")));
    let parts = system::parts(
        &agents,
        Some(&declaration(&agents)),
        &flow,
        cells(&flow, "engineer")[0],
        project,
        nothing_under,
    )
    .unwrap();
    let returns = parts.iter().find(|p| p.of == Of::Returns).expect("how a cell returns");
    for words in run_tests.places["named_checks"].values() {
        assert!(
            returns
                .texts
                .iter()
                .any(|t| t.source == "flow/agents/tools/run_tests.toml" && &t.text == words),
            "{words}"
        );
    }
    // What it says of measurements is a place of its own, with words for a project that declares a measure workflow and
    // none for one that does not.
    assert!(run_tests.words.contains("{measure}"), "{}", run_tests.words);
    let ways: Vec<&str> = run_tests.places["measure"].keys().map(String::as_str).collect();
    assert_eq!(ways, ["declared", "each", "none", "open"]);
    assert!(run_tests.places["measure"]["none"].is_empty());
    let declared = &run_tests.places["measure"]["declared"];
    assert!(
        returns
            .texts
            .iter()
            .any(|t| t.source == "flow/agents/tools/run_tests.toml" && &t.text == declared),
        "{declared}"
    );
}

// Ordinary agent rounds read the current project notice. Every agent cell gets each question as it stands with its
// answer (item #1833), and takes conversation messages only for its own line (data-and-context, 33, 35, 45).
#[test]
fn every_agent_gets_the_questions_but_only_its_own_lines_messages() {
    let flow = engineer();
    for cell in flow.cells.iter().filter(|c| c.kind == Kind::Agent) {
        let id = cell.id.as_str();
        let alike: Vec<_> = (cell.given.iter())
            .take_while(|g| g.list == flow::Listed::EveryAgent)
            .collect();
        let questions = if flow.flow.messages_only(&cell.id) {
            assert!(cell.project_notice(&flow).is_none(), "{id}");
            alike.as_slice()
        } else {
            let (notice, questions) = alike.split_first().expect("the shared input begins with the notice");
            assert_eq!(notice.block.as_str(), flow::PROJECT_NOTICE, "{id}");
            assert_eq!(notice.kind, flow::InputKind::Latest, "{id}");
            assert!(cell.project_notice(&flow).is_some(), "{id}");
            questions
        };
        assert!(!questions.is_empty(), "{id}");
        for given in questions {
            let block = given.block.as_str();
            assert_eq!(given.kind, flow::InputKind::OpenAndAnswered, "{id}: {block}");
            assert!(block.ends_with("_questions"), "{id}: {block}");
        }
        for given in cell.given.iter().filter(|g| g.block.as_str().ends_with("_messages")) {
            let line = cell.line.as_ref().expect("a cell given messages has a line");
            assert!(
                given.block.as_str().starts_with(&format!("{line}_")),
                "{id}: {}",
                given.block
            );
            // Messages that ask for nothing are only read; every other is watched.
            let listed = match given.block.as_str().ends_with("_fyi_messages") {
                true => flow::Listed::Reads,
                false => flow::Listed::Watches,
            };
            assert_eq!(given.list, listed, "{id}: {}", given.block);
        }
        assert!(!cell.watches.is_empty(), "{id}");
    }
}

/// The words of `run_tests` that say a result, as the repository's file beside the flows has them.
fn result_words() -> agents::ResultWords {
    let mut beside = beside();
    let tool = beside.tools.remove("run_tests").expect("the tool run_tests has a file");
    *tool.result.expect("the file of run_tests says a result")
}

/// A test that failed, as a result of `run_tests` says it, saying `said`.
fn failed_saying(words: &agents::ResultWords, name: &str, said: &str) -> String {
    let fenced = system::fenced(said);
    let line = agents::fill(&words.test, &[("name", name), ("became", &words.failed), ("time", "")]);
    format!("{line}\n{}", agents::fill(&words.output, &[("said", &fenced)]))
}

/// Lines of ten bytes each, each different.
fn lines_of(n: usize) -> String {
    (0..n)
        .map(|i| format!("line {i:04}\n"))
        .collect::<String>()
        .trim_end()
        .to_string()
}

/// What a text cut by `ResultWords::given` holds: the lines kept before the marker, the lines kept after it, and the
/// lines and bytes the marker says were left out, the marker being exactly as the words say it for them.
fn kept_and_left(words: &agents::ResultWords, cut: &str, whole: &str) -> (usize, usize) {
    let at = cut
        .lines()
        .position(|l| l.starts_with('[') && l.contains(" of what it said are left out]"));
    let at = at.unwrap_or_else(|| panic!("a marker is in {cut}"));
    let lines: Vec<&str> = cut.lines().collect();
    let (head, tail) = (lines[..at].join("\n"), lines[at + 1..].join("\n"));
    let (kept_lines, size) = (at + (lines.len() - at - 1), whole.len());
    let left_lines = whole.lines().count() - kept_lines;
    let left_bytes = size - head.len() - tail.len();
    let marker = (words.output_cut)
        .replace("{lines}", &left_lines.to_string())
        .replace("{bytes}", &left_bytes.to_string());
    assert_eq!(
        lines[at], marker,
        "the marker says what was left out, in the words of the file"
    );
    (left_lines, left_bytes)
}

// What a test that failed said is given in at most the bytes the words of `run_tests` allow, its beginning and its end
// with the lines and the bytes left out said between them, and what another test said, and every line outside what
// tests said, is given as it was: one test does not take the room of the others. The records keep the text whole, which
// the function does not touch.
#[test]
fn a_test_that_said_more_than_the_bound_is_given_as_its_beginning_and_its_end_and_the_others_whole() {
    let words = result_words();
    let said = lines_of(40_000);
    let before = failed_saying(&words, "tests::a", "a panicked");
    let after = format!(
        "{}\nThe jobs:\n- lint: passed",
        failed_saying(&words, "tests::c", "c panicked")
    );
    let middle = failed_saying(&words, "tests::b", &said);
    let result = format!("{before}\n{middle}\n{after}");
    let given = words.given(&result);
    assert!(given.starts_with(&format!("{before}\n")), "{given}");
    assert!(given.ends_with(&format!("\n{after}")), "{given}");
    let between = &given[before.len() + 1..given.len() - after.len() - 1];
    let said_in = between.split_once("```\n").expect("a fence opens").1;
    let said_in = said_in.rsplit_once("\n```").expect("a fence closes").0;
    assert!(
        said_in.len() <= words.output_bytes,
        "{} of {}",
        said_in.len(),
        words.output_bytes
    );
    assert!(
        said_in.starts_with("line 0000\n") && said_in.ends_with("\nline 39999"),
        "{said_in}"
    );
    let (left_lines, left_bytes) = kept_and_left(&words, said_in, &said);
    assert!(
        left_lines > 39_000 && left_bytes > 390_000,
        "{left_lines} lines, {left_bytes} bytes"
    );
    assert!(given.len() < 3 * words.output_bytes, "{} bytes", given.len());
}

// A test that said no more than the bytes allowed is given byte for byte, however many tests there are and wherever
// they stand, and so is a text that has no test's words.
#[test]
fn what_no_test_said_more_than_the_bound_of_is_given_byte_for_byte() {
    let words = result_words();
    let exactly = "x".repeat(words.output_bytes);
    let result = format!(
        "The fast workflow ran: 0 of 3 tests passed.\n{}\n{}\n{}\nThe jobs:\n- lint: passed",
        failed_saying(&words, "tests::a", &exactly),
        failed_saying(&words, "tests::b", "short\n\nwith a blank line  "),
        failed_saying(&words, "tests::c", ""),
    );
    assert_eq!(words.given(&result), result);
    assert_eq!(words.given("nothing of tests here"), "nothing of tests here");
    assert_eq!(words.given(""), "");
}

// What an agent's test printed cannot pass for the structure of the result: its fence is longer than any run of
// backquotes in it, so words that read as another test's output inside it are part of what it said and are cut with
// it, once, and the next test stays whole.
#[test]
fn words_inside_what_a_test_said_that_read_as_a_tests_output_are_cut_with_it_once() {
    let words = result_words();
    let inner = failed_saying(&words, "tests::inner", &lines_of(3000));
    let said = format!("{}\n{inner}\n{}", lines_of(3000), lines_of(3000));
    let next = failed_saying(&words, "tests::next", "next panicked");
    let result = format!("{}\n{next}", failed_saying(&words, "tests::outer", &said));
    let given = words.given(&result);
    assert!(given.ends_with(&format!("\n{next}")), "{given}");
    assert_eq!(given.matches(" of what it said are left out]").count(), 1, "{given}");
    assert!(
        given.len() < result.len() / 4 && given.len() < 3 * words.output_bytes,
        "{} bytes",
        given.len()
    );
}

// Words of a test's output that no closed fence follows are left as they are, and the rest of the text is still read.
#[test]
fn an_output_whose_fence_is_not_closed_or_not_there_is_left_as_it_was() {
    let words = result_words();
    let said = lines_of(2000);
    let unclosed = format!("  What it said:\n```\n{said}");
    assert_eq!(words.given(&unclosed), unclosed);
    let bare = format!("  What it said:\n{said}");
    assert_eq!(words.given(&bare), bare);
    // Not at the start of a line, it is no output.
    let inline = format!("a test said  What it said:\n```\n{said}\n```");
    assert_eq!(words.given(&inline), inline);
    // A later output that is well made is cut, after one that is not.
    let both = format!("{bare}\n{}", failed_saying(&words, "tests::b", &said));
    let given = words.given(&both);
    assert!(given.starts_with(&bare) && given.len() < bare.len() + 3 * words.output_bytes);
}

// A result of the size of the check that no round could take, a test that printed three and a half million bytes, is
// given in the bytes the words allow.
#[test]
fn a_test_that_said_three_and_a_half_million_bytes_is_given_in_the_bytes_allowed() {
    let words = result_words();
    let said = "state of the work é\n".repeat(3_500_000 / 21);
    let said = said.trim_end();
    let result = failed_saying(&words, "tests::many_works", said);
    assert!(result.len() > 3_400_000);
    let given = words.given(&result);
    assert!(given.len() < 3 * words.output_bytes, "{} bytes", given.len());
}

// What the check before the merge found of the tests, and what each call of `run_tests` gave, are said in the words of
// `run_tests`, so the engineer's flow says of its blocks `check` and `test_runs` that they hold test results, and the
// cell that is given one is given what each test said cut. No other block of the flow says it. The two datums of the
// calls hold each result whole, so each says how much of a version a message gives.
#[test]
fn the_engineers_check_block_holds_test_results_and_the_cell_that_fixes_what_it_found_is_given_it() {
    let flow = engineer();
    let fixes = flow
        .cells
        .iter()
        .find(|c| c.id == "I1".into())
        .expect("I1 is in the flow");
    assert!(fixes.given.iter().any(|g| g.block == "check".into()));
    let holding: Vec<_> = (flow.blocks.iter())
        .filter(|(_, b)| b.holds_test_results)
        .map(|(name, _)| name.as_str())
        .collect();
    assert_eq!(holding, ["check", "reach_failed", "test_runs"]);
    let given = |block: &str| flow.blocks[&block.into()].given_bytes.map(|bytes| bytes.get());
    assert_eq!(
        (given("test_runs"), given("fork_runs"), given("check")),
        (Some(20_000), Some(12_000), None)
    );
}

// Every test that failed keeps the ends of what it said, however many of them said a great deal: each one's first and
// last line are in what is given, each is cut once, and the result is no longer than the tests' bounds add up to, so
// the first long test does not take the room of those after it.
#[test]
fn each_of_many_tests_that_said_a_great_deal_is_given_its_own_beginning_and_end() {
    let words = result_words();
    let tests = 12;
    let result: String = (0..tests)
        .map(|n| {
            let said = format!("BEGIN {n}\n{}\nEND {n}", lines_of(5000));
            failed_saying(&words, &format!("tests::t{n}"), &said)
        })
        .collect::<Vec<_>>()
        .join("\n");
    let given = words.given(&result);
    for n in 0..tests {
        assert!(
            given.contains(&format!("BEGIN {n}\n")) && given.contains(&format!("\nEND {n}\n")),
            "test {n} lost an end: {given}"
        );
    }
    assert_eq!(given.matches(" of what it said are left out]").count(), tests);
    // Each is at most its bound with the words around it: a name line, the words of the output, two fences.
    assert!(
        given.len() < tests * (words.output_bytes + 400),
        "{} bytes of {tests} tests",
        given.len()
    );
}

// What a test said in one line, as a program that prints its whole state on one line does, is given as the beginning
// and the end of that line, cut at characters, and the marker says no whole line was left out: the bytes before, the
// bytes left out and the bytes after are the bytes the line had.
#[test]
fn a_test_that_said_three_and_a_half_million_bytes_in_one_line_is_given_its_two_ends_at_characters() {
    let words = result_words();
    // Characters of two, three and four bytes, so that the places the two ends are cut at fall inside a character
    // whatever the room they are given.
    let said = format!("{{\"state\":\"{}\"}}", "é€😀".repeat(388_889));
    assert!(!said.contains('\n') && said.len() > 3_500_000);
    let given = words.given(&failed_saying(&words, "tests::one_line", &said));
    let inside = given.split_once("```\n").expect("a fence opens").1;
    let inside = inside.rsplit_once("\n```").expect("a fence closes").0;
    assert!(inside.len() <= words.output_bytes, "{} bytes", inside.len());
    let parts: Vec<&str> = inside.split('\n').collect();
    assert_eq!(parts.len(), 3, "{inside}");
    let (head, marker, tail) = (parts[0], parts[1], parts[2]);
    assert!(
        head.starts_with("{\"state\":\"é€😀é") && tail.ends_with("😀\"}"),
        "{inside}"
    );
    let left = words
        .output_cut
        .replace("{lines}", "0")
        .replace("{bytes}", &(said.len() - head.len() - tail.len()).to_string());
    assert_eq!(
        marker, left,
        "the marker says the bytes between the two ends, and no line"
    );
}

// Where a line has to be cut for what is given, each cut falls at a character, whatever the bytes before and after the
// line. The test above cuts one place at each end, and whether that place falls inside a character is a matter of its
// sizes; this one moves both places through every offset a run of characters of nine bytes has, on lines short enough
// to be cheap, and finds whatever is cut at a byte.
#[test]
fn a_line_is_cut_at_a_character_at_both_ends_however_many_bytes_come_before_and_after_it() {
    let words = result_words();
    for before in 0..9 {
        for after in 0..9 {
            let said = format!("{}{}{}", "a".repeat(before), "é€😀".repeat(2_000), "b".repeat(after));
            let given = words.given(&failed_saying(&words, "tests::one_line", &said));
            let inside = given.split_once("```\n").expect("a fence opens").1;
            let inside = inside.rsplit_once("\n```").expect("a fence closes").0;
            assert!(inside.len() <= words.output_bytes, "{} bytes", inside.len());
            let parts: Vec<&str> = inside.split('\n').collect();
            assert_eq!(parts.len(), 3, "{before} before, {after} after: {inside}");
            assert!(
                said.starts_with(parts[0]) && said.ends_with(parts[2]),
                "{before} before, {after} after: the two ends are the ends of the line"
            );
        }
    }
}

// The words of the test's own output that read as a fence or as a marker do not change what is cut: a test that printed
// fenced code of every length, and a line like the marker, is given as its two ends with one marker, and the test after
// it is whole.
#[test]
fn what_a_test_printed_with_fences_of_its_own_is_cut_in_one_piece_and_the_next_test_is_whole() {
    let words = result_words();
    let block = "```rust\nlet x = 1;\n```\n`````\nfive\n`````\n";
    let said = format!(
        "{}{}\n{}",
        block.repeat(600),
        words.output_cut.replace("{lines}", "9").replace("{bytes}", "99"),
        block.repeat(600)
    );
    let next = failed_saying(&words, "tests::next", "next panicked\n```\nwith a fence\n```");
    let result = format!("{}\n{next}", failed_saying(&words, "tests::fenced", &said));
    let given = words.given(&result);
    assert!(given.ends_with(&format!("\n{next}")), "{given}");
    assert!(given.len() < 3 * words.output_bytes, "{} bytes", given.len());
    // The line like the marker stood in the middle, which was left out, so the one marker there is the engine's.
    let fake = words.output_cut.replace("{lines}", "9").replace("{bytes}", "99");
    assert_eq!(given.matches(&fake).count(), 0, "{given}");
    assert_eq!(given.matches(" of what it said are left out]").count(), 1, "{given}");
}

// A project's file of the system prompt is its text, nothing where the project does not write it or no checkout is
// known, and why where it is there and cannot be read. Fails where a file that cannot be read is taken as one that is
// not there, as the engine would send the session no part of the prompt and say nothing, or where one not there is
// refused, as a project that writes none could not be shown.
#[test]
fn a_project_file_that_cannot_be_read_is_why_and_not_a_file_that_is_not_there() {
    let checkout = std::env::temp_dir().join(format!("flow-project-file-{}", std::process::id()));
    std::fs::create_dir_all(checkout.join("docs/unreadable")).expect("a directory where a file is read");
    std::fs::write(checkout.join("docs/written.md"), "the rules\n").expect("a file");
    let read = |path: &str| system::project_file(Some(&checkout), path);
    assert_eq!(read("docs/written.md"), Ok(Some("the rules\n".to_string())));
    assert_eq!(read("docs/absent.md"), Ok(None));
    assert_eq!(system::project_file(None, "docs/written.md"), Ok(None));
    let why = read("docs/unreadable").expect_err("a directory is no file to read");
    assert!(
        why.starts_with("docs/unreadable cannot be read in the project's checkout: "),
        "{why}"
    );
    std::fs::remove_dir_all(&checkout).expect("the checkout is taken away");
}

// Decision a-question-says-whether-its-cell-waits, "where its flow allows": the engineer's flow does, the architect's,
// whose wait would hold the keeping of a project's items, does not. Read of the repository's own flows.
#[test]
fn the_engineer_s_form_of_return_has_the_field_of_named_waits_and_the_architect_s_has_none() {
    let agents = beside();
    for (flow, has) in [(engineer(), true), (architect(), false)] {
        for line in flow.lines.keys() {
            let form = flow::form::form(&flow, &agents, line).expect("the form is made");
            assert_eq!(form.contains("\"waits_for_questions\""), has, "the line {line}");
        }
    }
}

// A change of a text agents are sent that keeps to its ceiling merges on the review's pass, so each cell that lets a
// work merge is judged by an agent's cell that is given the list saying how such a change is judged. Fails where the
// review no longer watches the list, by which such a change would merge judged by nobody.
#[test]
fn an_agent_s_cell_judges_the_reasons_of_the_protected_files_before_a_merge() {
    let flow = engineer();
    let list = "protected_reasons";
    for act in ["check", "enter"] {
        let cell = (flow.cells.iter())
            .find(|cell| cell.act.as_deref() == Some(act))
            .expect("the flow has the act");
        let judges = decide::judges(&flow.flow, &decide::Records::default(), &cell.id, &list.into());
        assert!(!judges.is_empty(), "{act}");
    }
}
