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

/// The requests the check may make, by the name the fake keeps of each: the reads of the engine and the count of the
/// App's requests.
const READS: [&str; 12] = [
    "pulls",
    "open_pulls",
    "runs",
    "runs_since",
    "one_run",
    "latest_runs",
    // The state of a nightly workflow that has not run as usual, which the nightly reading asks for; a read of GitHub that
    // changes nothing.
    "state",
    "jobs",
    "runners",
    "artifact",
    "log",
    "rate_limit",
];

/// The tests' project with its fast workflow on a runner of its own and a nightly workflow.
fn hub() -> Hub {
    Hub::new().with(|config| {
        let ci = config.ci.as_mut().expect("the tests' project declares its CI");
        ci.fast.runners = vec!["14900k".to_string()];
        ci.nightly = Some(flow::agents::CiNightly {
            workflows: vec!["nightly.yml".to_string()],
            results: "test-results".to_string(),
            step_seconds: Vec::new(),
            tests: Vec::new(),
            start_every: std::collections::BTreeMap::new(),
        });
    })
}

// With all checks on GitHub, no runner list is needed, even when a measurement names a machine of its own.
// Sharing it with the full check makes an offline machine a fault again.
#[tokio::test]
async fn only_measurements_can_wait_for_their_machine_until_they_run() {
    let hub = Hub::new().with(super::fast::measuring);
    let offline = Runner {
        online: false,
        ..online("14900k")
    };
    hub.github().lists_runners(Ok(vec![offline.clone()]), None);
    let looked = hub.host.look(Time(NOW)).await;
    assert!(looked.iter().all(|read| read.said.is_ok()), "{looked:?}");
    assert!(looked.iter().any(|read| read.what == "the runs of measure.yml on main"));
    assert!(!hub.github().calls().contains(&"runners"));

    let hub = hub.with(|config| {
        config.ci.as_mut().expect("declared").full.runners = vec!["14900k".to_string()];
    });
    hub.github().lists_runners(Ok(vec![offline]), None);
    let looked = hub.host.look(Time(NOW)).await;
    assert!(
        looked.iter().any(|read| {
            read.what == "whether a runner labelled 14900k is online"
                && read
                    .said
                    .as_ref()
                    .is_err_and(|why| why == "no runner of that label is online; used by ci.full")
        }),
        "{looked:?}"
    );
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
        name: "runner".to_string(),
        online: true,
        busy: Some(false),
        labels: vec![label.to_string()],
    }
}

/// What GitHub answers to a request for a list of runs: a page of these runs, each completed and made at the same time;
/// and, where there are `more`, a total of 2,500 and a link to the next page, as for a list that is cut.
fn runs_answer(ids: impl Iterator<Item = u64>, more: bool) -> String {
    let runs: Vec<serde_json::Value> = ids
        .map(|id| {
            serde_json::json!({
                "id": id, "display_title": "fast", "status": "completed", "conclusion": "success",
                "html_url": format!("https://github.com/o/r/actions/runs/{id}"),
                "created_at": "2026-11-26T02:59:58Z",
            })
        })
        .collect();
    let total = if more { 2500 } else { runs.len() };
    let body = serde_json::json!({ "total_count": total, "workflow_runs": runs });
    let link = "Link: <https://api.github.com/repositories/1/actions/workflows/2/runs?page=2>; rel=\"next\"\r\n";
    let link = if more { link } else { "" };
    format!("HTTP/2.0 200 OK\r\n{link}\r\n{body}")
}

/// `gh` as a script in `dir` that writes the arguments of each request on a line of the file `asked` there, and then
/// runs `answer`, a shell script in which `{dir}` is `dir`.
fn gh_script(dir: &std::path::Path, answer: &str) -> Gh {
    let script = dir.join("gh");
    let text = format!("#!/bin/sh\necho \"$*\" >> '{{dir}}/asked'\n{answer}");
    std::fs::write(&script, text.replace("{dir}", &dir.display().to_string())).unwrap();
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
    Gh::new(
        &script.display().to_string(),
        "o/r",
        Credential::Given("the-token".to_string()),
        dir,
    )
}

