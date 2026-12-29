//! The work's head against a work's branch in a repository made for each test: which merges on top of it bring only
//! main's code, and what a round is given between two versions. Each test makes a repository of a few commits and
//! runs a few dozen git commands, in well under a second.

use decide::RunId;
use store::WorkNumber;

use super::*;
use crate::catch_up::{self, Outcome};
use crate::git::tests::{Repo, commit, run, two_of_main};
use crate::settings::Identity;

const WORK: WorkNumber = WorkNumber(1);

/// The item and the work whose commits these are.
const WHOSE: crate::commit_lines::Whose = crate::commit_lines::Whose {
    item: store::ItemNumber(36),
    work: WORK,
};

/// The words the flows give the command that shows a change in, as `agents/message/given.toml` does.
const COMMAND: &str = "`git diff {from} {to}`";

/// The reference that holds main's head in the tests' repository, its own main branch.
const MAIN: &str = "refs/heads/main";

/// Who a commit made to compare with is by.
fn identity() -> Identity {
    Identity {
        name: "Tests".to_string(),
        email: "tests@localhost".to_string(),
    }
}

/// The files that differ between the two commits.
fn differing(dir: &Path, from: &str, to: &str) -> String {
    run(dir, &["diff", "--name-only", from, to])
}

/// A started work whose branch has a commit of its own, and that commit.
async fn built() -> (Repo, Place, String) {
    let repo = Repo::new("true");
    let started = git::start(&repo.project, &repo.place(WORK), "main", "main", ())
        .await
        .unwrap();
    let built = commit(&started.place.dir, "farewell.txt", "Bye.\n");
    (repo, started.place, built)
}

/// The command that shows what the work itself changed between two heads, the main the later holds worked out first as
/// a round is given it.
async fn shown_between(dir: &Path, main: &str, was: &str, now: &str) -> Result<String, String> {
    let held = held(dir, main, now, &identity()).await?;
    between(dir, main, (was, now), (&held, COMMAND), &identity()).await
}

/// The content of the work's new version of its head after `last`, the branch's head read first as the read of the
/// branch reads it.
async fn read_branch(place: &Place, last: Option<&str>) -> Result<Option<String>, String> {
    let head = run(&place.dir, &["rev-parse", &place.reference()]);
    read(&place.dir, head, MAIN, last).await
}

/// The work's head as the branch now has it.
async fn work_head(place: &Place) -> String {
    let head = run(&place.dir, &["rev-parse", &place.reference()]);
    at(&place.dir, head, MAIN).await.expect("the head is read").0
}

/// The worktree's head, and its subject and author's address.
fn head_of(place: &Place) -> (String, String, String) {
    let line = run(&place.dir, &["log", "-1", "--format=%H%x00%s%x00%ae"]);
    let fields: Vec<&str> = line.split('\0').collect();
    (fields[0].to_string(), fields[1].to_string(), fields[2].to_string())
}

/// Merges main into the worktree as an agent would, by its own address and words.
fn agent_merges(place: &Place) -> std::process::Output {
    std::process::Command::new("git")
        .arg("-C")
        .arg(&place.dir)
        .args(["merge", "--no-ff", "-m", "Take main in", "main"])
        .output()
        .expect("git runs")
}

/// Resolves the merge under way in the worktree, the file in conflict given this text, and commits it.
fn resolve(place: &Place, file: &str, text: &str) {
    std::fs::write(place.dir.join(file), text).unwrap();
    run(&place.dir, &["add", file]);
    run(&place.dir, &["commit", "-q", "--no-edit"]);
}

// A branch as it starts holds no change of its own: its head is main's, and no version of the work's head is made
// until the work commits.
#[tokio::test]
async fn a_branch_with_no_commit_of_its_own_makes_no_version_until_the_work_commits() {
    let repo = Repo::new("true");
    let started = git::start(&repo.project, &repo.place(WORK), "main", "main", ())
        .await
        .unwrap();
    let place = started.place;
    assert_eq!(read_branch(&place, None).await.unwrap(), None);
    let built = commit(&place.dir, "farewell.txt", "Bye.\n");
    assert_eq!(read_branch(&place, None).await.unwrap(), Some(built.clone()));
    assert_eq!(
        read_branch(&place, Some(&built)).await.unwrap(),
        None,
        "nothing moved since"
    );
}

