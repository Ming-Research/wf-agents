//! A worktree whose `git worktree add` was cut, as a stop of the engine or the limit of an act cuts it: git is killed
//! while it checks the files out, and leaves the worktree locked as one it is adding, with part of the files and an
//! empty index; or it is killed after it has named the worktree and before its directory is made. The engine makes
//! such a worktree again, and never takes it for one that is made. A start names its worktree locked the same way and
//! writes the files itself, so one cut there leaves the same.

use std::os::unix::process::CommandExt;
use std::path::Path;
use std::time::{Duration, Instant};

use store::WorkNumber;

use super::{Repo, WORK, commit, run};
use crate::git::{Place, check_out, checking, listed, place_on_main, remove, start, unfinished, worktree_add};

/// What the filter of a cut add holds the checkout with: it says it has begun, and then waits for the kill.
const HOLD: &str = "touch {marker}; sleep 30; cat";

/// A repository whose files are all passed through the filter `cut`, which a configuration of git given on the command
/// line defines and the engine's own commands do not.
fn filtered() -> Repo {
    let repo = Repo::new("true");
    commit(&repo.project.repo, ".gitattributes", "* filter=cut\n");
    repo
}

/// A `git worktree add` of the repository with these arguments, killed with what it started once its first file is
/// being checked out: the state a stop of the engine or the limit of an act leaves.
fn cut_add(repo: &Repo, args: &[&str]) {
    cut(repo, &repo.project.repo, &["worktree", "add"], args);
}

/// The worktree of the work as a start stopped while it writes the files leaves it: named with no file and locked, and
/// the `git reset` that writes them killed once its first file is being written.
fn cut_writing(repo: &Repo, named: &[&str], dir: &Path) {
    let mut add = vec![
        "worktree",
        "add",
        "-q",
        "--no-checkout",
        "--lock",
        "--reason",
        "initializing",
    ];
    add.extend_from_slice(named);
    run(&repo.project.repo, &add);
    cut(repo, dir, &["reset"], &["--hard"]);
}

/// Git run in `dir` with the filter [`HOLD`], and killed with what it started once its first file is being written.
fn cut(repo: &Repo, dir: &Path, command_of: &[&str], args: &[&str]) {
    let marker = repo.data.join("cut-add-began");
    let mut command = std::process::Command::new("git");
    command
        .arg("-C")
        .arg(dir)
        .args([
            "-c",
            &format!(
                "filter.cut.smudge={}",
                HOLD.replace("{marker}", &marker.display().to_string())
            ),
            "-c",
            "filter.cut.required=true",
        ])
        .args(command_of)
        .args(args)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .process_group(0);
    let mut child = command.spawn().expect("git starts");
    let began = Instant::now();
    while !marker.exists() {
        assert!(
            began.elapsed() < Duration::from_secs(30),
            "the checkout never reached its first file"
        );
        std::thread::sleep(Duration::from_millis(10));
    }
    let group = rustix::process::Pid::from_raw(i32::try_from(child.id()).expect("a process number"))
        .expect("a process number is not 0");
    rustix::process::kill_process_group(group, rustix::process::Signal::KILL).expect("the group is killed");
    child.wait().expect("git is reaped");
}

/// A worktree at `dir` that git has named, locked as one it is adding, whose directory is not there: a finished add
/// whose directory is taken away and whose lock is put back.
fn named_without_directory(repo: &Repo, args: &[&str], dir: &Path) {
    let mut add = vec!["worktree", "add", "-q"];
    add.extend_from_slice(args);
    run(&repo.project.repo, &add);
    let moved = dir.with_extension("moved");
    std::fs::rename(dir, moved).expect("the directory is moved away");
    let name = dir.file_name().expect("a name");
    let admin = repo.project.repo.join(".git/worktrees").join(name);
    std::fs::write(admin.join("locked"), "initializing").expect("the lock is written");
}

/// What `git worktree list` says of the repository, to read the lock of a worktree without the engine's own reading.
fn listing(repo: &Repo) -> String {
    run(&repo.project.repo, &["worktree", "list", "--porcelain"])
}

