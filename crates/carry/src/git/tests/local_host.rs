//! The local host's `run_tests` against a repository made for each test: the command it runs is run on a checkout of a
//! commit of its own, beside the work's worktree, which is taken away however the call ends. The reference for each
//! test is named in its comment; the behaviour of git is the one `git help` documents for the command named there.

use std::time::Duration;

use decide::HaltId;
use flow::agents::Tool;
use tokio::sync::Mutex;

use super::{Repo, WORK, commit, run};
use crate::git::{self, Place};
use crate::held::{Held, Stop};
use crate::host::{Asking, Branch, Host, Local, Named};

/// The local host as the installation makes it, with the words of this repository's file of the tool.
fn local(repo: &Repo) -> Local {
    let text = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../flow/agents/tools/run_tests.toml"
    ));
    let tool: Tool = toml::from_str(text).expect("the file of run_tests reads");
    Local::new(repo.project.clone(), repo.check.clone()).saying(Some(&tool))
}

fn branch(place: &Place) -> Branch<'_> {
    Branch {
        work: WORK,
        item: store::ItemNumber(36),
        title: "Greet the user",
        about: "",
        place,
        continues: None,
    }
}

/// What the host says of call `id` that names this, with this lock of the repository.
async fn said_under(host: &Local, repo: &Repo, id: u64, named: &Named, repository: &Mutex<()>) -> String {
    let place = repo.place(WORK);
    (host.run_tests(
        &branch(&place),
        named,
        Asking::Call(HaltId(id)),
        repository,
        &mut Stop::never(),
    ))
    .await
    .expect("it runs")
    .expect("nothing stopped it")
}

async fn said(host: &Local, repo: &Repo, id: u64, named: &Named) -> String {
    said_under(host, repo, id, named, &Mutex::new(())).await
}

/// How many worktrees the repository names, its own among them, as `git worktree list` gives them.
fn worktrees(repo: &Repo) -> usize {
    run(&repo.project.repo, &["worktree", "list", "--porcelain"])
        .lines()
        .filter(|l| l.starts_with("worktree "))
        .count()
}

/// Naming a commit that is not the branch's last.
fn on(commit: &str) -> Named {
    Named {
        commit: Some(commit.to_string()),
        ..Named::default()
    }
}

// The command's own failure is the call's result, and the checkout it ran on is taken away all the same: a checkout
// left by a call whose command failed would stay in the repository as a worktree no one names. Reference:
// `git worktree list` (the repository names no worktree but its own and the work's) and the directory's absence.
// A call that names no commit first looks at what the worktree holds uncommitted, which runs the clean filter the
// configuration names on a tracked file whose time changed; here a merge is under way in the worktree, where the look
// at whether the branch merges stands aside. The configuration is refused before the look, and the filter does not run.
#[tokio::test]
async fn a_filter_refuses_the_call_before_the_worktree_is_looked_at() {
    let repo = Repo::new("true");
    let place = repo.place(WORK);
    git::start(&repo.project, &place, "main", "main").await.unwrap();
    commit(&place.dir, "farewell.txt", "Bye.\n");
    commit(&repo.project.repo, "weather.txt", "Sunny.\n");
    run(&place.dir, &["merge", "-q", "--no-commit", "--no-ff", "main"]);
    let (program, marked) = (repo.data.join("clean"), repo.data.join("clean-ran"));
    crate::git::tests::marking(&program, &marked);
    crate::git::tests::filtering(&repo.project.repo, &program, &place.dir.join("greeting.txt"));
    let host = local(&repo);
    let (on, named, lock, mut stop) = (branch(&place), Named::default(), Mutex::new(()), Stop::never());
    let ran = host.run_tests(&on, &named, Asking::Call(HaltId(1)), &lock, &mut stop);
    let refused = ran.await.expect_err("the call is refused");
    assert!(refused.why.contains("filter.x.clean"), "{refused}");
    assert!(!marked.exists(), "the clean filter was run");
}

#[tokio::test]
async fn a_command_that_fails_is_said_and_its_checkout_is_taken_away() {
    let repo = Repo::new("echo said-by-the-command; exit 3");
    let started = git::start(&repo.project, &repo.place(WORK), "main", "main")
        .await
        .unwrap();
    commit(&started.place.dir, "first.txt", "One.\n");
    let said = said(&local(&repo), &repo, 1, &Named::default()).await;
    assert!(said.contains("said-by-the-command"), "{said}");
    assert!(
        said.contains("failed") && !said.contains("passed"),
        "the result says the command failed: {said}"
    );
    assert!(!git::checking_of(&started.place, "call-1").exists());
    assert_eq!(worktrees(&repo), 2, "the repository's and the work's");
}