// Every read of a project is made, in the order of what it reads, and each is said by what it found; and nothing is
// asked of GitHub that changes anything: of the requests it knows, only reads. Fails where a read is left out, where the
// count of the App's requests is read with the project's, or where a request that writes is made.
#[tokio::test]
async fn each_read_the_engine_makes_of_a_project_is_made_and_said_and_none_of_them_writes() {
    let hub = hub();
    // The check reads a passed workflow's file on main for its schedule.
    on_main_without_schedule(&hub);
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
    assert!(
        calls.iter().all(|call| READS.contains(call)),
        "a request that is no read the check may make was made: {calls:?}"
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
        labels: Vec::new(),
        runner: None,
        created: None,
        failed_step: None,
        unsettled: None,
        steps: Vec::new(),
        cut_after: None,
    };
    github.ran("fast.yml", "main", vec![job(1), job(2)]);
    github.lists_runners(Ok(vec![online("14900k")]), None);
    let looked = hub.host.look(Time(NOW)).await;
    let jobs = (looked.iter())
        .find(|read| read.what.starts_with("the jobs of the newest run of fast.yml, "))
        .unwrap_or_else(|| panic!("the jobs are read: {looked:?}"));
    assert_eq!(jobs.said, Ok("2 jobs".to_string()));
    assert!(jobs.what.ends_with("/actions/runs/1000"), "{}", jobs.what);
    let run = (looked.iter())
        .find(|read| read.what.starts_with("the newest run of fast.yml by its number, "))
        .unwrap_or_else(|| panic!("the run is read by its number: {looked:?}"));
    assert_eq!(run.said, Ok("run 1000, it has completed".to_string()));
    let all = (looked.iter())
        .find(|read| read.what == "the runs of fast.yml on main")
        .expect("the runs are read");
    assert_eq!(all.said, Ok("1 run, all there are".to_string()));
    assert_eq!(
        github.calls(),
        [
            "runs",
            "runs",
            "one_run",
            "jobs",
            "latest_runs",
            // The nightly workflow the project declares has no run, so the reading asks its state.
            "state",
            "open_pulls",
            "pulls",
            "runners"
        ],
        "the latest runs are every run there are, so the runs made since a time are not read"
    );
}

// Where GitHub says the latest hundred runs of a workflow are not every run there is, the runs made since the oldest of
// them are read too, as the engine reads them where the run it looks for is not among the latest, and said with how many
// there were and over how many pages; where they are every run there is, none are read. Every request the check makes is
// one it may make. Fails where the runs made since a time are not read for a cut list, are read for a whole one, or are
// said as other than what they are.
#[tokio::test]
async fn the_runs_made_since_a_time_are_read_where_the_latest_runs_are_not_every_run_and_not_where_they_are() {
    let hub = hub();
    let github = hub.github();
    for _ in 0..150 {
        github.ran("fast.yml", "main", Vec::new());
    }
    github.ran("ci.yml", "main", Vec::new());
    github.lists_runners(Ok(vec![online("14900k")]), None);
    let looked = hub.host.look(Time(NOW)).await;
    let said = |what: &str| {
        (looked.iter())
            .find(|read| read.what == what)
            .unwrap_or_else(|| panic!("{what}: {looked:?}"))
            .said
            .clone()
    };
    assert_eq!(
        said("the runs of fast.yml on main"),
        Ok("100 runs, the latest of more".to_string())
    );
    assert_eq!(
        said("the runs of fast.yml on main made since the oldest of the latest"),
        Ok("100 runs, every one made since, read in 2 pages".to_string())
    );
    assert_eq!(
        said("the runs of ci.yml on main"),
        Ok("1 run, all there are".to_string())
    );
    assert!(
        !looked
            .iter()
            .any(|read| read.what == "the runs of ci.yml on main made since the oldest of the latest"),
        "{looked:?}"
    );
    let calls = github.calls();
    assert_eq!(
        calls.iter().filter(|call| **call == "runs_since").count(),
        1,
        "only the workflow whose latest runs are not every run has the runs since a time read: {calls:?}"
    );
    assert!(
        calls.iter().all(|call| READS.contains(call)),
        "a request that is no read the check may make was made: {calls:?}"
    );
}

// What GitHub refuses or cannot say is said with its words, one fault for each read, and every read after it is made
// all the same: a check that stopped at the first would leave the owner to find the rest one at a time. Fails where a
// read that fails stops the others, where a runner that is offline passes, or where none left of the App's requests is
// said as well.
#[tokio::test]
async fn what_cannot_be_read_is_said_with_githubs_words_and_the_other_reads_are_made() {
    let hub = hub();
    // The check reads a passed workflow's file on main for its schedule.
    on_main_without_schedule(&hub);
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
            name: "runner".to_string(),
            online: false,
            busy: Some(false),
            labels: vec!["14900k".to_string()],
        }]),
        None,
    );
    let offline = hub.host.look(Time(NOW)).await;
    let why = (offline.iter())
        .find(|read| read.what == "whether a runner labelled 14900k is online")
        .and_then(|read| read.said.clone().err())
        .expect("an offline runner is a fault");
    assert_eq!(why, "no runner of that label is online; used by ci.fast");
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

