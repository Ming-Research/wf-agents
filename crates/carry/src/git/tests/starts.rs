//! How often each operation of the engine's starts each program, by purpose. Every start is made by the entry of
//! `crate::programs`, which tells this module of it as its tests begin ([`record`]), with its purpose, its program and,
//! where its caller gives them, its directory and arguments; a test of each operation does it in a repository made for
//! the test and fails where it starts a purpose another number of times than the number written in the test, saying
//! each start. A change that adds a start to an operation changes that number, where its review sees it.
//!
//! The listing of the process table ([`crate::programs::Purpose::ProcessTable`]) is made on a clock, by a thread of its
//! own while a program of the pace runs, so how many an operation sees depends on how long its programs ran: it is not
//! counted here. The tests of `crate::process` count it, as that purpose's doc says, and the test
//! `a_run_of_a_program_starts_the_programs_counted_and_no_more` there counts what the group stopper's shell starts by
//! itself, which the entry does not see.

use std::collections::BTreeMap;
use std::future::Future;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use tokio::sync::Mutex as Held;

use super::{Repo, WHOSE, WORK, commit, landing, run, write_ignored};
use crate::git::{self, Place};
use crate::host::fake::Fake;
use crate::host::{Asking, Branch, Host, Named, Verdict};
use crate::programs::{Git, Purpose};

/// A start the entry made: its purpose and its program, and, where its caller gives them, its directory and its
/// arguments.
struct Start {
    purpose: &'static str,
    program: String,
    dir: Option<PathBuf>,
    args: String,
}

/// Every start the entry made in this process, in order.
static STARTS: Mutex<Vec<Start>> = Mutex::new(Vec::new());

/// Records a start of the purpose, as the entry tells it ([`crate::programs::tell`]), in the directory and with the
/// arguments where the caller gives them.
fn record(purpose: Purpose<'_>, dir: Option<&Path>, args: &[&str]) {
    let program = purpose.name();
    let mut starts = STARTS.lock().unwrap_or_else(PoisonError::into_inner);
    starts.push(Start {
        purpose: name(purpose),
        program,
        dir: dir.map(Path::to_path_buf),
        // A line break in an argument, as in a commit's message, is shown escaped, so that each start is one line.
        args: args.join(" ").replace('\n', "\\n"),
    });
}

/// The name a start of the purpose is counted by.
fn name(purpose: Purpose<'_>) -> &'static str {
    match purpose {
        Purpose::Git { why: Git::Read } => "git read",
        Purpose::Git { why: Git::Change } => "git change",
        Purpose::Git { why: Git::Remote } => "git remote",
        Purpose::Git { why: Git::Settings } => "git settings",
        Purpose::GitHub(_) => "github",
        Purpose::Direct => "direct",
        Purpose::AppToken(_) => "app token",
        Purpose::AppSigning => "app signing",
        Purpose::Round(_) => "round",
        Purpose::Rehearsal(_) => "rehearsal",
        Purpose::OutsideCheck(_) => "outside check",
        Purpose::OutsideUsage(_) => "outside usage",
        Purpose::Models(_) => "models",
        Purpose::Declared => "declared",
        Purpose::GroupStopper => "group stopper",
        Purpose::ProcessTable(_) => "process table",
        Purpose::ProcessLook(_) => "process look",
        Purpose::WorkingDirectory(_) => "working directory",
        Purpose::Keychain(_) => "keychain",
        Purpose::ZoneOffset => "zone offset",
        Purpose::Unpack => "unpack",
        Purpose::Signing(_) => "signing",
        Purpose::Installed(_) => "installed",
    }
}

/// A start of a program the entry made, as an operation's count says it: its purpose, its program and its arguments.
pub(crate) struct Made {
    purpose: &'static str,
    said: String,
}

/// The starts made so far in a directory under `root`, or in none, but the listings of the process table, in order.
fn under(root: &Path) -> Vec<Made> {
    let starts = STARTS.lock().unwrap_or_else(PoisonError::into_inner);
    (starts.iter())
        .filter(|start| start.purpose != "process table")
        .filter(|start| start.dir.as_ref().is_none_or(|dir| dir.starts_with(root)))
        .map(|start| Made {
            purpose: start.purpose,
            said: format!("{}: {} {}", start.purpose, start.program, start.args),
        })
        .collect()
}

/// What the operation gives, and the starts of programs it made in the repository's directory or beside it, or in no
/// directory: only the test that made the repository works there, so the starts of git of the tests that run beside it
/// are not among them, and each test runs in a process of its own.
pub(crate) async fn counted<T>(repo: &Repo, operation: impl Future<Output = T>) -> (T, Vec<Made>) {
    let root = repo
        .project
        .repo
        .parent()
        .expect("the repository is in the test's directory");
    counted_under(root, operation).await
}

/// As [`counted`], of the starts made in a directory under `root`, or in none.
pub(crate) async fn counted_under<T>(root: &Path, operation: impl Future<Output = T>) -> (T, Vec<Made>) {
    crate::programs::tell(record);
    let before = under(root).len();
    let made = operation.await;
    (made, under(root).split_off(before))
}

/// Fails where the operation started any purpose another number of times than `times` says, a purpose it does not
/// name none, saying each start.
#[track_caller]
pub(crate) fn made(starts: &[Made], times: &[(&str, usize)]) {
    let mut found: BTreeMap<&str, usize> = BTreeMap::new();
    for start in starts {
        *found.entry(start.purpose).or_default() += 1;
    }
    let wanted: BTreeMap<&str, usize> = (times.iter().copied()).filter(|(_, times)| *times > 0).collect();
    let said: Vec<&str> = starts.iter().map(|start| start.said.as_str()).collect();
    assert!(
        found == wanted,
        "the programs were started {found:?} times by purpose, not {wanted:?}:\n{}",
        said.join("\n")
    );
}

fn branch(place: &Place) -> Branch<'_> {
    Branch {
        work: WORK,
        item: store::ItemNumber(36),
        title: "Greet the user",
        about: "",
        place,
        continues: None,
        batch: false,
    }
}

