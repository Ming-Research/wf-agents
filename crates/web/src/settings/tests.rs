//! The settings as the page shows them and changes them, over a file of their own in a directory of its own, read by
//! a reading that stands in for the engine's: it refuses a project whose table writes no slots, a key it does not know
//! and a program it does not know ([`PROGRAMS`]), and gives each program's context limit and a budget where the file
//! leaves them out.
//! The engine runs with the settings the file gives as it starts, but where a test says it runs with others.

use std::process::Command;

use super::*;

const FILE: &str = r#"# The settings.

[owner]
# The language the owner reads.
language = "Chinese" # as the owner asked

[agents]
env = [
  "HTTPS_PROXY",
]
subagents = { most = 3 }

[agents.levels.1]
desc = "Easy work"

[agents.levels.2]
desc = "Ordinary work"

[agents.programs.claude]
command = "claude"

[agents.programs.claude.models]
1 = "claude-haiku-5-5"
2 = "claude-sonnet-5-5"

[agents.programs.other]
command = "other"

[agents.programs.other.models]
1 = "small"
2 = "large"

[agents.programs.other.compact_at]
1 = 200000
2 = 200000

[agents.programs.other.prices.small]
input = 1.0
cached = 0.1
output = 4.0

[items]
default_level = "1"
root_level = "2"
title_max = 40
children_warn = 10
children_max = 15

[projects.trial]
repo = "/path/to/trial"
main = "main"
slots = 2

[projects.other]
repo = "/path/to/other"
main = "main"
slots = 1
"#;

/// The settings the engine runs with, as JSON, with the slots of `trial` as these.
fn running_with(install: &Install, trial: u64) {
    let mut running = (*install.running.get()).clone();
    running["projects"]["trial"]["slots"] = serde_json::json!(trial);
    install.running.set(running);
}

/// The keys the stand-in reading knows of a project's table.
const PROJECT_KEYS: [&str; 4] = ["repo", "main", "slots", "github"];

/// The keys the stand-in reading knows, by table.
const KNOWN: [(&str, &[&str]); 3] = [
    ("owner", &["language"]),
    (
        "agents",
        &[
            "programs",
            "env",
            "subagents",
            "levels",
            "highest_level",
            "efforts",
            "let_on_allowance_usd",
        ],
    ),
    (
        "items",
        &[
            "default_level",
            "root_level",
            "highest_level",
            "title_max",
            "children_warn",
            "children_max",
        ],
    ),
];

/// The agents' programs the stand-in reading knows, as the engine's binary registers its own.
const PROGRAMS: [&str; 3] = ["claude", "other", "third"];

/// The stand-in for the engine's reading of the settings.
fn read(text: &str) -> Result<JsonValue, String> {
    let table: toml::Table = toml::from_str(text).map_err(|e| e.to_string())?;
    let mut json = serde_json::to_value(&table).map_err(|e| e.to_string())?;
    for (name, keys) in json.as_object().unwrap().clone() {
        if name == "projects" {
            // Each project's table, by the project's name: its keys known, and its slots written, 0 or more.
            for (project, table) in keys.as_object().unwrap() {
                for key in table.as_object().unwrap().keys() {
                    if !PROJECT_KEYS.contains(&key.as_str()) {
                        return Err(format!("projects.{project}.{key}: no such key"));
                    }
                }
                if table["slots"].as_u64().is_none() {
                    return Err(format!("projects.{project}.slots: missing"));
                }
            }
            continue;
        }
        let known = KNOWN
            .iter()
            .find(|(table, _)| *table == name)
            .ok_or(format!("{name}: no such table"))?;
        for key in keys.as_object().unwrap().keys() {
            if !known.1.contains(&key.as_str()) {
                return Err(format!("{name}.{key}: no such key"));
            }
        }
    }
    let first_level = (json["agents"]["levels"].as_object())
        .and_then(|levels| levels.keys().next().cloned())
        .unwrap_or_default();
    let programs = json["agents"]["programs"]
        .as_object_mut()
        .ok_or("agents.programs: no table")?;
    for (name, program) in programs.iter_mut() {
        if !PROGRAMS.contains(&name.as_str()) {
            return Err(format!("agents.programs.{name}: there is no agents' program named so"));
        }
        let program = program
            .as_object_mut()
            .ok_or(format!("agents.programs.{name}: no table"))?;
        // The engine gives each level a model: a table with none refuses the first level's.
        if !program.contains_key("models") {
            return Err(format!(
                "agents.programs.{name}.models: level {first_level:?} has no model"
            ));
        }
        program
            .entry("compact_at")
            .or_insert(serde_json::json!({ "1": 500000, "2": 500000 }));
    }
    json["agents"]["work_budget_usd"] = serde_json::json!(5.0);
    // A key the file leaves out is read as what the engine takes for it.
    json["agents"]
        .as_object_mut()
        .unwrap()
        .entry("let_on_allowance_usd")
        .or_insert(serde_json::json!(20.0));
    // The engine's settings hold the highest levels left out as none, which its serialization writes as null.
    for table in ["agents", "items"] {
        if let Some(keys) = json.get_mut(table).and_then(JsonValue::as_object_mut) {
            keys.entry("highest_level").or_insert(JsonValue::Null);
        }
    }
    Ok(json)
}

/// The settings in a directory of their own, the engine having started on them as they are written.
fn install(dir: &Path, text: &str) -> Install {
    let file = dir.join("install.toml");
    std::fs::write(&file, text).unwrap();
    Install {
        file,
        read: Box::new(read),
        running: Swap::new(read(text).unwrap()),
        declarations: Box::new(BTreeMap::new),
        git: Box::new(run_git),
        programs: vec![
            registered("claude", false, (100_000, 1_000_000), false),
            registered("other", true, (50_000, 1_000_000), false),
            registered("third", true, (50_000, 500_000), true),
        ],
        raised: vec![
            RaisedLine {
                line: "plan_reviewer".to_string(),
                above: 1,
            },
            RaisedLine {
                line: "study".to_string(),
                above: 1,
            },
        ],
        flows: Vec::new(),
        keys: keys(),
        start: Box::new(|_, _| StartReading::default()),
        apply: Box::new(|_| Box::pin(async { Ok(()) })),
    }
}

/// What the engine knows of the keys the page changed before the page changed every key: each key of the table of the
/// engine's own is tried in the engine's crates, and these tests are of what the page makes of any such table.
fn keys() -> Vec<KeyFacts> {
    let facts = |path: &str, change: Change, default: Fallback| KeyFacts {
        path: path.split('.').map(String::from).collect(),
        change,
        default,
        least: None,
        at_most: None,
        listed: Vec::new(),
    };
    vec![
        facts("owner.language", Change::Name, Fallback::Required),
        facts("agents.highest_level", Change::Level, Fallback::Unset),
        facts("items.highest_level", Change::Level, Fallback::Unset),
        listing(
            facts("agents.programs._.command", Change::Name, Fallback::Required),
            &[Some(Listed::Programs)],
        ),
        listing(
            facts("agents.programs._.models._", Change::Name, Fallback::Required),
            &[Some(Listed::Programs), Some(Listed::Levels)],
        ),
        listing(
            facts("agents.programs._.compact_at._", Change::Count, Fallback::Required),
            &[Some(Listed::Programs), Some(Listed::Levels)],
        ),
        listing(
            facts("agents.programs._.prices._.input", Change::Price, Fallback::Required),
            &[Some(Listed::Programs), None],
        ),
        listing(
            facts("agents.programs._.prices._.cached", Change::Price, Fallback::Required),
            &[Some(Listed::Programs), None],
        ),
        listing(
            facts("agents.programs._.prices._.output", Change::Price, Fallback::Required),
            &[Some(Listed::Programs), None],
        ),
        facts("projects._.slots", Change::Count, Fallback::Required),
    ]
}

/// A key of the engine's table whose `_`s are listed over these names besides those the file gives.
fn listing(facts: KeyFacts, listed: &[Option<Listed>]) -> KeyFacts {
    KeyFacts {
        listed: listed.to_vec(),
        ..facts
    }
}

/// A program as the page is given it: its name, whether it reports no cost, the range of the context it compacts at, and
/// whether it has logins.
type Facts<'a> = (&'a str, bool, (u64, u64), bool);

/// What the stand-in binary says of a program it registers.
fn registered(name: &str, priced: bool, compact_range: (u64, u64), logins: bool) -> Registered {
    Registered {
        name: name.to_string(),
        priced,
        compact_range,
        logins,
        cache_minutes: (name == "claude").then_some(60),
    }
}

/// How the tests run git for the page: as the engine does for its own, with the repository's hooks and signing off, the
/// user the tests' repository is given being its own.
fn run_git(dir: &Path, args: &[&str]) -> std::io::Result<std::process::Output> {
    Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(["-c", "core.hooksPath=/dev/null", "-c", "commit.gpgSign=false"])
        .args(args)
        .env("GIT_TERMINAL_PROMPT", "0")
        .stdin(std::process::Stdio::null())
        .output()
}

fn git_in(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args([
            "-c",
            "user.name=t",
            "-c",
            "user.email=t@t",
            "-c",
            "commit.gpgSign=false",
        ])
        .args(args)
        .env("GIT_AUTHOR_NAME", "t")
        .env("GIT_AUTHOR_EMAIL", "t@t")
        .env("GIT_COMMITTER_NAME", "t")
        .env("GIT_COMMITTER_EMAIL", "t@t")
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).into_owned()
}

