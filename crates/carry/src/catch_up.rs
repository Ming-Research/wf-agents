//! The work's branch takes the latest main in as the first run of each cell that takes main in starts, so that no agent
//! begins on an old picture of main. Main is merged as a commit of the engine's. As a later run of the cell starts, main
//! is only tried: each merge makes the project's checks build again all that main changed, so main that merges without a
//! conflict is left out, which the run is told. A conflict with what other works merged is met while the work is being
//! done, not first at the check before its merge: found without changing anything as any of these runs starts, it
//! leaves the branch as it is and is given as the files in conflict, for the agent to merge itself;
//! a worktree with changes to its files not committed, or a merge under way, is left as it is, since a merge could lose
//! them. The run's merge is made with words that name the run, so that a head that is this run's merge of this main,
//! made before the engine stopped, is what the run took in. What came of it is kept beside the run's rounds, once for the run, so
//! that it is done once and every round of the run that is given its task is told the same.

use std::path::{Path, PathBuf};

use decide::RunId;
use serde::{Deserialize, Serialize};
use store::WorkNumber;

use crate::agents::ROUNDS;
use crate::commit_lines::Whose;
use crate::git::{self, Place};
use crate::programs::Git;
use crate::settings::Project;

/// What came of taking main in as a run started.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CaughtUp {
    /// The name of the main branch.
    pub name: String,
    pub outcome: Outcome,
}

impl CaughtUp {
    /// What the rounds of the run are told of it; nothing where the branch held main already.
    pub fn told(&self) -> Option<context::Main> {
        let name = self.name.clone();
        Some(match &self.outcome {
            Outcome::Holds { .. } => return None,
            Outcome::TookIn { main, merge, set_aside } => context::Main::TookIn {
                name,
                main: main.clone(),
                merge: merge.clone(),
                set_aside: set_aside.clone(),
            },
            Outcome::LeftOut { main } => context::Main::LeftOut {
                name,
                main: main.clone(),
            },
            Outcome::Conflict { main, files } => context::Main::Conflict {
                name,
                main: main.clone(),
                files: files.clone(),
            },
            // What the worktree holds is told as the files of its changes, each line of git's status short of the
            // two letters of its state and the space after them.
            Outcome::Uncommitted { main, changes, merging } => context::Main::Uncommitted {
                name,
                main: main.clone(),
                files: (changes.lines())
                    // default: a status line shorter than its two letters and a space is shown whole as the file name,
                    // which only adds text.
                    .map(|line| line.get(3..).unwrap_or(line).trim().to_string())
                    .collect(),
                merging: *merging,
            },
            // Why is for whoever runs the engine.
            Outcome::Failed { .. } => context::Main::Failed { name },
        })
    }
}

/// What taking main in did.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "outcome", rename_all = "snake_case")]
pub enum Outcome {
    /// The branch held main's head at this commit already: nothing was to be taken in.
    Holds { main: String },
    /// Main's head at `main` was merged into the branch as the commit `merge`, after the engine moved the files of the
    /// worktree no commit holds that stood where the merge writes a file out of it: `set_aside` is where each now
    /// stands, none where it moved none. A record that has none of it reads as none.
    TookIn {
        main: String,
        merge: String,
        #[serde(default)]
        set_aside: Vec<String>,
    },
    /// Main's head at `main` merges into the branch without a conflict and was left out, an earlier run of the cell
    /// having taken main in: nothing was taken in.
    LeftOut { main: String },
    /// Main's head at `main` does not merge into the branch without a conflict in these files: nothing was taken in.
    Conflict { main: String, files: Vec<String> },
    /// The worktree holds these changes to its files not committed, or a merge under way where `merging` says so,
    /// which taking main's head at `main` in could lose: nothing was taken in.
    Uncommitted {
        main: String,
        changes: String,
        #[serde(default)]
        merging: bool,
    },
    /// Main could not be taken in, for this reason.
    Failed { why: String },
}

/// Where what came of taking main in as the run started is kept.
pub(crate) fn kept_at(data: &Path, work: WorkNumber, run: RunId) -> PathBuf {
    data.join(ROUNDS)
        .join(work.0.to_string())
        .join(format!("{}.main.json", run.0))
}

