//! What the System view says of main's commits that did not come in through the flow, and of merges the engine keeps that
//! main does not hold: worked out for one project from the first-parent commits of its main, each with the pull
//! requests the host says it came in by (crate `driver`, module `main_line`), and from the records of its works.
//!
//! A commit came in through the flow where the pull request it came in by is a pull request of a work of the project
//! that the engine merged, or where it is the commit the engine's merge of such a work landed, which the engine made
//! and pushed itself and which the host need not tie to the pull request. Any other commit did not: one a person merged
//! by hand, one pushed to main alone, one of a work that was ended as merged outside the engine. A merge is not on main
//! where the pull request of a work ended as merged, by the engine or outside it, is the pull request of no commit of
//! main, and main does not hold the commit the engine's merge of it landed. Both are read from the host's own word of
//! how each commit came in and from the engine's own record of what its merges landed, so that they hold for the past
//! as for the present, and for the squash, the merge commit and the rebase alike; nothing is read of what a commit's
//! message says, which anyone may write.
//!
//! Commits are counted only from a time ([`Reading::since`]): the engine has no pull request for the works it merged
//! before it kept them, so that the commits of those cannot be told, and the latest of those works ends the stretch that
//! cannot be counted. The works are named in [`Reading::untold`], not left out. A project with no work has no time to
//! count from, and no commit is counted.
//!
//! A commit main holds by any parent whose author or committer is not the installation's identity is said beside them
//! ([`NotByCommit`]), from the same time, by when it came into main: every commit of the works is by that identity
//! (decision every-commit-is-by-the-installations-identity), so one by another came in by a hand outside the engine's,
//! or by GitHub's own merge, however it came.
//!
//! A project whose commits could not be read, or whose host has no pull requests to say how a commit came in, is said
//! with why ([`Cannot`]), never read as having no commit outside the flow.

use std::collections::BTreeSet;

use driver::main_line::{Line, MainCommit, NotByIdentity};
use serde::{Deserialize, Serialize};

/// How a work was merged: by the engine, or ended as merged outside it by this pull request, with why where whoever
/// ended it said.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MergedBy {
    Engine,
    Outside { pull: u64, why: Option<String> },
}

/// A work of the project as the reading needs it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Work {
    pub work: u64,
    pub item: u64,
    /// When the work was added.
    pub added: u64,
    /// The pull request it was checked through: the latest the engine kept for it, which is the work's own; an earlier
    /// one, opened and left, is the work's no longer.
    pub pull: Option<u64>,
    /// How it was merged, and when, where it was.
    pub merged: Option<(MergedBy, u64)>,
    /// The commit the engine's merge of it landed on main, where the engine kept one.
    pub landed: Option<String>,
}

/// Why the engine cannot say which commits of a project's main came in through the flow.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum Cannot {
    /// The commits could not be read: since when the looks have failed, and why the latest did.
    Unreadable { since: u64, why: String },
    /// The project's host has no pull requests, so that it cannot say by which a commit came in.
    Without,
}

/// A commit of main that did not come in through the flow.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OutsideCommit {
    pub sha: String,
    /// When it was committed, in milliseconds since the start of 1970.
    pub time: u64,
    pub author: String,
    /// The first line of its message.
    pub subject: String,
    /// The pull requests the host says it came in by; none where it came in by none.
    pub pulls: Vec<u64>,
}

impl OutsideCommit {
    fn of(commit: &MainCommit) -> OutsideCommit {
        OutsideCommit {
            sha: commit.sha.clone(),
            time: commit.time,
            author: commit.author.clone(),
            subject: commit.subject.clone(),
            pulls: commit.pulls.clone(),
        }
    }
}

/// A commit main holds, by any parent, whose author or committer is not the installation's identity.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NotByCommit {
    pub sha: String,
    /// When it came into main, in milliseconds since the start of 1970.
    pub time: u64,
    /// Its author, as git writes it: `Name <email>`.
    pub author: String,
    /// Its committer, as git writes it.
    pub committer: String,
    /// The first line of its message.
    pub subject: String,
}

