//! What the waits for runs of a workflow cost GitHub's limit on requests: a look whose answer GitHub would give again
//! is answered as unchanged, which costs nothing; the waits on one workflow share one look at it each poll, however
//! many wait; and a run is looked at often only near the time its workflow's runs usually take.

use super::super::api::Run;
use super::super::fast::{Request, usual, waited_poll};
use super::fast::{junit_green, named};
use super::*;

/// Waits until the runs were looked at this many times.
async fn looked_at(hub: &Hub, looks: usize) {
    until("the looks at the runs", || hub.github().looked().len() >= looks).await;
}

/// How many of the looks at the runs GitHub counted against its limit.
fn counted(hub: &Hub) -> usize {
    hub.github().looked().iter().filter(|look| look.counted).count()
}

// A call of `run_tests` waits for its run while nothing of the runs changes: of its twenty and more looks, GitHub
// counts only the three that found the runs changed (the first, the one that finds the run asked for under way, and
// the one that finds it completed); every other is answered as unchanged, and costs nothing, however long the wait.
// The polls pass on the stopped clock.
#[tokio::test]
async fn a_wait_that_sees_nothing_change_costs_nothing_against_githubs_limit() {
    let hub = Hub::new();
    let head = hub.committed().await;
    hub.github()
        .fast(&head, Vec::new(), Some(("test-results", junit_green())));
    hub.github().runs_go_on();
    let place = hub.place();
    let (branch, call, mut stop) = (branch(&place), hub.call(), Stop::never());
    let asked = named(&["tools::tests::a"], &[]);
    let finishing = async {
        stopped_once_asked(&hub, 1).await;
        looked_at(&hub, 20).await;
        hub.github().finish_runs();
    };
    let repository = tokio::sync::Mutex::new(());
    let (said, ()) = tokio::join!(
        hub.host.run_tests(&branch, &asked, call, &repository, &mut stop),
        finishing
    );
    tokio::time::resume();
    let said = said.unwrap().expect("nothing stopped it");
    let ran =
        format!("The fast workflow ran on the commit {head} (https://github.example/actions/runs/1000): 1 of the 1");
    assert!(said.starts_with(&ran), "{said}");
    let looks = hub.github().looked().len();
    assert!(looks > 20, "it waited: {looks} looks");
    assert_eq!(counted(&hub), 3, "of {looks} looks");
}

// The earlier runs have been read while the trial push is still out. Withdraw the call before dispatch.
#[tokio::test]
async fn a_call_withdrawn_after_the_lookup_starts_no_run() {
    let hub = Hub::new();
    let commit = hub.main_on_github();
    let given = hub.host.given();
    let fast = &given.ci.as_ref().expect("a declaration").fast;
    let request = Request {
        work: WORK,
        commit: &commit,
        asking: hub.call(),
        again: 0,
        runs: super::super::fast::Runs::Own,
        given: &given,
        lot_input: None,
        reads: None,
    };
    let held: Held<u8, ()> = Held::new();
    let stop = held.hold(1, ()).expect("held");
    let asked = named(&["tools::tests::a"], &[]);
    let runs = hub
        .host
        .fast_runs(fast, request, &asked, &stop)
        .await
        .unwrap()
        .expect("not stopped");
    held.stop(1, ());
    let said = hub
        .host
        .run_role(fast, request, &asked, None, runs, &stop)
        .await
        .unwrap();
    assert_eq!(said, None);
    assert!(hub.dispatched().is_empty());
}

// Eight requests wait at once for runs of the fast workflow they asked for. Once each has asked for its run, they look
// at the runs together: forty looks take at least thirty polls, not the five they would take with each wait looking
// for itself. GitHub counts no more of all their looks than the first, one for each run asked for, which changes the
// runs, and one for the runs completed; each wait reads its own run. The polls pass on the stopped clock, which the
// forty looks are timed by.
#[tokio::test]
async fn the_waits_on_a_workflow_share_one_look_each_poll_however_many_wait() {
    const WAITS: usize = 8;
    let hub = Hub::new();
    let commit = hub.main_on_github();
    hub.github()
        .fast(&commit, Vec::new(), Some(("test-results", junit_green())));
    hub.github().runs_go_on();
    let ci = hub.host.given().ci.clone().expect("a declaration");
    let asked = named(&["tools::tests::a"], &[]);
    let (host, fast, asked) = (&hub.host, &ci.fast, &asked);
    let wait = |asking: Asking| {
        let commit = commit.as_str();
        async move {
            let request = Request {
                work: WORK,
                commit,
                asking,
                again: 0,
                runs: super::super::fast::Runs::Own,
                given: no_given(),
                lot_input: None,
                reads: None,
            };
            let stop = Stop::never();
            let runs = host.fast_runs(fast, request, asked, &stop).await?.expect("not stopped");
            host.run_role(fast, request, asked, None, runs, &stop).await
        }
    };
    let poll = hub.host.config.fast_poll;
    let watching = async {
        stopped_once_asked(&hub, WAITS).await;
        assert_eq!(hub.dispatched().len(), WAITS, "each asked for its run");
        // Each wait has looked for its run before it asked for it: what looks from now on only waits.
        let (from, began) = (hub.github().looked().len(), tokio::time::Instant::now());
        looked_at(&hub, from + 40).await;
        let took = began.elapsed();
        hub.github().finish_runs();
        took
    };
    let (said, took) = tokio::join!(
        async {
            let (a, b, c, d, e, f, g, h) = tokio::join!(
                wait(hub.call()),
                wait(hub.call()),
                wait(hub.call()),
                wait(hub.call()),
                wait(hub.call()),
                wait(hub.call()),
                wait(hub.call()),
                wait(hub.call())
            );
            [a, b, c, d, e, f, g, h]
        },
        watching
    );
    tokio::time::resume();
    assert!(
        took >= poll * 30,
        "forty looks took {took:?}, at a poll of {poll:?}: the waits each looked for themselves"
    );
    let mut runs: Vec<String> = Vec::new();
    for said in said {
        let said = said.unwrap().expect("nothing stopped it");
        assert!(said.contains("1 of the 1 tests passed"), "{said}");
        let url = (said.split_once("(https://")).and_then(|(_, rest)| rest.split_once(')'));
        runs.push(url.expect("the run's link").0.to_string());
    }
    runs.sort();
    runs.dedup();
    assert_eq!(runs.len(), WAITS, "each wait read its own run: {runs:?}");
    assert!(
        counted(&hub) <= 1 + WAITS + 1,
        "{} of {} looks were counted",
        counted(&hub),
        hub.github().looked().len()
    );
}

