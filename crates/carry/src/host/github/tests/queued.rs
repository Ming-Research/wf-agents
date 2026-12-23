//! A run that waits for a runner: it waits on while a runner of its kind is online, busy or not; one no job of which
//! has started is cancelled where none is or it cannot be told, and one under way, as its jobs tell, is not; the time
//! it may take counts only the time it does not wait for an online runner; and it says the runner it waits for. The
//! window a run may wait before the runners are asked after is shortened to a tenth of a second, and the time a run may
//! take to a second, where a test goes through them. A test that goes through a window or the time a run may take stops
//! the clock once the run is asked for ([`stopped_once_asked`]), so that the time passes at once and a slow machine
//! changes nothing. What a test does to the fake GitHub after the engine has done something it waits for with `until`,
//! never for a time.

use super::super::api::{Check, Layer, Outcome, Runner};
use super::super::fast::{Waiting, queued_since};
use super::super::looks::Looks;
use super::fast::{junit_green, named};
use super::*;

/// When the fake GitHub made its first run, which the creation times of the jobs in these tests are counted from.
const CREATED: u64 = super::super::fake::CLOCK_START;

/// A check as `check` makes it, GitHub having created it at this time, in milliseconds since 1970.
fn created_at(name: &str, outcome: Outcome, created: Option<u64>) -> Check {
    Check {
        created,
        ..check(name, outcome)
    }
}

/// The window a run may wait for a runner before the runners are asked after, in these tests.
const WINDOW: Duration = Duration::from_millis(100);

/// The hub with the project's workflows run on the runner `14900k`, which the installation has.
pub(super) fn on_14900k(hub: Hub) -> Hub {
    hub.with(|config| {
        config.start = WINDOW;
        config.runners = vec!["github".to_string(), "14900k".to_string()];
        let ci = config.ci.as_mut().expect("a declaration");
        ci.fast.runners = vec!["14900k".to_string()];
        ci.full.runners = vec!["14900k".to_string()];
    })
}

fn runner(online: bool, labels: &[&str]) -> Runner {
    Runner {
        name: "runner".to_string(),
        online,
        busy: Some(false),
        labels: labels.iter().map(|label| label.to_string()).collect(),
    }
}

/// A runner that is online, busy as far as the engine knows or not, under a label that differs in case from the
/// project's.
pub(super) fn online() -> Layer {
    Ok(vec![runner(true, &["self-hosted", "14900K"])])
}

pub(super) fn refused() -> Layer {
    Err("HTTP 403: Resource not accessible by personal access token".to_string())
}

/// A request of the fast workflow for the test `tools::tests::a`, made to the hub's host.
async fn asking(hub: &Hub) -> Result<Option<String>, String> {
    hub.named_check(&named(&["tools::tests::a"], &[])).await
}

// A run that no runner has taken waits on while a runner of its kind is online, busy or not, however long it waits, and
// is read as any other once it has run: the engine asks again after each window, which this one does more than once
// before the run starts. The runner's label differs in case from the project's.
#[tokio::test]
async fn a_run_waits_on_for_a_busy_runner_that_is_online_and_is_read_once_it_has_run() {
    let hub = on_14900k(Hub::new());
    let head = hub.committed().await;
    hub.github()
        .fast(&head, vec![passed("test")], Some(("test-results", junit_green())));
    hub.github().lists_runners(online(), None);
    hub.github().queue_runs();
    let starting = async {
        stopped_once_asked(&hub, 1).await;
        until("the runners asked after twice", || hub.github().runners_asked() >= 2).await;
        hub.github().start_runs();
    };
    let (said, ()) = tokio::join!(asking(&hub), starting);
    tokio::time::resume();
    let said = said.unwrap().expect("nothing stopped it");
    assert!(said.contains("1 of the 1 tests passed"), "{said}");
    assert!(cancelled(&hub).is_empty(), "no run was cancelled");
    assert!(
        hub.github().runners_asked() >= 2,
        "the runners were asked after at each window: {}",
        hub.github().runners_asked()
    );
}

