//! The work's place in the project's local repository, with plain `git`: a branch and a worktree for each work, or, of
//! a work that follows main, a worktree on no branch that is moved to main's head; what the check before the merge
//! finds in them, and the merge into the repository's own main branch. Each is idempotent, since a round may be given
//! again after the process started again: what was done already is found and said again, not done a second time.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use store::WorkNumber;
use tokio::process::Command;
use uuid::Uuid;

use crate::commit_lines::Whose;
use crate::host::{Failed, NotMerged};
use crate::programs::Git;
use crate::settings::{Identity, Project};

/// What every git command of the engine's is given before its own arguments, as the entry gives it.
pub use crate::programs::SAFE;

mod aside;
mod local_merge;
pub(crate) use aside::pending as pending_aside;
pub(crate) use aside::set_aside_for;
// The tests of what stops the engine between the move and the merge move without merging.
#[cfg(test)]
pub(crate) use aside::set_aside;

/// The directory in the data directory that holds the works' worktrees.
pub const WORKTREES: &str = "worktrees";

/// What every work's branch name begins with. The full CI workflow reads it to leave a work's pull request alone.
pub const BRANCH_PREFIX: &str = "work-";

/// Where a work is done: its branch and its worktree, both named by the work's number and by the installation, so
/// that an installation with a new data directory never takes up a branch another left.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Place {
    /// The branch's name, as `git worktree add` takes it to check it out.
    pub branch: String,
    /// The work's worktree.
    pub dir: PathBuf,
}

impl Place {
    /// The branch's full reference, by which every other command names it.
    pub fn reference(&self) -> String {
        format!("refs/heads/{}", self.branch)
    }
}

/// Where the work is done, the commit of the main branch it started from (the latest commit of main its branch holds,
/// whatever the branch was made at), and whether its branch was there already, as a work's that was cancelled and
/// reopened, whose cancel kept its branch, or one whose start was cut off.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Started {
    pub place: Place,
    pub from: String,
    pub kept: bool,
}

/// The installation's part of the names of its branches and worktrees: the first eight characters of its id.
pub fn tag(installation: &Uuid) -> String {
    installation.simple().to_string()[..8].to_string()
}

/// The work's place, by its number and the installation's tag, in the data directory given.
pub fn place(data: &Path, tag: &str, work: WorkNumber) -> Place {
    let name = format!("{}-{tag}", work.0);
    Place {
        branch: branch_name(work, tag),
        dir: data.join(WORKTREES).join(name),
    }
}

pub(crate) fn branch_name(work: WorkNumber, tag: &str) -> String {
    format!("{BRANCH_PREFIX}{}-{tag}", work.0)
}

/// The work whose branch this is, as the installation of this tag names its works' branches ([`place`]); none for a
/// branch of any other name, another installation's works' included.
pub(crate) fn work_of(name: &str, tag: &str) -> Option<WorkNumber> {
    let number = name.strip_prefix(BRANCH_PREFIX)?.strip_suffix(tag)?.strip_suffix('-')?;
    if number.is_empty() || !number.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    // default: a number too large for a work's is no work's, as no work is numbered so.
    let work = WorkNumber(number.parse().ok()?);
    (name == branch_name(work, tag)).then_some(work)
}

/// Whether the name is one the engine gives a work's branch, `work-<the work's number>-<an installation's tag>`, of any
/// installation: a branch of that name is a work's, and what is on it is not the engine's to close.
pub fn is_a_works_branch(name: &str) -> bool {
    let Some((number, tag)) = name.strip_prefix("work-").and_then(|rest| rest.split_once('-')) else {
        return false;
    };
    !number.is_empty()
        && number.chars().all(|c| c.is_ascii_digit())
        && tag.len() == 8
        && tag.chars().all(|c| c.is_ascii_hexdigit())
}

/// What a git command gave: whether it exited with 0, and its standard output and error.
pub(crate) struct Said {
    pub(crate) ok: bool,
    pub(crate) code: Option<i32>,
    pub(crate) out: String,
    pub(crate) err: String,
}

/// Runs git for the purpose in the directory; says why where it cannot be started. Git is given, of the engine's
/// environment, only what the agents are given of it (`cli::KEPT` and every `LC_*`), with the engine's own `HOME`,
/// which holds the git configuration of the owner and not the agents' empty home, so that no `GIT_*` variable of the
/// engine's reaches it but the one the entry sets; the entry also sets `LC_ALL=C` ([`crate::programs::git`]).
pub(crate) async fn said(purpose: Git, dir: &Path, args: &[&str]) -> Result<Said, String> {
    said_with(purpose, dir, &With::default(), args).await
}

/// The text of a file of a commit, `spec` being `<commit>:<path>`, as it is; or why it cannot be read.
pub(crate) async fn blob(dir: &Path, spec: &str) -> Result<String, String> {
    let output = crate::process::output(
        command(Git::Read, dir, &With::default(), &["cat-file", "blob", spec]),
        LIMIT,
    )
    .await?;
    if !output.status.success() {
        let said = String::from_utf8_lossy(&output.stderr);
        return Err(format!("{spec} cannot be read: {}", said.trim()));
    }
    String::from_utf8(output.stdout).map_err(|_| format!("{spec} is not UTF-8"))
}

/// How long a git command may take before it is given up: a fetch or a push of a large repository over a slow
/// connection, at the most. A connection that stalls is given up sooner, by the low-speed limit pushes and fetches
/// are given.
pub const LIMIT: std::time::Duration = std::time::Duration::from_secs(15 * 60);

/// What a git command is given beside its arguments: settings before them, as `-c` pairs, and variables of its
/// environment beside those [`said`] keeps. Neither is said where the command fails, so that a credential given in
/// the environment is said nowhere.
#[derive(Clone, Debug, Default)]
pub(crate) struct With {
    pub(crate) settings: Vec<String>,
    pub(crate) env: Vec<(String, String)>,
    pub(crate) config: Vec<(String, OsString)>,
}

impl With {
    fn original_objects() -> Self {
        Self {
            settings: Vec::new(),
            env: ["GIT_NO_REPLACE_OBJECTS", "GIT_NO_LAZY_FETCH", "GIT_ALLOW_PROTOCOL"]
                .into_iter()
                .zip(["1", "1", "none"])
                .map(|(key, value)| (key.to_string(), value.to_string()))
                .collect(),
            config: Vec::new(),
        }
    }
    /// What has git make a commit by the identity, as author and as committer: git's own four variables, which stand
    /// above every configuration and every `-c`, as every round's git is given them
    /// ([`crate::commit_lines::environment`]).
    pub(crate) fn by(identity: &Identity) -> With {
        With {
            env: identity_variables(identity),
            ..With::default()
        }
    }
}

/// A commit whose author or committer is not the installation's identity, each as git writes it, `Name <email>`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NotBy {
    pub commit: String,
    pub author: String,
    pub committer: String,
}

/// Each commit that `tip` holds and `base` does not whose author or committer is not the `identity`, newest first;
/// none where every one is by it (decision every-commit-is-by-the-installations-identity). One start of git reads them
/// all. `base` and `tip` are any names git takes for a commit.
pub(crate) async fn not_by(dir: &Path, base: &str, tip: &str, identity: &Identity) -> Result<Vec<NotBy>, String> {
    let range = format!("{base}..{tip}");
    let format = "--format=%H%x00%an <%ae>%x00%cn <%ce>";
    let listed = git(Git::Read, dir, &["log", format, "--end-of-options", &range]).await?;
    let written = identity.written();
    let mut found = Vec::new();
    for line in listed.lines().filter(|line| !line.is_empty()) {
        let fields: Vec<&str> = line.split('\0').collect();
        let [commit, author, committer] = fields.as_slice() else {
            return Err(format!(
                "git log said {line:?} of a commit, which is not its three fields"
            ));
        };
        if *author != written || *committer != written {
            found.push(NotBy {
                commit: commit.to_string(),
                author: author.to_string(),
                committer: committer.to_string(),
            });
        }
    }
    Ok(found)
}

/// Why the commits are refused, where any is: each with who wrote and who committed it, and whom every commit is by.
pub(crate) fn refused_not_by(what: &str, found: &[NotBy], identity: &Identity) -> Option<String> {
    if found.is_empty() {
        return None;
    }
    let each: Vec<String> = (found.iter())
        .map(|c| format!("{} by {}, committed by {}", c.commit, c.author, c.committer))
        .collect();
    Some(format!(
        "{what} holds commits not on main that are not by {}, whom every commit of the works is by: {}",
        identity.written(),
        each.join("; ")
    ))
}

/// Git's variables that name a commit's author and its committer, each the identity
/// (decision every-commit-is-by-the-installations-identity).
pub fn identity_variables(identity: &Identity) -> Vec<(String, String)> {
    let [author_name, author_email, committer_name, committer_email] = crate::cli::COMMIT_IDENTITY;
    [
        (author_name, &identity.name),
        (author_email, &identity.email),
        (committer_name, &identity.name),
        (committer_email, &identity.email),
    ]
    .map(|(name, value)| (name.to_string(), value.clone()))
    .into()
}

/// Runs git for the purpose in the directory as [`said`] does, with what is given beside its arguments.
pub(crate) async fn said_with(purpose: Git, dir: &Path, with: &With, args: &[&str]) -> Result<Said, String> {
    let output = crate::process::output(command(purpose, dir, with, args), LIMIT).await?;
    Ok(Said {
        ok: output.status.success(),
        code: output.status.code(),
        out: String::from_utf8_lossy(&output.stdout).trim_end().to_string(),
        err: String::from_utf8_lossy(&output.stderr).trim_end().to_string(),
    })
}

/// The git command [`said_with`] runs for the purpose in the directory, as [`build`] makes it.
fn command(purpose: Git, dir: &Path, with: &With, args: &[&str]) -> Command {
    Command::from(build(purpose, dir, with, args))
}

/// Every git command of the engine's, whether it is waited for in a task ([`said_with`], [`cat_file`]) or in a thread
/// ([`blocking`]): made by the entry ([`crate::programs::git`]), which gives it [`SAFE`], an environment of only what
/// [`said`] says, and no prompt and no input unless its caller gives one; with what it is given beside its arguments.
fn build(purpose: Git, dir: &Path, with: &With, args: &[&str]) -> std::process::Command {
    let mut command = crate::programs::git(purpose, dir, &with.settings, args);
    command.envs(with.env.iter().cloned());
    if !with.config.is_empty() {
        command.env("GIT_CONFIG_COUNT", with.config.len().to_string());
        for (index, (key, value)) in with.config.iter().enumerate() {
            command.env(format!("GIT_CONFIG_KEY_{index}"), key);
            command.env(format!("GIT_CONFIG_VALUE_{index}"), value);
        }
    }
    command
}

/// How long a git command that is waited for in a thread may take: the reads that use it, of one object or one path of a
/// commit, end in milliseconds, so one that has not ended in this long is hung and is stopped. A thread that runs it is
/// waited for as the engine stops in order, so this is also the most that stop waits for it.
const BLOCKING_LIMIT: std::time::Duration = std::time::Duration::from_secs(60);

/// Runs git for the purpose in the directory and waits for it in the thread that calls, for the places that are not
/// tasks, as [`said_with`] does in a task ([`crate::process::output_blocking`]): in a group of its own, with
/// [`BLOCKING_LIMIT`], its end waited for and not its pipes', and what it left stopped. What it printed and how it
/// ended; or why it cannot be run or did not end in time.
pub(crate) fn blocking(purpose: Git, dir: &Path, args: &[&str]) -> Result<std::process::Output, String> {
    crate::process::output_blocking(build(purpose, dir, &With::default(), args), &[], BLOCKING_LIMIT)
        .map_err(String::from)
}

