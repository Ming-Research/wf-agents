//! The build of the program, as installing it reads it: the run of the build workflow for the commit main is at, where it
//! stands, and the tar of the program its artifact holds.

use std::path::PathBuf;

use super::super::api::Past;
use super::super::building::{ARTIFACT, Build, Building, Standing, TAR, WORKFLOW};
use super::super::fake::Fake;

const START: u64 = 1_795_000_000_000;

fn past(id: u64, completed: bool, conclusion: Option<&str>, took_ms: Option<u64>) -> Past {
    Past {
        id,
        url: format!("https://github.example/actions/runs/{id}"),
        commit: format!("commit-{id}"),
        completed,
        conclusion: conclusion.map(str::to_string),
        started: START,
        ended: took_ms.map(|ms| START + ms),
    }
}

fn fake() -> Fake {
    Fake::new(PathBuf::from("unused"))
}

// The run is the one of main's head: a run that succeeded is there to install, with the time it took, whole
// seconds; one that is going is not, and says it is going; one that failed or was cancelled says how it ended.
#[tokio::test]
async fn the_latest_run_says_where_it_stands() {
    let cases = [
        (past(3, true, Some("success"), Some(9_999)), Standing::Green, Some(9)),
        (past(3, false, None, None), Standing::Going, None),
        (
            past(3, true, Some("failure"), Some(61_000)),
            Standing::Failed("failure".to_string()),
            Some(61),
        ),
        (
            past(3, true, Some("cancelled"), Some(2_000)),
            Standing::Failed("cancelled".to_string()),
            Some(2),
        ),
    ];
    for (run, standing, took) in cases {
        let github = fake();
        github.scheduled(
            WORKFLOW,
            "main",
            past(1, true, Some("success"), Some(1_000)),
            vec![],
            None,
        );
        github.scheduled(WORKFLOW, "main", run.clone(), vec![], None);
        github.branch_at("main", "commit-3");
        let latest = Building::new(github, "main").latest().await.expect("the runs are read");
        assert_eq!(
            latest,
            Some(Build {
                run: 3,
                commit: "commit-3".to_string(),
                url: run.url.clone(),
                standing,
                took
            })
        );
    }
}

// Only the build workflow on the branch is read: a newer run of another workflow, or of the same workflow on another
// branch, is not main's build, and a branch with no run of it has no build.
#[tokio::test]
async fn only_the_build_workflow_on_the_branch_is_read() {
    let github = fake();
    github.scheduled(
        WORKFLOW,
        "main",
        past(1, true, Some("success"), Some(1_000)),
        vec![],
        None,
    );
    github.scheduled(
        "other.yml",
        "main",
        past(2, true, Some("success"), Some(1_000)),
        vec![],
        None,
    );
    github.scheduled(
        WORKFLOW,
        "work-1",
        past(3, true, Some("success"), Some(1_000)),
        vec![],
        None,
    );
    github.branch_at("main", "commit-1");
    let building = Building::new(github, "main");
    assert_eq!(building.latest().await.expect("read").map(|b| b.run), Some(1));
    let empty = fake();
    empty.branch_at("main", "commit-1");
    assert_eq!(Building::new(empty, "main").latest().await.expect("read"), None);
}

// The program is the tar in the artifact named for the commit; an artifact that is not there, or holds no tar, is
// said, with the run and the name.
#[tokio::test]
async fn the_program_is_the_tar_of_the_artifact_named_for_the_commit() {
    let github = fake();
    let run = past(5, true, Some("success"), Some(1_000));
    let name = format!("{ARTIFACT}-commit-5");
    github.scheduled(
        WORKFLOW,
        "main",
        run,
        vec![],
        Some((name.as_str(), vec![(TAR.to_string(), b"the tar".to_vec())])),
    );
    let other = format!("{ARTIFACT}-commit-6");
    github.scheduled(
        WORKFLOW,
        "main",
        past(6, true, Some("success"), Some(1_000)),
        vec![],
        Some((other.as_str(), vec![("other".to_string(), b"x".to_vec())])),
    );
    let building = Building::new(github, "main");
    let build = |id: u64| Build {
        run: id,
        commit: format!("commit-{id}"),
        url: String::new(),
        standing: Standing::Green,
        took: None,
    };
    assert_eq!(building.program(&build(5)).await.expect("the tar"), b"the tar".to_vec());
    let no_tar = building.program(&build(6)).await.expect_err("an artifact with no tar");
    assert!(no_tar.contains("holds no file") && no_tar.contains(TAR), "{no_tar}");
    let none = building.program(&build(7)).await.expect_err("no artifact");
    assert!(none.contains("run 7") && none.contains("commit-7"), "{none}");
}

// The build is the one of the commit main is at, never the newest run there is: in the seconds between a push and the run
// it starts, the newest run is an earlier commit's, and installing it would put an earlier build in main's head's
// place. Fails where the latest run is taken whatever commit it built.
#[tokio::test]
async fn a_head_that_has_no_run_yet_has_no_build_and_an_earlier_commits_run_is_not_taken() {
    let github = fake();
    github.scheduled(
        WORKFLOW,
        "main",
        past(1, true, Some("success"), Some(1_000)),
        vec![],
        None,
    );
    github.scheduled(
        WORKFLOW,
        "main",
        past(2, true, Some("success"), Some(1_000)),
        vec![],
        None,
    );
    github.branch_at("main", "commit-3");
    let building = Building::new(github, "main");
    assert_eq!(building.latest().await.expect("read"), None);
}

// Where GitHub cannot say where the branch is, the build is not guessed: the refusal is said.
#[tokio::test]
async fn a_branch_whose_head_cannot_be_read_is_an_error_and_no_build() {
    let github = fake();
    github.scheduled(
        WORKFLOW,
        "main",
        past(1, true, Some("success"), Some(1_000)),
        vec![],
        None,
    );
    let why = Building::new(github, "main").latest().await.expect_err("no head");
    assert!(why.contains("404"), "{why}");
}
