//! The acts' git against a repository made for each test, with a file committed on its main branch.

use std::path::{Path, PathBuf};

use flow::agents::fill;
use store::WorkNumber;
use tokio::sync::Mutex;

use super::*;

mod advance;
mod cut;
mod follow;
mod local_host;
mod protected_changes;
mod restoring;
mod sent_back;
mod sent_texts;
mod short;
pub(crate) mod starts;

/// Why a merge was refused, where it was refused for another cause than a moved main.
fn failed(refused: NotMerged) -> String {
    match refused {
        NotMerged::Failed(failed) => failed.why,
        moved => panic!("refused for a moved main: {moved:?}"),
    }
}

/// A repository with one commit on `main`, a data directory beside it, and the project they make.
pub(crate) struct Repo {
    _dir: tempfile::TempDir,
    pub project: Project,
    /// The command that checks the project where its repository is the host, as its declaration names it.
    pub check: String,
    pub data: PathBuf,
}

/// What `blocking_settings` printed where git succeeded; a git that failed or could not start stops the test with what it
/// said.
fn settings_git(dir: &Path, args: &[&str]) -> String {
    let out = blocking_settings(dir, args).expect("git starts");
    assert!(
        out.status.success(),
        "{args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).into_owned()
}

/// Runs git in the directory, which must pass, and gives its output.
pub(crate) fn run(dir: &Path, args: &[&str]) -> String {
    let output = std::process::Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .output()
        .expect("git runs");
    assert!(
        output.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8_lossy(&output.stdout).trim_end().to_string()
}

/// Runs `starting` with a look at the repository's worktrees, which takes `lock` and then lists them. The look is polled
/// after `starting` on every poll, so it takes `lock` in the poll where `starting` waits on git after letting `lock` go.
/// Git unlocks a worktree only after its files are written, so the listing still shows `locked initializing`. Gives what
/// `starting` gives, and the listing.
pub(crate) async fn started_and_listed<T>(
    starting: impl Future<Output = T>,
    lock: &Mutex<()>,
    repo: &Path,
) -> (T, String) {
    let other = async {
        let held = lock.lock().await;
        (held, run(repo, &["worktree", "list", "--porcelain"]))
    };
    let (started, (_held, listed)) = tokio::join!(biased; starting, other);
    (started, listed)
}

/// Runs git in the directory, which may fail, and says whether it passed and what it said on its standard error.
pub(crate) fn tried(dir: &Path, args: &[&str]) -> (bool, String) {
    let output = std::process::Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .output()
        .expect("git runs");
    (
        output.status.success(),
        String::from_utf8_lossy(&output.stderr).into_owned(),
    )
}

/// Every file under the directory but git's own, by its path from the directory, in order.
pub(crate) fn files_on_disk(dir: &Path) -> Vec<String> {
    fn walk(base: &Path, at: &Path, found: &mut Vec<String>) {
        for entry in std::fs::read_dir(at).expect("the directory is read") {
            let path = entry.expect("an entry of the directory").path();
            if path.file_name().is_some_and(|name| name == ".git") {
                continue;
            }
            if path.is_dir() {
                walk(base, &path, found);
            } else {
                let relative = path.strip_prefix(base).expect("the file is under the directory");
                found.push(relative.to_string_lossy().into_owned());
            }
        }
    }
    let mut found = Vec::new();
    walk(dir, dir, &mut found);
    found.sort();
    found
}

/// A repository with a sparse checkout in this mode, `cone`, `sparse-index` or `non-cone`, selecting `show` and the
/// root's files but not `hide`; and a work whose one commit adds a file in each directory, while main adds one in
/// `show`, so that the two merge without a conflict.
pub(crate) async fn sparse_repo(mode: &str) -> (Repo, Place) {
    let repo = Repo::new("true");
    // Git sets `extensions.worktreeConfig` for any sparse checkout, which a project has to allow.
    repo.project.allowed.set(vec!["extensions.worktreeconfig".to_string()]);
    let dir = &repo.project.repo;
    for directory in ["show", "hide"] {
        std::fs::create_dir(dir.join(directory)).unwrap();
        std::fs::write(dir.join(directory).join("old.txt"), "Old.\n").unwrap();
    }
    run(dir, &["add", "-A"]);
    run(dir, &["commit", "-q", "-m", "Two directories"]);
    let place = repo.place(WORK);
    start(&repo.project, &place, "main", "main", ()).await.unwrap();
    for file in ["show/new.txt", "hide/new.txt"] {
        std::fs::write(place.dir.join(file), "From the work.\n").unwrap();
    }
    run(&place.dir, &["add", "-A"]);
    run(&place.dir, &["commit", "-q", "-m", "Two additions"]);
    commit(dir, "show/main.txt", "Only on main.\n");
    match mode {
        "cone" => {
            run(dir, &["sparse-checkout", "init", "--cone"]);
            run(dir, &["sparse-checkout", "set", "show"]);
        }
        "sparse-index" => {
            run(dir, &["sparse-checkout", "init", "--cone", "--sparse-index"]);
            run(dir, &["sparse-checkout", "set", "show"]);
        }
        "non-cone" => {
            run(dir, &["sparse-checkout", "set", "--no-cone", "/greeting.txt", "/show/"]);
        }
        other => panic!("no sparse checkout mode {other}"),
    }
    assert!(!dir.join("hide").exists(), "{mode}: the checkout is sparse");
    (repo, place)
}

/// Writes the file in the directory and commits it there.
pub(crate) fn commit(dir: &Path, file: &str, text: &str) -> String {
    std::fs::write(dir.join(file), text).expect("the file is written");
    run(dir, &["add", file]);
    run(dir, &["commit", "-q", "-m", &format!("Write {file}")]);
    run(dir, &["rev-parse", "HEAD"])
}

/// Leaves the work's branch in the worktree `dir` holding two commits of main neither of which holds the other: it
/// merges the branch `other` of the repository `main` before main does, commits `src/lib.rs`, and takes in main's
/// commit of `beside.txt`; main then merges `other`, which holds `other.txt`. The commit of `other` is dated after the
/// one beside it, so that `git merge-base` gives that one of the two.
pub(crate) fn two_of_main(main: &Path, dir: &Path) {
    two_of_main_with(main, dir, "beside.txt");
}

/// [`two_of_main`], main's commit beside `other` writing `beside`.
pub(crate) fn two_of_main_with(main: &Path, dir: &Path, beside: &str) {
    run(main, &["checkout", "-q", "-b", "other"]);
    std::fs::write(main.join("other.txt"), "Other.\n").expect("the file is written");
    run(main, &["add", "other.txt"]);
    let committed = std::process::Command::new("git")
        .arg("-C")
        .arg(main)
        .env("GIT_COMMITTER_DATE", "@4000000000 +0000")
        .args(["commit", "-q", "-m", "Other"])
        .status()
        .expect("git runs");
    assert!(committed.success());
    run(main, &["checkout", "-q", "main"]);
    commit(main, beside, "Beside.\n");
    run(dir, &["merge", "-q", "--no-ff", "--no-edit", "other"]);
    std::fs::create_dir_all(dir.join("src")).expect("the directory is made");
    commit(dir, "src/lib.rs", "pub fn greet() {}\n");
    run(dir, &["merge", "-q", "--no-edit", "main"]);
    run(main, &["merge", "-q", "--no-edit", "other"]);
}

/// Writes an untracked file ignored by this repository's own exclude list.
pub(crate) fn write_ignored(dir: &Path, file: &str, text: &str) {
    use std::io::Write;

    let info = dir.join(".git/info");
    std::fs::create_dir_all(&info).unwrap();
    let mut exclude = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(info.join("exclude"))
        .unwrap();
    writeln!(exclude, "\n/{file}").unwrap();
    std::fs::write(dir.join(file), text).unwrap();
}

/// What the checkout in `dir` holds, written out for a test to compare before and after a call that must leave it as it
/// was: every reference, `HEAD`, the entries of the index, and each file outside `.git` with its bytes, the ignored
/// files among them.
pub(crate) fn checkout_state(dir: &Path) -> String {
    fn files(root: &Path, at: &Path, out: &mut Vec<String>) {
        let mut paths: Vec<PathBuf> = std::fs::read_dir(at)
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .collect();
        paths.sort();
        for path in paths {
            if path == root.join(".git") {
                continue;
            }
            if path.is_dir() {
                files(root, &path, out);
            } else {
                let bytes = std::fs::read(&path).unwrap();
                let name = path.strip_prefix(root).unwrap().display().to_string();
                out.push(format!("{name}: {}", String::from_utf8_lossy(&bytes)));
            }
        }
    }
    let mut held = Vec::new();
    files(dir, dir, &mut held);
    format!(
        "{}\nHEAD {}\n{}\n{}",
        run(dir, &["for-each-ref", "--format=%(refname) %(objectname)"]),
        run(dir, &["rev-parse", "HEAD"]),
        run(dir, &["ls-files", "--stage"]),
        held.join("\n")
    )
}

/// Every branch of the repository in `dir` but `main`, each with the commit it is at.
pub(crate) fn other_branches(dir: &Path) -> String {
    run(
        dir,
        &["for-each-ref", "--format=%(refname) %(objectname)", "refs/heads"],
    )
    .lines()
    .filter(|line| !line.starts_with("refs/heads/main "))
    .collect::<Vec<_>>()
    .join("\n")
}

/// Makes the submodule `lib` in the checkout `dir`: a repository of its own with two commits, standing at the first,
/// that main records as a link to that commit, as `git submodule add` does, made without a clone, which Git's default
/// settings refuse from a path. The submodule's commits are made by one start of `git fast-import`, which writes the
/// files of neither; one forced checkout of the first writes its file.
fn make_submodule(dir: &Path) {
    let lib = dir.join("lib");
    std::fs::create_dir(&lib).unwrap();
    run(&lib, &["init", "-q", "-b", "main"]);
    let stream = commit_command(
        "main",
        1_700_000_000,
        "Write x.txt",
        None,
        &file_command("x.txt", "One.\n"),
    ) + &commit_command(
        "main",
        1_700_000_001,
        "Write y.txt",
        None,
        &file_command("y.txt", "Two.\n"),
    );
    fast_import(&lib, &stream);
    let first = run(&lib, &["rev-parse", "main~1"]);
    run(&lib, &["checkout", "-q", "-f", &first]);
    run(
        dir,
        &["update-index", "--add", "--cacheinfo", &format!("160000,{first},lib")],
    );
    run(dir, &["commit", "-q", "-m", "Record the submodule"]);
}

/// The commands of `git fast-import` that make one commit on the branch `refs/heads/{branch}` by the tests' identity at
/// `seconds` since 1970, on `from` where it is given and on the branch's tip otherwise, with these file `changes`.
pub(crate) fn commit_command(branch: &str, seconds: u64, message: &str, from: Option<&str>, changes: &str) -> String {
    let from = from.map(|from| format!("from {from}\n")).unwrap_or_default();
    format!(
        "commit refs/heads/{branch}\ncommitter Tester <tester@example.com> {seconds} +0000\ndata {}\n{message}\n{from}{changes}\n",
        message.len()
    )
}

/// The command of `git fast-import` that writes the file at `path` with this text.
pub(crate) fn file_command(path: &str, text: &str) -> String {
    format!("M 100644 inline {path}\ndata {}\n{text}\n", text.len())
}

/// A commit on the tip of `main` that makes these file `changes` (commands of `git fast-import`), as the branch
/// `refs/heads/{branch}`, made without touching the checkout, its index or any branch but that one. Gives the commit.
pub(crate) fn commit_with(dir: &Path, branch: &str, changes: &str) -> String {
    let stream = commit_command(branch, 1_700_000_000, "Target", Some("refs/heads/main^0"), changes);
    fast_import(dir, &stream);
    run(dir, &["rev-parse", &format!("refs/heads/{branch}")])
}

/// Runs `git fast-import` in the repository at `dir` on this stream of commands, which must pass.
pub(crate) fn fast_import(dir: &Path, stream: &str) {
    use std::io::Write;
    let mut child = std::process::Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(["fast-import", "--quiet"])
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .expect("git runs");
    child
        .stdin
        .take()
        .expect("git fast-import takes input")
        .write_all(stream.as_bytes())
        .expect("the stream is written");
    let output = child.wait_with_output().expect("git fast-import ends");
    assert!(
        output.status.success(),
        "git fast-import: {}",
        String::from_utf8_lossy(&output.stderr)
    );
}

/// Adds one commit to `main` of the repository for each of `commits`, in order, in one start of `git fast-import`, so
/// that a history of many commits costs one start of git where [`commit`] costs several for each. Each commit is at
/// its time in seconds since 1970, and writes its path with its text, or removes the path where its text is none. The
/// first is made on the tip of `main`, which must hold a commit. Gives the ids of the commits it made, oldest first.
pub(crate) fn history(dir: &Path, commits: &[(u64, &str, Option<&str>)]) -> Vec<String> {
    let mut stream = String::new();
    for (index, (seconds, path, text)) in commits.iter().enumerate() {
        let who = format!("Tester <tester@example.com> {seconds} +0000");
        let message = format!("Write {path}");
        stream += &format!(
            "commit refs/heads/main\nauthor {who}\ncommitter {who}\ndata {}\n{message}\n",
            message.len()
        );
        if index == 0 {
            stream += "from refs/heads/main^0\n";
        }
        match text {
            Some(text) => stream += &format!("M 100644 inline {path}\ndata {}\n{text}\n", text.len()),
            None => stream += &format!("D {path}\n"),
        }
    }
    fast_import(dir, &stream);
    let made = run(dir, &["rev-list", "--reverse", "--first-parent", "refs/heads/main"]);
    let made: Vec<String> = made.lines().map(str::to_string).collect();
    made[made.len() - commits.len()..].to_vec()
}

/// Waits until the file is there, as a command a test runs says it has begun by making it, looking every millisecond;
/// for ten seconds at most.
pub(crate) async fn appears(file: &Path) {
    let began = std::time::Instant::now();
    while !file.exists() {
        assert!(
            began.elapsed() < std::time::Duration::from_secs(10),
            "{} did not appear",
            file.display()
        );
        tokio::time::sleep(std::time::Duration::from_millis(1)).await;
    }
}

/// Holds the lock until something waits for it, and then lets it go to what waits. Before each look `still` checks
/// that nothing the lock holds back has gone on, and fails the test where something has. The lock is fair: a release
/// hands it at once to what waits, so that taking it again just after fails where something waits and passes where
/// nothing does. For ten seconds of real time at most.
pub(crate) async fn held_until_waited_for<'a>(
    lock: &'a tokio::sync::Mutex<()>,
    guard: tokio::sync::MutexGuard<'a, ()>,
    mut still: impl FnMut(),
) {
    let began = std::time::Instant::now();
    let mut guard = guard;
    loop {
        still();
        drop(guard);
        match lock.try_lock() {
            Err(_) => return,
            Ok(again) => guard = again,
        }
        assert!(
            began.elapsed() < std::time::Duration::from_secs(10),
            "nothing waited for the lock"
        );
        tokio::time::sleep(std::time::Duration::from_millis(5)).await;
    }
}

/// The installation's tag the tests' places are named with.
pub(crate) const TAG: &str = "0a1b2c3d";

impl Repo {
    /// The work's place in this repository's data directory.
    pub(crate) fn place(&self, work: WorkNumber) -> Place {
        place(&self.data, TAG, work)
    }

    /// The local host as the installation makes it, with the words of this repository's file of the tool `run_tests`,
    /// which every check of the host needs.
    pub(crate) fn local(&self) -> crate::host::Local {
        let text = include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../flow/agents/tools/run_tests.toml"
        ));
        let tool: flow::agents::Tool = toml::from_str(text).expect("the file of run_tests reads");
        crate::host::Local::new(self.project.clone(), self.check.clone()).saying(Some(&tool))
    }

    /// A new repository, whose check is this command: a copy of the one [`make`] makes, made once.
    pub(crate) fn new(check: &str) -> Repo {
        Repo::made_once(check, "repository", "", |_| ())
    }

    /// A new repository made by `git init` given these arguments, as its object format or its reference format: git
    /// that cannot make one fails the test that asks for it, and does not skip it.
    pub(crate) fn initialized(check: &str, kind: &str, init: &[&str]) -> Repo {
        Repo::made_by(check, kind, "", init, |_| ())
    }

    /// A new repository whose check is this command and whose main records the submodule `lib` ([`make_submodule`]), a
    /// copy of one made once. Gives it, the submodule's first commit, where the checkout holds it, and its second.
    pub(crate) fn with_a_submodule(check: &str) -> (Repo, String, String) {
        let repo = Repo::made_once(check, "submodule", "", |made| make_submodule(&made.join("repo")));
        let ids = run(&repo.project.repo.join("lib"), &["rev-parse", "HEAD", "main"]);
        let mut ids = ids.lines().map(str::to_string);
        let (first, second) = (
            ids.next().expect("the first commit"),
            ids.next().expect("the second commit"),
        );
        (repo, first, second)
    }

    /// A repository and its data directory, whose check is this command, copied from the one made once for its
    /// content: the repository [`make`] makes, and what `more` then makes in the directory that holds `repo` and
    /// `data`, as `source`, the text of the file that calls, says it.
    ///
    /// The one made once is in the directory of the test program's build, where the next test's process finds it:
    /// making one takes four runs of git and more, a copy one. Its name is a hash of `kind`, `source` and the source of
    /// this file, which holds [`make`], so that a change of either makes another one. It is made whole under another
    /// name and then named at once, so that a test, in this process or another, finds it whole or not at all, and
    /// never one made by other code. The copy's index is brought up to date with its files, which are new files to
    /// the system, as git would find them anyway.
    pub(crate) fn made_once(check: &str, kind: &str, source: &str, more: impl FnOnce(&Path)) -> Repo {
        Repo::made_by(check, kind, source, &[], more)
    }

    /// As [`Repo::made_once`], the repository made by `git init` given these arguments beside the ones every test's has.
    fn made_by(check: &str, kind: &str, source: &str, init: &[&str], more: impl FnOnce(&Path)) -> Repo {
        use std::hash::{Hash, Hasher};
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        (kind, source, init, include_str!("tests.rs")).hash(&mut hasher);
        let program = std::env::current_exe().expect("the test program's path");
        let build = (program.parent().and_then(Path::parent)).expect("the directory of the test program's build");
        let made = build
            .join("carry-tests")
            .join(format!("{kind}-{:016x}", hasher.finish()));
        if !made.is_dir() {
            let tests = made.parent().expect("the directory of the tests' repositories");
            std::fs::create_dir_all(tests).expect("the directory of the tests' repositories is made");
            let making = tempfile::tempdir_in(tests).expect("a directory to make it in");
            let whole = making.path().join("made");
            make(&whole.join("repo"), init);
            std::fs::create_dir_all(whole.join("data")).expect("the data directory is made");
            more(&whole);
            if let Err(e) = std::fs::rename(&whole, &made) {
                // A test in another process made it first, under the same name, from the same content.
                assert!(made.is_dir(), "{} cannot be named: {e}", made.display());
            }
        }
        let dir = tempfile::tempdir().expect("a directory");
        copied(&made, dir.path());
        let (repo, data) = (dir.path().join("repo"), dir.path().join("data"));
        run(&repo, &["update-index", "-q", "--refresh"]);
        Repo {
            _dir: dir,
            project: Project {
                repo,
                main: "main".to_string(),
                slots: Some(1),
                allowed_config: Vec::new(),
                github: None,
                commits: crate::acts::writes().commits,
                identity: crate::settings::Shared::new(tester()),
                allowed: Default::default(),
            },
            check: check.to_string(),
            data,
        }
    }
}