// A run waits where the layer of the runners that lists an online one is read, though the other layer is refused: a
// token that reads the organisation's runners but not the repository's has the runners that are there.
#[tokio::test]
async fn a_run_waits_on_where_one_layer_lists_an_online_runner_though_the_other_is_refused() {
    let hub = on_14900k(Hub::new());
    let head = hub.committed().await;
    hub.github()
        .fast(&head, vec![passed("test")], Some(("test-results", junit_green())));
    hub.github().lists_runners(refused(), Some(online()));
    hub.github().queue_runs();
    // The runners are asked after twice: the first answer did not cancel the run.
    let starting = async {
        stopped_once_asked(&hub, 1).await;
        until("the runners asked after twice", || hub.github().runners_asked() >= 2).await;
        hub.github().start_runs();
    };
    let (said, ()) = tokio::join!(asking(&hub), starting);
    tokio::time::resume();
    assert!(said.unwrap().expect("nothing stopped it").contains("1 of the 1 tests"));
    assert!(cancelled(&hub).is_empty());
}

// A run that waits where no runner of its kind is online is cancelled once it has waited the window, and its words say
// which kind: none listed, one that is offline, and one online under another label are all none of its kind.
#[tokio::test]
async fn a_run_that_waits_where_no_runner_of_its_kind_is_online_is_cancelled_saying_which_kind() {
    let listed: [Layer; 3] = [
        Ok(Vec::new()),
        Ok(vec![runner(false, &["self-hosted", "14900k"])]),
        Ok(vec![runner(true, &["self-hosted", "ubuntu"])]),
    ];
    for runners in listed {
        let hub = on_14900k(Hub::new());
        let head = hub.committed().await;
        hub.github().lists_runners(runners.clone(), Some(Ok(Vec::new())));
        hub.github().queue_runs();
        let (why, ()) = tokio::join!(asking(&hub), stopped_once_asked(&hub, 1));
        tokio::time::resume();
        let why = why.expect_err("not run");
        assert!(
            why.starts_with(&format!("RUN-NO-RUNNER fast.yml {head} after ")),
            "{runners:?}: {why}"
        );
        assert!(
            why.ends_with(" (https://github.example/actions/runs/1000) 14900k"),
            "{runners:?}: {why}"
        );
        assert_eq!(cancelled(&hub), [1000], "{runners:?}");
    }
}

// Two full runs that no runner takes are each cancelled as never started, once, after the one window both waited: the
// check asks for both and watches both from their asking, so that it cancels both together, not a window apart, and the
// run of the second workflow is not left queued behind the first's refusal. The failure said is the first workflow's
// in declared order. Reference: each run is cancelled where no runner of its label is online; and decision
// `the-check-before-the-merge-is-the-full-workflows-once`. The window passes on the stopped clock, on which two cancels
// that come together come at the same time; it stops at the first ask, so the real time between the asks does not reach
// them.
#[tokio::test]
async fn two_full_runs_no_runner_takes_are_each_cancelled_as_never_started_after_one_window_not_two() {
    let window = Duration::from_millis(600);
    let hub = on_14900k(Hub::new()).with(|config| {
        config.start = window;
        super::again::two_full(config);
    });
    let head = hub.committed().await;
    hub.green(&head);
    hub.github().lists_runners(Ok(Vec::new()), Some(Ok(Vec::new())));
    hub.github().queue_runs();
    let began = tokio::time::Instant::now();
    let (why, ()) = tokio::join!(hub.verdict(&head), stopped_once_asked(&hub, 1));
    let took = began.elapsed();
    tokio::time::resume();
    let why = why.expect_err("not run");
    assert!(why.starts_with(&format!("RUN-NO-RUNNER ci.yml {head} after ")), "{why}");
    assert!(took >= window, "{took:?}");
    // Each run kept its own window: the two were cancelled together, not a window apart as they would be if the second's
    // window began once the first was cancelled.
    let cancels = hub.github().cancels_at();
    assert_eq!(cancels.len(), 2, "{cancels:?}");
    let apart = cancels[1].1.saturating_duration_since(cancels[0].1);
    assert!(
        apart < window / 2,
        "the second run kept its own window, not one after the first's: the two were cancelled {apart:?} apart"
    );
    let mut gone = cancelled(&hub);
    gone.sort_unstable();
    assert_eq!(gone, [1000, 1001], "each run was cancelled");
}