/// Runs git in the directory as [`blocking`] does, for the settings page's keeping of the installation's file
/// ([`Git::Settings`]) and its look at each project's checkout, and gives what git printed and how it ended. The page
/// cannot take the engine's crates in, and is given it as a function; it reads the answer itself, since only it says
/// what an exit code means for each of its questions.
pub fn blocking_settings(dir: &Path, args: &[&str]) -> std::io::Result<std::process::Output> {
    blocking(Git::Settings, dir, args).map_err(std::io::Error::other)
}

/// Runs git for the purpose in the directory and gives its standard output; or says what failed, with what git said.
pub(crate) async fn git(purpose: Git, dir: &Path, args: &[&str]) -> Result<String, String> {
    git_with(purpose, dir, &With::default(), args).await
}

/// Runs git for the purpose in the directory as [`git`] does, with what is given beside its arguments.
pub(crate) async fn git_with(purpose: Git, dir: &Path, with: &With, args: &[&str]) -> Result<String, String> {
    let said = said_with(purpose, dir, with, args).await?;
    if said.ok {
        Ok(said.out)
    } else {
        let words = if said.err.is_empty() { said.out } else { said.err };
        Err(format!("git {} failed in {}: {words}", args.join(" "), dir.display()))
    }
}

/// Reads with git in the directory as [`git`] does, and gives its standard output byte for byte, where a text made of
/// it could be the same of two outputs.
pub(crate) async fn bytes(dir: &Path, args: &[&str]) -> Result<Vec<u8>, String> {
    bytes_with(dir, &With::default(), args).await
}

pub(crate) async fn original_listing(dir: &Path, commit: &str) -> Result<Vec<u8>, String> {
    bytes_with(
        dir,
        &With::original_objects(),
        &["ls-tree", "-r", "-t", "-l", "-z", "--full-tree", commit],
    )
    .await
}

/// Reads with git in the directory as [`bytes`] does, with what is given beside its arguments.
pub(crate) async fn bytes_with(dir: &Path, with: &With, args: &[&str]) -> Result<Vec<u8>, String> {
    let output = crate::process::output(command(Git::Read, dir, with, args), LIMIT).await?;
    if output.status.success() {
        return Ok(output.stdout);
    }
    let words = String::from_utf8_lossy(&output.stderr);
    let (args, dir) = (args.join(" "), dir.display());
    Err(format!("git {args} failed in {dir}: {}", words.trim_end()))
}

/// The content of each of these files of the commit, in their order, as [`contents`] gives it; none of one the commit
/// does not hold.
pub(crate) async fn blobs(dir: &Path, commit: &str, paths: &[&str]) -> Result<Vec<Option<Vec<u8>>>, String> {
    contents(dir, &of_commit(commit, paths)).await
}

/// The content of each of these names, in their order, as one run of `git cat-file --batch` in the directory reads
/// them: a name as `git cat-file` takes one, such as `<commit>:<path>` or `<ref>:<path>`; none for a name that names no
/// object. However many the names, one start of git reads them all. They are given on git's input, never as its
/// arguments, so that no name is read as an option; one that holds a line break, which that input cannot carry, is
/// refused.
pub(crate) async fn contents<S: AsRef<str>>(dir: &Path, names: &[S]) -> Result<Vec<Option<Vec<u8>>>, String> {
    if names.is_empty() {
        return Ok(Vec::new());
    }
    let out = cat_file(dir, &With::default(), names, "--batch").await?;
    batch(&out, names.len())
}

pub(crate) async fn original_objects(dir: &Path, ids: &[&str]) -> Result<Vec<Option<Found>>, String> {
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    let out = cat_file(dir, &With::original_objects(), ids, "--batch").await?;
    found(&out, ids.len())
}

/// Whether the commit holds each of these paths, a file or a directory, in their order, as one run of
/// `git cat-file --batch-check` in the directory says; the paths are given as [`blobs`] gives its own.
pub(crate) async fn holds(dir: &Path, commit: &str, paths: &[&str]) -> Result<Vec<bool>, String> {
    if paths.is_empty() {
        return Ok(Vec::new());
    }
    let found = objects(dir, &of_commit(commit, paths)).await?;
    Ok(found.iter().map(Option::is_some).collect())
}

/// The names of these paths of the commit, as `git cat-file` takes them: `<commit>:<path>`.
fn of_commit(commit: &str, paths: &[&str]) -> Vec<String> {
    paths.iter().map(|path| format!("{commit}:{path}")).collect()
}

/// The object each of these names names, in their order, as one run of `git cat-file --batch-check` in the directory
/// resolves them: a name as `git rev-parse` takes one, such as `refs/heads/<branch>^{commit}`, `<commit>^{tree}` or
/// `<commit>:<path>`; none for a name that names no object, or more than one. One start of git answers every name, and
/// the names are given on its input, never as its arguments, so that no name is read as an option.
pub(crate) async fn objects<S: AsRef<str>>(dir: &Path, names: &[S]) -> Result<Vec<Option<String>>, String> {
    if names.is_empty() {
        return Ok(Vec::new());
    }
    let out = cat_file(dir, &With::default(), names, "--batch-check").await?;
    let text = String::from_utf8_lossy(&out);
    let lines: Vec<&str> = text.lines().collect();
    if lines.len() != names.len() {
        return Err(format!(
            "git cat-file --batch-check said {} lines for {} names",
            lines.len(),
            names.len()
        ));
    }
    lines
        .into_iter()
        .map(|line| {
            if line.ends_with(" missing") || line.ends_with(" ambiguous") {
                return Ok(None);
            }
            match line.split(' ').next() {
                Some(id) if !id.is_empty() => Ok(Some(id.to_string())),
                _ => Err(format!(
                    "git cat-file --batch-check said {line:?}, which names no object"
                )),
            }
        })
        .collect()
}

/// The object each of these names names, as [`objects`] finds them in one start of git; or, where a name names none,
/// that it does not.
pub(crate) async fn named<S: AsRef<str>>(dir: &Path, names: &[S]) -> Result<Vec<String>, String> {
    let found = objects(dir, names).await?;
    (names.iter().zip(found))
        .map(|(name, found)| {
            let name = name.as_ref();
            found.ok_or_else(|| format!("{name} names no object in {}", dir.display()))
        })
        .collect()
}

/// The objects two names name, as [`named`] finds them in one start of git.
pub(crate) async fn two(dir: &Path, one: &str, other: &str) -> Result<(String, String), String> {
    match named(dir, &[one, other]).await?.as_slice() {
        [one, other] => Ok((one.clone(), other.clone())),
        found => Err(format!("git named {} objects for two names", found.len())),
    }
}

/// What one run of `git cat-file` in `mode` gives for each of these lines, which it is given on its input one to a
/// line; a line git would read as another is refused.
async fn cat_file<S: AsRef<str>>(dir: &Path, with: &With, lines: &[S], mode: &str) -> Result<Vec<u8>, String> {
    if let Some(line) = lines.iter().map(AsRef::as_ref).find(|line| unreadable(line)) {
        return Err(unreadable_said(line));
    }
    let input: String = lines.iter().map(|line| format!("{}\n", line.as_ref())).collect();
    // The input is written while the output is read: git answers each line as it reads it, and would wait for its
    // output to be read while its input waits to be written. It is closed once written, so that git ends.
    let reading = command(Git::Read, dir, with, &["cat-file", mode]);
    let output = crate::process::output_given(reading, input.as_bytes(), LIMIT)
        .await
        .map_err(|unrun| match unrun {
            crate::process::Unrun::Timeout(_) => format!("git cat-file did not end within {} seconds", LIMIT.as_secs()),
            crate::process::Unrun::Cannot(why) => why,
        })?;
    if !output.status.success() {
        let said = String::from_utf8_lossy(&output.stderr).trim_end().to_string();
        return Err(format!("git cat-file {mode} failed in {}: {said}", dir.display()));
    }
    Ok(output.stdout)
}

/// Whether git would read this line of its input as another: it ends a line at a line break, ends a name at a NUL and
/// drops a carriage return that ends a line.
fn unreadable(line: &str) -> bool {
    line.contains('\n') || line.contains('\0') || line.ends_with('\r')
}

/// What is said of a line [`unreadable`] says git would read as another.
fn unreadable_said(line: &str) -> String {
    format!("git cat-file cannot be given {line:?}, which holds a line break or a NUL, or ends in a carriage return")
}

/// An object `git cat-file --batch` gave for a name.
#[derive(Debug)]
pub(crate) struct Found {
    /// Its id, whole.
    pub id: String,
    /// What it is: `blob`, `commit`, `tree` or `tag`.
    pub kind: String,
    pub content: Vec<u8>,
}

/// The objects these names name, each with what it is and its content, in their order, as one run of
/// `git cat-file --batch` in the directory gives them, waited for in the thread that calls as [`blocking`] is; none for
/// a name that names no object, or more than one. The names are given on git's input, which is written while its output
/// is read, as [`contents`] gives them. One start of git answers every name.
pub(crate) fn blocking_found(purpose: Git, dir: &Path, names: &[&str]) -> Result<Vec<Option<Found>>, String> {
    if let Some(name) = names.iter().find(|name| unreadable(name)) {
        return Err(unreadable_said(name));
    }
    let reading = build(purpose, dir, &With::default(), &["cat-file", "--batch"]);
    let input: String = names.iter().map(|name| format!("{name}\n")).collect();
    let output = crate::process::output_blocking(reading, input.as_bytes(), BLOCKING_LIMIT).map_err(String::from)?;
    if !output.status.success() {
        let said = String::from_utf8_lossy(&output.stderr).trim_end().to_string();
        return Err(format!("git cat-file --batch failed in {}: {said}", dir.display()));
    }
    found(&output.stdout, names.len())
}

/// The objects a run of `git cat-file --batch` gave for this many lines of its input, in their order: each one's
/// content after the line `<id> <type> <size>`, and none of one it said was missing.
fn batch(out: &[u8], count: usize) -> Result<Vec<Option<Vec<u8>>>, String> {
    Ok(found(out, count)?
        .into_iter()
        .map(|found| found.map(|found| found.content))
        .collect())
}

/// The objects a run of `git cat-file --batch` gave as [`batch`] reads them, with what each is.
fn found(out: &[u8], count: usize) -> Result<Vec<Option<Found>>, String> {
    let mut objects = Vec::with_capacity(count);
    let mut rest = out;
    for _ in 0..count {
        let end = (rest.iter().position(|b| *b == b'\n')).ok_or("git cat-file --batch ended before its last object")?;
        let header = String::from_utf8_lossy(&rest[..end]).into_owned();
        rest = &rest[end + 1..];
        if header.ends_with(" missing") || header.ends_with(" ambiguous") {
            objects.push(None);
            continue;
        }
        let [id, kind, size] = header.split(' ').collect::<Vec<_>>()[..] else {
            return Err(format!(
                "git cat-file --batch said {header:?}, which is not `<id> <type> <size>`"
            ));
        };
        let size = (size.parse::<usize>())
            .map_err(|_| format!("git cat-file --batch said {header:?}, which gives no size"))?;
        let content = rest.get(..size).ok_or("git cat-file --batch ended within an object")?;
        objects.push(Some(Found {
            id: id.to_string(),
            kind: kind.to_string(),
            content: content.to_vec(),
        }));
        // default: a missing separator after the last object is harmless, and a size that cannot be read, or output
        // that ends early, is an error.
        rest = rest.get(size + 1..).unwrap_or_default();
    }
    Ok(objects)
}