/// The worktree at `dir` holds every file its commit has, is clean, and the repository names it without a lock.
fn assert_whole(repo: &Repo, dir: &Path) {
    let tracked = run(dir, &["ls-tree", "-r", "--name-only", "HEAD"]);
    assert!(!tracked.is_empty(), "the commit has files");
    for file in tracked.lines() {
        assert!(dir.join(file).is_file(), "{file} is not in {}", dir.display());
    }
    assert_eq!(
        run(dir, &["status", "--porcelain"]),
        "",
        "the index agrees with the files"
    );
    let lines = listing(repo);
    assert!(!lines.contains("locked"), "the worktree is still locked:\n{lines}");
    let admin = repo
        .project
        .repo
        .join(".git/worktrees")
        .join(dir.file_name().expect("a name"));
    assert!(!admin.join("index.lock").exists(), "the index is still locked");
}

/// The state [`cut_add`] leaves, as git lists it: locked as one it is adding.
fn assert_cut(repo: &Repo) {
    let lines = listing(repo);
    assert!(lines.contains("locked"), "the add was not cut:\n{lines}");
}

fn place_of(repo: &Repo) -> Place {
    repo.place(WORK)
}

#[tokio::test]
async fn a_start_makes_the_worktree_again_where_its_checkout_was_cut() {
    let repo = filtered();
    let place = place_of(&repo);
    cut_add(&repo, &["-b", &place.branch, &place.dir.display().to_string(), "main"]);
    assert_cut(&repo);
    let started = start(&repo.project, &place, "main", "main", ())
        .await
        .expect("it starts");
    assert!(started.kept, "the branch the cut add made was there already");
    assert_whole(&repo, &place.dir);
}

#[tokio::test]
async fn a_start_makes_the_worktree_again_where_git_names_it_and_its_directory_is_gone() {
    let repo = filtered();
    let place = place_of(&repo);
    named_without_directory(
        &repo,
        &["-b", &place.branch, &place.dir.display().to_string(), "main"],
        &place.dir,
    );
    assert_cut(&repo);
    assert!(!place.dir.exists());
    let started = start(&repo.project, &place, "main", "main", ())
        .await
        .expect("it starts");
    assert!(started.kept);
    assert_whole(&repo, &place.dir);
}

#[tokio::test]
async fn the_place_of_a_work_that_follows_main_is_made_again_where_its_checkout_was_cut() {
    let repo = filtered();
    let place = place_of(&repo);
    let main = run(&repo.project.repo, &["rev-parse", "main"]);
    cut_add(&repo, &["--detach", &place.dir.display().to_string(), "main"]);
    assert_cut(&repo);
    let placed = place_on_main(&repo.project, &place, &main, ())
        .await
        .expect("it is placed");
    assert_eq!(placed.at, main);
    assert_whole(&repo, &place.dir);
    assert_eq!(run(&place.dir, &["rev-parse", "HEAD"]), main);
}

#[tokio::test]
async fn the_place_of_a_work_that_follows_main_is_made_again_where_git_names_it_and_its_directory_is_gone() {
    let repo = filtered();
    let place = place_of(&repo);
    let main = run(&repo.project.repo, &["rev-parse", "main"]);
    named_without_directory(
        &repo,
        &["--detach", &place.dir.display().to_string(), "main"],
        &place.dir,
    );
    assert_cut(&repo);
    let placed = place_on_main(&repo.project, &place, &main, ())
        .await
        .expect("it is placed");
    assert_eq!(placed.at, main);
    assert_whole(&repo, &place.dir);
}

#[tokio::test]
async fn a_start_makes_the_worktree_again_where_the_writing_of_its_files_was_cut() {
    let repo = filtered();
    let place = place_of(&repo);
    let dir = place.dir.display().to_string();
    cut_writing(&repo, &["-b", &place.branch, &dir, "main"], &place.dir);
    assert_cut(&repo);
    let started = start(&repo.project, &place, "main", "main", ())
        .await
        .expect("it starts");
    assert!(started.kept);
    assert_whole(&repo, &place.dir);
}

#[tokio::test]
async fn a_start_makes_the_worktree_again_where_none_of_its_files_were_written() {
    let repo = Repo::new("true");
    let place = place_of(&repo);
    let dir = place.dir.display().to_string();
    let named = ["worktree", "add", "--no-checkout", "--lock", "--reason", "initializing"];
    let made = ["-b", place.branch.as_str(), dir.as_str(), "main"];
    run(&repo.project.repo, &[&named[..], &made[..]].concat());
    assert_cut(&repo);
    start(&repo.project, &place, "main", "main", ())
        .await
        .expect("it starts");
    assert_whole(&repo, &place.dir);
}

