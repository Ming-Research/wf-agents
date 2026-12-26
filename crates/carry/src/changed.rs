//! What a work changed, as its page shows it, worked out with git in the project's repository: each file between where
//! the work's branch left main and the work's latest head, and the unified diff of one of them. Only what is committed
//! is counted: what the work's worktree holds besides is not read. Only commits are compared, and no index is read.
//!
//! The one thing written here is the repository's commit-graph, git's own cache of each commit's parents, brought up to
//! date over every reference before the first look of the process ([`Known::graph`]). The walks of [`base`] open each
//! commit the graph does not hold, so with a graph weeks old and many loose objects one look takes a second, and a look
//! at every work after a start takes minutes. It changes what no walk answers. Git writes it in one start of its own,
//! once in the engine's life for each project.
//!
//! The work's latest head is its branch while its worktree is there, which holds what it committed since its last round
//! ended; once the worktree is gone, the reference the engine keeps each head under ([`crate::head::kept`]), or, for a
//! work whose heads were read before they were kept so, its branch. A look ([`Known::stat`]) reads the head and records
//! it; the list of files and the diff of one ([`Known::changed`], [`Known::diff`]) take the head the last look
//! recorded, so that a count, a list and a diff are of one head. Where the branch left main, the main the head holds, is
//! worked out from the head and main ([`base`]), and is the same before the work merges and after; so what a work at a
//! head changed is worked out once for each head and kept in memory ([`Known`]). It can change once for one head: where
//! the head holds another work's branch that lands after it was worked out. What is kept then still lists that branch's
//! files, as the head had committed them, until the head moves or the engine starts again: seeing that main moved would
//! cost every look more starts of git for this case.
//! When a look is made, and when it is made again, is not decided here: the looks are asked for by the web crate's cache
//! of the items, once for each new record of a work.
//!
//! The looks of the whole engine share one limit of how many run at once ([`LOOKS`]), whatever read or project they are
//! for.

use std::collections::{BTreeMap, HashMap};
use std::path::Path;
use std::sync::{Arc, Mutex, PoisonError};

use service::{Changes, Diff, Diffstat, FileChanged};
use store::WorkNumber;
use tokio::sync::{OnceCell, Semaphore};

use crate::git::{self, Place};
use crate::programs::Git;
use crate::settings::Project;

/// What every diff here is given: no rename found, so that each path is a file of its own, and no program the
/// repository's configuration names for a diff run.
const PLAIN: [&str; 3] = ["--no-renames", "--no-ext-diff", "--no-textconv"];

/// The most of one file's diff that is given, in bytes: a file made by a program, such as a lock file, can change by
/// megabytes, which no reader of the page reads whole.
pub(crate) const DIFF: usize = 1 << 20;

/// How many looks at what works changed run at once in the whole engine: each runs a few git commands, which take tens
/// of milliseconds each, mostly the process starting, so a few at once keep a read of every work short without
/// crowding the machine.
const LOOKS: usize = 8;

/// The turns of the looks, taken by every read of every project's repository.
static LOOKING: Semaphore = Semaphore::const_new(LOOKS);

/// What was worked out so far, kept in memory for the process: what a work at each head changed, by the head; the head
/// the last look of each work read, by the work; and the pull request each merge's commit names, by the commit.
#[derive(Default)]
pub(crate) struct Known {
    between: Mutex<HashMap<String, Arc<Between>>>,
    heads: Mutex<HashMap<WorkNumber, Head>>,
    pulls: Mutex<HashMap<String, Option<u64>>>,
    /// Filled once the repository's commit-graph was written, or the write failed ([`Known::graph`]).
    graphed: OnceCell<()>,
}

/// The head a look of a work read: none where the work has no head yet, and whether its worktree was there.
#[derive(Clone)]
struct Head {
    commit: Option<String>,
    worktree: bool,
}

/// What a work at a head changed: where its branch left main, and each file changed since, by its path.
struct Between {
    base: String,
    files: BTreeMap<String, Lines>,
}

/// The lines added to a file and removed from it; none of a binary file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Lines {
    Text { added: u64, removed: u64 },
    Binary,
}

/// How many files a work at a head changed, and how many lines added and removed in all.
fn stat_of(between: &Between) -> Diffstat {
    let (mut added, mut removed) = (0, 0);
    for lines in between.files.values() {
        if let Lines::Text { added: a, removed: r } = lines {
            (added, removed) = (added + a, removed + r);
        }
    }
    Diffstat {
        files: between.files.len() as u64,
        added,
        removed,
    }
}