/// A run of the fast workflow that completed after this many seconds, or, with none, one under way.
fn took(seconds: Option<u64>) -> Run {
    Run {
        source: None,
        id: 1,
        title: "fast before".to_string(),
        started: true,
        completed: seconds.is_some(),
        conclusion: None,
        url: "https://github.example/actions/runs/1".to_string(),
        took: seconds,
        cancelled_after: None,
        created: 0,
        attempt: Some(1),
    }
}

// How long a workflow's runs usually take is the median of the times of those listed that completed and judged, the
// upper middle one of an even number; with fewer than five such runs the workflow has no usual time, however many are
// under way or were cancelled. Microseconds.
#[test]
fn a_workflows_usual_time_is_the_median_of_five_runs_or_more_that_took_a_time() {
    let runs = |times: &[Option<u64>]| times.iter().map(|time| took(*time)).collect::<Vec<_>>();
    let four = runs(&[Some(40), Some(10), None, Some(30), None, Some(20)]);
    assert_eq!(usual(&four), None, "four runs took a time");
    let five = runs(&[Some(40), Some(10), None, Some(30), Some(50), Some(20)]);
    assert_eq!(usual(&five), Some(Duration::from_secs(30)));
    let six = runs(&[Some(40), Some(10), Some(60), Some(30), Some(50), Some(20)]);
    assert_eq!(usual(&six), Some(Duration::from_secs(40)));
}

// A run waited for up to five minutes is looked at every fast poll, one waited for longer every sixtieth of its wait,
// and one waited for an hour or more every four slow polls. Fails where a run that waits long in GitHub's queue is
// looked at every five seconds, or so seldom that its end is seen minutes late.
#[test]
fn a_run_is_looked_at_less_often_the_longer_it_was_waited_for() {
    let secs = Duration::from_secs;
    let poll = |waited| waited_poll(secs(waited), secs(5), secs(15));
    assert_eq!([0, 60, 300].map(poll), [secs(5); 3]);
    assert_eq!([600, 1_800].map(poll), [secs(10), secs(30)]);
    assert_eq!([3_600, 36_000].map(poll), [secs(60); 2]);
}

// A call of `run_tests` whose workflow's runs usually take a second looks at its run seldom until half a second after
// it began, every slow poll, and from then on every fast poll: of the looks until the run completes, few come before
// half its usual time and many after. The second passes on the stopped clock.
#[tokio::test]
async fn a_run_is_looked_at_often_only_from_half_the_time_its_workflow_usually_takes() {
    let hub = Hub::new().with(|config| config.slow_poll = Duration::from_millis(200));
    hub.github().ran_before("fast.yml", "main", &[1, 1, 1, 1, 1]);
    let head = hub.committed().await;
    hub.github()
        .fast(&head, Vec::new(), Some(("test-results", junit_green())));
    hub.github().runs_go_on();
    let place = hub.place();
    let (branch, call, mut stop) = (branch(&place), hub.call(), Stop::never());
    let asked = named(&["tools::tests::a"], &[]);
    let watching = async {
        stopped_once_asked(&hub, 1).await;
        // The wait begins at dispatch. The first lookup can precede it by the time the push takes.
        let half = tokio::time::Instant::now() + Duration::from_millis(500);
        // Ten looks from then on are enough to tell a fast poll from a slow one.
        until("ten looks after half the usual time", || {
            hub.github().looked().iter().filter(|look| look.at >= half).count() >= 10
        })
        .await;
        hub.github().finish_runs();
        half
    };
    let repository = tokio::sync::Mutex::new(());
    let (said, half) = tokio::join!(
        hub.host.run_tests(&branch, &asked, call, &repository, &mut stop),
        watching
    );
    tokio::time::resume();
    let said = said.unwrap().expect("nothing stopped it");
    assert!(said.contains("1 of the 1"), "{said}");
    let looks = hub.github().looked();
    let early = looks.iter().filter(|look| look.at < half).count();
    let late = looks.len() - early;
    assert!(
        early <= 6,
        "{early} looks before half the usual time, at a slow poll of 200 ms"
    );
    assert!(late >= 10, "{late} looks after it, at a fast poll of 10 ms");
}
