//! The first-parent commits of a project's main branch, as the watch of main last read them with the pull requests the
//! host says each came in by: what the System view tells the commits the engine merged from the ones it did not by
//! (crate `web`, module `outside`).
//!
//! What the outside says at a moment, kept only in memory and read by nothing that decides: lost in a stop, it is read
//! again at the next look of the watch, from git and the host, so that nothing of it is stored beside the records it is
//! read with.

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

/// What the watch of a project's main said of its commits at its latest look.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Line {
    /// The commits, the earliest first.
    Read(Vec<MainCommit>),
    /// The host of the project has no pull requests, so it cannot say which commits came in by one.
    Without,
    /// The commits could not be read: since the time of the first look of the run of looks that could not, and why the
    /// latest could not.
    Unread { since: Time, why: String },
}

impl Line {
    /// What a look found, as it is kept after the line before it: a read replaces what was kept, and a failure keeps the
    /// time of the first look of the run of failures.
    pub fn after(before: Option<&Line>, now: Time, read: Result<Option<Vec<MainCommit>>, String>) -> Line {
        match read {
            Ok(Some(commits)) => Line::Read(commits),
            Ok(None) => Line::Without,
            Err(why) => {
                let since = match before {
                    Some(Line::Unread { since, .. }) => *since,
                    _ => now,
                };
                Line::Unread { since, why }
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
            Line::Unread {
                since: Time(10),
                why: "one".into()
            }
        );
        let second = Line::after(Some(&first), Time(20), Err("two".into()));
        assert_eq!(
            second,
            Line::Unread {
                since: Time(10),
                why: "two".into()
            }
        );
        let read = Line::after(Some(&second), Time(30), Ok(Some(vec![commit("a")])));
        assert_eq!(read, Line::Read(vec![commit("a")]));
        let again = Line::after(Some(&read), Time(40), Err("three".into()));
        assert_eq!(
            again,
            Line::Unread {
                since: Time(40),
                why: "three".into()
            }
        );
        assert_eq!(Line::after(Some(&again), Time(50), Ok(None)), Line::Without);
    }
}
