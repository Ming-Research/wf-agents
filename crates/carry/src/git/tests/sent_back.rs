//! What a round's end says of a change nobody explained and of what to restore a file from, on real repositories.

use std::collections::BTreeMap;

use decide::RunId;
use store::WorkNumber;
use work::{Back, Work};

use super::{Repo, commit, run};
use crate::git::{self, Place};
use crate::programs::Git;
use crate::protected::Looked;
use crate::{expected, head, protected, tests_only};

const WORK: WorkNumber = WorkNumber(1);

/// Writes the file in the directory, its own directory made where it has none, and commits it.
fn commits(dir: &std::path::Path, file: &str, text: &str) {
    if let Some(parent) = dir.join(file).parent() {
        std::fs::create_dir_all(parent).unwrap();
    }
    commit(dir, file, text);
}

/// A started work of a project whose main holds the files.
async fn started_on(files: &[(&str, &str)]) -> (Repo, Place) {
    let repo = Repo::new("true");
    for (file, text) in files {
        commits(&repo.project.repo, file, text);
    }
    let started = git::start(&repo.project, &repo.place(WORK), "main", "main", ())
        .await
        .unwrap();
    (repo, started.place)
}

async fn base(repo: &Repo, place: &Place) -> String {
    let args = ["merge-base", "main", &place.reference()];
    git::git(Git::Read, &repo.project.repo, &args).await.unwrap()
}

/// Keeps in the work's records a round whose return was looked at, with what it explained.
fn round_kept(work: &mut Work, kept: Kept) {
    let back = Back::Returned {
        dealt_with: Vec::new(),
        handed: Vec::new(),
        asks: Vec::new(),
        found: Vec::new(),
        said: Default::default(),
        engine: Vec::new(),
        waits_for: None,
        read: Vec::new(),
        seen: Vec::new(),
        expected: kept.0,
        protected_reasons: Box::new(kept.1),
    };
    crate::reasons::tests::came_back(work, RunId(1), back);
}

/// What a round keeps of the expected values and of the protected files.
type Kept = (BTreeMap<String, work::Explained>, BTreeMap<String, work::Reasoned>);

fn because(path: &str, why: &str) -> BTreeMap<String, String> {
    [(path.to_string(), why.to_string())].into()
}

/// What the look at the expected values finds as a round ends with the worktree as it is.
async fn of_expected(repo: &Repo, place: &Place, work: &Work, given: &BTreeMap<String, String>) -> expected::Looked {
    let paths = vec!["data/".to_string()];
    let tree = git::snapshot(&place.dir, &place.reference(), &paths).await.unwrap();
    let base = base(repo, place).await;
    expected::look(place, &base, &paths, work, given, tree.as_deref())
        .await
        .unwrap()
}

/// What the look at the protected files finds as a round ends with the worktree as it is.
async fn of_protected(repo: &Repo, place: &Place, work: &Work, given: &BTreeMap<String, String>) -> Looked {
    let paths = vec!["AGENTS.md".to_string()];
    let tree = git::snapshot(&place.dir, &place.reference(), &paths).await.unwrap();
    let base = base(repo, place).await;
    let words = crate::acts::asks().protected;
    protected::look(
        place,
        Some(&base),
        (&paths, &[], None),
        &words,
        work,
        (given, true),
        tree.as_deref(),
    )
    .await
    .unwrap()
}

// A reason holds for the content it was given with and for no other: a round that says nothing while an edit nobody
// explained is left uncommitted gives that edit no reason. Git's own content of the committed file is the oracle.
// Fails where the standing reason is kept again with whatever the worktree then held, and so passes it once that is
// committed.
#[tokio::test]
async fn a_standing_reason_is_not_carried_to_an_edit_nobody_explained() {
    let (repo, place) = started_on(&[("data/a.txt", "1\n")]).await;
    commits(&place.dir, "data/a.txt", "2\n");
    let mut work = Work::default();
    let said = because("data/a.txt", "The sum grew.");
    let first = of_expected(&repo, &place, &work, &said).await;
    round_kept(&mut work, (first.explained, BTreeMap::new()));
    std::fs::write(place.dir.join("data/a.txt"), "9\n").unwrap();
    let second = of_expected(&repo, &place, &work, &BTreeMap::new()).await;
    round_kept(&mut work, (second.explained, BTreeMap::new()));
    commits(&place.dir, "data/a.txt", "9\n");
    let third = of_expected(&repo, &place, &work, &BTreeMap::new()).await;
    assert_eq!(third.unexplained, ["data/a.txt"]);
}

