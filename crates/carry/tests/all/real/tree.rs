//! The design tree on the work's branch as a block of the work: a version where the start made the branch, where the
//! branch took main in as a run started, and where a round of the work committed to the tree, which that round's run
//! hands in; and a block whose lines name entries of the tree, checked as it is handed in and given as the entries it
//! names; and a change of the tree held to the forms of the tree's rules.

use decide::run::Unmet;
use decide::{RunId, Writer};
use service::Act;
use store::WorkNumber;
use work::Given;

use crate::real::uncommitted::plan_while_waiting;
use crate::real::{FORMED_FILE, Fake, GREETING_ENTRY, GREETING_FILE, NO_SUCH_ENTRY, On, Real, ended, git_in};

/// Each version of the tree block of the work, as its content, the commit and the id of the tree, with whether a run
/// wrote it.
pub(super) fn versions(real: &Real, work: WorkNumber) -> Vec<(String, String, bool)> {
    let kept = real.work(work);
    let block = decide::BlockId::from("tree");
    let versions = decide::versions(&kept.records).remove(&block).unwrap_or_default();
    (versions.into_iter())
        .map(|v| {
            let content = kept.contents[&(block.clone(), v.at)].read().expect("the text is held");
            let (commit, tree) = content.split_once(' ').expect("a commit and a tree");
            (commit.to_string(), tree.to_string(), matches!(v.by, Writer::Run(_)))
        })
        .collect()
}

/// The subject of the commit and the number of its parents.
pub(super) fn commit(real: &Real, commit: &str) -> (String, usize) {
    let subject = git_in(&real.repo, &["log", "-1", "--format=%s", commit]);
    let parents = git_in(&real.repo, &["log", "-1", "--format=%P", commit]);
    (subject, parents.split_whitespace().count())
}

#[tokio::test]
async fn the_start_and_a_round_that_commits_to_the_design_tree_each_make_a_version() {
    let fake = Fake {
        design: true,
        ..Fake::default()
    };
    let mut real = Real::open(On::Acts, fake, None, "true");
    let main = git_in(&real.repo, &["rev-parse", "main"]);
    let work = real.add().await;
    real.let_on(work);
    real.until(|real| ended(&real.decision(work))).await;
    let versions = versions(&real, work);
    assert_eq!(versions.len(), 2, "{versions:?}");
    // The start made the branch from main: the first version is main's, before any round of an agent, and no round's
    // commit, written from outside.
    assert_eq!(versions[0].0, main);
    let tree = git_in(&real.repo, &["rev-parse", &format!("{main}:design")]);
    assert_eq!(versions[0].1, tree);
    assert!(!versions[0].2, "{versions:?}");
    // The build committed to the tree: the second is that commit's, which the build's run handed in.
    assert_eq!(commit(&real, &versions[1].0), ("Build the greeting".to_string(), 1));
    assert_ne!(versions[1].1, tree);
    assert!(versions[1].2, "{versions:?}");
}

// The build commits a decision of the design tree that has no line of an approach turned down, which the tree's rules
// require, and hands in its change: the return is sent back, told the file, the line and what is wrong, and told once;
// its next return, with the decision written as the rules say, is taken. The change to the tree is the work's own, and
// the check before the merge, on the commit that would merge, finds it in its forms.
#[tokio::test]
async fn a_change_that_leaves_the_design_tree_out_of_its_forms_is_sent_back_until_it_is_in_them() {
    let fake = Fake {
        ill_formed_tree: true,
        ..Fake::default()
    };
    let mut real = Real::trial(fake);
    let work = real.add().await;
    real.let_on(work);
    real.until(|real| ended(&real.decision(work))).await;
    let kept = real.work(work);
    let build = real.run_of(work, "build");
    let line = format!(
        "{FORMED_FILE}:6: decision formed-wrong: a decision has a `rejected` or a `replaced` line, or more, under its \
         first line"
    );
    let unformed = Unmet::TreeForm {
        lines: vec![line.clone()],
    };
    assert_eq!(kept.given.get(&(build, 2)), Some(&Given::SentBack(vec![unformed])));
    assert_eq!(kept.given.get(&(build, 3)), None, "taken at its second round");
    let calls = real.calls();
    let told = calls
        .iter()
        .filter(|call| call.of("Build") && call.stdin.contains(&format!("fix them all:\n{line}")));
    assert_eq!(told.count(), 1, "the build is told once what is wrong with the tree");
}