/// The words a run's merge of main is made with, as the project's `commits` says.
fn taking_in(project: &Project, main: &str, run: RunId, whose: Whose) -> String {
    let run = run.0.to_string();
    let slots = [("main", project.main.as_str()), ("head", main), ("run", &run)];
    whose.ending(&project.commits, &flow::agents::fill(&project.commits.run, &slots))
}

/// Takes main's head, as the reference `main` holds it, into the work's branch in its worktree as the run starts, and
/// says what came of it; where the run is not the `first` of its cell, main that merges without a conflict is left out.
/// Refused, as every act is, where the repository's configuration names a program git could run.
pub(crate) async fn take_in(
    project: &Project,
    place: &Place,
    main: &str,
    (run, first): (RunId, bool),
    whose: Whose,
) -> CaughtUp {
    let outcome = match tried(project, place, main, (run, first), whose).await {
        Ok(outcome) => outcome,
        Err(why) => Outcome::Failed { why },
    };
    CaughtUp {
        name: project.main.clone(),
        outcome,
    }
}

async fn tried(
    project: &Project,
    place: &Place,
    main: &str,
    (run, first): (RunId, bool),
    whose: Whose,
) -> Result<Outcome, String> {
    let dir = git::worktree(place)?;
    git::configuration(project, place).await?;
    if let Some(off) = git::on_branch(place).await? {
        // Only the engine's log and the run's record hold this: no round is told why.
        return Err(format!(
            "the worktree {} is on {}, not on the work's branch {}: taking main in commits on that branch",
            off.dir, off.at, off.branch
        ));
    }
    let repo = &project.repo;
    // Main's head and the branch's, read in one start of git.
    let (main, head) = git::two(repo, main, &place.reference()).await?;
    let changes = git::uncommitted(&dir).await?;
    let merging = git::merging(&dir).await?;
    if merging || !changes.is_empty() {
        return Ok(Outcome::Uncommitted { main, changes, merging });
    }
    let message = taking_in(project, &main, run, whose);
    if git::said(Git::Read, repo, &["merge-base", "--is-ancestor", &main, &head])
        .await?
        .ok
    {
        // This run's merge, made before the engine stopped and before what came of it was kept.
        if let Some((merge, _)) = git::merged_as(&dir, &main, &message).await? {
            let set_aside = git::set_aside_for(&dir, &main)?;
            return Ok(Outcome::TookIn { main, merge, set_aside });
        }
        return Ok(Outcome::Holds { main });
    }
    if let Some(conflict) = git::conflicts(project, &main, &head).await? {
        let files = conflict.files.lines().map(str::to_string).collect();
        return Ok(Outcome::Conflict { main, files });
    }
    if !first {
        return Ok(Outcome::LeftOut { main });
    }
    let merge = git::merge_as(&dir, &main, &message, &project.identity.get()).await?;
    let set_aside = git::set_aside_for(&dir, &main)?;
    Ok(Outcome::TookIn { main, merge, set_aside })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::git::tests::{Repo, commit, run};

    #[test]
    fn changes_not_committed_are_told_as_their_files_and_a_failure_without_why() {
        let caught = |outcome| CaughtUp {
            name: "main".to_string(),
            outcome,
        };
        let left = caught(Outcome::Uncommitted {
            main: "beef".to_string(),
            changes: " M a.rs\n?? b.rs".to_string(),
            merging: false,
        });
        let told = context::Main::Uncommitted {
            name: "main".to_string(),
            main: "beef".to_string(),
            files: vec!["a.rs".to_string(), "b.rs".to_string()],
            merging: false,
        };
        assert_eq!(left.told(), Some(told));
        let failed = caught(Outcome::Failed {
            why: "the network is down".to_string(),
        });
        let name = "main".to_string();
        assert_eq!(failed.told(), Some(context::Main::Failed { name }));
        assert_eq!(
            caught(Outcome::Holds {
                main: "beef".to_string()
            })
            .told(),
            None
        );
    }

    const WORK: WorkNumber = WorkNumber(1);

    /// The item and the work whose commits these are.
    const WHOSE: Whose = Whose {
        item: store::ItemNumber(36),
        work: WORK,
    };
    const RUN: RunId = RunId(7);

    /// A started work whose last commit rewrote `greeting.txt`, with main then given a commit of `file`; gives the
    /// repository, the work's place and main's new head.
    async fn moved(file: &str) -> (Repo, Place, String) {
        let repo = Repo::new("true");
        let started = git::start(&repo.project, &repo.place(WORK), "main", "main", ())
            .await
            .unwrap();
        commit(&started.place.dir, "greeting.txt", "Hello, you.\n");
        let main = commit(&repo.project.repo, file, "Good day.\n");
        (repo, started.place, main)
    }

    #[tokio::test]
    async fn main_that_merges_cleanly_is_taken_in_and_what_it_changed_is_what_the_merge_shows() {
        let (repo, place, main) = moved("other.txt").await;
        let caught = take_in(&repo.project, &place, "refs/heads/main", (RUN, true), WHOSE).await;
        assert_eq!(caught.name, "main");
        let Outcome::TookIn { main: took, merge, .. } = caught.outcome else {
            panic!("{caught:?}");
        };
        assert_eq!(took, main);
        // What the merge changed is what the command the message gives shows.
        let changed = run(&place.dir, &["diff", "--name-only", &format!("{merge}^1"), &merge]);
        assert_eq!(changed, "other.txt");
        assert_eq!(
            run(&place.dir, &["rev-parse", "HEAD"]),
            merge,
            "the branch is at the merge"
        );
        let parents = run(&place.dir, &["rev-list", "--parents", "-n", "1", "HEAD"]);
        assert_eq!(parents.split(' ').nth(2), Some(main.as_str()), "it merges main's head");
        // Taken in again by a later run, main is held, and nothing more is merged.
        let again = take_in(&repo.project, &place, "refs/heads/main", (RunId(8), true), WHOSE).await;
        assert_eq!(again.outcome, Outcome::Holds { main });
        assert_eq!(run(&place.dir, &["rev-parse", "HEAD"]), merge);
    }

    // As a later run of a cell starts, main that merges without a conflict is left out: the branch stays where it is and
    // the run is told so. One that conflicts is told as such, as at the first run. Fails where a later run merges main,
    // or no longer meets a conflict.
    #[tokio::test]
    async fn a_later_run_leaves_main_out_unless_it_conflicts_and_is_told_which() {
        let (repo, place, main) = moved("other.txt").await;
        let head = run(&place.dir, &["rev-parse", "HEAD"]);
        let later = (RunId(8), false);
        let caught = take_in(&repo.project, &place, "refs/heads/main", later, WHOSE).await;
        assert_eq!(caught.outcome, Outcome::LeftOut { main: main.clone() });
        let name = "main".to_string();
        assert_eq!(caught.told(), Some(context::Main::LeftOut { name, main }));
        assert_eq!(run(&place.dir, &["rev-parse", "HEAD"]), head, "the branch moved");
        let main = commit(&repo.project.repo, "greeting.txt", "Good day.\n");
        let caught = take_in(&repo.project, &place, "refs/heads/main", later, WHOSE).await;
        let files = vec!["greeting.txt".to_string()];
        assert_eq!(caught.outcome, Outcome::Conflict { main, files });
        assert_eq!(run(&place.dir, &["rev-parse", "HEAD"]), head, "the branch moved");
    }

    #[tokio::test]
    async fn main_taken_in_by_a_branch_with_no_commit_of_its_own_is_a_merge_commit_and_not_a_move_forward() {
        let repo = Repo::new("true");
        let started = git::start(&repo.project, &repo.place(WORK), "main", "main", ())
            .await
            .unwrap();
        let main = commit(&repo.project.repo, "other.txt", "Good day.\n");
        let caught = take_in(&repo.project, &started.place, "refs/heads/main", (RUN, true), WHOSE).await;
        let Outcome::TookIn { merge, .. } = caught.outcome else {
            panic!("{caught:?}");
        };
        let parents = run(&started.place.dir, &["rev-list", "--parents", "-n", "1", &merge]);
        assert_eq!(parents.split(' ').count(), 3, "a commit with two parents: {parents}");
        assert_ne!(merge, main, "not main's own commit");
    }

    // A file git does not track at a path main adds is no commit's: it is moved out of the worktree as it is, main is
    // merged, and the run is told where the file now stands, again where it is given again after the engine stopped.
    #[tokio::test]
    async fn an_untracked_file_at_a_path_main_adds_is_set_aside_and_the_run_is_told_where_it_stands() {
        let (repo, place, main) = moved("weather.txt").await;
        std::fs::write(place.dir.join("weather.txt"), "Mine.\n").unwrap();
        let caught = take_in(&repo.project, &place, "refs/heads/main", (RUN, true), WHOSE).await;
        let Outcome::TookIn { merge, set_aside, .. } = caught.outcome.clone() else {
            panic!("{caught:?}");
        };
        let [kept] = set_aside.as_slice() else {
            panic!("{set_aside:?}");
        };
        assert!(kept.ends_with("weather.txt"), "{kept}");
        assert_eq!(std::fs::read_to_string(kept).unwrap(), "Mine.\n", "kept as it was");
        let said = std::fs::read_to_string(place.dir.join("weather.txt"));
        assert_eq!(
            said.as_deref().ok(),
            Some("Good day.\n"),
            "the worktree holds main's file"
        );
        let told = context::Main::TookIn {
            name: "main".to_string(),
            main: main.clone(),
            merge,
            set_aside: set_aside.clone(),
        };
        assert_eq!(caught.told(), Some(told));
        let again = take_in(&repo.project, &place, "refs/heads/main", (RUN, true), WHOSE).await;
        assert_eq!(again.outcome, caught.outcome, "said again as the run starts again");
        let later = take_in(&repo.project, &place, "refs/heads/main", (RunId(8), true), WHOSE).await;
        assert_eq!(
            later.outcome,
            Outcome::Holds { main },
            "another run is told of no merge of its own"
        );
    }

    // The engine stopped after it moved a file out of the worktree and before it merged: the run start, made again, finds
    // the path free, merges, and still tells where the file stands, in the directory it was first moved to.
    #[tokio::test]
    async fn a_file_moved_before_the_engine_stopped_is_told_where_it_stands_as_the_run_starts_again() {
        let (repo, place, main) = moved("weather.txt").await;
        std::fs::write(place.dir.join("weather.txt"), "Mine.\n").unwrap();
        git::set_aside(&place.dir, &main).await.unwrap();
        assert!(!place.dir.join("weather.txt").exists(), "the file was moved");
        let caught = take_in(&repo.project, &place, "refs/heads/main", (RUN, true), WHOSE).await;
        let Outcome::TookIn { set_aside, .. } = caught.outcome else {
            panic!("{caught:?}");
        };
        let [kept] = set_aside.as_slice() else {
            panic!("{set_aside:?}");
        };
        assert!(kept.ends_with(&format!("{main}/weather.txt")), "{kept}");
        assert_eq!(std::fs::read_to_string(kept).unwrap(), "Mine.\n", "kept as it was");
        let said = std::fs::read_to_string(place.dir.join("weather.txt"));
        assert_eq!(
            said.as_deref().ok(),
            Some("Good day.\n"),
            "main's file is in the worktree"
        );
    }

    // A change not committed stops the merge before anything is moved: the file at the path main adds stays where it
    // is, and the run is told the change.
    #[tokio::test]
    async fn a_file_at_a_path_main_adds_beside_a_change_not_committed_is_not_moved() {
        let (repo, place, main) = moved("weather.txt").await;
        std::fs::write(place.dir.join("weather.txt"), "Mine.\n").unwrap();
        std::fs::write(place.dir.join("greeting.txt"), "Hello, all.\n").unwrap();
        let caught = take_in(&repo.project, &place, "refs/heads/main", (RUN, true), WHOSE).await;
        let Outcome::Uncommitted {
            main: at,
            changes,
            merging: false,
        } = caught.outcome
        else {
            panic!("{caught:?}");
        };
        assert_eq!(at, main);
        assert!(changes.contains("greeting.txt"), "{changes}");
        let kept = std::fs::read_to_string(place.dir.join("weather.txt"));
        assert_eq!(kept.as_deref().ok(), Some("Mine.\n"), "the file is where it was");
        assert!(
            git::set_aside_for(&place.dir, &main)
                .expect("the aside directory is read")
                .is_empty(),
            "nothing was moved"
        );
    }

    #[test]
    fn a_record_of_main_taken_in_that_says_nothing_of_files_set_aside_reads_as_none() {
        let kept = r#"{"name":"main","outcome":{"outcome":"took_in","main":"beef","merge":"c0ffee"}}"#;
        let read: CaughtUp = serde_json::from_str(kept).unwrap();
        let took = Outcome::TookIn {
            main: "beef".to_string(),
            merge: "c0ffee".to_string(),
            set_aside: Vec::new(),
        };
        assert_eq!(read.outcome, took);
    }

    #[tokio::test]
    async fn a_merge_this_run_made_before_the_engine_stopped_is_what_it_took_in() {
        let (repo, place, main) = moved("other.txt").await;
        // The engine stopped after the merge, before what came of it was kept.
        let merge = git::merge_as(
            &place.dir,
            &main,
            &taking_in(&repo.project, &main, RUN, WHOSE),
            &repo.project.identity.get(),
        )
        .await
        .unwrap();
        let caught = take_in(&repo.project, &place, "refs/heads/main", (RUN, true), WHOSE).await;
        let took = Outcome::TookIn {
            main: main.clone(),
            merge,
            set_aside: Vec::new(),
        };
        assert_eq!(caught.outcome, took);
        // Another run finds main held: the merge is not its own.
        let later = take_in(&repo.project, &place, "refs/heads/main", (RunId(8), true), WHOSE).await;
        assert_eq!(later.outcome, Outcome::Holds { main });
    }

    // After a run took main in, the check judges the commit that lands the branch as the run left it: main's head its
    // first parent, the run's merge its second, its tree the run's merge's, which brings only main's code over the commit
    // the review saw; the branch is left as it was.
    #[tokio::test]
    async fn the_check_before_the_merge_lands_the_branch_a_run_took_main_into_as_it_is() {
        let (repo, place, main) = moved("other.txt").await;
        let caught = take_in(&repo.project, &place, "refs/heads/main", (RUN, true), WHOSE).await;
        let Outcome::TookIn { merge, .. } = caught.outcome else {
            panic!("{caught:?}");
        };
        let host = repo.local();
        let branch = crate::host::Branch {
            work: WORK,
            item: store::ItemNumber(36),
            title: "Greet the user",
            about: "",
            place: &place,
            continues: None,
            batch: false,
        };
        let lock = tokio::sync::Mutex::new(());
        let mut stop = crate::held::Stop::never();
        // The review saw the work's own commit, under the run's merge.
        let built = run(&place.dir, &["rev-parse", &format!("{merge}^1")]);
        // The project's declaration gives the acts its design tree, `design/`, and protects nothing.
        let protecting = crate::acts::Protecting {
            tree: "design/".to_string(),
            ..crate::acts::Protecting::default()
        };
        let work = work::Work::default();
        let reading = crate::branch::Reading {
            tree: "design/".to_string(),
            main: "refs/heads/main".to_string(),
            paths: Default::default(),
            identity: Default::default(),
        };
        let mut looking = crate::branch::Looking::head_only(reading, Some(&built));
        let seen = [Some(built.clone())];
        let tree = crate::acts::words().tree;
        let mut gate = crate::acts::Gate {
            branch: &mut looking,
            wrote: &|_, _| {},
            reviewed: Some(&seen),
            judged: None,
            protecting: &protecting,
            work: &work,
            holds: false,
            tree: &tree,
        };
        let checked = crate::acts::check(
            &repo.project,
            &host,
            &branch,
            &lock,
            (
                crate::host::Asking::Round(RunId(1), 1),
                work::Time(1_765_000_000_000),
                &mut stop,
                &|_, _| false,
            ),
            &crate::acts::words().check,
            &mut gate,
            None,
        )
        .await
        .expect("the work is checked")
        .expect("nothing stopped it");
        assert_eq!(
            checked.failed, None,
            "the run's merge brings only main's code, over the commit the review saw"
        );
        let parents = run(&place.dir, &["rev-list", "--parents", "-n", "1", &checked.commit]);
        assert_eq!(parents, format!("{} {main} {merge}", checked.commit));
        let tree = |commit: &str| run(&place.dir, &["rev-parse", &format!("{commit}^{{tree}}")]);
        assert_eq!(tree(&checked.commit), tree(&merge));
        assert_eq!(
            run(&place.dir, &["rev-parse", &place.reference()]),
            merge,
            "the branch is as it was"
        );
    }

    #[tokio::test]
    async fn a_file_git_does_not_track_holds_nothing_back_and_a_merge_under_way_is_said() {
        let (repo, place, _) = moved("other.txt").await;
        std::fs::write(place.dir.join("build.out"), "made\n").unwrap();
        let caught = take_in(&repo.project, &place, "refs/heads/main", (RUN, true), WHOSE).await;
        assert!(matches!(caught.outcome, Outcome::TookIn { .. }), "{caught:?}");
        let (repo, place, main) = moved("greeting.txt").await;
        let merging = std::process::Command::new("git")
            .arg("-C")
            .arg(&place.dir)
            .args(["merge", "--no-edit", &main])
            .output()
            .expect("git runs");
        assert!(!merging.status.success(), "the merge meets the conflict");
        let caught = take_in(&repo.project, &place, "refs/heads/main", (RUN, true), WHOSE).await;
        let Outcome::Uncommitted { merging, .. } = caught.outcome else {
            panic!("{caught:?}");
        };
        assert!(merging, "a merge under way is said");
    }

    #[tokio::test]
    async fn main_in_conflict_is_given_as_its_files_and_the_branch_is_left_as_it_was() {
        let (repo, place, main) = moved("greeting.txt").await;
        let head = run(&place.dir, &["rev-parse", "HEAD"]);
        let caught = take_in(&repo.project, &place, "refs/heads/main", (RUN, true), WHOSE).await;
        assert_eq!(
            caught.outcome,
            Outcome::Conflict {
                main,
                files: vec!["greeting.txt".to_string()]
            }
        );
        assert_eq!(run(&place.dir, &["rev-parse", "HEAD"]), head);
        assert_eq!(
            run(&place.dir, &["status", "--porcelain"]),
            "",
            "nothing is left in the worktree"
        );
    }

    /// A started work and main that each added a line at the top of `log.md`, and, where `clash` says so, each wrote
    /// `greeting.txt` its own way. Since the work started, main's `.gitattributes` has `log.md` merged by `union`; the
    /// owner's checkout stands on the commit the work started from, which has no attributes, as the work's worktree
    /// does. Gives the repository, the work's place, its head and main's.
    async fn each_added_a_line(clash: bool) -> (Repo, Place, String, String) {
        let repo = Repo::new("true");
        let checkout = repo.project.repo.clone();
        let before = commit(&checkout, "log.md", "Old.\n");
        let started = git::start(&repo.project, &repo.place(WORK), "main", "main", ())
            .await
            .unwrap();
        let dir = started.place.dir.clone();
        commit(&checkout, ".gitattributes", "log.md merge=union\n");
        let mut main = commit(&checkout, "log.md", "Main.\nOld.\n");
        let mut head = commit(&dir, "log.md", "Work.\nOld.\n");
        if clash {
            main = commit(&checkout, "greeting.txt", "Hello from main.\n");
            head = commit(&dir, "greeting.txt", "Hello, you.\n");
        }
        run(&checkout, &["checkout", "-q", "--detach", &before]);
        (repo, started.place, head, main)
    }

    // Main merges by its own attributes, whatever commit the owner's checkout and the work's worktree stand on: the two
    // lines added at the top of the file main merges by `union` are no conflict, and main's head is taken in with both.
    #[tokio::test]
    async fn main_merges_by_its_own_attributes_not_those_of_the_checkout_or_the_worktree() {
        let (repo, place, head, main) = each_added_a_line(false).await;
        assert_eq!(git::conflicts(&repo.project, &main, &head).await, Ok(None));
        let caught = take_in(&repo.project, &place, "refs/heads/main", (RUN, true), WHOSE).await;
        let Outcome::TookIn { main: took, merge, .. } = caught.outcome else {
            panic!("{caught:?}");
        };
        assert_eq!(took, main);
        let log = run(&place.dir, &["show", &format!("{merge}:log.md")]);
        assert_eq!(log, "Work.\nMain.\nOld.", "both lines are kept");
    }

    // What a landing is made of holds the same order as the work taking main in: of a file merged by `union`, the work's
    // lines stand above those main already holds, the work being the later of the two.
    #[tokio::test]
    async fn the_merge_a_landing_is_made_of_puts_the_works_lines_above_mains() {
        let (repo, _, head, main) = each_added_a_line(false).await;
        let git::Merged::Clean(tree) = git::merge_of(&repo.project, &main, &head).await.unwrap() else {
            panic!("the two lines are no conflict");
        };
        let log = run(&repo.project.repo, &["show", &format!("{tree}:log.md")]);
        assert_eq!(log, "Work.\nMain.\nOld.");
    }

    // Main's attributes merge only the files they name: a file both sides wrote, which they do not name, is still in
    // conflict, and is the only file said to be.
    #[tokio::test]
    async fn a_file_mains_attributes_do_not_name_is_still_in_conflict() {
        let (repo, place, head, main) = each_added_a_line(true).await;
        let conflict = git::conflicts(&repo.project, &main, &head).await.unwrap();
        assert_eq!(conflict.map(|c| c.files), Some("greeting.txt".to_string()));
        let caught = take_in(&repo.project, &place, "refs/heads/main", (RUN, true), WHOSE).await;
        let files = vec!["greeting.txt".to_string()];
        assert_eq!(caught.outcome, Outcome::Conflict { main, files });
        assert_eq!(run(&place.dir, &["rev-parse", "HEAD"]), head, "nothing is taken in");
    }

    #[tokio::test]
    async fn a_worktree_with_changes_not_committed_is_left_as_it_is_and_says_them() {
        let (repo, place, main) = moved("other.txt").await;
        let head = run(&place.dir, &["rev-parse", "HEAD"]);
        std::fs::write(place.dir.join("greeting.txt"), "Hello, all.\n").unwrap();
        let caught = take_in(&repo.project, &place, "refs/heads/main", (RUN, true), WHOSE).await;
        let Outcome::Uncommitted {
            main: at,
            changes,
            merging: false,
        } = caught.outcome
        else {
            panic!("{caught:?}");
        };
        assert_eq!(at, main);
        assert!(changes.contains("greeting.txt"), "{changes}");
        assert_eq!(run(&place.dir, &["rev-parse", "HEAD"]), head);
        let text = std::fs::read_to_string(place.dir.join("greeting.txt")).unwrap();
        assert_eq!(text, "Hello, all.\n", "the change is kept");
    }

    #[tokio::test]
    async fn a_branch_that_holds_main_takes_nothing_in() {
        let repo = Repo::new("true");
        let started = git::start(&repo.project, &repo.place(WORK), "main", "main", ())
            .await
            .unwrap();
        commit(&started.place.dir, "greeting.txt", "Hello, you.\n");
        let main = run(&repo.project.repo, &["rev-parse", "main"]);
        let caught = take_in(&repo.project, &started.place, "refs/heads/main", (RUN, true), WHOSE).await;
        assert_eq!(caught.outcome, Outcome::Holds { main });
    }

    // The failure is said for the engine's own log and for what taking main in does, which is not the check: it commits
    // on the work's branch, so a worktree elsewhere is where it cannot.
    #[tokio::test]
    async fn a_worktree_off_the_works_branch_could_not_take_main_in_and_says_where_it_is() {
        let repo = Repo::new("true");
        let started = git::start(&repo.project, &repo.place(WORK), "main", "main", ())
            .await
            .unwrap();
        run(&started.place.dir, &["switch", "-q", "-c", "elsewhere"]);
        let caught = take_in(&repo.project, &started.place, "refs/heads/main", (RUN, true), WHOSE).await;
        let Outcome::Failed { why } = caught.outcome else {
            panic!("{caught:?}");
        };
        let (dir, branch) = (started.place.dir.display().to_string(), started.place.reference());
        assert_eq!(
            why,
            format!(
                "the worktree {dir} is on refs/heads/elsewhere, not on the work's branch {branch}: taking main in \
                 commits on that branch"
            )
        );
        assert!(!why.contains("the check"), "{why}");
    }

    #[tokio::test]
    async fn a_work_with_no_worktree_could_not_take_main_in_and_says_why() {
        let repo = Repo::new("true");
        let caught = take_in(&repo.project, &repo.place(WORK), "refs/heads/main", (RUN, true), WHOSE).await;
        let Outcome::Failed { why } = caught.outcome else {
            panic!("{caught:?}");
        };
        assert!(why.contains("the work has no worktree"), "{why}");
    }
}