/// The path as git is given it: the worktree's path must not be read against the repository's directory.
fn text(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

/// Whether the work's branch is made already, as a work's that was cancelled and reopened, or one whose start was cut
/// off, has it.
pub(crate) async fn branch_made(project: &Project, place: &Place) -> Result<bool, String> {
    let found = said(
        Git::Read,
        &project.repo,
        &["rev-parse", "--verify", "--quiet", &place.reference()],
    )
    .await?;
    Ok(found.ok)
}

/// Makes the work's branch at `at`, the commit its work starts from: the head of main as the host gives it, or what its
/// item continues; and its worktree, keeping both where they are made already, a worktree whose checkout was cut
/// excepted, which is taken away and made again. `main` is the head of main, by which the commit of main the branch
/// started from is worked out.
///
/// `held` is what the caller holds of the repository. It is let go once the branch is made and git names the worktree,
/// and the worktree's files are written after that ([`fill`]), so that works that start together write theirs at once.
pub async fn start(project: &Project, place: &Place, at: &str, main: &str, held: impl Send) -> Result<Started, String> {
    configuration(project, place).await?;
    let repo = &project.repo;
    let branch = place.reference();
    // A worktree whose checkout a stop or a crash cut is made again: it is not the work's worktree, whatever its
    // directory holds ([`clear_unfinished`]).
    clear_unfinished(project, &place.dir).await?;
    let kept = said(Git::Read, repo, &["rev-parse", "--verify", "--quiet", &branch])
        .await?
        .ok;
    // The commit of main the branch started from, where the branch is made here at `at`: the newest commit `at` and
    // main have in common, which is asked before the branch is made.
    let mut made_from = None;
    let made = !place.dir.exists();
    if !made {
        let head = said(Git::Read, &place.dir, &["symbolic-ref", "--quiet", "HEAD"]).await?;
        // A checkout on no branch at the work's place is what a fork of the ended work runs in: a reopened work takes
        // it up, keeping the directory, as the fork may run there still.
        if head.code == Some(1) && kept {
            git(Git::Change, &place.dir, &["checkout", "--quiet", &place.branch]).await?;
        } else if !head.ok {
            return Err(format!("git symbolic-ref of {}: {}", place.dir.display(), head.err));
        } else if head.out != branch {
            return Err(format!(
                "{} is there already, and is not the worktree of the branch {branch}: it is on {}",
                place.dir.display(),
                head.out,
            ));
        }
    } else {
        if let Some(parent) = place.dir.parent() {
            tokio::fs::create_dir_all(parent)
                .await
                .map_err(|e| format!("{}: {e}", parent.display()))?;
        }
        // A worktree whose directory was taken away is still named by the repository until it is pruned.
        git(Git::Change, repo, &["worktree", "prune"]).await?;
        let dir = text(&place.dir);
        // `worktree add` checks a branch out by its short name; given the full reference it would detach HEAD.
        if kept {
            name_worktree(repo, &[&dir, &place.branch]).await?;
        } else {
            // A branch with no history in common with main could never be merged into it. It is refused before the
            // branch is made: a branch made is taken as it is by the next start, which reads nothing of what the item
            // continues, so the work would stay stuck at it.
            // A branch made at main's head itself, named by its id, holds it: that is the newest commit they share.
            let shared = match at == main && is_an_id(main) {
                true => main.to_string(),
                false => {
                    let shared = said(Git::Read, repo, &["merge-base", main, at]).await?;
                    match shared.code {
                        Some(0) => shared.out,
                        Some(1) => {
                            return Err(format!(
                                "the commit {at} has no history in common with main, which is {main}: a branch made \
                                 there could never be merged into main, so the work's branch is not made"
                            ));
                        }
                        _ => return Err(format!("git merge-base {main} {at}: {}", shared.err)),
                    }
                }
            };
            name_worktree(repo, &["-b", &place.branch, &dir, at]).await?;
            made_from = Some(shared);
        }
    }
    let from = match made_from {
        Some(from) => from,
        None => git(Git::Read, repo, &["merge-base", main, &branch]).await?,
    };
    drop(held);
    if made {
        fill(repo, &place.dir).await?;
    }
    Ok(Started {
        place: place.clone(),
        from,
        kept,
    })
}

/// Whether the name is a whole object id, of SHA-1 or of SHA-256, and no name of a reference.
pub(crate) fn is_an_id(name: &str) -> bool {
    matches!(name.len(), 40 | 64) && name.chars().all(|c| c.is_ascii_hexdigit())
}

/// Where a work that follows main is done, and the commit of main its directory was made at: made there now, or found
/// there already ([`place_on_main`]). Such a work has no branch, and its place's branch is never made.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OnMain {
    pub place: Place,
    pub at: String,
}

/// Makes the directory of a work that follows main at `at`, the head of main as the host gives it: a worktree of the
/// repository on no branch, so that no branch is made and none ever takes main in by a merge (decision
/// a-work-that-follows-main-has-no-branch). A finished directory there already, as one a `place` that stopped before it
/// said so leaves, is taken as it is, at the commit it holds, and no second is made; one whose checkout was cut is taken
/// away and made again ([`clear_unfinished`]); one that is on a branch is no directory of a work that follows main, and
/// is refused. `held` is let go before the files are written, as [`start`] lets it go.
pub async fn place_on_main(project: &Project, place: &Place, at: &str, held: impl Send) -> Result<OnMain, String> {
    configuration(project, place).await?;
    clear_unfinished(project, &place.dir).await?;
    if place.dir.exists() {
        // The commit it holds, and the name of what it is on, `HEAD` where it is on no branch: one start of git.
        let said = git(
            Git::Read,
            &place.dir,
            &["rev-parse", "HEAD", "--symbolic-full-name", "HEAD"],
        )
        .await?;
        let lines: Vec<&str> = said.lines().collect();
        let [commit, on] = lines.as_slice() else {
            return Err(format!(
                "git rev-parse said {said:?} of the HEAD of {}, which is not a commit and the name of what it is on",
                place.dir.display()
            ));
        };
        if *on != "HEAD" {
            return Err(format!(
                "{} is there already, and is not the directory of a work that follows main: it is on {on}",
                place.dir.display()
            ));
        }
        return Ok(OnMain {
            place: place.clone(),
            at: commit.to_string(),
        });
    }
    if let Some(parent) = place.dir.parent() {
        tokio::fs::create_dir_all(parent)
            .await
            .map_err(|e| format!("{}: {e}", parent.display()))?;
    }
    // A worktree whose directory was taken away is still named by the repository until it is pruned.
    git(Git::Change, &project.repo, &["worktree", "prune"]).await?;
    let dir = text(&place.dir);
    name_worktree(&project.repo, &["--detach", &dir, at]).await?;
    drop(held);
    fill(&project.repo, &place.dir).await?;
    Ok(OnMain {
        place: place.clone(),
        at: at.to_string(),
    })
}

/// Makes the checkout that stands in for the worktree of an ended work at its place, on no branch, at the head of the
/// work's branch; the caller has seen that nothing is there. `held` is let go before the files are written, as [`start`]
/// lets it go.
pub(crate) async fn stand_in(project: &Project, place: &Place, held: impl Send) -> Result<(), String> {
    // A worktree whose directory was taken away is named by the repository until it is pruned.
    git(Git::Change, &project.repo, &["worktree", "prune"]).await?;
    let dir = text(&place.dir);
    name_worktree(&project.repo, &["--detach", &dir, &place.reference()]).await?;
    drop(held);
    fill(&project.repo, &place.dir).await
}

/// Puts the directory of a work that follows main, which is on no branch, at `commit`, a commit of main named by its
/// whole id, what the directory holds taken back to it: no merge, no commit and no branch is made, and nothing piles
/// up however often main moves. One start of git, which must make the change: the files and the index of a worktree
/// are git's to write.
pub(crate) async fn move_to(place: &Place, commit: &str) -> Result<(), String> {
    if !is_an_id(commit) {
        return Err(format!(
            "{commit:?} is no whole id of a commit, which the directory is put at"
        ));
    }
    git(
        Git::Change,
        &place.dir,
        &["checkout", "--quiet", "--detach", "--force", commit],
    )
    .await?;
    Ok(())
}

/// Whether there is a symbolic link at the path itself, read by the link's own metadata and not its target's.
pub(crate) fn a_link(path: &Path) -> bool {
    std::fs::symlink_metadata(path).is_ok_and(|meta| meta.file_type().is_symlink())
}

/// Takes the work's worktree away, uncommitted changes and all, what the engine set aside from it (`aside`), the commit
/// the engine kept of a directory that follows main (`crate::follows::kept_at`), and the checkouts the local check and
/// the calls of `run_tests` ran on if a stopped engine left any ([`checking`], [`checking_of`]), and keeps its branch,
/// whose commits are the work's: a worktree is a place to work in, and the work has ended. One taken away already is
/// nothing to do; what is at its place and is no worktree of the repository, or is a symbolic link, which git would
/// follow to whatever it leads to, another work's worktree among them, was not made by the engine, and is left as it
/// is. Refused, as every act is, while the repository's configuration names a program git could run
/// ([`configuration`]).
pub async fn remove(project: &Project, place: &Place) -> Result<(), String> {
    configuration(project, place).await?;
    take_away(project, &place.dir).await?;
    take_away(project, &checking(place)).await?;
    for left in checkouts_of_calls(place).await? {
        take_away(project, &left).await?;
    }
    // What the engine set aside from the worktree goes with it, and so does the commit it kept of a directory that
    // follows main.
    let aside = aside::aside_of(&place.dir);
    if aside.exists() && !a_link(&aside) {
        tokio::fs::remove_dir_all(&aside)
            .await
            .map_err(|e| format!("{}: {e}", aside.display()))?;
    }
    let at = crate::follows::kept_at(place);
    match tokio::fs::remove_file(&at).await {
        Ok(()) => {}
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => return Err(format!("{}: {e}", at.display())),
    }
    // A worktree whose directory was taken away by hand is named by the repository until it is pruned.
    git(Git::Change, &project.repo, &["worktree", "prune"]).await?;
    // The commit the check made to be landed is of no more use: merged, main holds it; not merged, nothing lands it.
    // Git deletes a reference that is not there as nothing.
    let checked = checked_reference(place);
    git(Git::Change, &project.repo, &["update-ref", "-d", &checked]).await?;
    Ok(())
}

/// A worktree the repository names: where it is, and, where it is locked, the reason it is locked for, which is empty
/// where the lock gives none.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Listed {
    pub(crate) path: PathBuf,
    pub(crate) locked: Option<String>,
}

/// The reason git locks a worktree for while `git worktree add` checks its files out, and takes the lock away when it
/// has: a worktree locked so is one whose files are not all written. Git writes it in the language of the locale it runs
/// in, and the engine runs every git command in English ([`crate::programs::git`]). A worktree the engine names with no
/// files is locked for the same reason until it has written them ([`name_worktree`], [`fill`]).
const INITIALIZING: &str = "initializing";

impl Listed {
    /// Whether the files of this worktree are not all written: an add, or the writing after it, did not end.
    fn unfinished(&self) -> bool {
        self.locked.as_deref() == Some(INITIALIZING)
    }
}