fn table<'a>(page: &'a SettingsPage, name: &str) -> &'a SettingsTable {
    page.tables
        .iter()
        .find(|t| t.name == name)
        .unwrap_or_else(|| panic!("no table {name}: {}", test_support::short(&page)))
}

fn key<'a>(page: &'a SettingsPage, name: &str, key: &str) -> &'a SettingsKey {
    (table(page, name).keys.iter())
        .find(|k| k.key == key)
        .unwrap_or_else(|| panic!("no key {name}.{key}: {}", test_support::short(&page)))
}

/// The key of the project's own table of the file, `[projects.<project>]`, as the page shows it with the project.
fn project_key<'a>(page: &'a SettingsPage, project: &str, key: &str) -> &'a SettingsKey {
    let name = format!("projects.{project}");
    (page.projects.iter())
        .find(|p| p.name == project)
        .and_then(|p| p.tables.iter().find(|t| t.name == name))
        .and_then(|t| t.keys.iter().find(|k| k.key == key))
        .unwrap_or_else(|| panic!("no key {name}.{key}: {}", test_support::short(&page)))
}

/// [`super::changed`], judged with nothing under way in the engine.
fn changed(install: &Install, change: &SettingsChange) -> Result<(Saved, String), Refused> {
    super::changed(install, change, &Judging::default())
}

fn set(base: &str, sets: &[(&str, JsonValue)]) -> SettingsChange {
    SettingsChange {
        base: base.to_string(),
        set: (sets.iter())
            .map(|(key, value)| SetKey {
                key: key.to_string(),
                value: value.clone(),
            })
            .collect(),
    }
}

fn refusal(result: Result<(Saved, String), Refused>) -> (StatusCode, String) {
    match result {
        Ok(saved) => panic!("it was saved: {saved:?}"),
        Err(Refused(status, why)) => (status, why),
    }
}

#[test]
fn the_file_is_shown_as_it_writes_the_settings_in_its_order() {
    let dir = tempfile::tempdir().unwrap();
    let install = install(dir.path(), FILE);
    let page = shown(&install).map_err(|r| r.1).unwrap();
    let names: Vec<&str> = page.tables.iter().map(|t| t.name.as_str()).collect();
    assert_eq!(
        names,
        [
            "owner",
            "agents",
            "agents.levels.1",
            "agents.levels.2",
            "agents.programs.claude",
            "agents.programs.claude.models",
            "agents.programs.other",
            "agents.programs.other.models",
            "agents.programs.other.compact_at",
            "agents.programs.other.prices.small",
            "items",
            "agents.programs.claude.compact_at",
            "agents.programs.third",
            "agents.programs.third.models",
            "agents.programs.third.compact_at",
        ],
        "the file's tables in its order, then those it leaves out, a registered program's among them"
    );
    let language = key(&page, "owner", "language");
    assert_eq!(
        language.written.as_deref(),
        Some("\"Chinese\""),
        "no comment round the value"
    );
    assert_eq!(language.running, None, "the engine runs with the value written");
    assert_eq!(language.change, Some(Change::Name));
    assert_eq!(
        key(&page, "agents", "env").written.as_deref(),
        Some("[\n  \"HTTPS_PROXY\",\n]"),
        "a value as the file writes it, over lines"
    );
    assert_eq!(
        key(&page, "agents", "subagents.most").written.as_deref(),
        Some("3"),
        "a table written inline gives each of its keys a row"
    );
    assert_eq!(
        key(&page, "agents.programs.claude", "command").change,
        Some(Change::Name),
        "the command that starts a program is changed on the page"
    );
    assert!(
        (page.tables.iter().find(|t| t.name == "agents"))
            .is_some_and(|agents| agents.keys.iter().all(|k| k.key != "program")),
        "no key of the file names the program the rounds run with"
    );
    assert_eq!(
        key(&page, "agents.programs.claude.models", "2").change,
        Some(Change::Name)
    );
    let budget = key(&page, "agents", "work_budget_usd");
    assert_eq!(
        (budget.written.as_deref(), budget.running.as_deref()),
        (None, Some("5.0"))
    );
    let limit = key(&page, "agents.programs.claude.compact_at", "2");
    assert_eq!(
        (limit.written.as_deref(), limit.running.as_deref()),
        (None, Some("500000"))
    );
    assert_eq!(limit.change, Some(Change::Count), "each level's is changed on the page");
    assert_eq!(
        key(&page, "agents.programs.other.compact_at", "1").change,
        Some(Change::Count)
    );
    assert_eq!(
        key(&page, "agents.programs.other.prices.small", "cached").change,
        Some(Change::Price)
    );
    assert_eq!(page.levels, ["1", "2"]);
    let programs: Vec<Facts> = (page.programs.iter())
        .map(|p| (p.name.as_str(), p.priced, p.compact_range, p.logins))
        .collect();
    assert_eq!(
        programs,
        [
            ("claude", false, (100_000, 1_000_000), false),
            ("other", true, (50_000, 1_000_000), false),
            ("third", true, (50_000, 500_000), true),
        ],
        "every program the engine knows, what it takes"
    );
    assert_eq!(
        page.programs.iter().map(|p| p.cache_minutes).collect::<Vec<_>>(),
        [Some(60), None, None],
        "how long a program keeps a session in its cache, none for one that keeps none"
    );
    assert_eq!(page.unreadable, None);
    assert_eq!(page.git, None, "the directory is no work tree of git");
}

#[test]
fn a_change_is_written_with_the_files_comments_and_layout_kept() {
    let dir = tempfile::tempdir().unwrap();
    let install = install(dir.path(), FILE);
    let base = shown(&install).map_err(|r| r.1).unwrap().base;
    let (saved, _) = changed(
        &install,
        &set(
            &base,
            &[
                ("owner.language", serde_json::json!("English")),
                ("projects.trial.slots", serde_json::json!(3)),
                ("agents.programs.claude.models.2", serde_json::json!("claude-opus-5-5")),
                ("items.highest_level", serde_json::json!("2")),
                ("agents.programs.claude.compact_at.1", serde_json::json!(400000)),
            ],
        ),
    )
    .map_err(|r| r.1)
    .unwrap();
    assert_eq!(
        saved.said,
        "owner.language = \"English\" instead of \"Chinese\"; projects.trial.slots = 3 instead of 2; \
         agents.programs.claude.models.2 = \"claude-opus-5-5\" instead of \"claude-sonnet-5-5\"; \
         items.highest_level = \"2\"; agents.programs.claude.compact_at.1 = 400000"
    );
    assert!(!saved.committed, "no git keeps it");
    let text = std::fs::read_to_string(&install.file).unwrap();
    assert!(
        text.contains("# The language the owner reads.\nlanguage = \"English\" # as the owner asked\n"),
        "{text}"
    );
    assert!(text.contains("slots = 3\n"), "{text}");
    assert!(text.contains("\n2 = \"claude-opus-5-5\"\n"), "{text}");
    assert!(
        text.contains(
            "[items]\ndefault_level = \"1\"\nroot_level = \"2\"\ntitle_max = 40\nchildren_warn = 10\nchildren_max = 15\n\
             highest_level = \"2\"\n"
        ),
        "{text}"
    );
    assert!(
        text.contains("[agents.programs.claude.compact_at]\n1 = 400000\n"),
        "{text}"
    );
    // What the engine runs with is shown beside what the file now gives, until the settings are put in force.
    let page = shown(&install).map_err(|r| r.1).unwrap();
    assert_eq!(project_key(&page, "trial", "slots").running.as_deref(), Some("2"));
    assert_eq!(key(&page, "owner", "language").running.as_deref(), Some("\"Chinese\""));
    assert_eq!(
        key(&page, "agents.programs.claude.compact_at", "1").running.as_deref(),
        Some("500000")
    );
}

// A level of a program that reports no cost is changed to a model the file gives no prices of together with its three
// prices, in one change, which writes them in a table of their own; a price below nothing is refused, and the file is
// left as it was. Fails where a model and its prices cannot be written in one change, as the engine would then refuse
// the file written between them.
#[test]
fn a_level_is_changed_to_a_model_with_no_prices_together_with_its_prices() {
    let dir = tempfile::tempdir().unwrap();
    let install = install(dir.path(), FILE);
    let base = shown(&install).map_err(|r| r.1).unwrap().base;
    let priced = |input: JsonValue| {
        set(
            &base,
            &[
                ("agents.programs.other.models.2", serde_json::json!("huge")),
                ("agents.programs.other.prices.huge.input", input),
                ("agents.programs.other.prices.huge.cached", serde_json::json!(0.25)),
                ("agents.programs.other.prices.huge.output", serde_json::json!(15)),
            ],
        )
    };
    let (status, why) = refusal(changed(&install, &priced(serde_json::json!(-2.5))));
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(
        why,
        "agents.programs.other.prices.huge.input is a number of dollars a million tokens, none below nothing"
    );
    assert_eq!(std::fs::read_to_string(&install.file).unwrap(), FILE, "nothing written");
    let (saved, _) = changed(&install, &priced(serde_json::json!(2.5)))
        .map_err(|r| r.1)
        .unwrap();
    assert_eq!(
        saved.said,
        "agents.programs.other.models.2 = \"huge\" instead of \"large\"; agents.programs.other.prices.huge.input = \
         2.5; agents.programs.other.prices.huge.cached = 0.25; agents.programs.other.prices.huge.output = 15.0"
    );
    let text = std::fs::read_to_string(&install.file).unwrap();
    assert!(
        text.contains("[agents.programs.other.prices.huge]\ninput = 2.5\ncached = 0.25\noutput = 15.0\n"),
        "{text}"
    );
}

