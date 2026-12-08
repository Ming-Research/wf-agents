//! What the engine finds in each project's declaration as it starts: `wf-agents.toml` on the project's main, read in a
//! git repository made for each project. The reference is the declaration's own rules (`design/decisions/engine/
//! settings.md`): a project whose declaration cannot be used is held with why, the engine and the other projects are not
//! stopped; and the declaration is the owner's to let change, so its `[protected]` paths name it, as the file says: a
//! path that ends in `/` is a directory and everything in it, any other is that file.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use carry::Settings;
use carry::projects::{DeclarationText, Declared, declared};

const SAMPLE: &str = include_str!("../../../install.sample.toml");

fn git(dir: &Path, args: &[&str]) {
    let out = std::process::Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .output()
        .expect("git runs");
    assert!(
        out.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}

/// The directory that holds the repository's flows.
fn flows() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../flow")
}

/// The repository's own declaration, less its table of nightly workflows, which a project hosted in its local
/// repository cannot have (it has no schedule to read), with the command that checks such a project.
fn base() -> String {
    let text = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../wf-agents.toml"))
        .expect("the declaration is read");
    format!(
        "{}\n[local]\ncheck = \"true\"\n",
        test_support::without_tables(&text, &["[ci.nightly]"])
    )
}

/// A repository whose main holds the files a declaration names, and the declaration's bytes where there are some.
fn repository(repo: &Path, declaration: Option<&[u8]>) {
    std::fs::create_dir_all(repo.join("design")).unwrap();
    git(repo, &["init", "-q", "-b", "main"]);
    for (key, value) in [
        ("user.name", "Tester"),
        ("user.email", "tester@example.com"),
        ("commit.gpgsign", "false"),
    ] {
        git(repo, &["config", key, value]);
    }
    for path in ["AGENTS.md", "design/constitution.md"] {
        std::fs::write(repo.join(path), "Some text.\n").unwrap();
    }
    if let Some(declaration) = declaration {
        std::fs::write(repo.join("wf-agents.toml"), declaration).unwrap();
    }
    git(repo, &["add", "."]);
    git(repo, &["commit", "-q", "-m", "Files"]);
}

/// What the engine finds of one project of each name, hosted in its local repository holding that declaration on main.
fn found(dir: &Path, projects: &[(&str, Vec<u8>)]) -> (BTreeMap<String, Result<Declared, String>>, Vec<String>) {
    let mut settings = Settings::read(SAMPLE, &crate::real::programs()).expect("the sample reads");
    let sample = settings.projects["example"].clone();
    settings.projects.clear();
    for (name, declaration) in projects {
        let mut project = sample.clone();
        project.repo = dir.join(name);
        repository(&project.repo, Some(declaration));
        settings.projects.insert(name.to_string(), project);
    }
    let beside = flow::agents::read(&flows()).expect("the files beside the flows");
    declared(&settings, &crate::real::programs(), &beside, &[])
}

