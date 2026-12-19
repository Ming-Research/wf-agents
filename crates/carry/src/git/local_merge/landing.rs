//! Putting a commit made away from a checkout into it, a merge commit or a commit a branch is moved forward to, in the
//! owner's checkout for main and in a work's own worktree for its branch.
//! Git cannot move a branch and write the files of a checkout as one act, so the update holds each thing it depends on
//! while it runs, and stops where it cannot tell what it has done:
//!
//! 1. The index is reserved by making `index.lock` and never replacing one that is there: no other git command writes
//!    the index or a branch checked out beside it while the update runs.
//! 2. The change of the branch is prepared with `git update-ref --stdin`, which locks `HEAD`'s branch, the recovery
//!    reference and the merge state, and checks that the branch is at the commit the merge was made on and that no
//!    cherry-pick is under way. It stays prepared until it is committed or given up.
//! 3. What the merge was prepared on is read again under both: the settings and files it was made by, the checkout, the
//!    branch and the head.
//! 4. The files are written by `git checkout --no-overwrite-ignore`, which keeps every file Git ignores, with the
//!    private repository's metadata, the checkout's files and a copy of its index. The copy is put in the index's
//!    place only after that.
//! 5. The change of the branch is committed, and the reservation is let go of.
//!
//! A stop before step 4 changes nothing and is said. A stop from step 4 on may leave the files or the index changed
//! with the branch not moved, or the other way, and is not undone or finished by the engine: it is told, with what was
//! done, to whoever owns the checkout (the owner for main's, the work's agent for a work's branch's), and what it
//! holds stays until they look at it.

use std::hash::Hasher;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use super::Prepared;
use super::scratch::{APPLICATION, Application, Kind, on_branch};
use crate::git::{
    Git, LIMIT, NotMerged, Project, With, bytes_with, checkout_changes_with, command, fit_checkout_with, git_with,
    said, said_with, text, verbatim,
};
use crate::process::{Dialogue, Unrun};

/// How an update ended where it did not land the commit.
#[derive(Debug)]
pub(crate) enum Stopped {
    /// Nothing of the checkout was changed, and what the update held is let go of.
    Refused(NotMerged),
    /// The update may have changed the checkout: what it holds is left, with what is to be looked at.
    Uncertain(String),
}

/// How far an update was confirmed done, in the order its steps run.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Progress {
    Reserved,
    Prepared,
    Written,
    CheckedOut,
    IndexInstalled,
}

impl Progress {
    /// What was confirmed done, and what was not confirmed.
    fn said(self) -> &'static str {
        match self {
            Progress::Reserved => {
                "The index was reserved. Nothing else is confirmed: the change of the branch was not prepared, and no \
                 file was written."
            }
            Progress::Prepared => {
                "The index was reserved and the change of the branch was prepared and held. Whether any file was \
                 written is not confirmed, and the branch was not moved."
            }
            Progress::Written => {
                "The index was reserved, the change of the branch was prepared and the files were written. Whether they \
                 are the commit's was not confirmed, the index was not installed and the branch was not moved."
            }
            Progress::CheckedOut => {
                "The index was reserved, the change of the branch was prepared and the files were written and checked \
                 against the commit. The index was not installed and the branch was not moved."
            }
            Progress::IndexInstalled => {
                "The index was reserved, the change of the branch was prepared, the files were written and the new \
                 index was installed. The branch was not confirmed moved."
            }
        }
    }
}

/// How a step of the update failed.
#[derive(Debug)]
pub(super) enum Failure {
    /// Nothing of the checkout was changed.
    Refused(NotMerged),
    /// The checkout may have been changed: why.
    Uncertain(String),
}

impl From<String> for Failure {
    fn from(why: String) -> Self {
        Failure::Refused(why.into())
    }
}

impl From<NotMerged> for Failure {
    fn from(why: NotMerged) -> Self {
        Failure::Refused(why)
    }
}