/// The linked worktrees git names in the repository, one for each, read from the records git keeps of them in the
/// repository's `worktrees` directory (gitrepository-layout): `gitdir` names the worktree's `.git`, and `locked`, where
/// it is there, holds the reason. `git worktree list` is not run: it looks whether a lock file is there and then reads
/// it, and exits where another process, as the unlock that ends the writing of another worktree's files, takes the file
/// away in between. Here a lock file gone as it is read is no lock. An entry with no `gitdir`, as one that is being
/// added or taken away, is left out, as git leaves it out. The main worktree is not among them.
pub(crate) async fn listed(repo: &Path) -> Result<Vec<Listed>, String> {
    use std::io::ErrorKind::{NotADirectory, NotFound};
    use std::os::unix::ffi::OsStrExt;
    let said = bytes(repo, &["rev-parse", "--path-format=absolute", "--git-common-dir"]).await?;
    // default: a path given with no line break after it is the whole of what git said.
    let said = said.strip_suffix(b"\n").unwrap_or(&said);
    let common = Path::new(std::ffi::OsStr::from_bytes(said));
    let records = common.join("worktrees");
    let unread = |path: &Path, e: std::io::Error| format!("{}: {e}", path.display());
    let entries = match std::fs::read_dir(&records) {
        Ok(entries) => entries,
        // Git takes the directory away with the last worktree it records.
        Err(e) if e.kind() == NotFound => return Ok(Vec::new()),
        Err(e) => return Err(unread(&records, e)),
    };
    let mut found = Vec::new();
    for entry in entries {
        let admin = entry.map_err(|e| unread(&records, e))?.path();
        let gitdir = admin.join("gitdir");
        let named = match std::fs::read(&gitdir) {
            Ok(named) => named,
            Err(e) if matches!(e.kind(), NotFound | NotADirectory) => continue,
            Err(e) => return Err(unread(&gitdir, e)),
        };
        let named = named.trim_ascii_end();
        if named.is_empty() {
            continue;
        }
        // default: git takes the `/.git` off where the path ends with it, and reads any other path as it is.
        let named = named.strip_suffix(b"/.git").unwrap_or(named);
        let lock = admin.join("locked");
        let locked = match std::fs::read(&lock) {
            Ok(reason) => Some(String::from_utf8_lossy(reason.trim_ascii()).into_owned()),
            Err(e) if e.kind() == NotFound => None,
            Err(e) => return Err(unread(&lock, e)),
        };
        found.push(Listed {
            path: joined(&admin, Path::new(std::ffi::OsStr::from_bytes(named))),
            locked,
        });
    }
    Ok(found)
}

/// The path `named` says from the directory `from`: itself where it is absolute, and else, as git writes it where its
/// worktrees are linked by relative paths, `from` with it, each `..` taking away the part before it.
fn joined(from: &Path, named: &Path) -> PathBuf {
    if named.is_absolute() {
        return named.to_path_buf();
    }
    let mut path = from.to_path_buf();
    for part in named.components() {
        match part {
            std::path::Component::ParentDir => {
                path.pop();
            }
            std::path::Component::CurDir => {}
            part => path.push(part),
        }
    }
    path
}

/// The directories git names as worktrees of the repository, one for each ([`listed`]).
pub(crate) async fn registered(repo: &Path) -> Result<Vec<PathBuf>, String> {
    Ok(listed(repo).await?.into_iter().map(|worktree| worktree.path).collect())
}

/// Where git names a worktree made at this directory: the directory resolved through its links, or, where it is gone,
/// the directory above it resolved, with its name.
fn resolved(dir: &Path) -> PathBuf {
    // default: a directory that cannot be resolved as a whole is not there, as one gone is not, and is resolved by the
    // directory above it, below.
    if let Ok(whole) = std::fs::canonicalize(dir) {
        return whole;
    }
    match (dir.parent().map(std::fs::canonicalize), dir.file_name()) {
        (Some(Ok(parent)), Some(name)) => parent.join(name),
        // default: a directory above that cannot be resolved leaves the path as it was given, which git's listing is
        // compared with as it is.
        _ => dir.to_path_buf(),
    }
}

/// Whether the repository names a worktree at this directory whose files are not all written: one a `git worktree add`,
/// or the engine's writing after it, began and did not end, as one the engine stopped, or that it was cut off in,
/// leaves: the directory holds part of the files and an empty index, or is gone, and git refuses to add a worktree there
/// again. Read from git's own records ([`listed`]), which see both. A link at the directory is no worktree of the engine's, as
/// [`take_away`] holds, and is not looked through.
pub(crate) async fn unfinished(repo: &Path, dir: &Path) -> Result<bool, String> {
    if a_link(dir) {
        return Ok(false);
    }
    let wanted = resolved(dir);
    Ok((listed(repo).await?.iter()).any(|worktree| worktree.unfinished() && resolved(&worktree.path) == wanted))
}

/// Takes away the worktree at `dir` whose files are not all written ([`unfinished`]), the directory and the
/// registration; any other, a finished one with changes in it included, is left as it is. One start of git to look, and
/// one to take away. What it takes away held no work: no agent works in a worktree before its files are written.
pub(crate) async fn clear_unfinished(project: &Project, dir: &Path) -> Result<(), String> {
    if unfinished(&project.repo, dir).await? {
        // Git refuses to take away a worktree locked while it is added unless it is told twice, which it is where the
        // directory is gone as well.
        git(
            Git::Change,
            &project.repo,
            &["worktree", "remove", "--force", "--force", &text(dir)],
        )
        .await?;
    }
    Ok(())
}

/// Runs `git worktree add` with these arguments, as every add of the engine's is run.
pub(crate) async fn worktree_add(repo: &Path, args: &[&str]) -> Result<String, String> {
    let mut all = vec!["worktree", "add"];
    all.extend_from_slice(args);
    git(Git::Change, repo, &all).await
}

/// Has git name a worktree as `git worktree add` does with these arguments, with none of its files, locked as one whose
/// files are not all written: what an add does that needs the repository to itself. [`fill`] writes the files.
async fn name_worktree(repo: &Path, args: &[&str]) -> Result<(), String> {
    let mut all = vec!["--no-checkout", "--lock", "--reason", INITIALIZING];
    all.extend_from_slice(args);
    worktree_add(repo, &all).await?;
    Ok(())
}

/// Writes the files of a worktree [`name_worktree`] named, as `git worktree add` writes them, and takes its lock away.
/// It writes only the worktree's own files and index and its own branch, so it needs no hold of the repository. One cut
/// off or failed stays locked, and the next look takes it away ([`clear_unfinished`]).
async fn fill(repo: &Path, dir: &Path) -> Result<(), String> {
    let args = ["reset", "--hard", "--quiet", "--no-recurse-submodules"];
    git(Git::Change, dir, &args).await?;
    git(Git::Change, repo, &["worktree", "unlock", &text(dir)]).await?;
    Ok(())
}

/// Takes away the worktree of the repository that is at this directory, as [`remove`] does, and prunes nothing but
/// the name of one whose directories a command left unwritable, which it takes away itself. A directory that is the
/// scratch of an unchecked local merge ([`local_merge::owned_scratch`]) is taken away as that is, with the checks it
/// makes first. A worktree whose files are not all written ([`unfinished`]) is locked, and is taken away as git asks it
/// of a locked one, by the same listing.
async fn take_away(project: &Project, place_dir: &Path) -> Result<(), String> {
    let repo = &project.repo;
    if local_merge::owned_scratch(project, place_dir) {
        return local_merge::clear_scratch(project, place_dir).await;
    }
    if place_dir.exists() && !a_link(place_dir) {
        let dir = tokio::fs::canonicalize(place_dir)
            .await
            .map_err(|e| format!("{}: {e}", place_dir.display()))?;
        // Asked of git's records rather than read from the words of what git answers.
        let (mut ours, mut cut) = (false, false);
        for named in listed(repo).await? {
            let here = match tokio::fs::canonicalize(&named.path).await {
                Ok(there) => there == dir,
                // A worktree git still names whose directory is gone is not the one that is here.
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => false,
                // Whether it is this one is not known, and taking it away or leaving it would be a guess.
                Err(e) => return Err(format!("{}: {e}", named.path.display())),
            };
            ours |= here;
            cut |= here && named.unfinished();
        }
        if ours {
            let place_dir = text(place_dir);
            let forced: &[&str] = if cut { &["--force", "--force"] } else { &["--force"] };
            let mut args = vec!["worktree", "remove"];
            args.extend_from_slice(forced);
            args.push(&place_dir);
            let removed = git(Git::Change, repo, &args).await;
            if let Err(why) = removed {
                // A command run in the worktree may leave a directory that does not let its owner take a file out of
                // it, which git cannot take away, and git has taken away part of the worktree by then, so that it
                // cannot be asked again. The engine made the worktree and owns it: where that was why git failed, it
                // opens the directories up, takes the rest away itself and has the repository drop its name. Any other
                // failure is said as git says it.
                let opened = dir.clone();
                let opened_up = tokio::task::spawn_blocking(move || open_up(&opened)).await;
                // default: a panic of the opening-up task only lets git's own error be returned.
                if !opened_up.unwrap_or(false) {
                    return Err(why);
                }
                tokio::fs::remove_dir_all(&dir)
                    .await
                    .map_err(|e| format!("{}: {e}", dir.display()))?;
                git(Git::Change, repo, &["worktree", "prune"]).await?;
            }
        }
    }
    Ok(())
}

/// Gives the owner every right over the directory and each directory under it, links not followed, so that what is in
/// them can be taken away; whether any of them lacked one. What cannot be changed is left: the removal that follows
/// says what still stands in its way.
fn open_up(dir: &Path) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        // default: it opens up what it can and "what cannot be changed is left", the removal that follows saying what
        // still stands in the way.
        let Ok(meta) = std::fs::symlink_metadata(dir) else {
            return false;
        };
        if !meta.is_dir() {
            return false;
        }
        let mut permissions = meta.permissions();
        let lacked = permissions.mode() & 0o700 != 0o700;
        if lacked {
            permissions.set_mode(permissions.mode() | 0o700);
            // default: it opens up what it can and "what cannot be changed is left", the removal that follows saying
            // what still stands in the way.
            let _ = std::fs::set_permissions(dir, permissions);
        }
        // default: it opens up what it can and "what cannot be changed is left", the removal that follows saying what
        // still stands in the way.
        let Ok(entries) = std::fs::read_dir(dir) else {
            return lacked;
        };
        let mut opened = lacked;
        for entry in entries.flatten() {
            opened |= open_up(&entry.path());
        }
        opened
    }
    #[cfg(not(unix))]
    {
        // default: where the platform has no mode bits nothing is opened up, and the removal that follows says what
        // stands in the way.
        let _ = dir;
        false
    }
}

/// Where a local check runs, or an unchecked local merge is prepared, beside the work's worktree. One place for each
/// work, so that a checkout a stopped engine left is found and taken away before the next is made.
pub(crate) fn checking(place: &Place) -> PathBuf {
    let mut dir = place.dir.clone().into_os_string();
    dir.push(".check");
    PathBuf::from(dir)
}

/// Where a call of `run_tests` runs on the local host, beside the work's worktree: a checkout of the commit it runs and
/// of nothing else, as [`checking`] is. One place for each call, named by `asking` ([`crate::host::Asking::name`] with its
/// slashes made dashes), since the calls of one work run together and each takes away only its own. A call held and asked
/// again has the same place, so that a checkout a stopped engine left is found and taken away before the next is made;
/// one whose call was never asked again is taken away with the work ([`remove`]).
pub(crate) fn checking_of(place: &Place, asking: &str) -> PathBuf {
    let mut dir = place.dir.clone().into_os_string();
    dir.push(format!("{CALL_CHECKOUTS}{asking}"));
    PathBuf::from(dir)
}