// A program the engine knows and the file gives no table of is given its tables in one change: its command, the model and
// the context of each level and the prices of each model are written as the tables the engine reads, and the file is
// read as settings with each value as asked; a model whose name holds a dot, as the names of Codex's models do, is a
// quoted key of the prices' table. Fails where the change is refused for a program the file has no table of, where a key
// is written outside its table, where a name with a dot is split into tables, or where what is written is not what was
// asked.
#[test]
fn a_program_the_file_gives_no_table_of_is_written_with_its_tables_in_one_change() {
    let dir = tempfile::tempdir().unwrap();
    let install = install(dir.path(), FILE);
    let page = shown(&install).map_err(|r| r.1).unwrap();
    let change = set(
        &page.base,
        &[
            ("agents.programs.third.command", serde_json::json!("third")),
            ("agents.programs.third.models.1", serde_json::json!("big-1.5")),
            ("agents.programs.third.models.2", serde_json::json!("big-2")),
            ("agents.programs.third.compact_at.1", serde_json::json!(100000)),
            ("agents.programs.third.compact_at.2", serde_json::json!(200000)),
            ("agents.programs.third.prices.\"big-1.5\".input", serde_json::json!(1.5)),
            (
                "agents.programs.third.prices.\"big-1.5\".cached",
                serde_json::json!(0.15),
            ),
            ("agents.programs.third.prices.\"big-1.5\".output", serde_json::json!(6)),
        ],
    );
    let (saved, _) = changed(&install, &change).map_err(|r| r.1).unwrap();
    let text = std::fs::read_to_string(&install.file).unwrap();
    assert!(
        text.starts_with("# The settings.\n\n[owner]\n# The language the owner reads.\n"),
        "{text}"
    );
    for table in [
        "[agents.programs.third]\ncommand = \"third\"\n",
        "[agents.programs.third.models]\n1 = \"big-1.5\"\n2 = \"big-2\"\n",
        "[agents.programs.third.compact_at]\n1 = 100000\n2 = 200000\n",
        "[agents.programs.third.prices.\"big-1.5\"]\ninput = 1.5\ncached = 0.15\noutput = 6.0\n",
    ] {
        assert!(text.contains(table), "{table:?} is not in\n{text}");
    }
    assert!(
        saved
            .said
            .contains("agents.programs.third.prices.\"big-1.5\".input = 1.5"),
        "{}",
        saved.said
    );
    let page = shown(&install).map_err(|r| r.1).unwrap();
    assert_eq!(page.unreadable, None);
    assert_eq!(
        key(&page, "agents.programs.third.prices.\"big-1.5\"", "input")
            .written
            .as_deref(),
        Some("1.5"),
        "the table of a model with a dot in its name is named with the name quoted"
    );
}

// A program the engine's binary registers and the file gives no table of is listed with the keys of its table, each as a
// key the file leaves out that the page changes: its command, and the model and the context of each level the file
// names; its prices are the model's and come with a model. A program the file has a table of, whose table lacks a level
// the file names, is listed with that level's model and context. A table the file has is listed no more than once, and
// a key it writes is shown as it writes it. Fails where a registered program with no table gets no row, where a row
// is listed twice, where a level the file names is left out for a program whose table lacks it, or where the written
// keys change.
#[test]
fn a_registered_program_the_file_gives_no_table_of_and_a_level_its_table_lacks_are_listed_to_be_given() {
    let dir = tempfile::tempdir().unwrap();
    let plain = install(dir.path(), FILE);
    let page = shown(&plain).map_err(|r| r.1).unwrap();
    let row = |table: &str, name: &str| {
        let key = key(&page, table, name);
        (key.written.clone(), key.running.clone(), key.change)
    };
    assert!(
        table(&page, "agents.programs.third").left_out,
        "the file leaves the table out"
    );
    assert_eq!(
        row("agents.programs.third", "command"),
        (None, None, Some(Change::Name))
    );
    for level in ["1", "2"] {
        assert_eq!(
            row("agents.programs.third.models", level),
            (None, None, Some(Change::Name))
        );
        assert_eq!(
            row("agents.programs.third.compact_at", level),
            (None, None, Some(Change::Count))
        );
    }
    assert_eq!(
        key(&page, "agents.programs.third", "command").default,
        None,
        "a command is required: the engine refuses the file without it"
    );
    assert!(
        page.tables
            .iter()
            .all(|t| !t.name.starts_with("agents.programs.third.prices")),
        "the prices are of a model, which the file does not name yet"
    );
    assert_eq!(
        row("agents.programs.claude", "command").0.as_deref(),
        Some("\"claude\""),
        "a table the file has is shown as it writes it"
    );
    let rows: usize = (page
        .tables
        .iter()
        .filter(|t| t.name.starts_with("agents.programs.claude")))
    .map(|t| t.keys.len())
    .sum();
    assert_eq!(
        rows,
        1 + 2 + 2,
        "the command, two models and two contexts of claude, each once"
    );

    // A level the file names that a program's table lacks a model and a context of.
    let text = FILE.replace(
        "[agents.levels.2]\ndesc = \"Ordinary work\"\n",
        "[agents.levels.2]\ndesc = \"Ordinary work\"\n\n[agents.levels.3]\ndesc = \"Hard work\"\n",
    );
    let more = install(dir.path(), &text);
    let page = shown(&more).map_err(|r| r.1).unwrap();
    for program in ["claude", "other", "third"] {
        let models = format!("agents.programs.{program}.models");
        let given = |level: &str| {
            (table(&page, &models).keys.iter())
                .find(|k| k.key == level)
                .map(|k| k.written.clone())
        };
        assert_eq!(
            given("3"),
            Some(None),
            "level 3 is listed for {program}, to be given: no value written"
        );
        let contexts = format!("agents.programs.{program}.compact_at");
        assert!(
            table(&page, &contexts)
                .keys
                .iter()
                .any(|k| k.key == "3" && k.written.is_none()),
            "level 3's context is listed for {program}"
        );
    }
}

// What the page lists for a program with no table is what it may save: the command, the models and the contexts given in
// one change are written as the program's tables, and the file then reads as settings. A change that gives the command
// alone is refused with the engine's words and the file is left as it was. Fails where the listed keys are not
// accepted, where the file written is not what was asked, or where a change that the engine would refuse is written.
#[test]
fn the_keys_listed_for_a_program_with_no_table_are_saved_together_and_a_table_with_no_models_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let install = install(dir.path(), FILE);
    let page = shown(&install).map_err(|r| r.1).unwrap();
    for (table_name, name) in [
        ("agents.programs.third", "command"),
        ("agents.programs.third.models", "1"),
        ("agents.programs.third.models", "2"),
        ("agents.programs.third.compact_at", "1"),
        ("agents.programs.third.compact_at", "2"),
    ] {
        let listed = key(&page, table_name, name);
        assert_eq!(
            (listed.written.as_deref(), listed.change.is_some()),
            (None, true),
            "{table_name}.{name} is listed to be given"
        );
    }
    let refused = changed(
        &install,
        &set(
            &page.base,
            &[("agents.programs.third.command", serde_json::json!("third"))],
        ),
    );
    let (status, why) = refusal(refused);
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{why}");
    assert!(
        why.contains("agents.programs.third.models: level \"1\" has no model"),
        "{why}"
    );
    assert_eq!(
        std::fs::read_to_string(&install.file).unwrap(),
        FILE,
        "the file is as it was"
    );
    let (saved, _) = changed(
        &install,
        &set(
            &page.base,
            &[
                ("agents.programs.third.command", serde_json::json!("third")),
                ("agents.programs.third.models.1", serde_json::json!("big-1")),
                ("agents.programs.third.models.2", serde_json::json!("big-2")),
                ("agents.programs.third.compact_at.1", serde_json::json!(100000)),
                ("agents.programs.third.compact_at.2", serde_json::json!(200000)),
            ],
        ),
    )
    .map_err(|r| r.1)
    .unwrap();
    assert!(saved.said.contains("agents.programs.third.command"), "{}", saved.said);
    let page = shown(&install).map_err(|r| r.1).unwrap();
    assert_eq!(page.unreadable, None);
    assert_eq!(
        key(&page, "agents.programs.third", "command").written.as_deref(),
        Some("\"third\"")
    );
    assert!(
        !table(&page, "agents.programs.third").left_out,
        "the table is the file's once it is written"
    );
}

// The highest level one round may run at is listed as the highest level an item may be at is, though the file leaves it
// out, and changed on the page: written into the file under [agents], with the engine's own value beside it until it
// starts again.
#[test]
fn the_highest_level_one_round_may_run_at_is_changed_on_the_page_though_the_file_leaves_it_out() {
    let dir = tempfile::tempdir().unwrap();
    let install = install(dir.path(), FILE);
    let page = shown(&install).map_err(|r| r.1).unwrap();
    let left_out = key(&page, "agents", "highest_level");
    assert_eq!(
        (
            left_out.written.as_deref(),
            left_out.running.as_deref(),
            &left_out.change
        ),
        (None, None, &Some(Change::Level)),
        "left out, and the engine runs with none"
    );
    assert_eq!(key(&page, "items", "highest_level").change, Some(Change::Level));
    let (saved, _) = changed(
        &install,
        &set(&page.base, &[("agents.highest_level", serde_json::json!("2"))]),
    )
    .map_err(|r| r.1)
    .unwrap();
    assert_eq!(saved.said, "agents.highest_level = \"2\"");
    let text = std::fs::read_to_string(&install.file).unwrap();
    assert!(text.contains("highest_level = \"2\"\n"), "{text}");
    let page = shown(&install).map_err(|r| r.1).unwrap();
    let row = key(&page, "agents", "highest_level");
    assert_eq!(
        (row.written.as_deref(), row.running.as_deref()),
        (Some("\"2\""), Some("none")),
        "until the settings are put in force it runs with none"
    );
}