// A commit git does not know, and a name git would read as an option, refuse the call before anything is made: the
// command is not run, no checkout is left, and the refusal says nothing of a push, which this host has none of.
// Reference: `git rev-parse --verify` fails for a name that is no commit.
#[tokio::test]
async fn a_name_that_is_no_commit_refuses_the_call_and_runs_nothing_and_leaves_nothing() {
    let marks = tempfile::tempdir().unwrap();
    let ran = marks.path().join("ran");
    let repo = Repo::new(&format!("touch {}", ran.display()));
    let started = git::start(&repo.project, &repo.place(WORK), "main", "main")
        .await
        .unwrap();
    commit(&started.place.dir, "first.txt", "One.\n");
    for (call, name) in [(1, "no-such-commit"), (2, "--help"), (3, "greeting.txt")] {
        let said = said(&local(&repo), &repo, call, &on(name)).await;
        assert!(
            said.starts_with("Nothing was run: git finds no commit"),
            "{name}: {said}"
        );
        assert!(!said.contains("pushed"), "{name}: {said}");
        assert!(!ran.exists(), "{name}: the command ran");
        assert!(!git::checking_of(&started.place, &format!("call-{call}")).exists());
    }
    assert_eq!(worktrees(&repo), 2);
}

// A merge begun and not committed in the worktree refuses the call where no commit is named, as it does on GitHub: the
// worktree's last commit is not what the agent has in front of it. Where a commit is named, the worktree is of no
// concern. Reference: `git merge` leaves `MERGE_HEAD` in a conflict, which is what `git status` reports.
#[tokio::test]
async fn a_merge_not_committed_refuses_the_call_unless_a_commit_is_named() {
    let marks = tempfile::tempdir().unwrap();
    let ran = marks.path().join("ran");
    let repo = Repo::new(&format!("touch {}", ran.display()));
    let started = git::start(&repo.project, &repo.place(WORK), "main", "main")
        .await
        .unwrap();
    let dir = &started.place.dir;
    let first = commit(dir, "clash.txt", "Work.\n");
    commit(&repo.project.repo, "clash.txt", "Main.\n");
    let merged = std::process::Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(["merge", "--no-edit", "main"])
        .output()
        .expect("git runs");
    assert!(!merged.status.success(), "the merge conflicts");
    let host = local(&repo);
    let said_first = said(&host, &repo, 1, &Named::default()).await;
    assert!(said_first.starts_with("A merge is under way"), "{said_first}");
    assert!(said_first.contains("clash.txt"), "{said_first}");
    assert!(!ran.exists(), "the command ran under a merge");
    let named = said(&host, &repo, 2, &on(&first)).await;
    assert!(named.contains("passed"), "a named commit runs: {named}");
    assert!(ran.exists());
}

// A name outside ASCII is said as it is written in what the call tells the agent of its worktree: the file not tracked,
// and a change not committed. Reference: git's `core.quotepath`, which quotes such a name as an escape of its bytes
// unless it is turned off, and the file's own name.
#[tokio::test]
async fn names_outside_ascii_are_said_as_written_in_what_a_call_tells_of_the_worktree() {
    let repo = Repo::new("true");
    let started = git::start(&repo.project, &repo.place(WORK), "main", "main")
        .await
        .unwrap();
    let dir = &started.place.dir;
    commit(dir, "问好.txt", "Hello.\n");
    std::fs::write(dir.join("笔记.txt"), "Notes.\n").unwrap();
    let host = local(&repo);
    let untracked = said(&host, &repo, 1, &Named::default()).await;
    assert!(
        untracked.contains("笔记.txt") && !untracked.contains("\\3"),
        "{untracked}"
    );
    std::fs::write(dir.join("问好.txt"), "Hello, there.\n").unwrap();
    let changed = said(&host, &repo, 2, &Named::default()).await;
    assert!(changed.contains("问好.txt") && !changed.contains("\\3"), "{changed}");
}

