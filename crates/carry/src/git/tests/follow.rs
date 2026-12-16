//! The local main branch following the main the host fetched ([`follow_main`]): moved forward where it can be moved
//! without losing anything, and left, with the reason, where it cannot.

use super::{Repo, commit, run, write_ignored};
use crate::git::{Followed, follow_main};

/// A repository whose main is checked out, with a commit of `weather.txt` on another branch `fetched` that is main's
/// head and one commit more; gives the repository and that commit. The checkout is on `main` unless the test moves it.
fn behind() -> (Repo, String) {
    let repo = Repo::new("true");
    let dir = &repo.project.repo;
    run(dir, &["switch", "-q", "-c", "fetched"]);
    let head = commit(dir, "weather.txt", "Sunny.\n");
    run(dir, &["switch", "-q", "main"]);
    (repo, head)
}

#[tokio::test]
async fn a_main_that_no_directory_holds_is_moved_to_the_fetched_head() {
    let (repo, head) = behind();
    run(&repo.project.repo, &["switch", "-q", "fetched"]);
    let followed = follow_main(&repo.project, &head).await.expect("it is read");
    assert_eq!(followed, Followed::Moved);
    assert_eq!(run(&repo.project.repo, &["rev-parse", "refs/heads/main"]), head);
}

#[tokio::test]
async fn a_main_checked_out_clean_is_moved_with_its_files() {
    let (repo, head) = behind();
    let dir = &repo.project.repo;
    write_ignored(dir, "notes.txt", "Mine.\n");
    assert_eq!(follow_main(&repo.project, &head).await, Ok(Followed::Moved));
    assert_eq!(run(dir, &["rev-parse", "refs/heads/main"]), head);
    assert_eq!(std::fs::read_to_string(dir.join("weather.txt")).unwrap(), "Sunny.\n");
    assert_eq!(std::fs::read_to_string(dir.join("notes.txt")).unwrap(), "Mine.\n");
}

#[tokio::test]
async fn fetched_main_that_would_overwrite_an_ignored_file_leaves_main_and_the_file() {
    let (repo, head) = behind();
    let dir = &repo.project.repo;
    let was = run(dir, &["rev-parse", "refs/heads/main"]);
    write_ignored(dir, "weather.txt", "Mine.\n");

    let result = follow_main(&repo.project, &head).await;

    assert_eq!(std::fs::read_to_string(dir.join("weather.txt")).unwrap(), "Mine.\n");
    assert_eq!(run(dir, &["rev-parse", "refs/heads/main"]), was);
    assert_eq!(run(dir, &["status", "--porcelain", "--untracked-files=no"]), "");
    let Ok(Followed::Left(why)) = result else {
        panic!("the checkout and main are left: {result:?}");
    };
    assert!(why.contains("weather.txt") && why.contains("untracked"), "{why}");
}

#[tokio::test]
async fn a_main_checked_out_in_another_directory_is_moved_there() {
    let (repo, head) = behind();
    let (repo_dir, other) = (&repo.project.repo, repo.data.join("other"));
    run(repo_dir, &["switch", "-q", "fetched"]);
    run(
        repo_dir,
        &["worktree", "add", "-q", &other.display().to_string(), "main"],
    );
    assert_eq!(follow_main(&repo.project, &head).await, Ok(Followed::Moved));
    assert_eq!(std::fs::read_to_string(other.join("weather.txt")).unwrap(), "Sunny.\n");
    assert_eq!(run(&other, &["rev-parse", "HEAD"]), head);
}

#[tokio::test]
async fn a_checkout_with_a_change_not_committed_keeps_its_main_its_files_and_its_change() {
    let (repo, head) = behind();
    let dir = &repo.project.repo;
    let was = run(dir, &["rev-parse", "refs/heads/main"]);
    std::fs::write(dir.join("greeting.txt"), "Mine.\n").unwrap();
    let Ok(Followed::Left(why)) = follow_main(&repo.project, &head).await else {
        panic!("a checkout that holds a change is left");
    };
    assert!(why.contains("changes that are not committed"), "{why}");
    assert_eq!(run(dir, &["rev-parse", "refs/heads/main"]), was);
    assert_eq!(std::fs::read_to_string(dir.join("greeting.txt")).unwrap(), "Mine.\n");
    assert!(!dir.join("weather.txt").exists());
}

#[tokio::test]
async fn a_change_not_committed_in_another_directory_that_holds_main_leaves_it_and_names_that_directory() {
    let (repo, head) = behind();
    let (dir, other) = (&repo.project.repo, repo.data.join("other"));
    run(dir, &["switch", "-q", "fetched"]);
    run(dir, &["worktree", "add", "-q", &other.display().to_string(), "main"]);
    std::fs::write(other.join("greeting.txt"), "Mine.\n").unwrap();
    let Ok(Followed::Left(why)) = follow_main(&repo.project, &head).await else {
        panic!("a directory that holds a change is left");
    };
    assert!(why.contains("changes that are not committed"), "{why}");
    assert!(why.contains("other"), "it says which directory: {why}");
}

#[tokio::test]
async fn a_main_that_holds_a_commit_the_fetched_head_does_not_is_left() {
    let (repo, head) = behind();
    let dir = &repo.project.repo;
    let own = commit(dir, "own.txt", "Mine.\n");
    let Ok(Followed::Left(why)) = follow_main(&repo.project, &head).await else {
        panic!("a main that diverged is left");
    };
    assert!(why.contains("not behind"), "{why}");
    assert_eq!(run(dir, &["rev-parse", "refs/heads/main"]), own);
}

#[tokio::test]
async fn a_main_at_the_fetched_head_is_the_same_and_no_main_is_made() {
    let (repo, head) = behind();
    let dir = &repo.project.repo;
    let main = run(dir, &["rev-parse", "refs/heads/main"]);
    assert_eq!(follow_main(&repo.project, &main).await, Ok(Followed::Same));
    run(dir, &["switch", "-q", "fetched"]);
    run(dir, &["branch", "-q", "-D", "main"]);
    assert_eq!(follow_main(&repo.project, &head).await, Ok(Followed::Absent));
    let made = crate::git::said(
        crate::programs::Git::Read,
        dir,
        &["rev-parse", "--verify", "--quiet", "refs/heads/main"],
    )
    .await
    .unwrap();
    assert!(!made.ok, "no main is made");
}

#[tokio::test]
async fn a_merge_under_way_in_a_clean_checkout_keeps_its_main_and_its_files() {
    let (repo, head) = behind();
    let dir = &repo.project.repo;
    let was = run(dir, &["rev-parse", "refs/heads/main"]);
    // A merge under way leaves the commit it merges in `MERGE_HEAD`, and no change that status lists.
    std::fs::write(dir.join(".git/MERGE_HEAD"), format!("{head}\n")).unwrap();
    assert_eq!(run(dir, &["status", "--porcelain", "--untracked-files=no"]), "");
    let Ok(Followed::Left(why)) = follow_main(&repo.project, &head).await else {
        panic!("a checkout with a merge under way is left");
    };
    assert!(why.contains("a merge is under way"), "{why}");
    assert_eq!(run(dir, &["rev-parse", "refs/heads/main"]), was);
    assert!(!dir.join("weather.txt").exists());
}