// A change that sets a key to what the file already gives changes nothing, and gives back the text the file holds. The page
// shows beside the file's slots of a project those the engine runs with, whatever it started with. Fails where a change to
// what the file gives is written, or the engine's slots are not shown beside the file's.
#[test]
fn a_change_to_what_the_file_gives_changes_nothing_and_the_page_shows_what_the_engine_runs_with() {
    let dir = tempfile::tempdir().unwrap();
    let install = install(dir.path(), FILE);
    let base = shown(&install).map_err(|r| r.1).unwrap().base;
    let (saved, text) = changed(&install, &set(&base, &[("projects.trial.slots", serde_json::json!(2))]))
        .map_err(|r| r.1)
        .unwrap();
    assert_eq!(saved.said, "nothing changed");
    assert_eq!(text, FILE, "the file is as it was");
    running_with(&install, 5);
    let page = shown(&install).map_err(|r| r.1).unwrap();
    let row = project_key(&page, "trial", "slots");
    assert_eq!((row.written.as_deref(), row.running.as_deref()), (Some("2"), Some("5")));
}

// Reference: the design `the-architect-in-the-flow`, "The settings": the Settings view gives each project's number of
// slots beside the project. Each project's slots are a key of its own table, shown with the project and changed on the
// page, with the number the engine runs with beside them where it runs with another; a change of one project's slots is
// written in that project's table alone. Fails where the slots are shown or changed for every project at once.
#[test]
fn each_projects_slots_are_shown_beside_the_project_and_a_change_is_written_in_that_projects_table_alone() {
    let dir = tempfile::tempdir().unwrap();
    let install = install(dir.path(), FILE);
    let mut running = (*install.running.get()).clone();
    running["projects"]["other"]["slots"] = serde_json::json!(3);
    install.running.set(running);
    let page = shown(&install).map_err(|r| r.1).unwrap();
    assert_eq!(
        page.projects.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(),
        ["trial", "other"]
    );
    assert!(
        page.tables.iter().all(|t| !t.name.starts_with("projects")),
        "a project's tables are shown with the project"
    );
    for (project, written, running) in [("trial", "2", None), ("other", "1", Some("3"))] {
        let row = project_key(&page, project, "slots");
        assert_eq!(
            (row.written.as_deref(), row.running.as_deref(), &row.change),
            (Some(written), running, &Some(Change::Count)),
            "{project}"
        );
    }
    assert_eq!(
        project_key(&page, "other", "repo").change,
        None,
        "only the file changes it"
    );
    let (saved, _) = changed(
        &install,
        &set(&page.base, &[("projects.other.slots", serde_json::json!(4))]),
    )
    .map_err(|r| r.1)
    .unwrap();
    assert_eq!(saved.said, "projects.other.slots = 4 instead of 1");
    let text = std::fs::read_to_string(&install.file).unwrap();
    assert!(
        text.contains("[projects.trial]\nrepo = \"/path/to/trial\"\nmain = \"main\"\nslots = 2\n"),
        "{text}"
    );
    assert!(
        text.contains("[projects.other]\nrepo = \"/path/to/other\"\nmain = \"main\"\nslots = 4\n"),
        "{text}"
    );
}

#[test]
fn a_change_the_page_may_not_make_is_refused_and_nothing_is_written() {
    let dir = tempfile::tempdir().unwrap();
    let install = install(dir.path(), FILE);
    let base = shown(&install).map_err(|r| r.1).unwrap().base;
    for (sets, why) in [
        (
            vec![("agents.programs.claude.warm_minutes", serde_json::json!(30))],
            "agents.programs.claude.warm_minutes is changed only in the file",
        ),
        (
            vec![("agents.program", serde_json::json!("codex"))],
            "agents.program is changed only in the file",
        ),
        // What the engine refuses, its own reading refuses, in its words.
        (
            vec![("agents.programs.third.command", serde_json::json!("third"))],
            "the settings would not read: agents.programs.third.models: level \"1\" has no model",
        ),
        (
            vec![("projects.trial.slots", serde_json::json!(-1))],
            "projects.trial.slots is a whole number",
        ),
        (
            vec![("projects.trial.slots", serde_json::json!("3"))],
            "projects.trial.slots is a whole number",
        ),
        (
            vec![("projects.trial.repo", serde_json::json!("/elsewhere"))],
            "projects.trial.repo is changed only in the file",
        ),
        (
            vec![("owner.language", serde_json::json!("Eng\nlish"))],
            "owner.language is a name on one line",
        ),
        (
            vec![("items.highest_level", serde_json::json!("3"))],
            "items.highest_level is one of the levels: 1, 2",
        ),
        (
            vec![("agents.highest_level", serde_json::json!("3"))],
            "agents.highest_level is one of the levels: 1, 2",
        ),
    ] {
        let (status, said) = refusal(changed(&install, &set(&base, &sets)));
        assert_eq!((status, said.as_str()), (StatusCode::UNPROCESSABLE_ENTITY, why));
    }
    assert_eq!(std::fs::read_to_string(&install.file).unwrap(), FILE);
}

#[test]
fn a_change_against_a_file_changed_since_or_one_that_would_not_read_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let install = install(dir.path(), FILE);
    let base = shown(&install).map_err(|r| r.1).unwrap().base;
    let edited = FILE.replace("slots = 2", "slots = 4");
    std::fs::write(&install.file, &edited).unwrap();
    let (status, said) = refusal(changed(
        &install,
        &set(&base, &[("projects.trial.slots", serde_json::json!(3))]),
    ));
    assert_eq!(status, StatusCode::CONFLICT);
    assert!(said.contains("changed since the page read it"), "{said}");
    let wrong = FILE.replace("[items]", "[items]\nunknown = 1");
    std::fs::write(&install.file, &wrong).unwrap();
    let page = shown(&install).map_err(|r| r.1).unwrap();
    assert_eq!(page.unreadable.as_deref(), Some("items.unknown: no such key"));
    let (status, said) = refusal(changed(
        &install,
        &set(&page.base, &[("projects.trial.slots", serde_json::json!(3))]),
    ));
    assert_eq!(
        (status, said.as_str()),
        (
            StatusCode::UNPROCESSABLE_ENTITY,
            "the settings would not read: items.unknown: no such key"
        )
    );
    assert_eq!(std::fs::read_to_string(&install.file).unwrap(), wrong);
}

#[test]
fn where_git_keeps_the_file_a_change_is_committed_and_none_goes_onto_changes_not_committed() {
    let dir = tempfile::tempdir().unwrap();
    let install = install(dir.path(), FILE);
    git_in(dir.path(), &["init", "-q"]);
    git_in(dir.path(), &["config", "user.name", "t"]);
    git_in(dir.path(), &["config", "user.email", "t@t"]);
    git_in(dir.path(), &["add", "install.toml"]);
    git_in(dir.path(), &["commit", "-q", "-m", "The settings"]);
    let page = shown(&install).map_err(|r| r.1).unwrap();
    assert_eq!(page.git, Some(Kept { committed: true }));
    let (saved, _) = changed(
        &install,
        &set(&page.base, &[("projects.trial.slots", serde_json::json!(3))]),
    )
    .map_err(|r| r.1)
    .unwrap();
    assert!(saved.committed);
    assert_eq!(
        git_in(dir.path(), &["log", "-1", "--format=%s"]).trim(),
        "The owner changed the settings on the page: projects.trial.slots = 3 instead of 2"
    );
    assert_eq!(git_in(dir.path(), &["status", "--porcelain"]).trim(), "");
    std::fs::write(
        &install.file,
        FILE.replace("command = \"claude\"", "command = \"claude2\""),
    )
    .unwrap();
    let page = shown(&install).map_err(|r| r.1).unwrap();
    assert_eq!(page.git, Some(Kept { committed: false }));
    let (status, said) = refusal(changed(
        &install,
        &set(&page.base, &[("projects.trial.slots", serde_json::json!(4))]),
    ));
    assert_eq!(status, StatusCode::CONFLICT);
    assert!(said.contains("has changes not committed"), "{said}");
}

#[test]
fn a_key_is_split_and_written_as_toml_writes_it() {
    assert_eq!(
        path_of("agents.levels.\"a b\".model"),
        ["agents", "levels", "a b", "model"]
    );
    assert_eq!(path_of(""), Vec::<String>::new());
    assert_eq!(key_text("a b"), "\"a b\"");
    assert_eq!(key_text("model_2"), "model_2");
    assert_eq!(
        toml_text(&serde_json::json!({ "most": 3, "names": ["a", "b"], "none": null })).as_deref(),
        Some("{ most = 3, names = [\"a\", \"b\"] }")
    );
}