// A declaration is the owner's to let change, as it names commands the engine runs: it holds its project unless
// `[protected]` names it, as the file itself says what names a file: its own path, or a directory with a `/` at its end
// that holds it. A path that only looks like it, a longer name, a prefix of the name, or the name as a directory, names
// another file and protects nothing of it; nor does a declaration that protects nothing. A path that names it, or a
// declaration whose bytes are not text, or are none, or lines ended as Windows ends them, is each judged on its own.
// Each project is one git repository of a few files: about 0.3 s alone.
#[test]
fn a_declaration_is_carried_only_where_its_protected_paths_name_it_and_one_that_cannot_be_read_holds_its_project() {
    let dir = tempfile::tempdir().expect("a directory");
    let good = base();
    let listing = "\"wf-agents.toml\"";
    assert!(good.contains(listing), "the declaration lists itself");
    let protecting = |path: &str| good.replace(listing, &format!("\"{path}\"")).into_bytes();
    // Both tables of what it protects are left out, each up to the next table.
    let mut protecting_nothing = false;
    let none = good
        .lines()
        .filter(|line| {
            if line.starts_with('[') {
                protecting_nothing = line.starts_with("[protected");
            }
            !protecting_nothing
        })
        .collect::<Vec<_>>()
        .join("\n");
    assert!(!none.contains("[protected"), "{none}");
    let mut not_text = good.clone().into_bytes();
    not_text.extend_from_slice(b"\n# \xff\xfe\n");
    let crlf = good.replace('\n', "\r\n").into_bytes();
    let projects: Vec<(&str, Vec<u8>)> = vec![
        ("named", good.clone().into_bytes()),
        ("crlf", crlf),
        ("longer", protecting("wf-agents.toml.bak")),
        ("prefix", protecting("wf-agents")),
        ("directory", protecting("wf-agents.toml/")),
        ("other", protecting("flow/wf-agents.toml")),
        ("none", none.into_bytes()),
        ("empty", Vec::new()),
        ("not_text", not_text),
    ];
    let (found, faults) = found(dir.path(), &projects);
    assert_eq!(
        faults,
        Vec::<String>::new(),
        "a declaration is no fault of the engine's"
    );
    let held = |name: &str| found[name].as_ref().expect_err(name).clone();
    for name in ["named", "crlf"] {
        assert!(found[name].is_ok(), "{name}: {:?}", found[name].as_ref().err());
    }
    for name in ["longer", "prefix", "directory", "other", "none"] {
        let why = held(name);
        assert!(
            why.contains("[protected] paths must hold wf-agents.toml itself"),
            "{name}: {why}"
        );
    }
    assert!(held("empty").contains("wf-agents.toml: "), "{}", held("empty"));
    assert!(held("not_text").contains("not UTF-8"), "{}", held("not_text"));
}

// The declaration of one project says what its agents may not run, and no other project's does: two projects in one
// installation, each carried with its own heavy commands and its own text, as read from its main, which the owner's
// page shows; and the declaration of one that names a time no clock can count is not read at all, the project being
// held, with the others going on. Three git repositories: about 0.3 s alone.
#[test]
fn each_project_is_carried_with_its_own_heavy_commands_and_a_time_no_one_can_count_holds_only_its_project() {
    let dir = tempfile::tempdir().expect("a directory");
    let good = base();
    let heavy = "commands = [\"cargo\", \"rustc\", \"rustup\", \"npm\", \"npx\", \"node --test\", \"tsc\", \"vitest\", \"hyperfine\"]";
    assert!(good.contains(heavy), "the declaration names its heavy commands");
    let other = good.replace(heavy, "commands = [\"make\"]");
    let huge = good.replacen("too_long = \"25m\"", "too_long = \"213503982334602d\"", 1);
    assert_ne!(huge, good, "the fast workflow's time is written as the test expects");
    let projects = vec![
        ("with", good.clone().into_bytes()),
        ("other", other.clone().into_bytes()),
        ("huge", huge.into_bytes()),
    ];
    let (found, faults) = found(dir.path(), &projects);
    assert_eq!(faults, Vec::<String>::new());
    let carried = |name: &str| {
        found[name]
            .as_ref()
            .unwrap_or_else(|why| panic!("{name} is held: {why}"))
    };
    assert_eq!(carried("with").declaration.heavy.commands.len(), 9);
    assert_eq!(carried("other").declaration.heavy.commands, ["make"]);
    // The commit of main the text was read at is the repository's own head, whole.
    let head = |name: &str| {
        let out = std::process::Command::new("git")
            .arg("-C")
            .arg(dir.path().join(name))
            .args(["rev-parse", "HEAD"])
            .output()
            .expect("git runs");
        String::from_utf8_lossy(&out.stdout).trim().to_string()
    };
    for (name, text) in [("with", &good), ("other", &other)] {
        assert_eq!(
            carried(name).text,
            DeclarationText {
                at: "refs/heads/main:wf-agents.toml".to_string(),
                commit: head(name),
                text: text.clone(),
            },
            "{name}"
        );
        assert_eq!(head(name).len(), 40, "{name}");
    }
    let why = found["huge"]
        .as_ref()
        .expect_err("a time no one can count holds its project");
    assert!(why.contains("ci.fast.too_long"), "{why}");
}

