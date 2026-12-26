//! What a work changed, against a repository made for each test: what its head holds over where its branch left main,
//! the same once its worktree and branch are gone and it merged, and one file's diff. Each test makes a repository of a
//! few commits and runs a few dozen git commands, in well under a second.

use super::*;
use crate::git::tests::{Repo, commit, run, two_of_main};

const WORK: WorkNumber = WorkNumber(1);

/// Main's head as the local host keeps it, which the tests' works branch from.
const MAIN: &str = "refs/heads/main";

/// A started work.
async fn started() -> (Repo, Place) {
    let repo = Repo::new("true");
    let started = git::start(&repo.project, &repo.place(WORK), "main", "main", ())
        .await
        .unwrap();
    (repo, started.place)
}

/// A look at the work, which must be made.
async fn looked(known: &Known, repo: &Repo, place: &Place) -> Option<Diffstat> {
    let said = known.stat(&repo.project, MAIN, (WORK, place)).await;
    said.unwrap()
}

/// What the work changed at the head the last look recorded, which must be there.
async fn listed(known: &Known, repo: &Repo, place: &Place) -> Changes {
    let said = known.changed(&repo.project, MAIN, WORK, place).await;
    said.unwrap().expect("a head")
}

/// Each file changed: its path, lines added and removed, and whether binary.
fn files(changes: &Changes) -> Vec<(&str, u64, u64, bool)> {
    (changes.files.iter())
        .map(|f| (f.path.as_str(), f.added, f.removed, f.binary))
        .collect()
}

// The walks of a look open every commit the repository's commit-graph does not hold, so the first look writes it, over
// every reference. Fails where a look leaves the repository with no graph.
#[tokio::test]
async fn the_first_look_writes_the_repository_s_commit_graph() {
    let (repo, place) = started().await;
    let r = &repo.project.repo;
    commit(&place.dir, "farewell.txt", "Bye.\n");
    let chain = r.join(".git/objects/info/commit-graphs/commit-graph-chain");
    assert!(!chain.exists(), "no graph before a look");
    looked(&Known::default(), &repo, &place).await;
    assert!(chain.exists(), "the look wrote no commit-graph");
    run(r, &["commit-graph", "verify"]);
}

// A graph that cannot be written leaves the looks as they were: the same numbers, more slowly.
#[tokio::test]
async fn a_look_gives_its_numbers_where_the_commit_graph_cannot_be_written() {
    let (repo, place) = started().await;
    let r = &repo.project.repo;
    commit(&place.dir, "farewell.txt", "Bye.\n");
    // A file where git would make the directory of the graph.
    std::fs::write(r.join(".git/objects/info/commit-graphs"), "in the way\n").unwrap();
    let stat = Diffstat {
        files: 1,
        added: 1,
        removed: 0,
    };
    assert_eq!(looked(&Known::default(), &repo, &place).await, Some(stat));
}

#[tokio::test]
async fn a_work_changed_what_its_head_holds_over_where_its_branch_left_main() {
    let (repo, place) = started().await;
    let r = &repo.project.repo;
    let known = Known::default();
    assert!(
        known
            .changed(&repo.project, MAIN, WorkNumber(2), &repo.place(WorkNumber(2)))
            .await
            .unwrap()
            .is_none(),
        "a work not started has no head to tell from"
    );
    let left = run(r, &["rev-parse", "main"]);
    // Main moves on after the branch left it: what it brought is none of the work's change.
    commit(r, "elsewhere.txt", "Not the work's.\n");
    commit(&place.dir, "farewell.txt", "Bye.\nSee you.\n");
    let head = commit(&place.dir, "greeting.txt", "Hello.\nHi.\n");
    let changes = listed(&known, &repo, &place).await;
    assert_eq!(
        (changes.base.as_str(), changes.head.as_str()),
        (left.as_str(), head.as_str())
    );
    assert_eq!(
        files(&changes),
        [("farewell.txt", 2, 0, false), ("greeting.txt", 1, 0, false)]
    );
    let stat = Diffstat {
        files: 2,
        added: 3,
        removed: 0,
    };
    assert_eq!(looked(&known, &repo, &place).await, Some(stat));
}

