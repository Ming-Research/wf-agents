//! How often each operation of the GitHub host starts git, counted as `crate::git::tests::starts` counts it. GitHub is a
//! bare repository in the test's directory, which the fake of GitHub's API works in with git of its own, started
//! without `build`, so that only the engine's starts are counted.

use super::*;
use crate::git::tests::starts::{counted, made};

/// One look of the watch of main: the repository's configuration, then main's head fetched from GitHub, and the local
/// main branch read to see whether it follows it.
#[tokio::test]
async fn a_look_of_the_watch_of_main_on_github() {
    let hub = Hub::new();
    let look = async {
        crate::git::repository_configuration(&hub.repo.project).await?;
        hub.host.main().await
    };
    let (head, starts) = counted(&hub.repo, look).await;
    head.expect("main's head is read");
    made(&starts, &[("git read", 3), ("git remote", 1)]);
}

/// A read of the branches on GitHub, for a look of the architect's at them: the repository's configuration, then every
/// branch listed in one request. The list of the open pull requests names only the branches that have one, so the
/// branches are read by a start of their own.
#[tokio::test]
async fn a_read_of_the_branches_on_github() {
    let hub = Hub::new();
    let (branches, starts) = counted(&hub.repo, hub.host.branches()).await;
    branches.expect("the branches are read");
    made(&starts, &[("git read", 1), ("git remote", 1)]);
}

/// The start of a new work, from main's head on GitHub, whose read also looks at the local main branch, and which looks
/// in git's listing of the worktrees for one whose add was cut before it makes the work's.
#[tokio::test]
async fn the_start_of_a_new_work_on_github() {
    let hub = Hub::new();
    let place = hub.place();
    let (started, starts) = counted(
        &hub.repo,
        crate::acts::start(
            &hub.repo.project,
            &hub.host,
            &branch(&place),
            &Mutex::new(()),
            &crate::held::Stop::never(),
        ),
    )
    .await;
    started.expect("the work starts");
    // The writing of the files and the unlocking after it are the engine's own starts, as on the local host.
    made(&starts, &[("git read", 6), ("git change", 4), ("git remote", 1)]);
}

/// What the check asks the host before it judges: who made the commits the work's head brings, the repository's
/// configuration and the push of the head to its branch, its pull request, and the messages of the work's commits read
/// for the commit to land.
#[tokio::test]
async fn the_landing_on_github() {
    let hub = Hub::new();
    hub.committed().await;
    let place = hub.place();
    let (landing, starts) = counted(&hub.repo, hub.landing_said(&branch(&place), &mut Stop::never())).await;
    assert!(landing.message.starts_with("Greet the user (PR1)"), "{landing:?}");
    made(&starts, &[("git read", 3), ("git remote", 1)]);
}

/// The verdict on the commit to land, whose full workflows pass: who made the commits it brings, the repository's
/// configuration and its push to the check's own branch, the workflows' runs.
#[tokio::test]
async fn the_verdict_of_github() {
    let hub = Hub::new();
    hub.committed().await;
    let checked = hub.landing().await;
    hub.green(&checked);
    let (place, main, mut stop) = (hub.place(), hub.main_on_github(), Stop::never());
    let (branch, repository) = (branch(&place), Mutex::new(()));
    let verdict = (hub.host).verdict_at(&branch, &checked, &main, hub.round(), &repository, &mut stop);
    let (verdict, starts) = counted(&hub.repo, verdict).await;
    verdict.expect("the commit is judged").expect("it is not stopped");
    made(&starts, &[("git read", 2), ("git remote", 1)]);
}

/// The merge of a checked work's pull request: the work's head read, main fetched and the commit checked found to have
/// it as its parent, who made the commits it brings read, and its push; the repository's configuration read before the
/// fetch and before the push; the local main branch is read as main is.
#[tokio::test]
async fn the_merge_on_github() {
    let hub = Hub::new();
    hub.committed().await;
    let checked = hub.landing().await;
    hub.pushed_and_checked_after(checked.clone()).await;
    let (merged, starts) = counted(&hub.repo, hub.merge(&checked)).await;
    merged.expect("it merges");
    made(&starts, &[("git read", 6), ("git remote", 2)]);
}
