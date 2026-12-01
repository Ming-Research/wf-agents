//! The guard of where git is started: the engine starts git from one place, `build` in `crates/carry/src/git.rs`,
//! which gives every command the settings that stop what a repository's configuration names from running
//! (`carry::git::SAFE`) and an environment of only what is kept. A source that starts git by itself would give a
//! program that an agent wrote into the repository's configuration the engine's own environment to run in.
//!
//! It reads each Rust source that is no test by the scan of the guard of names ([`crate::names::rust_sources`]) and
//! counts the string literals that are the program's name: `git`, or a path that ends in `/git`. It fails unless there
//! is one, in `crates/carry/src/git.rs`. The name is written there once, in `build`, so that one place of the name is
//! every start of git going through `build`; a second place, or the name written elsewhere, is a git that is not.
//!
//! Its limit: only a start of git by its name is found. Git named inside a longer text, as in `sh -c "git status"`, is
//! not, nor is a name put together at run time; the shells the engine starts run the project's declared commands, which
//! are the project's own.

use std::path::{Path, PathBuf};

use crate::names::{Scanned, Scanner, root, rust_sources};

/// The file that holds the one start of git.
const WHERE: &str = "crates/carry/src/git.rs";

/// Whether the text names the program git: `git` whole, or a path that ends in `/git`.
fn is_git(text: &str) -> bool {
    text == "git" || text.ends_with("/git")
}

/// The place of each literal of the sources that names git, as `path:line`, in order.
fn starts(sources: &[(PathBuf, Scanned)], root: &Path) -> Vec<String> {
    let mut found = Vec::new();
    for (path, scanned) in sources {
        let at = path.strip_prefix(root).unwrap_or(path).display().to_string();
        for literal in scanned.literals.iter().filter(|l| is_git(&l.text)) {
            found.push(format!("{at}:{}", literal.line));
        }
    }
    found
}

#[test]
fn git_is_started_from_one_place_which_gives_every_command_its_settings() {
    let root = root();
    let sources = rust_sources();
    assert!(sources.len() > 100, "the sources are read: {}", sources.len());
    let found = starts(&sources, &root);
    assert!(
        found.len() == 1 && found[0].starts_with(&format!("{WHERE}:")),
        "git is started from {} places, and it is to be one, `build` in {WHERE}, which gives every command of the \
         engine's the settings that stop what a repository's configuration names from running and an environment of \
         only what is kept. Start git by `carry::git` (`said`, `git`, `blocking_text`), not by its name:\n{}",
        found.len(),
        found.join("\n")
    );
}

/// The places of the sources given, as the guard counts them, with each source in a file of its own.
fn counted(files: &[(&str, &str)]) -> Vec<String> {
    let sources: Vec<(PathBuf, Scanned)> = files
        .iter()
        .map(|(path, text)| (PathBuf::from(path), Scanner::scan(text, true)))
        .collect();
    starts(&sources, Path::new(""))
}

#[test]
fn a_start_of_git_by_its_name_is_found_however_the_code_writes_it() {
    for source in [
        r#"fn f() { std::process::Command::new("git"); }"#,
        r#"fn f() { crate::programs::command("git"); }"#,
        r#"fn f() { let program = "git"; run(program); }"#,
        r#"fn f() { run(vec!["git", "status"]); }"#,
        r#"fn f() { run(r"/usr/bin/git"); }"#,
        r##"fn f() { run(r#"git"#); }"##,
        r#"fn f() { run(b"git"); }"#,
        r#"fn f() { run(std::ffi::OsStr::new("git")); }"#,
    ] {
        assert_eq!(counted(&[("a.rs", source)]), ["a.rs:1"], "{source}");
    }
    let two = "fn f() {}\nfn g() { run(\"git\"); }\nfn h() { run(\"git\"); }\n";
    assert_eq!(counted(&[("b.rs", two)]), ["b.rs:2", "b.rs:3"]);
}

#[test]
fn a_text_that_only_says_git_and_a_test_that_starts_it_are_not_found() {
    for source in [
        r#"fn f() { fail("git cannot be run"); }"#,
        r#"fn f() { run("gitignore"); run("digit"); run("git-lfs"); }"#,
        r#"// run("git") in a comment"#,
        "#[cfg(test)]\nmod tests { fn t() { run(\"git\"); } }\n",
        "#[cfg(test)]\nfn helper() { run(\"git\"); }\n",
    ] {
        assert_eq!(counted(&[("a.rs", source)]), Vec::<String>::new(), "{source}");
    }
}