// The engine's merge of main as a run starts brings only main's code: the work's head stays its own commit, and main
// moving again and being taken in again keeps it there.
#[tokio::test]
async fn the_engines_merge_of_main_is_no_move_of_the_head() {
    let (repo, place, built) = built().await;
    for (file, round) in [("other.txt", 7), ("weather.txt", 8)] {
        commit(&repo.project.repo, file, "Good day.\n");
        let caught = catch_up::take_in(&repo.project, &place, MAIN, (RunId(round), true), WHOSE).await;
        assert!(matches!(caught.outcome, Outcome::TookIn { .. }), "{caught:?}");
        assert_eq!(work_head(&place).await, built);
        assert_eq!(read_branch(&place, Some(&built)).await.unwrap(), None);
    }
}

// A merge of main is judged by the attributes of the main it took in, not by those the worktree holds: with the
// worktree's `.gitattributes` emptied and not committed, the engine's merge of a line main added at the top of a file
// it merges by `union` still brings only main's code, and what the work changed since is shown without main's line.
#[tokio::test]
async fn a_merge_of_main_is_judged_by_mains_attributes_not_the_worktrees() {
    let repo = Repo::new("true");
    commit(&repo.project.repo, "log.md", "Old.\n");
    commit(&repo.project.repo, ".gitattributes", "log.md merge=union\n");
    let started = git::start(&repo.project, &repo.place(WORK), "main", "main", ())
        .await
        .unwrap();
    let place = started.place;
    let built = commit(&place.dir, "log.md", "Work.\nOld.\n");
    commit(&repo.project.repo, "log.md", "Main.\nOld.\n");
    let caught = catch_up::take_in(&repo.project, &place, MAIN, (RunId(7), true), WHOSE).await;
    assert!(matches!(caught.outcome, Outcome::TookIn { .. }), "{caught:?}");
    std::fs::write(place.dir.join(".gitattributes"), "").unwrap();
    assert_eq!(work_head(&place).await, built);
    let now = commit(&place.dir, "weather.txt", "Sunny.\n");
    let command = shown_between(&place.dir, MAIN, &built, &now).await.unwrap();
    let from = command
        .strip_prefix("`git diff ")
        .and_then(|rest| rest.strip_suffix(&format!(" {now}`")))
        .unwrap_or_else(|| panic!("{command}"));
    let shown = run(&place.dir, &["diff", "--name-only", from, &now]);
    assert_eq!(shown, "weather.txt", "{command}");
}

// An agent that amends the engine's merge of main keeps its address and its words, and slips its own change in as
// main's: known by its content, the merge is no longer one that brings only main's code, and the head moves to it.
#[tokio::test]
async fn an_amended_merge_of_the_engines_is_a_move_of_the_head() {
    let (repo, place, built) = built().await;
    commit(&repo.project.repo, "other.txt", "Good day.\n");
    let caught = catch_up::take_in(&repo.project, &place, MAIN, (RunId(7), true), WHOSE).await;
    let Outcome::TookIn { merge, .. } = caught.outcome else {
        panic!("{caught:?}");
    };
    let (_, words, address) = head_of(&place);
    std::fs::write(place.dir.join("other.txt"), "Good night.\n").unwrap();
    run(&place.dir, &["commit", "-q", "-a", "--amend", "--no-edit"]);
    let (amended, amended_words, amended_address) = head_of(&place);
    assert_ne!(amended, merge);
    assert_eq!(
        (amended_words, amended_address),
        (words, address),
        "the address and the words are kept"
    );
    assert_eq!(work_head(&place).await, amended);
    assert_eq!(read_branch(&place, Some(&built)).await.unwrap(), Some(amended));
}

