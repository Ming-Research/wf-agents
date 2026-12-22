//! The work's head against a work's branch in a repository made for each test: which merges on top of it bring only
//! main's code, and what a round is given between two versions. Each test makes a repository of a few commits and
//! runs a few dozen git commands, in well under a second.

use decide::RunId;
use store::WorkNumber;

use super::*;
use crate::catch_up::{self, Outcome};
use crate::git::tests::{Repo, commit, run};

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
    let held = held(dir, main, now).await?;
    between(dir, main, (was, now), (&held, COMMAND)).await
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
        let caught = catch_up::take_in(&repo.project, &place, MAIN, RunId(round), WHOSE).await;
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
    let caught = catch_up::take_in(&repo.project, &place, MAIN, RunId(7), WHOSE).await;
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
    let caught = catch_up::take_in(&repo.project, &place, MAIN, RunId(7), WHOSE).await;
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
    catch_up::take_in(&repo.project, &place, MAIN, RunId(7), WHOSE).await;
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
    let held = held(&place.dir, ENGINES, &now).await.unwrap();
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
    let held = held(&place.dir, MAIN, &now).await.unwrap();
    assert_eq!(held, main);
    let between = between(&place.dir, MAIN, (&built, &now), (&held, command))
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
    let why = held(&place.dir, MAIN, &alone).await.unwrap_err();
    assert!(why.contains("shares no history"), "{why}");
}
