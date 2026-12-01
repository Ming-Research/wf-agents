//! What the check of the settings reads of GitHub for a project: the reads the engine makes, each said by what it came
//! to; what cannot be read said with GitHub's words, and every other read made all the same; and no request that changes
//! anything.

use work::Time;

use super::super::api::{Past, RateLimit, Runner};
use super::super::{Credential, Gh, Looked, look_together};
use super::*;

/// When the reads are made, in milliseconds since 1970: some night in 2026.
const NOW: u64 = 1_795_000_000_000;

/// The requests that change something on GitHub, by the name the fake keeps of each.
const WRITES: [&str; 9] = [
    "open", "merge", "delete", "dispatch", "cancel", "edit", "ready", "close", "reopen",
];

/// The tests' project with its fast workflow on a runner of its own and a nightly workflow.
fn hub() -> Hub {
    Hub::new().with(|config| {
        let ci = config.ci.as_mut().expect("the tests' project declares its CI");
        ci.fast.runner = "14900k".to_string();
        ci.nightly = Some(flow::agents::CiNightly {
            workflows: vec!["nightly.yml".to_string()],
            results: "test-results".to_string(),
        });
    })
}

/// A nightly run that passed, an hour before the reads.
fn passed() -> Past {
    Past {
        id: 7,
        url: "https://github.example/actions/runs/7".to_string(),
        commit: "commit-7".to_string(),
        completed: true,
        conclusion: Some("success".to_string()),
        started: NOW - 7_200_000,
        ended: Some(NOW - 3_600_000),
    }
}

fn online(label: &str) -> Runner {
    Runner {
        online: true,
        labels: vec![label.to_string()],
    }
}

// Every read of a project is made, in the order of what it reads, and each is said by what it found; and nothing is
// asked of GitHub that changes anything: of the requests it knows, only reads. Fails where a read is left out, where the
// count of the App's requests is read with the project's, or where a request that writes is made.
#[tokio::test]
async fn each_read_the_engine_makes_of_a_project_is_made_and_said_and_none_of_them_writes() {
    let hub = hub();
    let github = hub.github();
    github.scheduled("nightly.yml", "main", passed(), Vec::new(), None);
    github.lists_runners(Ok(vec![online("14900k"), online("other")]), None);
    github.limits(Ok(RateLimit {
        limit: 5000,
        remaining: 4990,
        resets: NOW + 600_000,
    }));
    let looked = hub.host.look(Time(NOW)).await;
    let said: Vec<(&str, bool)> = looked
        .iter()
        .map(|read| (read.what.as_str(), read.said.is_ok()))
        .collect();
    assert_eq!(
        said,
        [
            ("the runs of ci.yml on main", true),
            ("the runs of fast.yml on main", true),
            ("the latest run of nightly.yml on main", true),
            ("the open pull requests", true),
            ("the pull requests whose head is main", true),
            ("whether a runner labelled 14900k is online", true),
        ]
    );
    assert_eq!(
        github.calls(),
        ["runs", "runs", "latest_runs", "open_pulls", "pulls", "runners"],
        "the reads the engine makes, once each, and the count of the App's requests apart"
    );
    let rate = hub.host.rate(Time(NOW)).await;
    assert_eq!(
        rate.said,
        Ok("4990 of 5000 are left, and the count starts again in 10 minutes".to_string())
    );
    let calls = github.calls();
    assert_eq!(calls.last(), Some(&"rate_limit"));
    assert!(
        calls.iter().all(|call| !WRITES.contains(call)),
        "a request that changes something was made: {calls:?}"
    );
}