// What the worktree holds and is not committed is no change of the work: not counted, not listed, and no diff of it.
// Before the look counted only what is committed, each of these was counted, listed and diffed.
#[tokio::test]
async fn what_the_worktree_holds_and_is_not_committed_is_no_change_of_the_work() {
    let (repo, place) = started().await;
    commit(&place.dir, "farewell.txt", "Bye.\n");
    // A tracked file changed, a file git does not track, a link and a binary file.
    std::fs::write(place.dir.join("greeting.txt"), "Hello.\nHi.\n").unwrap();
    std::fs::write(place.dir.join("notes.txt"), "One\nTwo\nThree").unwrap();
    std::os::unix::fs::symlink("greeting.txt", place.dir.join("link")).unwrap();
    std::fs::write(place.dir.join("blob.bin"), [0u8, 1, 2]).unwrap();
    let known = Known::default();
    let only = Diffstat {
        files: 1,
        added: 1,
        removed: 0,
    };
    assert_eq!(looked(&known, &repo, &place).await, Some(only));
    let changes = listed(&known, &repo, &place).await;
    assert_eq!(files(&changes), [("farewell.txt", 1, 0, false)]);
    let diff = |path: &'static str| known.diff(&repo.project, MAIN, (WORK, &place), path);
    for path in ["greeting.txt", "notes.txt", "link", "blob.bin"] {
        assert_eq!(diff(path).await.unwrap(), None, "{path}");
    }
}

#[tokio::test]
async fn once_its_worktree_and_branch_are_gone_a_merged_work_changed_what_its_kept_head_holds() {
    let (repo, place) = started().await;
    let r = &repo.project.repo;
    let left = run(r, &["rev-parse", "main"]);
    commit(&place.dir, "greeting.txt", "Hello, you.\n");
    let head = commit(&place.dir, "farewell.txt", "Bye.\n");
    crate::head::keep(&place, &head).await.unwrap();
    // Merged by the commit of the merge the check made, as the local repository merges, after which main moves on.
    let checked = crate::git::tests::landing(&repo).await;
    git::merge(
        &repo.project,
        &place,
        "Say goodbye",
        crate::commit_lines::Whose {
            item: store::ItemNumber(36),
            work: WORK,
        },
        Some(&checked),
    )
    .await
    .unwrap();
    commit(r, "later.txt", "Later.\n");
    git::remove(&repo.project, &place).await.unwrap();
    run(r, &["branch", "-D", &place.branch]);
    let changed = Known::default()
        .changed(&repo.project, MAIN, WORK, &place)
        .await
        .unwrap()
        .expect("the kept head");
    assert_eq!(
        (changed.base.as_str(), changed.head.as_str()),
        (left.as_str(), head.as_str())
    );
    assert_eq!(
        files(&changed),
        [("farewell.txt", 1, 0, false), ("greeting.txt", 1, 1, false)]
    );
}

// A work whose last check took main in lands as a merge commit whose second parent is that check's merge of main, so
// that the work's own head, the kept head, is the first parent of the commit main holds as the second parent of its
// landing. Its base is still where its branch left main, and what it changed is what its head holds over it. Fails where
// the base is the head, which gives the work no file.
#[tokio::test]
async fn a_work_whose_head_main_holds_beneath_a_merge_of_main_keeps_the_base_it_left_main_at() {
    let (repo, place) = started().await;
    let r = &repo.project.repo;
    let left = run(r, &["rev-parse", "main"]);
    commit(&place.dir, "greeting.txt", "Hello, you.\n");
    let head = commit(&place.dir, "farewell.txt", "Bye.\n");
    crate::head::keep(&place, &head).await.unwrap();
    // Main moves on, and the check takes it into the work's branch in a merge commit.
    commit(r, "elsewhere.txt", "Not the work's.\n");
    let checked = {
        run(&place.dir, &["merge", "-q", "--no-ff", "-m", "Merge main", "main"]);
        run(&place.dir, &["rev-parse", "HEAD"])
    };
    // The merge lands as a merge commit on main with the checked commit as its second parent, and main moves on.
    run(r, &["merge", "-q", "--no-ff", "-m", "Say goodbye", &checked]);
    commit(r, "later.txt", "Later.\n");
    git::remove(&repo.project, &place).await.unwrap();
    run(r, &["branch", "-D", &place.branch]);
    let known = Known::default();
    let changed = known
        .changed(&repo.project, MAIN, WORK, &place)
        .await
        .unwrap()
        .expect("the kept head");
    assert_eq!(
        (changed.base.as_str(), changed.head.as_str()),
        (left.as_str(), head.as_str())
    );
    assert_eq!(
        files(&changed),
        [("farewell.txt", 1, 0, false), ("greeting.txt", 1, 1, false)]
    );
    let diff = known
        .diff(&repo.project, MAIN, (WORK, &place), "farewell.txt")
        .await
        .unwrap()
        .expect("a file the work changed");
    assert!(diff.text.contains("+Bye."), "{}", diff.text);
}