/// What the directory of a call's checkout ([`checking_of`]) follows the work's worktree's with.
const CALL_CHECKOUTS: &str = ".check.";

/// The directories beside the work's worktree that [`checking_of`] names, as they stand.
async fn checkouts_of_calls(place: &Place) -> Result<Vec<PathBuf>, String> {
    let (Some(parent), Some(name)) = (place.dir.parent(), place.dir.file_name()) else {
        return Ok(Vec::new());
    };
    let prefix = format!("{}{CALL_CHECKOUTS}", name.to_string_lossy());
    let mut found = Vec::new();
    let mut entries = match tokio::fs::read_dir(parent).await {
        Ok(entries) => entries,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(found),
        Err(e) => return Err(format!("{}: {e}", parent.display())),
    };
    while let Some(entry) = entries
        .next_entry()
        .await
        .map_err(|e| format!("{}: {e}", parent.display()))?
    {
        if entry.file_name().to_string_lossy().starts_with(&prefix) {
            found.push(entry.path());
        }
    }
    Ok(found)
}

/// Makes the checkout of the commit at `dir` ([`checking`], [`checking_of`]), detached from every branch, and gives its
/// directory. A checkout there already is taken away first. Refused, as every act is, while the repository's
/// configuration names a program git could run ([`configuration`]), since making it runs git's filters.
pub(crate) async fn check_out(project: &Project, place: &Place, dir: PathBuf, commit: &str) -> Result<PathBuf, String> {
    configuration(project, place).await?;
    spare_checkout(project, dir, commit).await
}

/// Makes a detached checkout after the caller has guarded the project's configuration.
async fn spare_checkout(project: &Project, dir: PathBuf, commit: &str) -> Result<PathBuf, String> {
    take_away(project, &dir).await?;
    // A checkout whose add a stopped engine cut is locked, and is refused even with `--force` once its directory is gone.
    clear_unfinished(project, &dir).await?;
    // `--force`: the repository may name a checkout of this place whose directory a stopped engine's run lost.
    worktree_add(&project.repo, &["--detach", "--force", &text(&dir), commit]).await?;
    Ok(dir)
}

/// Takes away the checkout at `dir` that the local check or a call ran on ([`check_out`]); one taken away already is
/// nothing to do.
pub(crate) async fn take_away_check(project: &Project, dir: &Path) -> Result<(), String> {
    take_away(project, dir).await
}

/// The work's worktree, or why there is none: a round of the work is done in it, and `start` makes it.
pub fn worktree(place: &Place) -> Result<PathBuf, String> {
    if place.dir.is_dir() {
        Ok(place.dir.clone())
    } else {
        Err(format!(
            "the work has no worktree at {}: the cell that starts the work makes it",
            place.dir.display()
        ))
    }
}

/// What a work's worktree holds that is not committed, as `git status --porcelain` lists it; nothing where all is. A
/// file git does not track is not a change: it is in no commit, and is left as it is ([`untracked`]).
///
/// A name with characters outside ASCII is listed as written, not as git's escape of its bytes.
pub(crate) async fn uncommitted(dir: &Path) -> Result<String, String> {
    uncommitted_with(dir, &verbatim()).await
}

/// What a round left in the worktree: what [`uncommitted`] lists, and the files git neither tracks nor ignores,
/// whatever the repository's own settings say of showing them.
pub(crate) async fn left_in(dir: &Path) -> Result<String, String> {
    git_with(
        Git::Read,
        dir,
        &verbatim(),
        &["status", "--porcelain", "--untracked-files=normal"],
    )
    .await
}

/// The tree of `head` with the files under `paths` that are not committed as the worktree `dir` holds them; none where
/// none is. The tree is made through an index of its own and each file is written as its bytes are, so that neither the
/// worktree's index nor a configured filter is touched. A few starts of git for each such file, only where a round ends
/// with one; nothing cheaper gives git's content of what is not committed.
pub(crate) async fn snapshot(dir: &Path, head: &str, paths: &[String]) -> Result<Option<String>, String> {
    let mut args = vec![
        "status",
        "--porcelain",
        "-z",
        "--no-renames",
        "--untracked-files=all",
        "--",
    ];
    args.extend(paths.iter().map(String::as_str));
    let listed = bytes_with(dir, &verbatim(), &args).await?;
    let mut changed = Vec::new();
    for entry in listed.split(|byte| *byte == 0).filter(|entry| entry.len() > 3) {
        let path = std::str::from_utf8(&entry[3..])
            .map_err(|_| "a file the worktree changes has a name that is not UTF-8".to_string())?;
        changed.push(path.to_string());
    }
    if changed.is_empty() {
        return Ok(None);
    }
    let scratch = tempfile::tempdir().map_err(|e| format!("no directory for an index: {e}"))?;
    let index = scratch.path().join("index");
    let index = (index.to_str()).ok_or_else(|| format!("{} is not UTF-8", index.display()))?;
    let with = With {
        env: vec![("GIT_INDEX_FILE".to_string(), index.to_string())],
        ..With::default()
    };
    git_with(Git::Change, dir, &with, &["read-tree", head]).await?;
    for path in &changed {
        let file = dir.join(path);
        // Git tracks nothing under a path that is a file or a symlink in the worktree, so such a path is gone.
        let beneath_a_directory = Path::new(path)
            .ancestors()
            .skip(1)
            .filter(|above| !above.as_os_str().is_empty())
            .all(|above| std::fs::symlink_metadata(dir.join(above)).is_ok_and(|m| m.is_dir()));
        let found = match beneath_a_directory {
            true => std::fs::symlink_metadata(&file),
            false => Err(std::io::ErrorKind::NotFound.into()),
        };
        let (mode, content) = match found {
            Ok(found) if found.is_symlink() => {
                let target = std::fs::read_link(&file).map_err(|e| format!("{path}: {e}"))?;
                ("120000", target.into_os_string().into_encoded_bytes())
            }
            Ok(found) if found.is_file() => {
                use std::os::unix::fs::PermissionsExt;
                let mode = match found.permissions().mode() & 0o111 {
                    0 => "100644",
                    _ => "100755",
                };
                (mode, std::fs::read(&file).map_err(|e| format!("{path}: {e}"))?)
            }
            // A directory git lists is a repository inside this one, which is left as the head has it.
            Ok(_) => continue,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                git_with(Git::Change, dir, &with, &["update-index", "--force-remove", "--", path]).await?;
                continue;
            }
            Err(e) => return Err(format!("{path}: {e}")),
        };
        let hash = command(
            Git::Change,
            dir,
            &with,
            &["hash-object", "-w", "--no-filters", "--stdin"],
        );
        let hashed = crate::process::output_given(hash, &content, LIMIT).await?;
        if !hashed.status.success() {
            return Err(format!(
                "git hash-object failed for {path}: {}",
                String::from_utf8_lossy(&hashed.stderr).trim_end()
            ));
        }
        let object = String::from_utf8_lossy(&hashed.stdout);
        let entry = format!("{mode},{},{path}", object.trim());
        git_with(
            Git::Change,
            dir,
            &with,
            &["update-index", "--add", "--replace", "--cacheinfo", &entry],
        )
        .await?;
    }
    git_with(Git::Change, dir, &with, &["write-tree"]).await.map(Some)
}

/// What the worktree holds that is not committed, as [`uncommitted`] lists it, with what is given beside git's
/// arguments, which must keep the names as written.
pub(crate) async fn uncommitted_with(dir: &Path, with: &With) -> Result<String, String> {
    git_with(Git::Read, dir, with, &["status", "--porcelain", "--untracked-files=no"]).await
}

/// What the owner's checkout holds that is not committed and that an update of its files could lose or take for its own:
/// as [`uncommitted_with`] lists it, with a submodule's own state left out. A submodule's checked-out commit, and what
/// is changed or new inside it, is the submodule's: neither a merge nor Git's own checkout writes a submodule's files,
/// so the update leaves them as they are. What the checkout's index records for a submodule differently from `HEAD` is
/// the owner's staged change, and is listed. One start of git where nothing is listed; a second only where something is,
/// to tell the files from the submodules.
pub(crate) async fn checkout_changes_with(dir: &Path, with: &With) -> Result<String, String> {
    let listed = uncommitted_with(dir, with).await?;
    if listed.is_empty() {
        return Ok(listed);
    }
    let files = git_with(
        Git::Read,
        dir,
        with,
        &[
            "status",
            "--porcelain",
            "--untracked-files=no",
            "--ignore-submodules=all",
        ],
    )
    .await?;
    if !files.is_empty() {
        return Ok(listed);
    }
    // Only submodules differ from what the index records. A line whose first letter is not blank is a change the index
    // holds against `HEAD`: staged by the owner.
    let staged: Vec<&str> = listed.lines().filter(|line| !line.starts_with(' ')).collect();
    Ok(staged.join("\n"))
}

/// The files and directories of the worktree that git does not track and does not ignore, one to a line, a directory
/// that holds only such files as its own name with its trailing slash; nothing where there are none. A name with
/// characters outside ASCII is listed as written, not as git's escape of its bytes.
pub(crate) async fn untracked(dir: &Path) -> Result<String, String> {
    git_with(
        Git::Read,
        dir,
        &verbatim(),
        &["ls-files", "--others", "--exclude-standard", "--directory"],
    )
    .await
}

/// The setting that has git list a name as it is written, in the lists an agent reads.
fn verbatim() -> With {
    With {
        settings: vec!["core.quotepath=off".to_string()],
        ..With::default()
    }
}

/// The reference of the project's repository under which the engine keeps the commit the check of the work made to be
/// landed, `refs/wf-agents/checked/<branch>`, so that git does not prune it while it waits for the merge: nothing else
/// in the repository holds it until it is on main. [`remove`] takes it away with the work's worktree.
pub(crate) fn checked_reference(place: &Place) -> String {
    format!("refs/wf-agents/checked/{}", place.branch)
}

/// Makes the commit a merge of the work lands, with the tree `tree` (the work's head at `head` merged with main's
/// head at `main`, [`merge_of`]), main's head as its first parent and, where `landing` says so, the work's head as its second, in
/// the words `landing` gives, by the installation's identity as author and committer, both dated `at`. Made of the
/// same, it is the same commit: a round of the check tried again makes the commit the round before it made, and finds
/// the runs that round asked for on it. Keeps it under [`checked_reference`], and gives it.
pub(crate) async fn land(
    project: &Project,
    place: &Place,
    (main, head, tree): (&str, &str, &str),
    landing: &crate::host::Landing,
    at: work::Time,
) -> Result<String, String> {
    let commit = commit_tree(project, (main, head, tree), landing, at).await?;
    keep_landing_commit(project, place, &commit).await?;
    Ok(commit)
}

pub(crate) async fn keep_landing_commit(project: &Project, place: &Place, commit: &str) -> Result<(), String> {
    let reference = checked_reference(place);
    git(Git::Change, &project.repo, &["update-ref", &reference, commit]).await?;
    Ok(())
}

