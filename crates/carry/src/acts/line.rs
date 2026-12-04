//! The watch of main's first-parent commits: every so often and right after each merge it reads the commits of the kept
//! head of main from git, asks the host which pull requests each first-parent commit came in by, and says what it found,
//! for the loop to keep for the owner's page ([`MainCommit`]), with each commit main holds by any parent whose author or
//! committer is not the installation's identity ([`NotByIdentity`]; decision
//! every-commit-is-by-the-installations-identity). Nothing is stored: a commit's answer from the host is kept only in
//! memory, so that a commit is asked about once, and a restart asks again.
//!
//! The commits are read from git with the repository held, as the watch of main's head reads it, in one log of them all
//! with their parents, from which the first-parent line is followed; the host is asked with it let go, so that a slow
//! answer holds no act. A commit answered with no pull request is asked
//! about again while it is as young as [`RECENT`], for the host may not have tied it to its pull request yet; one older
//! is answered for good.

use std::collections::BTreeMap;
use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, Mutex as Std};
use std::time::Duration;

use driver::main_line::{MainCommit, NotByIdentity, Read};
use service::Clock;

use super::{Acts, Host, Inner};
use crate::git;
use crate::programs::Git;

/// How young a commit answered with no pull request is asked about again, as the time of its commit stands before the
/// time of the look: above the look's own interval, which is the least a merge is waited for, and above the time GitHub
/// takes to tie a commit to its pull request (not yet read of a real merge, as `research/commit-pulls-read.md` says).
pub const RECENT: Duration = Duration::from_secs(5 * 60);

/// What one look of the line watch found: the first-parent commits with the pull requests each came in by and the
/// commits not by the installation's identity, none where the host has no pull requests to say, or why they could not be
/// read.
pub type Line = Result<Option<Read>, String>;

/// What the line watch says what it found to.
type SayLine = Box<dyn Fn(Line) + Send + Sync>;

/// The line watch under way.
type Watching = Pin<Box<dyn Future<Output = ()> + Send>>;

/// The watch of main's first-parent commits ([`Acts::line_watch`]).
pub struct LineWatch(Box<dyn FnOnce(SayLine) -> Watching + Send>);

impl LineWatch {
    /// Watches until the process ends, saying what each look found to `say`.
    pub async fn run(self, say: impl Fn(Line) + Send + Sync + 'static) {
        (self.0)(Box::new(say)).await;
    }
}

impl<H: Host> Acts<H> {
    /// The watch of main's first-parent commits of these acts, looking this often, and telling how young a commit is by
    /// this clock.
    pub fn line_watch(&self, every: Duration, clock: Arc<dyn Clock>) -> LineWatch {
        let inner = self.inner.clone();
        LineWatch(Box::new(move |say| {
            Box::pin(async move { inner.watch_line(every, clock, say).await })
        }))
    }
}

/// What the watch keeps between its looks.
#[derive(Default)]
pub(super) struct Kept {
    /// The head the commits were read at, and what git gave of them: the first-parent commits, with no pull request said
    /// of them, and the commits not by the installation's identity, each the earliest first.
    read: Std<Option<(String, Read)>>,
    /// The pull requests the host said each commit came in by.
    answered: Std<BTreeMap<String, Vec<u64>>>,
}

fn held<T>(mutex: &Std<T>) -> std::sync::MutexGuard<'_, T> {
    // default: a lock poisoned by a panic still holds the whole value it held, which is only ever replaced or extended
    // whole, and it holds only what git and the host said, which the next look reads again where it is lost.
    mutex.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

impl<H: Host> Inner<H> {
    /// Looks at main's first-parent commits every so often and after each merge, saying what each look finds.
    pub(super) async fn watch_line(&self, every: Duration, clock: Arc<dyn Clock>, say: SayLine) {
        loop {
            say(self.look_at_line(clock.as_ref()).await);
            tokio::select! {
                () = tokio::time::sleep(every) => {}
                () = self.lined.notified() => {}
            }
        }
    }