// A change that could not be committed says the file is as it was only where it was put back: a file or an index that
// could not be is said, and the message does not claim what is not known. Fails where the message always says it.
#[test]
fn a_change_that_could_not_be_committed_says_the_file_is_as_it_was_only_where_it_was_put_back() {
    let put_back = not_committed("git commit: no identity", &[]);
    assert_eq!(
        put_back,
        "the change could not be committed, and the file is as it was: git commit: no identity"
    );
    let failed = not_committed(
        "git commit: no identity",
        &["the file: install.toml: permission denied".to_string()],
    );
    assert!(!failed.contains("is as it was:"), "{failed}");
    assert!(failed.contains("may not be as it was"), "{failed}");
    assert!(failed.contains("the file: install.toml: permission denied"), "{failed}");
}

// A key the page sends is a dotted key whose parts are quoted as a JSON string quotes them, which is a TOML basic string,
// so that a model name with a dot, a space or a quote is one part. The reference is the TOML parser (TOML 1.0, quoted
// keys): the parts it reads from the key are the parts `path_of` gives. Fails where a name the parser reads as one part
// is split, cut, or given with its escapes still in it.
#[test]
fn a_key_with_a_quoted_part_is_split_into_the_parts_the_toml_parser_reads() {
    let names = [
        "big-1.5",
        "gpt-6.2 mini",
        "it's",
        "a#b",
        "a=b",
        "[x]",
        "é",
        "a\"b",
        "a\\b",
        "a\tb",
    ];
    let mut wrong = Vec::new();
    for name in names {
        let quoted = serde_json::to_string(name).unwrap();
        let written = format!("agents.programs.third.prices.{quoted}.input");
        let table: toml::Table = toml::from_str(&format!("{written} = 1")).expect("the parser reads the key");
        let mut parts = Vec::new();
        let mut at = &toml::Value::Table(table);
        while let Some(only) = at.as_table().and_then(|t| t.iter().next()) {
            parts.push(only.0.clone());
            at = only.1;
        }
        assert_eq!(parts.len(), 6, "the parser reads six parts of {written}");
        if path_of(&written) != parts {
            wrong.push(format!("{written}: parser {parts:?}, path_of {:?}", path_of(&written)));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

// A model whose name holds a space, an apostrophe, a hash sign, an equals sign and a bracket is saved with its prices as
// a table of that name, and the file read as TOML gives its prices under that name. The reference is the TOML parser
// reading the file. Fails where the name is cut at a character, or the prices land in a table of another name.
#[test]
fn a_model_named_with_characters_toml_quotes_is_saved_with_its_prices_under_that_name() {
    let dir = tempfile::tempdir().unwrap();
    let install = install(dir.path(), FILE);
    let page = shown(&install).map_err(|r| r.1).unwrap();
    let model = "big 1.5's #1 [x]=y";
    let quoted = serde_json::to_string(model).unwrap();
    let price = |name: &str| format!("agents.programs.third.prices.{quoted}.{name}");
    let change = set(
        &page.base,
        &[
            ("agents.programs.third.command", serde_json::json!("third")),
            ("agents.programs.third.models.1", serde_json::json!(model)),
            ("agents.programs.third.models.2", serde_json::json!(model)),
            ("agents.programs.third.compact_at.1", serde_json::json!(100000)),
            ("agents.programs.third.compact_at.2", serde_json::json!(200000)),
            (price("input").as_str(), serde_json::json!(1.5)),
            (price("cached").as_str(), serde_json::json!(0.15)),
            (price("output").as_str(), serde_json::json!(6)),
        ],
    );
    changed(&install, &change).map_err(|r| r.1).unwrap();
    let text = std::fs::read_to_string(&install.file).unwrap();
    let file: toml::Table = toml::from_str(&text).expect("the file is TOML");
    let third = &file["agents"]["programs"]["third"];
    assert_eq!(third["models"]["1"].as_str(), Some(model), "{text}");
    let prices = third["prices"].as_table().expect("the prices are a table");
    assert_eq!(prices.keys().collect::<Vec<_>>(), [model], "{text}");
    assert_eq!(prices[model]["input"].as_float(), Some(1.5), "{text}");
    assert_eq!(prices[model]["output"].as_float(), Some(6.0), "{text}");
}

// A model whose name holds a double quote or a backslash is either saved under that name or refused with the file left
// as it was; the page never writes its prices under another name. The reference is the TOML parser reading the file
// after the save. Fails where the file is written with the prices under a name the model is not.
#[test]
fn a_model_named_with_a_quote_or_a_backslash_is_saved_under_that_name_or_refused_and_nothing_is_written() {
    for model in ["a\"b", "a\\b"] {
        let dir = tempfile::tempdir().unwrap();
        let install = install(dir.path(), FILE);
        let before = std::fs::read_to_string(&install.file).unwrap();
        let page = shown(&install).map_err(|r| r.1).unwrap();
        let quoted = serde_json::to_string(model).unwrap();
        let price = |name: &str| format!("agents.programs.third.prices.{quoted}.{name}");
        let change = set(
            &page.base,
            &[
                ("agents.programs.third.command", serde_json::json!("third")),
                ("agents.programs.third.models.1", serde_json::json!(model)),
                ("agents.programs.third.models.2", serde_json::json!(model)),
                ("agents.programs.third.compact_at.1", serde_json::json!(100000)),
                ("agents.programs.third.compact_at.2", serde_json::json!(200000)),
                (price("input").as_str(), serde_json::json!(1.5)),
                (price("cached").as_str(), serde_json::json!(0.15)),
                (price("output").as_str(), serde_json::json!(6)),
            ],
        );
        let after = || std::fs::read_to_string(&install.file).unwrap();
        match changed(&install, &change) {
            Err(_) => assert_eq!(after(), before, "a refused change writes nothing ({model:?})"),
            Ok(_) => {
                let file: toml::Table = toml::from_str(&after()).expect("the file is TOML");
                let prices = file["agents"]["programs"]["third"]["prices"].as_table().unwrap();
                assert_eq!(prices.keys().collect::<Vec<_>>(), [model], "{}", after());
            }
        }
    }
}

/// More keys of the engine's table than the tests above are told of, so that those keep the tables they list: a key a
/// file leaves out, a key of a table the file leaves out as a whole, a list, and the keys of a new project.
fn more_keys() -> Vec<KeyFacts> {
    let facts = |path: &str, change: Change, default: Fallback| KeyFacts {
        path: path.split('.').map(String::from).collect(),
        change,
        default,
        least: None,
        at_most: None,
        listed: Vec::new(),
    };
    let value = |text: &str| Fallback::Value {
        value: text.to_string(),
    };
    vec![
        KeyFacts {
            at_most: Some("items.children_max".to_string()),
            ..facts("items.children_warn", Change::Count, Fallback::Required)
        },
        facts("agents.let_on_allowance_usd", Change::Dollars, value("20.0")),
        facts("agents.env", Change::Names, value("[]")),
        facts("backup.repository", Change::Name, Fallback::Required),
        KeyFacts {
            least: Some(1),
            ..facts("backup.keep", Change::Count, value("7"))
        },
        facts("projects._.repo", Change::Name, Fallback::Required),
        facts("projects._.main", Change::Name, Fallback::Required),
        facts("projects._.github.repository", Change::Name, Fallback::Required),
    ]
}

/// The settings in a directory of their own, told of the keys of `more_keys` as well.
fn install_with_more(dir: &Path, text: &str) -> Install {
    let mut install = install(dir, text);
    install.keys.extend(more_keys());
    install
}

// The levels the page is given are in the order the engine keeps its levels in, whatever order the file writes them in, and
// the lines whose rounds run above their item's level are the engine's, each by its name. Fails where the levels come in
// the file's order (`10` and `2` the wrong way round) or the lines are not given.
#[test]
fn the_levels_come_in_the_engines_order_and_with_the_lines_that_run_above_their_item() {
    let dir = tempfile::tempdir().unwrap();
    let text = FILE
        .replace(
            "[agents.levels.1]\ndesc = \"Easy work\"\n\n[agents.levels.2]\ndesc = \"Ordinary work\"\n",
            "[agents.levels.10]\ndesc = \"Hard work\"\n\n[agents.levels.2]\ndesc = \"Ordinary work\"\n\n[agents.levels.1]\ndesc = \"Easy work\"\n",
        );
    assert_ne!(text, FILE, "the file's levels are written out of order");
    let install = install(dir.path(), &text);
    let page = shown(&install).map_err(|r| r.1).unwrap();
    assert_eq!(page.levels, ["1", "2", "10"]);
    let raised: Vec<(&str, u32)> = page.raised_lines.iter().map(|l| (l.line.as_str(), l.above)).collect();
    assert_eq!(raised, [("plan_reviewer", 1), ("study", 1)]);
}

/// The settings with two flows the engine runs, `alpha` with two agents' cells and `beta` with one, and the efforts of their
/// cells among the keys the page changes.
fn install_with_flows(dir: &Path, text: &str) -> Install {
    let cell = |id: &str, effort: &str| AgentCell {
        id: id.to_string(),
        title: format!("The cell {id}"),
        effort: Some(effort.to_string()),
    };
    let flow = |name: &str, cells: Vec<AgentCell>| FlowCells {
        name: name.to_string(),
        cells,
    };
    let efforts = KeyFacts {
        path: "agents.efforts._._._".split('.').map(String::from).collect(),
        change: Change::Effort,
        default: Fallback::Unset,
        least: None,
        at_most: None,
        listed: vec![Some(Listed::Flows), Some(Listed::Cells), Some(Listed::Levels)],
    };
    Install {
        flows: vec![
            flow("alpha", vec![cell("A1", "high"), cell("A2", "xhigh")]),
            flow("beta", vec![cell("B1", "high")]),
        ],
        keys: keys().into_iter().chain([efforts]).collect(),
        ..install(dir, text)
    }
}

// The effort of each agents' cell of each flow is listed at each level the file names, with the flows, their cells and the
// efforts there are, though the file sets none. Fails where a cell is listed under a flow it is not of, or a level or a
// flow is left out.
#[test]
fn the_effort_of_each_cell_of_each_flow_is_listed_at_each_level() {
    let dir = tempfile::tempdir().unwrap();
    let install = install_with_flows(dir.path(), FILE);
    let page = shown(&install).map_err(|r| r.1).unwrap();
    let listed: Vec<String> = (page.tables.iter())
        .filter(|table| table.name.starts_with("agents.efforts"))
        .flat_map(|table| table.keys.iter().map(move |key| format!("{}.{}", table.name, key.key)))
        .collect();
    let expected = ["alpha.A1", "alpha.A2", "beta.B1"]
        .iter()
        .flat_map(|cell| ["1", "2"].map(|level| format!("agents.efforts.{cell}.{level}")));
    assert_eq!(listed, expected.collect::<Vec<_>>());
    let one = key(&page, "agents.efforts.alpha.A2", "2");
    assert_eq!((&one.written, &one.running), (&None, &None));
    assert_eq!(
        (one.change, &one.default),
        (Some(Change::Effort), &Some(Fallback::Unset))
    );
    assert_eq!(page.flows, install.flows);
    assert_eq!(page.efforts, ["low", "medium", "high", "xhigh", "max"]);
}

// An effort set is written in a table of its flow and cell, one left out again takes that table with it, and a word that
// is no effort is refused with nothing written. Fails where any of them is not so.
#[test]
fn the_effort_of_a_cell_at_a_level_is_written_and_left_out_again() {
    let dir = tempfile::tempdir().unwrap();
    let install = install_with_flows(dir.path(), FILE);
    let base = || shown(&install).map_err(|r| r.1).unwrap().base;
    let at = "agents.efforts.alpha.A2.2";
    let (saved, text) = changed(&install, &set(&base(), &[(at, serde_json::json!("high"))]))
        .map_err(|r| r.1)
        .unwrap();
    assert!(saved.said.contains(at), "{}", saved.said);
    assert!(text.contains("[agents.efforts.alpha.A2]\n2 = \"high\"\n"), "{text}");
    let (status, why) = refusal(changed(&install, &set(&base(), &[(at, serde_json::json!("higher"))])));
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(
        why.contains("one of the efforts: low, medium, high, xhigh, max"),
        "{why}"
    );
    assert_eq!(
        std::fs::read_to_string(&install.file).unwrap(),
        text,
        "nothing was written"
    );
    changed(&install, &set(&base(), &[(at, JsonValue::Null)]))
        .map_err(|r| r.1)
        .unwrap();
    assert_eq!(std::fs::read_to_string(&install.file).unwrap(), FILE);
}

// Every key of the engine's table is listed, each with what the engine takes for it where the file leaves it out: a key
// the file leaves out under a table it writes, and a key of a table the file leaves out whole, which the page lists so
// that the owner may give it. A key the engine refuses the file without has no default. Fails where a key is listed
// without its default or only where the file writes its table.
#[test]
fn each_key_of_the_engines_table_is_listed_with_its_default_even_where_the_file_has_no_table() {
    let dir = tempfile::tempdir().unwrap();
    let install = install_with_more(dir.path(), FILE);
    let page = shown(&install).map_err(|r| r.1).unwrap();
    let allowance = key(&page, "agents", "let_on_allowance_usd");
    assert_eq!(
        (allowance.written.as_deref(), allowance.running.as_deref()),
        (None, Some("20.0")),
        "the engine runs with what it takes for a key left out"
    );
    assert_eq!(
        (&allowance.default, &allowance.change),
        (
            &Some(Fallback::Value {
                value: "20.0".to_string()
            }),
            &Some(Change::Dollars)
        )
    );
    assert_eq!(key(&page, "agents", "work_budget_usd").default, None, "not told of it");
    let repository = key(&page, "backup", "repository");
    assert_eq!(
        (&repository.written, &repository.default, &repository.change),
        (&None, &None, &Some(Change::Name)),
        "the engine refuses a file that leaves it out"
    );
    assert!(table(&page, "backup").left_out, "the file has no table of it");
    assert_eq!(
        key(&page, "backup", "keep").default,
        Some(Fallback::Value { value: "7".to_string() })
    );
    assert_eq!(
        (
            key(&page, "backup", "keep").least,
            &key(&page, "backup", "keep").at_most
        ),
        (Some(1), &None),
        "the least the engine takes of a count is on its row"
    );
    assert_eq!(
        (
            key(&page, "items", "children_warn").least,
            &key(&page, "items", "children_warn").at_most
        ),
        (None, &Some("items.children_max".to_string())),
        "the key a count may not pass is on its row"
    );
    let trial = page.projects.iter().find(|p| p.name == "trial").unwrap();
    let github = trial.tables.iter().find(|t| t.name == "projects.trial.github").unwrap();
    assert_eq!(
        github.keys.iter().map(|k| k.key.as_str()).collect::<Vec<_>>(),
        ["repository"],
        "the project's table of the repository on GitHub, which the file leaves out"
    );
    assert!(github.left_out);
}

// A key the page lists may be left out of the file again by a null: it is taken out, with the table that held only it,
// and the engine takes what it takes for a key left out; a key the engine refuses the file without is refused. Fails
// where null is written as a value, a table with no key is left in the file, or a key the engine needs is taken out.
#[test]
fn a_null_takes_a_key_out_of_the_file_and_a_key_the_engine_needs_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let install = install_with_more(dir.path(), FILE);
    let base = shown(&install).map_err(|r| r.1).unwrap().base;
    changed(
        &install,
        &set(&base, &[("agents.let_on_allowance_usd", serde_json::json!(3.5))]),
    )
    .map_err(|r| r.1)
    .unwrap();
    let base = shown(&install).map_err(|r| r.1).unwrap().base;
    let (saved, _) = changed(
        &install,
        &set(&base, &[("agents.let_on_allowance_usd", JsonValue::Null)]),
    )
    .map_err(|r| r.1)
    .unwrap();
    assert_eq!(saved.said, "agents.let_on_allowance_usd left out instead of 3.5");
    assert_eq!(std::fs::read_to_string(&install.file).unwrap(), FILE);
    let base = shown(&install).map_err(|r| r.1).unwrap().base;
    let (status, why) = refusal(changed(&install, &set(&base, &[("owner.language", JsonValue::Null)])));
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(why.contains("owner.language cannot be left out"), "{why}");
    assert_eq!(
        std::fs::read_to_string(&install.file).unwrap(),
        FILE,
        "nothing was written"
    );
}

// A table of the file that holds one key is left with none where that key is taken out, and so is written no more:
// the tables outward from the key go with it as far as they hold nothing. Fails where an empty header stays.
#[test]
fn the_tables_that_hold_nothing_once_a_key_is_taken_out_go_with_it() {
    let mut doc: DocumentMut = "[a]\nx = 1\n\n[a.b]\ny = 2\n\n[c.d]\nz = 3\n".parse().unwrap();
    unset(&mut doc, &["c".to_string(), "d".to_string(), "z".to_string()]);
    assert_eq!(doc.to_string(), "[a]\nx = 1\n\n[a.b]\ny = 2\n");
    unset(&mut doc, &["a".to_string(), "b".to_string(), "y".to_string()]);
    assert_eq!(doc.to_string(), "[a]\nx = 1\n");
    unset(&mut doc, &["a".to_string(), "x".to_string()]);
    assert_eq!(doc.to_string(), "", "the table that held nothing is gone");
}

// A project is added by a change of the keys of its tables, its project's table and its table of the repository on
// GitHub together; the engine does not run it until the settings are put in force, so the page shows the keys as written
// and not run. Fails where the new project is refused, or its keys read as run.
#[test]
fn a_project_added_in_one_change_is_written_with_its_github_table_and_shown_as_not_run_before_it_is_put_in_force() {
    let dir = tempfile::tempdir().unwrap();
    let install = install_with_more(dir.path(), FILE);
    let base = shown(&install).map_err(|r| r.1).unwrap().base;
    let (saved, _) = changed(
        &install,
        &set(
            &base,
            &[
                ("projects.fresh.repo", serde_json::json!("/path/to/fresh")),
                ("projects.fresh.main", serde_json::json!("main")),
                ("projects.fresh.slots", serde_json::json!(3)),
                ("projects.fresh.github.repository", serde_json::json!("owner/fresh")),
            ],
        ),
    )
    .map_err(|r| r.1)
    .unwrap();
    assert!(
        saved
            .said
            .contains("projects.fresh.github.repository = \"owner/fresh\""),
        "{}",
        saved.said
    );
    let text = std::fs::read_to_string(&install.file).unwrap();
    assert!(
        text.contains("[projects.fresh.github]\nrepository = \"owner/fresh\"\n"),
        "{text}"
    );
    let page = shown(&install).map_err(|r| r.1).unwrap();
    let fresh = page
        .projects
        .iter()
        .find(|p| p.name == "fresh")
        .expect("the new project is listed");
    let slots = fresh
        .tables
        .iter()
        .find(|t| t.name == "projects.fresh")
        .and_then(|t| t.keys.iter().find(|k| k.key == "slots"))
        .unwrap();
    assert_eq!(
        (slots.written.as_deref(), slots.running.as_deref()),
        (Some("3"), Some("none")),
        "not run by the engine until the settings are put in force"
    );
}

// The page says, of each project whose file gives a checkout and a main branch, whether the checkout is a git checkout
// that has the branch, and git's words where it is not: a checkout with the branch, one without it, a directory that is
// no repository, one that is not there, one inside a checkout, the git directory of one, and a project whose file gives
// no checkout are each told apart. Fails where one of them is taken for another, or a project with no checkout is asked
// about.
#[test]
fn a_projects_checkout_is_told_found_only_where_git_finds_its_main_branch() {
    let dir = tempfile::tempdir().unwrap();
    let repo = |name: &str| dir.path().join(name);
    let (with, without, plain) = (repo("with"), repo("without"), repo("plain"));
    for place in [&with, &without, &plain] {
        std::fs::create_dir(place).unwrap();
    }
    for place in [&with, &without] {
        git_in(place, &["init", "-q", "-b", "trunk"]);
        git_in(place, &["commit", "-q", "--allow-empty", "-m", "first"]);
    }
    // A directory inside a checkout and the git directory of one find the branch too, and are no checkout.
    let (inside, gitdir) = (with.join("crates"), with.join(".git"));
    std::fs::create_dir(&inside).unwrap();
    let file = format!(
        "{FILE}\n[projects.kept]\nrepo = {with:?}\nmain = \"trunk\"\nslots = 1\n\n\
         [projects.wrong]\nrepo = {without:?}\nmain = \"main\"\nslots = 1\n\n\
         [projects.plain]\nrepo = {plain:?}\nmain = \"trunk\"\nslots = 1\n\n\
         [projects.inside]\nrepo = {inside:?}\nmain = \"trunk\"\nslots = 1\n\n\
         [projects.gitdir]\nrepo = {gitdir:?}\nmain = \"trunk\"\nslots = 1\n\n\
         [projects.gone]\nrepo = {gone:?}\nmain = \"trunk\"\nslots = 1\n",
        gone = repo("gone"),
    );
    let install = install_with_more(dir.path(), &file);
    let mut page = shown(&install).map_err(|r| r.1).unwrap();
    assert!(
        page.projects.iter().all(|p| p.checkout.is_none()),
        "the page's own read starts no git: {:?}",
        page.projects
    );
    checked(&install, &mut page.projects);
    let of = |name: &str| {
        (page.projects.iter())
            .find(|p| p.name == name)
            .unwrap_or_else(|| panic!("no project {name}"))
            .checkout
            .clone()
    };
    assert_eq!(of("kept"), Some(Checkout { found: true, why: None }));
    let why = |name: &str| of(name).and_then(|checkout| checkout.why).unwrap_or_default();
    assert!(
        why("inside").contains("inside a git checkout, not its root"),
        "{}",
        why("inside")
    );
    assert!(why("gitdir").contains("no work tree"), "{}", why("gitdir"));
    // Git ends a branch it does not find with code 1 and no words, which the page says as the branch missing; the
    // sentence of a git that was run with the same arguments never says it, so the words are the page's own.
    assert_eq!(why("wrong"), format!("{} has no branch main", without.display()));
    // A directory that is no repository, and one that is not there, are told in git's own words.
    assert!(why("plain").contains("not a git repository"), "{}", why("plain"));
    assert!(why("gone").contains("cannot change to"), "{}", why("gone"));
    for name in ["wrong", "plain", "gone", "inside", "gitdir"] {
        let checkout = of(name).unwrap_or_else(|| panic!("{name} has a checkout and a main branch in the file"));
        assert!(!checkout.found, "{name}: {checkout:?}");
        assert!(
            checkout.why.as_deref().is_some_and(|why| !why.trim().is_empty()),
            "{name}: git's words are given: {checkout:?}"
        );
    }
}

// A git that cannot be started, and one that a signal ended, have no exit code and are not a missing branch: the page
// says the first by what the system said and the second as a git that was ended, each with the command, and does not
// find the checkout. Fails where either is taken for a missing branch, or for an answer git never gave.
#[test]
fn a_git_that_cannot_start_or_was_ended_by_a_signal_is_said_as_that_and_not_as_a_missing_branch() {
    use std::os::unix::process::ExitStatusExt;
    let dir = tempfile::tempdir().unwrap();
    let file = format!(
        "{FILE}\n[projects.kept]\nrepo = {repo:?}\nmain = \"trunk\"\nslots = 1\n",
        repo = dir.path()
    );
    let mut install = install_with_more(dir.path(), &file);
    let says = |install: &Install| {
        let mut page = shown(install).map_err(|r| r.1).unwrap();
        checked(install, &mut page.projects);
        let found = page
            .projects
            .iter()
            .find(|p| p.name == "kept")
            .unwrap()
            .checkout
            .clone()
            .unwrap();
        assert!(!found.found, "{found:?}");
        found.why.unwrap()
    };
    install.git = Box::new(|_, _| Err(std::io::Error::new(std::io::ErrorKind::NotFound, "no such program")));
    let why = says(&install);
    assert!(why.starts_with("git cannot be run: no such program"), "{why}");
    install.git = Box::new(|_, _| {
        Ok(std::process::Output {
            status: std::process::ExitStatus::from_raw(9),
            stdout: Vec::new(),
            stderr: Vec::new(),
        })
    });
    let why = says(&install);
    assert!(
        why.starts_with("git rev-parse ") && why.ends_with("was ended by a signal"),
        "{why}"
    );
    // The same with code 1 and words is git's own, and is said as it is.
    install.git = Box::new(|_, _| {
        Ok(std::process::Output {
            status: std::process::ExitStatus::from_raw(1 << 8),
            stdout: Vec::new(),
            stderr: b"fatal: odd\n".to_vec(),
        })
    });
    assert!(says(&install).ends_with(": fatal: odd"));
}

// The page asks git once for each project's checkout and reads its end, a missing branch included, from that one answer:
// it starts no second git to tell a missing branch from a directory that is no repository. Fails where git is started
// more than once for a project, or for one that has no checkout and main branch in the file.
#[test]
fn git_is_started_once_for_each_checkout_whatever_it_answers() {
    use std::os::unix::process::ExitStatusExt;
    use std::sync::atomic::{AtomicUsize, Ordering};
    let dir = tempfile::tempdir().unwrap();
    let file = format!(
        "{FILE}\n{}",
        ["one", "two", "three"]
            .map(|name| format!(
                "[projects.{name}]\nrepo = {repo:?}\nmain = \"trunk\"\nslots = 1\n\n",
                repo = dir.path()
            ))
            .concat()
    );
    let mut install = install_with_more(dir.path(), &file);
    let calls = std::sync::Arc::new(AtomicUsize::new(0));
    let counted = calls.clone();
    install.git = Box::new(move |_, _| {
        counted.fetch_add(1, Ordering::SeqCst);
        Ok(std::process::Output {
            status: std::process::ExitStatus::from_raw(1 << 8),
            stdout: Vec::new(),
            stderr: Vec::new(),
        })
    });
    let mut page = shown(&install).map_err(|r| r.1).unwrap();
    // The page's own read asks git of the settings file; the checkouts are asked of by `checked` alone.
    let before = calls.load(Ordering::SeqCst);
    checked(&install, &mut page.projects);
    let asked = page.projects.iter().filter(|p| p.checkout.is_some()).count();
    assert!(
        asked >= 3,
        "the three projects of the file with a checkout are asked: {asked}"
    );
    assert_eq!(
        calls.load(Ordering::SeqCst) - before,
        asked,
        "one start of git for each checkout"
    );
}

// Git answers for a directory that has the branch with three lines: whether it is in a work tree, where in it, and the
// branch's commit. An answer with a line missing or another word in its first is none git gives, and is no checkout found,
// said with the answer; the three lines of a root are found. Fails where a missing line is read as an empty one, so that
// the directory is found, or another word is read as no work tree.
#[test]
fn an_answer_of_git_that_is_not_the_lines_it_gives_of_a_branch_is_no_checkout_found() {
    for said in ["", "true", "true\n", "maybe\n\nabc\n", "false"] {
        let checkout = super::rooted("/repo", said);
        assert!(!checkout.found, "{said:?}: {checkout:?}");
        let why = checkout.why.expect("a reason is given");
        assert!(why.contains("what it does not say of a branch"), "{said:?}: {why}");
        assert!(why.contains(&format!("{said:?}")), "{said:?} is said: {why}");
    }
    assert!(super::rooted("/repo", "true\n\nabc\n").found);
    assert!(!super::rooted("/repo", "true\ncrates/\nabc\n").found);
    assert!(!super::rooted("/repo", "false\n\nabc\n").found);
}

// A list of names is written as a TOML array of strings, and a value that is no list of names on one line each is
// refused with nothing written. Fails where an item that is no text, or holds a line end, is written.
#[test]
fn a_list_of_names_is_written_and_what_is_no_list_of_names_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let install = install_with_more(dir.path(), FILE);
    let base = shown(&install).map_err(|r| r.1).unwrap().base;
    let (saved, _) = changed(
        &install,
        &set(
            &base,
            &[("agents.env", serde_json::json!(["HTTPS_PROXY", "RUSTUP_HOME"]))],
        ),
    )
    .map_err(|r| r.1)
    .unwrap();
    assert!(
        saved
            .said
            .starts_with("agents.env = [\"HTTPS_PROXY\", \"RUSTUP_HOME\"]"),
        "{}",
        saved.said
    );
    let written = std::fs::read_to_string(&install.file).unwrap();
    for bad in [
        serde_json::json!([1]),
        serde_json::json!(["a\nb"]),
        serde_json::json!("a"),
        serde_json::json!([""]),
    ] {
        let base = shown(&install).map_err(|r| r.1).unwrap().base;
        let (status, why) = refusal(changed(&install, &set(&base, &[("agents.env", bad.clone())])));
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{bad}");
        assert!(why.contains("agents.env is a list of names"), "{why}");
        assert_eq!(std::fs::read_to_string(&install.file).unwrap(), written, "{bad}");
    }
}

// What the engine would find wrong as it starts on the file as it would be refuses the change, naming every fault, and
// writes nothing; a project it would only hold is written and said. Fails where a file the engine does not start with is
// written, or a held project is not said.
#[test]
fn a_change_the_engine_would_not_start_with_is_refused_and_a_held_project_is_said() {
    let dir = tempfile::tempdir().unwrap();
    let mut install = install(dir.path(), FILE);
    install.start = Box::new(|text, _| StartReading {
        faults: if text.contains("English") {
            vec![
                "github_app.private_key: cannot be read".to_string(),
                "second fault".to_string(),
            ]
        } else {
            Vec::new()
        },
        held: if text.contains("Deutsch") {
            vec!["projects.trial: held, no declaration".to_string()]
        } else {
            Vec::new()
        },
        taken: None,
        unusable: Vec::new(),
    });
    let base = shown(&install).map_err(|r| r.1).unwrap().base;
    let (status, why) = refusal(changed(
        &install,
        &set(&base, &[("owner.language", serde_json::json!("English"))]),
    ));
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(
        why.contains("private_key: cannot be read; second fault"),
        "every fault at once: {why}"
    );
    assert_eq!(
        std::fs::read_to_string(&install.file).unwrap(),
        FILE,
        "nothing was written"
    );
    let (saved, _) = changed(
        &install,
        &set(&base, &[("owner.language", serde_json::json!("Deutsch"))]),
    )
    .map_err(|r| r.1)
    .unwrap();
    assert_eq!(saved.held, ["projects.trial: held, no declaration"]);
}

// A key of a table the file writes inline (`subagents = { most = 3 }`) or as a dotted key (`subagents.most = 3`) is set
// where it is, and taken out with the table that held only it, as one under a header is: the file is the same one as
// the TOML parser (the reference) reads, with the other keys as they were. Fails where a key of such a table is set as a
// table of its own beside it, is left behind when taken out, or leaves the empty inline table or the dotted prefix in
// the file.
#[test]
fn a_key_of_an_inline_table_or_a_dotted_key_is_set_and_taken_out_where_it_is() {
    let path = |parts: &[&str]| parts.iter().map(|part| part.to_string()).collect::<Vec<_>>();
    let most = path(&["agents", "subagents", "most"]);
    for written in ["subagents = { most = 3 }\n", "subagents.most = 3\n"] {
        let text = format!("[agents]\nprogram = \"claude\"\n{written}");
        let mut doc: DocumentMut = text.parse().unwrap();
        super::set(&mut doc, &most, Value::from(5)).expect("it is set");
        let table: toml::Table = toml::from_str(&doc.to_string()).expect("the file is TOML");
        assert_eq!(
            table["agents"]["subagents"]["most"].as_integer(),
            Some(5),
            "{written:?}: {doc}"
        );
        assert_eq!(table["agents"].as_table().unwrap().len(), 2, "{written:?}: {doc}");
        super::unset(&mut doc, &most);
        let table: toml::Table = toml::from_str(&doc.to_string()).expect("the file is TOML");
        assert_eq!(
            table["agents"].as_table().unwrap().keys().collect::<Vec<_>>(),
            ["program"],
            "{written:?}: {doc}"
        );
        assert_eq!(doc.to_string(), "[agents]\nprogram = \"claude\"\n", "{written:?}");
    }
}

// A key left out that a null asks to leave out is no change: nothing is written, nothing is committed, and it is said
// so. Fails where a null for a key the file does not write is said as a change or written.
#[test]
fn a_null_for_a_key_the_file_does_not_write_changes_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let install = install_with_more(dir.path(), FILE);
    let base = shown(&install).map_err(|r| r.1).unwrap().base;
    let (saved, text) = changed(
        &install,
        &set(
            &base,
            &[
                ("agents.let_on_allowance_usd", JsonValue::Null),
                ("backup.keep", JsonValue::Null),
            ],
        ),
    )
    .map_err(|r| r.1)
    .unwrap();
    assert_eq!((saved.said.as_str(), saved.committed), ("nothing changed", false));
    assert_eq!(text, FILE, "the text to put in force is the file as it is");
    assert_eq!(std::fs::read_to_string(&install.file).unwrap(), FILE);
}