impl Failure {
    fn words(&self) -> String {
        match self {
            Failure::Refused(NotMerged::Failed(failed)) => failed.why.clone(),
            Failure::Refused(moved) => format!("{moved:?}"),
            Failure::Uncertain(why) => why.clone(),
        }
    }
}

/// Puts the commit into the checkout it was prepared for, the owner's for main and a work's own worktree for its
/// branch: the branch moves from the head the commit was prepared on to the commit, and the files and the index with
/// it, where nothing the checkout holds that Git ignores is overwritten and nothing the commit was prepared on has
/// changed. Gives how it stopped where it did not.
pub(super) async fn land(project: &Project, prepared: &Prepared) -> Result<(), Stopped> {
    let application = Application {
        kind: prepared.kind,
        work: prepared.work.clone(),
        branch: prepared.branch.clone(),
        base: prepared.base.clone(),
        candidate: prepared.candidate.clone(),
        checkout: prepared.checkout.clone(),
        index: prepared.paths.index.clone(),
    };
    let record = application.to_bytes();
    let lock = application.lock();
    reserve(&lock, &record).map_err(Stopped::Refused)?;
    let mut progress = Progress::Reserved;
    let written = prepared.scratch.join(APPLICATION);
    if let Err(e) = std::fs::write(&written, &record) {
        let why = format!("{}: {e}", written.display());
        return Err(Stopped::Refused(disposed(why.into(), &application, &record)));
    }
    match apply(project, prepared, &application, &mut progress).await {
        Ok(()) => {
            // The commit is on the branch. What could not be let go of is said, and is settled the next time the update
            // is looked at, or as the work ends; it makes the update no less landed.
            if let Err(why) = release(&lock, &record) {
                engine_log::say!("the update landed, and its reservation of the index could not be let go of: {why}");
            }
            Ok(())
        }
        Err(Failure::Refused(why)) => Err(Stopped::Refused(disposed(why, &application, &record))),
        Err(Failure::Uncertain(why)) => Err(Stopped::Uncertain(unsure(prepared, &application, progress, &why).await)),
    }
}

/// Reserves the index by making its lock, which must not be there.
pub(super) fn reserve(lock: &Path, record: &[u8]) -> Result<(), NotMerged> {
    let made = std::fs::OpenOptions::new().write(true).create_new(true).open(lock);
    let mut file = match made {
        Ok(file) => file,
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
            return Err(NotMerged::refused(format!(
                "{} is there: another git command holds the index of the checkout, or one stopped and left it. It is \
                 left as it is, and the update waits for it to be let go of",
                lock.display()
            )));
        }
        Err(e) => return Err(format!("{}: {e}", lock.display()).into()),
    };
    if let Err(e) = file.write_all(record) {
        drop(file);
        // The file was made just now, here, and is the update's own.
        let left = match std::fs::remove_file(lock) {
            Ok(()) => String::new(),
            Err(e) => format!("; and it could not be taken away: {e}"),
        };
        return Err(format!("{}: {e}{left}", lock.display()).into());
    }
    Ok(())
}

/// Lets go of the reservation, which only its own content shows to be the update's.
pub(super) fn release(lock: &Path, record: &[u8]) -> Result<(), String> {
    match std::fs::read(lock) {
        Ok(held) if held == record => std::fs::remove_file(lock).map_err(|e| format!("{}: {e}", lock.display())),
        Ok(_) => Err(format!(
            "{} is not the reservation the update made: it is left as it is",
            lock.display()
        )),
        // default: a reservation that is gone was let go of by whoever took it away, which is what is wanted.
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(format!("{}: {e}", lock.display())),
    }
}

/// Lets go of what an update that changed nothing held: the index it wrote, which was a copy, and its reservation.
/// What could not be let go of is added to why the update stopped.
fn disposed(why: NotMerged, application: &Application, record: &[u8]) -> NotMerged {
    let pending = application.pending();
    let mut left = Vec::new();
    if let Err(e) = std::fs::remove_file(&pending)
        && e.kind() != std::io::ErrorKind::NotFound
    {
        left.push(format!("{}: {e}", pending.display()));
    }
    if let Err(why) = release(&application.lock(), record) {
        left.push(why);
    }
    if left.is_empty() {
        return why;
    }
    super::also(
        why,
        &format!("What the update held could not be let go of: {}", left.join("; ")),
    )
}