// An agent's clean merge of main, by its own address and words, brings only main's code all the same.
#[tokio::test]
async fn an_agents_clean_merge_of_main_is_no_move_of_the_head() {
    let (repo, place, built) = built().await;
    commit(&repo.project.repo, "other.txt", "Good day.\n");
    assert!(agent_merges(&place).status.success());
    let (merge, words, _) = head_of(&place);
    assert_eq!(words, "Take main in");
    assert_ne!(merge, built);
    assert_eq!(work_head(&place).await, built);
}

// An agent's merge of main that resolved a conflict holds a change of the work's own: the head moves to it.
#[tokio::test]
async fn an_agents_merge_that_resolved_a_conflict_is_a_move_of_the_head() {
    let (repo, place, _) = built().await;
    commit(&place.dir, "greeting.txt", "Hello, you.\n");
    commit(&repo.project.repo, "greeting.txt", "Hello from main.\n");
    assert!(!agent_merges(&place).status.success(), "the merge meets the conflict");
    resolve(&place, "greeting.txt", "Hello, you, from main.\n");
    let (resolved, _, _) = head_of(&place);
    assert_eq!(work_head(&place).await, resolved);
}

// Between two heads that hold the same main, the round is given their diff; where the later holds a later main, the
// diff from the clean merge of the earlier with that main, which shows the work's own change alone; and where the
// earlier does not merge with that main, the whole change against main. A round entered again is given it as it
// starts, so each look's starts of git are counted as `crate::git::tests::starts` counts an operation's: the main each
// head holds, and where they differ, whether the earlier main is under the later and the merge of the earlier head
// with it.
#[tokio::test]
async fn between_two_heads_the_round_is_given_what_the_work_itself_changed() {
    use crate::git::tests::starts::{counted, made};
    let (repo, place, first) = built().await;
    let second = commit(&place.dir, "farewell.txt", "Goodbye.\n");
    let (command, starts) = counted(&repo, shown_between(&place.dir, MAIN, &first, &second)).await;
    assert_eq!(command.unwrap(), format!("`git diff {first} {second}`"));
    made(&starts, &[("git read", 2)]);
    // Main moves, is taken in, and the work commits again: what main brought is left out.
    commit(&repo.project.repo, "other.txt", "Good day.\n");
    catch_up::take_in(&repo.project, &place, MAIN, (RunId(7), true), WHOSE).await;
    let third = commit(&place.dir, "weather.txt", "Sunny.\n");
    let (command, starts) = counted(&repo, shown_between(&place.dir, MAIN, &second, &third)).await;
    let command = command.unwrap();
    made(&starts, &[("git read", 4)]);
    let from = command
        .strip_prefix("`git diff ")
        .and_then(|rest| rest.strip_suffix(&format!(" {third}`")))
        .unwrap_or_else(|| panic!("{command}"));
    let shown = run(&place.dir, &["diff", "--name-only", from, &third]);
    assert_eq!(shown, "weather.txt", "{command}");
    // The work changes what main changes, and main changes it again: the earlier head does not merge with main, and
    // the whole change against main is given.
    commit(&repo.project.repo, "farewell.txt", "Farewell, from main.\n");
    assert!(!agent_merges(&place).status.success(), "the merge meets the conflict");
    resolve(&place, "farewell.txt", "Farewell, from main, and bye.\n");
    let (fourth, _, _) = head_of(&place);
    let main = run(&repo.project.repo, &["rev-parse", "main"]);
    let (command, starts) = counted(&repo, shown_between(&place.dir, MAIN, &third, &fourth)).await;
    assert_eq!(command.unwrap(), format!("`git diff {main} {fourth}`"));
    made(&starts, &[("git read", 4)]);
}

/// The reference that holds the main the engine read in the tests that stand the repository's own `main` behind it.
const ENGINES: &str = "refs/wf-test/main";