// A head with no history in common with main holds no commit of main's own line, so it has no base: git's words are
// given, and the head is neither taken for the base nor main.
#[tokio::test]
async fn a_head_with_no_history_in_common_with_main_gives_why_and_no_base() {
    let (repo, _) = started().await;
    let r = &repo.project.repo;
    let tree = run(r, &["rev-parse", "HEAD^{tree}"]);
    let orphan = run(r, &["commit-tree", &tree, "-m", "Alone"]);
    let why = base(&repo.project, MAIN, &orphan).await.unwrap_err();
    assert!(why.contains("shares no history with"), "{why}");
}

// A work main never held, as one a squash merged, has the base it had when it left main, which main moving on does not
// change, and what it changed is what its kept head holds over it. Fails where the base is the head or main's head.
#[tokio::test]
async fn a_work_whose_head_main_never_held_keeps_the_base_it_left_main_at_as_main_moves_on() {
    let (repo, place) = started().await;
    let r = &repo.project.repo;
    let left = run(r, &["rev-parse", "main"]);
    let head = commit(&place.dir, "greeting.txt", "Hello, you.\n");
    crate::head::keep(&place, &head).await.unwrap();
    // What the work wrote lands on main as a commit of its own, after another's, and main moves on.
    commit(r, "elsewhere.txt", "Not the work's.\n");
    commit(r, "greeting.txt", "Hello, you.\n");
    commit(r, "later.txt", "Later.\n");
    git::remove(&repo.project, &place).await.unwrap();
    run(r, &["branch", "-D", &place.branch]);
    let changed = Known::default()
        .changed(&repo.project, MAIN, WORK, &place)
        .await
        .unwrap()
        .expect("the kept head");
    assert_eq!(
        (changed.base.as_str(), changed.head.as_str()),
        (left.as_str(), head.as_str())
    );
    assert_eq!(files(&changed), [("greeting.txt", 1, 1, false)]);
}

// A head git cannot say whether main holds gives why, the command named, and no base made up for it.
#[tokio::test]
async fn a_head_git_cannot_say_main_holds_gives_why_and_no_base() {
    let (repo, _) = started().await;
    let unknown = "0123456789abcdef0123456789abcdef01234567";
    let why = base(&repo.project, MAIN, unknown).await.unwrap_err();
    assert!(why.contains("git rev-list --topo-order --ancestry-path"), "{why}");
    assert!(why.contains(unknown), "{why}");
}

// What a work whose branch holds two commits of main changed leaves out what each brought, before it merges and after.
// Fails where one of the two is taken for where the branch left main, and the other's files are listed.
#[tokio::test]
async fn a_work_that_holds_two_commits_of_main_lists_its_own_files_before_and_after_it_merges() {
    let (repo, place) = started().await;
    let r = &repo.project.repo;
    two_of_main(r, &place.dir);
    let before = listed(&Known::default(), &repo, &place).await;
    assert_eq!(files(&before), [("src/lib.rs", 1, 0, false)]);
    run(r, &["merge", "-q", "--no-ff", "-m", "Land the work", &before.head]);
    commit(r, "after.txt", "After.\n");
    let after = listed(&Known::default(), &repo, &place).await;
    assert_eq!(files(&after), [("src/lib.rs", 1, 0, false)]);
}

