//! Who the commits of a round are by: every commit of the work is by the installation's identity, which each round's
//! git is given, and a round of a line that may change the work whose branch holds a commit not on main by another, as
//! author or as committer, has its return sent back naming it, whatever kind of return it is.

use decide::run::Unmet;
use decide::{Decision, End, RunId};
use service::Act;
use work::Given;

use crate::real::{Fake, Real, ended};

/// The message of each round of the build, in the order the fake was run.
fn builds(real: &Real) -> Vec<String> {
    let calls = real.calls();
    (calls.iter().filter(|call| call.of("Build")))
        .map(|call| call.stdin.clone())
        .collect()
}

/// The commit a return was sent back for, where it was sent back for one commit by another than the identity of the
/// tests' installation, `Tester <tester@example.com>`, made as `Other <other@example.com>`; panics otherwise.
fn the_commit_by_another(given: Option<&Given>) -> String {
    let Some(Given::SentBack(found)) = given else {
        panic!("the return was not sent back: {given:?}");
    };
    let [
        Unmet::NotByIdentity {
            commit,
            author,
            committer,
            identity,
        },
    ] = found.as_slice()
    else {
        panic!("{found:?}");
    };
    let other = "Other <other@example.com>";
    assert_eq!((author.as_str(), committer.as_str()), (other, other));
    assert_eq!(identity, "Tester <tester@example.com>");
    commit.clone()
}

// The build commits as another by setting git's variables in its own command, which the round's cannot outweigh: its
// return is sent back naming the commit and who made it, and the round that makes the commit again by the identity
// hands in, and the work merges. Fails where the round's end looks at no commit, or where a send-back does not name it.
#[tokio::test]
async fn a_build_whose_commit_is_by_another_is_sent_back_naming_it_until_it_is_made_again_by_the_identity() {
    let fake = Fake {
        build_commits_as_another: true,
        ..Fake::default()
    };
    let mut real = Real::trial(fake);
    let work = real.add().await;
    real.act(work, Act::Resume);
    real.until(|real| ended(&real.decision(work))).await;
    assert_eq!(real.decision(work), Decision::Ended(End::Merged));
    let kept = real.work(work);
    let build = real.run_of(work, "build");
    let commit = the_commit_by_another(kept.given.get(&(build, 2)));
    assert_eq!(kept.given.get(&(build, 3)), None, "the second round made it again");
    let builds = builds(&real);
    assert_eq!(builds.len(), 2, "the build ran twice: its return was sent back once");
    let said = format!("The commit {commit} is by Other <other@example.com>, committed by Other <other@example.com>");
    assert!(builds[1].contains(&said), "{}", builds[1]);
}

// A return that asks for a call is looked at as one that hands in: what it asks for runs on the branch, and a commit by
// another would leave the machine with it. Fails where only a return that hands in is looked at.
#[tokio::test]
async fn a_build_that_asks_for_a_call_with_a_commit_by_another_is_sent_back_before_the_call_runs() {
    let fake = Fake {
        build_then_asks: true,
        build_commits_as_another: true,
        ..Fake::default()
    };
    let mut real = Real::trial(fake);
    let work = real.add().await;
    real.act(work, Act::Resume);
    real.until(|real| ended(&real.decision(work))).await;
    let kept = real.work(work);
    let runs: Vec<RunId> = (kept.records.started.iter())
        .filter(|started| started.cell.as_str() == "build")
        .map(|started| started.run)
        .collect();
    let asked = runs[0];
    the_commit_by_another(kept.given.get(&(asked, 2)));
    assert_eq!(
        kept.given.get(&(asked, 3)),
        None,
        "the second round asked by the identity"
    );
}