// A workflow with a run is read for its jobs too, the newest run's, as the engine reads them to judge it.
#[tokio::test]
async fn the_newest_run_of_a_workflow_is_read_for_its_jobs() {
    let hub = hub();
    let github = hub.github();
    let job = |id: u64| Check {
        id,
        name: "test".to_string(),
        outcome: Outcome::Passed,
        url: None,
        took: None,
        queued: None,
    };
    github.ran("fast.yml", "main", vec![job(1), job(2)]);
    github.lists_runners(Ok(vec![online("14900k")]), None);
    let looked = hub.host.look(Time(NOW)).await;
    let jobs = (looked.iter())
        .find(|read| read.what.starts_with("the jobs of the newest run of fast.yml, "))
        .unwrap_or_else(|| panic!("the jobs are read: {looked:?}"));
    assert_eq!(jobs.said, Ok("2 jobs".to_string()));
    assert!(jobs.what.ends_with("/actions/runs/1000"), "{}", jobs.what);
    assert_eq!(
        github.calls(),
        ["runs", "runs", "jobs", "latest_runs", "open_pulls", "pulls", "runners"]
    );
}

// What GitHub refuses or cannot say is said with its words, one fault for each read, and every read after it is made
// all the same: a check that stopped at the first would leave the owner to find the rest one at a time. Fails where a
// read that fails stops the others, where a runner that is offline passes, or where none left of the App's requests is
// said as well.
#[tokio::test]
async fn what_cannot_be_read_is_said_with_githubs_words_and_the_other_reads_are_made() {
    let hub = hub();
    let github = hub.github();
    github.refuse_runs("HTTP 403: API rate limit exceeded");
    github.refuse_listing("HTTP 502: Bad Gateway");
    github.scheduled("nightly.yml", "main", passed(), Vec::new(), None);
    github.lists_runners(
        Err("HTTP 403: Resource not accessible by integration".to_string()),
        None,
    );
    let looked = hub.host.look(Time(NOW)).await;
    let said = |what: &str| {
        (looked.iter().find(|read| read.what == what))
            .unwrap_or_else(|| panic!("{what} is read: {looked:?}"))
            .said
            .clone()
    };
    for workflow in ["ci.yml", "fast.yml"] {
        let why = said(&format!("the runs of {workflow} on main")).expect_err(workflow);
        assert!(why.contains("API rate limit exceeded"), "{why}");
    }
    assert!(said("the latest run of nightly.yml on main").is_ok());
    assert!(said("the open pull requests").expect_err("refused").contains("502"));
    assert!(said("the pull requests whose head is main").is_ok());
    let why = said("whether a runner labelled 14900k is online").expect_err("unknown");
    assert!(
        why.starts_with("it cannot be told: ") && why.contains("Resource not accessible"),
        "{why}"
    );
    assert_eq!(looked.len(), 6, "{looked:?}");
    // A runner that is listed and offline is no runner online.
    github.lists_runners(
        Ok(vec![Runner {
            online: false,
            labels: vec!["14900k".to_string()],
        }]),
        None,
    );
    let offline = hub.host.look(Time(NOW)).await;
    let why = (offline.iter())
        .find(|read| read.what == "whether a runner labelled 14900k is online")
        .and_then(|read| read.said.clone().err())
        .expect("an offline runner is a fault");
    assert_eq!(why, "no runner of that label is online");
    // The App's requests: none left is a fault, and a count GitHub will not give is one.
    github.limits(Ok(RateLimit {
        limit: 5000,
        remaining: 0,
        resets: NOW + 90_000,
    }));
    let rate = hub.host.rate(Time(NOW)).await;
    assert_eq!(rate.said, Err("none is left: it starts again in 2 minutes".to_string()));
    github.limits(Err("HTTP 404: Not Found"));
    assert!(
        hub.host
            .rate(Time(NOW))
            .await
            .said
            .expect_err("refused")
            .contains("404")
    );
}