/// The length and a hash of a file's content, where there is one: enough to tell that a file the update never writes
/// is as it was.
type Digest = Option<(u64, u64)>;

/// Copies the index to where the update writes its own, which must not be there, and gives the digest of what it copied.
/// An index that is not there is nothing to copy: the update then writes one.
fn copy_index(from: &Path, to: &Path) -> std::io::Result<Digest> {
    let mut input = match std::fs::File::open(from) {
        Ok(input) => input,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e),
    };
    let mut output = std::fs::OpenOptions::new().write(true).create_new(true).open(to)?;
    let mut hasher = std::hash::DefaultHasher::new();
    let (mut length, mut chunk) = (0u64, vec![0; 1 << 16]);
    loop {
        let read = input.read(&mut chunk)?;
        if read == 0 {
            break;
        }
        hasher.write(&chunk[..read]);
        length += read as u64;
        output.write_all(&chunk[..read])?;
    }
    std::fs::set_permissions(to, input.metadata()?.permissions())?;
    Ok(Some((length, hasher.finish())))
}

/// The digest of the file as it stands.
fn digest_of(path: &Path) -> std::io::Result<Digest> {
    let mut input = match std::fs::File::open(path) {
        Ok(input) => input,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e),
    };
    let mut hasher = std::hash::DefaultHasher::new();
    let (mut length, mut chunk) = (0u64, vec![0; 1 << 16]);
    loop {
        let read = input.read(&mut chunk)?;
        if read == 0 {
            break;
        }
        hasher.write(&chunk[..read]);
        length += read as u64;
    }
    Ok(Some((length, hasher.finish())))
}

/// What a look at the checkout is given beside git's arguments where it must leave the index as it is.
fn quiet() -> With {
    let mut with = verbatim();
    with.env.push(("GIT_OPTIONAL_LOCKS".to_string(), "0".to_string()));
    with
}

/// What a command that applies the merge to the checkout's files is given: the private repository's settings and
/// metadata, the checkout's files, and the index the update writes, which is a copy. Split index output is off: the
/// shared base of a split index is written where the index is, by the checkout's own repository, afterwards.
fn applying(prepared: &Prepared, pending: &Path) -> Result<With, String> {
    let utf8 = |path: &Path| {
        path.to_str().map(str::to_string).ok_or_else(|| {
            format!(
                "{} is not UTF-8, which git cannot be given here in its environment",
                path.display()
            )
        })
    };
    let mut with = prepared.private.with.clone();
    with.env.push(("GIT_DIR".to_string(), utf8(&prepared.private.git_dir)?));
    with.env.push(("GIT_WORK_TREE".to_string(), utf8(&prepared.checkout)?));
    with.env.push(("GIT_INDEX_FILE".to_string(), utf8(pending)?));
    with.settings.push("core.splitIndex=false".to_string());
    Ok(with)
}

/// What a read of the checkout gives where the update has the branch and the index held.
struct Held {
    tip: String,
    destination: String,
    /// The shared index of a split index, where the checkout has one.
    shared: Option<PathBuf>,
}

