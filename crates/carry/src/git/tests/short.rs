//! The git the engine waits for in a thread: it is given a group of its own, and ends with git, not with its pipes.

use std::path::Path;
use std::time::{Duration, Instant};

use super::{Repo, commit};
use crate::git::{blocking, blocking_found};
use crate::programs::Git;

/// Whether the process still runs, as `ps` says: one that has ended and is not yet reaped does not.
fn runs(process: u32) -> bool {
    let said = std::process::Command::new("ps")
        .args(["-o", "stat=", "-p", &process.to_string()])
        .output()
        .expect("ps runs");
    let stat = String::from_utf8_lossy(&said.stdout);
    !stat.trim().is_empty() && !stat.trim().starts_with('Z')
}

/// Whether the process is gone within ten seconds; it is killed where it is not.
fn gone(process: u32) -> bool {
    let began = Instant::now();
    while runs(process) {
        if began.elapsed() > Duration::from_secs(10) {
            // default: the process is only killed so that a failed test leaves none behind.
            let _ = std::process::Command::new("kill")
                .args(["-s", "KILL", &process.to_string()])
                .status();
            return false;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    true
}

/// The number the file says, which a command a test runs writes as it begins.
fn number(file: &Path) -> u32 {
    std::fs::read_to_string(file)
        .expect("the command said its process")
        .trim()
        .parse()
        .expect("a process number")
}

// A git that ends leaving a process holding its pipes, as an alias of a shell command may, is given at git's end with
// what it printed, and what it left is stopped: the end of its pipes is not waited for to the limit. Fails where the
// output is read to the end of the pipes, which the process left holds for thirty seconds, or where it is left running.
#[test]
fn a_git_read_in_a_thread_that_leaves_a_process_holding_its_pipes_is_given_at_its_end_and_what_it_left_is_stopped() {
    let repo = Repo::new("true");
    let left = repo.data.join("left");
    let alias = format!("alias.leave=!sleep 30 & echo $! > '{}'; echo printed", left.display());
    let began = Instant::now();
    let said = blocking(Git::Read, &repo.project.repo, &["-c", &alias, "leave"]).expect("git runs");
    let took = began.elapsed();
    let left = number(&left);
    let stopped = gone(left);
    assert!(said.status.success(), "{said:?}");
    assert_eq!(String::from_utf8_lossy(&said.stdout), "printed\n");
    assert!(took < Duration::from_secs(10), "git was waited for {took:?}");
    assert!(stopped, "what git left runs on after it ended");
}

// The objects of a name are read with one git, given the names on its input, and a name that names none is none; a name
// git would read as two is refused before git is started. Fails where a name is read as another, or where a name that
// holds a line break is given to git.
#[test]
fn the_objects_of_names_are_read_by_one_git_run_in_a_thread() {
    let repo = Repo::new("true");
    commit(&repo.project.repo, "short.txt", "some text\n");
    let found = blocking_found(
        Git::Read,
        &repo.project.repo,
        &["HEAD:short.txt", "HEAD:none.txt", "HEAD^{commit}"],
    )
    .expect("the objects are read");
    let [blob, missing, head] = <[_; 3]>::try_from(found).expect("an object or none for each name");
    let blob = blob.expect("the file is there");
    assert_eq!(
        (blob.kind.as_str(), blob.content.as_slice()),
        ("blob", &b"some text\n"[..])
    );
    assert!(missing.is_none());
    assert_eq!(head.expect("the commit is there").kind, "commit");
    let refused = blocking_found(Git::Read, &repo.project.repo, &["HEAD\nHEAD"]).expect_err("a line break");
    assert!(refused.contains("holds a line break"), "{refused}");
}