// A call withdrawn while its command runs stops the command and takes its checkout away, and gives no result.
// Reference: the checkout's directory and `git worktree list`.
#[tokio::test]
async fn a_call_withdrawn_while_its_command_runs_takes_its_checkout_away() {
    let marks = tempfile::tempdir().unwrap();
    let began = marks.path().join("began");
    let repo = Repo::new(&format!("touch {}; sleep 30", began.display()));
    let started = git::start(&repo.project, &repo.place(WORK), "main", "main")
        .await
        .unwrap();
    commit(&started.place.dir, "first.txt", "One.\n");
    let host = local(&repo);
    let place = repo.place(WORK);
    let held: Held<u8, ()> = Held::new();
    let mut stop = held.hold(1, ()).expect("held");
    let lock = Mutex::new(());
    let at = std::time::Instant::now();
    let (on_branch, named) = (branch(&place), Named::default());
    let running = host.run_tests(&on_branch, &named, Asking::Call(HaltId(1)), &lock, &mut stop);
    let withdrawing = async {
        tokio::time::timeout(Duration::from_secs(20), async {
            while !began.exists() {
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
        })
        .await
        .expect("the command began");
        assert!(held.stop(1, ()).is_none(), "what runs it is told to stop");
    };
    let (result, ()) = tokio::join!(running, withdrawing);
    assert!(result.expect("it ends").is_none(), "a withdrawn call has no result");
    assert!(at.elapsed() < Duration::from_secs(25), "the command was stopped");
    assert!(!git::checking_of(&started.place, "call-1").exists());
    assert_eq!(worktrees(&repo), 2);
    assert!(lock.try_lock().is_ok(), "the lock was let go");
}

// A checkout a stopped engine left at a call's place, with a file of its own in it, is taken away before the call asked
// again makes its own, and what was left is not seen by the command. Reference: `git worktree add` refuses a directory
// that exists, so a call that did not take it away first would fail.
#[tokio::test]
async fn a_call_asked_again_does_not_see_what_the_stopped_one_left_in_its_checkout() {
    let repo = Repo::new("ls");
    let started = git::start(&repo.project, &repo.place(WORK), "main", "main")
        .await
        .unwrap();
    let first = commit(&started.place.dir, "first.txt", "One.\n");
    let left = git::checking_of(&started.place, "call-1");
    run(
        &repo.project.repo,
        &["worktree", "add", "--detach", &left.display().to_string(), &first],
    );
    std::fs::write(left.join("stray.txt"), "left by a stopped engine\n").unwrap();
    let said = said(&local(&repo), &repo, 1, &Named::default()).await;
    assert!(said.contains("passed") && said.contains("first.txt"), "{said}");
    assert!(!said.contains("stray.txt"), "{said}");
    assert!(!left.exists());
    assert_eq!(worktrees(&repo), 2);
}

// A name that is an annotated tag is the commit it points to, as git names it: the command runs on that commit and not
// on the branch's last, and the commit the call says it ran is the commit, not the tag's own object, which `git worktree
// add` would peel by itself and so shows nothing. Reference: `git rev-parse <tag>^{commit}`, and `git rev-parse <tag>`
// for the object the tag is.
#[tokio::test]
async fn an_annotated_tag_named_runs_the_commit_it_points_to() {
    let repo = Repo::new("ls");
    let started = git::start(&repo.project, &repo.place(WORK), "main", "main")
        .await
        .unwrap();
    let dir = &started.place.dir;
    let first = commit(dir, "first.txt", "One.\n");
    run(dir, &["tag", "-a", "v1", "-m", "The first.", &first]);
    commit(dir, "second.txt", "Two.\n");
    assert_ne!(run(dir, &["rev-parse", "v1"]), first, "the tag is an object of its own");
    let (to, mut came) = tokio::sync::mpsc::unbounded_channel();
    let reply = service::CallReply::new(WORK, HaltId(1), to);
    let mut stop = Stop::never().hosting(reply.hosting());
    let place = repo.place(WORK);
    let (on_branch, named) = (branch(&place), on("v1"));
    let said = (local(&repo).run_tests(&on_branch, &named, Asking::Call(HaltId(1)), &Mutex::new(()), &mut stop))
        .await
        .expect("it runs")
        .expect("nothing stopped it");
    assert!(said.contains("first.txt") && !said.contains("second.txt"), "{said}");
    let mut ran = Vec::new();
    while let Ok(message) = came.try_recv() {
        if let service::Message::Happened {
            event: engine::Event::Timed { reading },
            ..
        } = message
        {
            ran.push(reading.commit);
        }
    }
    assert_eq!(ran, [first], "the commit said to have run is the one the tag points to");
}

// The work's end takes away the checkouts of calls the engine left, and only those: a directory beside the worktree
// that carries the same prefix but is no worktree of the repository, and a link, are not the engine's, and stay as they
// are, as every other act leaves what it did not make.
#[tokio::test]
async fn the_works_end_leaves_what_is_beside_the_worktree_and_is_no_checkout_of_a_call() {
    let repo = Repo::new("true");
    let started = git::start(&repo.project, &repo.place(WORK), "main", "main")
        .await
        .unwrap();
    let made = git::checking_of(&started.place, "call-9");
    run(
        &repo.project.repo,
        &["worktree", "add", "--detach", &made.display().to_string(), "main"],
    );
    let prefix = git::checking_of(&started.place, "");
    let plain = prefix.with_file_name(format!("{}notes", prefix.file_name().unwrap().to_string_lossy()));
    std::fs::create_dir_all(&plain).unwrap();
    std::fs::write(plain.join("mine.txt"), "Not the engine's.\n").unwrap();
    let elsewhere = tempfile::tempdir().unwrap();
    std::fs::write(elsewhere.path().join("other.txt"), "Another's.\n").unwrap();
    let link = prefix.with_file_name(format!("{}link", prefix.file_name().unwrap().to_string_lossy()));
    std::os::unix::fs::symlink(elsewhere.path(), &link).unwrap();
    git::remove(&repo.project, &started.place).await.unwrap();
    assert!(!made.exists() && !started.place.dir.exists());
    assert!(
        plain.join("mine.txt").is_file(),
        "a directory that is no worktree is left"
    );
    assert!(
        elsewhere.path().join("other.txt").is_file(),
        "what a link leads to is left"
    );
    assert!(link.exists(), "the link is left");
}