/// The work started in the repository, with a commit of its own on its branch, and main moved on with a commit of its
/// own: main's head.
async fn begun(repo: &Repo) -> String {
    git::start(&repo.project, &repo.place(WORK), "main", "main", ())
        .await
        .expect("the work starts");
    commit(&repo.place(WORK).dir, "farewell.txt", "Bye.\n");
    commit(&repo.project.repo, "weather.txt", "Sunny.\n")
}

#[tokio::test]
async fn the_start_of_a_new_work() {
    let repo = Repo::new("true");
    let main = run(&repo.project.repo, &["rev-parse", "main"]);
    let place = repo.place(WORK);
    let (started, starts) = counted(
        &repo,
        crate::acts::start(
            &repo.project,
            &Fake::new(&main),
            &branch(&place),
            &Held::new(()),
            &crate::held::Stop::never(),
        ),
    )
    .await;
    started.expect("the work starts");
    // The writing of the files and the unlocking after it are the engine's own starts, so that they run without the
    // repository: git's add starts the writing itself, so the unlocking is the one program more.
    made(&starts, &[("git read", 4), ("git change", 4)]);
}

#[tokio::test]
async fn the_start_of_a_work_given_again() {
    let repo = Repo::new("true");
    let main = run(&repo.project.repo, &["rev-parse", "main"]);
    let place = repo.place(WORK);
    let host = Fake::new(&main);
    crate::acts::start(
        &repo.project,
        &host,
        &branch(&place),
        &Held::new(()),
        &crate::held::Stop::never(),
    )
    .await
    .expect("the work starts");
    let (started, starts) = counted(
        &repo,
        crate::acts::start(
            &repo.project,
            &host,
            &branch(&place),
            &Held::new(()),
            &crate::held::Stop::never(),
        ),
    )
    .await;
    started.expect("the work starts again");
    made(&starts, &[("git read", 8)]);
}

/// The directory of a new work that follows main, made by `place`: the repository's configuration, read before the
/// host's read of main's head and again just before the directory is made, since making it runs the filters the
/// configuration names; the repository's worktrees listed, to find one whose add was cut, which git would refuse a new
/// one beside; the repository's worktrees pruned, as for a work's start, since one whose directory was taken
/// away is still named and would refuse a new one there; and the worktree made, on no branch. A worktree's files, its
/// index and its entry in the repository are git's to write, so git makes it. A work's start makes the same starts but
/// the read of whether its branch is made already, as a work that follows main has no branch.
#[tokio::test]
async fn the_place_of_a_new_work_that_follows_main() {
    let repo = Repo::new("true");
    let main = run(&repo.project.repo, &["rev-parse", "main"]);
    let place = repo.place(WORK);
    let (placed, starts) = counted(
        &repo,
        crate::acts::make_place(
            &repo.project,
            &Fake::new(&main),
            &place,
            &Held::new(()),
            &crate::held::Stop::never(),
        ),
    )
    .await;
    placed.expect("the directory is made");
    // The writing and the unlocking are started as a work's start starts them.
    made(&starts, &[("git read", 3), ("git change", 4)]);
}

/// The `place` of a work that follows main given again after a stop, its directory made: the configuration, read in
/// the repository and in the directory, before the host's read and again; then one read of the commit the directory
/// holds and of whether it is on a branch, which only git can say of a worktree, and nothing made.
#[tokio::test]
async fn the_place_of_a_work_that_follows_main_given_again() {
    let repo = Repo::new("true");
    let main = run(&repo.project.repo, &["rev-parse", "main"]);
    let place = repo.place(WORK);
    let host = Fake::new(&main);
    crate::acts::make_place(
        &repo.project,
        &host,
        &place,
        &Held::new(()),
        &crate::held::Stop::never(),
    )
    .await
    .expect("the directory is made");
    let (placed, starts) = counted(
        &repo,
        crate::acts::make_place(
            &repo.project,
            &host,
            &place,
            &Held::new(()),
            &crate::held::Stop::never(),
        ),
    )
    .await;
    placed.expect("the directory is taken");
    made(&starts, &[("git read", 6)]);
}