/// Takes the lock of a map of what is known, whatever a panic left in it: each entry is whole once it is in.
fn known<T>(map: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    // default: a poisoned lock is taken as it is because each entry in the map is whole once inserted.
    map.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Known {
    /// A look: reads the work's latest head, records it, and says how many files the work at it changed, and how many
    /// lines added and removed in them. None where the work has no head to tell it from, as before its branch is made.
    pub(crate) async fn stat(
        &self,
        project: &Project,
        main: &str,
        (work, place): (WorkNumber, &Place),
    ) -> Result<Option<Diffstat>, String> {
        self.graph(&project.repo).await;
        let _turn = LOOKING.acquire().await;
        let Some(head) = self.head(&project.repo, work, place, true).await? else {
            return Ok(None);
        };
        let between = self.between(project, main, &head).await?;
        Ok(Some(stat_of(&between)))
    }

    /// What the work changed at the head the last look recorded, where `main` names main's head in the repository; at
    /// the head read now where none is recorded. None where it has no head to tell it from, as before its branch is
    /// made. It waits for its turn among the engine's looks.
    pub(crate) async fn changed(
        &self,
        project: &Project,
        main: &str,
        work: WorkNumber,
        place: &Place,
    ) -> Result<Option<Changes>, String> {
        self.graph(&project.repo).await;
        let _turn = LOOKING.acquire().await;
        let Some(head) = self.head(&project.repo, work, place, false).await? else {
            return Ok(None);
        };
        let between = self.between(project, main, &head).await?;
        Ok(Some(changes_of(&between, head)))
    }

    /// The unified diff of the file of this path the work changed, between where [`Known::changed`] says; none where
    /// the work changed no file of the path.
    pub(crate) async fn diff(
        &self,
        project: &Project,
        main: &str,
        (work, place): (WorkNumber, &Place),
        path: &str,
    ) -> Result<Option<Diff>, String> {
        let Some(changes) = self.changed(project, main, work, place).await? else {
            return Ok(None);
        };
        if !changes.files.iter().any(|f| f.path == path) {
            return Ok(None);
        }
        let _turn = LOOKING.acquire().await;
        let lead = ["--literal-pathspecs", "diff"];
        let tail = [changes.base.as_str(), changes.head.as_str(), "--", path];
        let args = [&lead[..], &PLAIN[..], &tail[..]].concat();
        let text = git::git(Git::Read, &project.repo, &args).await?;
        Ok(Some(cut(path, text)))
    }

    /// The number of the pull request the title of the commit names at its end, as GitHub titles the commit a merge of
    /// one makes, `(#N)`; none where it names none. Worked out once for each commit, in its turn among the engine's
    /// looks.
    pub(crate) async fn pull_named(&self, repo: &Path, commit: &str) -> Result<Option<u64>, String> {
        if let Some(named) = known(&self.pulls).get(commit) {
            return Ok(*named);
        }
        let _turn = LOOKING.acquire().await;
        let title = git::git(Git::Read, repo, &["log", "-1", "--format=%s", commit]).await?;
        let named = (title.trim_end().strip_suffix(')'))
            .and_then(|title| title.rsplit_once("(#"))
            // default: a title with no `(#N)` ending, or one whose N is not a number, names no pull request, which is
            // the documented none.
            .and_then(|(_, number)| number.parse().ok());
        known(&self.pulls).insert(commit.to_string(), named);
        Ok(named)
    }

    /// Brings the commit-graph of the project's repository up to date, once in the life of the process: who asks while
    /// it is written waits for it. A write that fails is said and not tried again; the looks are then made without it,
    /// with the same answers, more slowly.
    async fn graph(&self, repo: &Path) {
        let write = || async {
            let args = ["commit-graph", "write", "--reachable", "--split"];
            if let Err(why) = git::git(Git::Change, repo, &args).await {
                engine_log::say!(
                    "The commit-graph of {} was not written, so looks at what works changed stay slow: {why}",
                    repo.display()
                );
            }
        };
        self.graphed.get_or_init(write).await;
    }

    /// The work's latest head: its branch while its worktree is there; else the reference the engine keeps its head
    /// under, or its branch where nothing was kept under it; none where there is neither. A look reads it again where
    /// the worktree is there, and records it; what is not a look takes the one recorded, and reads only where none
    /// is, or where it was read while the worktree was there and the worktree is gone since. Of a work with no worktree
    /// it is read once, until the worktree is made again.
    async fn head(&self, repo: &Path, work: WorkNumber, place: &Place, look: bool) -> Result<Option<String>, String> {
        let worktree = place.dir.is_dir();
        if !(look && worktree)
            && let Some(head) = known(&self.heads).get(&work)
            && head.worktree == worktree
        {
            return Ok(head.commit.clone());
        }
        let commit = if worktree {
            commit_of(repo, &place.reference()).await?
        } else {
            match commit_of(repo, &crate::head::kept(place)).await? {
                Some(head) => Some(head),
                None => commit_of(repo, &place.reference()).await?,
            }
        };
        known(&self.heads).insert(
            work,
            Head {
                commit: commit.clone(),
                worktree,
            },
        );
        Ok(commit)
    }

    /// What a work at this head changed, worked out once for each head.
    async fn between(&self, project: &Project, main: &str, head: &str) -> Result<Arc<Between>, String> {
        if let Some(between) = known(&self.between).get(head) {
            return Ok(between.clone());
        }
        let repo = &project.repo;
        let base = base(project, main, head).await?;
        let (lead, tail) = (["diff", "--numstat", "-z"], [base.as_str(), head]);
        let args = [&lead[..], &PLAIN[..], &tail[..]].concat();
        let files = numstat(&git::git(Git::Read, repo, &args).await?);
        let between = Arc::new(Between { base, files });
        known(&self.between).insert(head.to_string(), between.clone());
        Ok(between)
    }
}

/// What the work at this head changed, as the page is given it.
fn changes_of(between: &Between, head: String) -> Changes {
    let files = (between.files.iter())
        .map(|(path, lines)| {
            let (added, removed) = match lines {
                Lines::Text { added, removed } => (*added, *removed),
                Lines::Binary => (0, 0),
            };
            FileChanged {
                binary: *lines == Lines::Binary,
                added,
                removed,
                path: path.clone(),
            }
        })
        .collect();
    Changes {
        base: between.base.clone(),
        head,
        files,
    }
}

/// The commit the reference names; none where there is no such reference.
async fn commit_of(repo: &Path, reference: &str) -> Result<Option<String>, String> {
    let said = git::said(
        Git::Read,
        repo,
        &["rev-parse", "--verify", "--quiet", &format!("{reference}^{{commit}}")],
    )
    .await?;
    match said.code {
        Some(0) => Ok(Some(said.out)),
        Some(1) => Ok(None),
        _ => Err(format!("git rev-parse {reference} failed: {}", said.err)),
    }
}

/// Where the branch whose head is `tip` left main, `main` naming main's head: the main the head holds
/// ([`crate::head::held`]) of main as it stood before the head landed, so that it is the same before the work merges and
/// after, however the merge reached main: as a squash, or as a merge commit that holds the head or a merge of main made
/// on top of it. The head landed where a commit of main's own line, the first parents from main's head back, holds it:
/// the oldest such commit is its landing, and main before it is that commit's first parent. A head on main's own line is
/// its own base. A head that shares no history with main has no base, which is said.
pub(crate) async fn base(project: &Project, main: &str, tip: &str) -> Result<String, String> {
    let repo = &project.repo;
    // Each commit of main that holds the head, with its parents, main's head first: by any parent, as the landing may
    // hold it beneath a merge of main.
    let above = format!("{tip}..{main}");
    let listed = git::git(
        Git::Read,
        repo,
        &["rev-list", "--topo-order", "--ancestry-path", "--parents", &above],
    )
    .await?;
    let first_parents: HashMap<&str, &str> = (listed.lines())
        .filter_map(|line| {
            let mut ids = line.split_whitespace();
            Some((ids.next()?, ids.next()?))
        })
        .collect();
    // default: no commit of main holds the head, which has not landed: main as it stands is what it is compared with.
    let mut before = listed.split_whitespace().next().unwrap_or(main);
    while let Some(first) = first_parents.get(before) {
        before = first;
    }
    crate::head::held_in_checkout(project, before, tip).await
}

/// The files of `git diff --numstat -z` with no renames, by their paths.
fn numstat(out: &str) -> BTreeMap<String, Lines> {
    (out.split('\0'))
        .filter(|record| !record.is_empty())
        .filter_map(|record| {
            let mut fields = record.splitn(3, '\t');
            let (added, removed, path) = (fields.next()?, fields.next()?, fields.next()?);
            let lines = match (added.parse(), removed.parse()) {
                (Ok(added), Ok(removed)) => Lines::Text { added, removed },
                // default: git writes `-` for each count of a binary file, which is no number.
                _ => Lines::Binary,
            };
            Some((path.to_string(), lines))
        })
        .collect()
}

/// The diff of the file of this path, cut to [`DIFF`] bytes at a character's start where it is longer, saying its whole
/// length.
fn cut(path: &str, text: String) -> Diff {
    if text.len() <= DIFF {
        return Diff {
            path: path.to_string(),
            text,
            cut: None,
        };
    }
    let mut end = DIFF;
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    Diff {
        path: path.to_string(),
        cut: Some(text.len() as u64),
        text: text[..end].to_string(),
    }
}

/// The commit a merge's words say main's head is now, read back from what the merge wrote by the words it wrote it
/// with, `text`, where `{head}` stands for that commit: what stands between the words just before `{head}` and those just
/// after. None where the words cannot be read back so, or what stands there is no commit's name.
pub(crate) fn merged_commit(content: &str, text: &str) -> Option<String> {
    let (before, after) = text.split_once("{head}")?;
    // default: `map_or` only trims the words around `{head}`, and a commit name that cannot be read back gives none.
    let lead = before.rsplit_once('}').map_or(before, |(_, lead)| lead);
    // default: `map_or` only trims the words around `{head}`, and a commit name that cannot be read back gives none.
    let trail = after.split_once('{').map_or(after, |(trail, _)| trail);
    if lead.is_empty() {
        return None;
    }
    let rest = &content[content.rfind(lead)? + lead.len()..];
    let commit = if trail.is_empty() {
        rest
    } else {
        rest.split_once(trail)?.0
    };
    let named = commit.len() >= 7 && commit.chars().all(|c| c.is_ascii_hexdigit());
    named.then(|| commit.to_string())
}

#[cfg(test)]
mod tests;