// The whole change of a head is taken from the main the head holds, which the engine read, and names commits: with the
// repository's own `main` behind it, as a directory that cannot be moved leaves it, the diff against `main` lists what
// main gained since as the work's, and the command lists only what the work changed.
#[tokio::test]
async fn the_whole_change_is_taken_from_the_main_the_head_holds_not_from_the_branch_called_main() {
    let (repo, place, _) = built().await;
    let behind = run(&repo.project.repo, &["rev-parse", "main"]);
    let gained = commit(&repo.project.repo, "other.txt", "Good day.\n");
    run(&repo.project.repo, &["update-ref", ENGINES, &gained]);
    run(&repo.project.repo, &["update-ref", "refs/heads/main", &behind]);
    run(&place.dir, &["merge", "--no-ff", "-q", "-m", "Take main in", ENGINES]);
    let now = commit(&place.dir, "weather.txt", "Sunny.\n");
    let held = held(&place.dir, ENGINES, &now, &identity()).await.unwrap();
    assert_eq!(held, gained, "the main the head holds is the one the engine read");
    let command = whole(COMMAND, &held, &now);
    let from = command
        .strip_prefix("`git diff ")
        .and_then(|rest| rest.strip_suffix(&format!(" {now}`")))
        .unwrap_or_else(|| panic!("{command}"));
    assert_eq!(
        run(&place.dir, &["diff", "--name-only", from, &now]),
        "farewell.txt\nweather.txt"
    );
    assert_eq!(
        run(&place.dir, &["diff", "--name-only", "main...HEAD"]),
        "farewell.txt\nother.txt\nweather.txt",
        "the diff against the stale `main` lists what main gained"
    );
}

// The command is said in the words the flows give it, only with the two commits filled in: words unlike git's are
// given as they are written, for what the work itself changed and for the whole change alike.
#[tokio::test]
async fn the_command_is_said_in_the_words_it_is_given_with_the_two_commits_filled_in() {
    let (repo, place, built) = built().await;
    let main = run(&repo.project.repo, &["rev-parse", "main"]);
    let now = commit(&place.dir, "weather.txt", "Sunny.\n");
    let command = "show {from} up to {to}";
    let held = held(&place.dir, MAIN, &now, &identity()).await.unwrap();
    assert_eq!(held, main);
    let between = between(&place.dir, MAIN, (&built, &now), (&held, command), &identity())
        .await
        .unwrap();
    assert_eq!(between, format!("show {built} up to {now}"));
    assert_eq!(whole(command, &held, &now), format!("show {main} up to {now}"));
}

// A commit that shares no history with main holds none of it: there is no whole change to say, which is told, not
// taken for an empty one.
#[tokio::test]
async fn a_head_that_shares_no_history_with_main_has_no_main_it_holds() {
    let (_repo, place, built) = built().await;
    let alone = run(
        &place.dir,
        &["commit-tree", "-m", "Alone", &format!("{built}^{{tree}}")],
    );
    let why = held(&place.dir, MAIN, &alone, &identity()).await.unwrap_err();
    assert!(why.contains("shares no history"), "{why}");
}

// A branch that holds two commits of main neither of which holds the other holds the merge of both: the whole change of
// its head leaves out what each brought, the same commit is made of the two each time, and the change from that head to
// one that took a newer main in is the work's alone. Fails where one of the two is taken for the main it holds.
#[tokio::test]
async fn the_main_a_branch_holds_is_the_merge_of_each_commit_of_main_it_holds() {
    let repo = Repo::new("true");
    let started = git::start(&repo.project, &repo.place(WORK), "main", "main", ())
        .await
        .unwrap();
    let place = started.place;
    two_of_main(&repo.project.repo, &place.dir);
    let was = run(&place.dir, &["rev-parse", "HEAD"]);
    let main = held(&place.dir, MAIN, &was, &identity()).await.unwrap();
    assert_eq!(differing(&place.dir, &main, &was), "src/lib.rs");
    assert_eq!(held(&place.dir, MAIN, &was, &identity()).await, Ok(main));
    commit(&repo.project.repo, "later.txt", "Later.\n");
    run(&place.dir, &["merge", "-q", "--no-edit", "main"]);
    let now = commit(&place.dir, "farewell.txt", "Bye.\n");
    let newer = held(&place.dir, MAIN, &now, &identity()).await.unwrap();
    let base = base_from(&place.dir, MAIN, &was, &newer, &identity()).await.unwrap();
    assert_eq!(differing(&place.dir, &base, &now), "farewell.txt");
}