// The same of a work that holds two commits of main where what lands is the check's merge of main on top of its kept
// head, main having moved on before and after: the landing holds the head beneath a merge. Fails where one of the two
// commits of main is taken for where the branch left main, or the landing is not found.
#[tokio::test]
async fn a_work_holding_two_commits_of_main_that_lands_beneath_a_merge_of_main_lists_its_own_files() {
    let (repo, place) = started().await;
    let r = &repo.project.repo;
    two_of_main(r, &place.dir);
    let head = run(&place.dir, &["rev-parse", "HEAD"]);
    crate::head::keep(&place, &head).await.unwrap();
    commit(r, "elsewhere.txt", "Not the work's.\n");
    run(&place.dir, &["merge", "-q", "--no-ff", "-m", "Merge main", "main"]);
    let checked = run(&place.dir, &["rev-parse", "HEAD"]);
    run(r, &["merge", "-q", "--no-ff", "-m", "Land the work", &checked]);
    commit(r, "after.txt", "After.\n");
    git::remove(&repo.project, &place).await.unwrap();
    run(r, &["branch", "-D", &place.branch]);
    let after = listed(&Known::default(), &repo, &place).await;
    assert_eq!(after.head, head);
    assert_eq!(files(&after), [("src/lib.rs", 1, 0, false)]);
}

// The merge of a branch's two commits of main runs the merge drivers the repository's configuration names, so the
// page's look refuses one there first. Fails where the merge is run without that refusal.
#[tokio::test]
async fn a_look_that_has_to_merge_two_commits_of_main_refuses_a_merge_driver_first() {
    let (repo, place) = started().await;
    let r = &repo.project.repo;
    two_of_main(r, &place.dir);
    let tip = run(&place.dir, &["rev-parse", "HEAD"]);
    run(r, &["config", "merge.x.driver", "true"]);
    let why = base(&repo.project, MAIN, &tip).await.unwrap_err();
    assert!(why.contains("merge.x.driver"), "{why}");
}

/// The repository's own directory stands aside, a file no git can read in its place, so that every git command there
/// and in its worktrees fails whatever directory holds the repository; and comes back.
struct Hidden<'a>(&'a Path);

impl<'a> Hidden<'a> {
    fn of(repo: &'a Path) -> Hidden<'a> {
        std::fs::rename(repo.join(".git"), repo.join(".git-aside")).unwrap();
        std::fs::write(repo.join(".git"), "no repository\n").unwrap();
        Hidden(repo)
    }
}

impl Drop for Hidden<'_> {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(self.0.join(".git"));
        let _ = std::fs::rename(self.0.join(".git-aside"), self.0.join(".git"));
    }
}

// What a work changed is what its head holds beside main, and a look that cannot be made says so; each look is made as
// it is asked for, since when a look is made again is the cache of the items' to say.
#[tokio::test]
async fn the_numbers_of_a_work_are_what_its_head_holds_and_a_look_that_fails_says_so() {
    let (repo, place) = started().await;
    let r = &repo.project.repo;
    let known = Known::default();
    commit(&place.dir, "farewell.txt", "Bye.\n");
    std::fs::write(place.dir.join("notes.txt"), "One\n").unwrap();
    let hidden = Hidden::of(r);
    let failed = known.stat(&repo.project, MAIN, (WORK, &place)).await;
    drop(hidden);
    assert!(failed.is_err(), "{failed:?}");
    let stat =
        |files, added, removed| -> Result<Option<Diffstat>, String> { Ok(Some(Diffstat { files, added, removed })) };
    let first = known.stat(&repo.project, MAIN, (WORK, &place)).await;
    assert_eq!(
        first,
        stat(1, 1, 0),
        "a look that failed is made again when it is asked for, and counts no file only the worktree holds"
    );
    std::fs::write(place.dir.join("later.txt"), "Later.\n").unwrap();
    let later = known.stat(&repo.project, MAIN, (WORK, &place)).await;
    assert_eq!(later, stat(1, 1, 0), "what the worktree holds is no change");
    commit(&place.dir, "more.txt", "More.\nAnd more.\n");
    let moved = known.stat(&repo.project, MAIN, (WORK, &place)).await;
    assert_eq!(moved, stat(2, 3, 0), "the head moved");
    git::remove(&repo.project, &place).await.unwrap();
    let gone = known.stat(&repo.project, MAIN, (WORK, &place)).await;
    assert_eq!(gone, stat(2, 3, 0), "what the head holds, once the worktree is gone");
}