/// Makes a commit of the tree as [`land`] does, kept under no reference: git keeps what nothing holds long enough
/// for it to be pushed.
pub(crate) async fn commit_tree(
    project: &Project,
    (main, head, tree): (&str, &str, &str),
    landing: &crate::host::Landing,
    at: work::Time,
) -> Result<String, String> {
    let mut with = With::by(&project.identity.get());
    // Git reads `@<seconds> <zone>` as a time given in seconds since 1970.
    let date = format!("@{} +0000", at.0 / 1000);
    with.env.push(("GIT_AUTHOR_DATE".to_string(), date.clone()));
    with.env.push(("GIT_COMMITTER_DATE".to_string(), date));
    let mut args = vec!["commit-tree", tree, "-p", main];
    if landing.merges {
        args.extend(["-p", head]);
    }
    args.extend(["-m", landing.message.as_str()]);
    git_with(Git::Change, &project.repo, &with, &args).await
}

/// The head of the branch checked out in the worktree and its first parent, where the head is the engine's merge of
/// main's head at `main` made with this message, whole and not its first line alone; none where it is not. Every
/// commit of a work is by the installation's identity, so who made it tells nothing: the message names the run that
/// made it. It says only that a run made the merge before the engine stopped, which what the round is told of it rests
/// on: whether a merge brings only main's code is known by its content alone (`crate::head`).
pub(crate) async fn merged_as(dir: &Path, main: &str, message: &str) -> Result<Option<(String, String)>, String> {
    Ok(head_merged_as(dir, main, message).await?.1)
}

/// The head of the branch checked out in the worktree, and what [`merged_as`] says of it, read in one start of git.
async fn head_merged_as(dir: &Path, main: &str, message: &str) -> Result<(String, Option<(String, String)>), String> {
    let head = git(Git::Read, dir, &["log", "-1", "--format=%H%x00%P%x00%B", "HEAD"]).await?;
    let fields: Vec<&str> = head.splitn(3, '\0').collect();
    let [commit, parents, body] = fields.as_slice() else {
        return Err(format!("git log said {head:?} of HEAD, which is not its three fields"));
    };
    let parents: Vec<&str> = parents.split(' ').collect();
    let ours = match parents.as_slice() {
        [first, merged] if *merged == main && body.trim_end() == message.trim_end() => {
            Some((commit.to_string(), first.to_string()))
        }
        _ => None,
    };
    Ok((commit.to_string(), ours))
}

/// The option, given before git's command, that has git read the files' attributes from the tree of `main`, a commit of
/// main, and not from the working tree of the directory it runs in. The attributes name the driver each file is merged
/// with, such as `union`. Checks and merges that take main into a work use these attributes even when the owner's
/// checkout or the worktree is at another commit. An unchecked local merge is given the owner's checkout's attributes, local files
/// included, as a tree of its own repository.
pub(crate) fn attributes_of(main: &str) -> String {
    format!("--attr-source={main}")
}

/// What a merge that failed said, with what taking it back said where taking it back failed too: the worktree then stands
/// in the merge, which the failure says.
fn with_abort(why: String, abort: Result<String, String>) -> String {
    match abort {
        Ok(_) => why,
        Err(abort) => format!("{why}\nThe merge could not be taken back, and is still under way: {abort}"),
    }
}

/// Merges main's head at `main` into the branch checked out in the worktree, which merges it without a conflict, as a
/// commit of the engine's made with these words, by the `identity`, and with main's attributes ([`attributes_of`]), and
/// gives the branch's head after it; a merge that fails is taken back. A file git does not track that stands where the
/// merge writes a file is set aside first (`aside`), and put back where the merge fails; [`set_aside_for`] says which.
pub(crate) async fn merge_as(dir: &Path, main: &str, message: &str, identity: &Identity) -> Result<String, String> {
    let with = With::by(identity);
    let attributes = attributes_of(main);
    let args = [
        attributes.as_str(),
        "merge",
        "--no-ff",
        "--no-edit",
        "-m",
        message,
        main,
    ];
    // What stands in the way of the merge and is no commit's is set aside first; where the merge then fails, it is put
    // back, so that the worktree is as it was.
    let merged = match aside::set_aside(dir, main).await {
        Ok(()) => git_with(Git::Change, dir, &with, &args).await,
        Err(why) => Err(why),
    };
    if let Err(mut why) = merged {
        // Where the merge is under way and cannot be taken back, the worktree stands in it, which is said.
        match said(Git::Read, dir, &["rev-parse", "--quiet", "--verify", "MERGE_HEAD"]).await {
            Ok(merging) if merging.ok => {
                why = with_abort(why, git(Git::Change, dir, &["merge", "--abort"]).await);
            }
            Ok(_) => {}
            Err(look) => why = format!("{why}\nWhether the merge is still under way could not be read: {look}"),
        }
        let had = set_aside_for(dir, main);
        let left = aside::put_back(dir, main);
        return Err(match (had, left) {
            (Ok(had), Ok(left)) => failed_with(why, had.len(), &left),
            (had, left) => {
                let unreadable: Vec<String> = [had.err(), left.err()].into_iter().flatten().collect();
                format!(
                    "{why}\nWhat the engine set aside for the merge could not be read, so whether it is back where it was is not known: {}",
                    unreadable.join("; ")
                )
            }
        });
    }
    git(Git::Read, dir, &["rev-parse", "HEAD"]).await
}

/// Why a merge failed, and, where the engine had set files aside for it, how many, and where those that could not be
/// put back stand.
fn failed_with(why: String, set_aside: usize, left: &[String]) -> String {
    if set_aside == 0 {
        return why;
    }
    let back = set_aside - left.len().min(set_aside);
    let mut said = format!(
        "{why}\nThe engine had set {set_aside} file(s) aside for the merge and put {back} back where they were."
    );
    if !left.is_empty() {
        said.push_str(&format!(" These stand where they are: {}", left.join(", ")));
    }
    said
}

/// Whether a merge is under way in the worktree, begun and not committed: by an agent, or by the engine before it
/// stopped. Only whoever began it can tell what it holds, so the engine never takes one back.
pub(crate) async fn merging(dir: &Path) -> Result<bool, String> {
    let merge_head = said(Git::Read, dir, &["rev-parse", "--quiet", "--verify", "MERGE_HEAD"]).await?;
    Ok(merge_head.ok)
}

/// A worktree that is not on the work's branch: where it is and where it should be. What is said of it is the caller's.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct OffBranch {
    /// The worktree's directory.
    pub(crate) dir: String,
    /// The reference the worktree is on, or `no branch` where it is on none.
    pub(crate) at: String,
    /// The work's branch, as a reference.
    pub(crate) branch: String,
}

impl OffBranch {
    /// The places `{dir}`, `{at}` and `{branch}` of the words that say it.
    pub(crate) fn slots(&self) -> [(&'static str, &str); 3] {
        [("dir", &self.dir), ("at", &self.at), ("branch", &self.branch)]
    }
}

/// Whether the worktree is on the work's branch, as what the engine commits there must go on the branch: none where it
/// is, else where it is. An `Err` is a read of git that failed.
pub(crate) async fn on_branch(place: &Place) -> Result<Option<OffBranch>, String> {
    let on = said(Git::Read, &place.dir, &["symbolic-ref", "--quiet", "HEAD"]).await?;
    if on.ok && on.out == place.reference() {
        return Ok(None);
    }
    Ok(Some(OffBranch {
        dir: place.dir.display().to_string(),
        at: if on.ok { on.out } else { "no branch".to_string() },
        branch: place.reference(),
    }))
}

/// A conflict between a commit and main's head.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Conflict {
    pub(crate) tree: String,
    /// The files in conflict, one on each line.
    pub(crate) files: String,
    /// What each side and their base hold of each such file, a line each as `git ls-files -u` writes it.
    pub(crate) sides: String,
    /// What git says of each conflict's kind, a line each.
    pub(crate) kinds: String,
}

/// What merging a commit into main's head comes to, worked out without changing anything.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Merged {
    /// It merges with no conflict: the id of the tree the merge makes, written into the repository's objects.
    Clean(String),
    Conflict(Conflict),
}

/// How the commit merges with main's head at `main`, worked out with main's attributes ([`attributes_of`]) without
/// changing anything: the tree of a clean merge, or the conflict. The commit is the first side of the merge and main the
/// second, as where a work's branch takes main in ([`merge_as`]): of a file merged by `union`, the work's lines, which
/// land later, stand above those main holds. A name with characters outside ASCII is listed as
/// written, not as git's escape of its bytes.
pub(crate) async fn merge_of(project: &Project, main: &str, commit: &str) -> Result<Merged, String> {
    let attributes = attributes_of(main);
    let with = With::default();
    merge_tree(Git::Read, &project.repo, &with, &attributes, (commit, main)).await
}

/// What `git merge <commit>` makes on `onto`, worked out as [`merge_of`] does but with `onto` as the first side, which
/// is the order of a merge made by hand in a worktree. Only so can such a merge be compared with it.
pub(crate) async fn merge_onto(dir: &Path, onto: &str, commit: &str) -> Result<Merged, String> {
    merge_tree(Git::Read, dir, &With::default(), &attributes_of(onto), (onto, commit)).await
}

/// The tree of a commit's own change made on `onto`; none where it does not apply there.
pub(crate) async fn applied(dir: &Path, commit: &str, onto: &str) -> Result<Option<String>, String> {
    let (attributes, base) = (attributes_of(onto), format!("--merge-base={commit}^"));
    let args = [
        attributes.as_str(),
        "merge-tree",
        "--write-tree",
        "--no-messages",
        &base,
        onto,
        commit,
    ];
    let merged = said(Git::Read, dir, &args).await?;
    match merged.code {
        Some(0) => Ok(Some(merged.out.trim().to_string())),
        Some(1) => Ok(None),
        _ => Err(format!("git merge-tree failed: {}", merged.err)),
    }
}

/// The tree with these entries in place of its own, each a line `<mode> <object>\t<path>`, where the mode 0 takes the
/// file out. An index of its own holds it meanwhile, so no worktree and no index of one is touched.
pub(crate) async fn tree_with(dir: &Path, tree: &str, entries: &str) -> Result<String, String> {
    let scratch = tempfile::tempdir().map_err(|e| format!("no directory for an index: {e}"))?;
    let index = scratch.path().join("index");
    let index = (index.to_str()).ok_or_else(|| format!("{} is not UTF-8", index.display()))?;
    let with = With {
        env: vec![("GIT_INDEX_FILE".to_string(), index.to_string())],
        ..With::default()
    };
    git_with(Git::Change, dir, &with, &["read-tree", tree]).await?;
    let put = command(Git::Change, dir, &with, &["update-index", "--index-info"]);
    let put = crate::process::output_given(put, entries.as_bytes(), LIMIT).await?;
    if !put.status.success() {
        return Err(format!(
            "git update-index failed: {}",
            String::from_utf8_lossy(&put.stderr).trim_end()
        ));
    }
    git_with(Git::Change, dir, &with, &["write-tree"]).await
}

/// The files of `to` that differ from `from`, each a line as [`tree_with`] takes them.
pub(crate) async fn entries_between(dir: &Path, from: &str, to: &str) -> Result<String, String> {
    let args = [
        "diff-tree",
        "-r",
        "--raw",
        "--no-renames",
        "--no-abbrev",
        "--ignore-submodules=none",
        from,
        to,
    ];
    let raw = git_with(Git::Read, dir, &verbatim(), &args).await?;
    raw.lines()
        .map(|line| {
            let (fields, path) = line.split_once('\t')?;
            let fields: Vec<_> = fields.split(' ').collect();
            let [_, mode, _, object, _] = fields[..] else {
                return None;
            };
            Some(format!("{mode} {object}\t{path}\n"))
        })
        .collect::<Option<String>>()
        .ok_or_else(|| format!("git diff-tree said {raw:?}"))
}