// Where no layer lists an online runner and one could not be read, the engine cannot tell that none is online: the run is
// cancelled, and its words say so, with GitHub's own and whose list each is (the repository's by its full name, the
// organisation's by its name), and do not say that none is.
#[tokio::test]
async fn a_run_is_cancelled_saying_it_could_not_be_told_where_the_runners_cannot_be_read() {
    let hub = on_14900k(Hub::new());
    hub.committed().await;
    hub.github().lists_runners(refused(), Some(refused()));
    hub.github().queue_runs();
    let (why, ()) = tokio::join!(asking(&hub), stopped_once_asked(&hub, 1));
    tokio::time::resume();
    let why = why.expect_err("not run");
    assert!(why.starts_with("RUN-RUNNER-UNKNOWN fast.yml "), "{why}");
    assert!(
        why.contains(
            " 14900k (the runners of the repository acme/widgets: HTTP 403: Resource not accessible by personal access token; \
             the runners of the organisation acme: HTTP 403: Resource not accessible"
        ),
        "{why}"
    );
    assert_eq!(cancelled(&hub), [1000]);
    // A layer read that lists none, beside one refused, is no more known: the refused one may list one.
    let hub = on_14900k(Hub::new());
    hub.committed().await;
    hub.github().lists_runners(Ok(Vec::new()), Some(refused()));
    hub.github().queue_runs();
    let (why, ()) = tokio::join!(asking(&hub), stopped_once_asked(&hub, 1));
    tokio::time::resume();
    let why = why.expect_err("not run");
    assert!(why.starts_with("RUN-RUNNER-UNKNOWN fast.yml "), "{why}");
}

// GitHub's own machines are never offline: a run on them that waits is waited for, and the runners are not asked after.
#[tokio::test]
async fn a_run_on_githubs_own_machines_waits_on_and_the_runners_are_not_asked_after() {
    let hub = Hub::new().with(|config| config.start = WINDOW);
    let head = hub.committed().await;
    hub.github()
        .fast(&head, vec![passed("test")], Some(("test-results", junit_green())));
    hub.github().queue_runs();
    // The window passes and the engine looks at the run once more after it, and has not asked after the runners.
    let starting = async {
        stopped_once_asked(&hub, 1).await;
        passed_and_looked_again(&hub, 3 * WINDOW).await;
        hub.github().start_runs();
    };
    let (said, ()) = tokio::join!(asking(&hub), starting);
    tokio::time::resume();
    assert!(said.unwrap().expect("nothing stopped it").contains("1 of the 1 tests"));
    assert!(cancelled(&hub).is_empty());
    assert_eq!(hub.github().runners_asked(), 0);
}