#[tokio::test]
async fn the_diff_of_a_file_the_work_changed_is_given_and_of_no_other_path() {
    let (repo, place) = started().await;
    commit(&place.dir, "farewell.txt", "Bye.\n");
    let known = Known::default();
    let diff = |path: &'static str| known.diff(&repo.project, MAIN, (WORK, &place), path);
    let committed = diff("farewell.txt").await.unwrap().expect("changed");
    assert!(committed.text.contains("+Bye."), "{}", committed.text);
    assert_eq!((committed.path.as_str(), committed.cut), ("farewell.txt", None));
    assert_eq!(
        diff("greeting.txt").await.unwrap(),
        None,
        "a file the work did not change"
    );
    assert_eq!(
        diff("../repo/greeting.txt").await.unwrap(),
        None,
        "no path the work changed"
    );
}

#[test]
fn a_diff_longer_than_its_bound_is_cut_at_a_character_saying_its_length() {
    let long = format!("{}é", "a".repeat(DIFF - 1));
    let given = cut("big.txt", long.clone());
    assert_eq!(given.text, "a".repeat(DIFF - 1));
    assert_eq!(given.cut, Some(long.len() as u64));
}

#[test]
fn the_commit_a_merge_made_is_read_back_from_what_it_wrote_by_its_words() {
    let text = crate::acts::words().merge.text;
    let commit = "0123456789abcdef0123456789abcdef01234567";
    let slots = [("branch", "refs/heads/work-1-x"), ("main", "main"), ("head", commit)];
    let wrote = flow::agents::fill(&text, &slots);
    assert_eq!(merged_commit(&wrote, &text).as_deref(), Some(commit));
    assert_eq!(merged_commit("Something else.", &text), None);
}

#[tokio::test]
async fn the_pull_request_a_merge_s_commit_names_at_the_end_of_its_title_is_read() {
    let repo = Repo::new("true");
    let r = &repo.project.repo;
    run(r, &["commit", "-q", "--allow-empty", "-m", "Greet the user (#41)"]);
    let named = run(r, &["rev-parse", "HEAD"]);
    run(r, &["commit", "-q", "--allow-empty", "-m", "Greet the user"]);
    let unnamed = run(r, &["rev-parse", "HEAD"]);
    let known = Known::default();
    assert_eq!(known.pull_named(r, &named).await.unwrap(), Some(41));
    assert_eq!(known.pull_named(r, &unnamed).await.unwrap(), None);
}

/// A work that committed two files and whose worktree is taken away, its branch left and no reference kept under its
/// head: the state of a work whose heads were read before they were kept, merged or not.
async fn committed_and_gone() -> (Repo, Place, String) {
    let (repo, place) = started().await;
    commit(&place.dir, "farewell.txt", "Bye.\n");
    let head = commit(&place.dir, "other.txt", "Other.\n");
    git::remove(&repo.project, &place).await.unwrap();
    (repo, place, head)
}

#[tokio::test]
async fn a_binary_file_the_work_committed_is_listed_as_binary_with_no_lines() {
    let (repo, place) = started().await;
    std::fs::write(place.dir.join("img.png"), [0u8, 1, 2]).unwrap();
    run(&place.dir, &["add", "img.png"]);
    run(&place.dir, &["commit", "-q", "-m", "Add an image"]);
    let changed = Known::default()
        .changed(&repo.project, MAIN, WORK, &place)
        .await
        .unwrap()
        .expect("a head");
    // Git says `-` for the lines of each side of a binary file, which are no number.
    assert_eq!(files(&changed), [("img.png", 0, 0, true)]);
}