/// The steps of the update, from the reservation to the commit of the change of the branch.
async fn apply(
    project: &Project,
    prepared: &Prepared,
    application: &Application,
    progress: &mut Progress,
) -> Result<(), Failure> {
    let repo = &prepared.checkout;
    let (index, pending) = (&prepared.paths.index, application.pending());
    let original = copy_index(index, &pending).map_err(|e| format!("{}: {e}", pending.display()))?;
    let talk = transact(prepared).await?;
    *progress = Progress::Prepared;

    let held = match reread(project, prepared).await {
        Ok(held) => held,
        Err(why) => return Err(abandon(talk, Failure::Refused(why)).await),
    };

    let with = match applying(prepared, &pending) {
        Ok(with) => with,
        Err(why) => return Err(abandon(talk, why.into()).await),
    };
    let candidate = prepared.candidate.as_str();
    let args = ["checkout", "--quiet", "--no-overwrite-ignore", "--detach", candidate];
    let ran = crate::process::output(command(Git::Change, repo, &with, &args), LIMIT).await;
    match ran {
        Ok(out) if out.status.success() => {}
        // Git's refusal to overwrite what it must keep: it checks every path before it writes any. The index and the
        // checkout are shown to be as they were before the refusal is given.
        Ok(out) if out.status.code() == Some(1) => {
            let said = String::from_utf8_lossy(&out.stderr).trim_end().to_string();
            let said = format!(
                "git checkout --detach {candidate} refused to write the commit into {}: {said}",
                repo.display()
            );
            let failure = match unchanged(prepared, original).await {
                Ok(()) => Failure::Refused(said.into()),
                Err(why) => Failure::Uncertain(format!(
                    "{said}\nThe checkout could not be shown to be as it was: {why}"
                )),
            };
            return Err(abandon(talk, failure).await);
        }
        Ok(out) => {
            let said = String::from_utf8_lossy(&out.stderr).trim_end().to_string();
            let why = format!("git checkout --detach {candidate} ended with {}: {said}", out.status);
            return Err(abandon(talk, Failure::Uncertain(why)).await);
        }
        Err(unrun) => {
            let why = format!("git checkout --detach {candidate} did not end: {}", String::from(unrun));
            return Err(abandon(talk, Failure::Uncertain(why)).await);
        }
    }
    *progress = Progress::Written;

    if let Err(why) = checked_out(prepared, &with).await {
        return Err(abandon(talk, Failure::Uncertain(why)).await);
    }
    *progress = Progress::CheckedOut;
    if held.shared.is_some()
        && let Err(why) = split(prepared, &pending).await
    {
        return Err(abandon(talk, Failure::Uncertain(why)).await);
    }
    if let Err(e) = tokio::fs::rename(&pending, index).await {
        let why = format!(
            "the new index {} could not be put in the place of {}: {e}",
            pending.display(),
            index.display()
        );
        return Err(abandon(talk, Failure::Uncertain(why)).await);
    }
    *progress = Progress::IndexInstalled;

    match commit(talk).await {
        Ok(()) => Ok(()),
        // Git may have moved the branch and failed to say so, and the branch says which.
        Err(why) => match landed(project, prepared).await {
            Ok(true) => {
                engine_log::say!(
                    "the change of {} was committed but not acknowledged ({why}); {} is on it",
                    prepared.branch,
                    prepared.candidate
                );
                Ok(())
            }
            Ok(false) => Err(Failure::Uncertain(why)),
            Err(read) => Err(Failure::Uncertain(format!(
                "{why}; and whether the commit is on {} could not be read: {read}",
                prepared.branch
            ))),
        },
    }
}

