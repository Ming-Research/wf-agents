//! The directory an update of a checkout is prepared in: an unchecked local merge's or the move of a work's branch
//! forward, beside the work's worktree ([`checking`]), or the move of main forward's, in the repository's git directory.
//! It is a repository of its own with a marker that says the engine made it for this project. Only a directory with
//! that marker is taken away, and never while the update of the checkout it was made for stopped partway and the commit
//! is not on the branch it moves: what such an update left is for whoever owns the checkout to look at, the owner for
//! main's and the work's agent for the work's branch, and the evidence of it is kept, with the directory, until then.

use std::ffi::OsString;
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::path::{Path, PathBuf};

use crate::git::{Git, Standing, git, registered, said, standing, text};
use crate::settings::Project;

/// The file of the directory that says whose it is. It lies outside the private repository, which is disposable.
const MARKER: &str = "scratch-of";

/// The file that says an update of a checkout was begun, and what it was for, until it ends.
pub(super) const APPLICATION: &str = "application";

/// The private repository's directory, inside the scratch.
pub(super) const REPOSITORY: &str = "repository";

/// What the marker holds: the project's repository and the directory itself, so that a directory of the same name
/// that another project's engine, or a copy of the data directory, holds is no one's to take away.
fn marker(project: &Project, dir: &Path) -> Vec<u8> {
    let mut held = b"wf-agents: the scratch of an unchecked local merge of the repository ".to_vec();
    held.extend_from_slice(project.repo.as_os_str().as_bytes());
    held.extend_from_slice(b"\0");
    held.extend_from_slice(dir.as_os_str().as_bytes());
    held.extend_from_slice(b"\0");
    held
}

/// Whether the directory is the scratch the engine made for this project: a directory, no link, holding the marker.
pub(crate) fn owned(project: &Project, dir: &Path) -> bool {
    let is_a_directory = std::fs::symlink_metadata(dir).is_ok_and(|meta| meta.is_dir());
    let is_a_file = std::fs::symlink_metadata(dir.join(MARKER)).is_ok_and(|meta| meta.is_file());
    is_a_directory && is_a_file && std::fs::read(dir.join(MARKER)).is_ok_and(|held| held == marker(project, dir))
}

/// Makes the directory, which must not be there, and its marker.
pub(super) fn make(project: &Project, dir: &Path) -> Result<(), String> {
    std::fs::create_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    std::fs::write(dir.join(MARKER), marker(project, dir)).map_err(|e| format!("{}: {e}", dir.join(MARKER).display()))
}

/// Clears the place for a new scratch: what an earlier run left there is taken away, a worktree of the repository that
/// an earlier engine made there included, and a registration of one whose directory is gone; anything else that stands
/// there is left as it is, and said.
pub(super) async fn vacate(project: &Project, dir: &Path) -> Result<(), String> {
    super::super::take_away(project, dir).await?;
    let repo = &project.repo;
    // The directory may be gone while the repository still names it, which git lists with the path it was made at.
    let wanted = match (dir.parent().map(std::fs::canonicalize), dir.file_name()) {
        (Some(Ok(parent)), Some(name)) => parent.join(name),
        // default: a parent that cannot be resolved leaves the path as it was given, which the listing is compared with too.
        _ => dir.to_path_buf(),
    };
    let named = |listed: &[PathBuf]| listed.iter().any(|path| path == &wanted || path == dir);
    if named(&registered(repo).await?) {
        git(Git::Change, repo, &["worktree", "remove", "--force", &text(&wanted)]).await?;
        if named(&registered(repo).await?) {
            return Err(format!(
                "the repository still names {} as a worktree after git removed it",
                wanted.display()
            ));
        }
    }
    match std::fs::symlink_metadata(dir) {
        Ok(_) => Err(format!(
            "{} is there already, and the engine did not make it for a merge: it is left as it is, and the merge \
             waits for it to be moved",
            dir.display()
        )),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(format!("{}: {e}", dir.display())),
    }
}