#[tokio::test]
async fn the_place_of_a_work_that_follows_main_is_made_again_where_the_writing_of_its_files_was_cut() {
    let repo = filtered();
    let place = place_of(&repo);
    let main = run(&repo.project.repo, &["rev-parse", "main"]);
    cut_writing(
        &repo,
        &["--detach", &place.dir.display().to_string(), "main"],
        &place.dir,
    );
    assert_cut(&repo);
    place_on_main(&repo.project, &place, &main, ())
        .await
        .expect("it is placed");
    assert_whole(&repo, &place.dir);
}

/// What another work does with the repository as soon as a start lets go of it: it takes another worktree away and
/// prunes. Run as the hold is dropped, so it runs after git names the worktree and before a file of it is written.
struct RemovesAnother<'a> {
    repo: &'a Path,
    other: &'a Path,
    started: &'a Path,
}

impl Drop for RemovesAnother<'_> {
    fn drop(&mut self) {
        assert!(
            !self.started.join("greeting.txt").exists(),
            "a file was written already"
        );
        run(
            self.repo,
            &["worktree", "remove", "--force", &self.other.display().to_string()],
        );
        run(self.repo, &["worktree", "prune"]);
    }
}

#[tokio::test]
async fn a_start_writes_its_files_though_another_worktree_is_removed_and_pruned_meanwhile() {
    let repo = Repo::new("true");
    let (place, other) = (place_of(&repo), repo.place(WorkNumber(2)));
    start(&repo.project, &other, "main", "main", ())
        .await
        .expect("the other starts");
    let held = RemovesAnother {
        repo: &repo.project.repo,
        other: &other.dir,
        started: &place.dir,
    };
    start(&repo.project, &place, "main", "main", held)
        .await
        .expect("it starts");
    assert!(
        !other.dir.exists(),
        "the other worktree was removed while the files were not written"
    );
    assert_whole(&repo, &place.dir);
}

/// Leaves an index lock in the worktree git has just named, as the hold of the repository is dropped, so that the
/// writing of its files fails.
struct LocksTheIndex<'a> {
    repo: &'a Path,
    dir: &'a Path,
}

impl Drop for LocksTheIndex<'_> {
    fn drop(&mut self) {
        let name = self.dir.file_name().expect("a name");
        let admin = self.repo.join(".git/worktrees").join(name);
        std::fs::write(admin.join("index.lock"), "").expect("the index is locked");
    }
}

// A writing of the files that fails leaves the worktree locked as one not all written, so that it is made again and
// never taken for a made one. Fails where the engine takes the lock away before the files are written, or though they
// were not.
#[tokio::test]
async fn a_start_whose_writing_of_the_files_fails_leaves_the_worktree_to_be_made_again() {
    let repo = Repo::new("true");
    let place = place_of(&repo);
    let held = LocksTheIndex {
        repo: &repo.project.repo,
        dir: &place.dir,
    };
    let failed = start(&repo.project, &place, "main", "main", held)
        .await
        .expect_err("the files cannot be written");
    assert!(failed.contains("index.lock"), "{failed}");
    assert!(!place.dir.join("greeting.txt").exists(), "no file was written");
    let lines = listing(&repo);
    assert!(lines.contains("locked initializing"), "{lines}");
    start(&repo.project, &place, "main", "main", ())
        .await
        .expect("it starts");
    assert_whole(&repo, &place.dir);
}

#[tokio::test]
async fn the_end_of_a_work_takes_away_a_worktree_whose_checkout_was_cut() {
    let repo = filtered();
    let place = place_of(&repo);
    cut_add(&repo, &["-b", &place.branch, &place.dir.display().to_string(), "main"]);
    assert_cut(&repo);
    remove(&repo.project, &place).await.expect("the worktree is taken away");
    assert!(!place.dir.exists(), "the directory is gone");
    let lines = listing(&repo);
    assert!(
        !lines.contains(&place.dir.file_name().unwrap().to_string_lossy().into_owned()),
        "git still names it:\n{lines}"
    );
}