// The reads of several projects are made together, each host's own as they are made of one host, and the App's requests,
// which every project shares, are read once, by the first. The question of the runners of each host is held until both
// have asked it. Fails where a host's reads wait for the reads of another host, or where the App's requests are read
// for each host.
#[tokio::test]
async fn the_reads_of_several_projects_are_made_together_and_the_apps_requests_are_read_once() {
    let (first, second) = (hub(), hub());
    for hub in [&first, &second] {
        hub.github().lists_runners(Ok(vec![online("14900k")]), None);
        hub.github().limits(Ok(RateLimit {
            limit: 5000,
            remaining: 4990,
            resets: NOW + 600_000,
        }));
        hub.github().hold_runners();
    }
    let together = look_together([&*first.host, &*second.host], Time(NOW));
    let both_asked = async {
        let mut asked = false;
        for _ in 0..400 {
            if [&first, &second]
                .iter()
                .all(|hub| hub.github().calls().contains(&"runners"))
            {
                asked = true;
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(5)).await;
        }
        first.github().release_runners();
        second.github().release_runners();
        asked
    };
    let ((reads, rate), asked) = tokio::join!(together, both_asked);
    assert!(asked, "the second host's reads waited for the first's");
    assert_eq!(reads.len(), 2);
    for read in &reads {
        assert!(
            read.iter()
                .any(|read| read.what == "whether a runner labelled 14900k is online" && read.said.is_ok()),
            "{read:?}"
        );
    }
    let rate = rate.expect("the requests are said");
    assert_eq!(rate.what, "the requests GitHub lets the App make");
    assert!(rate.said.is_ok(), "{rate:?}");
    let reads_of_rate = |hub: &Hub| {
        hub.github()
            .calls()
            .iter()
            .filter(|call| **call == "rate_limit")
            .count()
    };
    assert_eq!((reads_of_rate(&first), reads_of_rate(&second)), (1, 0));
    // No host, no reads and nothing said of the requests.
    let none = look_together(Vec::<&GitHub<Fake>>::new(), Time(NOW)).await;
    assert_eq!(none, (Vec::<Vec<Looked>>::new(), None));
}

// A workflow with 2,500 runs on main, of which GitHub gives a page of a hundred and a link to the next, is read by the
// check as that page, said to be the latest of more, with one request for each workflow: the check reads through the
// same `Gh` the engine does, so that a read that follows the total, which on 2026-11-30 kept every test and every merge
// check from running, is seen before the build is installed. A script stands in for `gh`. Fails where the check asks for
// a second page of either workflow's runs, or says other than a hundred runs, cut, of it.
#[tokio::test]
async fn the_check_reads_a_workflow_with_2500_runs_as_the_page_of_a_hundred_with_one_request() {
    let hub = Hub::new();
    let dir = tempfile::tempdir().unwrap();
    let runs: Vec<serde_json::Value> = (0..100u64)
        .map(|n| {
            let id = 5000 - n;
            serde_json::json!({
                "id": id, "display_title": "fast", "status": "completed", "conclusion": "success",
                "html_url": format!("https://github.com/o/r/actions/runs/{id}"),
                "created_at": "2026-11-26T02:59:58Z",
            })
        })
        .collect();
    let body = serde_json::json!({ "total_count": 2500, "workflow_runs": runs });
    let more = "Link: <https://api.github.com/repositories/1/actions/workflows/2/runs?page=2>; rel=\"next\"";
    std::fs::write(
        dir.path().join("page"),
        format!("HTTP/2.0 200 OK\r\n{more}\r\n\r\n{body}"),
    )
    .unwrap();
    let script = dir.path().join("gh");
    let text = "#!/bin/sh\necho \"$*\" >> '{dir}/asked'\ncat '{dir}/page'\n";
    std::fs::write(&script, text.replace("{dir}", &dir.path().display().to_string())).unwrap();
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
    let gh = Gh::new(
        &script.display().to_string(),
        "o/r",
        Credential::Given("the-token".to_string()),
        dir.path(),
    );
    let github = GitHub::new(gh, hub.repo.project.clone(), hub.host.config.clone());
    let looked = github.look(Time(NOW)).await;
    let asked = std::fs::read_to_string(dir.path().join("asked")).unwrap();
    for workflow in ["fast.yml", "ci.yml"] {
        let what = format!("the runs of {workflow} on main");
        let read = (looked.iter().find(|read| read.what == what)).unwrap_or_else(|| panic!("{what}: {looked:?}"));
        assert_eq!(read.said, Ok("100 runs, the latest of more".to_string()), "{what}");
        let asks = (asked.lines())
            .filter(|ask| ask.contains(&format!("workflows/{workflow}/runs")))
            .count();
        assert_eq!(asks, 1, "{asked}");
    }
    assert!(!asked.contains("page=2"), "{asked}");
}