/// Prepares the change of the branch in one `git update-ref --stdin`, and keeps it prepared: the branch `HEAD` names
/// moves from the head the merge was made on to the merge commit, the recovery reference `ORIG_HEAD` is set to the old
/// head, as a merge sets it, and no cherry-pick may be under way. The change is held until it is committed or given up.
pub(super) async fn transact(prepared: &Prepared) -> Result<Dialogue, Failure> {
    let repo = &prepared.checkout;
    let started = Dialogue::begin(
        command(Git::Change, repo, &With::default(), &["update-ref", "--stdin"]),
        LIMIT,
    );
    let mut talk = started.map_err(|e| Failure::Refused(String::from(e).into()))?;
    let (new, old) = (prepared.candidate.as_str(), prepared.base.as_str());
    let branch = prepared.branch.as_str();
    let zero = "0".repeat(new.len());
    let asked = async {
        talk.say("start\n").await?;
        expect(&mut talk, "start: ok").await?;
        talk.say(&format!(
            "update HEAD {new} {old}\noption no-deref\nupdate ORIG_HEAD {old}\noption no-deref\nverify \
             CHERRY_PICK_HEAD {zero}\nprepare\n"
        ))
        .await?;
        expect(&mut talk, "prepare: ok").await
    }
    .await;
    let Err(unrun) = asked else {
        return Ok(talk);
    };
    drop(talk);
    let stuck = matches!(unrun, Unrun::Timeout(_));
    let why = String::from(unrun);
    // Where git ended by itself it let go of what it locked. Whether the branch moved is what is said of the refusal.
    match said(Git::Read, repo, &["rev-parse", "HEAD"]).await {
        Ok(now) if now.ok && now.out != old => Err(Failure::Refused(NotMerged::refused(format!(
            "{branch} moved from {old} to {} while the update was being prepared",
            now.out
        )))),
        _ if stuck => Err(Failure::Uncertain(format!(
            "git update-ref was stopped while it prepared the change of {branch}, and may have left a lock: {why}"
        ))),
        _ => Err(Failure::Refused(NotMerged::refused(format!(
            "git did not prepare the change of {branch} from {old} to {new}: {why}"
        )))),
    }
}

/// Waits for the line the program answers with.
async fn expect(talk: &mut Dialogue, wanted: &str) -> Result<(), Unrun> {
    let heard = talk.hear().await?;
    if heard == wanted {
        return Ok(());
    }
    Err(Unrun::Cannot(format!(
        "git update-ref answered {heard:?} where {wanted:?} was waited for"
    )))
}

/// Gives up the prepared change of the branch, and gives `failure` as it was; where the change cannot be given up, that
/// is said with it, and the update is uncertain.
async fn abandon(mut talk: Dialogue, failure: Failure) -> Failure {
    let abandoned = async {
        talk.say("abort\n").await?;
        expect(&mut talk, "abort: ok").await
    }
    .await;
    let ended = match abandoned {
        Ok(()) => match talk.end().await {
            Ok((status, _)) if status.success() => Ok(()),
            Ok((status, said)) => Err(format!("git update-ref ended with {status}: {said}")),
            Err(unrun) => Err(String::from(unrun)),
        },
        Err(unrun) => Err(String::from(unrun)),
    };
    match ended {
        Ok(()) => failure,
        Err(why) => Failure::Uncertain(format!(
            "{}\nThe prepared change of the branch could not be given up, and a lock of git's may be left: {why}",
            failure.words()
        )),
    }
}

/// Commits the prepared change of the branch: git answers that it did, and ends well.
pub(super) async fn commit(mut talk: Dialogue) -> Result<(), String> {
    let committed = async {
        talk.say("commit\n").await?;
        expect(&mut talk, "commit: ok").await
    }
    .await;
    committed.map_err(String::from)?;
    match talk.end().await {
        Ok((status, _)) if status.success() => Ok(()),
        Ok((status, said)) => Err(format!("git update-ref ended with {status} after it committed: {said}")),
        Err(unrun) => Err(String::from(unrun)),
    }
}

/// Whether the commit is on the branch now ([`on_branch`]).
pub(super) async fn landed(project: &Project, prepared: &Prepared) -> Result<bool, String> {
    on_branch(project, &prepared.branch, prepared.kind, &prepared.candidate).await
}