// A run that has started but whose jobs all wait for a runner is waiting for it, and its time, which a run may take, does
// not run while it does: it waits longer than that time with no job under way and is not cut for it. It says the
// runner it waits for from the first look, before the runners are asked after, and none once a job is under way; and
// its jobs are looked at by one look at a time, which GitHub counts only as the jobs change. What it says of the wait is
// since when its job that waits was created, as GitHub stamps it.
#[tokio::test]
async fn a_started_run_whose_jobs_wait_for_a_runner_is_not_timed_while_they_wait_and_says_which() {
    let hub = on_14900k(Hub::new()).with(|config| {
        config.ci.as_mut().expect("a declaration").fast.too_long = "1s".to_string();
        config.start = Duration::from_millis(300);
    });
    let head = hub.committed().await;
    let results = || Some(("test-results", junit_green()));
    let created = CREATED + 7_000;
    hub.github().fast(
        &head,
        vec![created_at("test", Outcome::Queued, Some(created))],
        results(),
    );
    hub.github().lists_runners(online(), None);
    hub.github().hold_runners();
    hub.github().runs_go_on();
    let (to, mut came) = tokio::sync::mpsc::unbounded_channel();
    let reply = service::CallReply::new(WORK, HaltId(2), to);
    let saying = reply.saying();
    let held: Held<u8, service::CallReply> = Held::new();
    let mut stop = held.hold(1, reply).expect("held").saying(saying);
    let along = |came: &mut tokio::sync::mpsc::UnboundedReceiver<service::Message>| {
        let mut said = Vec::new();
        while let Ok(message) = came.try_recv() {
            if let service::Message::Along { along, .. } = message {
                said.push(along);
            }
        }
        said
    };
    let (place, asked) = (hub.place(), named(&["tools::tests::a"], &[]));
    let (branch, call) = (branch(&place), hub.call());
    let run = "https://github.example/actions/runs/1000".to_string();
    let mut said = Vec::new();
    let watching = async {
        stopped_once_asked(&hub, 1).await;
        // The first thing the engine says of the run names the runner it waits for: it says it at its first look, before
        // it asks after the runners, which it does only once the window has passed. The answer of the runners is held, so
        // that the engine goes no further than its question: what it has said by then it said before it asked.
        until("the engine asking after the runners", || {
            hub.github().runners_asked() >= 1
        })
        .await;
        said.extend(along(&mut came));
        assert_eq!(
            said.first(),
            Some(&Some(service::Along::Runs {
                at: run.clone(),
                queued_for: Some(service::Queued {
                    runner: "14900k".to_string(),
                    since: Some(created)
                })
            })),
            "{said:?}"
        );
        hub.github().release_runners();
        // Past the time a run may take, and more than a hundred looks at its jobs, with no job under way: it is not cut
        // for its time. The engine looks once more after that time has passed, and has not cut it.
        tokio::time::sleep(Duration::from_millis(1100)).await;
        until("a hundred looks at its jobs", || {
            hub.github().jobs_looked().len() >= 100
        })
        .await;
        passed_and_looked_again(&hub, Duration::ZERO).await;
        assert!(cancelled(&hub).is_empty(), "it was cut for its time while it waited");
        // A job under way: the run says no runner, and then passes.
        hub.github()
            .fast(&head, vec![check("test", Outcome::Pending)], results());
        until("the engine saying no runner is waited for", || {
            said.extend(along(&mut came));
            matches!(said.last(), Some(Some(service::Along::Runs { queued_for: None, .. })))
        })
        .await;
        hub.github().fast(&head, vec![passed("test")], results());
        hub.github().finish_runs();
        came
    };
    let repository = tokio::sync::Mutex::new(());
    let (result, mut came) = tokio::join!(
        hub.host.run_tests(&branch, &asked, call, &repository, &mut stop),
        watching
    );
    tokio::time::resume();
    let result = result.unwrap().expect("nothing stopped it");
    assert!(result.contains("1 of the 1 tests passed"), "{result}");
    assert!(!result.contains("did not complete within"), "{result}");
    assert!(cancelled(&hub).is_empty());
    said.extend(along(&mut came));
    assert_eq!(
        said.last(),
        Some(&Some(service::Along::Runs {
            at: run,
            queued_for: None
        })),
        "{said:?}"
    );
    let looks = hub.github().jobs_looked();
    let counted = looks.iter().filter(|look| look.counted).count();
    assert!(looks.len() >= 100, "it waited for its jobs: {} looks", looks.len());
    assert!(counted <= 4, "{counted} of {} looks were counted", looks.len());
}

// A started run whose jobs wait for a runner where none of its kind is online is not cancelled as one no runner took,
// since a job of it has run: the time it waits is counted from when the runners were asked after, and it is cut once
// that time passes the time it may take, said with the job as GitHub ended it once the run was cancelled.
#[tokio::test]
async fn a_started_run_whose_jobs_wait_where_no_runner_is_online_is_timed_and_not_cancelled_as_never_started() {
    let hub = on_14900k(Hub::new()).with(|config| {
        config.ci.as_mut().expect("a declaration").fast.too_long = "1s".to_string();
    });
    let head = hub.committed().await;
    hub.github().fast(
        &head,
        vec![passed("scope"), check("test", Outcome::Queued)],
        Some(("test-results", junit_green())),
    );
    hub.github().lists_runners(Ok(Vec::new()), None);
    hub.github().runs_go_on();
    let (said, ()) = tokio::join!(asking(&hub), stopped_once_asked(&hub, 1));
    tokio::time::resume();
    let said = said.expect("said").expect("nothing stopped it");
    assert!(
        !said.contains("RUN-NO-RUNNER") && !said.contains("RUN-RUNNER-UNKNOWN"),
        "{said}"
    );
    assert!(
        said.contains("the run did not complete within 1 second, the time it may take, and the engine cancelled it"),
        "{said}"
    );
    assert!(
        said.contains("- test: ended without judging the code (cancelled)") && !said.contains(": not complete"),
        "{said}"
    );
    assert_eq!(cancelled(&hub), [1000]);
}