// A reason given with a committed change and an edit beside it holds for those two contents. Once the edit is
// committed, a further edit that nobody explains is not one of them. Fails where the reason moves on to each new
// content of the worktree as the rounds that say nothing keep it again.
#[tokio::test]
async fn a_kept_reason_is_not_carried_to_a_later_edit_nobody_explained() {
    let (repo, place) = started_on(&[]).await;
    commits(&place.dir, "AGENTS.md", "Rules.\n");
    std::fs::write(place.dir.join("AGENTS.md"), "Rules.\nStray.\n").unwrap();
    let mut work = Work::default();
    let said = because("AGENTS.md", "The guide must say it.");
    let first = of_protected(&repo, &place, &work, &said).await;
    round_kept(&mut work, (BTreeMap::new(), first.reasons));
    commits(&place.dir, "AGENTS.md", "Rules.\nStray.\n");
    std::fs::write(place.dir.join("AGENTS.md"), "Anything at all.\n").unwrap();
    let second = of_protected(&repo, &place, &work, &BTreeMap::new()).await;
    round_kept(&mut work, (BTreeMap::new(), second.reasons));
    commits(&place.dir, "AGENTS.md", "Anything at all.\n");
    let third = of_protected(&repo, &place, &work, &BTreeMap::new()).await;
    assert_eq!(third.unexplained, ["AGENTS.md"]);
}

/// Puts a file in the place of a directory without committing it, staged where `staged`, and reads the tree of what the
/// worktree holds against the one `git write-tree` writes once all of it is staged.
async fn reads_a_file_in_the_place_of_a_directory(staged: bool) {
    let (_repo, place) = started_on(&[]).await;
    commits(&place.dir, "flow/d/x", "a\n");
    std::fs::remove_dir_all(place.dir.join("flow/d")).unwrap();
    std::fs::write(place.dir.join("flow/d"), "b\n").unwrap();
    if staged {
        run(&place.dir, &["add", "-A"]);
    }
    let tree = git::snapshot(&place.dir, &place.reference(), &["flow/".to_string()]).await;
    run(&place.dir, &["add", "-A"]);
    let oracle = run(&place.dir, &["write-tree"]);
    assert_eq!(tree, Ok(Some(oracle)));
}

// The tree of what the worktree holds is git's own where a directory was replaced by a file. Fails where the look cannot
// be made, which fails the round in place of sending it back for what it did not commit.
#[tokio::test]
async fn a_file_in_the_place_of_a_directory_is_read_as_git_writes_it() {
    reads_a_file_in_the_place_of_a_directory(false).await;
}

// The same where the replacement is staged.
#[tokio::test]
async fn a_staged_file_in_the_place_of_a_directory_is_read_as_git_writes_it() {
    reads_a_file_in_the_place_of_a_directory(true).await;
}

// And where it is the other way round: a directory in the place of a file.
#[tokio::test]
async fn a_directory_in_the_place_of_a_file_is_read_as_git_writes_it() {
    let (_repo, place) = started_on(&[]).await;
    commits(&place.dir, "flow/d", "a\n");
    std::fs::remove_file(place.dir.join("flow/d")).unwrap();
    std::fs::create_dir(place.dir.join("flow/d")).unwrap();
    std::fs::write(place.dir.join("flow/d/x"), "b\n").unwrap();
    let tree = git::snapshot(&place.dir, &place.reference(), &["flow/".to_string()]).await;
    run(&place.dir, &["add", "-A"]);
    let oracle = run(&place.dir, &["write-tree"]);
    assert_eq!(tree, Ok(Some(oracle)));
}

/// The work's head as the branch has it now.
async fn work_head(place: &Place) -> Option<String> {
    let branch = run(&place.dir, &["rev-parse", &place.reference()]);
    head::read(&place.dir, branch, "main", None).await.unwrap()
}

/// What a run is told to restore `src/lib.rs` from, after another run's round, where the run's first round changed it
/// and another cell then committed `file`.
async fn named_after_another_cell_commits(file: &str) -> (String, Vec<tests_only::Outside>) {
    let (repo, place) = started_on(&[]).await;
    commits(&place.dir, "src/lib.rs", "pub fn greet() {}\n");
    let began = work_head(&place).await;
    // The run's first round changes the file, and is sent back for it.
    commits(&place.dir, "src/lib.rs", "pub fn greet() { todo!() }\n");
    // Another cell then builds on the file.
    commits(
        &place.dir,
        file,
        "pub fn greet() { println!() }\npub fn built_by_the_engineer() {}\n",
    );
    let now = work_head(&place).await;
    let counted = tests_only::Counted {
        round: now.clone(),
        run: began.clone(),
        sent_back: vec!["src/lib.rs".to_string()],
    };
    let tests = vec![":(glob)crates/**/tests/**".to_string()];
    let look = tests_only::outside_in_run(&repo.project, &place, "main", &counted, now.as_deref(), &tests);
    (began.expect("a head"), look.await.unwrap())
}