// The read of a machine's runners says how many are online and how many of those are busy, each runner counted once
// though the repository's list and the organisation's both have it and runners of another label left out; where GitHub
// does not say whether a runner is busy, it says so and no count. Fails where a busy runner is counted idle, where a
// runner both lists have is counted twice, or where a runner of another label is counted.
#[tokio::test]
async fn the_read_of_a_machines_runners_says_how_many_are_online_and_how_many_are_busy() {
    let hub = hub();
    let github = hub.github();
    let named = |name: &str, label: &str, busy: Option<bool>| Runner {
        name: name.to_string(),
        online: true,
        busy,
        labels: vec![label.to_string()],
    };
    let runners_said = |looked: Vec<Looked>| {
        looked
            .into_iter()
            .find(|read| read.what == "whether a runner labelled 14900k is online")
            .expect("the runners are read")
            .said
    };
    github.lists_runners(
        Ok(vec![
            named("one", "14900k", Some(true)),
            named("two", "14900K", Some(false)),
            named("three", "other", Some(true)),
        ]),
        Some(Ok(vec![
            named("one", "14900k", Some(true)),
            named("four", "14900k", Some(true)),
        ])),
    );
    assert_eq!(
        runners_said(hub.host.look(Time(NOW)).await),
        Ok("3 online, 2 busy".to_string())
    );
    github.lists_runners(Ok(vec![named("one", "14900k", None)]), None);
    let said = runners_said(hub.host.look(Time(NOW)).await).expect("one is online");
    assert!(said.contains("how many are busy cannot be told"), "{said}");
    assert!(!said.contains(" busy,"), "{said}");
}

