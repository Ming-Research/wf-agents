//! The first-parent commits of a project's main branch, as the watch of main last read them with the pull requests the
//! host says each came in by: what the System view tells the commits the engine merged from the ones it did not by
//! (crate `web`, module `outside`). Beside them, the commits main holds by any parent that are not by the installation's
//! identity, which every commit of the works is by (decision every-commit-is-by-the-installations-identity): what the
//! System view says came into main by another, however it came.
//!
//! What the outside says at a moment, kept only in memory and read by nothing that decides a work's next step: lost in
//! a stop, it is read again at the next look of the watch, from git and the host, so that nothing of it is stored
//! beside the records it is read with. A batch of the tool `act` reads it to refuse ending an item as merged outside
//! the engine by a pull request it has not seen merged into main, so that no program is started for that check
//! (module `batch`); before the first look after a start, it refuses every such end.

use work::Time;

/// A first-parent commit of a project's main branch.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MainCommit {
    /// The whole name of the commit.
    pub sha: String,
    /// When it was committed, in milliseconds since the start of 1970.
    pub time: u64,
    /// The name of its author.
    pub author: String,
    /// The first line of its message.
    pub subject: String,
    /// The numbers of the pull requests merged into main that the host says the commit is part of: none where it was
    /// not merged by one, or where the host does not say so yet.
    pub pulls: Vec<u64>,
}

/// A commit main holds, by any parent, whose author or committer is not the installation's identity.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NotByIdentity {
    /// The whole name of the commit.
    pub sha: String,
    /// When it came into main, in milliseconds since the start of 1970: when the commit of main's first-parent line
    /// that brought it in was committed, its own time for one on that line. A commit a merge brings in may have been
    /// made long before.
    pub time: u64,
    /// Its author, as git writes it: `Name <email>`.
    pub author: String,
    /// Its committer, as git writes it.
    pub committer: String,
    /// The first line of its message.
    pub subject: String,
}

/// What a look of the watch read of a project's main.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Read {
    /// The first-parent commits, the earliest first.
    pub commits: Vec<MainCommit>,
    /// The commits main holds by any parent that are not by the installation's identity, in the order of git's log.
    pub not_by: Vec<NotByIdentity>,
}

impl Read {
    /// The first-parent commits main took after the commit `after` and up to the commit `upto`, the earliest first:
    /// what came into main between the two, which is empty where the two are one. None where the line does not hold
    /// either, or holds `upto` before `after`.
    pub fn between(&self, after: &str, upto: &str) -> Option<&[MainCommit]> {
        let from = self.commits.iter().position(|commit| commit.sha == after)?;
        let to = self.commits.iter().position(|commit| commit.sha == upto)?;
        (from <= to).then(|| &self.commits[from + 1..=to])
    }
}

/// What the watch of a project's main said of its commits at its latest look.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Line {
    /// The commits.
    Read(Read),
    /// The host of the project has no pull requests, so it cannot say which commits came in by one.
    Without,
    /// The commits could not be read: since the time of the first look of the run of looks that could not, and why the
    /// latest could not.
    Unreadable { since: Time, why: String },
}

impl Line {
    /// What a look found, as it is kept after the line before it: a read replaces what was kept, and a failure keeps the
    /// time of the first look of the run of failures.
    pub fn after(before: Option<&Line>, now: Time, read: Result<Option<Read>, String>) -> Line {
        match read {
            Ok(Some(read)) => Line::Read(read),
            Ok(None) => Line::Without,
            Err(why) => {
                let since = match before {
                    Some(Line::Unreadable { since, .. }) => *since,
                    _ => now,
                };
                Line::Unreadable { since, why }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn commit(sha: &str) -> MainCommit {
        MainCommit {
            sha: sha.to_string(),
            time: 1,
            author: "a".to_string(),
            subject: "s".to_string(),
            pulls: Vec::new(),
        }
    }

    // A failed look keeps the time of the first look of its run, and the reason of the latest; a look that reads ends
    // the run, so that the next failure begins a new one. Well under a second: no database, no git.
    #[test]
    fn a_failed_look_keeps_the_time_of_the_first_of_its_run_and_a_read_ends_the_run() {
        let first = Line::after(None, Time(10), Err("one".into()));
        assert_eq!(
            first,
            Line::Unreadable {
                since: Time(10),
                why: "one".into()
            }
        );
        let second = Line::after(Some(&first), Time(20), Err("two".into()));
        assert_eq!(
            second,
            Line::Unreadable {
                since: Time(10),
                why: "two".into()
            }
        );
        let commits = Read {
            commits: vec![commit("a")],
            not_by: Vec::new(),
        };
        let read = Line::after(Some(&second), Time(30), Ok(Some(commits.clone())));
        assert_eq!(read, Line::Read(commits));
        let again = Line::after(Some(&read), Time(40), Err("three".into()));
        assert_eq!(
            again,
            Line::Unreadable {
                since: Time(40),
                why: "three".into()
            }
        );
        assert_eq!(Line::after(Some(&again), Time(50), Ok(None)), Line::Without);
    }

    // The commits between two of main's line are those after the first up to the second, a range and not one commit;
    // none between a commit and itself; and none known where the line does not hold either or holds them the other way
    // round. Well under a second.
    #[test]
    fn the_commits_between_two_are_those_after_the_first_up_to_the_second() {
        let read = Read {
            commits: ["a", "b", "c", "d"].map(commit).to_vec(),
            not_by: Vec::new(),
        };
        let shas =
            |found: Option<&[MainCommit]>| found.map(|found| found.iter().map(|c| c.sha.clone()).collect::<Vec<_>>());
        assert_eq!(
            shas(read.between("a", "c")),
            Some(vec!["b".to_string(), "c".to_string()])
        );
        assert_eq!(shas(read.between("b", "b")), Some(Vec::new()));
        assert_eq!(shas(read.between("c", "a")), None, "the other way round");
        assert_eq!(shas(read.between("x", "c")), None, "the line does not hold x");
        assert_eq!(shas(read.between("a", "x")), None, "the line does not hold x");
    }
}