/// Reads the checkout again, with the branch and the index held, and refuses where anything the merge was prepared on
/// has changed: the settings Git reads and the files outside the tree that it reads, the checkout's own state, the
/// branch it is on and the head that branch is at. Nothing is written by these reads. Gives where a split index's shared
/// base is, where the checkout has one.
async fn reread(project: &Project, prepared: &Prepared) -> Result<Held, NotMerged> {
    let repo = &prepared.checkout;
    let mut again = super::Inputs::new(&prepared.branch, repo);
    crate::git::refused(project, &prepared.dirs, Some(&mut again)).await?;
    let lent = again.lent()?;
    let changed = prepared.lent.differs(&lent);
    if !changed.is_empty() {
        return Err(NotMerged::refused(format!(
            "the settings of the checkout that an update reads changed while the update was being prepared: {}",
            changed.join(", ")
        )));
    }
    let quiet = quiet();
    fit_checkout_with(project, repo, &prepared.branch, &quiet).await?;
    let read = bytes_with(
        repo,
        &quiet,
        &[
            "rev-parse",
            "HEAD",
            "--symbolic-full-name",
            "HEAD",
            "--shared-index-path",
        ],
    )
    .await?;
    let held = held_from(&read)?;
    if held.tip != prepared.base {
        return Err(NotMerged::refused(format!(
            "{} moved from {} to {} while the update was being prepared",
            prepared.branch, prepared.base, held.tip
        )));
    }
    let reference = format!("refs/heads/{}", prepared.branch);
    if held.destination != reference {
        return Err(NotMerged::refused(format!(
            "HEAD of the repository's checkout {} leads to {}, not to {reference}",
            repo.display(),
            held.destination
        )));
    }
    // Only a merge is made by the untracked attribute files; a commit that is moved to is written by Git from the
    // checkout's files as they stand.
    let rules = super::inputs::discover(repo, &lent, &prepared.paths.common, prepared.kind == Kind::Merge).await?;
    let changed = prepared.rules.differs(&rules);
    if !changed.is_empty() {
        return Err(NotMerged::refused(format!(
            "files the update is made by changed while the update was being prepared: {}",
            changed.join(", ")
        )));
    }
    Ok(held)
}

/// What `git rev-parse HEAD --symbolic-full-name HEAD --shared-index-path` printed: the head, the reference it leads
/// to, and the shared index's path, which is the rest of the output and holds anything a path may.
fn held_from(read: &[u8]) -> Result<Held, String> {
    use std::os::unix::ffi::OsStrExt;
    let mut lines = read.splitn(3, |byte| *byte == b'\n');
    let (Some(tip), Some(destination)) = (lines.next(), lines.next()) else {
        return Err(format!(
            "git rev-parse said {:?} of HEAD, which is not its commit and the reference it leads to",
            String::from_utf8_lossy(read)
        ));
    };
    let shared = lines
        .next()
        .and_then(|rest| rest.strip_suffix(b"\n"))
        .filter(|path| !path.is_empty());
    Ok(Held {
        tip: String::from_utf8_lossy(tip).into_owned(),
        destination: String::from_utf8_lossy(destination).into_owned(),
        shared: shared.map(|path| PathBuf::from(std::ffi::OsStr::from_bytes(path))),
    })
}

/// Whether the checkout is as it was before a refused write: the index is the copy's original, the head is where it
/// was, and no tracked file changed. Git checks every path before it writes any, so an obstruction leaves all three; a
/// failure that wrote a tracked file shows here.
async fn unchanged(prepared: &Prepared, original: Digest) -> Result<(), String> {
    let repo = &prepared.checkout;
    let index = digest_of(&prepared.paths.index).map_err(|e| format!("{}: {e}", prepared.paths.index.display()))?;
    if index != original {
        return Err(format!("{} is not the index it was", prepared.paths.index.display()));
    }
    let quiet = quiet();
    let tip = git_with(Git::Read, repo, &quiet, &["rev-parse", "HEAD"]).await?;
    if tip != prepared.base {
        return Err(format!("{} is at {tip}, not at {}", prepared.branch, prepared.base));
    }
    let changes = checkout_changes_with(repo, &quiet).await?;
    if !changes.is_empty() {
        return Err(format!("tracked files changed:\n{changes}"));
    }
    Ok(())
}

