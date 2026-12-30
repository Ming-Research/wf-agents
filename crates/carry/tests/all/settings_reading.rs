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
const NAMED: [&str; 6] = [
    "projects",
    "agents.levels",
    "agents.programs",
    "agents.programs.claude.models",
    "agents.programs.claude.efforts",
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
    let more = "highest_level = \"4\"\nmodel = \"claude-haiku-5-5\"\nstray_key = 1";
    let text = SAMPLE.replace("highest_level = \"4\"", more);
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

// A project's table that holds only its slots is no project the reader takes: its checkout and main branch are required
// and named. This is why the settings page does not write a project's table from the engine's settings for a project
// whose table the file lacks. Fails where the reader takes the table, or does not say which key is missing.
#[test]
fn a_project_table_with_only_slots_is_refused_naming_the_checkout() {
    let text = format!("{SAMPLE}\n[projects.ghost]\nslots = 3\n");
    let faults = faults_of(&text);
    assert!(
        faults
            .iter()
            .any(|fault| fault.contains("projects.ghost") && fault.contains("repo")),
        "{faults:?}"
    );
}

// A value fault and an unknown key in one file: both said, neither hides the other. The key is written before the first
// table header, as a key at the top of the file: after the last header it would be a key of that table. Fails where one
// is missing.
#[test]
fn a_value_fault_and_an_unknown_key_are_said_together() {
    let slots = SAMPLE.replace("slots = 2\n", "");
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
    let at = "highest_level = \"4\"\n";
    assert!(SAMPLE.contains(at), "the sample names the highest level of a round");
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

/// The sample with the tables it leaves out written: the codex program's, with a price for each of its models, a
/// project's table for GitHub, the GitHub App, the copies of the database and the machines that only the engine runs on;
/// so that every key of the settings is in the file once.
fn every_key() -> String {
    let (start, end) = (
        SAMPLE
            .find("# [agents.programs.codex]")
            .expect("the codex table is in the sample"),
        SAMPLE.find("[items]").expect("the items table is in the sample"),
    );
    // A line of the codex block that says what a setting is is written `##` and stays a comment; the others are the
    // settings, which lose their first `#`. The prices are written in place of their placeholder.
    let block: Vec<String> = (SAMPLE[start..end].lines())
        .map(|line| match line.strip_prefix("# ") {
            Some(setting) => setting.replace("<dollars>", "1.0"),
            None => line.to_string(),
        })
        .collect();
    format!(
        "{}{}\n{}\n\
         [projects.example.github]\nrepository = \"owner/name\"\nremote = \"origin\"\nstart_minutes = 10\ngh = \"gh\"\n\
         runners = [\"github\", \"nuc\"]\n\n\
         [projects.example.github.direct]\nssh = \"builder\"\nslots = 2\nreach_slots = 2\n\n\
         [github_app]\napp_id = 1\ninstallation_id = 2\nprivate_key = \"/path/to/app.pem\"\n\n\
         [backup]\nrepository = \"owner/backups\"\nkeep = 7\ngh = \"gh\"\n\n\
         [machines]\nengine_only = [\"nuc\"]\n",
        SAMPLE[..start].replace("# new_session_at = 200000", "new_session_at = 200000"),
        block.join("\n"),
        &SAMPLE[end..],
    )
}

#[test]
fn direct_checks_need_an_ssh_alias_and_a_positive_slot_count_shared_by_projects() {
    let text = every_key();
    let programs = both_programs();
    let read = |text: &str| Settings::read(text, &programs);
    let settings = read(&text).unwrap();
    let direct = settings.projects["example"]
        .github
        .as_ref()
        .unwrap()
        .direct
        .as_ref()
        .unwrap();
    assert_eq!((direct.ssh.as_str(), direct.slots), ("builder", 2));
    assert_eq!(direct.reach_slots, 2);
    assert!(
        read(&text.replace("reach_slots = 2", "reach_slots = 0"))
            .unwrap_err()
            .contains("reach_slots")
    );
    for name in ["", "-V", "host:path", "host;echo", "host name"] {
        assert!(read(&text.replace("builder", name)).unwrap_err().contains("direct.ssh"));
    }
    for field in ["slots = 0", "slots = 2\ncommand = 'test'", ""] {
        assert!(read(&text.replace("ssh = \"builder\"\nslots = 2", &format!("ssh = 'builder'\n{field}"))).is_err());
    }
    let shared = format!(
        "{text}\n[projects.other]\nrepo = 'other'\nmain = 'main'\nslots = 2\n[projects.other.github]\nrepository = 'other/repo'\n[projects.other.github.direct]\nssh = 'builder'\nslots = 3"
    );
    assert!(read(&shared).unwrap_err().contains("direct.slots"));
    let shared = shared.replace("slots = 3", "slots = 2");
    assert!(read(&shared).is_ok());
    assert!(
        read(&shared.replace("reach_slots = 2", "reach_slots = 1"))
            .unwrap_err()
            .contains("reach_slots")
    );
}

/// The agents' programs the engine's binary registers: the two whose tables the file with every key holds.
fn both_programs() -> carry::Registry {
    let programs: Vec<std::sync::Arc<dyn program::Program>> =
        vec![std::sync::Arc::new(claude::Claude), std::sync::Arc::new(codex::Codex)];
    carry::Registry::new(programs, claude::NAME).expect("two programs")
}

/// The path of each value the settings hold, as JSON writes them: a table is walked, any other value is a leaf.
fn leaves_of(value: &serde_json::Value, at: &mut Vec<String>, into: &mut Vec<Vec<String>>) {
    match value {
        serde_json::Value::Object(members) if !members.is_empty() => {
            for (key, inner) in members {
                at.push(key.clone());
                leaves_of(inner, at, into);
                at.pop();
            }
        }
        _ => into.push(at.clone()),
    }
}

/// Whether a path of the table of the engine's keys, `_` for a name the file gives, stands for this path.
fn stands_for(pattern: &str, path: &[String]) -> bool {
    let parts: Vec<&str> = pattern.split('.').collect();
    parts.len() == path.len() && parts.iter().zip(path).all(|(part, step)| *part == "_" || part == step)
}

/// Every value the settings read from a file with every key in it, by its path.
fn every_leaf() -> (toml::Table, Vec<Vec<String>>) {
    let text = every_key();
    let settings = Settings::read(&text, &both_programs()).expect("the file with every key reads");
    let mut leaves = Vec::new();
    leaves_of(
        &serde_json::to_value(&settings).expect("the settings are JSON"),
        &mut Vec::new(),
        &mut leaves,
    );
    (toml::from_str(&text).expect("it is TOML"), leaves)
}

// The table of the keys the page may change holds every key of the settings and nothing the settings do not have: each
// value the settings read from a file with every key in it is a key of the table, and each key of the table stands for
// a value of it. Fails where a key is added to the settings with no row in the table, where a row stays for a key that
// is gone, or where a row names a key that is not the settings'. The reference is the settings' own reading of a file.
#[test]
fn the_table_of_the_keys_the_page_may_change_is_the_settings_keys_and_no_others() {
    let (_, leaves) = every_leaf();
    let keys = carry::settings::keys();
    let missing: Vec<String> = (leaves.iter())
        .filter(|leaf| !keys.iter().any(|key| stands_for(key.path, leaf)))
        .map(|leaf| leaf.join("."))
        .collect();
    assert_eq!(
        missing,
        Vec::<String>::new(),
        "a key of the settings that the table does not hold"
    );
    let stale: Vec<&str> = (keys.iter())
        .filter(|key| !leaves.iter().any(|leaf| stands_for(key.path, leaf)))
        .map(|key| key.path)
        .collect();
    assert_eq!(
        stale,
        Vec::<&str>::new(),
        "a row of the table that no key of the settings is"
    );
}

// The keys the page lists over names the file does not give yet are those the table says so of: the program of every key
// of a program's table is listed over the programs the engine registers, and the level of its model, its effort and its context
// over the levels the file names, and no other `_` is. Fails where a key of a program's table is not listed over the
// registered programs, so that a program the file leaves out gets no row for it; where a model's or a context's level is
// not listed over the levels; where a list has more entries than the path has `_`; or where any other `_` is listed.
#[test]
fn the_table_lists_the_programs_and_the_levels_the_page_gives_a_table_over_and_nothing_else() {
    use carry::settings::Listed;
    let mut wrong = Vec::new();
    for key in carry::settings::keys() {
        let blanks: Vec<usize> = (key.path.split('.').enumerate())
            .filter(|(_, part)| *part == "_")
            .map(|(at, _)| at)
            .collect();
        if key.listed.len() > blanks.len() {
            wrong.push(format!("{}: lists more names than it has `_`", key.path));
            continue;
        }
        let parts: Vec<&str> = key.path.split('.').collect();
        for (nth, at) in blanks.iter().enumerate() {
            let wanted = match &parts[..*at] {
                ["agents", "programs"] => Some(Listed::Programs),
                ["agents", "programs", "_", "models" | "efforts" | "compact_at"] => Some(Listed::Levels),
                _ => None,
            };
            let listed = key.listed.get(nth).copied().flatten();
            if listed != wanted {
                wrong.push(format!(
                    "{}: its `_` number {} is listed {listed:?}, not {wanted:?}",
                    key.path,
                    nth + 1
                ));
            }
        }
    }
    assert_eq!(wrong, Vec::<String>::new());
}

/// Takes the value at the path out of the table, where the file has it.
fn without(table: &mut toml::Table, path: &[String]) {
    let (last, parents) = path.split_last().expect("a path has a key");
    let mut at = &mut *table;
    for step in parents {
        // A key the file leaves out of a table it leaves out is out already.
        match at.get_mut(step).and_then(toml::Value::as_table_mut) {
            Some(inner) => at = inner,
            None => return,
        }
    }
    at.remove(last);
}

// Each key left out of the file reads as its default in the table, or is refused where the table says it is required:
// the reader of the settings is the reference, not the table's own text. Fails where a default in the table is not what
// the reader takes, or a key the table calls required reads as left out, or one it gives a default is refused. One
// value of each key is taken out, about forty readings of the file.
#[test]
fn a_key_left_out_reads_as_its_default_in_the_table_or_is_refused_where_the_table_says_it_is_required() {
    let (every, leaves) = every_leaf();
    let programs = both_programs();
    for key in carry::settings::keys() {
        let leaf = (leaves.iter())
            .find(|leaf| stands_for(key.path, leaf))
            .unwrap_or_else(|| panic!("{} stands for a value of the file with every key", key.path));
        let mut left_out = every.clone();
        without(&mut left_out, leaf);
        // A machine only the engine runs on is a runner some project lists, so it goes with the list.
        if key.path.ends_with("github.runners") {
            left_out.remove("machines");
        }
        let reading = Settings::reading(&toml::to_string(&left_out).expect("written"), &programs);
        let said = leaf.join(".");
        let wanted = match &key.default {
            carry::settings::KeyDefault::Required => {
                assert!(
                    !reading.faults.is_empty(),
                    "{said} is required, and the reader takes it left out"
                );
                continue;
            }
            carry::settings::KeyDefault::Value(value) => value.clone(),
            carry::settings::KeyDefault::Unset => serde_json::Value::Null,
        };
        assert_eq!(
            reading.faults,
            Vec::<String>::new(),
            "{said} has a default, and the reader refuses it left out"
        );
        let read = serde_json::to_value(reading.settings.expect("it reads")).expect("JSON");
        let got = leaf.iter().try_fold(&read, |at, step| at.get(step));
        if key.path == "agents.programs._.compact_at._" {
            assert!(got.is_none() && wanted.is_null(), "{said} left out");
        } else {
            assert_eq!(got, Some(&wanted), "{said} left out");
        }
    }
}

/// Whether a value as JSON writes it is of the shape a key's kind says, given the names the file gives of levels and
/// projects.
fn is_of_kind(
    kind: carry::settings::Kind,
    value: &serde_json::Value,
    (levels, projects): (&[String], &[String]),
) -> bool {
    use carry::settings::Kind;
    let line = |text: &str| !text.trim().is_empty() && !text.contains(['\n', '\r']);
    match (kind, value) {
        (Kind::Name, serde_json::Value::String(text)) => line(text),
        (Kind::Count, serde_json::Value::Number(n)) => n.as_u64().is_some(),
        (Kind::Dollars | Kind::Price, serde_json::Value::Number(n)) => n.as_f64().is_some_and(|n| n >= 0.0),
        (Kind::Level, serde_json::Value::String(text)) => levels.contains(text),
        (Kind::Project, serde_json::Value::String(text)) => projects.contains(text),
        (Kind::Effort, serde_json::Value::String(text)) => {
            program::Effort::ALL.iter().any(|effort| effort.name() == text)
        }
        (Kind::Names, serde_json::Value::Array(items)) => items.iter().all(|item| item.as_str().is_some_and(line)),
        _ => false,
    }
}

// Each key's kind in the table is the shape of the value the file with every key gives it, and each default the table
// gives is of that shape too: the page checks what the owner types by the kind and shows the default as a value of the
// key, so a row whose kind is not its value's (a list given as a name, a dollar amount as a count, a level that no level
// names) would refuse every right value or take every wrong one. The reference is the settings' own reading of a file
// with every key, as JSON writes the values. Fails where a row names another kind than its value has, or a default is
// not of its row's kind. A key whose value the file with every key leaves as none (a level left out) is compared by its
// default alone.
#[test]
fn each_key_of_the_table_is_of_the_kind_of_its_value_in_the_settings_and_so_is_its_default() {
    let text = every_key();
    let settings = Settings::read(&text, &both_programs()).expect("the file with every key reads");
    let json = serde_json::to_value(&settings).expect("JSON");
    let names_in = |path: &[&str]| -> Vec<String> {
        let at = path.iter().try_fold(&json, |at, step| at.get(*step));
        at.and_then(serde_json::Value::as_object)
            .map(|members| members.keys().cloned().collect())
            .unwrap_or_default()
    };
    let named = (names_in(&["agents", "levels"]), names_in(&["projects"]));
    assert!(!named.0.is_empty() && !named.1.is_empty(), "{named:?}");
    let (_, leaves) = every_leaf();
    let mut wrong = Vec::new();
    for key in carry::settings::keys() {
        if let carry::settings::KeyDefault::Value(value) = &key.default
            && !is_of_kind(key.kind, value, (&named.0, &named.1))
        {
            wrong.push(format!("{}: its default {value} is not a {:?}", key.path, key.kind));
        }
        for leaf in leaves.iter().filter(|leaf| stands_for(key.path, leaf)) {
            let value = leaf
                .iter()
                .try_fold(&json, |at, step| at.get(step))
                .expect("the leaf is there");
            if !value.is_null() && !is_of_kind(key.kind, value, (&named.0, &named.1)) {
                wrong.push(format!("{}: {value} is not a {:?}", leaf.join("."), key.kind));
            }
        }
    }
    assert_eq!(wrong, Vec::<String>::new());
}

/// Sets the value at the path of a table of the settings' file to this one.
fn set_at(table: &mut toml::Table, path: &[String], value: toml::Value) {
    let (last, parents) = path.split_last().expect("a path has a key");
    let mut at = &mut *table;
    for step in parents {
        at = at
            .get_mut(step)
            .and_then(toml::Value::as_table_mut)
            .unwrap_or_else(|| panic!("the file with every key has {step}"));
    }
    at.insert(last.clone(), value);
}

/// The first fault of the reading that names this key, or none.
fn fault_of(table: &toml::Table, key: &str) -> Option<String> {
    let text = toml::to_string(table).expect("written");
    Settings::reading(&text, &both_programs())
        .faults
        .into_iter()
        .find(|fault| fault.starts_with(&format!("{key}:")))
}

// The bounds the table gives a key are the reader's: a count at its least reads, one less is refused, naming the key,
// and a count at the value of the key it may not pass reads, one more is refused. Fails where the table names a bound
// the reader does not hold, or the reader holds one tighter than the table says. The reference is the settings' own
// reading of a file with every key.
#[test]
fn the_bounds_the_table_gives_a_key_are_the_ones_the_reader_holds() {
    let (every, leaves) = every_leaf();
    let path_of = |pattern: &str| {
        (leaves.iter())
            .find(|leaf| stands_for(pattern, leaf))
            .unwrap_or_else(|| panic!("{pattern} stands for a value of the file with every key"))
            .clone()
    };
    let int = |n: u64| toml::Value::Integer(n as i64);
    let mut bounded = 0;
    for key in carry::settings::keys() {
        let at = path_of(key.path);
        let said = at.join(".");
        if let Some(least) = key.least {
            bounded += 1;
            let mut table = every.clone();
            set_at(&mut table, &at, int(least));
            assert_eq!(fault_of(&table, &said), None, "{said} at its least {least} is refused");
            let mut table = every.clone();
            set_at(&mut table, &at, int(least - 1));
            assert!(
                fault_of(&table, &said).is_some(),
                "{said} below its least {least} is taken, so the table's least is not the reader's"
            );
        }
        if let (Some(other), carry::settings::Kind::Count) = (key.at_most, key.kind) {
            bounded += 1;
            let other_at = path_of(other);
            let mut table = every.clone();
            set_at(&mut table, &other_at, int(20));
            set_at(&mut table, &at, int(20));
            assert_eq!(fault_of(&table, &said), None, "{said} at {other} is refused");
            set_at(&mut table, &at, int(21));
            assert!(
                fault_of(&table, &said).is_some(),
                "{said} above {other} is taken, so the table's bound is not the reader's"
            );
        }
    }
    assert!(bounded >= 4, "the table names its bounds: {bounded}");
    // A level of the same kind: the default level may not be above the highest level an item may be at.
    let level = SAMPLE.replace("highest_level = \"3\"", "highest_level = \"1\"");
    assert_ne!(level, SAMPLE, "the sample gives items.highest_level");
    assert!(
        says(&faults_of(&level), "items.default_level:"),
        "{:?}",
        faults_of(&level)
    );
    let level = SAMPLE.replace("highest_level = \"3\"", "highest_level = \"2\"");
    assert!(
        !says(&faults_of(&level), "items.default_level:"),
        "{:?}",
        faults_of(&level)
    );
    let keys = carry::settings::keys();
    let at_most = |path: &str| keys.iter().find(|k| k.path == path).and_then(|k| k.at_most);
    assert_eq!(at_most("items.default_level"), Some("items.highest_level"));
    // A project's slots have no least: with 0, of its agents only its architect runs (the reader takes 0, as the tests of
    // the settings hold it to).
    let least = |path: &str| keys.iter().find(|k| k.path == path).and_then(|k| k.least);
    assert_eq!(least("projects._.slots"), None);
}

// The keys the table names as the file's alone are those the page has no box for, six of a project's tables and the
// identity an install signs with, and the page is handed every other key of the table. Fails where a key is marked the file's alone that the page changes, or where the
// keys handed to the page and the keys left to the file are not the table's keys.
#[test]
fn the_page_is_handed_every_key_of_the_table_but_those_the_file_alone_changes() {
    let all = carry::settings::keys();
    let alone: Vec<&str> = all.iter().filter(|key| !key.page).map(|key| key.path).collect();
    assert_eq!(
        alone,
        [
            "projects._.allowed_config",
            "projects._.github.direct.ssh",
            "projects._.github.direct.slots",
            "projects._.github.direct.reach_slots",
            "projects._.github.remote",
            "projects._.github.start_minutes",
            "projects._.github.gh",
            "install.signing_identity",
        ]
    );
    let handed = carry::settings::page_keys();
    assert!(handed.iter().all(|key| key.page));
    assert_eq!(handed.len() + alone.len(), all.len());
    assert!(
        handed.iter().any(|key| key.path == "projects._.slots"),
        "the slots, which the page changes, are handed to it"
    );
}

// The level of a project's root has no default: settings without it, or with a level that is none or above the highest
// an item may be at, are refused naming `items.root_level`. Fails where a missing level is read as the default level,
// as the one an item is added at, or where a root may be put above the highest level of an item.
#[test]
fn the_level_of_a_projects_root_is_required_and_no_higher_than_an_item_may_be_at() {
    assert!(!says(&faults_of(SAMPLE), "items.root_level"), "{:?}", faults_of(SAMPLE));
    let missing = SAMPLE.replace("root_level = \"3\"\n", "");
    assert_ne!(missing, SAMPLE, "the sample gives items.root_level");
    assert!(
        names(&faults_of(&missing), "missing field `root_level`"),
        "{:?}",
        faults_of(&missing)
    );
    let none = SAMPLE.replace("root_level = \"3\"", "root_level = \"9\"");
    assert!(
        says(&faults_of(&none), "items.root_level: there is no level \"9\""),
        "{:?}",
        faults_of(&none)
    );
    let above = SAMPLE.replace("highest_level = \"3\"", "highest_level = \"2\"");
    assert!(says(&faults_of(&above), "items.root_level:"), "{:?}", faults_of(&above));
    let keys = carry::settings::keys();
    let at_most = |path: &str| keys.iter().find(|k| k.path == path).and_then(|k| k.at_most);
    assert_eq!(at_most("items.root_level"), Some("items.highest_level"));
}