#[tokio::test]
async fn a_file_named_with_spaces_or_accents_is_listed_and_diffed_by_its_real_name() {
    let (repo, place) = started().await;
    commit(&place.dir, "my file.txt", "Spaced.\n");
    commit(&place.dir, "café é.txt", "Accented.\n");
    let known = Known::default();
    let changed = known
        .changed(&repo.project, MAIN, WORK, &place)
        .await
        .unwrap()
        .expect("a head");
    // Git quotes and escapes such names unless it is told to end each with a zero byte.
    assert_eq!(
        files(&changed),
        [("café é.txt", 1, 0, false), ("my file.txt", 1, 0, false)]
    );
    for (path, line) in [("café é.txt", "+Accented."), ("my file.txt", "+Spaced.")] {
        let diff = known
            .diff(&repo.project, MAIN, (WORK, &place), path)
            .await
            .unwrap()
            .expect("changed");
        assert!(diff.text.contains(line), "{path}: {}", diff.text);
    }
}

#[tokio::test]
async fn a_file_moved_is_a_file_removed_and_a_file_added_and_no_program_the_repository_names_for_a_diff_runs() {
    let (repo, place) = started().await;
    let r = &repo.project.repo.clone();
    run(&place.dir, &["mv", "greeting.txt", "moved.txt"]);
    run(&place.dir, &["commit", "-q", "-m", "Move the greeting"]);
    // The repository's own configuration asks git to find renames and to run a program for each diff.
    let program = repo.data.join("diff-program");
    let marked = repo.data.join("diff-program-ran");
    crate::git::tests::marking(&program, &marked);
    run(r, &["config", "diff.renames", "true"]);
    run(r, &["config", "diff.external", &program.display().to_string()]);
    // Allowed, so that the look is made: what it runs names no external diff.
    repo.project.allowed.set(vec!["diff.external".to_string()]);
    let known = Known::default();
    let changed = known
        .changed(&repo.project, MAIN, WORK, &place)
        .await
        .unwrap()
        .expect("a head");
    assert_eq!(
        files(&changed),
        [("greeting.txt", 0, 1, false), ("moved.txt", 1, 0, false)]
    );
    let diff = known
        .diff(&repo.project, MAIN, (WORK, &place), "moved.txt")
        .await
        .unwrap()
        .expect("changed");
    assert!(diff.text.contains("+Hello."), "{}", diff.text);
    assert!(!marked.exists(), "the repository's diff program was run");
}

#[tokio::test]
async fn a_work_that_committed_nothing_has_its_head_for_its_base_and_changed_no_file() {
    let (repo, place) = started().await;
    let r = &repo.project.repo;
    std::fs::write(place.dir.join("notes.txt"), "Note.\n").unwrap();
    let changes = listed(&Known::default(), &repo, &place).await;
    let main = run(r, &["rev-parse", "main"]);
    assert_eq!(
        (changes.base.as_str(), changes.head.as_str()),
        (main.as_str(), main.as_str())
    );
    assert_eq!(files(&changes), []);
}

#[tokio::test]
async fn a_work_whose_head_was_never_kept_is_read_at_its_branch_once_its_worktree_is_gone() {
    let (repo, place, head) = committed_and_gone().await;
    let changed = Known::default()
        .changed(&repo.project, MAIN, WORK, &place)
        .await
        .unwrap()
        .expect("the branch");
    assert_eq!(changed.head, head);
    assert_eq!(
        files(&changed),
        [("farewell.txt", 1, 0, false), ("other.txt", 1, 0, false)]
    );
}

#[tokio::test]
async fn the_head_of_a_work_with_no_worktree_is_read_once_and_so_is_what_it_changed_at_a_head() {
    let (repo, place) = started().await;
    let r = &repo.project.repo;
    let first = commit(&place.dir, "farewell.txt", "Bye.\n");
    let second = commit(&place.dir, "other.txt", "Other.\n");
    crate::head::keep(&place, &first).await.unwrap();
    git::remove(&repo.project, &place).await.unwrap();
    run(r, &["branch", "-D", &place.branch]);
    let known = Known::default();
    let head = |changed: Option<Changes>| changed.expect("the kept head").head;
    assert_eq!(
        head(known.changed(&repo.project, MAIN, WORK, &place).await.unwrap()),
        first
    );
    // The reference moves, which nothing but a worktree does: what was read stays what it was.
    run(r, &["update-ref", &crate::head::kept(&place), &second]);
    assert_eq!(
        head(known.changed(&repo.project, MAIN, WORK, &place).await.unwrap()),
        first
    );
    assert_eq!(
        head(
            Known::default()
                .changed(&repo.project, MAIN, WORK, &place)
                .await
                .unwrap()
        ),
        second
    );
}