/// Clears the place of the scratch of the moves of main forward: what an earlier move left there is taken away, unless it
/// stopped partway ([`clear`]); anything else that stands there is left as it is, and said.
pub(super) async fn vacate_advance(project: &Project, dir: &Path) -> Result<(), String> {
    if owned(project, dir) {
        return clear(project, dir).await;
    }
    match std::fs::symlink_metadata(dir) {
        Ok(_) => Err(format!(
            "{} is there already, and the engine did not make it for an update of the checkout: it is left as it is, \
             and the update waits for it to be moved",
            dir.display()
        )),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(format!("{}: {e}", dir.display())),
    }
}

/// What an update of a checkout is for, which says how it is known to have landed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    /// An unchecked local merge: the commit is a merge made for a work, which is on main's line of first parents once it
    /// has landed.
    Merge,
    /// The move of a branch, main or a work's, forward to a commit that is made already: it landed where the branch
    /// holds it.
    Advance,
}

impl Kind {
    fn name(self) -> &'static str {
        match self {
            Kind::Merge => "merge",
            Kind::Advance => "advance",
        }
    }

    fn from_name(name: &str) -> Option<Kind> {
        match name {
            "merge" => Some(Kind::Merge),
            "advance" => Some(Kind::Advance),
            _ => None,
        }
    }
}

/// What the update of a checkout held, as it writes it where it holds it and keeps it in the scratch: the reservation
/// of the index names it, so that a reservation is known as the update's own by its content.
pub(super) struct Application {
    pub(super) kind: Kind,
    /// The work's branch for a merge; empty for a move of a branch forward.
    pub(super) work: String,
    /// The branch the update moves: main for a merge, and for a move forward main or a work's branch.
    pub(super) branch: String,
    /// The head of the branch the update was made on, and the commit it puts in.
    pub(super) base: String,
    pub(super) candidate: String,
    /// The directory of the checkout the update writes, which holds the branch.
    pub(super) checkout: PathBuf,
    /// The index of that checkout, whose reservation is [`Application::lock`].
    pub(super) index: PathBuf,
}

impl Application {
    const HEAD: &'static str = "wf-agents: the update of this checkout for a local update\n";

    /// The record. The head the update was made on is written under `main`, the name a record of an update of main had
    /// before an update could move another branch; the checkout's directory is in hexadecimal, so that a name with a
    /// line break in it reads back whole.
    pub(super) fn to_bytes(&self) -> Vec<u8> {
        let mut held = format!(
            "{}kind: {}\nwork: {}\nbranch: {}\nmain: {}\ncandidate: {}\ncheckout: {}\nindex: ",
            Self::HEAD,
            self.kind.name(),
            self.work,
            self.branch,
            self.base,
            self.candidate,
            hex(self.checkout.as_os_str().as_bytes()),
        )
        .into_bytes();
        held.extend_from_slice(self.index.as_os_str().as_bytes());
        held.push(b'\n');
        held
    }

    pub(super) fn parse(held: &[u8]) -> Option<Application> {
        // The index path comes last, where a line break in it is part of it.
        let at = held.windows(8).position(|window| window == b"\nindex: ")?;
        // default: a record that is not UTF-8 is none the update wrote, which the caller says it cannot read.
        let head = std::str::from_utf8(&held[..at]).ok()?;
        let mut path = held[at + 8..].to_vec();
        if path.pop() != Some(b'\n') {
            return None;
        }
        let rest = head.strip_prefix(Self::HEAD)?;
        let mut lines = rest.lines();
        let mut field = |name: &str| -> Option<String> { Some(lines.next()?.strip_prefix(name)?.to_string()) };
        Some(Application {
            kind: Kind::from_name(&field("kind: ")?)?,
            work: field("work: ")?,
            branch: field("branch: ")?,
            base: field("main: ")?,
            candidate: field("candidate: ")?,
            checkout: PathBuf::from(OsString::from_vec(unhex(&field("checkout: ")?)?)),
            index: PathBuf::from(OsString::from_vec(path)),
        })
    }