/// Branches of main, one for each name, each from main as it stands and writing its text to its file; the worktree and
/// then main merge each in turn, so that the branch holds them all and none holds another. A merge that conflicts is
/// resolved in the worktree as `resolved`, and on main the same way.
fn mains_beside_each_other(main: &Path, dir: &Path, mains: &[(&str, &str, &str)], resolved: &str) {
    let base = run(main, &["rev-parse", "main"]);
    for (branch, file, text) in mains {
        run(main, &["checkout", "-q", "-b", branch, &base]);
        commit(main, file, text);
    }
    run(main, &["checkout", "-q", "main"]);
    for at in [dir, main] {
        for (branch, file, _) in mains {
            let merged = std::process::Command::new("git")
                .arg("-C")
                .arg(at)
                .args(["merge", "-q", "--no-ff", "--no-edit", branch])
                .output()
                .expect("git runs");
            if !merged.status.success() {
                std::fs::write(at.join(file), resolved).unwrap();
                run(at, &["add", file]);
                run(at, &["commit", "-q", "--no-edit"]);
            }
        }
    }
}

/// The latest commits of main the commit holds, as `git merge-base --all` names them.
fn bases(dir: &Path, commit: &str) -> usize {
    run(dir, &["merge-base", "--all", MAIN, commit]).lines().count()
}

/// A repository whose main holds `x.txt` and `y.txt`, and a work started on it: its place.
async fn started_on_two_files() -> (Repo, Place) {
    let repo = Repo::new("true");
    commit(&repo.project.repo, "x.txt", "Old.\n");
    commit(&repo.project.repo, "y.txt", "Old.\n");
    let started = git::start(&repo.project, &repo.place(WORK), "main", "main", ())
        .await
        .unwrap();
    (repo, started.place)
}

// Reference: `git merge-base --all`, which names three commits of main here, and the acceptance that the whole change
// leaves out what main brought. Fails where the merge of several takes only one pair of them.
#[tokio::test]
async fn the_main_of_a_branch_that_holds_three_commits_of_main_is_the_merge_of_all_three() {
    let (repo, place) = started_on_two_files().await;
    let mains = [("a", "a.txt", "A.\n"), ("b", "b.txt", "B.\n"), ("c", "c.txt", "C.\n")];
    mains_beside_each_other(&repo.project.repo, &place.dir, &mains, "");
    let now = commit(&place.dir, "farewell.txt", "Bye.\n");
    assert_eq!(bases(&place.dir, &now), 3);
    let held = held(&place.dir, MAIN, &now, &identity()).await.unwrap();
    assert_eq!(differing(&place.dir, &held, &now), "farewell.txt");
}

// Two commits of main may conflict with each other, main having resolved it in a later commit the branch does not hold.
// The main the branch holds is still made, keeping the markers, so that the file the branch resolved itself is shown as
// its own. It is dated at the start of 1970 (git's own log is the reference), so that the same two commits give the
// same commit whenever it is asked for.
#[tokio::test]
async fn two_commits_of_main_that_conflict_are_merged_with_the_markers_kept_and_no_date_of_the_clock() {
    let (repo, place) = started_on_two_files().await;
    let mains = [("a", "x.txt", "A.\n"), ("b", "x.txt", "B.\n")];
    mains_beside_each_other(&repo.project.repo, &place.dir, &mains, "Both.\n");
    let now = commit(&place.dir, "farewell.txt", "Bye.\n");
    assert_eq!(bases(&place.dir, &now), 2);
    let held = held(&place.dir, MAIN, &now, &identity()).await.unwrap();
    assert_eq!(differing(&place.dir, &held, &now), "farewell.txt\nx.txt");
    let kept = run(&place.dir, &["show", &format!("{held}:x.txt")]);
    assert!(kept.contains("<<<<<<<") && kept.contains(">>>>>>>"), "{kept}");
    assert_eq!(run(&place.dir, &["log", "-1", "--format=%at %ct", &held]), "0 0");
}