// A look reads the head and records it; the list and a diff, which the window asks for at any time, are of that head
// and not of one the agent committed since, so that they agree with the count the look gave. Before, each of them read
// the branch again, and a window opened during a round listed files the count did not hold.
#[tokio::test]
async fn the_count_the_list_and_a_diff_are_of_the_head_the_last_look_read_until_the_next_look() {
    let (repo, place) = started().await;
    let known = Known::default();
    let first = commit(&place.dir, "farewell.txt", "Bye.\n");
    let counted = looked(&known, &repo, &place).await;
    assert_eq!(counted.map(|stat| stat.files), Some(1));
    commit(&place.dir, "other.txt", "Other.\n");
    let changes = listed(&known, &repo, &place).await;
    assert_eq!(changes.head, first);
    assert_eq!(files(&changes), [("farewell.txt", 1, 0, false)]);
    let diff = |path: &'static str| known.diff(&repo.project, MAIN, (WORK, &place), path);
    assert_eq!(
        diff("other.txt").await.unwrap(),
        None,
        "a file only the new commit changed"
    );
    assert!(diff("farewell.txt").await.unwrap().is_some());
    // The next look reads the new head, and the list and the diff go on to it with the count.
    let counted = looked(&known, &repo, &place).await;
    assert_eq!(counted.map(|stat| stat.files), Some(2));
    let changes = listed(&known, &repo, &place).await;
    assert_eq!(
        files(&changes),
        [("farewell.txt", 1, 0, false), ("other.txt", 1, 0, false)]
    );
    assert!(diff("other.txt").await.unwrap().is_some());
}

// A head read while the worktree was there is not the work's last: once the worktree is gone, the head kept under the
// engine's reference is, and it may be a later commit than the last look saw.
#[tokio::test]
async fn once_the_worktree_is_gone_the_kept_head_replaces_the_head_a_look_read_while_it_was_there() {
    let (repo, place) = started().await;
    let r = &repo.project.repo;
    let known = Known::default();
    commit(&place.dir, "farewell.txt", "Bye.\n");
    let counted = looked(&known, &repo, &place).await;
    assert_eq!(counted.map(|stat| stat.files), Some(1));
    let last = commit(&place.dir, "other.txt", "Other.\n");
    crate::head::keep(&place, &last).await.unwrap();
    git::remove(&repo.project, &place).await.unwrap();
    run(r, &["branch", "-D", &place.branch]);
    let counted = looked(&known, &repo, &place).await;
    assert_eq!(counted.map(|stat| stat.files), Some(2));
    let changes = listed(&known, &repo, &place).await;
    assert_eq!(changes.head, last);
}

#[tokio::test]
async fn once_the_worktree_is_gone_a_file_s_diff_is_taken_between_the_base_and_the_kept_head() {
    let (repo, place, _) = committed_and_gone().await;
    let known = Known::default();
    let diff = known
        .diff(&repo.project, MAIN, (WORK, &place), "farewell.txt")
        .await
        .unwrap()
        .expect("changed");
    assert!(diff.text.contains("+Bye."), "{}", diff.text);
    assert_eq!((diff.path.as_str(), diff.cut), ("farewell.txt", None));
    assert_eq!(
        known
            .diff(&repo.project, MAIN, (WORK, &place), "greeting.txt")
            .await
            .unwrap(),
        None
    );
}