    /// What the update was for, in words: the merge of the work into main, or the move of the branch to the commit.
    pub(super) fn title(&self) -> String {
        match self.kind {
            Kind::Merge => format!("local merge of {} into {}", self.work, self.branch),
            Kind::Advance => format!("move of {} forward to {}", self.branch, self.candidate),
        }
    }

    /// Whether the checkout is the owner's, which holds main, and not a work's own worktree: whom what an update left is
    /// for.
    fn of_owner(&self, project: &Project) -> bool {
        self.branch == project.main
    }

    /// The reservation of the index: the file git makes to write it, which no other command of git writes while it is
    /// there.
    pub(super) fn lock(&self) -> PathBuf {
        beside(&self.index, ".lock")
    }

    /// The index the update writes, beside the checkout's index until it is put in its place.
    pub(super) fn pending(&self) -> PathBuf {
        beside(&self.index, ".wf-agents-pending")
    }

    /// The file git makes to write [`Application::pending`], which a git command that was stopped there leaves. Only the
    /// update's own checkout writes that index, so the file is the engine's to take away once the update is over.
    pub(super) fn pending_lock(&self) -> PathBuf {
        beside(&self.pending(), ".lock")
    }
}

/// The bytes as lower-case hexadecimal.
fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// The bytes a [`hex`] text stands for; none where it is none.
fn unhex(text: &str) -> Option<Vec<u8>> {
    if !text.len().is_multiple_of(2) || !text.is_ascii() {
        return None;
    }
    (0..text.len())
        .step_by(2)
        // default: a pair of characters that is no hexadecimal number is no record the engine wrote, which the caller
        // says it cannot read.
        .map(|at| u8::from_str_radix(&text[at..at + 2], 16).ok())
        .collect()
}

/// The path with this added to its last name.
fn beside(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.as_os_str().to_os_string();
    name.push(suffix);
    PathBuf::from(name)
}

/// Looks for what an update of a checkout left in the scratch, and settles it where it can be known to be over: where
/// the commit is on the branch it moves, what the update held is let go of, the reservation if its content is the
/// update's own; where nothing of it is held, its leftovers are taken away. Where the reservation is held and the commit
/// is not on the branch, the update stopped partway: that is said, with where everything stands, and nothing is touched.
pub(crate) async fn settle(project: &Project, dir: &Path) -> Result<(), String> {
    if !owned(project, dir) {
        return Ok(());
    }
    let record = dir.join(APPLICATION);
    let held = match std::fs::read(&record) {
        Ok(held) => held,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(format!("{}: {e}", record.display())),
    };
    let Some(application) = Application::parse(&held) else {
        return Err(format!(
            "the record {} of an update of a checkout cannot be read, so whether it finished is not known: look at \
             the checkout the update was for and at {}, and take the directory away once they are as they should be",
            record.display(),
            dir.display()
        ));
    };
    let (lock, pending) = (application.lock(), application.pending());
    let holding = std::fs::read(&lock).is_ok_and(|content| content == held);
    if holding {
        let repo = &project.repo;
        let tip = git(
            Git::Read,
            repo,
            &["rev-parse", &format!("refs/heads/{}", application.branch)],
        )
        .await?;
        if !on_branch(project, &application.branch, application.kind, &application.candidate).await? {
            return Err(stopped(project, dir, &application, &tip));
        }
        remove_file(&lock)?;
    }
    remove_file(&pending)?;
    remove_file(&application.pending_lock())?;
    remove_file(&record)
}