// A machine's runners that a list could not be read of are said with the count of the lists that were read as at least
// that many, and with each list not read: whose it is, the repository's by its full name or the organisation's by its
// name, and GitHub's words. The setting check is the engine's own read of GitHub as the App, so this is what shows the
// owner why a list is refused. Fails where a count of part of the lists is said as the machine's, or where a list not
// read is left out, is named otherwise or is said without GitHub's words.
#[tokio::test]
async fn the_read_of_a_machines_runners_says_the_lists_it_could_not_read_and_a_count_of_at_least() {
    let hub = hub();
    let github = hub.github();
    let runners_said = |looked: Vec<Looked>| {
        looked
            .into_iter()
            .find(|read| read.what == "whether a runner labelled 14900k is online")
            .expect("the runners are read")
            .said
    };
    let refusal = "HTTP 403: Resource not accessible by integration";
    github.lists_runners(
        Err(refusal.to_string()),
        Some(Ok(vec![
            Runner {
                name: "one".to_string(),
                online: true,
                busy: Some(true),
                labels: vec!["14900k".to_string()],
            },
            Runner {
                name: "two".to_string(),
                online: true,
                busy: Some(false),
                labels: vec!["14900k".to_string()],
            },
        ])),
    );
    let said = runners_said(hub.host.look(Time(NOW)).await).expect("a runner is online");
    assert_eq!(
        said,
        format!("at least 2 online, at least 1 busy; not read: the runners of the repository acme/widgets: {refusal}")
    );
    // Neither list read: nothing is counted, and both lists are named with GitHub's words.
    github.lists_runners(Err(refusal.to_string()), Some(Err(refusal.to_string())));
    let said = runners_said(hub.host.look(Time(NOW)).await).expect_err("nothing can be told");
    assert_eq!(
        said,
        format!(
            "it cannot be told: the runners of the repository acme/widgets: {refusal}; the runners of the organisation acme: {refusal}"
        )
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
// check as that page, said to be the latest of more, with one request for each workflow, and then, as the engine reads
// the runs made since a time, page after page and no further than the ten pages GitHub gives: the check reads through the
// same `Gh` the engine does, so that a read that follows the total, which on 2026-11-30 kept every test and every merge
// check from running, is seen before the build is installed. A script stands in for `gh`. Fails where the check asks for
// a second page of the latest runs, asks for more than ten pages of the runs since a time, or says other than a hundred
// runs, cut, of either.
#[tokio::test]
async fn the_check_reads_a_workflow_with_2500_runs_by_one_look_at_the_latest_and_ten_pages_at_most_since_a_time() {
    let hub = Hub::new();
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(
        dir.path().join("page"),
        runs_answer((0..100u64).map(|n| 5000 - n), true),
    )
    .unwrap();
    let gh = gh_script(dir.path(), "cat '{dir}/page'\n");
    let github = GitHub::new(gh, hub.repo.project.clone(), hub.config_with_given());
    let looked = github.look(Time(NOW)).await;
    let asked = std::fs::read_to_string(dir.path().join("asked")).unwrap();
    for workflow in ["fast.yml", "ci.yml"] {
        let what = format!("the runs of {workflow} on main");
        let said = |what: &str| {
            (looked.iter())
                .find(|read| read.what == what)
                .unwrap_or_else(|| panic!("{what}: {looked:?}"))
                .said
                .clone()
        };
        assert_eq!(said(&what), Ok("100 runs, the latest of more".to_string()), "{what}");
        assert_eq!(
            said(&format!("{what} made since the oldest of the latest")),
            Ok("100 runs, the most GitHub gives and not every one made since, read in 10 pages".to_string()),
            "{what}"
        );
        let of_workflow: Vec<&str> = (asked.lines())
            .filter(|ask| ask.contains(&format!("workflows/{workflow}/runs")))
            .collect();
        let (since, latest): (Vec<&str>, Vec<&str>) = of_workflow.iter().partition(|ask| ask.contains("created="));
        assert_eq!(latest.len(), 1, "{asked}");
        assert!(!latest[0].contains("&page="), "{asked}");
        assert_eq!(since.len(), 10, "{asked}");
        assert!(since.iter().all(|ask| !ask.contains("page=11")), "{asked}");
    }
}

// The runs made since a time are read page after page, and said to be read in as many pages as there were requests,
// whether the last page holds fewer than a hundred runs, none, or is the only one: the pages the check says are worked
// out from the number of runs, since the engine's window holds no count of its pages, so each case is held to the
// requests the script, standing in for `gh`, was asked. It answers the latest runs as a list that is cut, and each page
// of the runs since a time with as many runs as the case says. Fails where the pages said are not the requests made, or
// the runs said are not the runs the pages held.
#[tokio::test]
async fn the_pages_said_of_the_runs_made_since_a_time_are_the_requests_made_whether_the_last_is_short_empty_or_alone() {
    for (sizes, said) in [
        (vec![100usize, 40], "140 runs, every one made since, read in 2 pages"),
        (vec![100, 0], "100 runs, every one made since, read in 2 pages"),
        (vec![30], "30 runs, every one made since, read in 1 page"),
    ] {
        let hub = Hub::new();
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("latest"),
            runs_answer((0..100u64).map(|n| 5000 - n), true),
        )
        .unwrap();
        for (n, size) in sizes.iter().enumerate() {
            let first = 100_000 + 1_000 * n as u64;
            std::fs::write(
                dir.path().join(format!("since{}", n + 1)),
                runs_answer(first..first + *size as u64, false),
            )
            .unwrap();
        }
        let gh = gh_script(
            dir.path(),
            "case \"$*\" in\n*created=*'&page=2'*) cat '{dir}/since2' ;;\n*created=*) cat '{dir}/since1' ;;\n\
             *) cat '{dir}/latest' ;;\nesac\n",
        );
        let github = GitHub::new(gh, hub.repo.project.clone(), hub.config_with_given());
        let looked = github.look(Time(NOW)).await;
        let asked = std::fs::read_to_string(dir.path().join("asked")).unwrap();
        for workflow in ["fast.yml", "ci.yml"] {
            let what = format!("the runs of {workflow} on main made since the oldest of the latest");
            let found = looked.iter().find(|read| read.what == what);
            assert_eq!(
                found.map(|read| read.said.clone()),
                Some(Ok(said.to_string())),
                "{sizes:?} {what}: {looked:?}"
            );
            let since = (asked.lines())
                .filter(|ask| ask.contains(&format!("workflows/{workflow}/runs")) && ask.contains("created="))
                .count();
            assert_eq!(since, sizes.len(), "{sizes:?} {workflow}: {asked}");
        }
    }
}
