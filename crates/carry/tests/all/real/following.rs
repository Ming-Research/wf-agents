//! A work that follows main, through the real carriers (decision a-work-that-follows-main-has-no-branch): the act
//! `place` makes the work's directory at the head of main, on no branch, and hands in where it is; before each new run
//! of a cell on a line that follows main, the directory is moved to the head of main the watch of main last said, and
//! the design tree is read at the directory; a head it cannot be moved to fails the round before its program starts.

use decide::run::Failure;
use decide::{BlockId, Writer};
use store::WorkNumber;
use work::Back;

use crate::real::tree::versions;
use crate::real::{Fake, On, Real, beside, git_in};

/// A whole id of a commit that the tests' repository does not hold.
const NO_COMMIT: &str = "0123456789abcdef0123456789abcdef01234567";

/// The commit the work's directory holds, and the name of what it is on: `HEAD` where it is on no branch.
fn directory_at(real: &Real, work: WorkNumber) -> (String, String) {
    let dir = real.place(work).dir;
    (
        git_in(&dir, &["rev-parse", "HEAD"]),
        git_in(&dir, &["rev-parse", "--abbrev-ref", "HEAD"]),
    )
}

/// The work's item added, the watch of main saying main's head, and the work let on until its plan's first run has
/// finished; gives the work and the head said.
async fn placed_and_planned(real: &mut Real) -> (WorkNumber, String) {
    let work = real.add().await;
    let head = git_in(&real.repo, &["rev-parse", "main"]);
    real.outside("main", &format!("Main is at {head}."));
    real.let_on(work);
    real.until(|real| real.finished(work) == ["place", "plan"]).await;
    (work, head)
}

// The act `place` makes the directory at main's head, on no branch, and hands in where it is and that commit in the
// words beside the flows; the design tree is read there as it is made. Once the watch of main says a new head, the
// plan's next run begins in the directory moved to that head, still on no branch: the tree, which main changed, is read
// there before the round's program starts, and put into the round. Fails where the carrier does not move the directory
// before a new run, reads the tree on a branch the work does not have, or the act hands in other than where the
// directory is.
#[tokio::test]
async fn a_new_run_of_a_work_that_follows_main_begins_in_its_directory_moved_to_mains_new_head() {
    let mut real = Real::open(On::Follows, Fake::default(), None, "true");
    let (work, first) = placed_and_planned(&mut real).await;
    let place = real.place(work);
    assert_eq!(directory_at(&real, work), (first.clone(), "HEAD".to_string()));
    let kept = real.work(work);
    let block = BlockId::from("place");
    let placed = (decide::versions(&kept.records).remove(&block)).expect("the place is handed in");
    assert_eq!(placed.len(), 1, "the place is handed in once");
    assert!(matches!(placed[0].by, Writer::Run(_)), "the act's run handed it in");
    let worktree = place.dir.display().to_string();
    let words = beside().acts.place.text;
    let said = flow::agents::fill(&words, &[("worktree", &worktree), ("commit", &first), ("main", "main")]);
    assert_eq!(
        *kept.contents[&(block, placed[0].at)].read().expect("the text is held"),
        *said
    );
    // Main moves by a file of the design tree, and the watch says its new head.
    std::fs::write(real.repo.join("design/later.md"), "Later.\n").expect("the file is written");
    git_in(&real.repo, &["add", "design/later.md"]);
    git_in(&real.repo, &["commit", "-q", "-m", "Main moved"]);
    let second = git_in(&real.repo, &["rev-parse", "main"]);
    real.outside("main", &format!("Main is at {second}."));
    real.until(|real| real.finished(work) == ["place", "plan", "plan"])
        .await;
    assert_eq!(directory_at(&real, work), (second.clone(), "HEAD".to_string()));
    let calls = real.calls();
    assert_eq!(calls.len(), 2, "one call for each run of the plan");
    assert!(
        calls.iter().all(|call| call.dir == place.dir),
        "each round runs in the work's directory"
    );
    // The tree has two versions, each read at the directory from outside: the place's at main's first head, and the
    // move's at its second, which the plan's second run was given as it began.
    let versions = versions(&real, work);
    let read: Vec<(&str, bool)> = (versions.iter())
        .map(|(commit, _, by_a_run)| (commit.as_str(), *by_a_run))
        .collect();
    assert_eq!(read, [(first.as_str(), false), (second.as_str(), false)]);
    let tree = git_in(&real.repo, &["rev-parse", &format!("{second}:design")]);
    assert_eq!(versions[1].1, tree);
    let run = real.run_of(work, "plan");
    let kept = real.work(work);
    let put = (kept.records.put_in.iter()).filter(|put| put.run == run);
    assert_eq!(put.map(|put| put.block.as_str()).collect::<Vec<_>>(), ["tree"]);
}

// A head of main the work's directory cannot be moved to, a commit the repository does not hold, fails the plan's new
// round before its program starts, saying why, and the work waits; the directory stays where it was. Fails where the
// round runs in a directory the move left behind, or its failure does not say the move.
#[tokio::test]
async fn a_head_of_main_the_directory_cannot_be_moved_to_fails_the_round_before_its_program_starts() {
    let mut real = Real::open(On::Follows, Fake::default(), None, "true");
    let (work, head) = placed_and_planned(&mut real).await;
    real.outside("main", &format!("Main is at {NO_COMMIT}."));
    real.until(|real| real.failures == 1).await;
    let run = real.run_of(work, "plan");
    let kept = real.work(work);
    let Some(Back::Failed { why, failure, .. }) = kept.back.get(&(run, 1)).map(|b| &**b) else {
        panic!("the plan's round did not fail: {:?}", kept.back);
    };
    assert_eq!(*failure, Failure::Other);
    assert!(
        why.contains("the work's directory could not be moved to the head of main: "),
        "{why}"
    );
    assert!(decide::pause(&kept.records).is_some(), "the work waits");
    assert_eq!(real.calls().len(), 1, "no program was started for the round");
    assert_eq!(directory_at(&real, work), (head, "HEAD".to_string()));
}