// What a send-back names to restore a file from does not take back another cell's commit to it: the run is told to take
// back what it changed, not what the engineer did since. No one version holds the engineer's commit without the run's
// change, so none is named. Fails where the object named is from before the other cell's commit.
#[tokio::test]
async fn a_file_another_cell_committed_to_is_named_with_no_content_to_restore() {
    let (_, named) = named_after_another_cell_commits("src/lib.rs").await;
    let found: Vec<_> = named
        .iter()
        .map(|file| (file.path.as_str(), file.from.as_deref()))
        .collect();
    assert_eq!(found, [("src/lib.rs", None)]);
}

// Where the other cell committed elsewhere, the content as the run began is still the one that clears the file.
#[tokio::test]
async fn a_file_only_the_run_committed_to_is_named_with_the_content_it_began_with() {
    let (began, named) = named_after_another_cell_commits("src/other.rs").await;
    let found: Vec<_> = named
        .iter()
        .map(|file| (file.path.as_str(), file.from.as_deref()))
        .collect();
    assert_eq!(found, [("src/lib.rs", Some(began.as_str()))]);
}

// Where a later main, which leaves the file alone, was merged in before the other cell committed elsewhere, only the run
// changed the file, so a content to restore it from is still named, and it is the one the run began with. Git's content
// of the file at the named object is the oracle. Fails where the merge of main counts as another commit to the file.
#[tokio::test]
async fn a_file_only_the_run_committed_to_is_named_with_a_content_past_a_later_main() {
    let (repo, place) = started_on(&[]).await;
    commits(&place.dir, "src/lib.rs", "pub fn greet() {}\n");
    let began = work_head(&place).await;
    commits(&place.dir, "src/lib.rs", "pub fn greet() { todo!() }\n");
    commits(&repo.project.repo, "README.md", "Read me.\n");
    run(&place.dir, &["merge", "-q", "--no-edit", "main"]);
    commits(&place.dir, "src/other.rs", "pub fn built_by_the_engineer() {}\n");
    let now = work_head(&place).await;
    let counted = tests_only::Counted {
        round: now.clone(),
        run: began,
        sent_back: vec!["src/lib.rs".to_string()],
    };
    let tests = vec![":(glob)crates/**/tests/**".to_string()];
    let look = tests_only::outside_in_run(&repo.project, &place, "main", &counted, now.as_deref(), &tests);
    let named = look.await.unwrap();
    let lib = named.iter().find(|file| file.path == "src/lib.rs").expect("named");
    let from = lib.from.as_deref().expect("a content to restore from");
    let restored = run(&place.dir, &["show", &format!("{from}:src/lib.rs")]);
    assert_eq!(restored, "pub fn greet() {}");
}

// Where the other cell changed the file in the merge of main itself, as in resolving it, no content is named: the run's
// start would take that back. Fails where only commits that are not merges are counted.
#[tokio::test]
async fn a_file_another_cell_changed_in_a_merge_is_named_with_no_content_to_restore() {
    let (repo, place) = started_on(&[]).await;
    commits(&place.dir, "src/lib.rs", "pub fn greet() {}\n");
    let began = work_head(&place).await;
    commits(&place.dir, "src/lib.rs", "pub fn greet() { todo!() }\n");
    commits(&repo.project.repo, "README.md", "Read me.\n");
    run(&place.dir, &["merge", "-q", "--no-commit", "--no-ff", "main"]);
    commits(&place.dir, "src/lib.rs", "pub fn greet() { println!() }\n");
    let now = work_head(&place).await;
    let counted = tests_only::Counted {
        round: now.clone(),
        run: began,
        sent_back: vec!["src/lib.rs".to_string()],
    };
    let tests = vec![":(glob)crates/**/tests/**".to_string()];
    let look = tests_only::outside_in_run(&repo.project, &place, "main", &counted, now.as_deref(), &tests);
    let named = look.await.unwrap();
    let lib = named.iter().find(|file| file.path == "src/lib.rs").expect("named");
    assert_eq!(lib.from, None);
}