impl NotByCommit {
    fn of(commit: &NotByIdentity) -> NotByCommit {
        NotByCommit {
            sha: commit.sha.clone(),
            time: commit.time,
            author: commit.author.clone(),
            committer: commit.committer.clone(),
            subject: commit.subject.clone(),
        }
    }
}

/// A work the engine merged and kept no pull request for, so that its commit on main cannot be told.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Untold {
    pub work: u64,
    pub item: u64,
    /// When it merged.
    pub at: u64,
}

/// Who merged a work whose pull request main does not hold.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum By {
    /// The engine did, through the flow.
    Engine,
    /// Its item was ended as merged outside the engine.
    Outside,
}

/// A work recorded as merged whose pull request is the pull request of no commit of main.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UnreachableMerge {
    pub work: u64,
    pub item: u64,
    /// When it was recorded as merged.
    pub at: u64,
    /// The pull request that main does not hold.
    pub pull: u64,
    pub by: By,
    /// What whoever ended the item said of it, where they said it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub why: Option<String>,
}

/// What the System view says of one project's main: what [`read`] says of it, over the span the view is asked for.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OutsideMain {
    pub project: String,
    /// Why the engine cannot say, where it cannot; the lists are then empty.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cannot: Option<Cannot>,
    /// The time commits are counted from, in milliseconds since the start of 1970; none where there is none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub since: Option<u64>,
    /// The works the engine merged and kept no pull request for: their commits cannot be told.
    #[serde(default)]
    pub untold: Vec<Untold>,
    /// The commits of the span that did not come in through the flow, the latest first.
    #[serde(default)]
    pub commits: Vec<OutsideCommit>,
    /// The merges of the span that main does not hold, the latest first.
    #[serde(default)]
    pub unreachable: Vec<UnreachableMerge>,
    /// The commits that came into main in the span, by any parent, and that are not by the installation's identity, the
    /// latest first.
    #[serde(default)]
    pub not_by: Vec<NotByCommit>,
}

/// What can be said of a project's main.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reading {
    /// Why the engine cannot say, where it cannot; the rest is then empty.
    pub cannot: Option<Cannot>,
    /// The time commits are counted from, in milliseconds since the start of 1970; none where there is none.
    pub since: Option<u64>,
    /// The works the engine merged and kept no pull request for.
    pub untold: Vec<Untold>,
    /// The commits from `since` on that did not come in through the flow, the latest first.
    pub commits: Vec<OutsideCommit>,
    /// The merges main does not hold, the latest first.
    pub unreachable: Vec<UnreachableMerge>,
    /// The commits that came into main from `since` on, by any parent, and that are not by the installation's identity,
    /// the latest first.
    pub not_by: Vec<NotByCommit>,
}

