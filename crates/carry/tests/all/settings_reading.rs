//! How the installation's settings are read by the one reader: a key no table of them has is named wherever it stands,
//! and beside a retired key's notice, not hidden by it.
//!
//! Reference: before the one reader every settings struct refused an unknown key (`deny_unknown_fields`), so a table
//! refused a planted key unless its keys are names the owner gives (a project, a level, a program, a model); and the
//! notices of retired keys are said for the keys they name alone (`Settings::reading`'s own contract: "each key the
//! file has that the settings do not" is said).

use carry::Settings;

const SAMPLE: &str = include_str!("../../install.sample.toml");

const PLANTED: &str = "zz_planted";

/// The tables whose keys are names the owner gives, not fields: a planted key there is a name with the wrong shape.
const NAMED: [&str; 5] = [
    "projects",
    "agents.levels",
    "agents.programs",
    "agents.programs.claude.models",
    "agents.programs.claude.compact_at",
];

fn places(value: &toml::Value, at: &mut Vec<String>, into: &mut Vec<Vec<String>>) {
    if let toml::Value::Table(table) = value {
        into.push(at.clone());
        for (key, inner) in table {
            at.push(key.clone());
            places(inner, at, into);
            at.pop();
        }
    }
}

fn planted(place: &[String]) -> String {
    let mut value = toml::Value::Table(toml::from_str(SAMPLE).expect("the sample is TOML"));
    let mut table = &mut value;
    for step in place {
        table = table
            .as_table_mut()
            .and_then(|t| t.get_mut(step))
            .expect("the key is there");
    }
    table
        .as_table_mut()
        .expect("a table")
        .insert(PLANTED.to_string(), toml::Value::Integer(1));
    toml::to_string(&value).expect("written")
}

/// The faults of the sample settings with this text changed.
fn faults_of(text: &str) -> Vec<String> {
    Settings::reading(text, &crate::real::programs()).faults
}

fn says(faults: &[String], start: &str) -> bool {
    faults.iter().any(|fault| fault.starts_with(start))
}

fn names(faults: &[String], key: &str) -> bool {
    faults.iter().any(|fault| fault.contains(key))
}