/// Who the tests' repositories' commits are by, as their configuration names it ([`make`]): the installation's identity
/// of the tests' projects, so that what the tests commit is by it.
pub(crate) fn tester() -> crate::settings::Identity {
    crate::settings::Identity {
        name: "Tester".to_string(),
        email: "tester@example.com".to_string(),
    }
}

/// Makes the repository [`Repo::made_once`] copies at `repo`: on its main branch, with a greeting committed. Its
/// configuration names the identity of the tests' commits, signs nothing, and runs no maintenance of git's own after a
/// commit, a fetch or a push, which no test reads and which would start one more program each time.
fn make(repo: &Path, init: &[&str]) {
    std::fs::create_dir_all(repo).unwrap();
    let mut args = vec!["init", "-q", "-b", "main"];
    args.extend(init);
    run(repo, &args);
    no_maintenance(&repo.join(".git"));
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
    commit(repo, "greeting.txt", "Hello.\n");
}

/// Turns off git's maintenance after a commit, a fetch or a push in the repository whose git directory this is, as
/// `git config maintenance.auto false` writes it.
pub(crate) fn no_maintenance(git_dir: &Path) {
    let mut config = (std::fs::OpenOptions::new().append(true))
        .open(git_dir.join("config"))
        .expect("the repository's config opens");
    std::io::Write::write_all(&mut config, b"[maintenance]\n\tauto = false\n")
        .expect("the repository's config is written");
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

pub(super) const WORK: WorkNumber = WorkNumber(1);

/// The item and the work whose commits these are.
pub(crate) const WHOSE: Whose = Whose {
    item: store::ItemNumber(36),
    work: WORK,
};

/// The name of the work's merge.
const NAME: &str = "Say goodbye as well";

/// Merges main's head at `main` into the branch checked out in the worktree as the first run of a cell that takes main
/// in merges it ([`merge_as`], which sets aside what stands in its way, with the words of a run's merge), and gives the
/// branch's head after it and whether that commit is this merge; where the branch holds main's head already, its head
/// as it is, and whether it is this merge, made before.
pub(crate) async fn take_main_in(
    dir: &Path,
    main: &str,
    project: &Project,
    whose: Whose,
) -> Result<(String, bool), String> {
    let slots = [("main", project.main.as_str()), ("head", main), ("run", "1")];
    let message = whose.ending(&project.commits, &fill(&project.commits.run, &slots));
    if said(Git::Read, dir, &["merge-base", "--is-ancestor", main, "HEAD"])
        .await?
        .ok
    {
        let (head, ours) = head_merged_as(dir, main, &message).await?;
        return Ok((head, ours.is_some()));
    }
    Ok((merge_as(dir, main, &message, &project.identity.get()).await?, true))
}

#[test]
fn a_place_is_named_by_the_work_and_the_installation() {
    let place = place(Path::new("/data"), TAG, WORK);
    assert_eq!(place.branch, "work-1-0a1b2c3d");
    assert_eq!(place.reference(), "refs/heads/work-1-0a1b2c3d");
    assert_eq!(place.dir, Path::new("/data/worktrees/1-0a1b2c3d"));
    let installation = Uuid::parse_str("6a1f3c2e-8d4b-4e7a-9c5f-2b8e1d0a7f43").unwrap();
    assert_eq!(tag(&installation), "6a1f3c2e");
}

// Of the commits a branch holds and main does not, each whose author or committer is not the identity is named, newest
// first, with who wrote and who committed it; a commit on main is not, whoever made it. Fails where main's commits are
// read, or where another author or another committer alone is not seen.
#[tokio::test]
async fn the_commits_not_by_the_identity_are_those_the_branch_holds_and_main_does_not() {
    let repo = Repo::new("true");
    let dir = &repo.project.repo;
    let as_other = ["-c", "user.name=Other", "-c", "user.email=other@example.com"];
    run(
        dir,
        &[&as_other[..], &["commit", "-q", "--allow-empty", "-m", "Main's"]].concat(),
    );
    let main = run(dir, &["rev-parse", "HEAD"]);
    run(dir, &["switch", "-q", "-c", "side"]);
    commit(dir, "mine.txt", "Mine.\n");
    let identity = tester();
    assert_eq!(not_by(dir, &main, "side", &identity).await, Ok(Vec::new()));
    let empty = ["commit", "-q", "--allow-empty", "-m"];
    run(
        dir,
        &[
            &empty[..],
            &["Written by another", "--author=Other <other@example.com>"],
        ]
        .concat(),
    );
    let written = run(dir, &["rev-parse", "HEAD"]);
    let by_tester = "--author=Tester <tester@example.com>";
    run(
        dir,
        &[&as_other[..], &empty[..], &["Committed by another", by_tester]].concat(),
    );
    let committed = run(dir, &["rev-parse", "HEAD"]);
    commit(dir, "after.txt", "After.\n");
    let (other, ours) = ("Other <other@example.com>".to_string(), identity.written());
    assert_eq!(
        not_by(dir, &main, "side", &identity).await,
        Ok(vec![
            NotBy {
                commit: committed,
                author: ours.clone(),
                committer: other.clone()
            },
            NotBy {
                commit: written,
                author: other,
                committer: ours
            },
        ])
    );
}

// A `.mailmap` an agent commits on its branch, which maps another to the identity, does not make a commit by another
// pass for one by the identity: git-log(1) says `%an` and `%ae` are the author's name and address as the commit holds
// them, and only `%aN` and `%aE` respect `.mailmap`, whatever `log.mailmap` says; the commit pushed holds the other.
// Fails where the look reads names through `.mailmap`.
#[tokio::test]
async fn a_mailmap_that_maps_another_to_the_identity_does_not_hide_a_commit_by_another() {
    let repo = Repo::new("true");
    let dir = &repo.project.repo;
    let main = run(dir, &["rev-parse", "HEAD"]);
    run(dir, &["switch", "-q", "-c", "side"]);
    let other = "Other <other@example.com>";
    commit(dir, ".mailmap", &format!("Tester <tester@example.com> {other}\n"));
    let as_other = ["-c", "user.name=Other", "-c", "user.email=other@example.com"];
    run(
        dir,
        &[&as_other[..], &["commit", "-q", "--allow-empty", "-m", "Another's"]].concat(),
    );
    let theirs = run(dir, &["rev-parse", "HEAD"]);
    run(dir, &["config", "log.mailmap", "true"]);
    assert_eq!(
        not_by(dir, &main, "side", &tester()).await,
        Ok(vec![NotBy {
            commit: theirs,
            author: other.to_string(),
            committer: other.to_string()
        }])
    );
}

#[tokio::test]
async fn start_twice_gives_one_worktree() {
    let repo = Repo::new("true");
    let main = run(&repo.project.repo, &["rev-parse", "main"]);
    let first = start(&repo.project, &repo.place(WORK), "main", "main", ())
        .await
        .expect("the work starts");
    assert_eq!(first.place, repo.place(WORK));
    assert_eq!(first.from, main);
    assert!(first.place.dir.join("greeting.txt").is_file());
    let again = start(&repo.project, &repo.place(WORK), "main", "main", ())
        .await
        .expect("the work starts again");
    assert_eq!((&again.place, &again.from), (&first.place, &first.from));
    // The branch was there already the second time.
    assert!(!first.kept && again.kept);
    let worktrees = run(&repo.project.repo, &["worktree", "list", "--porcelain"]);
    assert_eq!(worktrees.lines().filter(|l| l.starts_with("worktree ")).count(), 2);
}

#[tokio::test]
async fn a_branch_made_at_another_commit_still_says_the_commit_of_main_it_started_from() {
    let repo = Repo::new("true");
    let dir = &repo.project.repo;
    let main = run(dir, &["rev-parse", "main"]);
    // A branch of someone's, two commits past main.
    run(dir, &["switch", "-q", "-c", "old"]);
    commit(dir, "old.txt", "Old.\n");
    let old = commit(dir, "older.txt", "Older.\n");
    run(dir, &["switch", "-q", "main"]);
    let started = start(&repo.project, &repo.place(WORK), &old, &main, ())
        .await
        .expect("the work starts");
    assert_eq!(run(dir, &["rev-parse", &started.place.reference()]), old);
    assert_eq!(
        started.from, main,
        "from is where the branch left main, not where it was made"
    );
    assert!(started.place.dir.join("older.txt").is_file());
    assert_eq!(
        run(dir, &["rev-parse", "refs/heads/old"]),
        old,
        "the branch it continues is let be"
    );
    // Given again with the head of main to start at, the branch is the one made, and says the same.
    let again = start(&repo.project, &repo.place(WORK), &main, &main, ())
        .await
        .expect("the work starts again");
    assert!(again.kept);
    assert_eq!(again.from, main);
    assert_eq!(run(dir, &["rev-parse", &again.place.reference()]), old);
}

#[tokio::test]
async fn a_start_at_a_commit_that_shares_no_history_with_main_leaves_no_branch_behind() {
    let repo = Repo::new("true");
    let dir = &repo.project.repo;
    let main = run(dir, &["rev-parse", "main"]);
    // A branch with a history of its own, as an orphan branch has: git finds no commit it shares with main.
    run(dir, &["switch", "-q", "--orphan", "lone"]);
    let lone = commit(dir, "lone.txt", "Alone.\n");
    run(dir, &["switch", "-q", "main"]);
    let place = repo.place(WORK);
    let refused = start(&repo.project, &place, &lone, &main, ())
        .await
        .expect_err("the start is refused");
    assert!(refused.contains("no history in common with main"), "{refused}");
    // Such a branch can never be merged into main. A start that fails over it must not leave the work's branch made at
    // it: the branch made, a later start takes it up as it is and fails the same way, whatever the item is then made
    // to continue (a start made once is not made again from what its item continues).
    assert!(
        !branch_made(&repo.project, &place).await.unwrap(),
        "the start failed, and the work's branch is made at the commit that shares nothing with main"
    );
    assert!(!place.dir.exists(), "no worktree is made");
    // Corrected to a commit that shares history with main, the same work starts.
    let started = start(&repo.project, &place, &main, &main, ())
        .await
        .expect("it starts from main");
    assert_eq!(started.from, main);
}

#[tokio::test]
async fn a_branch_is_made_already_where_a_start_made_it() {
    let repo = Repo::new("true");
    let place = repo.place(WORK);
    assert!(!branch_made(&repo.project, &place).await.unwrap());
    start(&repo.project, &place, "main", "main", ()).await.unwrap();
    assert!(branch_made(&repo.project, &place).await.unwrap());
}

#[test]
fn a_works_branch_is_named_by_a_number_and_an_installations_tag_of_any_installation() {
    for name in ["work-1-0a1b2c3d", "work-226-ffffffff", "work-80-26e0fade"] {
        assert!(is_a_works_branch(name), "{name}");
    }
    for name in [
        "work-1",
        "work--0a1b2c3d",
        "work-x-0a1b2c3d",
        "work-1-0a1b2c3",
        "work-1-0a1b2c3de",
        "work-1-0a1b2c3g",
        "research-1-0a1b2c3d",
        "feature/work-1-0a1b2c3d",
        "",
    ] {
        assert!(!is_a_works_branch(name), "{name}");
    }
}

// A branch is a work's of this installation where its name is the one the installation gives the work's branch: its
// number, then the installation's tag. Another installation's work's branch, and any other name, is no work's of this
// one. Fails where a branch of another installation is taken for this one's work of the same number.
#[test]
fn a_branch_is_the_work_whose_number_and_installations_tag_its_name_holds() {
    let tag = "0a1b2c3d";
    assert_eq!(
        work_of(&place(Path::new("/data"), tag, WorkNumber(226)).branch, tag),
        Some(WorkNumber(226))
    );
    for name in [
        "work-226-ffffffff",
        "work-0226-0a1b2c3d",
        "work--0a1b2c3d",
        "work-x-0a1b2c3d",
        "work-2260a1b2c3d",
        "main",
        "",
    ] {
        assert_eq!(work_of(name, tag), None, "{name}");
    }
}

// Every git command of the engine's is made by `build`, through the entry of `crate::programs`: started by its path,
// so that the standard library starts it with `posix_spawn`, not `fork`, given the settings of `SAFE` before its own
// arguments, and given of the engine's environment only what is kept, with what the command is given beside. It builds
// a command and starts nothing. That the environment is cleared first, for every purpose of git, is held by
// `every_git_command_is_given_safe_and_only_what_is_kept_of_a_cleared_environment` of `crate::programs`; clippy refuses
// a command made anywhere but the entry.
#[test]
fn git_is_started_by_its_path_with_safe_given_only_what_is_kept_of_the_environment() {
    let with = With {
        env: vec![("GIT_SSH_COMMAND".to_string(), "ssh".to_string())],
        ..With::default()
    };
    let git = build(Git::Read, Path::new("/"), &with, &["status"]);
    let program = Path::new(git.get_program());
    assert!(program.is_absolute(), "{}", program.display());
    assert_eq!(program.file_name(), Some(std::ffi::OsStr::new("git")));
    assert_eq!(crate::programs::named(program.as_os_str()), "git");
    let given: Vec<String> = (git.get_envs())
        .filter(|(_, value)| value.is_some())
        .map(|(name, _)| name.to_string_lossy().into_owned())
        .collect();
    let kept = |name: &str| crate::cli::KEPT.contains(&name) || name.starts_with("LC_");
    let beside = ["GIT_SSH_COMMAND", "GIT_TERMINAL_PROMPT"];
    assert!(
        (given.iter()).all(|name| kept(name) || beside.contains(&name.as_str())),
        "{given:?}"
    );
    assert!(given.iter().any(|name| name == "PATH"), "{given:?}");
    let args: Vec<String> = git.get_args().map(|a| a.to_string_lossy().into_owned()).collect();
    assert_eq!(args.last().map(String::as_str), Some("status"));
    assert_eq!(args[..SAFE.len()], SAFE, "SAFE comes first: {args:?}");
    // The engine's own git is given the engine's home, where the owner's git configuration is, and not the agents' empty
    // one (decision agents-have-a-home-of-their-own).
    let given_home = (git.get_envs())
        .find(|(name, _)| *name == "HOME")
        .and_then(|(_, value)| value)
        .map(|value| value.to_string_lossy().into_owned());
    let engine_home = (crate::programs::engine().iter())
        .find(|(name, _)| name == "HOME")
        .map(|(_, value)| value.clone());
    assert_eq!(given_home, engine_home, "{given:?}");
}

// What the settings page does with the installation's file, in git as the engine runs it for the page: with only what is
// kept of the environment and `SAFE`, a file is added and committed, then put back out of the index, and what is
// committed is read. The identity of the commit is the repository's own.
#[test]
fn a_file_is_added_committed_and_put_back_through_the_git_the_engine_runs_for_the_page() {
    let repo = Repo::new("true");
    let dir = &repo.project.repo;
    run(dir, &["config", "user.name", "Someone"]);
    run(dir, &["config", "user.email", "someone@example.invalid"]);
    std::fs::write(dir.join("install.toml"), "one\n").unwrap();
    settings_git(dir, &["add", "--", "install.toml"]);
    settings_git(dir, &["commit", "-q", "-m", "The settings", "--", "install.toml"]);
    assert_eq!(run(dir, &["log", "-1", "--format=%s"]), "The settings");
    assert_eq!(run(dir, &["status", "--porcelain", "--", "install.toml"]), "");
    std::fs::write(dir.join("install.toml"), "two\n").unwrap();
    settings_git(dir, &["add", "--", "install.toml"]);
    assert_eq!(
        run(dir, &["status", "--porcelain", "--", "install.toml"]),
        "M  install.toml"
    );
    settings_git(dir, &["reset", "-q", "--", "install.toml"]);
    assert_eq!(
        run(dir, &["status", "--porcelain", "--", "install.toml"]),
        " M install.toml"
    );
}

// The reads the engine makes in a thread are given the settings of `SAFE`, which stand over what the repository's own
// configuration says: a repository whose configuration names a file-system monitor is read as if it named none.
#[test]
fn a_git_read_in_a_thread_is_given_safe_over_the_repositorys_configuration() {
    let repo = Repo::new("true");
    run(&repo.project.repo, &["config", "core.fsmonitor", "true"]);
    assert_eq!(run(&repo.project.repo, &["config", "--get", "core.fsmonitor"]), "true");
    let read = settings_git(&repo.project.repo, &["config", "--get", "core.fsmonitor"]);
    assert_eq!(read.trim(), "false");
    // The settings page tells a missing branch from a directory that is no repository by how git ended: the question it
    // asks of each project's checkout ends with code 1 and says nothing where there is no such branch, and with code 128
    // and git's words where the directory is no repository.
    let question = |dir: &Path, branch: &str| {
        let branch = format!("refs/heads/{branch}^{{commit}}");
        blocking_settings(
            dir,
            &[
                "rev-parse",
                "--is-inside-work-tree",
                "--show-prefix",
                "--verify",
                "--quiet",
                &branch,
            ],
        )
        .expect("git starts")
    };
    let missing = question(&repo.project.repo, "none");
    assert_eq!(missing.status.code(), Some(1), "{missing:?}");
    assert!(
        missing.stderr.is_empty(),
        "{}",
        String::from_utf8_lossy(&missing.stderr)
    );
    let elsewhere = tempfile::tempdir().unwrap();
    let no_repository = question(elsewhere.path(), "none");
    assert_eq!(no_repository.status.code(), Some(128), "{no_repository:?}");
    assert!(String::from_utf8_lossy(&no_repository.stderr).contains("not a git repository"));
}

// A command run in a worktree may leave directories that do not let their owner take a file out, at any depth: the
// worktree is still taken away, since git alone cannot, and the repository no longer names it.
#[tokio::test]
async fn a_worktree_with_directories_that_cannot_be_written_or_read_is_taken_away() {
    use std::os::unix::fs::PermissionsExt;
    let repo = Repo::new("true");
    let started = start(&repo.project, &repo.place(WORK), "main", "main", ())
        .await
        .unwrap();
    let (outer, inner) = (started.place.dir.join("sealed"), started.place.dir.join("sealed/inner"));
    std::fs::create_dir_all(&inner).unwrap();
    std::fs::write(inner.join("entry"), "x").unwrap();
    for (dir, mode) in [(&inner, 0o555), (&outer, 0o000)] {
        std::fs::set_permissions(dir, std::fs::Permissions::from_mode(mode)).unwrap();
    }
    remove(&repo.project, &repo.place(WORK))
        .await
        .expect("the worktree is taken away");
    assert!(!started.place.dir.exists());
    let worktrees = run(&repo.project.repo, &["worktree", "list", "--porcelain"]);
    assert_eq!(worktrees.lines().filter(|l| l.starts_with("worktree ")).count(), 1);
}

// A worktree the repository names whose directory cannot be looked at, as one that is gone can, may be the one at the
// directory taken away: which it is is not known, and the take away says so, naming it, instead of going on as if it
// were not.
#[tokio::test]
async fn a_worktree_the_repository_names_whose_directory_cannot_be_looked_at_refuses_the_take_away_naming_it() {
    use std::os::unix::fs::PermissionsExt;
    let repo = Repo::new("true");
    let started = start(&repo.project, &repo.place(WORK), "main", "main", ())
        .await
        .unwrap();
    let sealed = repo.data.join("sealed");
    std::fs::create_dir_all(&sealed).unwrap();
    let other = sealed.join("other");
    run(
        &repo.project.repo,
        &["worktree", "add", "-b", "other", other.to_str().unwrap()],
    );
    std::fs::set_permissions(&sealed, std::fs::Permissions::from_mode(0o000)).unwrap();
    let enforced = std::fs::read_dir(&sealed).is_err();
    let taken = take_away(&repo.project, &started.place.dir).await;
    std::fs::set_permissions(&sealed, std::fs::Permissions::from_mode(0o755)).unwrap();
    assert!(enforced, "the machine does not hold a directory to its mode");
    let why = taken.expect_err("a worktree whose directory cannot be looked at is not passed over");
    assert!(why.contains("other"), "{why}");
    assert!(
        started.place.dir.exists(),
        "the worktree at the directory is left as it was"
    );
}

/// The commit the check makes for the work's merge to land where the local repository is the host: main's head and the
/// work's head merged, in the local host's words for it, dated by when the check's run began.
pub(crate) async fn landing(repo: &Repo) -> String {
    let place = repo.place(WORK);
    let main = run(&repo.project.repo, &["rev-parse", "main"]);
    let head = run(&repo.project.repo, &["rev-parse", &place.reference()]);
    let Merged::Clean(tree) = merge_of(&repo.project, &main, &head).await.unwrap() else {
        panic!("the work merges into main");
    };
    let branch = crate::host::Branch {
        work: WORK,
        item: WHOSE.item,
        title: NAME,
        about: "",
        place: &place,
        continues: None,
        batch: false,
    };
    let host = repo.local();
    let mut stop = crate::held::Stop::never();
    let said = crate::host::Host::landing(&host, &branch, &main, &head, &mut stop).await;
    let at = work::Time(1_765_000_000_000);
    land(&repo.project, &place, (&main, &head, &tree), &said.unwrap(), at)
        .await
        .unwrap()
}

// The local host lands the very commit the check made and judged: main moves on to it, and it is a merge of the work's
// head into main, named by the work's merge and ending with the lines that name its item and its work. Given again, as
// after the engine stopped, it finds it landed. Fails where the merge makes a commit of its own, as it did before the
// check made the one to land.
#[tokio::test]
async fn the_merge_lands_the_checked_commit_itself_once() {
    let repo = Repo::new("true");
    let started = start(&repo.project, &repo.place(WORK), "main", "main", ())
        .await
        .unwrap();
    let head = commit(&started.place.dir, "farewell.txt", "Bye.\n");
    let before = run(&repo.project.repo, &["rev-parse", "main"]);
    let checked = landing(&repo).await;
    let merged = merge(&repo.project, &repo.place(WORK), NAME, WHOSE, Some(&checked))
        .await
        .expect("the work merges");
    assert_eq!(merged, checked);
    assert_eq!(run(&repo.project.repo, &["rev-parse", "main"]), checked);
    let parents = run(&repo.project.repo, &["rev-list", "--parents", "-n", "1", "main"]);
    assert_eq!(
        parents,
        format!("{checked} {before} {head}"),
        "a merge of the work's head"
    );
    assert_eq!(
        run(&repo.project.repo, &["log", "-1", "--format=%B", "main"]),
        format!("{NAME}\n\nItem: 36\nWork: W1"),
        "named by the work's merge and ending with the lines that name its item and its work"
    );
    assert!(
        repo.project.repo.join("farewell.txt").is_file(),
        "the checkout is on it"
    );
    assert_eq!(run(&repo.project.repo, &["status", "--porcelain"]), "");
    let again = merge(&repo.project, &repo.place(WORK), NAME, WHOSE, Some(&checked))
        .await
        .expect("merged again");
    assert_eq!(again, checked);
    // A merge that landed is found as long as main's line of first parents holds it.
    let later = commit(&repo.project.repo, "weather.txt", "Sunny.\n");
    let found = merge(&repo.project, &repo.place(WORK), NAME, WHOSE, Some(&checked)).await;
    assert_eq!(found, Ok(checked.clone()));
    assert_eq!(run(&repo.project.repo, &["rev-parse", "main"]), later);
}

#[tokio::test]
async fn a_checked_merge_that_would_overwrite_an_ignored_file_leaves_main_and_the_file() {
    let repo = Repo::new("true");
    let place = repo.place(WORK);
    let started = start(&repo.project, &place, "main", "main", ()).await.unwrap();
    commit(&started.place.dir, "farewell.txt", "Bye.\n");
    let checked = landing(&repo).await;
    let dir = &repo.project.repo;
    let before = run(dir, &["rev-parse", "main"]);
    write_ignored(dir, "farewell.txt", "Mine.\n");

    let result = merge(&repo.project, &place, NAME, WHOSE, Some(&checked)).await;

    assert_eq!(std::fs::read_to_string(dir.join("farewell.txt")).unwrap(), "Mine.\n");
    assert_eq!(run(dir, &["rev-parse", "main"]), before);
    assert_eq!(run(dir, &["status", "--porcelain", "--untracked-files=no"]), "");
    let why = failed(result.expect_err("the checked commit would overwrite the file"));
    assert!(why.contains("farewell.txt") && why.contains("untracked"), "{why}");
}

// The commit the check passed lands only where its first parent is main's head: main moved since the check made it, or
// it is no commit made to be landed, as the branch's head with main merged in that a check of an earlier engine
// passed, and the merge is refused as for a main that moved, with nothing landed. Fails where it lands a commit main is
// merely an ancestor of. A commit main holds only as the second parent of a merge of its own did not land.
#[tokio::test]
async fn the_merge_lands_no_commit_whose_first_parent_is_not_mains_head() {
    let repo = Repo::new("true");
    let started = start(&repo.project, &repo.place(WORK), "main", "main", ())
        .await
        .unwrap();
    let dir = &started.place.dir;
    commit(dir, "farewell.txt", "Bye.\n");
    let checked = landing(&repo).await;
    let moved = commit(&repo.project.repo, "weather.txt", "Sunny.\n");
    let refused = merge(&repo.project, &repo.place(WORK), NAME, WHOSE, Some(&checked)).await;
    let main_moved = NotMerged::Moved {
        main: moved.clone(),
        checked: checked.clone(),
    };
    assert_eq!(refused, Err(main_moved));
    // The branch's head with main merged in, its first parent the work's own commit.
    let (tip, _) = take_main_in(dir, &moved, &repo.project, WHOSE).await.unwrap();
    let refused = merge(&repo.project, &repo.place(WORK), NAME, WHOSE, Some(&tip)).await;
    let not_landed = NotMerged::Moved {
        main: moved.clone(),
        checked: tip.clone(),
    };
    assert_eq!(refused, Err(not_landed.clone()));
    assert_eq!(run(&repo.project.repo, &["rev-parse", "main"]), moved, "nothing landed");
    assert!(!repo.project.repo.join("farewell.txt").exists());
    // Main holds it only as the second parent of a merge of its own: an earlier engine's merge of that head.
    let message = format!("Merge {tip}");
    run(&repo.project.repo, &["merge", "-q", "--no-ff", "-m", &message, &tip]);
    let now = run(&repo.project.repo, &["rev-parse", "main"]);
    let refused = merge(&repo.project, &repo.place(WORK), NAME, WHOSE, Some(&tip)).await;
    let not_landed = NotMerged::Moved {
        main: now,
        checked: tip,
    };
    assert_eq!(refused, Err(not_landed));
}

// Moving main on to the commit runs no hook of the repository, as no other git command of the engine's does. Fails
// where the merge runs `post-merge`, which git runs after a merge that only moves the branch on.
#[tokio::test]
async fn the_merge_runs_no_hook_of_the_repository() {
    let repo = Repo::new("true");
    let started = start(&repo.project, &repo.place(WORK), "main", "main", ())
        .await
        .unwrap();
    commit(&started.place.dir, "farewell.txt", "Bye.\n");
    let hooks = repo.project.repo.join(".git/hooks");
    std::fs::create_dir_all(&hooks).unwrap();
    let marked = repo.data.join("hook-ran");
    marking(&hooks.join("post-merge"), &marked);
    let checked = landing(&repo).await;
    merge(&repo.project, &repo.place(WORK), NAME, WHOSE, Some(&checked))
        .await
        .expect("the work merges");
    assert!(!marked.exists(), "the repository's hook was run");
}

// The commit the check made to be landed is kept under the engine's reference while the work waits for its merge, which
// nothing else holds it by, and the reference goes with the work's worktree; taken away again, as after the engine
// stopped, with no reference left. Fails where the commit is not kept, or the reference outlives the work.
#[tokio::test]
async fn the_commit_made_to_be_landed_is_kept_until_the_work_is_taken_away() {
    let repo = Repo::new("true");
    let started = start(&repo.project, &repo.place(WORK), "main", "main", ())
        .await
        .unwrap();
    commit(&started.place.dir, "farewell.txt", "Bye.\n");
    let checked = landing(&repo).await;
    let reference = checked_reference(&repo.place(WORK));
    assert_eq!(run(&repo.project.repo, &["rev-parse", &reference]), checked);
    remove(&repo.project, &repo.place(WORK)).await.expect("taken away");
    assert_eq!(
        run(&repo.project.repo, &["for-each-ref", "refs/wf-agents/checked/"]),
        ""
    );
    remove(&repo.project, &repo.place(WORK))
        .await
        .expect("taken away again");
}

#[tokio::test]
async fn the_merge_needs_the_checkout_on_main() {
    let repo = Repo::new("true");
    start(&repo.project, &repo.place(WORK), "main", "main", ())
        .await
        .unwrap();
    run(&repo.project.repo, &["switch", "-q", "-c", "elsewhere"]);
    let refused = merge(&repo.project, &repo.place(WORK), NAME, WHOSE, None)
        .await
        .expect_err("the merge is refused");
    // A refusal no wait mends keeps its kind, whoever asks the checkout.
    let NotMerged::Failed(refused) = refused else {
        panic!("refused for a moved main: {refused:?}");
    };
    assert_eq!(refused.kind, Some(decide::run::Failure::Other));
    assert!(refused.why.contains("not on the main branch"), "{}", refused.why);
}

/// Writes a program at the path that leaves a mark at `marked` when it is run.
pub(crate) fn marking(path: &Path, marked: &Path) {
    std::fs::write(path, format!("#!/bin/sh\ntouch '{}'\n", marked.display())).unwrap();
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
}

#[tokio::test]
async fn the_start_runs_no_hook_of_the_repository() {
    let repo = Repo::new("true");
    let hooks = repo.project.repo.join(".git/hooks");
    std::fs::create_dir_all(&hooks).unwrap();
    let marked = repo.data.join("hook-ran");
    marking(&hooks.join("post-checkout"), &marked);
    start(&repo.project, &repo.place(WORK), "main", "main", ())
        .await
        .expect("the work starts");
    assert!(!marked.exists(), "the repository's hook was run");
}

/// Names a clean filter, run by this program, for every file of the repository, in its configuration and in the
/// attributes of its own (`info/attributes`), and moves the time of the tracked file at `file` on: the next look at
/// what is uncommitted reads that file again, through the filter.
pub(crate) fn filtering(repo: &Path, program: &Path, file: &Path) {
    run(repo, &["config", "filter.x.clean", &program.display().to_string()]);
    std::fs::write(repo.join(".git/info/attributes"), "* filter=x\n").unwrap();
    let later = std::time::SystemTime::now() + std::time::Duration::from_secs(60);
    (std::fs::File::options().write(true).open(file).unwrap())
        .set_modified(later)
        .unwrap();
}

// The merge into main first looks at what the owner's checkout holds uncommitted, which runs the clean filter the
// configuration names on a tracked file whose time changed, whatever the settings every git command is given: the
// configuration is refused before that look, and the filter does not run.
#[tokio::test]
async fn the_merge_refuses_a_filter_before_it_looks_at_the_owners_checkout() {
    let repo = Repo::new("true");
    let started = start(&repo.project, &repo.place(WORK), "main", "main", ())
        .await
        .unwrap();
    commit(&started.place.dir, "farewell.txt", "Bye.\n");
    let checked = landing(&repo).await;
    let (program, marked) = (repo.data.join("clean"), repo.data.join("clean-ran"));
    marking(&program, &marked);
    filtering(&repo.project.repo, &program, &repo.project.repo.join("greeting.txt"));
    let refused = merge(&repo.project, &repo.place(WORK), NAME, WHOSE, Some(&checked))
        .await
        .expect_err("refused");
    assert!(failed(refused).contains("filter.x.clean"));
    assert!(!marked.exists(), "the clean filter was run");
}

#[tokio::test]
async fn the_merge_refuses_a_repository_whose_configuration_names_a_program() {
    for (key, value) in [
        ("core.fsmonitor", "/bin/true"),
        ("core.hooksPath", "hooks"),
        ("merge.ours.driver", "true"),
        ("filter.lfs.clean", "cat"),
    ] {
        let repo = Repo::new("true");
        let started = start(&repo.project, &repo.place(WORK), "main", "main", ())
            .await
            .unwrap();
        commit(&started.place.dir, "farewell.txt", "Bye.\n");
        let checked = landing(&repo).await;
        run(&repo.project.repo, &["config", key, value]);
        let refused = merge(&repo.project, &repo.place(WORK), NAME, WHOSE, Some(&checked))
            .await
            .expect_err(key);
        let refused = failed(refused);
        assert!(refused.contains(&key.to_ascii_lowercase()), "{key}: {refused}");
        assert!(
            !repo.project.repo.join("farewell.txt").exists(),
            "{key}: nothing was merged"
        );
    }
}

#[tokio::test]
async fn the_start_refuses_a_repository_whose_local_configuration_could_run_a_program() {
    let repo = Repo::new("true");
    run(&repo.project.repo, &["config", "core.pager", "less"]);
    let refused = start(&repo.project, &repo.place(WORK), "main", "main", ())
        .await
        .expect_err("refused");
    assert!(refused.contains("core.pager (local)"), "{refused}");
    assert!(refused.contains("allowed_config"), "{refused}");
    assert!(!repo.place(WORK).dir.exists(), "nothing was made");
}

#[tokio::test]
async fn what_an_included_file_names_is_refused() {
    let repo = Repo::new("true");
    let included = repo.data.join("included.config");
    std::fs::write(&included, "[diff \"word\"]\n\ttextconv = cat\n").unwrap();
    run(
        &repo.project.repo,
        &["config", "include.path", &included.display().to_string()],
    );
    let refused = start(&repo.project, &repo.place(WORK), "main", "main", ())
        .await
        .expect_err("refused");
    assert!(refused.contains("include.path"), "{refused}");
    repo.project.allowed.set(vec!["include.path".to_string()]);
    let refused = start(&repo.project, &repo.place(WORK), "main", "main", ())
        .await
        .expect_err("refused");
    assert!(refused.contains("diff.word.textconv"), "{refused}");
}

#[tokio::test]
async fn a_multiline_git_configuration_value_is_not_read_as_a_key() {
    let repo = Repo::new("true");
    let dir = &repo.project.repo;
    let value = "first line\nlocal\tfilter.x.clean=private value";
    run(dir, &["config", "notes.displayRef", value]);
    configuration(&repo.project, &repo.place(WORK))
        .await
        .expect("the text is one value");
}

#[tokio::test]
async fn configuration_names_included_local_and_worktree_keys_without_values() {
    let repo = Repo::new("true");
    let place = repo.place(WORK);
    start(&repo.project, &place, "main", "main", ()).await.unwrap();
    let dir = &repo.project.repo;
    let included = repo.data.join("included.config");
    std::fs::write(&included, "[diff \"word\"]\n\ttextconv = first private value\n").unwrap();
    run(dir, &["config", "include.path", included.to_str().unwrap()]);
    run(dir, &["config", "extensions.worktreeConfig", "true"]);
    run(
        &place.dir,
        &["config", "--worktree", "filter.x.clean", "second private value"],
    );
    repo.project.allowed.set(vec![
        "include.path".to_string(),
        "extensions.worktreeconfig".to_string(),
    ]);

    let why = configuration(&repo.project, &place)
        .await
        .expect_err("both scopes are guarded");

    assert!(why.contains("diff.word.textconv (local)"), "{why}");
    assert!(why.contains("filter.x.clean (worktree)"), "{why}");
    assert!(!why.contains("private value"), "{why}");
}

#[test]
fn scoped_git_configuration_keeps_values_and_refuses_incomplete_records() {
    let listed = b"global\0merge.default\nunion\0local\0merge.default\ntext\0worktree\0merge.renormalize\0\
                   local\0merge.directoryrenames\n\0local\0notes.displayref\none\nlocal\tfilter.x.clean=value\0";
    let entries: Vec<_> = config_entries(listed)
        .unwrap()
        .into_iter()
        .map(|(scope, key, value)| (scope, key.into_owned(), value))
        .collect();
    let expected = [
        ("global", "merge.default", Some("union")),
        ("local", "merge.default", Some("text")),
        ("worktree", "merge.renormalize", None),
        ("local", "merge.directoryrenames", Some("")),
        ("local", "notes.displayref", Some("one\nlocal\tfilter.x.clean=value")),
    ];
    assert_eq!(
        entries,
        expected.map(|(scope, key, value)| (scope, key.to_string(), value.map(str::as_bytes)))
    );
    for malformed in [
        b"local".as_slice(),
        b"local\0",
        b"local\0name\nsecret",
        b"\0name\0",
        b"local\0\nsecret\0",
    ] {
        let why = config_entries(malformed).expect_err("malformed configuration is refused");
        assert!(!why.contains("secret"), "{why}");
    }
}

#[tokio::test]
async fn an_allowed_key_lets_the_work_start_and_merge() {
    let repo = Repo::new("true");
    run(&repo.project.repo, &["config", "filter.lfs.clean", "cat"]);
    run(&repo.project.repo, &["config", "filter.lfs.smudge", "cat"]);
    repo.project.allowed.set(vec!["filter.lfs.*".to_string()]);
    let started = start(&repo.project, &repo.place(WORK), "main", "main", ())
        .await
        .expect("allowed");
    commit(&started.place.dir, "farewell.txt", "Bye.\n");
    let checked = landing(&repo).await;
    merge(&repo.project, &repo.place(WORK), NAME, WHOSE, Some(&checked))
        .await
        .expect("allowed");
}

#[test]
fn every_key_that_could_run_a_program_is_named() {
    for key in [
        "core.fsmonitor",
        "core.hookspath",
        "filter.x.clean",
        "merge.x.driver",
        "diff.x.textconv",
        "diff.x.command",
        "diff.external",
        "gpg.program",
        "gpg.ssh.program",
        "include.path",
        "includeif.gitdir:/x.path",
        "extensions.worktreeconfig",
        "core.sshcommand",
        "core.gitproxy",
        "credential.helper",
        "core.editor",
        "sequence.editor",
        "core.pager",
        "remote.https://github.com/o/r.git.uploadpack",
        "remote.origin.receivepack",
        "remote.origin.vcs",
    ] {
        assert!(runs_code(key), "{key}");
    }
    for key in ["user.name", "core.autocrlf", "merge.conflictstyle", "diff.renames"] {
        assert!(!runs_code(key), "{key}");
    }
    let patterns = ["filter.lfs.*".to_string(), "core.pager".to_string()];
    assert!(allowed(&patterns, "filter.lfs.clean"));
    assert!(allowed(&patterns, "core.pager"));
    assert!(!allowed(&patterns, "filter.crypt.clean"));
}

// What a worktree holds that is not committed is the change of a file git tracks, staged or not; a file git does not
// track is none, however many there are, and is named apart: a directory of them as one line, what git ignores not at
// all.
#[tokio::test]
async fn a_file_git_does_not_track_is_no_change_and_an_edit_of_a_tracked_one_is() {
    let repo = Repo::new("true");
    let dir = &repo.project.repo;
    commit(dir, ".gitignore", "target/\n");
    assert_eq!(uncommitted(dir).await.unwrap(), "");
    assert_eq!(untracked(dir).await.unwrap(), "");

    std::fs::write(dir.join("notes.txt"), "Notes.\n").unwrap();
    std::fs::create_dir_all(dir.join("cache/deep")).unwrap();
    std::fs::write(dir.join("cache/one"), "1\n").unwrap();
    std::fs::write(dir.join("cache/deep/two"), "2\n").unwrap();
    std::fs::create_dir_all(dir.join("target")).unwrap();
    std::fs::write(dir.join("target/out"), "built\n").unwrap();
    assert_eq!(
        uncommitted(dir).await.unwrap(),
        "",
        "files git does not track are no change"
    );
    assert_eq!(untracked(dir).await.unwrap(), "cache/\nnotes.txt");

    std::fs::write(dir.join("greeting.txt"), "Hello, there.\n").unwrap();
    assert_eq!(uncommitted(dir).await.unwrap(), " M greeting.txt");
    run(dir, &["add", "greeting.txt"]);
    assert_eq!(
        uncommitted(dir).await.unwrap(),
        "M  greeting.txt",
        "a staged edit is one too"
    );
    assert_eq!(
        untracked(dir).await.unwrap(),
        "cache/\nnotes.txt",
        "a tracked file is not untracked"
    );
}

// Reference: the output of `git status --porcelain` as git's documentation gives its status codes (`A ` added, ` D`
// deleted, `R ` renamed, ` T` type changed). Whatever git tracks and the worktree or index changes is not committed;
// the one definition the check, the round's end and the repository's merge share must list each kind of it, and must
// not depend on the repository's own configuration of how status shows files git does not track.
#[tokio::test]
async fn every_change_to_a_tracked_file_is_uncommitted_whatever_the_repository_says_of_untracked_files() {
    let repo = Repo::new("true");
    let dir = &repo.project.repo;
    commit(dir, "old.txt", "Old.\n");
    commit(dir, "gone.txt", "Gone.\n");
    commit(dir, "same.txt", "Same.\n");
    // Where the repository's configuration says to show every untracked file, the list still holds none.
    run(dir, &["config", "status.showUntrackedFiles", "all"]);
    std::fs::write(dir.join("notes.txt"), "Notes.\n").unwrap();
    assert_eq!(uncommitted(dir).await.unwrap(), "");

    // A new file that is staged is tracked, and not committed.
    std::fs::write(dir.join("new.txt"), "New.\n").unwrap();
    run(dir, &["add", "new.txt"]);
    assert_eq!(uncommitted(dir).await.unwrap(), "A  new.txt");
    // A tracked file deleted, not staged, and one removed from the index.
    std::fs::remove_file(dir.join("gone.txt")).unwrap();
    run(dir, &["rm", "-q", "same.txt"]);
    // A rename, staged.
    run(dir, &["mv", "old.txt", "renamed.txt"]);
    let listed = uncommitted(dir).await.unwrap();
    let mut lines: Vec<&str> = listed.lines().collect();
    lines.sort_unstable();
    assert_eq!(
        lines,
        [" D gone.txt", "A  new.txt", "D  same.txt", "R  old.txt -> renamed.txt"],
        "{listed}"
    );
    // The untracked file is still not among them, and is the one `untracked` gives.
    assert_eq!(untracked(dir).await.unwrap(), "notes.txt");
}

// Reference: git's documentation of `ls-files --others --exclude-standard --directory`: a directory classified as
// "other" is shown by its name alone, and one that holds a tracked file is not, its untracked files shown one by one;
// a name with a space is a line of its own, unquoted.
#[tokio::test]
async fn untracked_names_a_directory_with_a_tracked_file_by_its_files_and_a_name_with_a_space_whole() {
    let repo = Repo::new("true");
    let dir = &repo.project.repo;
    std::fs::create_dir_all(dir.join("src")).unwrap();
    commit(dir, "src/lib.txt", "Lib.\n");
    std::fs::write(dir.join("src/extra.txt"), "Extra.\n").unwrap();
    std::fs::write(dir.join("my notes.txt"), "Notes.\n").unwrap();
    std::fs::create_dir_all(dir.join("out dir")).unwrap();
    std::fs::write(dir.join("out dir/one"), "1\n").unwrap();
    assert_eq!(untracked(dir).await.unwrap(), "my notes.txt\nout dir/\nsrc/extra.txt");
    assert_eq!(uncommitted(dir).await.unwrap(), "");
}

// What an agent reads of its worktree names a file as it is written, not as git's escape of its bytes
// (`"\344\270\255.txt"`), which no one can match to a file: the changes to a tracked file and the files git does not
// track alike.
#[tokio::test]
async fn names_with_characters_outside_ascii_are_listed_as_they_are_written() {
    let repo = Repo::new("true");
    let dir = &repo.project.repo;
    commit(dir, "问好.txt", "Hello.\n");
    std::fs::write(dir.join("问好.txt"), "Hello, there.\n").unwrap();
    std::fs::write(dir.join("笔记.txt"), "Notes.\n").unwrap();
    assert_eq!(uncommitted(dir).await.unwrap(), " M 问好.txt");
    assert_eq!(untracked(dir).await.unwrap(), "笔记.txt");
}

// The files in conflict that a call of `run_tests` is told are named as they are written, as every list of files an
// agent reads is: `git merge-tree` quotes a name outside ASCII as an escape of its bytes unless it is told not to.
#[tokio::test]
async fn the_files_in_conflict_are_listed_as_they_are_written() {
    let repo = Repo::new("true");
    let dir = &repo.project.repo;
    commit(dir, "笔记.txt", "Base.\n");
    run(dir, &["checkout", "-q", "-b", "side"]);
    let side = commit(dir, "笔记.txt", "Side.\n");
    run(dir, &["checkout", "-q", "main"]);
    let main = commit(dir, "笔记.txt", "Main.\n");
    let conflict = conflicts(&repo.project, &main, &side)
        .await
        .unwrap()
        .expect("the two commits conflict");
    assert_eq!(conflict.files, "笔记.txt");
}

// A commit that merges into main with no conflict gives the tree the merge makes, written into the repository without a
// commit or a change of any branch; one that conflicts gives the conflict, and no tree.
#[tokio::test]
async fn a_merge_that_is_clean_gives_the_tree_it_makes_and_changes_nothing() {
    let repo = Repo::new("true");
    let dir = &repo.project.repo;
    run(dir, &["checkout", "-q", "-b", "side"]);
    let side = commit(dir, "farewell.txt", "Bye.\n");
    run(dir, &["checkout", "-q", "main"]);
    let main = commit(dir, "weather.txt", "Sunny.\n");
    let Merged::Clean(tree) = merge_of(&repo.project, &main, &side).await.unwrap() else {
        panic!("the two commits merge");
    };
    let files = run(dir, &["ls-tree", "-r", "--name-only", &tree]);
    assert_eq!(
        files.lines().collect::<Vec<_>>(),
        ["farewell.txt", "greeting.txt", "weather.txt"]
    );
    assert_eq!(run(dir, &["rev-parse", "main"]), main);
    assert_eq!(run(dir, &["rev-parse", "side"]), side);
    assert_eq!(run(dir, &["status", "--porcelain"]), "");
    assert_eq!(conflicts(&repo.project, &main, &side).await, Ok(None));
    let theirs = commit(dir, "greeting.txt", "Good day.\n");
    run(dir, &["checkout", "-q", "side"]);
    let ours = commit(dir, "greeting.txt", "Hello, you.\n");
    let merged = merge_of(&repo.project, &theirs, &ours).await.unwrap();
    assert!(
        matches!(&merged, Merged::Conflict(Conflict { files, .. }) if files == "greeting.txt"),
        "{merged:?}"
    );
}

// A call of `run_tests` on the local host runs on a checkout of its own beside the work's worktree: a call asked again
// finds its own place, and the work's end takes away every one a stopped engine left, with the checkout of the check.
#[tokio::test]
async fn the_works_end_takes_away_the_checkouts_of_calls_a_stopped_engine_left() {
    let repo = Repo::new("true");
    let started = start(&repo.project, &repo.place(WORK), "main", "main", ())
        .await
        .unwrap();
    let (one, two) = (
        checking_of(&started.place, "call-1"),
        checking_of(&started.place, "call-2"),
    );
    assert_ne!(one, two);
    assert_ne!(one, checking(&started.place));
    for dir in [&one, &two] {
        run(
            &repo.project.repo,
            &["worktree", "add", "--detach", &dir.display().to_string(), "main"],
        );
    }
    // A checkout of a call asked again is taken away before the next is made at the same place.
    let made = check_out(&repo.project, &started.place, one.clone(), "main")
        .await
        .unwrap();
    assert_eq!(made, one);
    assert!(one.exists() && two.exists());
    remove(&repo.project, &started.place).await.unwrap();
    assert!(!one.exists() && !two.exists() && !started.place.dir.exists());
    let worktrees = run(&repo.project.repo, &["worktree", "list", "--porcelain"]);
    assert_eq!(
        worktrees.lines().filter(|l| l.starts_with("worktree ")).count(),
        1,
        "{worktrees}"
    );
}

// The messages of the work's own commits are what the squash that merges it reads the co-authors from: its merges of main
// are left out.
#[tokio::test]
async fn the_works_messages_are_those_of_its_own_commits_oldest_first_without_the_merges() {
    let repo = Repo::new("true");
    let started = start(&repo.project, &repo.place(WORK), "main", "main", ())
        .await
        .unwrap();
    let dir = &started.place.dir;
    commit(dir, "first.txt", "1\n");
    let main = commit(&repo.project.repo, "other.txt", "Other.\n");
    take_main_in(dir, &main, &repo.project, WHOSE).await.unwrap();
    let head = commit(dir, "second.txt", "2\n");
    let said = work_messages(&repo.project.repo, &main, &head).await.unwrap();
    assert_eq!(said, ["Write first.txt", "Write second.txt"]);
    assert!(
        work_messages(&repo.project.repo, &head, &head)
            .await
            .unwrap()
            .is_empty()
    );
}

/// A started work whose branch holds one commit of its own, so that main merges as a commit; its worktree.
async fn work_with_a_commit(repo: &Repo) -> PathBuf {
    let started = start(&repo.project, &repo.place(WORK), "main", "main", ())
        .await
        .unwrap();
    commit(&started.place.dir, "farewell.txt", "Bye.\n");
    started.place.dir
}

/// Writes the file with the directories above it, and commits it on the repository's main branch.
fn on_main_in(repo: &Repo, file: &str, text: &str) -> String {
    let at = repo.project.repo.join(file);
    std::fs::create_dir_all(at.parent().unwrap()).unwrap();
    commit(&repo.project.repo, file, text)
}

// Reference: git's own refusal. A symbolic link git does not track at a path main adds is refused by `git merge` like
// a file ("untracked working tree files would be overwritten"), so it is in the way. It is moved as a link: what it
// leads to is neither followed nor written over, and the worktree holds main's file.
#[cfg(unix)]
#[tokio::test]
async fn an_untracked_link_at_a_path_main_adds_is_set_aside_as_a_link_and_what_it_leads_to_is_not_touched() {
    let repo = Repo::new("true");
    let dir = work_with_a_commit(&repo).await;
    let target = repo.data.join("target.txt");
    std::fs::write(&target, "Target.\n").unwrap();
    let main = on_main_in(&repo, "weather.txt", "Sunny.\n");
    std::os::unix::fs::symlink(&target, dir.join("weather.txt")).unwrap();
    take_main_in(&dir, &main, &repo.project, WHOSE).await.unwrap();
    let kept = aside::aside_of(&dir).join(&main).join("weather.txt");
    assert_eq!(std::fs::read_link(&kept).unwrap(), target, "kept as a link");
    assert_eq!(
        set_aside_for(&dir, &main).expect("the aside directory is read"),
        [kept.to_string_lossy().into_owned()]
    );
    let said = std::fs::read_to_string(dir.join("weather.txt")).unwrap();
    assert_eq!(said, "Sunny.\n", "the worktree holds main's file");
    assert_eq!(std::fs::read_to_string(&target).unwrap(), "Target.\n");
    assert_eq!(run(&dir, &["status", "--porcelain"]), "");
}

// Reference: git's own refusal, as above. Where the merge then fails for a change to a file main changed that is not
// committed, a link set aside goes back as a link, even where it leads nowhere, and no directory is left.
#[cfg(unix)]
#[tokio::test]
async fn a_link_set_aside_goes_back_as_a_link_where_the_merge_then_fails() {
    let repo = Repo::new("true");
    let dir = work_with_a_commit(&repo).await;
    on_main_in(&repo, "greeting.txt", "Good day.\n");
    let main = on_main_in(&repo, "weather.txt", "Sunny.\n");
    std::fs::write(dir.join("greeting.txt"), "Hello, you.\n").unwrap();
    std::os::unix::fs::symlink("nowhere/at/all", dir.join("weather.txt")).unwrap();
    let failed = take_main_in(&dir, &main, &repo.project, WHOSE)
        .await
        .expect_err("git refuses");
    assert!(failed.contains("would be overwritten by merge"), "{failed}");
    let back = std::fs::read_link(dir.join("weather.txt")).unwrap();
    assert_eq!(back, Path::new("nowhere/at/all"));
    assert!(
        set_aside_for(&dir, &main)
            .expect("the aside directory is read")
            .is_empty()
    );
    assert!(!aside::aside_of(&dir).exists(), "no directory is left");
}

// Reference: git's own refusal ("Updating the following directories would lose untracked files in them"). A directory
// that is a repository of its own, where main adds a file, is in the way: it is moved whole, `.git` and all.
#[tokio::test]
async fn a_repository_of_its_own_where_main_adds_a_file_is_set_aside_whole() {
    let repo = Repo::new("true");
    let dir = work_with_a_commit(&repo).await;
    let main = on_main_in(&repo, "tools", "A file.\n");
    std::fs::create_dir(dir.join("tools")).unwrap();
    run(&dir.join("tools"), &["init", "-q"]);
    std::fs::write(dir.join("tools/note.txt"), "Mine.\n").unwrap();
    take_main_in(&dir, &main, &repo.project, WHOSE).await.unwrap();
    let kept = aside::aside_of(&dir).join(&main).join("tools");
    assert_eq!(std::fs::read_to_string(kept.join("note.txt")).unwrap(), "Mine.\n");
    assert!(kept.join(".git/HEAD").is_file(), "the repository came whole");
    assert_eq!(run(&kept, &["rev-parse", "--git-dir"]), ".git");
    assert_eq!(std::fs::read_to_string(dir.join("tools")).unwrap(), "A file.\n");
    assert_eq!(run(&dir, &["status", "--porcelain"]), "");
}

// Reference: git's own refusal. Where main adds a file and the worktree holds a directory of files there, nested
// deep, every one of them is moved, and the directories left empty are taken away so that the file can be written; where
// main adds a file in a directory the worktree has other files in, only the file in the way is moved.
#[tokio::test]
async fn a_deep_directory_where_main_adds_a_file_goes_whole_and_a_directory_main_adds_into_loses_only_the_file() {
    let repo = Repo::new("true");
    let dir = work_with_a_commit(&repo).await;
    on_main_in(&repo, "notes", "A file.\n");
    let main = on_main_in(&repo, "docs/a.txt", "Guide.\n");
    for file in ["notes/b/c.txt", "notes/d.txt", "docs/a.txt", "docs/b.txt"] {
        let at = dir.join(file);
        std::fs::create_dir_all(at.parent().unwrap()).unwrap();
        std::fs::write(at, format!("Mine {file}.\n")).unwrap();
    }
    take_main_in(&dir, &main, &repo.project, WHOSE).await.unwrap();
    let kept = aside::aside_of(&dir).join(&main);
    for file in ["notes/b/c.txt", "notes/d.txt", "docs/a.txt"] {
        let read = std::fs::read_to_string(kept.join(file)).unwrap();
        assert_eq!(read, format!("Mine {file}.\n"), "{file} kept as it was");
    }
    assert!(!kept.join("docs/b.txt").exists(), "docs/b.txt was not in the way");
    assert_eq!(
        set_aside_for(&dir, &main).expect("the aside directory is read").len(),
        3
    );
    assert_eq!(std::fs::read_to_string(dir.join("notes")).unwrap(), "A file.\n");
    assert_eq!(std::fs::read_to_string(dir.join("docs/a.txt")).unwrap(), "Guide.\n");
    assert_eq!(
        std::fs::read_to_string(dir.join("docs/b.txt")).unwrap(),
        "Mine docs/b.txt.\n"
    );
    assert_eq!(run(&dir, &["status", "--porcelain"]), "?? docs/b.txt");
}

// Reference: git's own refusal. Where a merge then fails, a directory of files set aside goes back whole, the
// directories it stood in made again, and no directory of the aside is left.
#[tokio::test]
async fn a_deep_directory_set_aside_goes_back_whole_where_the_merge_then_fails() {
    let repo = Repo::new("true");
    let dir = work_with_a_commit(&repo).await;
    on_main_in(&repo, "greeting.txt", "Good day.\n");
    let main = on_main_in(&repo, "notes", "A file.\n");
    std::fs::write(dir.join("greeting.txt"), "Hello, you.\n").unwrap();
    for file in ["notes/b/c.txt", "notes/d.txt"] {
        let at = dir.join(file);
        std::fs::create_dir_all(at.parent().unwrap()).unwrap();
        std::fs::write(at, format!("Mine {file}.\n")).unwrap();
    }
    let status = run(&dir, &["status", "--porcelain"]);
    take_main_in(&dir, &main, &repo.project, WHOSE)
        .await
        .expect_err("git refuses");
    for file in ["notes/b/c.txt", "notes/d.txt"] {
        let read = std::fs::read_to_string(dir.join(file)).unwrap();
        assert_eq!(read, format!("Mine {file}.\n"), "{file} is where it was");
    }
    assert_eq!(run(&dir, &["status", "--porcelain"]), status);
    assert!(!aside::aside_of(&dir).exists());
}

// A merge that failed and could not be taken back says so with what git said of it, and one taken back says only why it
// failed: the worktree standing in a merge is not left unsaid. Fails where the failure of `merge --abort` is dropped.
// The engine uses these words when taking main into a worktree.
#[test]
fn a_merge_that_could_not_be_taken_back_says_so_with_what_git_said_of_it() {
    let why = "CONFLICT in greeting.txt".to_string();
    assert_eq!(with_abort(why.clone(), Ok(String::new())), why);
    let said = with_abort(why.clone(), Err("fatal: index file corrupt".to_string()));
    assert_eq!(
        said,
        "CONFLICT in greeting.txt\nThe merge could not be taken back, and is still under way: fatal: index file corrupt"
    );
}

/// The names of the variables of the engine's own environment (the process of the test) that the engine does not keep
/// for a child, as it keeps `cli::KEPT` and every `LC_*`: the variables cargo and nextest give a test.
fn variables_not_kept() -> Vec<String> {
    let names: Vec<String> = (std::env::vars())
        .map(|(name, _)| name)
        .filter(|name| name.starts_with("CARGO") || name.starts_with("NEXTEST") || name.starts_with("RUST"))
        .collect();
    assert!(
        !names.is_empty(),
        "the test is run with no variable of cargo's or nextest's"
    );
    names
}

/// A git alias that runs `env`, whose output is the environment git gives a program it starts: the one observation of
/// what a git command is given, since `Command::get_envs` does not tell of `env_clear`. Git's documentation of
/// `alias.*`: an alias that begins with `!` is run as a shell command, in the environment of the git that ran it.
const DUMP: [&str; 3] = ["-c", "alias.dump=!env", "dump"];

fn assert_environment_is_only_what_is_kept(dump: &str) {
    for name in variables_not_kept() {
        assert!(
            !dump.lines().any(|line| line.starts_with(&format!("{name}="))),
            "{name} reached git:\n{dump}"
        );
    }
    assert!(dump.lines().any(|line| line.starts_with("PATH=")), "{dump}");
    assert!(dump.lines().any(|line| line == "GIT_TERMINAL_PROMPT=0"), "{dump}");
}

#[test]
fn a_git_waited_for_in_a_thread_is_given_none_of_the_engines_environment_but_what_is_kept() {
    let repo = Repo::new("true");
    let dump = settings_git(&repo.project.repo, &DUMP);
    assert_environment_is_only_what_is_kept(&dump);
}

#[tokio::test]
async fn a_git_waited_for_in_a_task_is_given_none_of_the_engines_environment_but_what_is_kept() {
    let repo = Repo::new("true");
    let dump = git(Git::Read, &repo.project.repo, &DUMP).await.unwrap();
    assert_environment_is_only_what_is_kept(&dump);
}

// githooks(5): `pre-commit` is run by `git commit` unless `--no-verify` is given, and `core.hooksPath` says where hooks
// are looked for. A hook that an agent wrote into the repository must not run in a commit the page makes.
#[test]
fn a_commit_the_settings_page_makes_runs_no_hook_of_the_repository() {
    let repo = Repo::new("true");
    let dir = &repo.project.repo;
    let hooks = dir.join(".git/hooks");
    std::fs::create_dir_all(&hooks).unwrap();
    let hook = hooks.join("pre-commit");
    std::fs::write(&hook, "#!/bin/sh\ntouch hook-ran\nexit 1\n").unwrap();
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(&hook, std::fs::Permissions::from_mode(0o755)).unwrap();
    std::fs::write(dir.join("install.toml"), "one\n").unwrap();
    settings_git(dir, &["add", "--", "install.toml"]);
    settings_git(dir, &["commit", "-q", "-m", "The settings"]);
    assert!(!dir.join("hook-ran").exists());
    assert_eq!(run(dir, &["log", "-1", "--format=%s"]), "The settings");
}

// Git ends a name it is given on its input at a NUL, and drops a carriage return that ends it, so that `main\0junk` and
// `main\r` would be read as `main`: every read of names through `git cat-file` refuses them, as it refuses a line
// break, whether the names are references, paths of a commit's design tree or names an agent wrote.
#[tokio::test]
async fn a_name_git_would_read_as_another_is_refused() {
    let repo = Repo::new("true");
    let dir = &repo.project.repo;
    assert_eq!(
        objects(dir, &["refs/heads/main"]).await.unwrap().len(),
        1,
        "a plain name is read"
    );
    for name in ["refs/heads/main\r", "main\0junk", "main\nmain"] {
        let refused = objects(dir, &[name]).await.expect_err(name);
        assert!(refused.contains("cannot be given"), "{refused}");
    }
    for path in ["greeting.txt\r", "greeting.txt\0junk"] {
        assert!(holds(dir, "HEAD", &[path]).await.is_err(), "{path:?}");
        assert!(blobs(dir, "HEAD", &[path]).await.is_err(), "{path:?}");
    }
}

// `contents` gives each name its content, in the order of the names, and none for a name that names no object, in one
// start of git whatever the number of names: a file with 120 versions, each named at its commit, and a name of a path no
// commit holds between two of them. The texts are written out here, and the names are the commits git made, so the
// expected values do not come from the code under test. A mapping that drops, repeats or shifts a name fails it.
#[tokio::test]
async fn contents_gives_each_name_its_content_in_order_and_none_for_a_name_that_names_no_object() {
    let repo = Repo::new("true");
    let dir = &repo.project.repo;
    let texts: Vec<String> = (0..120).map(|version| format!("version {version}\n")).collect();
    let commits: Vec<(u64, &str, Option<&str>)> = texts
        .iter()
        .enumerate()
        .map(|(version, text)| {
            (
                1_796_365_092 + 60 * version as u64,
                "t/versions.yml",
                Some(text.as_str()),
            )
        })
        .collect();
    let ids = history(dir, &commits);
    assert_eq!(ids.len(), 120);
    let mut names: Vec<String> = ids.iter().map(|id| format!("{id}:t/versions.yml")).collect();
    names.insert(60, format!("{}:t/nope.yml", ids[59]));
    let mut expected: Vec<Option<Vec<u8>>> = texts.iter().map(|text| Some(text.as_bytes().to_vec())).collect();
    expected.insert(60, None);
    assert_eq!(contents(dir, &names).await, Ok(expected));
}

// A worktree whose `.git` an agent made a repository of its own has a configuration the owner's checkout does not show:
// what it names is refused, which only the read of the configuration in the worktree finds.
#[tokio::test]
async fn a_worktree_made_a_repository_of_its_own_is_refused_for_what_its_configuration_names() {
    let repo = Repo::new("true");
    let started = start(&repo.project, &repo.place(WORK), "main", "main", ())
        .await
        .unwrap();
    let dir = &started.place.dir;
    std::fs::remove_file(dir.join(".git")).unwrap();
    run(dir, &["init", "-q"]);
    run(dir, &["config", "filter.x.clean", "cat"]);
    let refused = configuration(&repo.project, &started.place).await.expect_err("refused");
    assert!(refused.contains("filter.x.clean (local)"), "{refused}");
}

// git-symbolic-ref(1): `symbolic-ref --quiet HEAD` names the branch HEAD is on, and fails without a message where HEAD
// is detached. The worktree is said to be off the work's branch with where it is and where it should be, and with no
// sentence of any caller's: on the branch it is none, detached it is on `no branch`, and on another branch that one.
#[tokio::test]
async fn a_worktree_is_off_the_works_branch_by_where_it_is_and_where_it_should_be() {
    let repo = Repo::new("true");
    let started = start(&repo.project, &repo.place(WORK), "main", "main", ())
        .await
        .unwrap();
    let place = &started.place;
    assert_eq!(on_branch(place).await, Ok(None));
    let (dir, branch) = (place.dir.display().to_string(), place.reference());
    run(&place.dir, &["switch", "-q", "-c", "elsewhere"]);
    assert_eq!(
        on_branch(place).await,
        Ok(Some(OffBranch {
            dir: dir.clone(),
            at: "refs/heads/elsewhere".to_string(),
            branch: branch.clone(),
        }))
    );
    run(&place.dir, &["checkout", "-q", "--detach"]);
    assert_eq!(
        on_branch(place).await,
        Ok(Some(OffBranch {
            dir,
            at: "no branch".to_string(),
            branch,
        }))
    );
}

// What `git cat-file --batch` says of each object is `<id> <type> <size>` and then the content, or `<name> missing`: a
// line of another shape is no object the engine can take for one.
#[test]
fn a_line_of_cat_file_that_is_not_an_id_a_type_and_a_size_is_refused_and_a_missing_object_is_none() {
    let id = "0123456789abcdef0123456789abcdef01234567";
    let said = format!("{id} blob 5\nhello\n{id}:wf-agents.toml missing\n");
    let objects = found(said.as_bytes(), 2).unwrap();
    let first = objects[0].as_ref().expect("an object");
    assert_eq!(
        (first.id.as_str(), first.kind.as_str(), first.content.as_slice()),
        (id, "blob", &b"hello"[..])
    );
    assert!(objects[1].is_none());
    for (said, why) in [
        ("abc 5\nhello\n", "which is not `<id> <type> <size>`"),
        ("abc blob 5 more\nhello\n", "which is not `<id> <type> <size>`"),
        ("abc blob five\nhello\n", "which gives no size"),
        ("abc blob 9\nhello\n", "ended within an object"),
    ] {
        let refused = found(said.as_bytes(), 1).expect_err(said);
        assert!(refused.contains(why), "{said:?}: {refused}");
    }
}

// A fork of an ended work runs in a checkout on no branch at the place of the work's worktree. A start of that work,
// reopened while the fork runs or after a fork that left the checkout behind, takes the work on there. Under a second:
// a repository on disk; no other test starts a work over such a checkout.
#[tokio::test]
async fn a_start_takes_up_the_checkout_a_fork_of_the_ended_work_stands_in() {
    let repo = Repo::new("true");
    let place = repo.place(WORK);
    start(&repo.project, &place, "main", "main", ()).await.unwrap();
    remove(&repo.project, &place).await.unwrap();
    let dir = place.dir.to_string_lossy().to_string();
    worktree_add(&repo.project.repo, &["--detach", &dir, &place.reference()])
        .await
        .unwrap();
    start(&repo.project, &place, "main", "main", ()).await.unwrap();
    assert_eq!(run(&place.dir, &["symbolic-ref", "HEAD"]), place.reference());
}