// The earlier head holds one commit of main, and the later one holds another beside it as well: the change between
// them is the work's alone. Fails where the earlier head is not merged with the merge of both.
#[tokio::test]
async fn a_head_that_takes_in_a_commit_of_main_beside_the_one_it_held_shows_only_the_works_change() {
    let (repo, place) = started_on_two_files().await;
    let main = &repo.project.repo;
    let base = run(main, &["rev-parse", "main"]);
    run(main, &["checkout", "-q", "-b", "other", &base]);
    commit(main, "other.txt", "Other.\n");
    run(main, &["checkout", "-q", "main"]);
    commit(main, "beside.txt", "Beside.\n");
    run(&place.dir, &["merge", "-q", "--no-ff", "--no-edit", "main"]);
    let was = commit(&place.dir, "weather.txt", "Sunny.\n");
    run(&place.dir, &["merge", "-q", "--no-ff", "--no-edit", "other"]);
    run(main, &["merge", "-q", "--no-edit", "other"]);
    let now = commit(&place.dir, "farewell.txt", "Bye.\n");
    assert_eq!(bases(&place.dir, &now), 2);
    let newer = held(&place.dir, MAIN, &now, &identity()).await.unwrap();
    let from = base_from(&place.dir, MAIN, &was, &newer, &identity()).await.unwrap();
    assert_eq!(differing(&place.dir, &from, &now), "farewell.txt");
}

// A round may take in two commits of main beside each other: both are merged into what it was handed, one after the
// other, so nothing either brought is the round's. Fails where only one of the two is merged in.
#[tokio::test]
async fn both_commits_of_main_a_round_takes_in_are_merged_into_what_it_was_handed() {
    let (repo, place) = started_on_two_files().await;
    let handed = commit(&place.dir, "farewell.txt", "Bye.\n");
    let mains = [("a", "a.txt", "A.\n"), ("b", "b.txt", "B.\n")];
    mains_beside_each_other(&repo.project.repo, &place.dir, &mains, "");
    let now = run(&place.dir, &["rev-parse", "HEAD"]);
    let with = with_main(&place.dir, MAIN, (&handed, &now), &identity()).await.unwrap();
    assert_eq!(with.brought.len(), 2);
    assert_eq!(with.conflicted, None);
    assert_eq!(differing(&place.dir, &with.tree, &now), "");
}

// Where each of the two conflicts with what was handed in a file of its own, both files are in conflict, whichever is
// merged first: the second merge keeps the first one's. A path dropped from them would be put back with the markers.
#[tokio::test]
async fn the_paths_in_conflict_with_each_commit_of_main_a_round_takes_in_are_all_kept() {
    let (repo, place) = started_on_two_files().await;
    commit(&place.dir, "x.txt", "The work's.\n");
    let handed = commit(&place.dir, "y.txt", "The work's.\n");
    let mains = [("a", "x.txt", "A.\n"), ("b", "y.txt", "B.\n")];
    mains_beside_each_other(&repo.project.repo, &place.dir, &mains, "Resolved.\n");
    let now = run(&place.dir, &["rev-parse", "HEAD"]);
    let with = with_main(&place.dir, MAIN, (&handed, &now), &identity()).await.unwrap();
    assert_eq!(with.brought.len(), 2);
    let both: BTreeSet<String> = ["x.txt", "y.txt"].map(str::to_string).into();
    assert_eq!(with.conflicted, Some(both));
}