// A declaration that names a variable the flows give every agent's program (`environment` of `agents/refused.toml`) holds
// its project, as it does for any variable the engine owns, saying where it is written: the engine's value comes last of
// all, so a declared one would say what is not so. The reference is the declaration's own rules (`[environment]` names no
// variable the engine gives every round itself). Two git repositories: about 0.2 s alone; the one test that the engine
// reads the flows' variables, not only a fixed list, as it checks a declaration, which the unit test of the check with
// the names handed to it cannot show.
#[test]
fn a_declaration_that_names_the_variable_the_flows_give_every_agents_program_holds_its_project() {
    let dir = tempfile::tempdir().expect("a directory");
    let good = base();
    let named = good.replace(
        "RUSTUP_AUTO_INSTALL = \"0\"",
        "RUSTUP_AUTO_INSTALL = \"0\"\nGIT_ALLOW_PROTOCOL = \"always\"",
    );
    assert_ne!(named, good, "the declaration names the variable that is added");
    let projects = vec![("good", good.into_bytes()), ("named", named.into_bytes())];
    let (found, faults) = found(dir.path(), &projects);
    assert_eq!(faults, Vec::<String>::new());
    assert!(found["good"].is_ok(), "{:?}", found["good"].as_ref().err());
    let why = found["named"].as_ref().expect_err("a declaration naming it is held");
    assert!(
        why.contains("wf-agents.toml [environment]: GIT_ALLOW_PROTOCOL is the engine's own"),
        "{why}"
    );
}

// The repository declares a command for each lock file CI reads strictly, and the command for `Cargo.lock`, run on a
// workspace that has no lock, writes one that holds each crate: cargo itself, not the engine's earlier output, is what
// says it. The crates depend on each other by path, so that nothing is fetched.
#[test]
fn the_repository_declares_a_command_for_each_of_its_lock_files_and_the_cargo_one_writes_the_lock() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let beside = flow::agents::read(&flows()).expect("what is written beside the flows is read");
    let text = std::fs::read_to_string(root.join("wf-agents.toml")).expect("the declaration is read");
    let declaration = flow::agents::Declaration::read(&text, "wf-agents.toml", &beside).expect("it is read");
    let files: Vec<&str> = (declaration.lock.iter())
        .flat_map(|entry| entry.files.iter().map(String::as_str))
        .collect();
    assert_eq!(files, ["Cargo.lock", "client/package-lock.json"]);
    for file in &files {
        assert!(root.join(file).is_file(), "{file} is a file of the repository");
    }
    let dir = tempfile::tempdir().unwrap();
    let write = |path: &str, text: &str| {
        let path = dir.path().join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    };
    write(
        "Cargo.toml",
        "[workspace]\nmembers = [\"a\", \"b\"]\nresolver = \"3\"\n",
    );
    write(
        "a/Cargo.toml",
        "[package]\nname = \"a\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\n[dependencies]\nb = { path = \"../b\" }\n",
    );
    write(
        "b/Cargo.toml",
        "[package]\nname = \"b\"\nversion = \"0.1.0\"\nedition = \"2024\"\n",
    );
    write("a/src/lib.rs", "");
    write("b/src/lib.rs", "");
    let ran = std::process::Command::new("sh")
        .arg("-c")
        .arg(&declaration.lock[0].command)
        .current_dir(dir.path())
        .output()
        .expect("the shell runs");
    assert!(
        ran.status.success(),
        "{}: {}",
        declaration.lock[0].command,
        String::from_utf8_lossy(&ran.stderr)
    );
    let lock = std::fs::read_to_string(dir.path().join("Cargo.lock")).expect("the command wrote the lock");
    assert!(lock.contains("name = \"a\"") && lock.contains("name = \"b\""), "{lock}");
}