#[tokio::test]
async fn a_checkout_of_a_commit_is_made_again_where_a_checkout_of_it_was_cut() {
    let repo = filtered();
    let place = place_of(&repo);
    let dir = checking(&place);
    let main = run(&repo.project.repo, &["rev-parse", "main"]);
    cut_add(&repo, &["--detach", &dir.display().to_string(), "main"]);
    assert_cut(&repo);
    let made = check_out(&repo.project, &place, dir.clone(), &main)
        .await
        .expect("it is made");
    assert_eq!(made, dir);
    assert_whole(&repo, &dir);
    assert_eq!(run(&dir, &["rev-parse", "HEAD"]), main);
}

#[tokio::test]
async fn a_checkout_of_a_commit_is_made_again_where_git_names_it_and_its_directory_is_gone() {
    let repo = filtered();
    let place = place_of(&repo);
    let dir = checking(&place);
    let main = run(&repo.project.repo, &["rev-parse", "main"]);
    std::fs::create_dir_all(dir.parent().expect("a parent")).expect("the directory above is made");
    named_without_directory(&repo, &["--detach", &dir.display().to_string(), "main"], &dir);
    assert_cut(&repo);
    let made = check_out(&repo.project, &place, dir.clone(), &main)
        .await
        .expect("it is made");
    assert_eq!(made, dir);
    assert_whole(&repo, &dir);
}

#[tokio::test]
async fn a_finished_worktree_with_a_change_in_it_is_left_as_it_is_by_a_start_again() {
    let repo = filtered();
    let place = place_of(&repo);
    start(&repo.project, &place, "main", "main", ())
        .await
        .expect("it starts");
    std::fs::write(place.dir.join("greeting.txt"), "Edited.\n").expect("the file is changed");
    let again = start(&repo.project, &place, "main", "main", ())
        .await
        .expect("it starts again");
    assert!(again.kept);
    assert_eq!(
        std::fs::read_to_string(place.dir.join("greeting.txt")).unwrap(),
        "Edited.\n",
        "the worktree was made again"
    );
}

#[tokio::test]
async fn only_a_worktree_whose_add_did_not_end_is_unfinished() {
    let repo = filtered();
    let git_dir = &repo.project.repo;
    let place = place_of(&repo);
    assert!(
        !unfinished(git_dir, &place.dir).await.unwrap(),
        "git names no worktree there"
    );
    start(&repo.project, &place, "main", "main", ())
        .await
        .expect("it starts");
    assert!(!unfinished(git_dir, &place.dir).await.unwrap(), "it is finished");
    let dir = place.dir.display().to_string();
    // A lock a person put on it, with a reason or none, is not git's own.
    run(git_dir, &["worktree", "lock", "--reason", "mine", &dir]);
    assert!(
        !unfinished(git_dir, &place.dir).await.unwrap(),
        "locked for another reason"
    );
    run(git_dir, &["worktree", "unlock", &dir]);
    run(git_dir, &["worktree", "lock", &dir]);
    assert!(!unfinished(git_dir, &place.dir).await.unwrap(), "locked for no reason");
}

#[tokio::test]
async fn a_worktree_whose_add_was_cut_is_unfinished_with_its_directory_or_without_it_and_by_a_path_through_a_link() {
    let repo = filtered();
    let git_dir = &repo.project.repo;
    let worktrees = repo.data.join(crate::git::WORKTREES);
    std::fs::create_dir_all(&worktrees).expect("the directory of the worktrees");
    let linked = repo.data.join("linked");
    std::os::unix::fs::symlink(&worktrees, &linked).expect("a link to it");
    let (cut, gone) = (worktrees.join("cut"), worktrees.join("gone"));
    cut_add(&repo, &["--detach", &cut.display().to_string(), "main"]);
    named_without_directory(&repo, &["--detach", &gone.display().to_string(), "main"], &gone);
    for dir in [&cut, &gone, &linked.join("cut"), &linked.join("gone")] {
        assert!(unfinished(git_dir, dir).await.unwrap(), "{}", dir.display());
    }
    // A link at the directory itself is not looked through, as the acts leave a link alone.
    let other = worktrees.join("other");
    std::os::unix::fs::symlink(&cut, &other).expect("a link at the place");
    assert!(
        !unfinished(git_dir, &other).await.unwrap(),
        "a link is no worktree of the engine's"
    );
}

