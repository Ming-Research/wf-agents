//! One installation, several projects: each work runs in the repository of its item's project and merges into that
//! project's main, and an item of one project may depend on an item of another, waiting for it as for one of its own.

use std::path::PathBuf;

use decide::{Decision, End};
use service::Act;

use crate::real::{Fake, On, Real, ended, git_in};

#[tokio::test]
async fn two_projects_in_one_installation_each_work_in_its_own_repository() {
    let mut other = PathBuf::new();
    let mut real = Real::open_as(On::Acts, Fake::default(), None, "true", |before| {
        other = before.project("other");
    });
    let ours = real.add().await;
    real.project = "other".to_string();
    let theirs = real.add().await;
    // One after the other, so that the fake command line is called by one round at a time.
    for work in [ours, theirs] {
        real.act(work, Act::Resume { why: None });
        real.until(|real| ended(&real.decision(work))).await;
    }
    for work in [ours, theirs] {
        assert_eq!(real.decision(work), Decision::Ended(End::Merged));
        assert_eq!(real.finished(work), ["start", "build", "check", "merge"]);
    }
    // Each work's branch is in its own project's repository, and each merged into its own project's main.
    let (our_branch, their_branch) = (real.place(ours).reference(), real.place(theirs).reference());
    let has = |repo: &std::path::Path, reference: &str| {
        let refs = git_in(repo, &["for-each-ref", "--format=%(refname)"]);
        refs.lines().any(|line| line == reference)
    };
    assert!(has(&real.repo, &our_branch) && !has(&real.repo, &their_branch));
    assert!(has(&other, &their_branch) && !has(&other, &our_branch));
    // The head of each main is the merge of its own work's branch.
    let merged = |repo: &std::path::Path, reference: &str| {
        let parents = git_in(repo, &["log", "-1", "--format=%P", "main"]);
        let head = git_in(repo, &["rev-parse", reference]);
        parents.split(' ').nth(1) == Some(head.as_str())
    };
    assert!(merged(&real.repo, &our_branch) && merged(&other, &their_branch));
}

#[tokio::test]
async fn an_item_of_one_project_waits_for_the_item_of_another_it_depends_on() {
    let mut real = Real::open_as(On::Deliver, Fake::default(), None, "true", |before| {
        before.project("other");
    });
    let first = real.add_made_of(&[]).await;
    real.project = "other".to_string();
    let second = real.add_made_of(&[real.item_of(first)]).await;
    real.act(second, Act::Resume { why: None });
    // Let on, it waits for the item of the other project and runs nothing.
    assert!(
        matches!(real.decision(second), Decision::Wait { .. }),
        "{:?}",
        real.decision(second)
    );
    assert!(real.finished(second).is_empty());
    real.act(first, Act::Resume { why: None });
    real.until(|real| ended(&real.decision(second))).await;
    assert_eq!(real.decision(first), Decision::Ended(End::Merged));
    assert_eq!(real.decision(second), Decision::Ended(End::Merged));
    assert_eq!(real.finished(second), ["V1"]);
}