// The diff git gives of a file, over its bound, is cut by it. The bound falling inside a letter of two bytes is held by
// the test of the cut alone, `a_diff_longer_than_its_bound_is_cut_at_a_character_saying_its_length`.
#[tokio::test]
async fn a_diff_over_its_bound_is_cut_at_a_character_with_its_whole_length_said() {
    let (repo, place) = started().await;
    // Each line of the diff is four bytes, one of them a two-byte letter: some 1.2 megabytes, with the cut among them.
    commit(&place.dir, "big.txt", &"é\n".repeat(300_000));
    let diff = (Known::default()
        .diff(&repo.project, MAIN, (WORK, &place), "big.txt")
        .await
        .unwrap())
    .expect("changed");
    assert!(diff.cut.is_some_and(|whole| whole as usize > DIFF), "{:?}", diff.cut);
    assert!(
        diff.text.len() <= DIFF && diff.text.len() + 4 > DIFF,
        "{}",
        diff.text.len()
    );
}

// The look at what a work changed reads commits in the repository and never its worktree, so a filter the configuration
// names, which git runs on a tracked file of the worktree whose time changed, is not run, and the look is not refused.
#[tokio::test]
async fn a_filter_the_configuration_names_is_not_run_by_a_look() {
    let (repo, place) = started().await;
    commit(&place.dir, "farewell.txt", "Bye.\n");
    let (program, marked) = (repo.data.join("clean"), repo.data.join("clean-ran"));
    crate::git::tests::marking(&program, &marked);
    crate::git::tests::filtering(&repo.project.repo, &program, &place.dir.join("greeting.txt"));
    let known = Known::default();
    let counted = looked(&known, &repo, &place).await;
    assert_eq!(counted.map(|stat| stat.files), Some(1));
    let diff = known.diff(&repo.project, MAIN, (WORK, &place), "farewell.txt").await;
    assert!(diff.unwrap().is_some());
    assert!(!marked.exists(), "the clean filter was run");
}

// How often a look at what a work changed starts git, which the page asks for once for each new record of a work: the
// first look of the process writes the repository's commit-graph, once, with the one start that changes it; the first
// look at a head reads the head, works out where the branch left main and what the head changed; a look at the
// same head again reads only the head. What the worktree holds, committed or not, adds no start, and the list of files
// after a look starts none. Before, the first look read with git 8 times and one at the same head 5.
#[tokio::test]
async fn the_look_at_what_a_work_changed_starts_git_this_often() {
    let (repo, place) = started().await;
    commit(&place.dir, "farewell.txt", "Bye.\n");
    std::fs::write(place.dir.join("greeting.txt"), "Hello.\nHi.\n").unwrap();
    std::fs::write(place.dir.join("notes.txt"), "One\n").unwrap();
    let known = Known::default();
    let (first, starts) =
        crate::git::tests::starts::counted(&repo, known.stat(&repo.project, MAIN, (WORK, &place))).await;
    first.expect("the work is looked at");
    crate::git::tests::starts::made(&starts, &[("git change", 1), ("git read", 4)]);
    let (again, starts) =
        crate::git::tests::starts::counted(&repo, known.stat(&repo.project, MAIN, (WORK, &place))).await;
    again.expect("the work is looked at again");
    crate::git::tests::starts::made(&starts, &[("git read", 1)]);
    let (listing, starts) =
        crate::git::tests::starts::counted(&repo, known.changed(&repo.project, MAIN, WORK, &place)).await;
    listing.expect("the files are listed");
    crate::git::tests::starts::made(&starts, &[("git read", 0)]);
}

// Where main moved on after the work's branch left it, the base takes two starts of git, the look for the head's landing
// and the query of the commits of main it holds: with the head's and the numbers' starts, a first look reads with git
// four times, after the process's one write of the commit-graph.
#[tokio::test]
async fn the_look_at_a_work_main_moved_on_from_reads_with_git_four_times() {
    let (repo, place) = started().await;
    commit(&place.dir, "farewell.txt", "Bye.\n");
    commit(&repo.project.repo, "elsewhere.txt", "Not the work's.\n");
    let known = Known::default();
    let (first, starts) =
        crate::git::tests::starts::counted(&repo, known.stat(&repo.project, MAIN, (WORK, &place))).await;
    first.expect("the work is looked at");
    crate::git::tests::starts::made(&starts, &[("git change", 1), ("git read", 4)]);
}