// GitHub says a run queued again once a job of it has run and the next waits for a runner, as a run's test job ends and
// its job that gathers the results waits. Such a run is under way and is not cancelled as never started, though no
// runner of its kind is online or the runners cannot be read: it waits on, and its results are read once it completes.
#[tokio::test]
async fn a_run_queued_again_after_a_job_ran_is_not_cancelled_and_is_read_once_it_completes() {
    for runners in [Ok(Vec::new()), refused()] {
        let hub = on_14900k(Hub::new());
        let head = hub.committed().await;
        let results = || Some(("test-results", junit_green()));
        hub.github()
            .fast(&head, vec![check("test", Outcome::Pending)], results());
        hub.github().lists_runners(runners.clone(), None);
        hub.github().runs_go_on();
        let going = async {
            stopped_once_asked(&hub, 1).await;
            until("a look at its jobs", || !hub.github().jobs_looked().is_empty()).await;
            hub.github().fast(
                &head,
                vec![passed("test"), check("results", Outcome::Queued)],
                results(),
            );
            hub.github().requeue_runs();
            // Several windows pass with the run queued, the runners asked after at each.
            until("the runners asked after twice", || hub.github().runners_asked() >= 2).await;
            hub.github()
                .fast(&head, vec![passed("test"), passed("results")], results());
            hub.github().finish_runs();
        };
        let (said, ()) = tokio::join!(asking(&hub), going);
        tokio::time::resume();
        let said = said.unwrap().expect("nothing stopped it");
        assert!(said.contains("1 of the 1 tests passed"), "{runners:?}: {said}");
        assert!(cancelled(&hub).is_empty(), "{runners:?}: no run was cancelled");
        assert!(hub.github().runners_asked() >= 2, "{runners:?}: it waited windows");
    }
}

// A run the engine first finds queued, with a job that has run and one that waits, is told under way by its jobs alone,
// read once it has waited a window: it is not cancelled where no runner is online, and is read once it completes.
#[tokio::test]
async fn a_run_first_found_queued_with_a_job_that_ran_is_told_under_way_by_its_jobs() {
    let hub = on_14900k(Hub::new());
    let head = hub.committed().await;
    let results = || Some(("test-results", junit_green()));
    hub.github().fast(
        &head,
        vec![passed("test"), check("results", Outcome::Queued)],
        results(),
    );
    hub.github().lists_runners(Ok(Vec::new()), None);
    hub.github().requeue_runs();
    let finishing = async {
        stopped_once_asked(&hub, 1).await;
        passed_and_looked_again(&hub, 4 * WINDOW).await;
        hub.github()
            .fast(&head, vec![passed("test"), passed("results")], results());
        hub.github().finish_runs();
    };
    let (said, ()) = tokio::join!(asking(&hub), finishing);
    tokio::time::resume();
    let said = said.unwrap().expect("nothing stopped it");
    assert!(said.contains("1 of the 1 tests passed"), "{said}");
    assert!(cancelled(&hub).is_empty(), "no run was cancelled");
    assert!(!hub.github().jobs_looked().is_empty(), "its jobs were read");
}

// A run GitHub says is queued and none of whose jobs has started is no run under way, its jobs read to tell so: past the
// window, with no runner of its kind online, it is cancelled as never started, as one with no jobs listed is.
#[tokio::test]
async fn a_queued_run_none_of_whose_jobs_started_is_cancelled_as_never_started() {
    let hub = on_14900k(Hub::new());
    let head = hub.committed().await;
    hub.github().fast(
        &head,
        vec![check("test", Outcome::Passed), check("results", Outcome::Passed)],
        Some(("test-results", junit_green())),
    );
    hub.github().lists_runners(Ok(Vec::new()), None);
    hub.github().queue_runs();
    let (why, ()) = tokio::join!(asking(&hub), stopped_once_asked(&hub, 1));
    tokio::time::resume();
    let why = why.expect_err("not run");
    assert!(
        why.starts_with(&format!("RUN-NO-RUNNER fast.yml {head} after ")),
        "{why}"
    );
    assert!(why.ends_with(" 14900k"), "{why}");
    assert_eq!(cancelled(&hub), [1000]);
    assert!(!hub.github().jobs_looked().is_empty(), "its jobs were read");
}

