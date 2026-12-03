//! The watch of main's first-parent commits: every so often and right after each merge it reads the first-parent
//! commits of the kept head of main from git, asks the host which pull requests each came in by, and says what it found,
//! for the loop to keep for the owner's page ([`MainCommit`]). Nothing is stored: a commit's answer from the host is
//! kept only in memory, so that a commit is asked about once, and a restart asks again.
//!
//! The first-parent commits are read from git with the repository held, as the watch of main's head reads it, and the
//! host is asked with it let go, so that a slow answer holds no act. A commit answered with no pull request is asked
//! about again while it is as young as [`RECENT`], for the host may not have tied it to its pull request yet; one older
//! is answered for good.

use std::collections::BTreeMap;
use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, Mutex as Std};
use std::time::Duration;

use driver::main_line::MainCommit;
use service::Clock;

use super::{Acts, Host, Inner};
use crate::git;
use crate::programs::Git;

/// How young a commit answered with no pull request is asked about again, as the time of its commit stands before the
/// time of the look: above the look's own interval, which is the least a merge is waited for, and above the time GitHub
/// takes to tie a commit to its pull request (not yet read of a real merge, as `research/commit-pulls-read.md` says).
pub const RECENT: Duration = Duration::from_secs(5 * 60);

/// What one look of the line watch found: the first-parent commits with the pull requests each came in by, none where
/// the host has no pull requests to say, or why they could not be read.
pub type Line = Result<Option<Vec<MainCommit>>, String>;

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
    /// The head the commits were read at, and the first-parent commits as git gave them, the earliest first.
    read: Std<Option<(String, Vec<MainCommit>)>>,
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

    /// One look: the commits git holds at the kept head of main, each with the pull requests the host says it came in by.
    async fn look_at_line(&self, clock: &dyn Clock) -> Line {
        let now = clock.now()?.0;
        let commits = {
            let _held = self.repository.lock().await;
            git::repository_configuration(&self.project).await?;
            self.first_parents().await?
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
        said.map(Some)
    }

    /// The first-parent commits of the kept head of main, the earliest first, with no pull request said of them: read
    /// again only where the head is not the one they were last read at. The repository is held.
    async fn first_parents(&self) -> Result<Vec<MainCommit>, String> {
        let reference = self.host.kept_main();
        let spec = format!("{reference}^{{commit}}");
        let repo = &self.project.repo;
        let head = git::git(Git::Read, repo, &["rev-parse", "--verify", "--end-of-options", &spec]).await?;
        if let Some((read_at, commits)) = &*held(&self.line.read)
            && *read_at == head
        {
            return Ok(commits.clone());
        }
        let format = "--format=%H%x1f%ct%x1f%an%x1f%s";
        let log = git::git(
            Git::Read,
            repo,
            &["log", "--first-parent", "--reverse", format, &head, "--"],
        )
        .await?;
        let commits = parse(&log)?;
        *held(&self.line.read) = Some((head, commits.clone()));
        Ok(commits)
    }
}

/// The commits `git log --format=%H%x1f%ct%x1f%an%x1f%s` gives, one to a line, as commits with no pull request said of
/// them; why where a line is not of that form.
fn parse(log: &str) -> Result<Vec<MainCommit>, String> {
    log.lines()
        .map(|line| {
            let mut parts = line.splitn(4, '\x1f');
            let (Some(sha), Some(time), Some(author), Some(subject)) =
                (parts.next(), parts.next(), parts.next(), parts.next())
            else {
                return Err(format!(
                    "git log gave a line of a commit that has not four parts: {line:?}"
                ));
            };
            let seconds: u64 = time
                .parse()
                .map_err(|_| format!("git log gave {time:?} as the time of the commit {sha}"))?;
            Ok(MainCommit {
                sha: sha.to_string(),
                time: seconds * 1000,
                author: author.to_string(),
                subject: subject.to_string(),
                pulls: Vec::new(),
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    // A line of git's log gives the whole name, the time in milliseconds, the author and the subject, and a subject may
    // hold the separator; a line that lacks a part or a time that is no number is refused, saying which. Well under a
    // second: no repository.
    #[test]
    fn the_logs_lines_are_read_as_commits_and_a_line_that_cannot_be_is_refused() {
        let log = "aa\x1f10\x1fAda\x1fOne (#4)\nbb\x1f20\x1fBo\x1fTwo \x1f three";
        let read = parse(log).expect("two commits");
        assert_eq!(read.len(), 2);
        assert_eq!(
            (
                read[0].sha.as_str(),
                read[0].time,
                read[0].author.as_str(),
                read[0].subject.as_str()
            ),
            ("aa", 10_000, "Ada", "One (#4)")
        );
        assert_eq!(read[1].subject, "Two \x1f three");
        assert!(
            parse("aa\x1f10\x1fAda")
                .expect_err("three parts")
                .contains("four parts")
        );
        assert!(parse("aa\x1fsoon\x1fAda\x1fOne").expect_err("no time").contains("soon"));
        assert_eq!(parse("").expect("none"), Vec::new());
    }
}
