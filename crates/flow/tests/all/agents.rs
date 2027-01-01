//! What the engine says to every agent, read from its files beside the flows into their shapes.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use flow::agents::{self, Declaration, OfTheLine, OfTheReturn, SessionPart, ToldAs};

use crate::support::read_beside;

/// The directory of the repository's flows, beside which the files are: the one place what the engine says to every
/// agent is written, which every test of it reads.
fn beside() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../flow")
}

/// A file of `agents/` beside the repository's flows as the TOML reader alone reads it, the reference that the engine's
/// reading of it is held to.
fn raw(file: &str) -> toml::Value {
    let text = fs::read_to_string(beside().join("agents").join(file)).unwrap();
    toml::Value::Table(text.parse().unwrap_or_else(|e| panic!("{file}: {e}")))
}

/// The strings of a TOML array.
fn list_of(value: &toml::Value) -> Vec<String> {
    (value.as_array().unwrap().iter())
        .map(|v| v.as_str().unwrap().to_string())
        .collect()
}

/// Whether a name as a Rust variant says it (`TempFiles`) is the name a file writes it as (`temp_files`).
fn same_name(variant: &dyn std::fmt::Debug, file: &str) -> bool {
    format!("{variant:?}").to_lowercase() == file.replace('_', "")
}

/// The stems of the `.toml` files of a directory under `agents/`, in order: the names of the things that directory
/// defines, one to a file.
fn stems(dir: &str) -> Vec<String> {
    let mut found: Vec<String> = (fs::read_dir(beside().join("agents").join(dir)).unwrap())
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|e| e == "toml"))
        .map(|path| path.file_stem().unwrap().to_str().unwrap().to_string())
        .collect();
    found.sort();
    found
}

/// The time a measurement's declaration is given where it holds no `{deadline_ms}`, which asks for none.
fn no_time() -> Result<u64, String> {
    panic!("a declaration with no `{{deadline_ms}}` asked for the time")
}

/// The text of the declaration of the tests' project.
fn declaration_text() -> String {
    fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/declaration/wf-agents.toml")).unwrap()
}

/// A declaration as the engine reads a project's: from its text, against the files beside the tests' flows.
fn declared(text: &str) -> Result<Declaration, String> {
    Declaration::read(text, "main:wf-agents.toml", &read_beside())
}