// A run that waits and is then taken by a runner is timed from then on: a run queued for longer than the time a run may
// take, and then started, is not cut for time at once, as one that had run all that time would be.
#[tokio::test]
async fn a_run_queued_longer_than_the_time_it_may_take_is_not_cut_for_it_once_it_starts() {
    let hub = on_14900k(Hub::new()).with(|config| {
        config.ci.as_mut().expect("a declaration").fast.too_long = "1s".to_string();
        config.start = Duration::from_millis(400);
    });
    let head = hub.committed().await;
    let results = || Some(("test-results", junit_green()));
    hub.github()
        .fast(&head, vec![check("test", Outcome::Pending)], results());
    hub.github().lists_runners(online(), None);
    hub.github().runs_go_on();
    hub.github().queue_runs();
    let starting = async {
        stopped_once_asked(&hub, 1).await;
        passed_and_looked_again(&hub, Duration::from_millis(1100)).await;
        hub.github().start_runs();
        let seen = hub.github().jobs_looked().len();
        until("a look at its jobs once it started", || {
            hub.github().jobs_looked().len() > seen
        })
        .await;
        hub.github().fast(&head, vec![passed("test")], results());
        hub.github().finish_runs();
    };
    let (said, ()) = tokio::join!(asking(&hub), starting);
    tokio::time::resume();
    let said = said.unwrap().expect("nothing stopped it");
    assert!(said.contains("1 of the 1 tests passed"), "{said}");
    assert!(!said.contains("did not complete within"), "{said}");
    assert!(cancelled(&hub).is_empty());
}

// Since when a run's jobs have waited is the time GitHub created the oldest of its jobs that has not started, as GitHub
// stamps it: a job of another state, one that ran, is not counted, and a job with no time is passed over. Where none that
// waits has a time, none is said. A run whose jobs come in turns, each waiting a few seconds, says the creation time of
// the job that waits now, never an earlier one. Fails where the time is the earliest of every job, or where one with no
// time stands for the oldest.
#[test]
fn the_wait_of_a_run_is_counted_from_the_creation_of_its_oldest_job_that_has_not_started() {
    let queued = |name: &str, created: Option<u64>| created_at(name, Outcome::Queued, created);
    let ran = |name: &str, created: u64| created_at(name, Outcome::Passed, Some(created));
    // The first job ran at once, the second and the third were created later and wait.
    let first = vec![
        ran("one", CREATED),
        queued("two", Some(CREATED + 30_000)),
        queued("three", Some(CREATED + 20_000)),
    ];
    assert_eq!(queued_since(&first), Some(CREATED + 20_000));
    // The second started; the third, created later, waits: the wait is the third's.
    let next = vec![
        ran("one", CREATED),
        ran("two", CREATED + 30_000),
        queued("three", Some(CREATED + 45_000)),
    ];
    assert_eq!(queued_since(&next), Some(CREATED + 45_000));
    // A job with no time is passed over, and where none that waits has one, none is said.
    let unknown = vec![queued("two", None), queued("three", Some(CREATED + 9_000))];
    assert_eq!(queued_since(&unknown), Some(CREATED + 9_000));
    assert_eq!(queued_since(&[queued("two", None)]), None);
    assert_eq!(queued_since(&[ran("one", CREATED)]), None, "no job waits");
    assert_eq!(queued_since(&[]), None, "no job is listed");
}