/// The engine's `worktree add` is given `LC_ALL=C`, which git then writes its lock reason in English by: a filter of the
/// repository's configuration, which the add runs for each file, says what the add's environment held. (Where the
/// process itself runs with `LC_ALL=C` the test cannot tell the override from what is kept.)
#[tokio::test]
async fn a_worktree_is_added_with_the_messages_in_english_whatever_the_locale() {
    let repo = filtered();
    let seen = repo.data.join("lc-all-the-add-saw");
    run(
        &repo.project.repo,
        &[
            "config",
            "filter.cut.smudge",
            &format!("echo \"${{LC_ALL-unset}}\" > '{}'; cat", seen.display()),
        ],
    );
    let dir = repo.place(WORK).dir;
    worktree_add(&repo.project.repo, &["--detach", &dir.display().to_string(), "main"])
        .await
        .expect("the worktree is added");
    assert_eq!(std::fs::read_to_string(&seen).expect("the filter ran").trim(), "C");
}

// The state a reader meets where another process takes a lock away between its look and its read, made with no timing: a
// lock file that is there to a look and gone to a read, a link to nothing. Fails where the engine asks git for its
// list, which exits there.
#[tokio::test]
async fn works_start_and_end_beside_a_lock_that_goes_as_it_is_read() {
    let repo = Repo::new("true");
    let main = run(&repo.project.repo, &["rev-parse", "main"]);
    let sibling = repo.data.join("sibling").display().to_string();
    run(
        &repo.project.repo,
        &["worktree", "add", "-q", "--detach", &sibling, "main"],
    );
    let lock = repo.project.repo.join(".git/worktrees/sibling/locked");
    std::os::unix::fs::symlink("nowhere", lock).expect("a lock that goes as it is read");
    let (place, followed) = (place_of(&repo), repo.place(WorkNumber(2)));
    start(&repo.project, &place, "main", "main", ())
        .await
        .expect("the work starts");
    place_on_main(&repo.project, &followed, &main, ())
        .await
        .expect("the directory is made");
    for place in [&place, &followed] {
        assert!(place.dir.join("greeting.txt").is_file());
        remove(&repo.project, place).await.expect("the worktree is taken away");
        assert!(!place.dir.exists());
    }
}

/// The linked worktrees `git worktree list` gives, with the reason each is locked for.
fn listed_by_git(repo: &Repo) -> Vec<(String, Option<String>)> {
    let said = run(&repo.project.repo, &["worktree", "list", "--porcelain", "-z"]);
    let mut found: Vec<(String, Option<String>)> = Vec::new();
    for field in said.split('\0') {
        if let Some(path) = field.strip_prefix("worktree ") {
            found.push((path.to_string(), None));
        } else if field == "locked" {
            found.last_mut().expect("a worktree").1 = Some(String::new());
        } else if let Some(reason) = field.strip_prefix("locked ") {
            found.last_mut().expect("a worktree").1 = Some(reason.to_string());
        }
    }
    found.remove(0);
    found.sort();
    found
}

async fn listed_by_the_engine(repo: &Repo) -> Vec<(String, Option<String>)> {
    let mut found: Vec<(String, Option<String>)> = (listed(&repo.project.repo).await.expect("listed").into_iter())
        .map(|worktree| (worktree.path.display().to_string(), worktree.locked))
        .collect();
    found.sort();
    found
}