/// A copy of the files beside the repository's flows, in a directory of the test's own, which the test may change: its
/// `agents/`, which is all a read of them takes.
fn copy(name: &str) -> PathBuf {
    fn copy_dir(from: &Path, to: &Path) {
        fs::create_dir_all(to).unwrap();
        for entry in fs::read_dir(from).unwrap() {
            let path = entry.unwrap().path();
            let target = to.join(path.file_name().unwrap());
            if path.is_dir() {
                copy_dir(&path, &target);
            } else {
                fs::copy(&path, &target).unwrap();
            }
        }
    }
    let dir = std::env::temp_dir().join(format!("flow-agents-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    copy_dir(&beside().join(agents::AGENTS_DIR), &dir.join(agents::AGENTS_DIR));
    dir
}

// Each file beside the flows is read into the shape the engine uses it by, and each value in the shape is the one the
// file holds: the reference is the files themselves, read by the TOML reader alone, so that a field the reading drops,
// renames or takes from another file fails here, and no test holds a copy of the words.
#[test]
fn what_the_engine_says_to_every_agent_is_read_from_its_files_beside_the_flows() {
    let read = read_beside();
    assert_eq!(read.root, beside());
    assert_eq!(read.installation.names, list_of(&raw("installation.toml")["names"]));

    let session = raw("session.toml");
    let named: Vec<String> = (session["parts"].as_array().unwrap().iter())
        .map(|part| {
            let (kind, name) = part.as_table().unwrap().iter().next().unwrap();
            match kind.as_str() {
                "line" | "returns" => kind.clone(),
                _ => format!("{kind} {}", name.as_str().unwrap()),
            }
        })
        .collect();
    let parts: Vec<String> = (read.session.parts.iter())
        .map(|part| match part {
            SessionPart::Project(p) => format!("project {}", p.project),
            SessionPart::Line(_) => "line".to_string(),
            SessionPart::Words(w) => format!("words {}", w.words),
            SessionPart::Returns(_) => "returns".to_string(),
        })
        .collect();
    assert_eq!(parts, named);
    assert!(
        (read.session.parts.iter())
            .any(|p| matches!(p, SessionPart::Returns(r) if r.returns == OfTheReturn::HowYouReturn))
    );
    assert!((read.session.parts.iter()).any(|p| matches!(p, SessionPart::Line(l) if l.line == OfTheLine::Rules)));
    assert_eq!(read.session.heading, session["heading"].as_str().unwrap());
    let mut words = 0;
    for part in &read.session.parts {
        if let SessionPart::Words(w) = part {
            let file = fs::read_to_string(beside().join("agents").join(&w.words)).unwrap();
            assert_eq!(read.words[&w.words], file, "{}", w.words);
            words += 1;
        }
    }
    assert!(words > 0, "the session names words");

    let line = raw("your_line.toml");
    for (said, key) in [
        (&read.your_line.branch, "branch"),
        (&read.your_line.follows_main, "follows_main"),
        (&read.your_line.reads_only, "reads_only"),
        (&read.your_line.tests_only, "tests_only"),
        (&read.your_line.expected, "expected"),
        (&read.your_line.protected_read, "protected_read"),
        (&read.your_line.say, "say"),
    ] {
        assert_eq!(said, line[key].as_str().unwrap(), "{key}");
    }
    let refused = raw("refused.toml");
    assert_eq!(read.refused.commands, list_of(&refused["commands"]));
    assert!(read.refused.commands.iter().any(|c| c == agents::PROGRAM_SLOT));
    let environment: BTreeMap<String, String> = (refused["environment"].as_table().unwrap().iter())
        .map(|(name, value)| (name.clone(), value.as_str().unwrap().to_string()))
        .collect();
    assert_eq!(read.refused.environment, environment);
    let may: Vec<String> = (read.allowed.may.iter())
        .map(|a| format!("{a:?}").to_lowercase())
        .collect();
    let allowed: Vec<String> = list_of(&raw("allowed.toml")["may"])
        .iter()
        .map(|a| a.replace('_', ""))
        .collect();
    assert_eq!(may, allowed);

    let mut rules: Vec<(String, String, String)> = (read.rules.iter())
        .map(|(name, set)| (name.clone(), set.file.clone(), set.text.clone()))
        .collect();
    let mut written: Vec<(String, String, String)> = (raw("rules/rules.toml").as_table().unwrap().iter())
        .map(|(name, set)| {
            let file = set["file"].as_str().unwrap();
            let text = fs::read_to_string(beside().join("agents/rules").join(file)).unwrap();
            (name.clone(), file.to_string(), text)
        })
        .collect();
    rules.sort();
    written.sort();
    assert!(!rules.is_empty());
    assert_eq!(rules, written);

    let returns = raw("return/return.toml");
    assert_eq!(read.returns.form.outcome, list_of(&returns["form"]["outcome"]));
    assert_eq!(
        read.returns.form.outcome.last().map(String::as_str),
        Some(agents::OUTPUTS),
        "the blocks a cell writes come last"
    );
    let how = &returns["how_you_return"];
    assert_eq!(read.returns.how_you_return.listed, list_of(&how["listed"]));
    assert_eq!(read.returns.how_you_return.reads, list_of(&how["reads"]));
    assert_eq!(read.returns.how_you_return.tools, how["tools"].as_str().unwrap());
    assert_eq!(read.returns.outputs.none, returns["outputs"]["none"].as_str().unwrap());
    let sent = raw("return/sent_back.toml");
    assert_eq!(read.sent_back.heading, sent["heading"].as_str().unwrap());
    assert_eq!(read.sent_back.item, sent["item"].as_str().unwrap());
    assert_eq!(
        read.sent_back.faults.not_watched,
        sent["faults"]["not_watched"].as_str().unwrap()
    );
    assert_eq!(
        read.sent_back.faults.not_answerable,
        sent["faults"]["not_answerable"].as_str().unwrap()
    );
    assert_eq!(
        read.sent_back.unreadable_why.requests_not_a_list,
        sent["unreadable_why"]["requests_not_a_list"].as_str().unwrap()
    );
    let asks = raw("asks.toml");
    assert_eq!(read.asks.protected.name, asks["protected"]["name"].as_str().unwrap());
    assert_eq!(
        read.asks.protected.options.len(),
        asks["protected"]["options"].as_array().unwrap().len()
    );

    assert_eq!(read.fields.keys().cloned().collect::<Vec<_>>(), stems("return/fields"));
    for (name, field) in &read.fields {
        let file = raw(&format!("return/fields/{name}.toml"));
        let required = file.get("required").and_then(toml::Value::as_bool).unwrap_or(false);
        assert_eq!(field.required, required, "{name}");
        assert!(same_name(&field.told, file["told"].as_str().unwrap()), "{name}");
        assert_eq!(field.shape["type"].as_str(), file["shape"]["type"].as_str(), "{name}");
    }
    assert!(read.fields["dealt_with"].required);
    assert_eq!(read.fields["dealt_with"].told, ToldAs::Alone);
    assert_eq!(read.fields["meaning_unchanged"].told, ToldAs::WithOutputs);

    assert_eq!(read.tools.keys().cloned().collect::<Vec<_>>(), stems("tools"));
    for (name, tool) in &read.tools {
        let file = raw(&format!("tools/{name}.toml"));
        assert_eq!(tool.words, file["words"].as_str().unwrap(), "{name}");
        assert_eq!(
            tool.defines,
            file.get("defines").map(list_of).unwrap_or_default(),
            "{name}"
        );
        let bytes = file.get("given_bytes").map(|v| v.as_integer().unwrap());
        assert_eq!(tool.given_bytes.map(|b| b as i64), bytes, "{name}");
        let kept = file.get("kept").map(|v| v.as_bool().unwrap());
        assert_eq!(tool.kept, kept != Some(false), "{name}");
        let progress = file.get("new_request_is_progress").map(|v| v.as_bool().unwrap());
        assert_eq!(tool.new_request_is_progress, progress == Some(true), "{name}");
        assert_eq!(tool.request, file["request"], "{name}");
        assert_eq!(
            tool.unreadable.as_deref(),
            file.get("unreadable").map(|v| v.as_str().unwrap()),
            "{name}"
        );
        assert_eq!(tool.given.is_some(), file.get("given").is_some(), "{name}");
        if let Some(given) = &tool.given {
            assert_eq!(
                given.bound as i64,
                file["given"]["bound"].as_integer().unwrap(),
                "{name}"
            );
            assert_eq!(given.cut, file["given"]["cut"].as_str().unwrap(), "{name}");
        }
    }
    assert!(read.tools["query"].given_bytes.is_some());
    assert!(read.tools["run_tests"].given.is_some());

    let message = raw("message/message.toml");
    let written = message["parts"].as_array().unwrap();
    assert_eq!(read.message.parts.len(), written.len());
    for (part, file) in read.message.parts.iter().zip(written) {
        let name = file["part"].as_str().unwrap();
        assert!(same_name(&part.part, name), "{name}");
        let kind = part.kind.map(|k| format!("{k:?}").to_lowercase());
        assert_eq!(
            kind,
            file.get("kind").map(|k| k.as_str().unwrap().replace('_', "")),
            "{name}"
        );
        let only = part.only.map(|o| format!("{o:?}").to_lowercase());
        assert_eq!(
            only,
            file.get("only").map(|o| o.as_str().unwrap().replace('_', "")),
            "{name}"
        );
        for (said, key) in [
            (&part.text, "text"),
            (&part.conflict, "conflict"),
            (&part.set_aside, "set_aside"),
            (&part.left_out, "left_out"),
            (&part.uncommitted, "uncommitted"),
            (&part.merging, "merging"),
            (&part.failed, "failed"),
            (&part.each, "each"),
            (&part.between, "between"),
            (&part.held, "held"),
            (&part.since, "since"),
            (&part.changed_one, "changed_one"),
            (&part.changed_many, "changed_many"),
            (&part.group, "group"),
            (&part.member, "member"),
            (&part.members_between, "members_between"),
            (&part.does, "do"),
            (&part.after, "after"),
        ] {
            let held = file.get(key).map(|v| v.as_str().unwrap());
            assert_eq!(said.as_deref(), held, "{name} {key}");
        }
    }
    assert!(message.get("compacted").is_none());
    for (said, key) in [(&read.message.said, "said"), (&read.message.hurried, "hurried")] {
        assert_eq!(said, message[key].as_str().unwrap(), "{key}");
    }
    assert_eq!(read.results.none, raw("message/results.toml")["none"].as_str().unwrap());
    assert_eq!(
        read.results.left_out,
        raw("message/results.toml")["left_out"].as_str().unwrap()
    );
    assert_eq!(
        read.results.not_given,
        raw("message/results.toml")["not_given"].as_str().unwrap()
    );
    assert_eq!(
        read.results.bytes as i64,
        raw("message/results.toml")["bytes"].as_integer().unwrap()
    );
    let given = raw("message/given.toml");
    assert_eq!(read.given.choice, given["choice"].as_str().unwrap());
    assert_eq!(read.given.against, given["against"].as_str().unwrap());
    assert_eq!(
        read.given.last_and_latest.text,
        given["last_and_latest"]["text"].as_str().unwrap()
    );
    assert_eq!(
        read.given.last_and_latest.whole.as_deref(),
        given["last_and_latest"].get("whole").map(|v| v.as_str().unwrap())
    );
    assert_eq!(
        read.given.latest.whole.as_deref(),
        given["latest"].get("whole").map(|v| v.as_str().unwrap())
    );

    let check = raw("acts/check.toml");
    assert_eq!(
        read.acts.check.values.passed,
        check["values"]["passed"].as_str().unwrap()
    );
    assert_eq!(read.acts.merge.text, raw("acts/merge.toml")["text"].as_str().unwrap());
    assert_eq!(read.commits.run, raw("commits.toml")["run"].as_str().unwrap());
}

#[test]
fn a_project_declares_its_files_settings_protection_and_heavy_commands_in_its_own_file() {
    let declaration = declared(&declaration_text()).unwrap();
    assert_eq!(declaration.files["guide"].path, "AGENTS.md");
    assert_eq!(declaration.files["constitution"].path, "design/constitution.md");
    assert_eq!(declaration.project["research"], "research/");
    assert_eq!(declaration.protected.paths, ["AGENTS.md", "flow/"]);
    assert!(
        declaration.protected.say.is_empty(),
        "a declaration need not have a work say more than why"
    );
    assert_eq!(declaration.heavy.commands, ["cargo", "npm"]);
    assert!(declaration.local.is_none() && declaration.pull_request.is_none() && declaration.ci.is_none());
}

// A tool says in its own file whether the engine keeps its results, so that the engine names no tool: the reads of the
// engine's own records, `look`, `item_text`, `conversation`, `query` and `version`, say they are not kept; `run_tests`
// and `fork`, which bring in what the store does not hold, say nothing and keep theirs; and a file with `kept = false`
// taken out keeps them too.
// Fails where the engine keeps or drops a tool's results by its name, where a file that says nothing drops them, or
// where the views of `look`, worked out from the records at the moment they are asked for, are kept as a copy of them.
#[test]
fn a_tool_s_file_says_whether_its_results_are_kept_and_one_that_says_nothing_keeps_them() {
    let read = read_beside();
    let not_kept: Vec<String> = read.results_not_kept().into_iter().collect();
    assert_eq!(not_kept, ["conversation", "item_text", "look", "query", "version"]);
    assert!(read.tools["run_tests"].kept && read.tools["fork"].kept);
    let dir = copy("results-kept");
    change(&dir, "agents/tools/query.toml", "kept = false\n", "");
    let read = agents::read(&dir).unwrap();
    fs::remove_dir_all(&dir).unwrap();
    assert!(read.tools["query"].kept);
    let not_kept: Vec<String> = read.results_not_kept().into_iter().collect();
    assert_eq!(not_kept, ["conversation", "item_text", "look", "version"]);
}

// A tool says in its own file whether a request of it that its cell had not asked in its row of calls is progress toward
// the limit of calls, so that the engine names no tool: the reads of the engine's records and views, `query`, `version`,
// `look` and `item_text`, `act` and `run_tests` say so; `fork`, which costs each time, says nothing and is not. A file that says nothing is not, and one that says it in other than
// a yes or a no is refused. Fails where the engine counts a request new by a tool's name, where a file that says
// nothing is progress, or where a value that is no boolean is taken.
#[test]
fn a_tool_s_file_says_whether_a_new_request_of_it_is_progress_and_one_that_says_nothing_is_not() {
    let read = read_beside();
    let progress: Vec<String> = read.progress_tools().into_iter().collect();
    assert_eq!(progress, ["act", "item_text", "look", "query", "run_tests", "version"]);
    assert!(!read.tools["fork"].new_request_is_progress);
    let dir = copy("progress-tools");
    change(&dir, "agents/tools/query.toml", "new_request_is_progress = true\n", "");
    let read = agents::read(&dir).unwrap();
    assert!(!read.tools["query"].new_request_is_progress);
    let progress: Vec<String> = read.progress_tools().into_iter().collect();
    assert_eq!(progress, ["act", "item_text", "look", "run_tests", "version"]);
    change(
        &dir,
        "agents/tools/look.toml",
        "new_request_is_progress = true\n",
        "new_request_is_progress = \"yes\"\n",
    );
    assert!(agents::read(&dir).is_err(), "a value that is no boolean was taken");
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn the_files_of_an_older_flow_may_still_name_the_compaction_message() {
    let root = beside();
    let mut files = agents::read_files(&root).unwrap();
    let text = files.get_mut("agents/message/message.toml").unwrap();
    text.insert_str(0, "compacted = 'Given again.'\n");
    for tool in ["query", "version"] {
        let text = files.get_mut(&format!("agents/tools/{tool}.toml")).unwrap();
        *text = text
            .lines()
            .filter(|line| !line.starts_with("after_compaction ="))
            .collect::<Vec<_>>()
            .join("\n");
    }
    let older = agents::from_files(&root, &files).expect("a stored flow still reads");
    assert_eq!(older.after_compaction(&["query".into(), "version".into()]), "");
}

// Only tools the cell can request contribute a reminder. Hold the actual text and order of each flow to one line.
#[test]
fn a_compaction_mentions_only_the_tools_this_round_can_ask_for() {
    let root = beside();
    let read = agents::read(&root).unwrap();
    let query = "`tools.query` runs read-only SQL.";
    let version = "`tools.version` gets text by block and version number.";
    let conversation = "Read your item's messages with `conversation` and `before` zero. A line sends with `to` and \
                        `text`.";
    let item_text = "`item_text` lists and reads other items' block versions. Follow the continuation in its result.";
    assert_eq!(read.after_compaction(&[]), "");
    assert_eq!(read.after_compaction(&["look".into()]), "");
    assert_eq!(read.after_compaction(&["query".into()]), query);
    assert_eq!(read.after_compaction(&["version".into()]), version);
    // The study flow is not given `item_text`, so its reminder names none.
    for (name, reads_items) in [("engineer", true), ("study", false), ("architect", true)] {
        let source = fs::read_to_string(root.join(name).join("flow.toml")).unwrap();
        let flow: flow::source::FlowFile = toml::from_str(&source).unwrap();
        let reminder = format!("{query} {version} {conversation}");
        let expected = if reads_items {
            format!("{reminder} {item_text}")
        } else {
            reminder
        };
        assert_eq!(read.after_compaction(&flow.tools), expected, "{name}");
    }
}

// What the installation held of a project is the project's now: the command that checks it where its repository is the
// host, and how its pull requests are merged where GitHub is.
#[test]
fn what_the_installation_once_held_of_a_project_is_read_from_its_declaration() {
    let text = declaration_text();
    let declaration = declared(&format!(
        "{text}\n[local]\ncheck = \"./test.sh\"\n\n[pull_request]\nmerge_method = \"merge\"\ndelete_branch = true\n"
    ))
    .unwrap();
    assert_eq!(declaration.local.expect("the check").check, "./test.sh");
    let pull = declaration.pull_request.expect("how it merges");
    assert_eq!((pull.merge_method.as_str(), pull.delete_branch), ("merge", true));
}

// The most works checked and merged together is one where the declaration leaves it out, or has no `[pull_request]`, and
// is read as written where it gives one; zero, a number below it and a text are refused, each naming the key. Fails
// where a left-out key reads as anything but one, or where one of the three is taken. Microseconds.
#[test]
fn the_most_works_of_a_lot_is_one_where_left_out_and_a_whole_number_of_one_or_more() {
    let text = declaration_text();
    let pull = |rest: &str| format!("{text}\n[pull_request]\nmerge_method = \"merge\"\ndelete_branch = true\n{rest}");
    assert_eq!(declared(&text).unwrap().lot_most(), 1, "no [pull_request]");
    assert_eq!(declared(&pull("")).unwrap().lot_most(), 1, "left out");
    assert_eq!(declared(&pull("lot_most = 4\n")).unwrap().lot_most(), 4);
    assert_eq!(Declaration::lot_most_of(&pull("lot_most = 3\n")), 3);
    assert_eq!(Declaration::lot_most_of(&text), 1);
    for wrong in [
        "lot_most = 0\n",
        "lot_most = -2\n",
        "lot_most = \"four\"\n",
        "lot_most = 1.5\n",
    ] {
        let refused = declared(&pull(wrong)).expect_err(wrong);
        assert!(refused.contains("pull_request.lot_most"), "{wrong}: {refused}");
    }
}

// A rebase is no method of the engine's merge, which makes the commit that lands on main itself by the installation's
// identity: a declaration that names it is refused, saying why, where it was taken before. Microseconds.
#[test]
fn a_declaration_that_merges_by_rebase_is_refused_saying_why() {
    let text = declaration_text();
    let refused = declared(&format!(
        "{text}\n[pull_request]\nmerge_method = \"rebase\"\ndelete_branch = true\n"
    ))
    .expect_err("refused");
    assert!(
        refused.contains("pull_request.merge_method: rebase is not taken"),
        "{refused}"
    );
    assert!(refused.contains("one of squash, merge"), "{refused}");
}

// A project declares the commands that bring its lock files up to date, each with the files it may change, in the order
// they are run; a project with none declares none.
#[test]
fn a_declaration_names_its_lock_commands_each_with_its_files() {
    let text = declaration_text();
    assert!(declared(&text).unwrap().lock.is_empty());
    let declaration = declared(&format!(
        "{text}\n[[lock]]\ncommand = \"cargo metadata > /dev/null\"\nfiles = [\"Cargo.lock\"]\n\n[[lock]]\ncommand = \"cd client && npm install --package-lock-only\"\nfiles = [\"client/package-lock.json\", \"client/npm-shrinkwrap.json\"]\n"
    ))
    .unwrap();
    assert_eq!(declaration.lock.len(), 2);
    assert_eq!(declaration.lock[0].command, "cargo metadata > /dev/null");
    assert_eq!(declaration.lock[0].files, ["Cargo.lock"]);
    assert_eq!(
        declaration.lock[1].files,
        ["client/package-lock.json", "client/npm-shrinkwrap.json"]
    );
}

// A lock entry that names no command, no file, or a file outside the checkout, and a key it does not know, are refused,
// each said with where the declaration was read and which entry.
#[test]
fn a_lock_entry_that_names_nothing_or_a_file_outside_the_checkout_is_refused_with_where_it_is() {
    let text = declaration_text();
    for (what, entry, said) in [
        (
            "blank command",
            "command = \" \"\nfiles = [\"a.lock\"]",
            "lock[1].command: names a command",
        ),
        (
            "no file",
            "command = \"true\"\nfiles = []",
            "lock[1].files: names a file",
        ),
        (
            "absolute path",
            "command = \"true\"\nfiles = [\"/etc/passwd\"]",
            "lock[1].files: \"/etc/passwd\" is no path inside the checkout",
        ),
        (
            "parent",
            "command = \"true\"\nfiles = [\"a/../../b\"]",
            "lock[1].files: \"a/../../b\" is no path inside the checkout",
        ),
        (
            "blank file",
            "command = \"true\"\nfiles = [\" \"]",
            "lock[1].files: \" \" is no path inside the checkout",
        ),
        (
            "unknown key",
            "command = \"true\"\nfiles = [\"a.lock\"]\nname = \"x\"",
            "unknown field `name`",
        ),
    ] {
        let refused = declared(&format!("{text}\n[[lock]]\n{entry}\n")).expect_err(what);
        assert!(refused.starts_with("main:wf-agents.toml: "), "{what}: {refused}");
        assert!(refused.contains(said), "{what}: {refused}");
    }
    // The second entry is the one named where the first is sound.
    let second = declared(&format!(
        "{text}\n[[lock]]\ncommand = \"true\"\nfiles = [\"a.lock\"]\n\n[[lock]]\ncommand = \"\"\nfiles = [\"b.lock\"]\n"
    ))
    .expect_err("the second is blank");
    assert!(second.contains("lock[2].command: names a command"), "{second}");
}

// What a work says of a change under a protected path stands by that very path: words for a path that is not one of
// them, such as a file under one or one misspelled, would be told to nobody, and words that say nothing ask for
// nothing; each is refused, all at once, with where the declaration was read.
#[test]
fn what_a_work_says_of_a_change_stands_by_a_path_that_is_protected_and_says_something() {
    let text = declaration_text();
    let paths = "[protected]\npaths = [\"AGENTS.md\", \"flow/\"]\n";
    assert!(text.contains(paths), "{text}");
    let saying = |say: &str| declared(&text.replace(paths, &format!("{paths}\n[protected.say]\n{say}\n")));
    let read = saying("\"flow/\" = \"how it was tried\"").expect("a path it protects");
    assert_eq!(
        read.protected.say.into_iter().collect::<Vec<_>>(),
        [("flow/".to_string(), "how it was tried".to_string())]
    );
    let refused = saying("\"flow\" = \"how\"\n\"flow/cell.toml\" = \"how\"\n\"AGENTS.md\" = \" \"")
        .expect_err("none is a path it protects that says something");
    assert_eq!(
        refused,
        "main:wf-agents.toml: protected.say: \"AGENTS.md\" says nothing; protected.say: \"flow\" is none of \
         protected.paths; protected.say: \"flow/cell.toml\" is none of protected.paths"
    );
}

// A ceiling is of a protected path or of one under it: elsewhere no change of the file would be held to it.
#[test]
fn a_ceiling_is_of_a_path_that_is_protected() {
    let text = declaration_text();
    let paths = "[protected]\npaths = [\"AGENTS.md\", \"flow/\"]\n";
    let with = |ceilings: &str| declared(&text.replace(paths, &format!("{paths}\n[protected.ceilings]\n{ceilings}\n")));
    let read = with("\"AGENTS.md\" = 9\n\"flow/cells/\" = 8").expect("both are protected");
    assert_eq!(read.protected.ceilings["flow/cells/"], 8);
    let refused = with("\"docs/\" = 9").expect_err("it is not protected");
    assert!(refused.contains("protected.ceilings: \"docs/\""), "{refused}");
}

// A temporary pattern is the start of a file's name and one `*`, under a protected directory: each other is refused,
// all at once; a declaration's own are read, and tell a file of the directory and not one below it.
#[test]
fn a_temporary_pattern_is_the_start_of_a_files_name_under_a_protected_directory() {
    let text = declaration_text();
    let paths = "[protected]\npaths = [\"AGENTS.md\", \"flow/\"]\n";
    assert!(text.contains(paths), "{text}");
    let with = |patterns: &str| declared(&text.replace(paths, &format!("{paths}temporary = [{patterns}]\n")));
    let read = with("\"flow/tmp-*\"").expect("a pattern under a directory it protects");
    let is = |path: &str| flow::agents::is_temporary(&read.protected.temporary, path);
    assert!(is("flow/tmp-a.toml") && !is("flow/a.toml") && !is("flow/tmp-a/b.toml"));
    let wrong = [
        "flow/tmp-",
        "flow/*",
        "flow/*-tmp*",
        "other/tmp-*",
        "AGENTS*",
        "flow/tmp*.toml",
    ];
    let refused = with(&wrong.map(|p| format!("\"{p}\"")).join(", ")).expect_err("none is a pattern");
    for pattern in wrong {
        assert!(
            refused.contains(&format!("protected.temporary: \"{pattern}\"")),
            "{pattern}: {refused}"
        );
    }
}

// A merge method the host does not take, a check that names no command, a key the declaration does not know and a
// declaration that lacks its heavy commands are refused, each said with where the declaration was read.
#[test]
fn a_declaration_that_the_host_could_not_use_is_refused_with_where_it_was_read() {
    let text = declaration_text();
    for (what, wrong, said) in [
        (
            "merge method",
            format!("{text}\n[pull_request]\nmerge_method = \"fast\"\ndelete_branch = false\n"),
            "pull_request.merge_method: one of squash, merge, not \"fast\"",
        ),
        (
            "check",
            format!("{text}\n[local]\ncheck = \" \"\n"),
            "local.check: names a command",
        ),
        (
            "unknown key",
            format!("{text}\n[pull_request]\nmerge_method = \"squash\"\ndelete_branch = false\nlabel = \"x\"\n"),
            "unknown field `label`",
        ),
        (
            "heavy",
            text.replace("\n[heavy]\ncommands = [\"cargo\", \"npm\"]\n", ""),
            "missing field `heavy`",
        ),
    ] {
        let refused = declared(&wrong).expect_err(what);
        assert!(refused.starts_with("main:wf-agents.toml: "), "{what}: {refused}");
        assert!(refused.contains(said), "{what}: {refused}");
    }
}

#[test]
fn what_the_engine_writes_as_it_works_is_read_alone_as_read_reads_it() {
    let read = read_beside();
    let writes = agents::writes(&beside()).unwrap();
    assert_eq!(writes.commits, read.commits);
    assert_eq!(writes.acts.start.text, read.acts.start.text);
    assert_eq!(writes.acts.start.continued, read.acts.start.continued);
    assert!(read.acts.start.continued.contains("{continues}"));
    assert_eq!(writes.acts.landable.text, read.acts.landable.text);
    for place in ["{main}", "{head}", "{checked}"] {
        assert!(read.acts.landable.text.contains(place), "the look's words lack {place}");
    }
    assert_eq!(writes.acts.deliver.between, read.acts.deliver.between);
    assert_eq!(writes.acts.conclude.text, read.acts.conclude.text);
    assert_eq!(writes.acts.complete.text, read.acts.complete.text);
}

// The words of the pull request, the engine's questions and the program's cost are each read from their file alone,
// and are what the whole read gives for that part. Fails where a reader of one file gives other than the whole read
// does, as one that gives a default would.
#[test]
fn the_pull_request_the_questions_and_the_cost_are_each_read_alone_as_read_reads_them() {
    let read = read_beside();
    assert_eq!(agents::pull_request(&beside()).unwrap(), read.pull_request);
    assert_eq!(agents::asks(&beside()).unwrap(), read.asks);
    assert_eq!(agents::cost(&beside()).unwrap(), read.cost);
}

/// A file read alone, as a reader gives it, its shape dropped.
type Alone = fn(&Path) -> Result<(), String>;

/// Changes a copy of the files as `edit` says, and reads the file `file` of it alone and the files whole: the two refusals
/// must be one, naming the file and holding `said`.
fn refused_alone(dir: &Path, file: &str, alone: Alone, said: &str, edit: impl FnOnce(&Path)) {
    let path = dir.join("agents").join(file);
    let original = fs::read_to_string(&path).unwrap();
    edit(dir);
    let (alone, whole) = (alone(dir), agents::read(dir));
    fs::write(&path, original).unwrap();
    let (alone, whole) = (alone.expect_err(said), whole.expect_err(said));
    assert_eq!(alone, whole);
    assert!(alone.contains(&path.display().to_string()), "{said}: {alone}");
    assert!(alone.contains(said), "{alone}");
}

// A file read alone is refused in the words the whole read refuses it in, naming its file: a text emptied and a key its
// shape does not have, of each of the three files; and, of the questions, the number of the option that lets a change
// merge which is none of the options', and the two questions with one name. Fails where a reader of one file leaves a
// check of the whole read out, or does not say a key its shape does not have.
#[test]
fn a_file_read_alone_is_refused_in_the_words_the_whole_read_refuses_it_in() {
    let dir = copy("alone-refused");
    let pull_request: Alone = |dir| agents::pull_request(dir).map(|_| ());
    let asks: Alone = |dir| agents::asks(dir).map(|_| ());
    let cost: Alone = |dir| agents::cost(dir).map(|_| ());
    refused_alone(&dir, "pull_request.toml", pull_request, "about", |dir| {
        with_key(dir, "pull_request.toml", &[], "about", Some(" "));
    });
    refused_alone(&dir, "pull_request.toml", pull_request, "colour", |dir| {
        change(
            dir,
            "agents/pull_request.toml",
            "about = '''",
            "colour = \"red\"\nabout = '''",
        );
    });
    refused_alone(&dir, "cost.toml", cost, "check.request", |dir| {
        with_key(dir, "cost.toml", &["check"], "request", Some(" "));
    });
    refused_alone(&dir, "cost.toml", cost, "colour", |dir| {
        change(dir, "agents/cost.toml", "[check]\n", "[check]\ncolour = \"red\"\n");
    });
    refused_alone(&dir, "asks.toml", asks, "merges is 9", |dir| {
        change(dir, "agents/asks.toml", "merges = 1", "merges = 9");
    });
    refused_alone(&dir, "asks.toml", asks, "both name the question", |dir| {
        change(
            dir,
            "agents/asks.toml",
            "name = \"hold_before_merge\"",
            "name = \"protected_files\"",
        );
    });
    refused_alone(&dir, "asks.toml", asks, "[texts] must be owner-only", |dir| {
        change(
            dir,
            "agents/asks.toml",
            "name = \"agent_texts\"\nowner_only = true",
            "name = \"agent_texts\"\nowner_only = false",
        );
    });
    refused_alone(&dir, "asks.toml", asks, "colour", |dir| {
        change(dir, "agents/asks.toml", "[hold]\n", "[hold]\ncolour = \"red\"\n");
    });
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_text_is_filled_by_the_names_it_is_given_and_keeps_those_it_is_not() {
    assert_eq!(
        agents::fill(
            "Merge {main} at {head} as run {run}",
            &[("main", "main"), ("head", "c0ffee")]
        ),
        "Merge main at c0ffee as run {run}"
    );
}

#[test]
fn what_fills_a_place_is_not_filled_again_and_what_opens_no_place_is_kept() {
    assert_eq!(
        agents::fill("by {by} at {head}", &[("by", "{head}"), ("head", "c0ffee")]),
        "by {head} at c0ffee"
    );
    assert_eq!(
        agents::fill("ask {{q}} of {x} {\"a\": 1} {Y} {", &[("q", "no"), ("x", "it")]),
        "ask {{q}} of it {\"a\": 1} {Y} {"
    );
}

// What fills a place of a text is read back from the text filled: before a piece sent as written, and at the end. A
// text not made of the words, a place the words do not have, and a place right after another give none. Fails where a
// value is read past the words that follow it, or read from a text the words did not make.
#[test]
fn what_fills_a_place_is_read_back_from_the_text_filled_and_none_where_the_text_is_not_so_made() {
    let text = "The owner wrote message {message} in the talk of {item}.";
    let filled = agents::fill(text, &[("message", "4"), ("item", "#721")]);
    assert_eq!(agents::filled_place(text, &filled, "item"), Some("#721"));
    assert_eq!(agents::filled_place(text, &filled, "message"), Some("4"));
    assert_eq!(agents::filled_place("{item}", "#9", "item"), Some("#9"));
    assert_eq!(agents::filled_place(text, &filled, "work"), None);
    assert_eq!(agents::filled_place(text, "The owner wrote a message.", "item"), None);
    assert_eq!(agents::filled_place(text, &format!("{filled} More."), "item"), None);
    assert_eq!(agents::filled_place("{message}{item}", "4#721", "item"), None);
}

// What every agent may do is a closed list of words that name no program: a word it does not know, a word twice, a
// key it does not know, and a refused entry with a slot other than the agents' program are each refused, said with the
// path of the file. Reference: the file's own vocabulary (`Ability`). Milliseconds.
#[test]
fn what_agents_may_do_and_are_refused_is_read_from_words_and_one_slot_and_nothing_else() {
    let wrong = |file: &str, from: &str, to: &str| {
        let dir = copy("allowed");
        let path = dir.join("agents").join(file);
        let text = fs::read_to_string(&path).unwrap();
        assert!(text.contains(from), "{file} has no {from:?}");
        fs::write(&path, text.replacen(from, to, 1)).unwrap();
        let refused = agents::read(&dir).unwrap_err();
        fs::remove_dir_all(&dir).unwrap();
        (path.display().to_string(), refused)
    };
    for (file, from, to, said) in [
        ("allowed.toml", "\"web\"", "\"claude\"", "claude"),
        ("allowed.toml", "\"web\"", "\"files\"", "`may` names files twice"),
        ("allowed.toml", "may = ", "colour = \"red\"\nmay = ", "colour"),
        (
            "refused.toml",
            "\"{agents.commands}\"",
            "\"{agents.cmd}\"",
            "the only slot is {agents.commands}",
        ),
        (
            "refused.toml",
            "\"{agents.commands}\"",
            "\"{agents.commands} {x}\"",
            "the only slot is {agents.commands}",
        ),
        (
            "refused.toml",
            "GIT_ALLOW_PROTOCOL = ",
            "\"A-B\" = ",
            "\"A-B\" is no name of a variable",
        ),
        (
            "refused.toml",
            "\"none\"",
            "\"a\\u0000b\"",
            "GIT_ALLOW_PROTOCOL holds a NUL in its value",
        ),
        (
            "refused.toml",
            "\nenvironment = { GIT_ALLOW_PROTOCOL = \"none\", WF_AGENTS_AGENT = \"1\" }",
            "",
            "missing field `environment`",
        ),
    ] {
        let (path, refused) = wrong(file, from, to);
        assert!(refused.contains(&path), "{refused}");
        assert!(refused.contains(said), "{refused}");
    }
}

// The words of the results say how many bytes of tool results a round is given whole and the sentences that stand in
// place of one that is not, one naming the file that holds it and one telling it to be asked for again; a file without
// any of them, or with a key the words do not have, is refused with its path.
// Reference: the shape of the words (`Results`). Milliseconds.
#[test]
fn the_words_of_the_results_are_refused_without_their_bytes_or_their_sentence_or_with_a_key_they_do_not_have() {
    let wrong = |from: &str, to: &str| {
        let dir = copy("results");
        let path = dir.join("agents").join("message").join("results.toml");
        let text = fs::read_to_string(&path).unwrap();
        assert!(text.contains(from), "results.toml has no {from:?}");
        fs::write(&path, text.replacen(from, to, 1)).unwrap();
        let refused = agents::read(&dir).unwrap_err();
        fs::remove_dir_all(&dir).unwrap();
        (path.display().to_string(), refused)
    };
    let file = raw("message/results.toml");
    let (bytes, left_out) = (file["bytes"].as_integer().unwrap(), file["left_out"].as_str().unwrap());
    let not_given = file["not_given"].as_str().unwrap();
    for (from, to, said) in [
        (format!("bytes = {bytes}\n"), String::new(), "missing field `bytes`"),
        (
            format!("left_out = {left_out:?}\n"),
            String::new(),
            "missing field `left_out`",
        ),
        (
            format!("not_given = {not_given:?}\n"),
            String::new(),
            "missing field `not_given`",
        ),
        (format!("bytes = {bytes}"), "bytes = \"many\"".to_string(), "bytes"),
        (
            format!("bytes = {bytes}"),
            format!("colour = 1\nbytes = {bytes}"),
            "colour",
        ),
    ] {
        let (path, refused) = wrong(&from, &to);
        assert!(refused.contains(&path), "{refused}");
        assert!(refused.contains(said), "{refused}");
    }
}

// The words of the given data say the whole change of a version where a round is told it, and a file without that
// sentence is refused with its path, as a message could not say what the places `{against}` of its texts stand for.
// Reference: the shape of the words (`Given`).
#[test]
fn the_words_of_the_given_data_are_refused_without_the_sentence_that_says_the_whole_change() {
    let dir = copy("given-against");
    let against = raw("message/given.toml")["against"].as_str().unwrap().to_string();
    change(
        &dir,
        "agents/message/given.toml",
        &format!("against = {against:?}\n"),
        "",
    );
    let refused = agents::read(&dir).unwrap_err();
    fs::remove_dir_all(&dir).unwrap();
    let path = dir.join("agents/message/given.toml").display().to_string();
    assert!(refused.contains(&path), "{refused}");
    assert!(refused.contains("missing field `against`"), "{refused}");
}

#[test]
fn a_field_a_file_does_not_know_is_refused_with_the_path_of_its_file() {
    let dir = copy("unknown");
    let query = dir.join("agents/tools/query.toml");
    let text = fs::read_to_string(&query).unwrap();
    fs::write(&query, text.replace("words = ", "colour = \"red\"\nwords = ")).unwrap();
    let refused = agents::read(&dir).unwrap_err();
    fs::remove_dir_all(&dir).unwrap();
    assert!(refused.contains(&query.display().to_string()), "{refused}");
    assert!(refused.contains("colour"), "{refused}");
}

/// Changes a file of a copy of the files beside the flows: its first `from` is `to`, and `from` must be there.
fn change(dir: &Path, file: &str, from: &str, to: &str) {
    let path = dir.join(file);
    let text = fs::read_to_string(&path).unwrap();
    assert!(text.contains(from), "{file} has no {from:?}");
    fs::write(&path, text.replacen(from, to, 1)).unwrap();
}

// Each key that a file beside the flows has and its shape does not is named, in every file, in one read: two in one
// file, and one each in the nested table of two others, `[format]` of the tree's rules among them. A read that stopped
// at the first file with one would say them one a time, after an edit each. Fails where a key is left out, where a file
// is not named with its key, or where a key is named twice.
#[test]
fn every_field_the_files_beside_the_flows_do_not_know_is_named_at_once_across_the_files() {
    let dir = copy("unknown-everywhere");
    change(
        &dir,
        "agents/tools/query.toml",
        "words = ",
        "first = 1\nsecond = 2\nwords = ",
    );
    change(&dir, "agents/tree.toml", "[format]\n", "[format]\nthird = 3\n");
    change(&dir, "agents/cost.toml", "[program]\n", "[program]\nfourth = 4\n");
    let refused = agents::read(&dir).unwrap_err();
    fs::remove_dir_all(&dir).unwrap();
    for (file, path, key) in [
        ("tools/query.toml", "first", "first"),
        ("tools/query.toml", "second", "second"),
        ("tree.toml", "format.third", "third"),
        ("cost.toml", "program.fourth", "fourth"),
    ] {
        let said = format!("agents/{file}: {path}: unknown field `{key}`");
        assert_eq!(refused.matches(&said).count(), 1, "{said}: {refused}");
    }
    assert_eq!(refused.matches("unknown field").count(), 4, "{refused}");
}

// A fault of another kind in a file is said after the keys of the files read before it that their shapes do not have:
// the read cannot go on past a value that does not fit, and says what it has found so far. Fails where the keys are
// dropped for the fault, or said after it.
#[test]
fn a_field_a_file_does_not_know_is_said_before_a_later_file_that_does_not_fit_its_shape() {
    let dir = copy("unknown-then-wrong");
    change(
        &dir,
        "agents/tools/query.toml",
        "words = ",
        "colour = \"red\"\nwords = ",
    );
    change(&dir, "agents/cost.toml", "[program]\n", "[program]\nexited = 1\n");
    let refused = agents::read(&dir).unwrap_err();
    fs::remove_dir_all(&dir).unwrap();
    let unknown = refused.find("unknown field `colour`").expect(&refused);
    let wrong = refused.find("cost.toml").expect(&refused);
    assert!(unknown < wrong, "{refused}");
}

// A declaration with two keys its shape does not have, one in `pull_request`, and a merge method that is none, is refused
// with all three said, with the path of each key. Fails where the read stops at the first key, or where a fault of a
// value is left out for the keys.
#[test]
fn every_key_a_declaration_does_not_have_is_named_at_once_beside_the_faults_of_its_values() {
    let text = declaration_text();
    let wrong = format!(
        "first_extra = 1\n{text}\n[pull_request]\nmerge_method = \"fast\"\ndelete_branch = false\nsecond_extra = 2\n"
    );
    let refused = declared(&wrong).unwrap_err();
    for said in [
        "main:wf-agents.toml: first_extra: unknown field `first_extra`",
        "main:wf-agents.toml: pull_request.second_extra: unknown field `second_extra`",
        "pull_request.merge_method: one of squash, merge, not \"fast\"",
    ] {
        assert!(refused.contains(said), "{said}: {refused}");
    }
}

// Every commit of a work ends with these two lines, so that `git log --grep='^Item: 36$'` finds a work's commits: the
// item's number alone, which the host would link as a pull request's with a `#`, and the work's as it is written
// everywhere.
#[test]
fn the_lines_every_commit_ends_with_name_their_numbers_after_a_blank_line() {
    let commits = read_beside().commits;
    assert_eq!(
        commits.lines("36", "W12"),
        ("Item: 36".to_string(), "Work: W12".to_string())
    );
    assert_eq!(
        commits.ending("Merge main at abc into the work's branch\n", "36", "W12"),
        "Merge main at abc into the work's branch\n\nItem: 36\nWork: W12"
    );
    // Either line of any item or work is one of the lines, by what the caller says a number is; a line that only looks
    // like one is not.
    let digits = |number: &str| !number.is_empty() && number.bytes().all(|b| b.is_ascii_digit());
    let written = |number: &str| number.strip_prefix('W').is_some_and(digits);
    for line in ["Item: 20", "Work: W3", "Item: 36", "Work: W12"] {
        assert!(commits.is_one_of_the_lines(line, digits, written), "{line}");
    }
    for line in [
        "Item: ",
        "Item: x",
        "Item: #20",
        "Item: 20 and more",
        "Work: 3",
        "Work: W",
        "Work: W3 and more",
        "Items: 20",
        "item: 20",
    ] {
        assert!(!commits.is_one_of_the_lines(line, digits, written), "{line}");
    }
    // A line is of the work's kind only where what stands in its place is a work's number: an item's line with a work's
    // number, or a work's with an item's, is neither.
    assert!(!commits.is_one_of_the_lines("Item: W3", digits, written));
    assert!(!commits.is_one_of_the_lines("Work: 3", digits, written));
}

// A line with no place for its number would end every commit with a line that names nothing.
#[test]
fn a_line_every_commit_ends_with_that_names_no_number_is_refused_with_the_path_of_its_file() {
    for (key, line, place, wanted) in [
        ("item_line", "Item: {item_number}", "Item: none", "{item_number}"),
        ("work_line", "Work: {work}", "Work: {item_number}", "{work}"),
    ] {
        let dir = copy(key);
        let file = dir.join("agents/commits.toml");
        let text = fs::read_to_string(&file).unwrap();
        assert!(text.contains(line), "{key}");
        fs::write(&file, text.replace(line, place)).unwrap();
        let refused = agents::read(&dir).unwrap_err();
        let alone = agents::writes(&dir).unwrap_err();
        fs::remove_dir_all(&dir).unwrap();
        for said in [refused, alone] {
            assert!(said.contains(&file.display().to_string()), "{said}");
            assert!(said.contains(&format!("{key} does not name {wanted}")), "{said}");
        }
    }
}

// A line that names its number but runs over two lines would make the trailer block of every commit hold a stray line.
#[test]
fn a_line_every_commit_ends_with_that_runs_over_two_lines_is_refused_with_the_path_of_its_file() {
    for (key, line, place) in [
        (
            "item_line",
            "Item: {item_number}",
            "Item: {item_number}\\nSee {item_number}",
        ),
        ("work_line", "Work: {work}", "Work: {work}\\nSee {work}"),
    ] {
        let dir = copy(&format!("multiline-{key}"));
        let file = dir.join("agents/commits.toml");
        let text = fs::read_to_string(&file).unwrap();
        assert!(text.contains(line), "{key}");
        fs::write(&file, text.replace(line, place)).unwrap();
        let refused = agents::read(&dir).unwrap_err();
        fs::remove_dir_all(&dir).unwrap();
        assert!(refused.contains(&file.display().to_string()), "{refused}");
        assert!(refused.contains(&format!("{key} is not one line")), "{refused}");
        assert!(!refused.contains("does not name"), "{refused}");
    }
}

// A declaration names the variables its toolchain reads, none where it needs none, as it names its heavy commands: one
// that leaves `[environment]` out is refused with where it was read, rather than taken to need none; one that names
// them is read. Well under a millisecond alone, and no other test holds that the table is required.
#[test]
fn a_declaration_that_lacks_its_environment_is_refused_with_where_it_was_read() {
    let text = declaration_text();
    let (before, _) = text
        .split_once("\n[environment]\n")
        .expect("the fixture names its environment");
    let refused = declared(before).unwrap_err();
    assert!(refused.starts_with("main:wf-agents.toml: "), "{refused}");
    assert!(refused.contains("missing field `environment`"), "{refused}");
    let none = declared(&format!("{before}\n[environment]\n")).unwrap();
    assert!(none.environment.is_empty());
    let read = declared(&text).unwrap();
    assert_eq!(
        read.environment.get("RUSTUP_AUTO_INSTALL").map(String::as_str),
        Some("0")
    );
}

// A time a declaration gives, as a workflow's limit, is read in seconds, minutes, hours or days. It moved here from the
// host of GitHub, where the declaration's limit is read now by the one function that reads it for both the fast and
// the full workflows.
#[test]
fn a_time_is_read_in_seconds_minutes_hours_or_days() {
    use std::time::Duration;
    assert_eq!(agents::span("30s").unwrap(), Duration::from_secs(30));
    assert_eq!(agents::span("90m").unwrap(), Duration::from_secs(5400));
    assert_eq!(agents::span("2h").unwrap(), Duration::from_secs(7200));
    assert_eq!(agents::span("1d").unwrap(), Duration::from_secs(86_400));
    for wrong in ["", "h", "2", "2 weeks", "-1h"] {
        assert!(agents::span(wrong).is_err(), "{wrong:?}");
    }
}

// A project that declares `[ci]` declares both workflows: `run_tests` runs only the fast one and the check before the
// merge only the full ones, so a declaration with one of them leaves one of the two with nothing to run; and each has
// the time it may take.
#[test]
fn a_declaration_of_ci_that_lacks_one_of_its_two_workflows_or_a_time_limit_is_refused_with_where_it_was_read() {
    let text = declaration_text();
    let fast = "\n[ci.fast]\nworkflow = \"fast.yml\"\nrunners = [\"github\"]\ntoo_long = \"2h\"\n";
    let full = "\n[ci.full]\nworkflows = [\"ci.yml\"]\nrunners = [\"github\"]\ntoo_long = \"2h\"\n";
    let refused = declared(&format!("{text}{fast}")).unwrap_err();
    assert!(refused.starts_with("main:wf-agents.toml: "), "{refused}");
    assert!(refused.contains("missing field `full`"), "{refused}");
    let refused = declared(&format!("{text}{full}")).unwrap_err();
    assert!(refused.contains("missing field `fast`"), "{refused}");
    let unlimited = fast.replace("too_long = \"2h\"\n", "");
    let refused = declared(&format!("{text}{unlimited}{full}")).unwrap_err();
    assert!(refused.contains("missing field `too_long`"), "{refused}");
    let ci = declared(&format!("{text}{fast}{full}"))
        .unwrap()
        .ci
        .expect("it declares both");
    assert_eq!(
        (
            ci.fast.workflow.as_str(),
            ci.fast.too_long.as_str(),
            ci.full.workflows.as_slice()
        ),
        ("fast.yml", "2h", &["ci.yml".to_string()][..])
    );
}

#[test]
fn the_direct_command_is_optional_and_only_the_installation_can_name_a_machine() {
    let text = declaration_text();
    let ci = |key: &str| {
        format!(
            "{text}\n[ci.fast]\nworkflow = 'fast.yml'\nrunners = ['github']\ntoo_long = '25m'\n{key}\n[ci.full]\nworkflows = ['ci.yml']\nrunners = ['github']\ntoo_long = '2h'"
        )
    };
    assert_eq!(declared(&ci("")).unwrap().ci.unwrap().fast.direct, None);
    assert_eq!(
        declared(&ci("direct = 'bin/check'"))
            .unwrap()
            .ci
            .unwrap()
            .fast
            .direct
            .as_deref(),
        Some("bin/check")
    );
    let whole = |names: &str, limit: &str| {
        format!(
            "{}\n[ci.full.whole]\nworkflows = [{names}]\ntoo_long = '{limit}'",
            ci("direct = 'bin/check'")
        )
    };
    assert!(declared(&whole("'ci.yml'", "40m")).is_ok());
    let receive = |file: &str| format!("{}\nreceive = '{file}'", whole("'ci.yml'", "40m"));
    assert!(declared(&receive("receive.yml")).is_ok());
    for invalid in ["", "../receive.yml", "bad?file.yml"] {
        assert!(declared(&receive(invalid)).is_err());
    }
    for (names, limit) in [
        ("'ci.yml'", "oops"),
        ("'other.yml'", "1m"),
        ("'ci.yml','ci.yml'", "1m"),
        ("", "1m"),
    ] {
        assert!(declared(&whole(names, limit)).is_err());
    }
    // Only a project that merges in batches has each work checked whole on its own base.
    assert!(agents::Declaration::reach_of(&ci("")).is_none());
    let batches = format!(
        "{}\n[pull_request]\nmerge_method = 'merge'\ndelete_branch = true\nbatches = true",
        ci("")
    );
    assert_eq!(agents::Declaration::reach_of(&batches).as_deref(), Some("[\"ci.yml\"]"));
    for key in ["direct = ' '", "ssh = 'host'", "slots = 2"] {
        assert!(declared(&ci(key)).is_err(), "{key}");
    }
}

// A workflow's inputs for the budget and the work's number are none where a declaration names none, so that the engine
// gives a workflow only what it takes; a budget of the project's own is a time of a second or more, and one that is
// none is refused with its key. The budget every project has is in run_tests.toml, read with the flows.
#[test]
fn a_declaration_may_name_the_inputs_of_the_budget_and_the_work_and_a_budget_of_its_own_of_a_second_or_more() {
    let text = declaration_text();
    let both = |fast: &str, full: &str| {
        format!(
            "{text}\n[ci.fast]\nworkflow = \"fast.yml\"\nrunners = [\"github\"]\ntoo_long = \"25m\"\n{fast}\n[ci.full]\n\
             workflows = [\"ci.yml\"]\nrunners = [\"github\"]\ntoo_long = \"2h\"\n{full}"
        )
    };
    let ci = |extra: &str| both(extra, "");
    for (written, input) in [("", ""), ("work_input = \"work\"\n", "work")] {
        let full = declared(&both("", written)).unwrap().ci.expect("it declares both").full;
        assert_eq!(full.work_input, input);
    }
    let fast = declared(&ci("")).unwrap().ci.expect("it declares both").fast;
    assert_eq!(
        (fast.budget_input.as_str(), fast.work_input.as_str(), fast.budget),
        ("", "", None)
    );
    let named = "budget_input = \"budget_seconds\"\nwork_input = \"work\"\nbudget = \"90s\"\n";
    let fast = declared(&ci(named)).unwrap().ci.expect("it declares both").fast;
    assert_eq!(
        (
            fast.budget_input.as_str(),
            fast.work_input.as_str(),
            fast.budget.as_deref()
        ),
        ("budget_seconds", "work", Some("90s"))
    );
    for wrong in ["0s", "ten minutes"] {
        let refused = declared(&ci(&format!("budget = \"{wrong}\"\n"))).unwrap_err();
        assert!(refused.contains("ci.fast.budget"), "{wrong}: {refused}");
    }
    assert_eq!(agents::budget_of("10m"), Ok(600));
    assert_eq!(agents::budget_of(" 1s "), Ok(1));
    assert!(agents::budget_of("0m").is_err());
    let read = read_beside();
    let fast = (read.tools.get("run_tests").and_then(|tool| tool.fast.as_ref())).expect("run_tests has [fast]");
    assert_eq!(agents::budget_of(&fast.budget), Ok(600), "the budget every project has");
}

#[test]
fn one_optional_lot_input_is_shared_by_the_fast_and_full_workflows() {
    let text = declaration_text();
    let ci = |input: &str| {
        format!(
            "{text}\n[ci]\n{input}\n[ci.fast]\nworkflow = \"fast.yml\"\nrunners = [\"github\"]\ntoo_long = \"25m\"\n\n[ci.full]\n\
             workflows = [\"ci.yml\"]\nrunners = [\"github\"]\ntoo_long = \"2h\"\n"
        )
    };
    for input in ["", "lot_input = \"Review_Manifest\""] {
        assert_eq!(declared(&ci(input)).unwrap().lot_most(), 1);
    }
    for (input, faults) in [
        ("lot_input = \"  \"", &["ci.lot_input: names a workflow input"][..]),
        (
            "lot_input = \"commit\"",
            &["ci.lot_input", "ci.fast.commit_input", "ci.full.commit_input"][..],
        ),
        (
            "lot_input = \"COMMIT\"",
            &["ci.lot_input", "ci.fast.commit_input", "ci.full.commit_input"][..],
        ),
    ] {
        let problem = declared(&ci(input)).unwrap_err();
        for fault in faults {
            assert!(problem.contains(fault), "{problem}");
        }
    }
}

// A project whose full workflows take the kind of each run names it as `kind_input` of `[ci.full]`: left out it is empty,
// and a name that is no name, or that is the name of another input the full workflows take or of the lot manifest (letter
// case aside), is refused with its key and the key it is named by. Each name the kind is checked against is refused on its
// own, in upper and mixed case, so that dropping one from the check fails here.
#[test]
fn a_full_workflows_kind_input_is_a_name_none_of_their_other_inputs_or_the_lot_manifest_names() {
    let text = declaration_text();
    let ci = |full: &str, lot: &str| {
        format!(
            "{text}\n[ci]\n{lot}\n[ci.fast]\nworkflow = \"fast.yml\"\nrunners = [\"github\"]\ntoo_long = \"25m\"\n\n[ci.full]\n\
             workflows = [\"ci.yml\"]\nrunners = [\"github\"]\ntoo_long = \"2h\"\n{full}\n"
        )
    };
    let left_out = declared(&ci("", "")).unwrap().ci.expect("it declares both");
    assert_eq!(left_out.full.kind_input, "");
    let named = declared(&ci("kind_input = \"kind\"", ""))
        .unwrap()
        .ci
        .expect("it declares both");
    assert_eq!(named.full.kind_input, "kind");
    for name in ["kind", "2kind", "kind-1", "kind_1"] {
        let read = declared(&ci(&format!("kind_input = \"{name}\""), "")).unwrap();
        assert_eq!(read.ci.expect("it declares both").full.kind_input, name);
    }
    let with_lot = declared(&ci("kind_input = \"kind\"", "lot_input = \"manifest\"")).unwrap();
    assert_eq!(with_lot.ci.expect("it declares both").full.kind_input, "kind");
    for (full, lot, faults) in [
        (
            "kind_input = \"run kind\"",
            "",
            &["ci.full.kind_input", "is no name"][..],
        ),
        ("kind_input = \"kind.x\"", "", &["ci.full.kind_input", "is no name"][..]),
        ("kind_input = \"kind x\"", "", &["ci.full.kind_input", "is no name"][..]),
        ("kind_input = \"kindé\"", "", &["ci.full.kind_input", "is no name"][..]),
        ("kind_input = \"kïnd\"", "", &["ci.full.kind_input", "is no name"][..]),
        (
            "runner_input = \"kind\"\nkind_input = \"KIND\"",
            "",
            &["ci.full.kind_input", "ci.full.runner_input"][..],
        ),
        (
            "commit_input = \"Kind\"\nkind_input = \"kind\"",
            "",
            &["ci.full.kind_input", "ci.full.commit_input"][..],
        ),
        (
            "call_input = \"kind\"\nkind_input = \"kind\"",
            "",
            &["ci.full.kind_input", "ci.full.call_input"][..],
        ),
        (
            "test_stop_input = \"KIND\"\nkind_input = \"kind\"",
            "",
            &["ci.full.kind_input", "ci.full.test_stop_input"][..],
        ),
        (
            "work_input = \"kind\"\nkind_input = \"Kind\"",
            "",
            &["ci.full.kind_input", "ci.full.work_input"][..],
        ),
        (
            "kind_input = \"KIND\"",
            "lot_input = \"kind\"",
            &["ci.full.kind_input", "ci.lot_input"][..],
        ),
        (
            "kind_input = \"Manifest\"",
            "lot_input = \"manifest\"",
            &["ci.full.kind_input", "ci.lot_input"][..],
        ),
        (
            "work_input = \"run\"\nkind_input = \"RUN\"",
            "",
            &["ci.full.kind_input", "ci.full.work_input"][..],
        ),
        (
            "kind_input = \"commit\"",
            "",
            &["ci.full.kind_input", "ci.full.commit_input"][..],
        ),
    ] {
        let problem = declared(&ci(full, lot)).unwrap_err();
        for fault in faults {
            assert!(problem.contains(fault), "{full}: {problem}");
        }
    }
}

// A project that has the engine publish the runs a lot's check was judged by sets `publish_runs` of `[ci.full]`: left out
// it is false, and set it needs `lot_input` of `[ci]`, because the record names the manifest the full workflows were
// given. One that sets it with no `lot_input` is refused with a fault that names both keys; one that sets both is read.
// Well under a millisecond alone.
#[test]
fn a_declaration_that_publishes_the_runs_of_a_check_must_also_name_the_lot_manifests_input() {
    let text = declaration_text();
    let ci = |before: &str, publish: &str| {
        format!(
            "{text}\n[ci]\n{before}\n[ci.fast]\nworkflow = \"fast.yml\"\nrunners = [\"github\"]\ntoo_long = \"25m\"\n\n[ci.full]\n\
             workflows = [\"ci.yml\"]\nrunners = [\"github\"]\ntoo_long = \"2h\"\n{publish}\n"
        )
    };
    let none = declared(&ci("", "")).unwrap().ci.expect("it declares both");
    assert!(
        !none.full.publish_runs,
        "a declaration that says nothing publishes nothing"
    );
    let off = declared(&ci("lot_input = \"manifest\"", "publish_runs = false")).unwrap();
    assert!(!off.ci.expect("it declares both").full.publish_runs);
    let both = declared(&ci("lot_input = \"manifest\"", "publish_runs = true")).unwrap();
    assert!(both.ci.expect("it declares both").full.publish_runs);
    let refused = declared(&ci("", "publish_runs = true")).unwrap_err();
    for key in ["ci.full.publish_runs", "ci.lot_input"] {
        assert!(refused.contains(key), "{key} is not in {refused}");
    }
}

// A project that holds the tests run before every merge to a time declares it as `test_too_long` of `[ci]`, a time in
// milliseconds or longer such as `200ms`, `2s` or `1m`: the engine reads it as whole milliseconds, and a project that
// declares none has none. A value that is no time, is zero, or does not fit is refused with its key. Every time of the
// declaration is read the same way, so `ms` is a unit of `too_long` too; only a budget, given to the workflow in whole
// seconds, refuses a time that is not whole seconds. Well under a millisecond alone.
#[test]
fn a_declaration_may_name_the_longest_a_test_may_take_as_a_time_of_a_millisecond_or_more() {
    let text = declaration_text();
    let ci = |before: &str| {
        format!(
            "{text}\n[ci]\n{before}\n[ci.fast]\nworkflow = \"fast.yml\"\nrunners = [\"github\"]\ntoo_long = \"25m\"\n\n[ci.full]\n\
             workflows = [\"ci.yml\"]\nrunners = [\"github\"]\ntoo_long = \"2h\"\n"
        )
    };
    let none = declared(&ci("")).unwrap().ci.expect("it declares both");
    assert_eq!((none.test_too_long.as_deref(), none.test_limit_millis()), (None, None));
    // The engine reads the limit from the text of a declaration it could use, as it reads the size of a lot from it.
    assert_eq!(
        Declaration::test_limit_millis_of(&ci("test_too_long = \"200ms\"")),
        Some(200)
    );
    assert_eq!(Declaration::test_limit_millis_of(&ci("")), None);
    for (written, millis) in [("200ms", 200), ("2s", 2000), ("1m", 60_000), (" 1ms ", 1)] {
        let read = declared(&ci(&format!("test_too_long = \"{written}\"")))
            .unwrap_or_else(|why| panic!("{written}: {why}"))
            .ci
            .expect("it declares both");
        assert_eq!(read.test_limit_millis(), Some(millis), "{written}");
    }
    let mut missed = Vec::new();
    for wrong in [
        "0ms",
        "0s",
        "",
        "fast",
        "200",
        "1.5s",
        "-1ms",
        "18446744073709551615m",
        "18446744073709551616ms",
        // Seconds that fit a `u64` but make more milliseconds than one does.
        "213503982334601d",
    ] {
        match declared(&ci(&format!("test_too_long = \"{wrong}\""))) {
            Ok(_) => missed.push(format!("{wrong:?}: accepted")),
            Err(refused) if !refused.contains("ci.test_too_long: ") => missed.push(format!("{wrong:?}: {refused}")),
            Err(refused) if !refused.starts_with("main:wf-agents.toml: ") => {
                missed.push(format!("{wrong:?}: said not where it was read: {refused}"))
            }
            Err(_) => {}
        }
    }
    // Every wrong value is tried before the test says which was not refused as it should be.
    assert!(missed.is_empty(), "{missed:#?}");
    // One reading of a time for every key of the declaration: `ms` is read by `span`, and a budget that is not whole
    // seconds is refused.
    assert_eq!(agents::span("200ms").unwrap(), std::time::Duration::from_millis(200));
    assert!(agents::span("1.5s").is_err());
    assert_eq!(agents::budget_of("2000ms"), Ok(2));
    let refused = agents::budget_of("1500ms").unwrap_err();
    assert!(refused.contains("not whole seconds"), "{refused}");
    assert!(agents::budget_of("500ms").is_err());
    let text = ci("").replace("too_long = \"25m\"", "too_long = \"500ms\"");
    assert_eq!(declared(&text).unwrap().ci.unwrap().fast.too_long, "500ms");
}

// The edges of a limit's reading, whose reference is the declaration's grammar of a time (a whole number, then one of
// `ms`, `s`, `m`, `h`, `d`, with nothing else): the largest limit a `u64` of milliseconds holds is read, whole, and
// the same time in another unit is the same limit; every unit keeps its size, and `ms` is milliseconds, not minutes.
#[test]
fn a_limit_is_read_to_the_millisecond_in_each_unit_up_to_the_largest_a_u64_of_milliseconds_holds() {
    for (written, millis) in [
        ("1000ms", 1_000),
        ("1s", 1_000),
        ("5m", 300_000),
        ("5ms", 5),
        ("1h", 3_600_000),
        ("1d", 86_400_000),
        ("18446744073709551615ms", u64::MAX),
        ("007ms", 7),
    ] {
        assert_eq!(agents::test_limit_of(written), Ok(millis), "{written}");
    }
    // The units that were read before `ms` was one are read as before.
    for (written, seconds) in [("30s", 30), ("90m", 5400), ("2h", 7200), ("1d", 86_400)] {
        assert_eq!(
            agents::span(written).unwrap(),
            std::time::Duration::from_secs(seconds),
            "{written}"
        );
    }
    assert_eq!(agents::budget_of("1s"), Ok(1));
    assert_eq!(agents::budget_of("1000ms"), Ok(1));
    assert_eq!(agents::budget_of("10m"), Ok(600));
}

// What the grammar of a time does not allow is refused wherever a time is read: a space, a capital, a sign, a second
// unit, a unit alone or a number alone. The declaration's text is TOML, so a limit written as a number, not a text, is
// not a time either; and the limit is a key of `[ci]` alone, not of the fast workflow's table.
#[test]
fn a_limit_that_the_grammar_of_a_time_does_not_allow_is_refused_where_the_declaration_is_read() {
    let text = declaration_text();
    let ci = |before: &str, fast: &str| {
        format!(
            "{text}\n[ci]\n{before}\n[ci.fast]\nworkflow = \"fast.yml\"\nrunners = [\"github\"]\ntoo_long = \"25m\"\n{fast}\n\n\
             [ci.full]\nworkflows = [\"ci.yml\"]\nrunners = [\"github\"]\ntoo_long = \"2h\"\n"
        )
    };
    let mut missed = Vec::new();
    for wrong in [
        "200 ms", "200MS", "200Ms", "ms", "1msx", "1mms", "1sms", "+5ms", "1_000ms", "1e3ms", "٣ms", "0.5ms", " ", "\t",
    ] {
        match declared(&ci(&format!("test_too_long = {wrong:?}"), "")) {
            Ok(_) => missed.push(format!("{wrong:?}: accepted")),
            Err(refused) if !refused.contains("ci.test_too_long: ") => missed.push(format!("{wrong:?}: {refused}")),
            Err(_) => {}
        }
    }
    for (what, text) in [
        ("a number", ci("test_too_long = 200", "")),
        ("a list", ci("test_too_long = [\"200ms\"]", "")),
        ("in the fast workflow's table", ci("", "test_too_long = \"200ms\"")),
        ("twice", ci("test_too_long = \"200ms\"\ntest_too_long = \"300ms\"", "")),
    ] {
        if declared(&text).is_ok() {
            missed.push(format!("{what}: accepted"));
        }
    }
    assert!(missed.is_empty(), "{missed:#?}");
}

// This repository's declaration writes the limit of one test that the check before a merge holds a test new to the
// project to, and the engine reads it as 200 milliseconds: a limit the declaration holds in a form the engine does not
// read would leave every new test unjudged. The declaration is read as a project's is, beside the flows of the tests.
#[test]
fn the_declaration_of_this_repository_writes_the_limit_of_one_test_and_the_engine_reads_it() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let text = fs::read_to_string(root.join("wf-agents.toml")).unwrap();
    let read = Declaration::read(&text, "main:wf-agents.toml", &read_beside())
        .unwrap_or_else(|why| panic!("the declaration of this repository: {why}"));
    let ci = read.ci.expect("the declaration has a [ci]");
    assert_eq!(ci.test_too_long.as_deref(), Some("200ms"));
    assert_eq!(ci.test_limit_millis(), Some(200));
}

// A project that has its schedule run workflows on main names them in `[ci.nightly]` beside the fast and the full
// workflow: one that names none is read with none, as it is read now; one that names some is read with their files'
// names, the artifact of their JUnit files being the full workflows' where it names none. A nightly workflow that names
// no file, is named twice, is the fast or a full workflow, or is declared with no workflows is refused, each fault with
// its key. Well under a millisecond alone; no other test holds a nightly declaration.
#[test]
fn a_declaration_may_name_the_nightly_workflows_whose_results_the_engine_reads() {
    let text = declaration_text();
    let ci = |nightly: &str| {
        format!(
            "{text}\n[ci.fast]\nworkflow = \"fast.yml\"\nrunners = [\"github\"]\ntoo_long = \"25m\"\n\n[ci.full]\n\
             workflows = [\"ci.yml\"]\nrunners = [\"github\"]\ntoo_long = \"2h\"\n{nightly}"
        )
    };
    let none = declared(&ci("")).unwrap().ci.expect("it declares both");
    assert_eq!(
        none.nightly, None,
        "a declaration with no [ci.nightly] is read as before"
    );
    let named = declared(&ci("\n[ci.nightly]\nworkflows = [\"nightly.yml\", \"soak.yml\"]\n"))
        .unwrap()
        .ci
        .expect("it declares both")
        .nightly
        .expect("it names nightly workflows");
    assert_eq!(named.workflows, ["nightly.yml", "soak.yml"]);
    let full = declared(&ci("")).unwrap().ci.expect("it declares both").full.results;
    assert_eq!(
        named.results, full,
        "the nightly workflows report their tests as the full ones do"
    );
    let own = declared(&ci(
        "\n[ci.nightly]\nworkflows = [\"nightly.yml\"]\nresults = \"night-results\"\n",
    ))
    .unwrap()
    .ci
    .expect("it declares both")
    .nightly
    .expect("it names nightly workflows");
    assert_eq!(own.results, "night-results");
    assert!(
        named.step_seconds.is_empty(),
        "no workflow reports step seconds unless it is named"
    );
    let reporting = declared(&ci(
        "\n[ci.nightly]\nworkflows = [\"nightly.yml\", \"soak.yml\"]\nstep_seconds = [\"soak.yml\"]\n",
    ))
    .unwrap()
    .ci
    .expect("it declares both")
    .nightly
    .expect("it names nightly workflows");
    assert_eq!(reporting.step_seconds, ["soak.yml"]);
    assert!(
        named.tests.is_empty() && reporting.tests.is_empty(),
        "no workflow lists the project's tests unless it is named"
    );
    let listing = declared(&ci(
        "\n[ci.nightly]\nworkflows = [\"nightly.yml\", \"soak.yml\"]\nstep_seconds = [\"soak.yml\"]\ntests = [\"nightly.yml\"]\n",
    ))
    .unwrap()
    .ci
    .expect("it declares both")
    .nightly
    .expect("it names nightly workflows");
    assert_eq!(listing.tests, ["nightly.yml"]);
    assert_eq!(
        listing.step_seconds,
        ["soak.yml"],
        "naming the tests leaves the steps' key as it was"
    );
    let mut missed = Vec::new();
    for (wrong, fault) in [
        ("workflows = []", "ci.nightly.workflows: names at least one workflow"),
        (
            "workflows = [\"\"]",
            "ci.nightly.workflows: \"\" is no workflow file's name",
        ),
        (
            "workflows = [\".github/workflows/nightly.yml\"]",
            "ci.nightly.workflows: \".github/workflows/nightly.yml\" is no workflow file's name",
        ),
        (
            "workflows = [\"nightly.yml\", \"nightly.yml\"]",
            "ci.nightly.workflows: names nightly.yml twice",
        ),
        (
            "workflows = [\"fast.yml\"]",
            "ci.nightly.workflows: fast.yml is the workflow of ci.fast or ci.full",
        ),
        (
            "workflows = [\"ci.yml\"]",
            "ci.nightly.workflows: ci.yml is the workflow of ci.fast or ci.full",
        ),
        (
            "workflows = [\"nightly.yml\"]\nresults = \" \"",
            "ci.nightly.results: names the artifact",
        ),
        (
            "workflows = [\"nightly.yml\"]\nstep_seconds = [\"soak.yml\"]",
            "ci.nightly.step_seconds: \"soak.yml\" is none of ci.nightly.workflows",
        ),
        (
            "workflows = [\"nightly.yml\"]\nstep_seconds = [\"nightly.yml\", \"nightly.yml\"]",
            "ci.nightly.step_seconds: names nightly.yml twice",
        ),
        (
            "workflows = [\"nightly.yml\"]\ntests = [\"soak.yml\"]",
            "ci.nightly.tests: \"soak.yml\" is none of ci.nightly.workflows",
        ),
        (
            "workflows = [\"nightly.yml\"]\ntests = [\"nightly.yml\", \"nightly.yml\"]",
            "ci.nightly.tests: names nightly.yml twice",
        ),
    ] {
        match declared(&ci(&format!("\n[ci.nightly]\n{wrong}\n"))) {
            Ok(_) => missed.push(format!("{wrong}: accepted")),
            Err(refused) if !refused.contains(fault) => missed.push(format!("{wrong}: {refused}")),
            Err(_) => {}
        }
    }
    // Every wrong declaration is tried before the test says which was not refused as it should be.
    assert!(missed.is_empty(), "{missed:#?}");
    let refused = declared(&ci("\n[ci.nightly]\nworkflow = \"nightly.yml\"\n")).unwrap_err();
    assert!(
        refused.contains("unknown field `workflow`") || refused.contains("missing field"),
        "{refused}"
    );
}

// A project may name, among its nightly workflows, those the engine starts itself on main, each with the time its latest
// run must have begun ago: one that names none is read with none, so the schedule runs every workflow; one that names
// some is read with their times, as `start_every_of` gives them. A name that is none
// of the nightly workflows, a time that is no time and a time under the hour the engine looks at its workflows by are
// refused, each fault with its key. Well under a millisecond alone; fails where the key is unknown to the declaration.
#[test]
fn a_declaration_may_name_the_nightly_workflows_the_engine_starts_and_how_often() {
    let text = declaration_text();
    let ci = |nightly: &str| {
        format!(
            "{text}\n[ci.fast]\nworkflow = \"fast.yml\"\nrunners = [\"github\"]\ntoo_long = \"25m\"\n\n[ci.full]\n\
             workflows = [\"ci.yml\"]\nrunners = [\"github\"]\ntoo_long = \"2h\"\n\n[ci.nightly]\n{nightly}\n"
        )
    };
    let read = |nightly: &str| {
        declared(&ci(nightly))
            .unwrap()
            .ci
            .expect("it declares both")
            .nightly
            .expect("it names nightly workflows")
    };
    let scheduled = read("workflows = [\"nightly.yml\"]");
    assert!(scheduled.start_every.is_empty(), "the schedule runs what names no time");
    assert_eq!(scheduled.start_every_of("nightly.yml"), None);
    let started = read(
        "workflows = [\"nightly.yml\", \"soak.yml\"]\nstart_every = { \"nightly.yml\" = \"7d\", \"soak.yml\" = \"90m\" }",
    );
    assert_eq!(
        started.start_every_of("nightly.yml"),
        Some(std::time::Duration::from_secs(7 * 86_400))
    );
    assert_eq!(
        started.start_every_of("soak.yml"),
        Some(std::time::Duration::from_secs(90 * 60))
    );
    assert_eq!(started.start_every_of("other.yml"), None);
    let mut missed = Vec::new();
    for (wrong, fault) in [
        (
            "workflows = [\"nightly.yml\"]\nstart_every = { \"soak.yml\" = \"7d\" }",
            "ci.nightly.start_every: \"soak.yml\" is none of ci.nightly.workflows",
        ),
        (
            "workflows = [\"nightly.yml\"]\nstart_every = { \"nightly.yml\" = \"weekly\" }",
            "ci.nightly.start_every: nightly.yml: \"weekly\" is no time",
        ),
        (
            "workflows = [\"nightly.yml\"]\nstart_every = { \"nightly.yml\" = \"59m\" }",
            "ci.nightly.start_every: nightly.yml: \"59m\" is under an hour",
        ),
    ] {
        match declared(&ci(wrong)) {
            Ok(_) => missed.push(format!("{wrong}: accepted")),
            Err(refused) if !refused.contains(fault) => missed.push(format!("{wrong}: {refused}")),
            Err(_) => {}
        }
    }
    // Every wrong declaration is tried before the test says which was not refused as it should be.
    assert!(missed.is_empty(), "{missed:#?}");
    assert_eq!(
        read("workflows = [\"nightly.yml\"]\nstart_every = { \"nightly.yml\" = \"1h\" }").start_every_of("nightly.yml"),
        Some(std::time::Duration::from_secs(3600)),
        "an hour is the least time"
    );
}

// A project may name checks of its fast workflow that the check before a merge runs first, beside the full workflows: one
// that names none is read with none, as it is read now; one that names some is read with them, in its order. A name that
// is none of the fast workflow's checks, which it could not run by name, and a name given twice are refused, each fault
// with its key, and every fault is said at once. Fails where such a declaration is read, or refused under another key.
#[test]
fn a_declaration_may_name_the_checks_run_first_among_the_fast_workflows_checks_once_each() {
    let text = declaration_text();
    let ci = |first: &str| {
        format!(
            "{text}\n[ci.fast]\nworkflow = \"fast.yml\"\nrunners = [\"github\"]\ntoo_long = \"25m\"\n\
             checks = [\"static\", \"runtime\", \"proof\"]\n\n[ci.full]\nworkflows = [\"ci.yml\"]\nrunners = [\"github\"]\n\
             too_long = \"2h\"\n{first}"
        )
    };
    let none = declared(&ci("")).unwrap().ci.expect("it declares both");
    assert!(
        none.full.first_checks.is_empty(),
        "a declaration that names none runs none first"
    );
    let named = declared(&ci("first_checks = [\"proof\", \"static\"]\n")).unwrap();
    assert_eq!(
        named.ci.expect("it declares both").full.first_checks,
        ["proof", "static"]
    );
    let refused = declared(&ci("first_checks = [\"lint\", \"static\", \"static\"]\n")).unwrap_err();
    for fault in [
        "ci.full.first_checks: \"lint\" is none of ci.fast.checks",
        "ci.full.first_checks: names static twice",
    ] {
        assert!(refused.contains(fault), "{fault} is not in {refused}");
    }
}

// A project may name full workflows that are run for the next lot before its turn: none where it says nothing, and a
// name that is no full workflow, or one given twice, is refused with its key. Fails where such a declaration is read.
#[test]
fn a_declaration_may_name_full_workflows_run_ahead_once_each() {
    let text = declaration_text();
    let ci = |ahead: &str| {
        format!(
            "{text}\n[ci.fast]\nworkflow = \"fast.yml\"\nrunners = [\"github\"]\ntoo_long = \"25m\"\n\n[ci.full]\n\
             workflows = [\"ci.yml\", \"proof.yml\"]\nrunners = [\"github\"]\ntoo_long = \"2h\"\n{ahead}"
        )
    };
    let none = declared(&ci("")).unwrap().ci.expect("it declares both");
    assert!(
        none.full.ahead.is_empty(),
        "a declaration that names none runs none ahead"
    );
    assert!(!flow::agents::Declaration::runs_ahead(&ci("")));
    assert!(flow::agents::Declaration::runs_ahead(&ci("ahead = [\"proof.yml\"]\n")));
    let refused = declared(&ci("ahead = [\"lint.yml\", \"proof.yml\", \"proof.yml\"]\n")).unwrap_err();
    for fault in [
        "ci.full.ahead: \"lint.yml\" is none of ci.full.workflows",
        "ci.full.ahead: names proof.yml twice",
    ] {
        assert!(refused.contains(fault), "{fault} is not in {refused}");
    }
}

// A project may name full workflows asked for on each earlier commit of a lot: none where it says nothing, and a name
// that is no full workflow, or one given twice, is refused with its key. Fails where such a declaration is read.
#[test]
fn a_declaration_may_name_full_workflows_of_a_lots_earlier_commits_once_each() {
    let text = declaration_text();
    let ci = |earlier: &str| {
        format!(
            "{text}\n[ci.fast]\nworkflow = \"fast.yml\"\nrunners = [\"github\"]\ntoo_long = \"25m\"\n\n[ci.full]\n\
             workflows = [\"ci.yml\", \"proof.yml\"]\nrunners = [\"github\"]\ntoo_long = \"2h\"\n{earlier}"
        )
    };
    let none = declared(&ci("")).unwrap().ci.expect("it declares both");
    assert!(none.full.earlier_commits.is_empty());
    let named = declared(&ci("earlier_commits = [\"proof.yml\"]\n"))
        .unwrap()
        .ci
        .expect("it declares both");
    assert_eq!(named.full.earlier_commits, ["proof.yml"]);
    let refused = declared(&ci("earlier_commits = [\"lint.yml\", \"proof.yml\", \"proof.yml\"]\n")).unwrap_err();
    for fault in [
        "ci.full.earlier_commits: \"lint.yml\" is none of ci.full.workflows",
        "ci.full.earlier_commits: names proof.yml twice",
    ] {
        assert!(refused.contains(fault), "{fault} is not in {refused}");
    }
}

// A project may name full workflows run on each waiting work, with how many works at once: none where it says nothing. A
// name that is no full workflow or is given twice, and names with no number of works, or zero, are refused with their key.
// Fails where such a declaration is read. Well under a millisecond alone; no other test holds these keys.
#[test]
fn a_declaration_may_name_workflows_run_on_waiting_works_with_how_many_at_once() {
    let text = declaration_text();
    let ci = |precheck: &str| {
        format!(
            "{text}\n[ci.fast]\nworkflow = \"fast.yml\"\nrunners = [\"github\"]\ntoo_long = \"25m\"\n\n[ci.full]\n\
             workflows = [\"ci.yml\", \"proof.yml\"]\nrunners = [\"github\"]\ntoo_long = \"2h\"\n{precheck}"
        )
    };
    let none = declared(&ci("")).unwrap().ci.expect("it declares both");
    assert!(none.full.precheck.is_empty() && none.full.precheck_most.is_none());
    let some = declared(&ci("precheck = [\"proof.yml\"]\nprecheck_most = 8\n")).unwrap();
    let some = some.ci.expect("it declares both");
    assert_eq!(some.full.precheck, ["proof.yml"]);
    assert_eq!(some.full.precheck_most, Some(8));
    let refused = declared(&ci("precheck = [\"lint.yml\", \"proof.yml\", \"proof.yml\"]\n")).unwrap_err();
    for fault in [
        "ci.full.precheck: \"lint.yml\" is none of ci.full.workflows",
        "ci.full.precheck: names proof.yml twice",
        "ci.full.precheck_most: at least 1",
    ] {
        assert!(refused.contains(fault), "{fault} is not in {refused}");
    }
    let refused = declared(&ci("precheck = [\"proof.yml\"]\nprecheck_most = 0\n")).unwrap_err();
    assert!(refused.contains("ci.full.precheck_most: at least 1"), "{refused}");
}

// A workflow names the machines it may run on in the order of preference, as a list; the engine picks one for each run, so
// a measurement must give its workflow the machine picked by an input that holds `{runner}`. An empty list, an empty or a
// repeated name, a measurement that gives no `{runner}`, and the key of the single machine of an earlier engine are
// refused, each said with its key. Well under a millisecond alone; no other test holds the machines of a declaration.
#[test]
fn a_declaration_names_the_machines_a_workflow_may_run_on_in_order_and_refuses_what_is_not_a_list_of_them() {
    let text = declaration_text();
    let fast = "\n[ci.fast]\nworkflow = \"fast.yml\"\nrunners = [\"14900k\", \"nuc\"]\ntoo_long = \"2h\"\n";
    let full = "\n[ci.full]\nworkflows = [\"ci.yml\"]\nrunners = [\"14900k\"]\ntoo_long = \"2h\"\n";
    let read = declared(&format!("{text}{fast}{full}")).expect("it reads");
    let ci = read.ci.expect("both");
    assert_eq!(ci.fast.runners, ["14900k", "nuc"], "in the order written");
    assert_eq!(
        ci.fast.runner_input, "runner",
        "the input the machine is given in, by default"
    );
    let refused = |fast: &str, full: &str| declared(&format!("{text}{fast}{full}")).unwrap_err();
    let said = refused(&fast.replace("[\"14900k\", \"nuc\"]", "[]"), full);
    assert!(said.contains("ci.fast.runners: names at least one machine"), "{said}");
    let said = refused(fast, &full.replace("[\"14900k\"]", "[\"nuc\", \"nuc\"]"));
    assert!(said.contains("ci.full.runners: names nuc twice"), "{said}");
    let said = refused(&fast.replace("\"nuc\"", "\" \""), full);
    assert!(said.contains("ci.fast.runners: names nothing as a machine"), "{said}");
    // The key of an earlier engine, one machine, is not read as a list of one.
    let said = refused(
        &fast.replace("runners = [\"14900k\", \"nuc\"]", "runner = \"14900k\""),
        full,
    );
    assert!(said.contains("runner"), "{said}");
    // A measurement whose inputs give no `{runner}` is refused: the machine the engine picked would not reach the run.
    let measure = r#"
[ci.measure.compare]
about = "a"
workflow = "bench.yml"
runners = ["nuc"]
too_long = "3h"
sides = ["base", "twin", "head"]
reference = "base"
twin = "twin"
resolution = { rps = 0.02 }
inputs = { call = "{call}", commit = "{commit}", first = "{first}", rounds = "{rounds}", pieces = "{pieces}" }
artifact = "measurement"
file = "compare.csv"
metrics = { rps = "requests/s" }
"#;
    let said = refused(fast, &format!("{full}{measure}"));
    assert!(
        said.contains(
            "ci.measure.compare.inputs: no input holds {runner}, which is the machine the engine picked for the run"
        ),
        "{said}"
    );
    let said = refused(fast, &format!("{full}{}", measure.replace("[\"nuc\"]", "[]")));
    assert!(
        said.contains("ci.measure.compare.runners: names at least one machine"),
        "{said}"
    );
    let none = measure.replace("too_long = \"3h\"", "too_long = \"3h\"\nslice_rounds = 0");
    let said = refused(fast, &format!("{full}{none}"));
    assert!(
        said.contains("ci.measure.compare.slice_rounds: a slice runs at least one round"),
        "{said}"
    );
    // A metric named as one of the columns every measurement's file has would read that column as the metric.
    for column in ["side", "round", "piece", "took"] {
        let named = measure.replace("metrics = { ", &format!("metrics = {{ {column} = \"s\", "));
        let said = refused(fast, &format!("{full}{named}"));
        assert!(
            said.contains(&format!(
                "ci.measure.compare.metrics.{column}: is a column every measurement's file has"
            )),
            "{said}"
        );
    }
}

// A project that measures declares each measurement by its name beside the fast and the full workflow, which it must
// still have: one that declares none is read with none, and one that declares one is read with what it declares, the
// inputs an agent may set left out where it may set none, and the engine fills its inputs for a slice. One that leaves
// out what a measurement needs, or declares it with no other workflow, is refused, and so is a measurement that is not
// well formed: every fault of it said at once, each with its key, among them its sides, its reference and twin, its
// resolutions and the slice's places in its inputs. Well under a millisecond alone; no other test holds a measurement's
// declaration.
#[test]
fn a_declaration_may_name_measurements_each_with_its_workflow_inputs_and_metrics() {
    let text = declaration_text();
    let fast = "\n[ci.fast]\nworkflow = \"fast.yml\"\nrunners = [\"github\"]\ntoo_long = \"2h\"\n";
    let full = "\n[ci.full]\nworkflows = [\"ci.yml\"]\nrunners = [\"github\"]\ntoo_long = \"2h\"\n";
    let measure = r#"
[ci.measure.compare]
about = "the commit's image against where its change began"
workflow = "redis-bench.yml"
runners = ["14900k"]
too_long = "3h"
sides = ["base", "twin", "head"]
reference = "base"
twin = "twin"
resolution = { rps = 0.02 }
inputs = { mode = "compare", revisions = "base={base} head={commit} head-twin={commit}", call = "{call}", runner = "{runner}", slice = "{first} {rounds} {pieces}" }
open = ["tests", "passes"]
artifact = "measurement"
file = "compare.csv"
metrics = { rps = "requests/s", p99_ms = "ms" }
"#;
    let none = declared(&format!("{text}{fast}{full}"))
        .unwrap()
        .ci
        .expect("both")
        .measure;
    assert!(none.is_empty(), "{none:?}");
    let named = declared(&format!("{text}{fast}{full}{measure}"))
        .unwrap()
        .ci
        .expect("all three")
        .measure;
    let text_of = |s: &str| s.to_string();
    let pairs = |pairs: &[(&str, &str)]| -> BTreeMap<String, String> {
        pairs.iter().map(|(k, v)| (text_of(k), text_of(v))).collect()
    };
    let compare = agents::Measurement {
        about: text_of("the commit's image against where its change began"),
        workflow: text_of("redis-bench.yml"),
        runners: vec![text_of("14900k")],
        too_long: text_of("3h"),
        slice_rounds: None,
        sides: vec![text_of("base"), text_of("twin"), text_of("head")],
        reference: text_of("base"),
        twin: text_of("twin"),
        resolution: BTreeMap::from([(text_of("rps"), agents::Resolution(0.02))]),
        inputs: pairs(&[
            ("call", "{call}"),
            ("mode", "compare"),
            ("revisions", "base={base} head={commit} head-twin={commit}"),
            ("runner", "{runner}"),
            ("slice", "{first} {rounds} {pieces}"),
        ]),
        open: vec![text_of("tests"), text_of("passes")],
        artifact: text_of("measurement"),
        file: text_of("compare.csv"),
        metrics: pairs(&[("p99_ms", "ms"), ("rps", "requests/s")]),
        cores: None,
    };
    assert_eq!(named, BTreeMap::from([(text_of("compare"), compare.clone())]));
    // The engine fills the commit, the base, the call and the slice, and gives each input an agent sets as it set it.
    let nuc = agents::Placed {
        runner: "nuc",
        gate: false,
    };
    let set = pairs(&[("tests", "set get")]);
    let slice = agents::Slice {
        first: 7,
        rounds: 6,
        pieces: vec![text_of("set"), text_of("get")],
    };
    assert_eq!(
        compare.inputs_of("c0ffee", "ba5e", "f00d", nuc, &slice, &set, no_time),
        Ok(vec![
            (text_of("call"), text_of("f00d")),
            (text_of("mode"), text_of("compare")),
            (text_of("revisions"), text_of("base=ba5e head=c0ffee head-twin=c0ffee")),
            (text_of("runner"), text_of("nuc")),
            (text_of("slice"), text_of("7 6 set get")),
            (text_of("tests"), text_of("set get")),
        ])
    );
    let first = agents::Slice {
        first: 1,
        rounds: 6,
        pieces: Vec::new(),
    };
    assert_eq!(
        compare
            .inputs_of("c0ffee", "ba5e", "f00d", nuc, &first, &set, no_time)
            .unwrap()[4]
            .1,
        "1 6 "
    );
    let deadline = measure.replace("inputs = { ", "inputs = { cutoff = \"{deadline_ms}\", ");
    let with_deadline = declared(&format!("{text}{fast}{full}{deadline}"))
        .expect("a measurement may map the deadline")
        .ci
        .expect("a declaration with workflows");
    assert_eq!(with_deadline.measure["compare"].inputs["cutoff"], "{deadline_ms}");
    // Where an input holds the place, the engine asks for the time and fills it as whole milliseconds, and does not fill
    // the same text in an input an agent set; where the time cannot be given, there are no inputs.
    let mapping = &with_deadline.measure["compare"];
    assert!(mapping.maps_the_deadline() && !compare.maps_the_deadline());
    let hostile = pairs(&[("tests", "{deadline_ms}")]);
    let filled = mapping
        .inputs_of("c0ffee", "ba5e", "f00d", nuc, &first, &hostile, || {
            Ok(1_700_000_007_000)
        })
        .unwrap();
    assert!(
        filled.contains(&(text_of("cutoff"), text_of("1700000007000"))),
        "{filled:?}"
    );
    assert!(
        filled.contains(&(text_of("tests"), text_of("{deadline_ms}"))),
        "{filled:?}"
    );
    assert_eq!(
        mapping.inputs_of("c0ffee", "ba5e", "f00d", nuc, &first, &set, || Err(
            "no clock".to_string()
        )),
        Err("no clock".to_string())
    );
    let conflict = deadline.replace("open = [\"tests\", \"passes\"]", "open = [\"cutoff\"]");
    let refused = declared(&format!("{text}{fast}{full}{conflict}")).unwrap_err();
    assert!(
        refused.contains("ci.measure.compare.open: cutoff is given in inputs as well"),
        "{refused}"
    );
    let lacking = measure.replace("too_long = \"3h\"\n", "");
    let refused = declared(&format!("{text}{fast}{full}{lacking}")).unwrap_err();
    assert!(refused.contains("missing field `too_long`"), "{refused}");
    let refused = declared(&format!("{text}{measure}")).unwrap_err();
    assert!(refused.contains("missing field `fast`"), "{refused}");
    // The form of an earlier engine, one measure workflow, is no measurement.
    let earlier = "\n[ci.measure]\nworkflow = \"measure.yml\"\nrunners = [\"14900k\"]\ntoo_long = \"30m\"\n";
    assert!(declared(&format!("{text}{fast}{full}{earlier}")).is_err());
    let wrong = measure
        .replace("[ci.measure.compare]", "[ci.measure.\"com pare\"]")
        .replace("3h", "soon")
        .replace("call = \"{call}\"", "call = \"{run}\"")
        .replace("head={commit} head-twin={commit}", "head=HEAD")
        .replace("open = [\"tests\", \"passes\"]", "open = [\"mode\", \"a b\"]")
        .replace("metrics = { rps = \"requests/s\", p99_ms = \"ms\" }", "metrics = {}")
        .replace("file = \"compare.csv\"", "file = \" \"")
        .replace("sides = [\"base\", \"twin\", \"head\"]", "sides = [\"base\", \"base\"]")
        .replace("twin = \"twin\"", "twin = \"base\"")
        .replace("resolution = { rps = 0.02 }", "resolution = { rps = 1.5, wall = 0.01 }")
        .replace(", slice = \"{first} {rounds} {pieces}\"", ", slice = \"{first}\"");
    let refused = declared(&format!("{text}{fast}{full}{wrong}")).unwrap_err();
    for fault in [
        "ci.measure.com pare: a measurement's name holds only letters, digits, `_` and `-`",
        "ci.measure.com pare.too_long: \"soon\" is no time such as 90m or 2h",
        "ci.measure.com pare.file: names nothing",
        "ci.measure.com pare.inputs.call: a brace outside {commit}, {base}, {call}, {runner}, {first}, {rounds}, {pieces}, {gate}, \
         {deadline_ms}, which the engine fills",
        "ci.measure.com pare.inputs: no input holds {rounds}, how many rounds the slice runs",
        "ci.measure.com pare.inputs: no input holds {pieces}, the pieces the slice measures",
        "ci.measure.com pare.sides: names at least three sides, the reference, the twin and one compared with them",
        "ci.measure.com pare.sides: names base twice",
        "ci.measure.com pare.twin: base is the reference too; the twin is a second copy of it, a side of its own",
        "ci.measure.com pare.resolution.rps: 1.5 is no part above 0 and under 1, such as 0.02",
        "ci.measure.com pare.resolution.wall: is none of metrics",
        "ci.measure.com pare.inputs: no input holds {call}, by which the engine finds the run it asked for",
        "ci.measure.com pare.inputs: no input holds {commit}, which is what is measured",
        "ci.measure.com pare.open: mode is given in inputs as well",
        "ci.measure.com pare.open: \"a b\" is not an input's name: letters, digits, `_` and `-`",
        "ci.measure.com pare.metrics: names no column that holds a metric",
    ] {
        assert!(refused.contains(fault), "{fault}\n\n{refused}");
    }
    let elsewhere = (measure.replace("reference = \"base\"", "reference = \"main\""))
        .replace("slice = \"{first} {rounds} {pieces}\"", "slice = \"{rounds} {pieces}\"");
    let refused = declared(&format!("{text}{fast}{full}{elsewhere}")).unwrap_err();
    for fault in [
        "ci.measure.compare.reference: \"main\" is none of sides",
        "ci.measure.compare.inputs: no input holds {first}, the number of the slice's first round",
    ] {
        assert!(refused.contains(fault), "{fault}\n\n{refused}");
    }
    // The cores a measurement times on may be left out, which the project then does not say, or given; none is no cores.
    let cored = |cores: &str| {
        declared(&format!(
            "{text}{fast}{full}{}",
            measure.replace("metrics =", &format!("{cores}metrics ="))
        ))
    };
    let cores = |declaration: Result<_, String>| {
        let declaration: Declaration = declaration.expect("the declaration is read");
        declaration.ci.expect("all three").measure["compare"].cores
    };
    assert_eq!(cores(cored("")), None);
    assert_eq!(cores(cored("cores = 4\n")), Some(4));
    let refused = cored("cores = 0\n").unwrap_err();
    assert!(
        refused.contains("ci.measure.compare.cores: a measurement times on at least one core"),
        "{refused}"
    );
}

// How an entry of the design tree is found is the tree's rules'', the same for every project: a `[format]` in
// `agents/tree.toml` that names no kind, or whose heading or reference lacks the place of the kind or of the name,
// could find no entry, and one that lacks a kind the forms are checked for gives the check nothing to check by: each is
// refused as the files are read, with where it was read; one that holds all is taken as written.
#[test]
fn a_format_of_the_tree_that_could_find_no_entry_is_refused_as_the_files_are_read_with_where_they_were_read() {
    let dir = copy("tree-format");
    let file = dir.join("agents/tree.toml");
    let text = fs::read_to_string(&file).unwrap();
    let format = "[format]\nkinds = [{ kind = \"principle\", dir = \"principles/\" }, { kind = \"decision\", dir = \"decisions/\" }]\nheading = \"### {kind} {name}\"\nreference = \"{kind} {name}\"\n";
    assert!(
        text.contains(format),
        "the file of the tests holds the format this test changes"
    );
    let wrong = "[format]\nkinds = []\nheading = \"## {kind}\"\nreference = \"{name}\"\n";
    fs::write(&file, text.replace(format, wrong)).unwrap();
    let refused = agents::read(&dir).unwrap_err();
    assert!(refused.contains(&file.display().to_string()), "{refused}");
    for fault in [
        "format.kinds names no kind",
        "format.heading must hold {name}",
        "format.reference must hold {kind}",
        "format.kinds lacks the kind principle",
        "format.kinds lacks the kind decision",
    ] {
        assert!(refused.contains(fault), "{fault} is not in: {refused}");
    }
    let empty = "[format]\nkinds = [{ kind = \"principle\", dir = \"\" }, { kind = \"decision\", dir = \"decisions/\" }]\nheading = \"## {kind}: {name}\"\nreference = \"{kind} {name}\"\n";
    fs::write(&file, text.replace(format, empty)).unwrap();
    let refused = agents::read(&dir).unwrap_err();
    assert!(
        refused.contains("format.kinds[0] must give a kind and a directory"),
        "{refused}"
    );
    let lacking = "[format]\nkinds = [{ kind = \"principle\", dir = \"principles/\" }]\nheading = \"### {kind} {name}\"\nreference = \"{kind} {name}\"\n";
    fs::write(&file, text.replace(format, lacking)).unwrap();
    let refused = agents::read(&dir).unwrap_err();
    assert!(refused.contains("format.kinds lacks the kind decision"), "{refused}");
    assert!(!refused.contains("lacks the kind principle"), "{refused}");
    let right = "[format]\nkinds = [{ kind = \"decision\", dir = \"decisions/\" }, { kind = \"principle\", dir = \"principles/\" }]\nheading = \"## {kind}: {name}\"\nreference = \"{kind} {name}\"\n";
    fs::write(&file, text.replace(format, right)).unwrap();
    let read = agents::read(&dir).unwrap();
    fs::remove_dir_all(&dir).unwrap();
    let format = read.acts.tree.format;
    assert_eq!(
        format.heading_of("## decision: keep-it  "),
        Some(("decision", "keep-it"))
    );
    assert_eq!(format.heading_of("### decision: keep-it"), None);
    assert_eq!(format.referred("  principle keep-it "), Some(("principle", "keep-it")));
    assert_eq!(
        format.referred("principle keep it"),
        None,
        "a name holds no white space"
    );
    assert_eq!(format.referred("principle "), None, "a name is not empty");
    assert_eq!(format.referred("rule keep-it"), None, "no kind of the format");
}

// The tree's format is the flow's alone. A declaration that gives one is refused, as it is for any key the declaration
// does not have, with where it was read.
#[test]
fn a_declaration_that_gives_a_format_of_the_tree_is_refused() {
    let text = declaration_text();
    let given = "\n[tree_format]\nkinds = [{ kind = \"principle\", dir = \"principles/\" }, { kind = \"decision\", dir = \"decisions/\" }]\nheading = \"### {kind} {name}\"\nreference = \"{kind} {name}\"\n";
    declared(&text).expect("the declaration is read without a format of the tree");
    let refused = declared(&format!("{text}{given}")).expect_err("a format of the tree is refused");
    assert!(refused.starts_with("main:wf-agents.toml: "), "{refused}");
    assert!(refused.contains("tree_format"), "{refused}");
}

// This repository's own declaration is read with the flow's files and has no fault; the rules of the tree are the
// flow's, so it names no file of them.
#[test]
fn the_declaration_of_this_repository_is_read_with_the_files_beside_its_flows() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let text = fs::read_to_string(root.join("wf-agents.toml")).unwrap();
    let read = Declaration::read(&text, "main:wf-agents.toml", &read_beside()).expect("the declaration is read");
    assert!(!read.files.contains_key("tree_rules"));
}

#[test]
fn a_value_no_kind_of_it_has_is_refused_with_the_path_of_its_file() {
    let dir = copy("value");
    let message = dir.join("agents/message/message.toml");
    let text = fs::read_to_string(&message).unwrap();
    fs::write(
        &message,
        text.replace("only = \"takes_main\"", "only = \"now_and_then\""),
    )
    .unwrap();
    let refused = agents::read(&dir).unwrap_err();
    fs::remove_dir_all(&dir).unwrap();
    assert!(refused.contains(&message.display().to_string()), "{refused}");
    assert!(refused.contains("now_and_then"), "{refused}");
}

#[test]
fn the_words_of_a_return_sent_back_lacking_those_of_one_thing_wrong_are_refused_with_the_path_of_their_file() {
    let dir = copy("sent-back");
    let sent_back = dir.join("agents/return/sent_back.toml");
    let text = fs::read_to_string(&sent_back).unwrap();
    let lacking: String = (text.lines())
        .filter(|line| !line.starts_with("not_a_tool"))
        .map(|line| format!("{line}\n"))
        .collect();
    fs::write(&sent_back, lacking).unwrap();
    let refused = agents::read(&dir).unwrap_err();
    fs::remove_dir_all(&dir).unwrap();
    assert!(refused.contains(&sent_back.display().to_string()), "{refused}");
    assert!(refused.contains("not_a_tool"), "{refused}");
}

#[test]
fn a_file_that_is_named_and_not_there_is_refused_with_its_path() {
    let dir = copy("missing");
    let general = dir.join("agents/rules/general.md");
    fs::remove_file(&general).unwrap();
    let refused = agents::read(&dir).unwrap_err();
    fs::remove_dir_all(&dir).unwrap();
    assert!(refused.contains(&general.display().to_string()), "{refused}");
}

#[test]
fn a_file_of_the_project_the_session_names_is_one_its_declaration_has() {
    let dir = copy("project");
    let session = dir.join("agents/session.toml");
    let text = fs::read_to_string(&session).unwrap();
    fs::write(
        &session,
        text.replace("{ project = \"constitution\" }", "{ project = \"charter\" }"),
    )
    .unwrap();
    let read = agents::read(&dir).expect("the files beside the flows do not know the project's files");
    fs::remove_dir_all(&dir).unwrap();
    let refused = Declaration::read(&declaration_text(), "main:wf-agents.toml", &read).unwrap_err();
    assert!(refused.starts_with("main:wf-agents.toml: "), "{refused}");
    assert!(refused.contains("has no file charter"), "{refused}");
    assert!(refused.contains(&session.display().to_string()), "{refused}");
}

// A part of a line's session is a file of the project, the line's rules, words or the return's form: what the guide says
// about a datum is no part of it.
#[test]
fn a_part_of_the_session_that_names_a_datum_is_refused() {
    let dir = copy("datum");
    let session = dir.join("agents/session.toml");
    let text = fs::read_to_string(&session).unwrap();
    fs::write(
        &session,
        text.replace("{ project = \"constitution\" }", "{ datum = \"constitution\" }"),
    )
    .unwrap();
    let refused = agents::read(&dir).unwrap_err();
    fs::remove_dir_all(&dir).unwrap();
    assert!(refused.contains(&session.display().to_string()), "{refused}");
}

#[test]
fn each_field_the_form_and_told_name_is_a_field_of_the_return() {
    for (name, from, to) in [
        ("form", "\"meaning_unchanged\"", "\"answer\""),
        ("listed", "listed = [", "listed = [\"notes\", "),
        ("reads", "reads = [\"protected_changes\"]", "reads = [\"words\"]"),
    ] {
        let dir = copy(name);
        let returns = dir.join("agents/return/return.toml");
        let text = fs::read_to_string(&returns).unwrap();
        assert!(text.contains(from), "{name}");
        fs::write(&returns, text.replace(from, to)).unwrap();
        let refused = agents::read(&dir).unwrap_err();
        fs::remove_dir_all(&dir).unwrap();
        assert!(refused.contains(&returns.display().to_string()), "{name}: {refused}");
    }
}

#[test]
fn a_tool_file_that_lacks_a_text_the_engine_says_or_names_one_it_does_not_is_refused() {
    let dir = copy("texts");
    let query = dir.join("agents/tools/query.toml");
    let text = fs::read_to_string(&query).unwrap();
    fs::write(&query, text.replace("timeout = ", "timeoutt = ")).unwrap();
    let refused = agents::read(&dir).unwrap_err();
    fs::remove_dir_all(&dir).unwrap();
    assert!(refused.contains(&query.display().to_string()), "{refused}");
    assert!(
        refused.contains("lacks: timeout") && refused.contains("does not say: timeoutt"),
        "{refused}"
    );
}

// The title of the commit the engine's merge makes writes the pull request's number as `PR<n>`, never with a `#`, which
// the page links to the item of that number (principle numbers-say-what-they-number). Reference: the file
// `flow/agents/pull_request.toml`, read as the engine reads it.
#[test]
fn the_title_of_a_merge_writes_the_pull_requests_number_as_pr_and_the_number_with_no_hash() {
    let read = read_beside();
    let title = agents::fill(
        &read.pull_request.merged,
        &[("name", "Greet the user"), ("number", "12")],
    );
    assert_eq!(title, "Greet the user (PR12)");
    assert!(!read.pull_request.merged.contains('#'), "{}", read.pull_request.merged);
}

// The words that follow a result in which what a test said was cut are the file of a tool that says what each test said,
// and no other's: one that says it with none, or a tool with none that has them, is refused naming the file. Fails where
// either file is read as it is.
#[test]
fn a_given_that_has_the_words_of_a_cut_test_only_where_the_tool_says_what_each_test_said() {
    let lacks = copy("cut_each_lacks");
    let run_tests = lacks.join("agents/tools/run_tests.toml");
    let text = fs::read_to_string(&run_tests).unwrap();
    let without: String = (text.lines())
        .filter(|line| !line.starts_with("cut_each = "))
        .map(|line| format!("{line}\n"))
        .collect();
    assert_ne!(text, without, "run_tests has cut_each");
    fs::write(&run_tests, without).unwrap();
    let refused = agents::read(&lacks).unwrap_err();
    fs::remove_dir_all(&lacks).unwrap();
    assert!(refused.contains(&run_tests.display().to_string()), "{refused}");
    assert!(refused.contains("[given] lacks cut_each"), "{refused}");

    let has = copy("cut_each_has");
    let fork = has.join("agents/tools/fork.toml");
    let text = fs::read_to_string(&fork).unwrap();
    assert!(!text.contains("cut_each"), "fork has no cut_each");
    fs::write(&fork, format!("{text}cut_each = \"(cut)\"\n")).unwrap();
    let refused = agents::read(&has).unwrap_err();
    fs::remove_dir_all(&has).unwrap();
    assert!(refused.contains(&fork.display().to_string()), "{refused}");
    assert!(refused.contains("[given] has cut_each"), "{refused}");
}

#[test]
fn architect_control_texts_are_required_by_the_tools_that_declare_the_controls() {
    let dir = copy("architect_control_texts");
    let act = dir.join("agents/tools/act.toml");
    let look = dir.join("agents/tools/look.toml");
    let act_text = fs::read_to_string(&act).unwrap();
    let look_text = fs::read_to_string(&look).unwrap();
    let without = |text: &str, keys: &[&str]| {
        text.lines()
            .filter(|line| !keys.iter().any(|key| line.starts_with(&format!("{key} = "))))
            .map(|line| format!("{line}\n"))
            .collect::<String>()
    };
    let act_without_texts = without(
        &act_text,
        &["controls_off", "merge_check_started", "hold_set_by_someone_else"],
    );
    let look_without_text = without(&look_text, &["course_new_session"]);
    fs::write(&look, &look_without_text).unwrap();
    let missing_look = agents::read(&dir);
    fs::write(&act, &act_without_texts).unwrap();
    let missing_act = agents::read(&dir);
    fs::write(
        &act,
        without(&act_without_texts, &["hold_before_merge", "new_session", "line"]),
    )
    .unwrap();
    let earlier = agents::read(&dir);
    fs::remove_dir_all(&dir).unwrap();

    assert!(missing_act.unwrap_err().contains("controls_off"));
    assert!(missing_look.unwrap_err().contains("course_new_session"));
    assert!(earlier.is_ok(), "{:?}", earlier.unwrap_err());
}

#[test]
fn old_architect_tools_read_and_new_message_features_require_their_texts() {
    let dir = copy("architect_message_texts");
    let act = dir.join("agents/tools/act.toml");
    let look = dir.join("agents/tools/look.toml");
    let old_act = fs::read_to_string(&act).unwrap();
    let old_look = fs::read_to_string(&look).unwrap();
    let without = |text: &str, prefixes: &[&str]| {
        text.lines()
            .filter(|line| !prefixes.iter().any(|prefix| line.starts_with(prefix)))
            .collect::<Vec<_>>()
            .join("\n")
    };
    let without_insert = without(&old_act, &["invalid_insert = ", "insert_"]);
    let without_messages = without(
        &old_look,
        &["numbered_", "recipients", "messages_", "view_too_small = "],
    );
    fs::write(&act, &without_insert).unwrap();
    let missing_insert = agents::read(&dir).unwrap_err();
    assert!(missing_insert.contains("invalid_insert"), "{missing_insert}");
    let mut legacy_act: toml::Value = toml::from_str(&without_insert).unwrap();
    legacy_act["request"]["properties"]["acts"]["items"]["properties"]
        .as_table_mut()
        .unwrap()
        .remove("insert");
    fs::write(&act, toml::to_string(&legacy_act).unwrap()).unwrap();
    fs::write(&look, &without_messages).unwrap();
    let missing_look = agents::read(&dir).unwrap_err();
    for key in ["messages_next", "recipients_empty", "numbered_line"] {
        assert!(missing_look.contains(key), "{missing_look}");
    }
    let mut legacy_look: toml::Value = toml::from_str(&without_messages).unwrap();
    let properties = legacy_look["request"]["items"]["properties"].as_table_mut().unwrap();
    for key in [
        "messages",
        "sender",
        "recipient",
        "since",
        "after_item",
        "after_message",
        "numbered",
    ] {
        properties.remove(key);
    }
    properties["part"].as_table_mut().unwrap().remove("enum");
    fs::write(&look, toml::to_string(&legacy_look).unwrap()).unwrap();
    let read = agents::read(&dir);
    fs::remove_dir_all(&dir).unwrap();
    read.expect("archived definitions without these capabilities still read");
}

// No act of the architect names an account: the owner decides which account a work runs under. Fails where the act
// tool declares an `account` property, or lacks the words its refusal says.
#[test]
fn the_act_tool_of_the_real_flow_takes_no_account_and_says_whose_it_is() {
    let read = read_beside();
    let act = &read.tools["act"];
    assert!(!act.act_property("account"), "an act takes `account`");
    assert!(act.act_property("hold_before_merge"));
    assert!(act.act_property("new_session"));
    assert!(act.texts.contains_key("account_is_the_owners"));
    assert!(!act.words.contains("`account`"), "the act tool's words name `account`");
}

#[test]
fn the_files_of_the_real_flow_hold_every_text_the_engine_says_of_each_tool() {
    let read = read_beside();
    for (tool, known) in agents::TOOL_TEXTS {
        let mut held: Vec<&str> = read.tools[*tool].texts.keys().map(String::as_str).collect();
        let mut known = known.to_vec();
        held.sort_unstable();
        known.sort_unstable();
        assert_eq!(held, known, "{tool}");
    }
    assert!(read.tools["query"].given_bytes.is_some());
}

#[test]
fn the_text_of_a_wait_for_a_first_version_names_who_writes_it_and_the_block_as_the_look_tool_fills_them() {
    // `look` fills `by` and `block` into the text of this wait (crates/web/src/look.rs, `Waited::First`); a text that
    // lacks either, or has a place the engine fills no value for, is shown to the agent with the braces in it.
    let real = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../flow");
    let read = agents::read(&real).expect("the real files beside the flows are read");
    let text = &read.tools["look"].texts["waited_first"];
    assert!(text.contains("{by}") && text.contains("{block}"), "{text}");
    let braces = text.matches('{').count();
    assert_eq!(braces, 2, "{text}");
    assert!(text.contains("first version"), "{text}");
}

#[test]
fn a_reason_is_a_sentence_ended_as_one_in_english_or_in_chinese_and_given_a_full_stop_where_it_has_none() {
    assert_eq!(
        agents::sentence("The agent could not start"),
        "The agent could not start."
    );
    assert_eq!(agents::sentence("Which way? "), "Which way?");
    assert_eq!(agents::sentence("It spent $4."), "It spent $4.");
    assert_eq!(agents::sentence("选哪一种？"), "选哪一种？");
    assert_eq!(agents::sentence("先做这个。"), "先做这个。");
    assert_eq!(agents::sentence("快！"), "快！");
    assert_eq!(agents::sentence(""), "");
}

#[test]
fn a_text_has_its_first_letter_made_a_capital_whatever_the_script_and_the_empty_text_has_none() {
    assert_eq!(agents::capital("it is deleted"), "It is deleted");
    assert_eq!(agents::capital("Already one"), "Already one");
    assert_eq!(agents::capital("école"), "École");
    assert_eq!(agents::capital("ßa"), "SSa");
    assert_eq!(agents::capital("选哪一种"), "选哪一种");
    assert_eq!(agents::capital(""), "");
}

#[test]
fn the_context_part_orders_what_a_round_is_given_by_naming_each_list_of_a_cell_once() {
    // The words with the context part given this order, or none, read or refused.
    let read = |name: &str, order: Option<&str>| {
        let dir = copy(name);
        let message = dir.join("agents/message/message.toml");
        let text = fs::read_to_string(&message).unwrap();
        let kept: String = (text.lines())
            .filter(|line| !line.starts_with("order = "))
            .map(|line| format!("{line}\n"))
            .collect();
        let ordered = match order {
            Some(order) => kept.replace(
                "part = \"context\"\n",
                &format!("part = \"context\"\norder = {order}\n"),
            ),
            None => kept,
        };
        fs::write(&message, ordered).unwrap();
        let read = agents::read(&dir);
        fs::remove_dir_all(&dir).unwrap();
        read.map(|_| ())
            .map_err(|refused| (refused, message.display().to_string()))
    };
    let whole = r#"["every_agent", "reads", "watches"]"#;
    assert_eq!(read("order-whole", Some(whole)), Ok(()));
    let other = r#"["watches", "reads", "every_agent"]"#;
    assert_eq!(read("order-other", Some(other)), Ok(()));
    for (name, order, named) in [
        ("order-lacking", Some(r#"["every_agent", "reads"]"#), "watches"),
        (
            "order-twice",
            Some(r#"["every_agent", "reads", "reads", "watches"]"#),
            "reads",
        ),
        ("order-none", None, "every_agent, reads, watches"),
        // The list of what a cell writes that nothing gives it is gone: a cell is given what it writes only where it
        // reads or watches it.
        (
            "order-outputs",
            Some(r#"["every_agent", "reads", "watches", "outputs"]"#),
            "outputs",
        ),
    ] {
        let (refused, file) = read(name, order).unwrap_err();
        assert!(refused.contains(&file), "{name}: {refused}");
        assert!(refused.contains(named), "{name}: {refused}");
    }
}

// A part of the message other than the context that names an `order` is refused, saying which part and that only the
// context has one: it would order what nothing of it lists. A few files read: milliseconds.
#[test]
fn a_part_of_the_message_other_than_the_context_that_names_an_order_is_refused() {
    let dir = copy("order-on-task");
    let message = dir.join("agents/message/message.toml");
    let text = fs::read_to_string(&message).unwrap();
    let ordered = text.replace(
        "part = \"task\"\n",
        "part = \"task\"\norder = [\"every_agent\", \"reads\", \"watches\"]\n",
    );
    assert_ne!(ordered, text, "the words have a task part");
    fs::write(&message, ordered).unwrap();
    let read = agents::read(&dir);
    fs::remove_dir_all(&dir).unwrap();
    let refused = read.map(|_| ()).unwrap_err();
    assert!(refused.contains(&message.display().to_string()), "{refused}");
    assert!(
        refused.contains("the part task has an `order`, which only context has"),
        "{refused}"
    );
}

// A part that tells an item for each block taken or each datum new has the words of each item in `each`; one without it is
// refused, saying which part, where it would tell each item as an empty line. A few files read: milliseconds.
#[test]
fn a_part_that_tells_each_item_and_gives_no_words_for_one_is_refused() {
    for part in ["taken", "new"] {
        let dir = copy(&format!("no-each-{part}"));
        let message = dir.join("agents/message/message.toml");
        let text = fs::read_to_string(&message).unwrap();
        // The line `each = ...` of the part, which follows the line that names it.
        let at = text
            .find(&format!("part = \"{part}\"\n"))
            .expect("the words have the part");
        let each = at + text[at..].find("\neach = ").expect("the part has its `each`") + 1;
        let end = each + text[each..].find('\n').expect("the line ends") + 1;
        fs::write(&message, format!("{}{}", &text[..each], &text[end..])).unwrap();
        let read = agents::read(&dir);
        fs::remove_dir_all(&dir).unwrap();
        let refused = read.map(|_| ()).unwrap_err();
        assert!(
            refused.contains(&format!(
                "the part {part} has no `each`, the words of each item it tells"
            )),
            "{refused}"
        );
    }
}

/// Reads a copy of the files whose part `new` lacks the line of `key`, and gives why they are refused.
fn refused_without_in_new(key: &str) -> String {
    let dir = copy(&format!("no-{key}-new"));
    let message = dir.join("agents/message/message.toml");
    let text = fs::read_to_string(&message).unwrap();
    // The line `key = ...` of the part, which follows the line that names it.
    let at = text.find("part = \"new\"\n").expect("the words have the part");
    let line = at + text[at..].find(&format!("\n{key} = ")).expect("the part has the key") + 1;
    let end = line + text[line..].find('\n').expect("the line ends") + 1;
    fs::write(&message, format!("{}{}", &text[..line], &text[end..])).unwrap();
    let read = agents::read(&dir);
    fs::remove_dir_all(&dir).unwrap();
    read.map(|_| ()).unwrap_err()
}

// The part that tells each datum new says in `group` what a group's line says of the versions of its blocks; one without
// it is refused, saying which part and key, where a group would be told with no block. A few files read: milliseconds.
#[test]
fn the_part_that_tells_each_datum_new_and_gives_no_group_words_is_refused() {
    let refused = refused_without_in_new("group");
    assert!(
        refused.contains("the part new has no `group`, the words that tell the blocks of a group"),
        "{refused}"
    );
}

// The part that tells each datum new says in `member` how a group's line tells one of its blocks; one without it is
// refused, saying which part and key, where the blocks would be told with no name or versions. A few files read:
// milliseconds.
#[test]
fn the_part_that_tells_each_datum_new_and_gives_no_member_words_is_refused() {
    let refused = refused_without_in_new("member");
    assert!(
        refused.contains("the part new has no `member`, the words that tell the blocks of a group"),
        "{refused}"
    );
}

// The part that tells each datum new says in `members_between` what stands between two blocks of a group's line; one
// without it is refused, saying which part and key, where the blocks would be run together. A few files read:
// milliseconds.
#[test]
fn the_part_that_tells_each_datum_new_and_gives_no_words_between_a_groups_blocks_is_refused() {
    let refused = refused_without_in_new("members_between");
    assert!(
        refused.contains("the part new has no `members_between`, the words that tell the blocks of a group"),
        "{refused}"
    );
}

/// The text of `file` under `agents/` in a copy of the files with `key` of `table` taken out, or set to `to`.
fn with_key(dir: &Path, file: &str, table: &[&str], key: &str, to: Option<&str>) -> (PathBuf, String) {
    let path = dir.join("agents").join(file);
    let original = fs::read_to_string(&path).unwrap();
    let mut whole: toml::Table = original.parse().unwrap();
    let mut at = &mut whole;
    for name in table {
        at = at.get_mut(*name).and_then(toml::Value::as_table_mut).unwrap();
    }
    match to {
        Some(text) => assert!(
            at.insert(key.to_string(), text.into()).is_some(),
            "{file}: {key} is there"
        ),
        None => assert!(at.remove(key).is_some(), "{file}: {key} is there"),
    }
    fs::write(&path, toml::to_string(&whole).unwrap()).unwrap();
    (path, original)
}

// A start where the file of the words of the pull request, of the calls the engine ends, or of the program's results
// lacks a text, or holds an empty one, is refused naming the file and the key: the engine would say nothing, or what
// it has no words for, where it speaks. Each key is taken out alone, as the reader of a shape names only the first key
// a file lacks; then every text of a file is emptied at once, which is said in one message that names each of them, the
// emptied keys and no other: a key whose text is not checked for being empty is missing from it.
#[test]
fn a_file_of_the_engines_words_that_lacks_a_text_or_holds_an_empty_one_is_refused_naming_its_file_and_key() {
    let dir = copy("every-word");
    let cases: &[(&str, &[&str], &[&str])] = &[
        (
            "pull_request.toml",
            &[],
            &["about", "body", "cut", "merged", "closed", "landed", "superseded"],
        ),
        ("pull_request.toml", &["withheld"], &["data", "repository", "home"]),
        ("halts.toml", &[], &["withdrawn", "waited", "no_such_tool"]),
        (
            "cost.toml",
            &["program"],
            &[
                "no_stream_result",
                "unreadable_result",
                "no_return",
                "error_kind",
                "error",
                "last_attempt",
                "refused",
                "too_long",
                "lines_too_long",
                "not_a_result",
                "no_reason",
                "unregistered",
                "stopped",
            ],
        ),
        ("cost.toml", &["check"], &["request"]),
        ("cost.toml", &["work"], &["failed"]),
    ];
    assert!(agents::read(&dir).is_ok(), "the copy reads before it is changed");
    for (file, table, keys) in cases {
        for key in *keys {
            let (path, original) = with_key(&dir, file, table, key, None);
            let refused = agents::read(&dir).expect_err(&format!("{file} {key}"));
            fs::write(&path, original).unwrap();
            assert!(refused.contains(&path.display().to_string()), "{file} {key}: {refused}");
            assert!(refused.contains(key), "{file} {key}: {refused}");
        }
    }
    let mut files: Vec<&str> = cases.iter().map(|(file, _, _)| *file).collect();
    files.sort();
    files.dedup();
    for file in files {
        let path = dir.join("agents").join(file);
        let original = fs::read_to_string(&path).unwrap();
        let mut emptied: Vec<String> = Vec::new();
        for (_, table, keys) in cases.iter().filter(|(of, _, _)| *of == file) {
            for key in *keys {
                with_key(&dir, file, table, key, Some(" "));
                emptied.push(table.iter().chain([key]).copied().collect::<Vec<_>>().join("."));
            }
        }
        let refused = agents::read(&dir).expect_err(&format!("{file} with every text emptied"));
        fs::write(&path, original).unwrap();
        let before = format!("{}: ", path.display());
        let said = (refused.strip_prefix(&before))
            .and_then(|rest| rest.strip_suffix(" must not be empty"))
            .unwrap_or_else(|| panic!("{file}: {refused}"));
        let mut named: Vec<&str> = said.split(", ").collect();
        named.sort();
        emptied.sort();
        assert_eq!(named, emptied, "{file}: {refused}");
    }
    fs::remove_dir_all(&dir).unwrap();
}

// A start where the words of the check lack the one for the commit it made to be landed is refused naming the file and
// the key: the check would have no words for what the commit it judged is.
#[test]
fn the_words_of_the_check_lacking_the_one_for_the_commit_to_land_are_refused_naming_their_file_and_key() {
    let dir = copy("landing");
    assert!(agents::read(&dir).is_ok(), "the copy reads before it is changed");
    let (path, _) = with_key(&dir, "acts/check.toml", &[], "landing", None);
    let refused = agents::read(&dir).expect_err("the words lack landing");
    fs::remove_dir_all(&dir).unwrap();
    assert!(refused.contains(&path.display().to_string()), "{refused}");
    assert!(refused.contains("landing"), "{refused}");
}

/// The places of `text` that write a number's letter, `W` or `#`, by hand before a place the engine fills with a
/// number already written (`{work}`, `{item}`, `{items}`, `{last}`), whose lines are not comments.
fn hand_written_numbers(text: &str) -> Vec<String> {
    let mut found = Vec::new();
    for line in text.lines().filter(|line| !line.trim_start().starts_with('#')) {
        for place in agents::NUMBER_PLACES {
            let place = format!("{{{place}}}");
            for (at, _) in line.match_indices(&place) {
                if line[..at].ends_with(['W', '#']) {
                    found.push(line.trim().to_string());
                }
            }
        }
    }
    found
}

/// Every `.toml` file under `dir`, with its text.
fn toml_files(dir: &Path) -> Vec<(PathBuf, String)> {
    let mut files = Vec::new();
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            files.extend(toml_files(&path));
        } else if path.extension().is_some_and(|e| e == "toml") {
            let text = fs::read_to_string(&path).unwrap();
            files.push((path, text));
        }
    }
    files
}

// The engine fills a number written as its kind writes it (`W43`, `#79`), once: a text that writes the letter before
// the place as well would say it twice.
#[test]
fn no_text_of_the_flows_files_writes_a_numbers_letter_before_the_place_the_engine_fills_with_one() {
    for text in ["Work W{work}", "the item #{item}", "the items #{items} and #{last}"] {
        assert!(!hand_written_numbers(text).is_empty(), "the scan misses {text:?}");
    }
    assert!(hand_written_numbers("Work {work}, on the item {item}.\n# W{work} in a comment").is_empty());
    let flow = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../flow");
    let mut read = 0;
    for dir in ["agents", "data"] {
        for (path, text) in toml_files(&flow.join(dir)) {
            read += 1;
            let found = hand_written_numbers(&text);
            assert!(found.is_empty(), "{}: {found:?}", path.display());
        }
    }
    assert!(read > 20, "the scan reads the files: {read}");
}

/// The lines of `text`, not comments, that put `{why}` where nothing before it on the line ends in a colon.
fn causes_without_a_colon(text: &str) -> Vec<String> {
    (text.lines())
        .filter(|line| !line.trim_start().starts_with('#'))
        .filter(|line| line.split("{why}").count() > 1)
        .filter(|line| {
            let before = line.split("{why}").next().unwrap_or_default();
            !before.trim_end().ends_with(':')
        })
        .map(|line| line.trim().to_string())
        .collect()
}

// A cause someone else wrote, `{why}`, is set off after a colon, so that whatever it begins with, a lower case word, a
// path or a quote, the sentence that holds it reads whole. These two files frame the reasons the owner reads on the
// pause and wait cards.
#[test]
fn a_cause_is_set_off_after_a_colon_in_the_words_of_the_pause_and_wait_cards_and_of_the_program() {
    assert!(!causes_without_a_colon("failed = \"The round failed. {why}\"").is_empty());
    assert!(causes_without_a_colon("failed = \"The round failed. The cause: {why}\"").is_empty());
    let flow = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../flow/agents");
    for file in ["waits.toml", "cost.toml"] {
        let text = fs::read_to_string(flow.join(file)).unwrap();
        assert!(text.contains("{why}"), "{file} frames a cause");
        let found = causes_without_a_colon(&text);
        assert!(found.is_empty(), "{file}: {found:?}");
    }
}

/// Every string a TOML value holds, at any depth.
fn strings(value: &toml::Value, out: &mut Vec<String>) {
    match value {
        toml::Value::String(text) => out.push(text.clone()),
        toml::Value::Array(values) => values.iter().for_each(|value| strings(value, out)),
        toml::Value::Table(table) => table.values().for_each(|value| strings(value, out)),
        _ => {}
    }
}

/// The places of `text` where a number's letter, `W` or `#`, stands right before a place the engine fills with a
/// number already written.
fn lettered(text: &str) -> Vec<String> {
    let mut found = Vec::new();
    for place in agents::NUMBER_PLACES {
        let place = format!("{{{place}}}");
        for (at, _) in text.match_indices(&place) {
            if text[..at].ends_with(['W', '#']) {
                found.push(format!("{}{place}", &text[at - 1..at]));
            }
        }
    }
    found
}

// A text of a file is what its TOML says it is, not what its lines look like: a line of a multi-line text that begins
// with `#` is part of the text, and is sent as it is, whatever a reader of the file takes it for. The letter of a
// number is written before a place of the engine's by no text, at any depth of any file. Reference: the TOML
// specification, by which a `#` inside a string is no comment, read by the parser the engine reads the files with.
#[test]
fn no_string_of_the_flows_files_writes_a_numbers_letter_before_the_place_the_engine_fills_with_one_wherever_it_stands()
{
    let hidden: toml::Table = "text = '''\nIn it:\n#{item} is done\n'''\nlast = \"W{work}\"\n"
        .parse()
        .unwrap();
    let hidden = toml::Value::Table(hidden);
    let mut found = Vec::new();
    strings(&hidden, &mut found);
    let found: Vec<String> = found.iter().flat_map(|text| lettered(text)).collect();
    assert_eq!(
        found,
        ["#{item}", "W{work}"],
        "the check finds a line that begins with a hash"
    );
    let flow = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../flow");
    let mut read = 0;
    for dir in ["agents", "data"] {
        for (path, text) in toml_files(&flow.join(dir)) {
            let table: toml::Table = text.parse().unwrap_or_else(|e| panic!("{}: {e}", path.display()));
            let value = toml::Value::Table(table);
            let mut all = Vec::new();
            strings(&value, &mut all);
            read += all.len();
            let found: Vec<String> = all.iter().flat_map(|text| lettered(text)).collect();
            assert!(found.is_empty(), "{}: {found:?}", path.display());
        }
    }
    assert!(read > 100, "the check reads the texts: {read}");
}

// The repository supplies a nonblank opening for programs that send it as a separate message before the question.
// A few files read: milliseconds.
#[test]
fn the_first_message_of_a_fork_in_the_repositorys_flow_is_not_blank() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../flow");
    let read = agents::read(&root).expect("the files beside the repository's flows are read");
    let first = &read.cost.fork.first;
    assert!(!first.trim().is_empty(), "a blank message is sent first");
}

// A time is the seconds its number and its unit make, as arithmetic gives them. A number of days, hours or minutes whose
// seconds do not fit in 64 bits is no time the engine can wait for: it is refused, where it would stop the engine with
// an overflow (a debug build) or wrap to a short time (a release build). A project's declaration is written by agents,
// and one that cannot be used holds its project; it never stops the engine. Reference: u64::MAX is 18446744073709551615,
// and 213503982334602 days, 5124095576030432 hours and 307445734561825861 minutes each make more seconds than that;
// the next lower number of each makes fewer. Milliseconds.
#[test]
fn a_time_whose_seconds_do_not_fit_is_refused_and_one_that_just_fits_is_read() {
    use std::time::Duration;
    assert_eq!(
        agents::span("213503982334601d").unwrap(),
        Duration::from_secs(213_503_982_334_601 * 86_400)
    );
    assert_eq!(
        agents::span("5124095576030431h").unwrap(),
        Duration::from_secs(5_124_095_576_030_431 * 3600)
    );
    assert_eq!(
        agents::span("307445734561825860m").unwrap(),
        Duration::from_secs(307_445_734_561_825_860 * 60)
    );
    for wrong in [
        "213503982334602d",
        "5124095576030432h",
        "307445734561825861m",
        "18446744073709551616s",
    ] {
        assert!(agents::span(wrong).is_err(), "{wrong:?} is no time");
    }
    // Through the declaration: the fast workflow's limit that is none is refused with its key, and one that is a time
    // is read.
    let text = declaration_text();
    let ci = |fast: &str| {
        format!(
            "{text}\n[ci.fast]\nworkflow = \"fast.yml\"\nrunners = [\"github\"]\ntoo_long = \"{fast}\"\n\n[ci.full]\n\
             workflows = [\"ci.yml\"]\nrunners = [\"github\"]\ntoo_long = \"2h\"\n"
        )
    };
    assert!(declared(&ci("2h")).is_ok());
    let refused = declared(&ci("213503982334602d")).unwrap_err();
    assert!(refused.contains("ci.fast.too_long"), "{refused}");
}

// A declaration that names lock commands is refused, as no declaration has them since agents are allowed every shell
// command and a refusal beats an allow; and so is a merge method or branch deletion of the wrong spelling or type, which
// would be taken for another. Reference: the declaration's own table of keys (`Heavy`, `Merging`), and TOML's types.
// Milliseconds.
#[test]
fn a_lock_command_or_a_misspelled_or_mistyped_merge_or_deletion_setting_is_refused_not_taken_for_none() {
    let text = declaration_text();
    let heavy = "commands = [\"cargo\", \"npm\"]";
    let pull = "\n[pull_request]\n";
    for (what, wrong, said) in [
        (
            "lock commands",
            text.replace(heavy, &format!("{heavy}\nlocks = [\"cargo update\"]")),
            "unknown field `locks`",
        ),
        (
            "uses of lock commands refused",
            text.replace(heavy, &format!("{heavy}\nlocks_except = [\"cargo update *\"]")),
            "unknown field `locks_except`",
        ),
        (
            "merge method of another case",
            format!("{text}{pull}merge_method = \"Squash\"\ndelete_branch = false\n"),
            "pull_request.merge_method: one of squash, merge, not \"Squash\"",
        ),
        (
            "merge method empty",
            format!("{text}{pull}merge_method = \"\"\ndelete_branch = false\n"),
            "pull_request.merge_method: one of squash, merge, not \"\"",
        ),
        (
            "deletion a string",
            format!("{text}{pull}merge_method = \"squash\"\ndelete_branch = \"false\"\n"),
            "invalid type",
        ),
        (
            "deletion left out",
            format!("{text}{pull}merge_method = \"squash\"\n"),
            "missing field `delete_branch`",
        ),
        (
            "merge method left out",
            format!("{text}{pull}delete_branch = false\n"),
            "missing field `merge_method`",
        ),
        ("check left out", format!("{text}\n[local]\n"), "missing field `check`"),
    ] {
        let refused = declared(&wrong).expect_err(what);
        assert!(refused.starts_with("main:wf-agents.toml: "), "{what}: {refused}");
        assert!(refused.contains(said), "{what}: {refused}");
    }
}

// The files a flow is kept with are the files the engine's words are read from. The reference is the directory read as
// `read` reads it. Fails where the flow's files leave out a file under `agents/`, or hold one the directory does not.
#[test]
fn the_files_a_flow_is_kept_with_are_the_files_beside_the_flows_read_as_they_are() {
    let source = flow::read(&beside().join("engineer")).unwrap();
    let held = agents::held_of(&source.files());
    assert_eq!(held, agents::read_files(&beside()).unwrap());
    let from_the_flow = agents::from_files(&beside(), &held).unwrap();
    let from_the_directory = agents::read(&beside()).unwrap();
    assert_eq!(format!("{from_the_flow:?}"), format!("{from_the_directory:?}"));
}

// What is read is the text held, not the file on the disk now: a word changed in the held text is the one the engine
// says, the directory unchanged. Fails where `from_files` reads the disk.
#[test]
fn the_words_the_engine_says_are_those_of_the_files_held_not_of_the_disk() {
    let mut held = agents::read_files(&beside()).unwrap();
    let path = "agents/return/sent_back.toml";
    let old = "heading = \"## What you returned was sent back\"";
    let text = held[path].replace(old, "heading = \"## Sent back once\"");
    assert_ne!(text, held[path], "the heading is written as the test expects");
    held.insert(path.to_string(), text);
    let said = agents::from_files(&beside(), &held).unwrap();
    assert_eq!(said.sent_back.heading, "## Sent back once");
    assert_eq!(read_beside().sent_back.heading, "## What you returned was sent back");
}

// A file the reading needs that is not among those held is refused with its path, as one that is not on the disk is.
#[test]
fn a_file_that_is_not_among_those_held_is_refused_with_its_path() {
    let mut held = agents::read_files(&beside()).unwrap();
    held.remove("agents/rules/general.md");
    let refused = agents::from_files(&beside(), &held).unwrap_err();
    let path = beside().join("agents/rules/general.md");
    assert!(refused.contains(&path.display().to_string()), "{refused}");
    let mut none = agents::read_files(&beside()).unwrap();
    none.retain(|path, _| !path.starts_with("agents/tools/"));
    let refused = agents::from_files(&beside(), &none).unwrap_err();
    assert!(refused.contains("agents/tools"), "{refused}");
}

// A tool's file says how many requests of it one return holds, at least one, and the words of one `tell` are bounded
// where the tool `act` takes them, and only there: a file asking none, the file of `act` with no bound of a `tell`,
// and another tool's file with one, are each refused, said with the path of the file. Fails where any of them is read.
#[test]
fn a_tool_s_requests_and_the_bound_of_a_tell_are_refused_where_they_could_not_hold() {
    let wrong = |file: &str, from: &str, to: &str, said: &str| {
        let dir = copy("tool-bounds");
        change(&dir, &format!("agents/tools/{file}"), from, to);
        let refused = agents::read(&dir).unwrap_err();
        let path = dir.join("agents/tools").join(file);
        fs::remove_dir_all(&dir).unwrap();
        assert!(refused.contains(&path.display().to_string()), "{refused}");
        assert!(refused.contains(said), "{refused}");
    };
    wrong("query.toml", "requests = 32", "requests = 0", "requests is 0");
    wrong("act.toml", "tell_bytes = 4096\n", "", "gives no tell_bytes");
    wrong(
        "query.toml",
        "requests = 32",
        "requests = 32\ntell_bytes = 4096",
        "gives tell_bytes",
    );
}

// What the words of `act` say of the bound of a `tell` is the bound its file gives, so that the two cannot drift
// apart. Fails where the words name another bound than the file's.
#[test]
fn the_words_of_act_name_the_bound_of_a_tell_its_file_gives() {
    let read = read_beside();
    let act = &read.tools["act"];
    let most = act.tell_bytes.expect("the file of act bounds a tell");
    assert_eq!(most % 1024, 0, "the bound is a whole number of KB");
    let said = format!("your words to another project's architect, at most {} KB.", most / 1024);
    assert!(act.words.contains(&said), "{}", act.words);
}

// A measurement's declaration may hold `{gate}` in an input, which the engine fills with `yes` where the machine it
// placed the slice on takes the gate and with nothing where it does not; a declaration with none is read as well, and
// says it holds none; a brace that is not a place the engine fills is refused, `{gates}` included.
#[test]
fn an_input_that_holds_the_gate_is_told_yes_where_the_machine_takes_it_and_nothing_where_it_does_not() {
    let text = declaration_text();
    let fast = "\n[ci.fast]\nworkflow = \"fast.yml\"\nrunners = [\"github\"]\ntoo_long = \"2h\"\n";
    let full = "\n[ci.full]\nworkflows = [\"ci.yml\"]\nrunners = [\"github\"]\ntoo_long = \"2h\"\n";
    let measure = r#"
[ci.measure.compare]
about = "the commit's image against where its change began"
workflow = "redis-bench.yml"
runners = ["14900k"]
too_long = "3h"
sides = ["base", "twin", "head"]
reference = "base"
twin = "twin"
resolution = { rps = 0.02 }
inputs = { commit = "{commit}", base = "{base}", call = "{call}", runner = "{runner}", gate = "{gate}", slice = "{first} {rounds} {pieces}" }
artifact = "measurement"
file = "compare.csv"
metrics = { rps = "requests/s" }
"#;
    let read = |text: String| declared(&text).map(|read| read.ci.expect("a project with workflows").measure);
    let given = read(format!("{text}{fast}{full}{measure}")).unwrap();
    let compare = &given["compare"];
    assert!(compare.maps_the_gate());
    let slice = agents::Slice {
        first: 1,
        rounds: 6,
        pieces: Vec::new(),
    };
    let gate_of = |placed: agents::Placed| {
        let inputs = compare.inputs_of("c0ffee", "ba5e", "f00d", placed, &slice, &BTreeMap::new(), no_time);
        inputs
            .unwrap()
            .into_iter()
            .find(|(name, _)| name == "gate")
            .expect("the gate input")
            .1
    };
    assert_eq!(
        gate_of(agents::Placed {
            runner: "14900k",
            gate: true
        }),
        "yes"
    );
    assert_eq!(
        gate_of(agents::Placed {
            runner: "nuc",
            gate: false
        }),
        ""
    );
    // A measurement whose inputs hold no `{gate}` is read as well, and maps none.
    let without = measure.replace(", gate = \"{gate}\"", "");
    let given = read(format!("{text}{fast}{full}{without}")).unwrap();
    assert!(!given["compare"].maps_the_gate());
    // The one place the engine fills is `{gate}`, not a longer name.
    let wrong = measure.replace("\"{gate}\"", "\"{gates}\"");
    let refused = read(format!("{text}{fast}{full}{wrong}")).unwrap_err();
    assert!(
        refused.contains("ci.measure.compare.inputs.gate: a brace outside"),
        "{refused}"
    );
}

// A flow version keeps its words as they were: one kept before the word for an unknown number had this name gives it as
// `looped_unknown`, and has no sentence for a median that is not judged. Fails where such a flow no longer reads.
#[test]
fn the_observed_words_of_a_flow_kept_from_before_are_still_read() {
    let mut observed = raw("waits.toml")
        .get("observed")
        .and_then(toml::Value::as_table)
        .cloned()
        .expect("the words of observations");
    let unknown = observed.remove("unknown_number").expect("the word");
    observed.insert("looped_unknown".to_string(), unknown.clone());
    observed.remove("requests_kind_unjudged").expect("the sentence");
    let words: agents::ObservedWords = toml::Value::Table(observed).try_into().expect("the words read");
    assert_eq!(Some(words.unknown_number.as_str()), unknown.as_str());
    assert_eq!(words.requests_kind_unjudged, "");
}