/// Checks what the write made: the private head is the merge commit and no tracked file differs from it. A submodule's
/// own checkout is not one of the files: neither the merge nor Git's own checkout writes it, so a submodule whose commit
/// the merge moved reads as changed after the write, as it does after Git's own merge, and its changes are not asked of
/// the status.
async fn checked_out(prepared: &Prepared, with: &With) -> Result<(), String> {
    let repo = &prepared.checkout;
    let head = git_with(Git::Read, repo, with, &["rev-parse", "HEAD"]).await?;
    if head != prepared.candidate {
        return Err(format!(
            "the head after the write is {head}, not {}",
            prepared.candidate
        ));
    }
    let mut verbatim = with.clone();
    verbatim.settings.push("core.quotepath=off".to_string());
    let changes = git_with(
        Git::Read,
        repo,
        &verbatim,
        &[
            "status",
            "--porcelain",
            "--untracked-files=no",
            "--ignore-submodules=all",
        ],
    )
    .await?;
    if !changes.is_empty() {
        return Err(format!("the files differ from the commit after the write:\n{changes}"));
    }
    Ok(())
}

/// Makes the index the update wrote a split index again, as the checkout's was: git, given the checkout's repository
/// and the index it wrote, writes the new shared base there, and keeps the older ones, which other indexes may use. The
/// checkout's repository is then shown to read the index as the merge's.
async fn split(prepared: &Prepared, pending: &Path) -> Result<(), String> {
    let repo = &prepared.checkout;
    let mut with = With::default();
    with.env.push((
        "GIT_INDEX_FILE".to_string(),
        pending
            .to_str()
            .ok_or_else(|| format!("{} is not UTF-8", pending.display()))?
            .to_string(),
    ));
    with.settings.push("splitIndex.sharedIndexExpire=never".to_string());
    with.settings.push("core.splitIndex=true".to_string());
    git_with(Git::Change, repo, &with, &["update-index", "--split-index"]).await?;
    let read = said_with(
        Git::Read,
        repo,
        &with,
        &["diff-index", "--cached", "--quiet", &prepared.candidate, "--"],
    )
    .await?;
    if !read.ok {
        return Err(format!(
            "the checkout's repository does not read the new split index as the commit: {}",
            read.err
        ));
    }
    Ok(())
}

/// What is said of an update that stopped where it cannot tell what it did: how far it was confirmed, where the branch
/// and the recovery reference stand where they can be read, and what is left to look at, for whoever owns the checkout.
async fn unsure(prepared: &Prepared, application: &Application, progress: Progress, why: &str) -> String {
    let repo = &prepared.checkout;
    let tip = match said(Git::Read, repo, &["rev-parse", "HEAD"]).await {
        Ok(now) if now.ok => now.out,
        Ok(now) => format!("not readable ({})", now.err),
        Err(read) => format!("not readable ({read})"),
    };
    let recovery = match said(Git::Read, repo, &["rev-parse", "--verify", "--quiet", "ORIG_HEAD"]).await {
        Ok(now) if now.ok => now.out,
        Ok(_) => "not set".to_string(),
        Err(read) => format!("not readable ({read})"),
    };
    let pending = application.pending();
    format!(
        "The {title} stopped where it cannot tell what it did, and what it holds is left as it is: {why}\n{done}\n{main} \
         is at {tip}; the commit {candidate} was to be put in on {base}. ORIG_HEAD, which the update sets to {base} when \
         it lands, is {recovery}.\nLeft for you to look at: the reservation of the index of {repo}, {lock}, whose \
         content names this update; the index the update wrote, {pending}, which is {written}; and the repository the \
         update was prepared in, {scratch}. Look at the checkout with `git status`: the files and the index may hold \
         part of the update. Once it is as it should be, and no git command runs in it, remove {lock}; the engine then \
         goes on from there, and makes the update again if it did not land.",
        title = application.title(),
        main = prepared.branch,
        why = why.trim_end(),
        done = progress.said(),
        candidate = prepared.candidate,
        base = prepared.base,
        repo = repo.display(),
        lock = application.lock().display(),
        pending = text(&pending),
        written = if pending.exists() { "there" } else { "not there" },
        scratch = prepared.scratch.display(),
    )
}
