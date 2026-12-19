//! The directory an update of the owner's checkout is prepared in: an unchecked local merge's, beside the work's
//! worktree ([`checking`]), or the move of main forward's, in the repository's git directory. It is a repository of its
//! own with a marker that says the engine made it for this project. Only a directory with that marker is taken away,
//! and never while the update of the owner's checkout it was made for stopped partway and the commit is not on main:
//! what such an update left is for the owner to look at, and the evidence of it is kept, with the directory, until then.

use std::ffi::OsString;
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::path::{Path, PathBuf};

use crate::git::{Git, Standing, git, registered, said, standing, text};
use crate::settings::Project;

/// The file of the directory that says whose it is. It lies outside the private repository, which is disposable.
const MARKER: &str = "scratch-of";

/// The file that says an update of the owner's checkout was begun, and what it was for, until it ends.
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

/// What an update of the owner's checkout is for, which says how it is known to have landed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    /// An unchecked local merge: the commit is a merge made for a work, which is on main's line of first parents once it
    /// has landed.
    Merge,
    /// The move of main forward to a commit that is made already: it landed where main holds it.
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

/// What the update of the owner's checkout held, as it writes it where it holds it and keeps it in the scratch: the
/// reservation of the index names it, so that a reservation is known as the update's own by its content.
pub(super) struct Application {
    pub(super) kind: Kind,
    /// The work's branch for a merge; empty for a move of main.
    pub(super) work: String,
    /// The head of main the update was made on, and the commit it puts in.
    pub(super) main: String,
    pub(super) candidate: String,
    /// The index of the owner's checkout, whose reservation is [`Application::lock`].
    pub(super) index: PathBuf,
}

impl Application {
    const HEAD: &'static str = "wf-agents: the update of this checkout for a local update\n";

    pub(super) fn to_bytes(&self) -> Vec<u8> {
        let mut held = format!(
            "{}kind: {}\nwork: {}\nmain: {}\ncandidate: {}\nindex: ",
            Self::HEAD,
            self.kind.name(),
            self.work,
            self.main,
            self.candidate
        )
        .into_bytes();
        held.extend_from_slice(self.index.as_os_str().as_bytes());
        held.push(b'\n');
        held
    }

    fn parse(held: &[u8]) -> Option<Application> {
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
            main: field("main: ")?,
            candidate: field("candidate: ")?,
            index: PathBuf::from(OsString::from_vec(path)),
        })
    }

    /// What the update was for, in words: the merge of the work into main, or the move of main to the commit.
    pub(super) fn title(&self, main: &str) -> String {
        match self.kind {
            Kind::Merge => format!("local merge of {} into {main}", self.work),
            Kind::Advance => format!("move of {main} forward to {}", self.candidate),
        }
    }

    /// The reservation of the index: the file git makes to write it, which no other command of git writes while it is
    /// there.
    pub(super) fn lock(&self) -> PathBuf {
        beside(&self.index, ".lock")
    }

    /// The index the update writes, beside the owner's index until it is put in its place.
    pub(super) fn pending(&self) -> PathBuf {
        beside(&self.index, ".wf-agents-pending")
    }

    /// The file git makes to write [`Application::pending`], which a git command that was stopped there leaves. Only the
    /// update's own checkout writes that index, so the file is the engine's to take away once the update is over.
    pub(super) fn pending_lock(&self) -> PathBuf {
        beside(&self.pending(), ".lock")
    }
}

/// The path with this added to its last name.
fn beside(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.as_os_str().to_os_string();
    name.push(suffix);
    PathBuf::from(name)
}

/// Looks for what an update of the owner's checkout left in the scratch, and settles it where it can be known to be
/// over: where the merge commit is on main, what the update held is let go of, the reservation if its content is the
/// update's own; where nothing of it is held, its leftovers are taken away. Where the reservation is held and the merge
/// is not on main, the update stopped partway: that is said, with where everything stands, and nothing is touched.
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
            "the record {} of an update of the checkout {} cannot be read, so whether it finished is not known: \
             look at the checkout and at {}, and take the directory away once they are as they should be",
            record.display(),
            project.repo.display(),
            dir.display()
        ));
    };
    let (lock, pending) = (application.lock(), application.pending());
    let holding = std::fs::read(&lock).is_ok_and(|content| content == held);
    if holding {
        let repo = &project.repo;
        let tip = git(Git::Read, repo, &["rev-parse", &format!("refs/heads/{}", project.main)]).await?;
        if !on_main(project, application.kind, &application.candidate).await? {
            return Err(stopped(project, dir, &application, &tip));
        }
        remove_file(&lock)?;
    }
    remove_file(&pending)?;
    remove_file(&application.pending_lock())?;
    remove_file(&record)
}

/// Takes a file away; one that is not there is nothing to do.
fn remove_file(path: &Path) -> Result<(), String> {
    match std::fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(format!("{}: {e}", path.display())),
    }
}

/// Whether the commit an update puts in is on main now: a merge is on main's line of first parents, as its second parent
/// is the work's head; a commit main was moved to is held by main, whatever came after it.
pub(super) async fn on_main(project: &Project, kind: Kind, candidate: &str) -> Result<bool, String> {
    let repo = &project.repo;
    let reference = format!("refs/heads/{}", project.main);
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

/// What is said of an update that stopped partway: what it left, where main stands, and what the owner is to look at.
fn stopped(project: &Project, dir: &Path, application: &Application, tip: &str) -> String {
    format!(
        "An earlier {title} in {repo} stopped before it was known to be done, and what it held is left as it is. It was \
         putting the commit {candidate}, made on {base}, into the checkout. {main} is at {tip}, which does not hold that \
         commit. The files and the index of the checkout may hold part of it. What it left: the reservation of the \
         index, {lock}, whose content names this update; the index it was writing, {pending}, if it was written; and the \
         repository it was made in, {dir}. Look at the checkout with `git status`. Where it is as it was before the \
         update, or holds all of it, and no git command is running in it, remove {lock}; the engine goes on from there, \
         and makes the update again if it did not land. If Git then names a lock it left on a reference (`HEAD.lock`, \
         `ORIG_HEAD.lock`, `CHERRY_PICK_HEAD.lock` or the lock of {main} in the git directory), remove that too.",
        title = application.title(&project.main),
        main = project.main,
        repo = project.repo.display(),
        candidate = application.candidate,
        base = application.main,
        lock = application.lock().display(),
        pending = application.pending().display(),
        dir = dir.display(),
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