/// The directory of a work that follows main moved to main's new head before a run of a cell on a line that follows
/// main: the configuration, read in the repository and in the directory, since a checkout runs the filters it names,
/// and the checkout, on no branch, which only git can make of a worktree's files and index. Main's head is read from
/// the work's records and where the directory stands from what the engine kept beside it, so neither starts git; and
/// where the directory stands at main's head already, nothing is started. The round's first read of the design tree at
/// the new head follows, one start, as after main is taken into a branch.
#[tokio::test]
async fn the_move_of_a_directory_that_follows_main() {
    let repo = Repo::new("true");
    let main = run(&repo.project.repo, &["rev-parse", "main"]);
    let place = repo.place(WORK);
    crate::acts::make_place(
        &repo.project,
        &Fake::new(&main),
        &place,
        &Held::new(()),
        &crate::held::Stop::never(),
    )
    .await
    .expect("the directory is made");
    let (stays, starts) = counted(&repo, crate::follows::moved(&repo.project, &place, &main)).await;
    assert_eq!(stays, Ok(false), "main has not moved");
    made(&starts, &[]);
    let moved_to = commit(&repo.project.repo, "weather.txt", "Sunny.\n");
    let (moved, starts) = counted(&repo, crate::follows::moved(&repo.project, &place, &moved_to)).await;
    assert_eq!(moved, Ok(true), "main has moved");
    made(&starts, &[("git read", 2), ("git change", 1)]);
}

/// The check of a work whose branch merges into a main that moved, the work's change holding a protected file, which
/// the owner has not let merge: no commit is made for it to land. The one change is the work's head kept as it is read.
#[tokio::test]
async fn the_check_of_a_change_held_for_the_owner() {
    let repo = Repo::new("true");
    let main = begun(&repo).await;
    let place = repo.place(WORK);
    commit(&place.dir, "AGENTS.md", "Rules.\n");
    let host = Fake::new(&main);
    let (checked, starts) = counted(&repo, checked(&repo, &host, &place)).await;
    let checked = checked.expect("the work is checked").expect("it is not stopped");
    assert!(!checked.made && checked.asks.is_some(), "{checked:?}");
    made(&starts, &[("git read", 14), ("git change", 1)]);
}

/// The check of a work whose branch merges into a main that moved: the commit the merge would land is made and kept,
/// and judged. The changes are the work's head kept as it is read, the commit made and the reference that keeps it.
#[tokio::test]
async fn the_check_that_makes_the_commit_to_land() {
    let repo = Repo::new("true");
    let main = begun(&repo).await;
    let place = repo.place(WORK);
    let host = Fake::new(&main).judges(Ok(Some(Verdict::default())));
    let (checked, starts) = counted(&repo, checked(&repo, &host, &place)).await;
    let checked = checked.expect("the work is checked").expect("it is not stopped");
    assert!(checked.made && checked.failed.is_none(), "{checked:?}");
    made(&starts, &[("git read", 13), ("git change", 3)]);
}

/// The check given again in a later round of its run: the same commit is made again, as the run began at the same time.
#[tokio::test]
async fn the_check_given_again() {
    let repo = Repo::new("true");
    let main = begun(&repo).await;
    let place = repo.place(WORK);
    let passes = || Ok(Some(Verdict::default()));
    let host = Fake::new(&main).judges(passes()).judges(passes());
    let first = checked(&repo, &host, &place).await.expect("the work is checked");
    let (checked, starts) = counted(&repo, checked(&repo, &host, &place)).await;
    let checked = checked.expect("the work is checked").expect("it is not stopped");
    assert_eq!(Some(&checked.commit), first.as_ref().map(|first| &first.commit));
    made(&starts, &[("git read", 13), ("git change", 3)]);
}

/// The check of the work, as a flow with the design tree and the work's head reads its branch, in a project that
/// protects `AGENTS.md`.
async fn checked(repo: &Repo, host: &Fake, place: &Place) -> Result<Option<crate::acts::Checked>, crate::host::Failed> {
    let protecting = crate::acts::Protecting {
        paths: vec!["AGENTS.md".to_string()],
        temporary: Vec::new(),
        texts: Default::default(),
        words: Some(crate::acts::asks().protected),
        hold: None,
        completion_hold: None,
        tree: "design/".to_string(),
        judging: None,
        expected: Vec::new(),
        tests: Vec::new(),
    };
    let work = work::Work::default();
    let tree = crate::acts::words().tree;
    let reading = crate::branch::Reading {
        tree: "design/".to_string(),
        main: host.kept_main(),
        paths: Default::default(),
        identity: Default::default(),
    };
    let mut looking = crate::branch::Looking::tree_and_head(reading);
    let mut gate = crate::acts::Gate {
        branch: &mut looking,
        wrote: &|_, _| {},
        reviewed: None,
        judged: None,
        protecting: &protecting,
        work: &work,
        holds: false,
        tree: &tree,
    };
    let mut stop = crate::held::Stop::never();
    crate::acts::check(
        &repo.project,
        host,
        &branch(place),
        &Held::new(()),
        (
            Asking::Round(decide::RunId(1), 1),
            work::Time(1_765_000_000_000),
            &mut stop,
            &|_, _| false,
        ),
        &crate::acts::words().check,
        &mut gate,
        None,
    )
    .await
}