    /// One look: the first-parent commits git holds at the kept head of main, each with the pull requests the host says
    /// it came in by, and the commits not by the installation's identity.
    async fn look_at_line(&self, clock: &dyn Clock) -> Line {
        let now = clock.now()?.0;
        let Read { commits, not_by } = {
            let _held = self.repository.lock().await;
            git::repository_configuration(&self.project).await?;
            self.main_commits().await?
        };
        let wanted: Vec<String> = {
            let answered = held(&self.line.answered);
            (commits.iter())
                .filter(|commit| match answered.get(&commit.sha) {
                    None => true,
                    Some(pulls) => pulls.is_empty() && commit.time + RECENT.as_millis() as u64 >= now,
                })
                .map(|commit| commit.sha.clone())
                .collect()
        };
        // A host with no pull requests says so of the commits asked about, which are all of them while it answers none.
        if !wanted.is_empty() {
            let Some(said) = self.host.main_pulls(&wanted).await? else {
                return Ok(None);
            };
            held(&self.line.answered).extend(said);
        }
        let answered = held(&self.line.answered);
        // A host that says nothing of a commit it was asked of has not said that the commit came in by no pull request.
        let said: Result<Vec<MainCommit>, String> = commits
            .into_iter()
            .map(|commit| match answered.get(&commit.sha) {
                Some(pulls) => Ok(MainCommit {
                    pulls: pulls.clone(),
                    ..commit
                }),
                None => Err(format!(
                    "the host said nothing of the commit {} it was asked the pull requests of",
                    commit.sha
                )),
            })
            .collect();
        said.map(|commits| Some(Read { commits, not_by }))
    }

    /// The commits of the kept head of main, with no pull request said of them: read again only where the head is not the
    /// one they were last read at. The repository is held.
    async fn main_commits(&self) -> Result<Read, String> {
        let reference = self.host.kept_main();
        let spec = format!("{reference}^{{commit}}");
        let repo = &self.project.repo;
        let head = git::git(Git::Read, repo, &["rev-parse", "--verify", "--end-of-options", &spec]).await?;
        if let Some((read_at, read)) = &*held(&self.line.read)
            && *read_at == head
        {
            return Ok(read.clone());
        }
        let log = git::git(Git::Read, repo, &["log", "--reverse", FORMAT, &head, "--"]).await?;
        let read = parse(&log, &head, &self.project.identity.written())?;
        *held(&self.line.read) = Some((head, read.clone()));
        Ok(read)
    }
}

/// How the watch has git write each commit of main: its whole name, its parents, its time, its author and committer, each
/// as `Name <email>`, and its first line, apart by a byte no name and no time holds.
const FORMAT: &str = "--format=%H%x1f%P%x1f%ct%x1f%an <%ae>%x1f%cn <%ce>%x1f%s";

/// What `git log` with [`FORMAT`] gives of the commits `head` holds, one to a line: the commits on the line of first
/// parents from `head`, with no pull request said of them, and each commit whose author or committer is not `identity`,
/// as git writes it, each the earliest first in the log's order; why where a line is not of that form.
fn parse(log: &str, head: &str, identity: &str) -> Result<Read, String> {
    struct Logged<'a> {
        parent: Option<&'a str>,
        commit: MainCommit,
    }
    let mut logged = std::collections::HashMap::new();
    let mut not_by = Vec::new();
    for line in log.lines() {
        let parts: Vec<&str> = line.splitn(6, '\x1f').collect();
        let [sha, parents, time, author, committer, subject] = parts.as_slice() else {
            return Err(format!(
                "git log gave a line of a commit that has not six parts: {line:?}"
            ));
        };
        let seconds: u64 = time
            .parse()
            .map_err(|_| format!("git log gave {time:?} as the time of the commit {sha}"))?;
        if *author != identity || *committer != identity {
            not_by.push(NotByIdentity {
                sha: sha.to_string(),
                time: seconds * 1000,
                author: author.to_string(),
                committer: committer.to_string(),
                subject: subject.to_string(),
            });
        }
        let commit = MainCommit {
            sha: sha.to_string(),
            time: seconds * 1000,
            // The author's name alone, as the page names who made a commit.
            author: author.rsplit_once(" <").map_or(*author, |(name, _)| name).to_string(),
            subject: subject.to_string(),
            pulls: Vec::new(),
        };
        logged.insert(
            *sha,
            Logged {
                parent: parents.split(' ').next().filter(|p| !p.is_empty()),
                commit,
            },
        );
    }
    let mut commits = Vec::new();
    let mut at = Some(head);
    while let Some(sha) = at {
        let Some(found) = logged.remove(sha) else {
            return Err(format!(
                "git log gave no line of the commit {sha}, a first parent of main"
            ));
        };
        at = found.parent;
        commits.push(found.commit);
    }
    commits.reverse();
    Ok(Read { commits, not_by })
}