// A project whose name TOML must quote (a dot and a space) is added in one change under that name: its tables are
// written with the name as one part, which the TOML parser reads back as the name, and the text the change gives for the
// engine to put in force holds the slots under the name whole. Fails where the name is split at its dot or the slots are
// named otherwise.
#[test]
fn a_project_whose_name_toml_quotes_is_added_under_that_name() {
    let dir = tempfile::tempdir().unwrap();
    let install = install_with_more(dir.path(), FILE);
    let base = shown(&install).map_err(|r| r.1).unwrap().base;
    let name = "my.proj x";
    let key = |own: &str| format!("projects.\"{name}\".{own}");
    let (_, text) = changed(
        &install,
        &set(
            &base,
            &[
                (&key("repo"), serde_json::json!("/path/to/mine")),
                (&key("main"), serde_json::json!("main")),
                (&key("slots"), serde_json::json!(3)),
                (&key("github.repository"), serde_json::json!("owner/mine")),
            ],
        ),
    )
    .map_err(|r| r.1)
    .unwrap();
    assert_eq!(
        text,
        std::fs::read_to_string(&install.file).unwrap(),
        "the text given is the file's"
    );
    let written: toml::Table = toml::from_str(&text).unwrap();
    let mine = &written["projects"][name];
    assert_eq!(
        (
            mine["repo"].as_str(),
            mine["slots"].as_integer(),
            mine["github"]["repository"].as_str()
        ),
        (Some("/path/to/mine"), Some(3), Some("owner/mine"))
    );
    assert_eq!(
        written["projects"].as_table().unwrap().len(),
        3,
        "no other project was made"
    );
}