/// What can be said of the project's main, from what the watch of main last said of its commits and from the project's
/// works.
pub fn read(line: &Line, works: &[Work]) -> Reading {
    let read = match line {
        Line::Read(read) => read,
        Line::Without => return cannot(Cannot::Without),
        Line::Unreadable { since, why } => {
            return cannot(Cannot::Unreadable {
                since: since.0,
                why: why.clone(),
            });
        }
    };
    // The pull requests of the works the engine merged and the commits their merges landed, and the works it merged and
    // kept no pull request for.
    let mut through = BTreeSet::new();
    let mut landed = BTreeSet::new();
    let mut untold = Vec::new();
    for work in works {
        if let Some((MergedBy::Engine, at)) = &work.merged {
            landed.extend(work.landed.as_deref());
            match work.pull {
                Some(pull) => {
                    through.insert(pull);
                }
                None => untold.push(Untold {
                    work: work.work,
                    item: work.item,
                    at: *at,
                }),
            }
        }
    }
    untold.sort_by_key(|u| u.work);
    let since = (untold.iter().map(|u| u.at).max()).or_else(|| works.iter().map(|work| work.added).min());
    let outside = |commit: &&MainCommit| {
        since.is_some_and(|since| commit.time >= since)
            && !commit.pulls.iter().any(|pull| through.contains(pull))
            && !landed.contains(commit.sha.as_str())
    };
    let commits = &read.commits;
    let mut commits_outside: Vec<OutsideCommit> = commits.iter().filter(outside).map(OutsideCommit::of).collect();
    commits_outside.sort_by_key(|c| std::cmp::Reverse(c.time));
    // The pull requests main holds, whichever commit and however old, and its commits.
    let held: BTreeSet<u64> = commits.iter().flat_map(|commit| commit.pulls.iter().copied()).collect();
    let on_main: BTreeSet<&str> = commits.iter().map(|commit| commit.sha.as_str()).collect();
    let mut unreachable = Vec::new();
    for work in works {
        let Some((by, at)) = &work.merged else {
            continue;
        };
        if matches!(by, MergedBy::Engine) && work.landed.as_deref().is_some_and(|commit| on_main.contains(commit)) {
            continue;
        }
        let (pull, by, why): (Option<u64>, By, Option<String>) = match by {
            MergedBy::Engine => (work.pull, By::Engine, None),
            MergedBy::Outside { pull, why } => (Some(*pull), By::Outside, why.clone()),
        };
        for pull in pull.into_iter().filter(|pull| !held.contains(pull)) {
            unreachable.push(UnreachableMerge {
                work: work.work,
                item: work.item,
                at: *at,
                pull,
                by,
                why: why.clone(),
            });
        }
    }
    unreachable.sort_by(|a, b| b.at.cmp(&a.at).then(a.work.cmp(&b.work)).then(a.pull.cmp(&b.pull)));
    let mut not_by: Vec<NotByCommit> = (read.not_by.iter())
        .filter(|commit| since.is_some_and(|since| commit.time >= since))
        .map(NotByCommit::of)
        .collect();
    not_by.sort_by(|a, b| b.time.cmp(&a.time).then(a.sha.cmp(&b.sha)));
    Reading {
        cannot: None,
        since,
        untold,
        commits: commits_outside,
        unreachable,
        not_by,
    }
}