#[cfg(test)]
mod tests {
    use super::*;

    const OURS: &str = "Tester <tester@example.com>";

    // A line of git's log gives the whole name, the parents, the time in milliseconds, the author and committer and the
    // subject, and a subject may hold the separator; the first-parent line is followed from the head, the earliest first,
    // with each author's name alone. A line that lacks a part or a time that is no number is refused, saying which. Well
    // under a second: no repository.
    #[test]
    fn the_logs_lines_are_read_as_commits_and_a_line_that_cannot_be_is_refused() {
        let log = format!(
            "aa\x1f\x1f10\x1f{OURS}\x1f{OURS}\x1fOne (#4)\nbb\x1faa\x1f20\x1f{OURS}\x1f{OURS}\x1fTwo \x1f three"
        );
        let read = parse(&log, "bb", OURS).expect("two commits");
        assert_eq!(read.commits.len(), 2);
        assert_eq!(
            (
                read.commits[0].sha.as_str(),
                read.commits[0].time,
                read.commits[0].author.as_str(),
                read.commits[0].subject.as_str()
            ),
            ("aa", 10_000, "Tester", "One (#4)")
        );
        assert_eq!(read.commits[1].subject, "Two \x1f three");
        assert_eq!(read.not_by, Vec::new());
        let five = format!("aa\x1f\x1f10\x1f{OURS}\x1f{OURS}");
        assert!(parse(&five, "aa", OURS).expect_err("five parts").contains("six parts"));
        let late = format!("aa\x1f\x1fsoon\x1f{OURS}\x1f{OURS}\x1fOne");
        assert!(parse(&late, "aa", OURS).expect_err("no time").contains("soon"));
    }

    // Main's line is its first parents from its head, and a commit a merge brought in by its second parent is off it; a
    // commit by another, as author or as committer, is named wherever main holds it, on the line or off it, and one by
    // the identity is not. Fails where the line takes in a second parent, or where a commit off the line or one with
    // another committer alone is not named. Well under a second: no repository.
    #[test]
    fn the_line_is_main_s_first_parents_and_every_commit_by_another_is_named_wherever_it_is() {
        let other = "Other <other@example.com>";
        let github = "GitHub <noreply@github.com>";
        let line = |sha: &str, parents: &str, author: &str, committer: &str| {
            format!("{sha}\x1f{parents}\x1f1\x1f{author}\x1f{committer}\x1fCommit {sha}")
        };
        let log = [
            line("base", "", OURS, OURS),
            line("side", "base", other, other),
            line("ours", "base", OURS, OURS),
            line("merge", "ours side", OURS, github),
        ]
        .join("\n");
        let read = parse(&log, "merge", OURS).expect("four commits");
        let on_line: Vec<&str> = read.commits.iter().map(|c| c.sha.as_str()).collect();
        assert_eq!(on_line, ["base", "ours", "merge"]);
        let named: Vec<(&str, &str, &str)> = (read.not_by.iter())
            .map(|c| (c.sha.as_str(), c.author.as_str(), c.committer.as_str()))
            .collect();
        assert_eq!(named, [("side", other, other), ("merge", OURS, github)]);
    }
}