/// The commit the update whose record stands in the scratch `dir` was putting in, none where that cannot be read; none
/// of the whole where no record stands there.
pub(super) fn record_of(dir: &Path) -> Option<Option<String>> {
    let held = match std::fs::read(dir.join(APPLICATION)) {
        Ok(held) => held,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return None,
        // default: a record that stands and cannot be read names no commit, and is said as left all the same.
        Err(_) => return Some(None),
    };
    Some(Application::parse(&held).map(|application| application.candidate))
}

/// Takes a file away; one that is not there is nothing to do.
fn remove_file(path: &Path) -> Result<(), String> {
    match std::fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(format!("{}: {e}", path.display())),
    }
}

/// Whether the commit an update puts in is on the branch now: a merge is on main's line of first parents, as its second
/// parent is the work's head; a commit a branch was moved to is held by the branch, whatever came after it.
pub(super) async fn on_branch(project: &Project, branch: &str, kind: Kind, candidate: &str) -> Result<bool, String> {
    let repo = &project.repo;
    let reference = format!("refs/heads/{branch}");
    match kind {
        Kind::Merge => {
            let tip = git(Git::Read, repo, &["rev-parse", &reference]).await?;
            Ok(standing(repo, &tip, candidate).await? == Standing::Landed)
        }
        Kind::Advance => Ok(
            said(Git::Read, repo, &["merge-base", "--is-ancestor", candidate, &reference])
                .await?
                .ok,
        ),
    }
}

/// What is said of an update that stopped partway: what it left, where the branch stands, and what is to be looked at, by
/// the owner where the checkout is the owner's and by the work's agent where it is the work's own worktree.
fn stopped(project: &Project, dir: &Path, application: &Application, tip: &str) -> String {
    let (lock, pending) = (application.lock(), application.pending());
    let left = format!(
        "What it left: the reservation of the index, {lock}, whose content names this update; the index it was writing, \
         {pending}, if it was written; and the repository it was made in, {dir}. Look at the checkout with `git status`. \
         Where it is as it was before the update, or holds all of it, and no git command is running in it, remove \
         {lock}; ",
        lock = lock.display(),
        pending = pending.display(),
        dir = dir.display(),
    );
    let then = if application.of_owner(project) {
        "the engine goes on from there, and makes the update again if it did not land."
    } else {
        "the engine goes on from there when the lock files are asked for again, and makes the update again if it did not \
         land."
    };
    format!(
        "An earlier {title} in {checkout} stopped before it was known to be done, and what it held is left as it is. It \
         was putting the commit {candidate}, made on {base}, into the checkout. {branch} is at {tip}, which does not hold \
         that commit. The files and the index of the checkout may hold part of it. {left}{then} If Git then names a lock \
         it left on a reference (`HEAD.lock`, `ORIG_HEAD.lock`, `CHERRY_PICK_HEAD.lock` or the lock of {branch} in the \
         git directory), remove that too.",
        title = application.title(),
        checkout = application.checkout.display(),
        branch = application.branch,
        candidate = application.candidate,
        base = application.base,
    )
}

/// Takes the scratch away: what an update left of it is settled first ([`settle`]), and where it stopped partway the
/// directory stays, with why. The directory is confirmed gone.
pub(crate) async fn clear(project: &Project, dir: &Path) -> Result<(), String> {
    settle(project, dir).await?;
    let target = dir.to_path_buf();
    let removed = tokio::task::spawn_blocking(move || {
        let mut removed = std::fs::remove_dir_all(&target);
        if removed.is_err() && crate::git::open_up(&target) {
            removed = std::fs::remove_dir_all(&target);
        }
        removed.map_err(|e| format!("{}: {e}", target.display()))
    })
    .await
    .map_err(|e| format!("{}: {e}", dir.display()))?;
    removed?;
    match std::fs::symlink_metadata(dir) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Ok(_) => Err(format!("{} is still there after it was taken away", dir.display())),
        Err(e) => Err(format!("{}: {e}", dir.display())),
    }
}