// A run no runner has taken says since when its job that waits has waited, as GitHub stamps it, from its first look, and
// goes on saying it for as long as it waits, whatever the number of looks: where its jobs carry a time, the creation of
// the oldest; where none does, none, said once more when the jobs lose their times. Its jobs are looked at at each look,
// which GitHub counts only as they change: of the dozens of looks, the counted are the three that found a change. Fails
// where the run says the time of its first look, the time of the run, or a time that moves with the looks; where it
// reads no job of a run that has not started; or where each look of its jobs is counted.
#[tokio::test]
async fn a_run_no_runner_has_taken_says_the_creation_of_its_oldest_job_and_reads_its_jobs_at_each_look() {
    let hub = on_14900k(Hub::new());
    let head = hub.committed().await;
    let results = || Some(("test-results", junit_green()));
    let queued = |times: (Option<u64>, Option<u64>)| {
        vec![
            created_at("test", Outcome::Queued, times.0),
            created_at("lint", Outcome::Queued, times.1),
        ]
    };
    hub.github()
        .fast(&head, queued((Some(CREATED + 9_000), Some(CREATED + 4_000))), results());
    hub.github().lists_runners(online(), None);
    hub.github().queue_runs();
    let (to, mut came) = tokio::sync::mpsc::unbounded_channel();
    let reply = service::CallReply::new(WORK, HaltId(2), to);
    let saying = reply.saying();
    let held: Held<u8, service::CallReply> = Held::new();
    let mut stop = held.hold(1, reply).expect("held").saying(saying);
    let (place, asked) = (hub.place(), named(&["tools::tests::a"], &[]));
    let (branch, call) = (branch(&place), hub.call());
    let mut said = Vec::new();
    let mut hear = |came: &mut tokio::sync::mpsc::UnboundedReceiver<service::Message>| {
        while let Ok(message) = came.try_recv() {
            if let service::Message::Along { along, .. } = message {
                said.push(along);
            }
        }
    };
    let watching = async {
        stopped_once_asked(&hub, 1).await;
        until("twelve looks at its jobs", || hub.github().jobs_looked().len() >= 12).await;
        hear(&mut came);
        // The jobs lose their times: the run says it does not know since when they have waited.
        hub.github().fast(&head, queued((None, None)), results());
        let seen = hub.github().jobs_looked().len();
        until("twelve more looks at its jobs", || {
            hub.github().jobs_looked().len() >= seen + 12
        })
        .await;
        hear(&mut came);
        hub.github().fast(&head, vec![passed("test")], results());
        hub.github().start_runs();
        hub.github().finish_runs();
    };
    let repository = tokio::sync::Mutex::new(());
    let (result, ()) = tokio::join!(
        hub.host.run_tests(&branch, &asked, call, &repository, &mut stop),
        watching
    );
    tokio::time::resume();
    result.unwrap().expect("nothing stopped it");
    let runs = |since| {
        Some(service::Along::Runs {
            at: "https://github.example/actions/runs/1000".to_string(),
            queued_for: Some(service::Queued {
                runner: "14900k".to_string(),
                since,
            }),
        })
    };
    assert_eq!(
        said,
        [runs(Some(CREATED + 4_000)), runs(None)],
        "said once for each change in twelve looks: it did not change with them"
    );
    let looks = hub.github().jobs_looked();
    let counted = looks.iter().filter(|look| look.counted).count();
    assert!(
        looks.len() >= 24,
        "it read its jobs at each look: {} looks",
        looks.len()
    );
    assert!(counted <= 6, "{counted} of {} looks were counted", looks.len());
}