/// How `git merge-tree` merges `theirs` into `ours` in the directory, reading attributes as `attributes` says
/// ([`attributes_of`]): the tree of a clean merge, or the conflict.
async fn merge_tree(
    purpose: Git,
    dir: &Path,
    with: &With,
    attributes: &str,
    (ours, theirs): (&str, &str),
) -> Result<Merged, String> {
    let mut with = with.clone();
    with.settings.extend(verbatim().settings);
    let args = [attributes, "merge-tree", "--write-tree", ours, theirs];
    let merged = said_with(purpose, dir, &with, &args).await?;
    match merged.code {
        Some(0) => match merged.out.lines().next() {
            Some(tree) => Ok(Merged::Clean(tree.to_string())),
            None => Err("git merge-tree said no tree for a merge with no conflict".to_string()),
        },
        // The tree it wrote, the sides of each file in conflict, then a blank line before what it says of each.
        Some(1) => {
            let mut lines = merged.out.lines();
            let tree = lines.next().ok_or("No conflict tree")?.to_owned();
            let sides: Vec<&str> = lines.by_ref().take_while(|line| !line.is_empty()).collect();
            let mut files: Vec<&str> = (sides.iter())
                .filter_map(|line| line.split_once('\t').map(|(_, path)| path))
                .collect();
            files.dedup();
            let kinds: Vec<&str> = lines.filter(|line| line.starts_with("CONFLICT")).collect();
            Ok(Merged::Conflict(Conflict {
                tree,
                files: files.join("\n"),
                sides: sides.join("\n"),
                kinds: kinds.join("\n"),
            }))
        }
        _ => Err(format!("git merge-tree failed: {}", merged.err)),
    }
}

/// The conflict between the commit and main's head at `main` ([`merge_of`]); none where the commit merges into main
/// cleanly.
pub(crate) async fn conflicts(project: &Project, main: &str, commit: &str) -> Result<Option<Conflict>, String> {
    Ok(match merge_of(project, main, commit).await? {
        Merged::Clean(_) => None,
        Merged::Conflict(conflict) => Some(conflict),
    })
}

/// The messages of the commits the head holds that `base` does not, oldest first, those that merge excluded: what a
/// work's own commits say, which the squash that merges the work reads the co-authors from, as the agents wrote them
/// there.
pub(crate) async fn work_messages(repo: &Path, base: &str, head: &str) -> Result<Vec<String>, String> {
    let range = format!("{base}..{head}");
    let log = git(
        Git::Read,
        repo,
        &["log", "--reverse", "--no-merges", "--format=%B%x00", &range],
    )
    .await?;
    Ok(log
        .split('\0')
        .map(|message| message.trim().to_string())
        .filter(|message| !message.is_empty())
        .collect())
}

/// Where the commit the check made to be landed, `checked`, stands against main's head `now`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Standing {
    /// Main's line of first parents holds it: it landed.
    Landed,
    /// Its first parent is main's head: it lands as it is.
    Next,
    /// Neither: main moved since the check made it, or it is no commit made to be landed, as the branch's head with
    /// main merged in that a check of an earlier engine wrote. Landed, it would put on main what nothing checked as the
    /// commit that lands.
    Apart,
}

/// Where `checked` stands against main's head `now` ([`Standing`]), read in the repository. A commit main holds only
/// as a later parent of one of its own, as a merge of an earlier engine held the commit it checked, did not land.
pub(crate) async fn standing(repo: &Path, now: &str, checked: &str) -> Result<Standing, String> {
    standing_on(repo, now, checked, 0).await
}

/// Whether the history of `now` holds the commit.
pub(crate) async fn is_ancestor(repo: &Path, commit: &str, now: &str) -> Result<bool, String> {
    let ancestry = said(Git::Read, repo, &["merge-base", "--is-ancestor", commit, now]).await?;
    match ancestry.code {
        Some(0) => Ok(true),
        Some(1) => Ok(false),
        code => Err(format!(
            "Cannot read ancestry of {commit} and {now} ({code:?}): {}",
            ancestry.err
        )),
    }
}

/// Where `checked` stands against main's head `now` ([`Standing`]), it being made on `beneath` commits of the works
/// before it in its lot, each on the one before, the first on main: it lands as it is, with them, where main's head is
/// the first parent of the first of them; it landed where main's line of first parents holds it, as [`standing`] reads.
pub(crate) async fn standing_on(repo: &Path, now: &str, checked: &str, beneath: usize) -> Result<Standing, String> {
    let base = git(
        Git::Read,
        repo,
        &["rev-parse", "--verify", &format!("{checked}~{}", beneath + 1)],
    )
    .await?;
    if base == now {
        return Ok(Standing::Next);
    }
    let parent = git(Git::Read, repo, &["rev-parse", "--verify", &format!("{checked}^1")]).await?;
    if !is_ancestor(repo, checked, now).await? {
        return Ok(Standing::Apart);
    }
    // The line of first parents from main's head down to the commit's own first parent, which main's history holds.
    let range = format!("{parent}..{now}");
    let line = git(Git::Read, repo, &["rev-list", "--first-parent", &range]).await?;
    Ok(match line.lines().any(|commit| commit == checked) {
        true => Standing::Landed,
        false => Standing::Apart,
    })
}

/// Merges the work into the main branch in the repository's own checkout, which must be on the main branch, hold no
/// uncommitted change and no merge under way, and gives the head of the main branch after it. Where `checked` names
/// the commit the check made to be landed and passed, that very commit is landed, main moving on to it, only where its
/// first parent is main's head ([`Standing`]); one main holds already is found landed, as a merge made before the engine
/// stopped. With none, the flow has no check, and the branch is merged by a commit named `name` in the words of the
/// project's `commits` and ending with the lines that name the item and the work, by the installation's identity: the
/// merge commit, or, where the branch holds nothing the main branch does not, the head as it was. A commit not on main
/// by anyone else is refused either way. A merge is refused while the repository's own configuration names a program
/// git could run ([`configuration`]), as every act is. An unchecked merge is prepared away from the owner's checkout.
pub async fn merge(
    project: &Project,
    place: &Place,
    name: &str,
    whose: Whose,
    checked: Option<&str>,
) -> Result<String, NotMerged> {
    let repo = &project.repo;
    if let Some(checked) = checked {
        let now = main_checkout(project, place).await?;
        return match standing(repo, &now, checked).await? {
            Standing::Landed => Ok(checked.to_string()),
            Standing::Apart => Err(NotMerged::Moved {
                main: now,
                checked: checked.to_string(),
            }),
            Standing::Next => {
                refuses_not_by(repo, "HEAD", checked, &project.identity.get()).await?;
                advance_main(project, repo, &now, checked).await?;
                Ok(checked.to_string())
            }
        };
    }
    local_merge::merge_branch(project, place, name, whose).await
}

/// Refuses a commit between `base` and `tip` that is by another than the installation's identity: no such commit goes
/// into main (decision every-commit-is-by-the-installations-identity).
pub(crate) async fn refuses_not_by(repo: &Path, base: &str, tip: &str, identity: &Identity) -> Result<(), NotMerged> {
    let found = not_by(repo, base, tip, identity).await?;
    match refused_not_by(&format!("the commit {tip}"), &found, identity) {
        Some(why) => Err(NotMerged::refused(why)),
        None => Ok(()),
    }
}

/// The head of main in the repository's own checkout, which a merge moves on: refused where the checkout is not fit
/// ([`fit_checkout`]), and while the repository's own configuration names a program git could run
/// ([`configuration`]).
pub(crate) async fn main_checkout(project: &Project, place: &Place) -> Result<String, NotMerged> {
    guarded_main_checkout(project, place, None).await
}

async fn guarded_main_checkout(
    project: &Project,
    place: &Place,
    merge: Option<&mut local_merge::Inputs>,
) -> Result<String, NotMerged> {
    let repo = &project.repo;
    // The configuration is refused first: the look at what the owner's checkout holds uncommitted runs the filters it
    // names on a file whose time changed.
    refused(project, &configuration_dirs(project, place), merge).await?;
    fit_checkout(project, repo, &project.main).await?;
    Ok(git(Git::Read, repo, &["rev-parse", "HEAD"]).await?)
}

/// Refuses a checkout in `dir` that is off the branch, holds an uncommitted tracked change, or has a merge under way.
/// The caller checks the repository's configuration first, since looking for uncommitted changes can run the filters
/// it names. This is the rule for landing checked work and following fetched main ([`follow_main`]) in the owner's
/// checkout, and for taking the commit of a work's lock files into its worktree ([`advance_work`]). Git checks for
/// untracked files it would overwrite during the update itself ([`advance_main`]).
async fn fit_checkout(project: &Project, dir: &Path, branch: &str) -> Result<(), Failed> {
    fit_checkout_with(project, dir, branch, &verbatim()).await
}

/// Refuses a checkout as [`fit_checkout`] does, with what is given beside git's arguments: a look that must leave the
/// index as it is gives `GIT_OPTIONAL_LOCKS=0`, which has the status take no lock to refresh it. The settings must keep
/// the names as written ([`verbatim`]).
async fn fit_checkout_with(project: &Project, dir: &Path, branch: &str, with: &With) -> Result<(), Failed> {
    let on = git(Git::Read, dir, &["symbolic-ref", "--quiet", "--short", "HEAD"]).await?;
    if on != branch {
        let kind = if branch == project.main { "the main branch " } else { "" };
        return Err(Failed::refused(format!(
            "the repository's checkout {} is on {on}, not on {kind}{branch}",
            dir.display(),
        )));
    }
    let changes = checkout_changes_with(dir, with).await?;
    if !changes.is_empty() {
        return Err(Failed::refused(format!(
            "the repository's checkout {} has changes that are not committed:\n{changes}",
            dir.display()
        )));
    }
    if said(Git::Read, dir, &["rev-parse", "--quiet", "--verify", "MERGE_HEAD"])
        .await?
        .ok
    {
        return Err(Failed::refused(format!(
            "a merge is under way in the repository's checkout {}",
            dir.display()
        )));
    }
    Ok(())
}

/// Why a branch, main or a work's, was not moved forward, where the move stopped.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Unmoved {
    /// Nothing of the checkout was changed: the checkout, the branch and the files are as they were, for these words.
    Refused(String),
    /// The update stopped where it cannot tell what it did, and what it holds is left for whoever owns the checkout:
    /// the owner for main's, the work's agent for a work's. These words say what was done, and what to look at.
    Uncertain(String),
}

impl From<Unmoved> for NotMerged {
    fn from(unmoved: Unmoved) -> Self {
        match unmoved {
            Unmoved::Refused(why) | Unmoved::Uncertain(why) => NotMerged::refused(why),
        }
    }
}

/// Moves the main branch, checked out in `dir` at `from`, forward to `to`, a commit that holds it: the commit itself
/// becomes main's head, with no merge made, and the files of the checkout go with it ([`local_merge::advance`]). A file
/// the checkout ignores is never overwritten; and the branch moved is the one the checkout is on at the write, only
/// where it is main at `from`. Where it cannot be moved, why, with the checkout, main and the files as they were, or,
/// where the engine cannot tell what an interrupted update did, what it left.
pub(crate) async fn advance_main(project: &Project, dir: &Path, from: &str, to: &str) -> Result<(), Unmoved> {
    advance_on(project, dir, &local_merge::Moving::main(project), from, to, &mut None).await
}

