//! The project's repository a test's loop works on: made once for its content, and copied for each test.

use std::path::Path;

use crate::real::git_in;

/// Makes a project's repository at `repo`, on its main branch, with a greeting, the project's files and its
/// declaration: this repository's own, less its table of nightly workflows, with `check` as the command that checks a
/// project hosted in its local repository.
///
/// It is a copy of one [`make_repository`] made once for its content, in the build's directory of files the tests keep
/// (`CARGO_TARGET_TMPDIR`), where the next test's process finds it: making one takes seven runs of git, a copy one. The
/// name of the one made is a hash of what it is made from: the declaration as it is written, which holds `check`, the
/// name of the file it is written to, and the source of this file, which holds every other text and every step of
/// git, so that a change of any of them makes another one, and a change of the rest of the tests makes none. The
/// copy's index is brought up to date with its files, which are new files to the system, as git would find them
/// anyway.
pub fn made_repository(repo: &Path, check: &str) {
    use std::hash::{Hash, Hasher};
    let declared = declared(check);
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    (
        declared.as_str(),
        flow::agents::DECLARATION,
        include_str!("repository.rs"),
    )
        .hash(&mut hasher);
    let made = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("real-repository-{:016x}", hasher.finish()));
    if !made.is_dir() {
        let tests = made.parent().expect("the directory of the tests' files");
        std::fs::create_dir_all(tests).expect("the directory of the tests' files is made");
        let making = tempfile::tempdir_in(tests).expect("a directory to make it in");
        let repository = making.path().join("repository");
        make_repository(&repository, &declared);
        // Made whole under another name and then named at once, so that a test finds it whole or not at all.
        if let Err(e) = std::fs::rename(&repository, &made) {
            // A test in another process made it first, under the same name, from the same content.
            assert!(made.is_dir(), "{} cannot be named: {e}", made.display());
        }
    }
    copied(&made, repo);
    git_in(repo, &["update-index", "-q", "--refresh"]);
}

/// Copies the directory and everything in it to `to`, which it makes; a repository made holds only files and
/// directories.
fn copied(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).expect("the directory is made");
    for entry in std::fs::read_dir(from).expect("the directory is read") {
        let entry = entry.expect("an entry of the directory");
        let (from, to) = (entry.path(), to.join(entry.file_name()));
        let kind = entry.file_type().expect("the entry's kind");
        if kind.is_dir() {
            copied(&from, &to);
        } else {
            assert!(kind.is_file(), "{} is neither a file nor a directory", from.display());
            std::fs::copy(&from, &to).expect("the file is copied");
        }
    }
}

/// The declaration of the tests' project: this repository's own, less its nightly workflows and its
/// ceilings, with `check` as the command that checks a project hosted in its local repository.
fn declared(check: &str) -> String {
    let declaration = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../")
        .join(flow::agents::DECLARATION);
    // The variable the repository's declaration gives every round's command line is given another value here, so that
    // a round that is given the value the declaration names is told from one given a value the engine wrote itself.
    let text = std::fs::read_to_string(declaration).expect("the repository's declaration is read");
    // Less its table of nightly workflows, which a project hosted in its local repository cannot have: it has no
    // schedule to read, and less its ceilings, so that a change of the guide is asked about as of any protected file.
    let own = test_support::without_tables(&text, &["[ci.nightly]", "[protected.ceilings]"]);
    let named = own.replace(
        "RUSTUP_AUTO_INSTALL = \"0\"",
        &format!("RUSTUP_AUTO_INSTALL = \"{DECLARED_VARIABLE}\""),
    );
    assert_ne!(named, own, "the declaration names RUSTUP_AUTO_INSTALL");
    let check = toml::Value::String(check.to_string());
    format!("{named}\n[local]\ncheck = {check}\n")
}

/// Makes the repository [`made_repository`] copies, with this declaration.
fn make_repository(repo: &Path, declared: &str) {
    std::fs::create_dir_all(repo).unwrap();
    git_in(repo, &["init", "-q", "-b", "main"]);
    // The identity of the tests' commits, and no signing, written as `git config` writes the three keys: one write in
    // place of a program for each key.
    let mut config = (std::fs::OpenOptions::new().append(true))
        .open(repo.join(".git/config"))
        .expect("the repository's config opens");
    std::io::Write::write_all(
        &mut config,
        b"[user]\n\tname = Tester\n\temail = tester@example.com\n[commit]\n\tgpgsign = false\n",
    )
    .expect("the repository's config is written");
    std::fs::write(repo.join("greeting.txt"), "Hello.\n").unwrap();
    // The project's files every line's system prompt holds, where its declaration names them.
    std::fs::create_dir_all(repo.join("design")).unwrap();
    for (path, text) in PROJECT_FILES {
        std::fs::write(repo.join(path), text).unwrap();
    }
    std::fs::write(repo.join(flow::agents::DECLARATION), declared).expect("the declaration is written");
    git_in(repo, &["add", "."]);
    git_in(repo, &["commit", "-q", "-m", "Greet"]);
    std::fs::write(repo.join("design/readme.md"), "The tree.\n").unwrap();
    git_in(repo, &["add", "design/readme.md"]);
    git_in(repo, &["commit", "-q", "-m", "Design"]);
}

/// The value the test repository's declaration gives `RUSTUP_AUTO_INSTALL`, which is no value the engine gives it.
pub const DECLARED_VARIABLE: &str = "declared-in-the-test-repository";

/// The project's guide and constitution, by their paths in the test repository, which its declaration names, with
/// their texts.
pub const PROJECT_FILES: [(&str, &str); 2] = [
    ("AGENTS.md", "# The test project\n\nWhat its agents need to know.\n"),
    ("design/constitution.md", "# Its constitution\n"),
];