// What a run is timed by is the time it did not wait for a runner, which a look sets by what the last look found: the
// stretch since the last look is the time it did not wait where it did not wait at that look, and the window the
// runners are asked after is its own, which starts anew each time the run stops waiting.
#[test]
fn a_run_is_timed_only_by_the_time_it_does_not_wait_for_a_runner() {
    let began = tokio::time::Instant::now();
    let at = |seconds: u64| began + Duration::from_secs(seconds);
    let window = Duration::from_secs(30);
    let mut waiting = Waiting::new(began);
    waiting.tick(at(10), false);
    assert_eq!(waiting.ran_for, Duration::from_secs(10));
    assert!(
        !waiting.due(at(10), window),
        "a run that does not wait is not asked after"
    );
    // It waits from the look at 20: the stretch before it, which did not wait at the look before, is its time.
    waiting.tick(at(20), true);
    assert_eq!(waiting.ran_for, Duration::from_secs(20));
    assert!(!waiting.due(at(49), window));
    assert!(waiting.due(at(50), window));
    // Asked after at 50 and one online: it is asked after again a window later, and what it waited is not its time.
    waiting.tick(at(50), true);
    waiting.asked(at(50), window, true);
    assert_eq!(waiting.ran_for, Duration::from_secs(20));
    assert!(!waiting.due(at(79), window));
    assert!(waiting.due(at(80), window));
    // A job under way: the stretch that held it is still waiting's, the next is the run's.
    waiting.tick(at(90), false);
    assert_eq!(waiting.ran_for, Duration::from_secs(20));
    waiting.tick(at(100), false);
    assert_eq!(waiting.ran_for, Duration::from_secs(30));
    assert!(
        !waiting.due(at(200), window),
        "what it waited is forgotten once it does not wait"
    );
    // It waits again: the window begins anew. The stretch before the look at 110, which did not wait at the look at
    // 100, is its time.
    waiting.tick(at(110), true);
    assert_eq!(waiting.ran_for, Duration::from_secs(40));
    assert!(!waiting.due(at(139), window));
    assert!(waiting.due(at(140), window));
    // Asked after at 140 and none online: the time it waits from then is its time, until one is online again.
    waiting.tick(at(140), true);
    waiting.asked(at(140), window, false);
    assert_eq!(waiting.ran_for, Duration::from_secs(40));
    waiting.tick(at(170), true);
    assert_eq!(waiting.ran_for, Duration::from_secs(70));
    waiting.asked(at(170), window, true);
    waiting.tick(at(200), true);
    assert_eq!(
        waiting.ran_for,
        Duration::from_secs(70),
        "one online again: not its time"
    );
    // Asked after and none online, then a job under way: the stretch before the look that found it is its time, and
    // so is the stretch after it; the wait that follows is not counted until the runners are asked after again.
    waiting.asked(at(200), window, false);
    waiting.tick(at(210), false);
    assert_eq!(waiting.ran_for, Duration::from_secs(80));
    waiting.tick(at(220), true);
    assert_eq!(waiting.ran_for, Duration::from_secs(90));
    waiting.tick(at(230), true);
    assert_eq!(waiting.ran_for, Duration::from_secs(90));
}

// The jobs of a run are looked at by one look at a time however many waits ask: an answer young enough is given to each
// as it is, a look sent now carries the tag of the last answer and GitHub answers it unchanged where nothing changed,
// which costs nothing, and a look after the run is let go is a first look again.
#[tokio::test]
async fn the_waits_on_a_runs_jobs_share_one_look_and_an_unchanged_answer_costs_nothing() {
    use super::super::api::Api;
    let hub = Hub::new();
    let jobs = vec![passed("lint"), check("test", Outcome::Queued)];
    hub.github().fast("c0ffee", jobs.clone(), None);
    let inputs = [
        ("commit".to_string(), "c0ffee".to_string()),
        ("call".to_string(), "x".to_string()),
    ];
    hub.github()
        .dispatch("fast.yml", "main", &inputs)
        .await
        .expect("a run by hand");
    let (looks, api, hour) = (Looks::default(), hub.github(), Duration::from_secs(3600));
    let counted = || hub.github().jobs_looked().iter().filter(|look| look.counted).count();
    let (a, b, c) = tokio::join!(
        looks.jobs(api, 1000_u64, hour),
        looks.jobs(api, 1000_u64, hour),
        looks.jobs(api, 1000_u64, hour)
    );
    for read in [a, b, c] {
        assert_eq!(read.expect("the jobs"), jobs);
    }
    assert_eq!(hub.github().jobs_looked().len(), 1, "three waits, one look");
    let again = looks.jobs(api, 1000_u64, Duration::ZERO).await.expect("the jobs");
    assert_eq!(again, jobs, "unchanged gives the jobs of the answer before");
    assert_eq!(
        (hub.github().jobs_looked().len(), counted()),
        (2, 1),
        "the look sent now was not counted"
    );
    let changed = vec![passed("lint"), passed("test")];
    hub.github().fast("c0ffee", changed.clone(), None);
    assert_eq!(
        looks.jobs(api, 1000_u64, Duration::ZERO).await.expect("the jobs"),
        changed
    );
    assert_eq!(
        (hub.github().jobs_looked().len(), counted()),
        (3, 2),
        "a change is counted"
    );
    looks.forget(1000_u64);
    looks.jobs(api, 1000_u64, hour).await.expect("the jobs");
    assert_eq!(
        (hub.github().jobs_looked().len(), counted()),
        (4, 3),
        "a look after it was let go is a first"
    );
}