/// The look at whether a work's branch merges into main, as the branch or main moves.
#[tokio::test]
async fn the_look_at_whether_a_branch_merges() {
    let repo = Repo::new("true");
    begun(&repo).await;
    let place = repo.place(WORK);
    let words = crate::acts::words();
    let (found, starts) = counted(
        &repo,
        crate::acts::mergeable(
            &repo.project,
            &place,
            ("refs/heads/main", &|_| ()),
            &Held::new(()),
            &crate::held::Stop::never(),
            &words.check,
            (&words.tree, "design/"),
        ),
    )
    .await;
    assert_eq!(found.expect("the branch is looked at"), None);
    made(&starts, &[("git read", 6)]);
}

/// The merge of a checked work into main by the local host, with the look at who the commits it brings are by, and the
/// read of main's head after it. Reads besides the move of main ([`MOVE_OF_MAIN`]): the checkout's configuration (2),
/// its branch, its status and its merge state (3) and main's head (1) before it; the first parent of the commit to land
/// (1) and who the commits are by (1); main's head after it (1): 9.
#[tokio::test]
async fn the_merge_on_the_local_host() {
    let repo = Repo::new("true");
    let place = repo.place(WORK);
    git::start(&repo.project, &place, "main", "main", ())
        .await
        .expect("the work starts");
    commit(&place.dir, "farewell.txt", "Bye.\n");
    let checked = landing(&repo).await;
    let host = repo.local();
    let (merged, starts) = counted(
        &repo,
        crate::acts::merge(
            &host,
            &branch(&place),
            Some(&checked),
            &Held::new(()),
            &|| {},
            &mut crate::held::Stop::never(),
        ),
    )
    .await;
    merged.expect("the work merges");
    made(&starts, &move_of_main_with(9));
}

// The move of main by the update that holds the index and the branch, as every move of a checked-out main is made.
// Reads: where the index and the common directory are (2); the checkout's configuration (1); its branch, its status and
// its merge state (3); main's head (1); that the commit holds it (1); the private repository's configuration (1); then,
// with the index and the branch held, the same guard again (1 and 3), the branch's head, the reference it leads to and
// the shared index in one start (1), the head and the files after the write (2): 16. Changes: the private repository,
// the move of its head to the commit the files are at, the held change of the branch, and the write of the owner's
// files: 4. No look at the files Git ignores, and no merge, and no listing of the checkout's untracked files.
const MOVE_OF_MAIN: [(&str, usize); 2] = [("git read", 16), ("git change", 4)];