// The page lists the slots of a project the engine runs that the file does not write, so that the owner can set them: the
// file written without the slots of `other`, and without the table of `ghost`, which the engine runs with. The
// table of `ghost` is told left out, which is how the page knows that its slots cannot be changed there, and the table of
// `other` is not. Fails where either project has no slots row, or where a table the file writes is told left out, or one
// it does not write is not.
#[test]
fn the_slots_of_a_project_the_engine_runs_that_the_file_does_not_write_are_listed() {
    let dir = tempfile::tempdir().unwrap();
    let install = install(dir.path(), FILE);
    let without = FILE.replace("slots = 1\n", "");
    std::fs::write(&install.file, &without).unwrap();
    let mut running = (*install.running.get()).clone();
    running["projects"]["ghost"] = serde_json::json!({"repo": "/path/to/ghost", "main": "main", "slots": 3});
    install.running.set(running);
    let page = shown(&install).map_err(|r| r.1).unwrap();
    for (project, left_out) in [("other", false), ("ghost", true)] {
        let table = page
            .projects
            .iter()
            .find(|p| p.name == project)
            .and_then(|p| p.tables.iter().find(|t| t.name == format!("projects.{project}")));
        let slots = table.and_then(|t| t.keys.iter().find(|k| k.key == "slots"));
        assert!(
            slots.is_some_and(|k| k.change.is_some()),
            "{project}: {}",
            test_support::short(&page)
        );
        assert_eq!(table.map(|t| t.left_out), Some(left_out), "{project}");
    }
}

// The slots of a project the engine runs whose table the file writes without slots are changed on the page: written to
// the file under that table, and given as the text for the engine to put in force. Fails where the change is refused,
// goes to another table, or is not in the text given.
#[test]
fn the_slots_of_a_project_whose_table_has_none_are_written_into_its_table() {
    let dir = tempfile::tempdir().unwrap();
    let install = install_with_more(dir.path(), FILE);
    let without = FILE.replace("slots = 1\n", "");
    std::fs::write(&install.file, &without).unwrap();
    let base = shown(&install).map_err(|r| r.1).unwrap().base;
    let (_, text) = changed(&install, &set(&base, &[("projects.other.slots", serde_json::json!(4))]))
        .map_err(|r| r.1)
        .unwrap();
    assert_eq!(
        text,
        std::fs::read_to_string(&install.file).unwrap(),
        "the text given is the file's"
    );
    let written: toml::Table = toml::from_str(&text).unwrap();
    assert_eq!(written["projects"]["other"]["slots"].as_integer(), Some(4));
    assert_eq!(written["projects"]["other"]["repo"].as_str(), Some("/path/to/other"));
}