// Git's own list is the reference: worktrees unlocked, locked with a reason and with none, with a line break in the
// path and with the directory gone. Beside it, a `gitdir` written by a relative path, as newer gits write it, and an
// entry with none, as one being added has, which git does not list either. Fails where a path or a reason is read
// otherwise than git reads it.
#[tokio::test]
async fn the_worktrees_listed_from_gits_records_are_those_git_lists() {
    let repo = Repo::new("true");
    assert!(listed_by_the_engine(&repo).await.is_empty(), "no worktree yet");
    let at = |name: &str| repo.data.join(name).display().to_string();
    for name in ["plain", "said", "bare", "two\nlines", "gone"] {
        run(
            &repo.project.repo,
            &["worktree", "add", "-q", "--detach", &at(name), "main"],
        );
    }
    run(
        &repo.project.repo,
        &["worktree", "lock", "--reason", "mine", &at("said")],
    );
    run(&repo.project.repo, &["worktree", "lock", &at("bare")]);
    std::fs::remove_dir_all(at("gone")).expect("taken away");
    std::fs::create_dir(repo.project.repo.join(".git/worktrees/half")).expect("an entry being added");
    let gits = listed_by_git(&repo);
    assert_eq!(gits.len(), 5, "{gits:?}");
    assert_eq!(listed_by_the_engine(&repo).await, gits);
    // From `<repository>/.git/worktrees/plain` up to the directory the repository and the data directory share.
    let records = std::fs::canonicalize(repo.project.repo.join(".git/worktrees/plain")).expect("the entry");
    let plain = std::fs::canonicalize(at("plain")).expect("the worktree");
    let shared = records
        .ancestors()
        .find(|above| plain.starts_with(above))
        .expect("shared");
    let up = records.strip_prefix(shared).expect("below").components().count();
    let relative = Path::new(&"../".repeat(up))
        .join(plain.strip_prefix(shared).expect("below"))
        .join(".git");
    std::fs::write(records.join("gitdir"), format!("{}\n", relative.display())).expect("written");
    assert_eq!(listed_by_the_engine(&repo).await, gits);
}

/// The linked worktrees `git worktree list` gives from `dir`, the first it gives being the main one, their paths as
/// the bytes git says.
fn linked_by_git(dir: &Path) -> Vec<(std::path::PathBuf, Option<String>)> {
    use std::os::unix::ffi::OsStrExt;
    let said = std::process::Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(["worktree", "list", "--porcelain", "-z"])
        .output()
        .expect("git runs");
    assert!(said.status.success(), "{said:?}");
    let mut found: Vec<(std::path::PathBuf, Option<String>)> = Vec::new();
    for field in said.stdout.split(|byte| *byte == 0) {
        if let Some(path) = field.strip_prefix(b"worktree ") {
            found.push((std::ffi::OsStr::from_bytes(path).into(), None));
        } else if let Some(reason) = field.strip_prefix(b"locked") {
            let reason = reason.strip_prefix(b" ").unwrap_or(reason);
            found.last_mut().expect("a worktree").1 = Some(String::from_utf8_lossy(reason).into_owned());
        }
    }
    found.remove(0);
    found.sort();
    found
}

// Git's own list is the reference, for what the list above does not hold: a lock's reason with a line break in it and
// spaces around it, a worktree added through a link and one whose name ends in a space, on Linux a path that is not
// UTF-8, and the list asked from a repository that is itself a linked worktree. Fails where one of these is read
// otherwise than git reads it. About a tenth of a second.
#[tokio::test]
async fn the_worktrees_listed_keep_the_reasons_and_paths_git_gives_wherever_they_are_asked_from() {
    let repo = Repo::new("true");
    let real = repo.data.join("real");
    std::fs::create_dir(&real).expect("made");
    std::os::unix::fs::symlink(&real, repo.data.join("link")).expect("a link");
    let through = repo.data.join("link/through").display().to_string();
    let spaced = repo.data.join("ends in a space ").display().to_string();
    for dir in [&through, &spaced] {
        run(&repo.project.repo, &["worktree", "add", "-q", "--detach", dir, "main"]);
    }
    run(
        &repo.project.repo,
        &["worktree", "lock", "--reason", " \ttwo\nlines of it \n", &through],
    );
    #[cfg(target_os = "linux")]
    {
        use std::os::unix::ffi::OsStrExt;
        let odd = repo.data.join(std::ffi::OsStr::from_bytes(b"not-\xff-utf8"));
        let added = std::process::Command::new("git")
            .arg("-C")
            .arg(&repo.project.repo)
            .args(["worktree", "add", "-q", "--detach"])
            .arg(&odd)
            .arg("main")
            .status()
            .expect("git runs");
        assert!(added.success());
    }
    for asked in [repo.project.repo.clone(), through.clone().into()] {
        let gits = linked_by_git(&asked);
        assert!(gits.len() >= 2, "{gits:?}");
        let main = std::fs::canonicalize(&repo.project.repo).expect("the repository");
        let mut ours: Vec<(std::path::PathBuf, Option<String>)> = (listed(&asked).await.expect("listed").into_iter())
            .filter(|worktree| worktree.path != main)
            .map(|worktree| (worktree.path, worktree.locked))
            .collect();
        ours.sort();
        assert_eq!(ours, gits, "asked from {}", asked.display());
    }
}