fn cannot(why: Cannot) -> Reading {
    Reading {
        cannot: Some(why),
        since: None,
        untold: Vec::new(),
        commits: Vec::new(),
        unreachable: Vec::new(),
        not_by: Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use work::Time;

    use super::*;

    /// The line of these first-parent commits, with no commit by another than the installation's identity.
    fn lined(commits: Vec<MainCommit>) -> Line {
        Line::Read(driver::main_line::Read {
            commits,
            not_by: Vec::new(),
        })
    }

    fn commit(sha: &str, time: u64, pulls: &[u64]) -> MainCommit {
        MainCommit {
            sha: sha.to_string(),
            time,
            author: "Ada".to_string(),
            subject: format!("Commit {sha}"),
            pulls: pulls.to_vec(),
        }
    }

    fn engine(work: u64, added: u64, pull: Option<u64>, at: u64) -> Work {
        Work {
            work,
            item: work + 100,
            added,
            pull,
            merged: Some((MergedBy::Engine, at)),
            landed: None,
        }
    }

    fn outside_work(work: u64, added: u64, pull: u64, at: u64) -> Work {
        Work {
            work,
            item: work + 100,
            added,
            pull: Some(pull),
            merged: Some((
                MergedBy::Outside {
                    pull,
                    why: Some("in a session".to_string()),
                },
                at,
            )),
            landed: None,
        }
    }

    fn shas(reading: &Reading) -> Vec<&str> {
        reading.commits.iter().map(|c| c.sha.as_str()).collect()
    }

    // A commit whose pull request is a pull request of a work the engine merged came in through the flow; one with none,
    // with another's, with the pull request of a work ended as merged outside the engine, or of a work that was
    // cancelled or goes on, did not; and what a commit's message says of its work decides nothing. Well under a second:
    // no repository, no database.
    #[test]
    fn a_commit_came_in_through_the_flow_only_by_the_pull_request_of_a_work_the_engine_merged() {
        let works = [
            engine(1, 10, Some(5), 100),
            outside_work(2, 10, 6, 100),
            Work {
                work: 3,
                item: 103,
                added: 10,
                pull: Some(7),
                merged: None,
                landed: None,
            },
        ];
        let line = lined(vec![
            commit("through", 50, &[5]),
            commit("by-hand", 60, &[8]),
            commit("pushed", 70, &[]),
            commit("ended-outside", 80, &[6]),
            commit("not-merged", 90, &[7]),
            // A commit whose message holds the lines the engine writes is told by its pull request alone.
            MainCommit {
                subject: "Fix it\n\nItem: 101\nWork: W1".to_string(),
                ..commit("forged", 95, &[])
            },
        ]);
        let reading = read(&line, &works);
        assert_eq!(reading.cannot, None);
        assert_eq!(
            shas(&reading),
            ["forged", "not-merged", "ended-outside", "pushed", "by-hand"],
            "the latest first, the engine's alone left out"
        );
    }

    // A rebase merge puts several commits on main, each with the pull request: all are through the flow, with no
    // count of them. A commit of two pull requests is through the flow where either is. Well under a second.
    #[test]
    fn a_rebase_of_three_commits_is_all_through_the_flow_and_so_is_a_commit_of_two_pull_requests() {
        let works = [engine(1, 10, Some(5), 100), engine(2, 10, Some(9), 100)];
        let line = lined(vec![
            commit("a", 50, &[5]),
            commit("b", 51, &[5]),
            commit("c", 52, &[5]),
            commit("both", 53, &[3, 9]),
        ]);
        assert_eq!(read(&line, &works).commits, Vec::new());
    }

    // Commits are counted from the project's first work where the engine kept a pull request for every merge, so that the
    // history before the engine took the project is not counted.
    #[test]
    fn commits_before_the_first_work_are_not_counted() {
        let works = [engine(1, 100, Some(5), 200)];
        let line = lined(vec![commit("old", 99, &[]), commit("new", 100, &[])]);
        let reading = read(&line, &works);
        assert_eq!(reading.since, Some(100));
        assert_eq!(shas(&reading), ["new"]);
    }

    // A work the engine merged and kept no pull request for cannot have its commit told, so that commits are counted only
    // after the latest of those merged, and the work is named, not left out and not counted as unreachable.
    #[test]
    fn a_merged_work_with_no_pull_request_moves_the_time_commits_are_counted_from_and_is_named() {
        let works = [
            engine(1, 10, None, 500),
            engine(2, 20, None, 300),
            engine(3, 400, Some(5), 600),
        ];
        let line = lined(vec![
            commit("its-own-commit", 499, &[]),
            commit("after", 500, &[]),
            commit("flow", 650, &[5]),
        ]);
        let reading = read(&line, &works);
        assert_eq!(reading.since, Some(500));
        assert_eq!(shas(&reading), ["after"]);
        assert_eq!(
            reading.untold,
            [
                Untold {
                    work: 1,
                    item: 101,
                    at: 500
                },
                Untold {
                    work: 2,
                    item: 102,
                    at: 300
                }
            ]
        );
        assert_eq!(
            reading.unreachable,
            Vec::new(),
            "a work with no pull request is no unreachable merge"
        );
    }

    // The commit the engine's merge of a work landed is through the flow though the host ties it to no pull request, as it
    // need not tie a commit the engine pushed to main itself, and the work's merge is held by main where main holds that
    // commit. Fails where a pull request alone tells the flow's commits. Well under a second.
    #[test]
    fn the_commit_the_engines_merge_landed_is_through_the_flow_though_no_pull_request_is_tied_to_it() {
        let works = [
            Work {
                landed: Some("landed".to_string()),
                ..engine(1, 10, Some(5), 100)
            },
            engine(2, 10, Some(6), 100),
        ];
        let line = lined(vec![commit("landed", 50, &[]), commit("other", 60, &[])]);
        let reading = read(&line, &works);
        assert_eq!(shas(&reading), ["other"]);
        assert_eq!(
            reading.unreachable,
            [UnreachableMerge {
                work: 2,
                item: 102,
                at: 100,
                pull: 6,
                by: By::Engine,
                why: None
            }]
        );
    }

    // A commit main holds that is not by the installation's identity is said where it came into main from the time
    // commits are counted from, the latest first, with who wrote and who committed it, whatever pull request it came in
    // by; one that came in before that time is not. Fails where one is left out for coming in through the flow, or where
    // the history before is said. Well under a second.
    #[test]
    fn a_commit_not_by_the_identity_is_said_from_the_time_commits_are_counted_from() {
        let works = [engine(1, 100, Some(5), 200)];
        let by = |sha: &str, time: u64| NotByIdentity {
            sha: sha.to_string(),
            time,
            author: "Ada <ada@example.org>".to_string(),
            committer: "GitHub <noreply@github.com>".to_string(),
            subject: format!("Commit {sha}"),
        };
        let line = Line::Read(driver::main_line::Read {
            commits: vec![commit("through", 150, &[5])],
            not_by: vec![by("before", 99), by("through", 150), by("later", 160)],
        });
        let reading = read(&line, &works);
        assert_eq!(shas(&reading), Vec::<&str>::new());
        let said: Vec<&str> = reading.not_by.iter().map(|c| c.sha.as_str()).collect();
        assert_eq!(said, ["later", "through"]);
        assert_eq!(reading.not_by[0], NotByCommit::of(&by("later", 160)));
    }

    // A project with no work has no time to count from: nothing is counted, and no commit is called outside.
    #[test]
    fn a_project_with_no_work_counts_no_commit() {
        let reading = read(&lined(vec![commit("a", 1, &[])]), &[]);
        assert_eq!((reading.since, reading.commits), (None, Vec::new()));
    }

    // A work recorded as merged, by the engine or outside it, whose pull request no commit of main came in by is listed,
    // with who recorded it and what they said; one whose pull request main holds, at whatever time, is not. Well under a
    // second.
    #[test]
    fn a_merge_whose_pull_request_main_does_not_hold_is_listed_with_who_recorded_it() {
        let works = [
            engine(1, 10, Some(5), 100),
            engine(2, 10, Some(6), 300),
            outside_work(3, 10, 7, 200),
            outside_work(4, 10, 8, 400),
        ];
        let line = lined(vec![commit("a", 1, &[5]), commit("b", 2, &[8])]);
        let reading = read(&line, &works);
        assert_eq!(
            reading.unreachable,
            [
                UnreachableMerge {
                    work: 2,
                    item: 102,
                    at: 300,
                    pull: 6,
                    by: By::Engine,
                    why: None
                },
                UnreachableMerge {
                    work: 3,
                    item: 103,
                    at: 200,
                    pull: 7,
                    by: By::Outside,
                    why: Some("in a session".to_string())
                },
            ]
        );
    }

    // What cannot be read is said with why, and nothing is counted: not as none outside, and not as none unreachable.
    #[test]
    fn a_line_that_cannot_be_read_or_a_host_with_no_pull_requests_is_said_and_counts_nothing() {
        let works = [engine(1, 10, Some(5), 100)];
        let unreadable = read(
            &Line::Unreadable {
                since: Time(7),
                why: "git failed".to_string(),
            },
            &works,
        );
        assert_eq!(
            unreadable.cannot,
            Some(Cannot::Unreadable {
                since: 7,
                why: "git failed".to_string()
            })
        );
        assert_eq!((unreadable.commits, unreadable.unreachable), (Vec::new(), Vec::new()));
        let without = read(&Line::Without, &works);
        assert_eq!(without.cannot, Some(Cannot::Without));
        assert_eq!((without.commits, without.unreachable), (Vec::new(), Vec::new()));
    }
}