/// Moves the work's branch, checked out in the work's worktree at `from`, forward to `to`, a commit that holds it, as
/// [`advance_main`] moves main: the commit itself becomes the branch's head, the files of the worktree go with it, a
/// file the worktree ignores is never overwritten, and no merge is made, whatever the repository's settings say of
/// one. The update is prepared in the work's own place ([`checking`]), which the work's end takes away, so that the
/// updates of different works wait for none of them and one that stopped holds only its work.
pub(crate) async fn advance_work(project: &Project, place: &Place, from: &str, to: &str) -> Result<(), Unmoved> {
    let scratch = checking(place);
    let moving = local_merge::Moving::work(&place.branch, &scratch);
    advance_on(project, &place.dir, &moving, from, to, &mut None).await
}

/// Moves the branch `moving` names, as [`advance_main`] and [`advance_work`] say, and gives how it stopped where it did
/// not.
async fn advance_on(
    project: &Project,
    dir: &Path,
    moving: &local_merge::Moving<'_>,
    from: &str,
    to: &str,
    prepared_in: &mut Option<PathBuf>,
) -> Result<(), Unmoved> {
    match local_merge::advance(project, dir, moving, from, to, prepared_in).await {
        Ok(()) => Ok(()),
        Err(local_merge::Stopped::Refused(NotMerged::Failed(failed))) => Err(Unmoved::Refused(failed.why)),
        Err(local_merge::Stopped::Refused(NotMerged::Moved { main, checked })) => Err(Unmoved::Refused(format!(
            "{} is at {main}, which {checked} was not made on",
            moving.branch()
        ))),
        Err(local_merge::Stopped::Uncertain(why)) => Err(Unmoved::Uncertain(why)),
    }
}

/// What came of following the main the host fetched with the local main branch ([`follow_main`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Followed {
    /// The repository has no local main branch, and none was made.
    Absent,
    /// The local main branch held the fetched head already.
    Same,
    /// The local main branch was moved forward to the fetched head, and its checkout with it where one holds it.
    Moved,
    /// The local main branch was left as it is: where, how far behind the fetched head and why.
    Left(store::BehindCheckout),
    /// An update of the checkout that holds the local main branch stopped where the engine cannot tell what it did, at
    /// this look or an earlier one: what it holds, the reservation of the checkout's index among it, is left for the
    /// owner.
    Unfinished(store::UnfinishedUpdate),
}

/// Moves the local main branch forward to `fetched`, the main the host just fetched, so that what is read from the
/// name `main` in a work's worktree, which shares the repository's branches, is the main the engine reads. Only forward:
/// a local main that holds a commit `fetched` does not, or a checkout that is not fit ([`fit_checkout`], with the
/// repository's configuration refused first), is left as it is, with the reason. A local main that no directory holds
/// is moved by its reference, compared with what it was; one a directory holds is moved by the update that holds the
/// directory's index and branch, in that directory, so that its files move with it ([`advance_main`]). No local main
/// is made where there is none.
pub(crate) async fn follow_main(project: &Project, fetched: &str) -> Result<Followed, String> {
    let repo = &project.repo;
    let reference = format!("refs/heads/{}", project.main);
    let listed = git(
        Git::Read,
        repo,
        &["for-each-ref", "--format=%(objectname) %(worktreepath)", &reference],
    )
    .await?;
    if listed.is_empty() {
        return Ok(Followed::Absent);
    }
    // The path of the directory that holds the branch is none where no directory does, and may hold a space.
    // default: a line with no space after the id names a branch no directory holds, which is what an empty path says.
    let (local, held) = listed.split_once(' ').unwrap_or((listed.as_str(), ""));
    if local == fetched {
        return Ok(Followed::Same);
    }
    // Every failure from here on leaves the local main where it was: it is said as one result, with how far behind.
    let left = |why: String| async move {
        let range = format!("{local}..{fetched}");
        let behind = match git(Git::Read, repo, &["rev-list", "--first-parent", "--count", &range]).await {
            // default: a count that is no number is said as unknown, and never as none.
            Ok(count) => count.trim().parse().ok(),
            Err(failed) => {
                engine_log::say!(
                    "how far the local {} is behind {fetched} could not be counted: {failed}",
                    project.main
                );
                None
            }
        };
        let checkout = match held.is_empty() {
            true => repo.display().to_string(),
            false => held.to_string(),
        };
        Ok(Followed::Left(store::BehindCheckout {
            checkout,
            main: project.main.clone(),
            head: local.to_string(),
            behind,
            why,
        }))
    };
    let ancestor = match said(Git::Read, repo, &["merge-base", "--is-ancestor", local, fetched]).await {
        Ok(said) => said,
        Err(why) => return left(why).await,
    };
    match ancestor.code {
        Some(0) => {}
        Some(1) => {
            return left(format!(
                "the local {} at {local} is not behind {fetched}: it holds a commit the fetched main does not",
                project.main
            ))
            .await;
        }
        _ => {
            return left(format!(
                "git merge-base --is-ancestor failed in {}: {}",
                repo.display(),
                ancestor.err
            ))
            .await;
        }
    }
    if held.is_empty() {
        return match git(Git::Change, repo, &["update-ref", &reference, fetched, local]).await {
            Ok(_) => Ok(Followed::Moved),
            Err(why) => left(why).await,
        };
    }
    let checkout = PathBuf::from(held);
    let mut prepared_in = None;
    let moving = local_merge::Moving::main(project);
    let (why, uncertain) = match advance_on(project, &checkout, &moving, local, fetched, &mut prepared_in).await {
        Ok(()) => return Ok(Followed::Moved),
        Err(Unmoved::Refused(why)) => (why, false),
        Err(Unmoved::Uncertain(why)) => (why, true),
    };
    // A refusal that leaves the record of an update is one for the update an earlier look left unfinished.
    let commit = match prepared_in.as_deref().and_then(local_merge::left_record) {
        Some(commit) => commit,
        None if uncertain => Some(fetched.to_string()),
        None => return left(why).await,
    };
    Ok(Followed::Unfinished(store::UnfinishedUpdate {
        checkout: held.to_string(),
        commit,
        why,
    }))
}

/// Refuses, saying each key, a repository whose own configuration could make git run a program during the engine's
/// commands: the keys of [`runs_code`] in its local and worktree scopes, and in what a local `include.path` or
/// `includeIf` brings in, read in the owner's checkout and in the work's worktree where it is made. A key that matches
/// one of the project's `allowed_config` (a whole key, or a beginning followed by `*`) is let be, for a repository that
/// needs Git LFS, git-crypt or git-annex. This narrows the gap and does not close it: an agent that may run `git` can
/// write the repository's configuration at any moment, between this check and the command it guards. Closing it needs
/// the agents confined to their worktree by the system, which is not built.
pub async fn configuration(project: &Project, place: &Place) -> Result<(), String> {
    refused(project, &configuration_dirs(project, place), None).await
}

fn configuration_dirs(project: &Project, place: &Place) -> Vec<PathBuf> {
    let mut dirs = vec![project.repo.clone()];
    if place.dir.is_dir() {
        dirs.push(place.dir.clone());
    }
    dirs
}

/// Refuses, as [`configuration`] does, a repository whose own configuration could make git run a program, read in the
/// owner's checkout alone: for what the engine does there for no work, such as the watch of main.
pub async fn repository_configuration(project: &Project) -> Result<(), String> {
    refused(project, std::slice::from_ref(&project.repo), None).await
}

/// Refuses a submodule's own configuration before running commands in its checkout.
pub(crate) async fn checkout_configuration(project: &Project, dir: &Path) -> Result<(), String> {
    refused(project, &[dir.to_path_buf()], None).await
}

/// Refuses what the configuration read in these directories names that git could run.
async fn refused(
    project: &Project,
    dirs: &[PathBuf],
    mut merge: Option<&mut local_merge::Inputs>,
) -> Result<(), String> {
    let mut found = std::collections::BTreeSet::new();
    for (index, dir) in dirs.iter().enumerate() {
        let listed = bytes(dir, &["config", "--null", "--list", "--show-scope", "--includes"]).await?;
        let entries = config_entries(&listed).map_err(|why| format!("git config in {}: {why}", dir.display()))?;
        for (scope, key, value) in entries {
            if index == 0
                && let Some(merge) = merge.as_deref_mut()
            {
                merge.read(&key, value);
            }
            if scope != "local" && scope != "worktree" {
                continue;
            }
            let key = key.to_ascii_lowercase();
            if runs_code(&key) && !allowed(&project.allowed.get(), &key) {
                found.insert(format!("{key} ({scope})"));
            }
        }
    }
    if found.is_empty() {
        return Ok(());
    }
    let found: Vec<String> = found.into_iter().collect();
    Err(format!(
        "the repository's own configuration in {} names what git could run in the engine's commands: {}. Take each \
         out, or, where the repository needs it, allow it in [project] allowed_config",
        project.repo.display(),
        found.join(", ")
    ))
}

type ConfigEntry<'a> = (&'a str, std::borrow::Cow<'a, str>, Option<&'a [u8]>);

/// Each entry in Git's scoped NUL-delimited listing is a scope and a key with an optional newline before its value.
/// A newline in the value is data, and a key with no newline differs from a key followed by a newline and no bytes.
fn config_entries(listed: &[u8]) -> Result<Vec<ConfigEntry<'_>>, &'static str> {
    let mut entries = Vec::new();
    let mut fields = listed.split_inclusive(|byte| *byte == 0);
    while let Some(scope) = fields.next() {
        let scope = scope
            .strip_suffix(b"\0")
            .filter(|scope| !scope.is_empty())
            .ok_or("missing configuration scope")?;
        let scope = std::str::from_utf8(scope).map_err(|_| "configuration scope is not UTF-8")?;
        let entry = fields
            .next()
            .and_then(|entry| entry.strip_suffix(b"\0"))
            .ok_or("incomplete scoped configuration entry")?;
        let mut parts = entry.splitn(2, |byte| *byte == b'\n');
        let key = parts
            .next()
            .filter(|key| !key.is_empty())
            .ok_or("missing configuration key")?;
        entries.push((scope, String::from_utf8_lossy(key), parts.next()));
    }
    Ok(entries)
}

/// Whether a key, in lower case, of a repository's configuration names a program git may run, or brings in another
/// file of configuration.
fn runs_code(key: &str) -> bool {
    const KEYS: [&str; 13] = [
        "core.fsmonitor",
        "core.hookspath",
        "diff.external",
        "gpg.program",
        "include.path",
        "extensions.worktreeconfig",
        "core.sshcommand",
        "core.gitproxy",
        "credential.helper",
        "core.editor",
        "sequence.editor",
        "core.pager",
        "core.askpass",
    ];
    let within = |section: &str, name: &str| key.starts_with(section) && key.ends_with(name);
    KEYS.contains(&key)
        || key.starts_with("filter.")
        || key.starts_with("includeif.")
        || within("merge.", ".driver")
        || within("diff.", ".textconv")
        || within("diff.", ".command")
        || within("gpg.", ".program")
        || within("credential.", ".helper")
        || within("remote.", ".uploadpack")
        || within("remote.", ".receivepack")
        || within("remote.", ".vcs")
}

/// Whether the key matches one of the patterns: the whole key, or, for a pattern ending in `*`, its beginning.
fn allowed(patterns: &[String], key: &str) -> bool {
    patterns.iter().any(|pattern| {
        let pattern = pattern.to_ascii_lowercase();
        match pattern.strip_suffix('*') {
            Some(beginning) => key.starts_with(beginning),
            None => key == pattern,
        }
    })
}

#[cfg(test)]
pub(crate) mod tests;