// The run entered for the results goes on in the same worktree, and another cell may run in it while the call is out:
// the tree the build committed as it asked is held to its forms in that return, before the call runs, and the plan that
// replies meanwhile is not held for it. About a second alone, on the fake agent; it catches a look at the tree left out
// of a return that asks for calls.
#[tokio::test]
async fn a_build_that_asks_for_a_call_with_the_tree_out_of_its_forms_is_sent_back_before_its_call_runs() {
    let fake = Fake {
        ill_formed_tree: true,
        build_then_asks: true,
        ..Fake::default()
    };
    let mut real = Real::open(On::PlanWords, fake, None, "true");
    let work = real.add().await;
    real.let_on(work);
    real.until(|real| !real.work(work).records.halted.is_empty()).await;
    assert_eq!(
        real.work(work).records.halted.len(),
        1,
        "one call ran, after the send-back"
    );
    let say = Act::Say {
        to: engine::spoken::To::Cell("plan".into()),
        words: "Does the plan still hold?".to_string(),
    };
    let (reply, result) = plan_while_waiting(&mut real, work, say).await;
    assert_eq!(
        real.work(work).given.get(&(reply, 2)),
        None,
        "the reply was taken at once"
    );
    real.take(result);
    real.until(|real| ended(&real.decision(work)) || real.failures > 0 || real.holds > 0)
        .await;
    let kept = real.work(work);
    let runs: Vec<RunId> = (kept.records.started.iter())
        .filter(|started| started.cell.as_str() == "build")
        .map(|started| started.run)
        .collect();
    let [asked, results] = runs[..] else {
        panic!("the build ran twice: {runs:?}");
    };
    let line = format!(
        "{FORMED_FILE}:6: decision formed-wrong: a decision has a `rejected` or a `replaced` line, or more, under its \
         first line"
    );
    let unformed = Unmet::TreeForm { lines: vec![line] };
    assert_eq!(kept.given.get(&(asked, 2)), Some(&Given::SentBack(vec![unformed])));
    assert_eq!(
        kept.given.get(&(asked, 3)),
        None,
        "the round that put the tree right left it in its forms"
    );
    assert_eq!(
        kept.given.get(&(results, 2)),
        None,
        "the return that handed in was not held"
    );
}

// A line that only reads changes nothing of the work, and a commit of the tree it leaves is the outside's: its return
// is taken as it is, whatever the tree holds. Well under a second alone, on the fake agent; it catches a look at the
// tree made on the return of a line that cannot put it right.
#[tokio::test]
async fn a_review_that_leaves_the_design_tree_out_of_its_forms_is_not_sent_back() {
    let fake = Fake {
        review_commits_an_ill_formed_tree: true,
        ..Fake::default()
    };
    let mut real = Real::trial(fake);
    let work = real.add().await;
    real.let_on(work);
    let reviewed = |real: &Real| {
        let kept = real.work(work);
        let Some(started) = (kept.records.started.iter().rev()).find(|started| started.cell.as_str() == "review")
        else {
            return false;
        };
        let run = started.run;
        (kept.records.finished.iter()).any(|finished| finished.run == run) || kept.given.contains_key(&(run, 2))
    };
    real.until(reviewed).await;
    let kept = real.work(work);
    let review = real.run_of(work, "review");
    assert_eq!(
        kept.given.get(&(review, 2)),
        None,
        "the review's return was taken as it was"
    );
    assert!(
        (kept.records.finished.iter()).any(|finished| finished.run == review),
        "the review's run ended with its return"
    );
    let calls = real.calls();
    let reviewed = calls.iter().find(|call| call.of("Review")).expect("the review ran");
    let head = git_in(&reviewed.dir, &["log", "-1", "--format=%s"]);
    assert_eq!(
        head, "Write the tree",
        "the review left the ill-formed tree as the work's head"
    );
}

// The plan names entries of the design tree with a line that names none, and is sent back for that line alone; its
// next return is taken. The review, on another line, reads the entries: it is given each named entry whole, under its
// file, as the tree's latest version has it, the build having rewritten the entry since the plan named it.
#[tokio::test]
async fn a_line_naming_no_entry_is_sent_back_and_a_reader_is_given_each_entry_named_as_the_latest_tree_has_it() {
    let fake = Fake {
        names_entries: true,
        ..Fake::default()
    };
    let mut real = Real::open(On::Entries, fake, None, "true");
    let entry = format!(
        "### {GREETING_ENTRY}\nGreet by name.\n- rejected: the owner proposed a plain hello; the owner rejected it, because it names no one."
    );
    let file = format!("# Greeting\n\nHow the work greets.\n\n{entry}\n\n### decision greet-once\nGreet once.\n");
    let path = real.repo.join(GREETING_FILE);
    std::fs::create_dir_all(path.parent().expect("a directory")).unwrap();
    std::fs::write(&path, file).unwrap();
    git_in(&real.repo, &["add", GREETING_FILE]);
    git_in(&real.repo, &["commit", "-q", "-m", "Decide the greeting"]);
    let work = real.add().await;
    real.let_on(work);
    real.until(|real| ended(&real.decision(work))).await;
    let kept = real.work(work);
    let plan = real.run_of(work, "plan");
    let unknown = Unmet::NotAnEntry {
        block: Some(decide::BlockId::from("entries")),
        line: NO_SUCH_ENTRY.to_string(),
    };
    assert_eq!(kept.given.get(&(plan, 2)), Some(&Given::SentBack(vec![unknown])));
    assert_eq!(kept.given.get(&(plan, 3)), None, "taken at its second round");
    let block = decide::BlockId::from("entries");
    let versions = decide::versions(&kept.records).remove(&block).unwrap_or_default();
    let names: Vec<String> = (versions.iter())
        .map(|v| {
            kept.contents[&(block.clone(), v.at)]
                .read()
                .expect("the text is held")
                .to_string()
        })
        .collect();
    assert_eq!(
        names,
        [GREETING_ENTRY],
        "the work keeps the names as they were handed in"
    );
    let calls = real.calls();
    let review = (calls.iter()).find(|c| c.of("Review")).expect("the review ran");
    let given = format!("From `{GREETING_FILE}`:\n\n### {GREETING_ENTRY}\nGreet by the first name.");
    assert!(
        review.stdin.contains(&given),
        "{given} is missing from:\n{}",
        review.stdin
    );
    assert!(!review.stdin.contains("a plain hello"), "{}", review.stdin);
    assert!(
        !review.stdin.contains("greet-once"),
        "an entry not named is not given:\n{}",
        review.stdin
    );
}
