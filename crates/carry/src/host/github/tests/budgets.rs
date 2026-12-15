//! The check before a merge on the GitHub host where the project's commands gave their steps budgets, in files ending
//! `.budgets.csv` beside their files of seconds: the full workflows' files reach the verdict's budgets, which fail and
//! hold nothing. Which steps are over and which budgets are said is held by the tests of `budgets_of` beside it
//! (`fast.rs`); the one test here holds the route from the artifact to the verdict, in well under a second alone, a
//! repository on disk and GitHub in memory.

use super::*;

/// A file of the artifact, by its path.
fn csv(path: &str, text: &str) -> (String, Vec<u8>) {
    (path.to_string(), text.as_bytes().to_vec())
}

// The files of a full run, a file of seconds in the directory of the job `test` and a file of budgets elsewhere in the
// artifact, give the verdict the step that took longer than its budget, with its job and the run, and the budget that no
// step matches; and the commit passes. Fails where the files do not reach the verdict, where the budget is not joined to
// the step of its command, step and unit, or where the commit fails for either.
#[tokio::test]
async fn the_files_of_a_full_run_give_the_verdict_its_steps_over_budget_and_its_budgets_that_match_none_and_fail_nothing()
 {
    let hub = Hub::new();
    let head = hub.committed().await;
    let mut files = fast::junit_green();
    files.push(csv(
        "test/rust.seconds.csv",
        "command,step,unit,seconds\nrust,cargo,,40.5\nrust,compiling,a,3\nrust,linking,,2\n",
    ));
    files.push(csv(
        "budgets/rust.budgets.csv",
        "command,step,unit,budget\nrust,cargo,,35\nrust,compiling,a,3\nrust,gone,b,1.25\n",
    ));
    hub.github().of_workflow(
        "ci.yml",
        &head,
        vec![passed("lint"), passed("test")],
        Some(("test-results", files)),
    );
    let verdict = hub.verdict_of(&head, hub.round()).await.expect("judged");
    assert_eq!((&verdict.failed, &verdict.held), (&None, &None), "{verdict:?}");
    assert_eq!(
        verdict.budgets.over,
        [
            "- the step `cargo` of `rust`, in the job `test`, took 40.5 s against its budget of 35 s (https://github.example/actions/runs/1000)"
        ]
    );
    assert_eq!(
        verdict.budgets.unmatched,
        ["- the step `gone` of `rust` for the unit `b`, budget 1.25 s, in `budgets/rust.budgets.csv`"]
    );
}