/// Adds `reads` to the starts a move of main makes.
fn move_of_main_with(reads: usize) -> [(&'static str, usize); 2] {
    [
        ("git read", MOVE_OF_MAIN[0].1 + reads),
        ("git change", MOVE_OF_MAIN[1].1),
    ]
}

// The main a GitHub fetch brought, followed by the local main that a directory holds: the branches of the repository and
// the commits it holds are read first (2), then the move of main.
#[tokio::test]
async fn the_follow_of_a_fetched_main_a_directory_holds() {
    let repo = Repo::new("true");
    let dir = &repo.project.repo;
    run(dir, &["switch", "-q", "-c", "fetched"]);
    let head = commit(dir, "weather.txt", "Sunny.\n");
    run(dir, &["switch", "-q", "main"]);
    let (followed, starts) = counted(&repo, git::follow_main(&repo.project, &head)).await;
    assert_eq!(followed, Ok(git::Followed::Moved));
    made(&starts, &move_of_main_with(2));
}

// The lot the local host lands by one move of main to its last commit: main's head and where the lot's first commit stands
// against it are read first (2), then the move of main.
#[tokio::test]
async fn the_landing_of_a_lot_on_the_local_host() {
    let repo = Repo::new("true");
    let place = repo.place(WORK);
    git::start(&repo.project, &place, "main", "main", ())
        .await
        .expect("the work starts");
    let head = commit(&place.dir, "farewell.txt", "Bye.\n");
    let checked = landing(&repo).await;
    let ready = crate::host::Ready {
        checked,
        head,
        reference: place.reference(),
        pull: None,
    };
    let host = repo.local();
    let (landed, starts) = counted(&repo, Host::land(&host, std::slice::from_ref(&ready))).await;
    assert_eq!(landed.expect("the lot lands"), crate::host::Pushed::Landed);
    made(&starts, &move_of_main_with(2));
}

/// The starts of the unchecked merge of a work on the local host, in a repository that `before` has made what the case
/// needs: the work holds one commit, which merges without a conflict.
async fn unchecked_merge_after(before: impl FnOnce(&Path)) -> Vec<Made> {
    let repo = Repo::new("true");
    let place = repo.place(WORK);
    git::start(&repo.project, &place, "main", "main", ())
        .await
        .expect("the work starts");
    commit(&place.dir, "farewell.txt", "Bye.\n");
    before(&repo.project.repo);
    let host = repo.local();
    let (merged, starts) = counted(
        &repo,
        crate::acts::merge(
            &host,
            &branch(&place),
            None,
            &Held::new(()),
            &|| {},
            &mut crate::held::Stop::never(),
        ),
    )
    .await;
    merged.expect("the work merges");
    starts
}

// The merge of a local project with no check. Reads: the repository's configuration in the checkout and the work's
// worktree, its branch, its merge state and its head, and a look at the work's head, whether it is on main and who
// made its commits (9); where the index and the common directory are (2); the untracked attribute files (1); the
// worktrees the repository names (1); the private repository's configuration (1); the pack of what the merge made
// (1); then, with the index and the branch held, the same guard again (5), the branch's head, the reference it leads
// to and the shared index in one start (1), the untracked attribute files again (1), the head and the files after
// the write (2); and main's head as the act reads it (1): 25. Changes: the private repository, the tree of the
// merge, its commit, the unpacking of its objects into the project's repository, the setting of its head to main's,
// the held change of the branch, and the write of the owner's files: 7.
#[tokio::test]
async fn the_unchecked_merge_on_the_local_host() {
    let starts = unchecked_merge_after(|_| ()).await;
    made(&starts, &[("git read", 25), ("git change", 7)]);
}

// Local attribute files, which Git ignores or does not track, are put in a tree of the private repository by four
// changes however many there are: its index from main's tree, the files' blobs, the index entries and the tree.
#[tokio::test]
async fn the_unchecked_merge_on_the_local_host_with_a_local_attributes_file() {
    let starts = unchecked_merge_after(|dir| {
        write_ignored(dir, ".gitattributes", "greeting.txt merge=union\n");
    })
    .await;
    made(&starts, &[("git read", 25), ("git change", 11)]);
}

// A sparse checkout has the engine ask where its selection is twice, once to copy it and once under the reservation.
#[tokio::test]
async fn the_unchecked_merge_on_the_local_host_in_a_sparse_checkout() {
    let starts = unchecked_merge_after(|dir| {
        run(dir, &["config", "core.sparseCheckout", "true"]);
        std::fs::write(dir.join(".git/info/sparse-checkout"), "/*\n").unwrap();
    })
    .await;
    made(&starts, &[("git read", 27), ("git change", 7)]);
}

// A split index is made again by the owner's repository, which writes its shared base, and read back once.
#[tokio::test]
async fn the_unchecked_merge_on_the_local_host_with_a_split_index() {
    let starts = unchecked_merge_after(|dir| {
        run(dir, &["update-index", "--split-index"]);
    })
    .await;
    made(&starts, &[("git read", 26), ("git change", 8)]);
}

/// The end of a work whose worktree is taken away already lists no worktree: only a directory that is there is looked for
/// among git's records of its worktrees, so that the checkouts of calls, which are taken away each time, cost nothing more.
#[tokio::test]
async fn the_removal_of_a_worktree_taken_away_already_lists_no_worktrees() {
    let repo = Repo::new("true");
    let place = repo.place(WORK);
    let (removed, starts) = counted(&repo, git::remove(&repo.project, &place)).await;
    removed.expect("nothing is to be taken away");
    assert!(
        starts.iter().all(|start| !start.said.contains("--git-common-dir")),
        "a listing of the worktrees was started:\n{}",
        starts
            .iter()
            .map(|start| start.said.as_str())
            .collect::<Vec<_>>()
            .join("\n")
    );
    made(&starts, &[("git read", 1), ("git change", 2)]);
}

/// The worktree of an ended work taken away, with the reference that kept the commit its check made to be landed.
#[tokio::test]
async fn the_removal_of_a_works_worktree() {
    let repo = Repo::new("true");
    begun(&repo).await;
    let place = repo.place(WORK);
    let (removed, starts) = counted(&repo, git::remove(&repo.project, &place)).await;
    removed.expect("the worktree is taken away");
    made(&starts, &[("git read", 3), ("git change", 3)]);
}

/// One look of the watch of main on the local host: the repository's configuration, then main's head.
#[tokio::test]
async fn a_look_of_the_watch_of_main() {
    let repo = Repo::new("true");
    let host = repo.local();
    let look = async {
        git::repository_configuration(&repo.project).await?;
        host.main().await
    };
    let (head, starts) = counted(&repo, look).await;
    head.expect("main's head is read");
    made(&starts, &[("git read", 2)]);
}

/// Main taken into the work's branch as a run starts.
#[tokio::test]
async fn main_taken_in_as_a_run_starts() {
    let repo = Repo::new("true");
    begun(&repo).await;
    let place = repo.place(WORK);
    let (caught, starts) = counted(
        &repo,
        crate::catch_up::take_in(
            &repo.project,
            &place,
            "refs/heads/main",
            (decide::RunId(1), true),
            WHOSE,
        ),
    )
    .await;
    assert!(
        matches!(caught.outcome, crate::catch_up::Outcome::TookIn { .. }),
        "{caught:?}"
    );
    made(&starts, &[("git read", 10), ("git change", 1)]);
}

/// Main looked at as a run starts, where the branch holds it already.
#[tokio::test]
async fn main_found_held_as_a_run_starts() {
    let repo = Repo::new("true");
    git::start(&repo.project, &repo.place(WORK), "main", "main", ())
        .await
        .expect("the work starts");
    let place = repo.place(WORK);
    let (caught, starts) = counted(
        &repo,
        crate::catch_up::take_in(
            &repo.project,
            &place,
            "refs/heads/main",
            (decide::RunId(1), true),
            WHOSE,
        ),
    )
    .await;
    assert!(
        matches!(caught.outcome, crate::catch_up::Outcome::Holds { .. }),
        "{caught:?}"
    );
    made(&starts, &[("git read", 8)]);
}

/// A call of `run_tests` on the local host that names no commit: the commit it runs, its checkout, the command and the
/// checkout taken away.
#[tokio::test]
async fn a_call_of_run_tests_on_the_local_host() {
    let repo = Repo::new("true");
    begun(&repo).await;
    let place = repo.place(WORK);
    let host = repo.local();
    let mut stop = crate::held::Stop::never();
    let asking = Asking::Call(decide::HaltId(2));
    let (said, starts) = counted(
        &repo,
        host.run_tests(&branch(&place), &Named::default(), asking, &Held::new(()), &mut stop),
    )
    .await;
    said.expect("the tests are run").expect("they are not stopped");
    made(
        &starts,
        &[
            ("git read", 10),
            ("git change", 2),
            ("declared", 1),
            ("group stopper", 1),
        ],
    );
}

/// The local host's verdict on a commit: its checkout, the command and the checkout taken away.
#[tokio::test]
async fn the_verdict_of_the_local_host() {
    let repo = Repo::new("true");
    let main = begun(&repo).await;
    let place = repo.place(WORK);
    let commit = run(&repo.project.repo, &["rev-parse", &place.reference()]);
    let host = repo.local();
    let mut stop = crate::held::Stop::never();
    let (verdict, starts) = counted(
        &repo,
        host.verdict_at(
            &branch(&place),
            &commit,
            &main,
            Asking::Round(decide::RunId(1), 1),
            &Held::new(()),
            &mut stop,
        ),
    )
    .await;
    verdict.expect("the check runs").expect("it is not stopped");
    made(
        &starts,
        &[
            ("git read", 4),
            ("git change", 2),
            ("declared", 1),
            ("group stopper", 1),
        ],
    );
}

/// The read of the work's head, as a flow with the work's head alone has it, where the branch holds a commit of its own:
/// the head kept as it is read.
#[tokio::test]
async fn the_read_of_a_works_head() {
    let repo = Repo::new("true");
    begun(&repo).await;
    let place = repo.place(WORK);
    let reading = crate::branch::Reading {
        tree: "design/".to_string(),
        main: "refs/heads/main".to_string(),
        paths: Default::default(),
        identity: Default::default(),
    };
    let mut looking = crate::branch::Looking::head_only(reading, None);
    let (read, starts) = counted(&repo, looking.read(&place)).await;
    assert_eq!(read.expect("the branch is read").len(), 1, "the head is new");
    made(&starts, &[("git read", 3), ("git change", 1)]);
}

/// The read of the branch's data as a flow with the design tree and the work's head has them, where the branch holds a
/// commit of its own: the head kept as it is read.
#[tokio::test]
async fn the_read_of_a_works_design_tree_and_head() {
    let repo = Repo::new("true");
    begun(&repo).await;
    let place = repo.place(WORK);
    let reading = crate::branch::Reading {
        tree: "design/".to_string(),
        main: "refs/heads/main".to_string(),
        paths: Default::default(),
        identity: Default::default(),
    };
    let mut looking = crate::branch::Looking::tree_and_head(reading);
    let (read, starts) = counted(&repo, looking.read(&place)).await;
    assert_eq!(
        read.expect("the branch is read").len(),
        1,
        "the head is new, the tree absent as ever"
    );
    made(&starts, &[("git read", 3), ("git change", 1)]);
}

/// The look at what the branch holds new of the blocks an act reads, which a round makes while another cell waits for
/// results and the branch may not be read, where the head is a plain commit of the work's own: the same starts of git as
/// the read of the head makes, but for keeping it, which a look does not do; none where no block of the branch's data is
/// named.
#[tokio::test]
async fn the_look_at_what_the_branch_holds_while_another_cell_waits() {
    let repo = Repo::new("true");
    begun(&repo).await;
    let place = repo.place(WORK);
    let reading = crate::branch::Reading {
        tree: "design/".to_string(),
        main: "refs/heads/main".to_string(),
        paths: Default::default(),
        identity: Default::default(),
    };
    let looking = crate::branch::Looking::head_only(reading, None);
    let head = decide::BlockId::from("head");
    let (seen, starts) = counted(&repo, looking.seen(&place, std::slice::from_ref(&head))).await;
    assert_eq!(seen.expect("the branch is looked at").len(), 1, "the head is new");
    made(&starts, &[("git read", 3)]);
    let (seen, starts) = counted(&repo, looking.seen(&place, &[])).await;
    assert!(seen.expect("nothing is looked at").is_empty());
    made(&starts, &[]);
}

/// The same look where the branch's head is a merge on top of the work's last commit that brings only main's code: the
/// merge is walked through to the commit under it, which the look at a plain commit does not.
#[tokio::test]
async fn the_look_at_what_the_branch_holds_through_a_merge_of_main() {
    let repo = Repo::new("true");
    begun(&repo).await;
    let place = repo.place(WORK);
    run(&place.dir, &["merge", "--no-ff", "-q", "-m", "Take main in", "main"]);
    let reading = crate::branch::Reading {
        tree: "design/".to_string(),
        main: "refs/heads/main".to_string(),
        paths: Default::default(),
        identity: Default::default(),
    };
    let looking = crate::branch::Looking::head_only(reading, None);
    let head = decide::BlockId::from("head");
    let (seen, starts) = counted(&repo, looking.seen(&place, std::slice::from_ref(&head))).await;
    assert_eq!(
        seen.expect("the branch is looked at").len(),
        1,
        "the commit under the merge is new"
    );
    made(&starts, &[("git read", 8)]);
}

/// The reading the looks of a held round's end are made with.
fn reading_of_the_tests() -> crate::branch::Reading {
    crate::branch::Reading {
        tree: "design/".to_string(),
        main: "refs/heads/main".to_string(),
        paths: Default::default(),
        identity: Default::default(),
    }
}

/// What a round's end sees of the branch while another cell waits for results, as `see_what_a_held_read_leaves` does it
/// for a return that deals with what it names and, completing the returns before it, with what they dealt with
/// (`carried`), `answered` being the blocks the acts after its cell read for those, with the names the closure was asked
/// for.
async fn seen_at_the_end(
    repo: &Repo,
    looking: &crate::branch::Looking,
    (reads_only, mut came): (bool, engine::Came),
    (carried, answered): (&[&str], &[&str]),
) -> (Result<(), String>, engine::Came, Vec<Made>, Vec<String>) {
    let place = repo.place(WORK);
    let asked = Mutex::new(Vec::new());
    let carried: Vec<decide::BlockId> = carried.iter().map(|&b| b.into()).collect();
    let answered: Vec<decide::BlockId> = answered.iter().map(|&b| b.into()).collect();
    let end = crate::agents::see_what_a_held_read_leaves(&place, looking, reads_only, &mut came, &carried, |named| {
        *asked.lock().unwrap_or_else(PoisonError::into_inner) = named.iter().map(ToString::to_string).collect();
        answered
    });
    let (ended, starts) = counted(repo, end).await;
    let asked = asked.into_inner().unwrap_or_else(PoisonError::into_inner);
    (ended, came, starts, asked)
}

/// The end of a round that deals with `check`, which the act after its cell wrote.
fn dealing_with_the_check() -> (bool, engine::Came) {
    (false, engine::Came::works(vec!["check".into()], Vec::new()))
}

/// A return that deals with what an act of the engine's wrote, the round's line may change the work, no other cell is
/// the one that waits for the results the round was entered for, and the branch holds a commit past the head: the round
/// sees the head, with the starts of a read of it but for keeping it, which a look does not do.
#[tokio::test]
async fn the_look_at_a_held_rounds_end() {
    let repo = Repo::new("true");
    begun(&repo).await;
    let looking = crate::branch::Looking::head_only_held(reading_of_the_tests());
    let (ended, came, starts, asked) =
        seen_at_the_end(&repo, &looking, dealing_with_the_check(), (&[], &["head"])).await;
    ended.expect("the branch is looked at");
    assert_eq!(asked, ["check"], "the act is asked of the blocks the return deals with");
    assert_eq!(came.seen.len(), 1, "the head is new: {came:?}");
    assert_eq!(came.seen[0].block.as_str(), "head");
    assert!(came.read.is_empty(), "nothing is read");
    made(&starts, &[("git read", 3)]);
}

/// A return that commits after one sent back for another cause, and deals with nothing again, still completes what the
/// run dealt with: the look is for the names of the returns before it and its own together, each once, as the deciding
/// code takes them. Where the check is named by both, the act is asked of it once.
#[tokio::test]
async fn the_look_at_a_held_rounds_end_is_for_what_the_run_dealt_with_and_not_what_the_return_names_again() {
    let repo = Repo::new("true");
    begun(&repo).await;
    let looking = crate::branch::Looking::head_only_held(reading_of_the_tests());
    let nothing_again = (false, engine::Came::works(Vec::new(), Vec::new()));
    let (ended, came, starts, asked) = seen_at_the_end(&repo, &looking, nothing_again, (&["check"], &["head"])).await;
    ended.expect("the branch is looked at");
    assert_eq!(asked, ["check"]);
    assert_eq!(came.seen.len(), 1, "the head is new: {came:?}");
    assert_eq!(came.seen[0].block.as_str(), "head");
    made(&starts, &[("git read", 3)]);
    let (_, _, _, asked) = seen_at_the_end(
        &repo,
        &looking,
        (
            false,
            engine::Came::works(vec!["check".into(), "other".into()], Vec::new()),
        ),
        (&["check", "again"], &["head"]),
    )
    .await;
    assert_eq!(
        asked,
        ["check", "again", "other"],
        "what the run dealt with, each name once, the earlier first"
    );
}

/// Each condition of the look alone: where another cell does not hold the read, the round's line only reads, the return
/// asks for calls, or what it deals with is answered by no act, nothing is seen and no program is started.
#[tokio::test]
async fn no_look_is_made_at_a_round_end_unless_each_condition_of_it_holds() {
    let repo = Repo::new("true");
    begun(&repo).await;
    let held = crate::branch::Looking::head_only_held(reading_of_the_tests());
    let free = crate::branch::Looking::head_only(reading_of_the_tests(), None);
    let ask = work::Ask::Tool {
        name: "query".to_string(),
        input: "{}".to_string(),
    };
    let asking = (false, engine::Came::asks(vec![ask]));
    let cases = [
        (
            "no other cell holds the read",
            &free,
            dealing_with_the_check(),
            &["head"][..],
        ),
        (
            "the line only reads",
            &held,
            (true, dealing_with_the_check().1),
            &["head"][..],
        ),
        ("the return asks for calls", &held, asking, &["head"][..]),
        (
            "no act answers what it deals with",
            &held,
            dealing_with_the_check(),
            &[][..],
        ),
    ];
    for (why, looking, round, answered) in cases {
        let (ended, came, starts, _) = seen_at_the_end(&repo, looking, round, (&[], answered)).await;
        ended.expect("nothing is looked at");
        assert!(came.seen.is_empty(), "{why}: {came:?}");
        made(&starts, &[]);
    }
}

/// A branch that cannot be read where the look is made is the round's failure to say, not a look that saw nothing: the
/// worktree is taken away, which no git command run in it can read.
#[tokio::test]
async fn a_look_at_a_held_rounds_end_that_cannot_read_the_branch_is_an_error() {
    let repo = Repo::new("true");
    begun(&repo).await;
    let looking = crate::branch::Looking::head_only_held(reading_of_the_tests());
    std::fs::remove_dir_all(repo.place(WORK).dir).expect("the worktree is taken away");
    let (ended, came, _, _) = seen_at_the_end(&repo, &looking, dealing_with_the_check(), (&[], &["head"])).await;
    assert!(!ended.expect_err("the look fails").is_empty());
    assert!(came.seen.is_empty());
}

/// What of the work the worktree holds uncommitted, as the round of an agent ends.
#[tokio::test]
async fn the_look_at_a_worktree_as_a_round_ends() {
    let repo = Repo::new("true");
    begun(&repo).await;
    let place = repo.place(WORK);
    let (unmet, starts) = counted(&repo, crate::agents::uncommitted_in(&place)).await;
    assert!(unmet.expect("the worktree is looked at").is_empty());
    made(&starts, &[("git read", 2)]);
}

// The work's acceptance: every operation's count pins each program it starts by purpose, but the listings of the
// process table, which a thread makes on a clock. So an operation's starts are every start in its repository's
// directory or in no directory, of every purpose but the process table's; a start in another directory is another
// test's. It records starts as the entry tells them to the counting tests, and starts no program.
#[test]
fn an_operations_count_leaves_out_the_listings_of_the_process_table_alone() {
    let root = Path::new("/the-test-of-the-count");
    let before = under(root).len();
    record(Purpose::ProcessTable("ps"), None, &[]);
    record(Purpose::Declared, None, &[]);
    record(Purpose::GroupStopper, None, &[]);
    record(Purpose::ProcessLook("ps"), None, &[]);
    record(Purpose::GitHub("gh"), None, &["api"]);
    let (repo, elsewhere) = (root.join("repo"), Path::new("/elsewhere"));
    record(Purpose::Git { why: Git::Read }, Some(&repo), &["status"]);
    record(Purpose::Git { why: Git::Change }, Some(elsewhere), &["commit"]);
    let starts = under(root).split_off(before);
    made(
        &starts,
        &[
            ("declared", 1),
            ("group stopper", 1),
            ("process look", 1),
            ("github", 1),
            ("git read", 1),
        ],
    );
}

// The work's acceptance: a count fails where the operation started a purpose the test does not name, or another number
// of times than it names, and says each start; a purpose named zero times is one not started. Otherwise a start added to
// an operation of a purpose its test does not name would pass unseen.
#[test]
fn a_count_fails_on_a_purpose_it_does_not_name_and_says_each_start() {
    let starts = [
        Made {
            purpose: "git read",
            said: "git read: git status".to_string(),
        },
        Made {
            purpose: "github",
            said: "github: gh api".to_string(),
        },
    ];
    made(&starts, &[("git read", 1), ("github", 1), ("declared", 0)]);
    let failed = |times: &[(&str, usize)]| {
        let failure = std::panic::catch_unwind(|| made(&starts, times));
        let said = failure.expect_err("the count fails");
        said.downcast_ref::<String>().cloned().expect("the count says why")
    };
    let unnamed = failed(&[("git read", 1)]);
    assert!(unnamed.contains("github: gh api"), "{unnamed}");
    assert!(unnamed.contains("git read: git status"), "{unnamed}");
    failed(&[("git read", 1), ("github", 2)]);
    failed(&[("git read", 1), ("github", 1), ("declared", 1)]);
}