// A key planted in each table of the sample settings, one at a time, is named exactly once with its place, and the
// settings are still read beside it. Fails for a table that takes the key in, names it twice, or names it without its
// place.
#[test]
fn a_key_planted_in_any_table_of_the_settings_is_named_once_with_its_place() {
    let programs = crate::real::programs();
    let mut all = Vec::new();
    let sample = toml::Value::Table(toml::from_str(SAMPLE).expect("TOML"));
    places(&sample, &mut Vec::new(), &mut all);
    assert!(all.len() > 8, "{all:?}");
    let mut wrong = Vec::new();
    for place in all {
        if NAMED.contains(&place.join(".").as_str()) {
            continue;
        }
        let reading = Settings::reading(&planted(&place), &programs);
        let at = match place.is_empty() {
            true => String::new(),
            false => format!("{}.", place.join(".")),
        };
        let want = format!("{at}{PLANTED}: unknown field `{PLANTED}`");
        if reading.faults != [want] || reading.settings.is_none() {
            wrong.push(format!("{place:?}: {:?}", reading.faults));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

// A key the settings do not have, in a table that also holds a retired key, is said beside the retired key's notice:
// the notice covers the key it names, not the table. Fails where the stray key is not named.
#[test]
fn a_key_beside_a_retired_key_in_the_same_table_is_named_as_well_as_the_notice() {
    let old = format!("{SAMPLE}\n[sessions]\ncache_minutes = 60\nstray_key = 1\n");
    let faults = faults_of(&old);
    assert!(says(&faults, "sessions.cache_minutes: "), "{faults:?}");
    assert!(names(&faults, "stray_key"), "the stray key is not named: {faults:?}");
}

// The same for a retired key and a stray key under `[agents]`, a table the settings do have.
#[test]
fn a_key_beside_a_retired_key_in_a_table_the_settings_have_is_named_as_well() {
    let more = "program = \"claude\"\nmodel = \"claude-haiku-5-5\"\nstray_key = 1";
    let text = SAMPLE.replace("program = \"claude\"", more);
    let faults = faults_of(&text);
    assert!(says(&faults, "agents.model: "), "{faults:?}");
    assert!(
        says(&faults, "agents.stray_key: unknown field `stray_key`"),
        "{faults:?}"
    );
}

// A file that is no TOML is one fault, not one per read the reader makes of it. Fails where it is said twice.
#[test]
fn a_file_that_is_no_toml_is_one_fault() {
    let reading = Settings::reading("this = = 1\n", &crate::real::programs());
    assert!(reading.settings.is_none());
    assert_eq!(reading.faults.len(), 1, "{:?}", reading.faults);
}

// A value fault and an unknown key in one file: both said, neither hides the other. The key is written before the first
// table header, as a key at the top of the file: after the last header it would be a key of that table. Fails where one
// is missing.
#[test]
fn a_value_fault_and_an_unknown_key_are_said_together() {
    let slots = SAMPLE.replace("slots = 2", "slots = 0");
    let faults = faults_of(&format!("stray_top = 1\n{slots}"));
    assert!(says(&faults, "stray_top: "), "{faults:?}");
    assert!(says(&faults, "projects.example.slots: "), "{faults:?}");
}

// Who every commit of the works is by has no default: settings with no `[commits]`, or with its name or its email
// empty, are refused naming the key, and a value git could not write as a commit's author is refused saying so. Fails
// where a missing identity is read as none, or a commit would be made as whoever git is configured as.
#[test]
fn the_identity_of_the_commits_is_required_and_named_where_it_is_missing() {
    let table = "[commits]\nname = \"The Owner\"\nemail = \"owner@example.com\"\n";
    assert!(SAMPLE.contains(table), "the sample writes the table");
    assert!(!says(&faults_of(SAMPLE), "commits."), "{:?}", faults_of(SAMPLE));
    let faults = faults_of(&SAMPLE.replace(table, ""));
    assert!(says(&faults, "commits.name: missing."), "{faults:?}");
    assert!(says(&faults, "commits.email: missing."), "{faults:?}");
    let faults = faults_of(&SAMPLE.replace("email = \"owner@example.com\"", "email = \" \""));
    assert!(says(&faults, "commits.email: missing."), "{faults:?}");
    assert!(!says(&faults, "commits.name"), "{faults:?}");
    let faults = faults_of(&SAMPLE.replace("name = \"The Owner\"", "name = \"The <Owner>\""));
    assert!(
        says(&faults, "commits.name: \"The <Owner>\" is not what git would write"),
        "{faults:?}"
    );
}

/// What git writes as a commit's author and its committer, `(name, email)` each, where its four variables of who makes
/// a commit say `name` and `email`: the oracle of whether git writes an identity as it is.
fn written_by_git(name: &str, email: &str) -> [(String, String); 2] {
    let dir = tempfile::tempdir().expect("a directory");
    let git = |args: &[&str]| {
        let output = std::process::Command::new("git")
            .arg("-C")
            .arg(dir.path())
            .args(args)
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_AUTHOR_NAME", name)
            .env("GIT_AUTHOR_EMAIL", email)
            .env("GIT_COMMITTER_NAME", name)
            .env("GIT_COMMITTER_EMAIL", email)
            .output()
            .expect("git runs");
        assert!(output.status.success(), "git {args:?}: {output:?}");
        String::from_utf8(output.stdout).expect("git writes text")
    };
    git(&["init", "-q"]);
    // The empty tree, which git always holds.
    let commit = git(&["commit-tree", "4b825dc642cb6eb9a060e54bf8d69288fbee4904", "-m", "One"]);
    let said = git(&["log", "-1", "--format=%an%x00%ae%x00%cn%x00%ce", commit.trim()]);
    let parts: Vec<&str> = said.trim_end_matches('\n').split('\0').collect();
    [
        (parts[0].to_string(), parts[1].to_string()),
        (parts[2].to_string(), parts[3].to_string()),
    ]
}

// A `[commits]` the settings take is one git writes as it is, as author and as committer: the look at each round's end
// and before each push compares the commits git made with the identity as written, so an identity git writes otherwise
// would send back every round, the engine's own merges too. Git is the reference: it drops some characters at the ends
// of a name and an address, beyond spaces (here a comma, a semicolon, a quote, a backslash and a control character).
// Each value below is either refused, naming its key, or written by git as it is. Fails where the settings take a value
// git changes.
#[test]
fn a_commits_identity_the_settings_take_is_one_git_writes_as_it_is() {
    let (name, email) = ("The Owner", "owner@example.com");
    let table = format!("[commits]\nname = \"{name}\"\nemail = \"{email}\"\n");
    assert!(SAMPLE.contains(&table), "the sample writes the table");
    let names = [
        "The Owner,",
        "The Owner;",
        "\"The Owner\"",
        "'The Owner'",
        "The Owner\\",
        "The Owner\u{1f}",
    ];
    let emails = ["owner@example.com,", "owner@example.com;", "owner@example.com\u{1f}"];
    let tried = (names.iter().map(|n| (*n, email)))
        .chain(emails.iter().map(|e| (name, *e)))
        .chain([(name, email), ("O'Neil, Ann", email)]);
    let mut taken_and_changed = Vec::new();
    for (name, email) in tried {
        let value = toml::Value::Table(toml::map::Map::from_iter([
            ("name".to_string(), toml::Value::String(name.to_string())),
            ("email".to_string(), toml::Value::String(email.to_string())),
        ]));
        let written = format!("[commits]\n{}", toml::to_string(&value).expect("a table"));
        let faults = faults_of(&SAMPLE.replace(&table, &written));
        if says(&faults, "commits.") {
            continue;
        }
        let by_git = written_by_git(name, email);
        let wanted = (name.to_string(), email.to_string());
        if by_git != [wanted.clone(), wanted] {
            taken_and_changed.push(format!("{name:?} <{email:?}> is written by git as {by_git:?}"));
        }
    }
    assert_eq!(taken_and_changed, Vec::<String>::new());
}

// Git's variables of who makes a commit are the engine's to give every round, from `[commits]`: kept of the engine's
// environment in `agents.env`, each is refused as the carrier's own. Fails where one may be kept, which would make the
// round's commits as the engine's environment says.
#[test]
fn gits_variables_of_who_makes_a_commit_are_refused_in_agents_env() {
    let at = "program = \"claude\"\n";
    assert!(SAMPLE.contains(at), "the sample names the program in use");
    for variable in [
        "GIT_AUTHOR_NAME",
        "GIT_AUTHOR_EMAIL",
        "GIT_COMMITTER_NAME",
        "GIT_COMMITTER_EMAIL",
    ] {
        let faults = faults_of(&SAMPLE.replacen(at, &format!("{at}env = [\"{variable}\"]\n"), 1));
        let said = format!("agents.env: {variable} is the carrier's own");
        assert!(says(&faults, &said), "{variable}: {faults:?}");
    }
}
