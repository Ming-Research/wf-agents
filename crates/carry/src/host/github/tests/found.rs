//! A call of `run_tests` finds the run it asked for however many runs were made after it: by its number once it has
//! found it, and, where it has not found it, in the latest runs of the workflow, or in every run made since the call
//! began where those do not reach back to it. Where GitHub's list cannot show whether the run was made, the call says
//! so and asks for no other: a run not found is not a run not made.

use super::super::api::{Api, WINDOW};
use super::super::fake::{CLOCK_START, Looked};
use super::again::{asked_for, cut_off};
use super::fast::{junit_green, named};
use super::*;
use crate::host::Named;

/// The runs by hand of the fast workflow that other requests asked for, `count` of them, each made after those before.
fn others(hub: &Hub, count: usize) {
    hub.github().ran_before("fast.yml", "main", &vec![10; count]);
}

impl Hub {
    /// The fast workflow's run of the work's head for the call, which began at this time on the fake's clock, in
    /// milliseconds since 1970; none where the call's stop says no time.
    async fn tests_begun_at(&self, named: &Named, call: Asking, began: Option<u64>) -> Result<Option<String>, Failed> {
        let place = self.place();
        let mut stop = Stop::never().began(began.map(work::Time));
        self.host
            .run_tests(&branch(&place), named, call, &tokio::sync::Mutex::new(()), &mut stop)
            .await
    }

    /// A work whose head the fast workflow runs the tests of: they pass, and its runs go on until they are finished.
    async fn for_the_fast_workflow(&self) -> String {
        let head = self.committed().await;
        self.github()
            .fast(&head, vec![passed("test")], Some(("test-results", junit_green())));
        self.github().runs_go_on();
        head
    }
}

/// How many of these looks GitHub counted against its limit on requests.
fn counted(looks: &[Looked]) -> usize {
    looks.iter().filter(|look| look.counted).count()
}

/// A call that began at this time on the fake's clock, where `made` runs of other calls were made and its own never
/// was: it asks for a run, once, and ends with that run's result. The hub it ran on, to read what it asked of GitHub.
async fn finds_none_of_its_own(made: usize, began: u64) -> Hub {
    let hub = Hub::new();
    let head = hub.for_the_fast_workflow().await;
    others(&hub, made);
    let asked = named(&["tools::tests::a"], &[]);
    let finishing = async {
        asked_for(&hub, 1).await;
        hub.github().finish_runs();
    };
    let (said, ()) = tokio::join!(hub.tests_begun_at(&asked, hub.call(), Some(began)), finishing);
    let said = said.unwrap().expect("nothing stopped it");
    assert!(said.starts_with(&said_of(&head, 1000 + made as u64)), "{made}: {said}");
    assert_eq!(hub.dispatched().len(), 1, "{made}");
    hub
}

/// The words with which a call's result names the run of this number.
fn said_of(head: &str, run: u64) -> String {
    format!("The fast workflow ran on the commit {head} (https://github.example/actions/runs/{run}): 1 of the 1")
}

// A call whose run was found and is then pushed off the latest runs by a hundred and fifty made after it still has its
// run: it reads it by its number, ends with its result, asks for no other run, and reads no runs made since a time.
// Fails where the run is looked for only among the latest runs: then it is not found, and it waits for a run it does
// not see. What GitHub counts against its limit is only what changes: the push of the runs changes the latest runs
// once, and the run is counted once while it is under way and once when it has completed, however often it is looked
// at between; where each look at it were counted, the ten looks would be.
#[tokio::test]
async fn a_run_pushed_off_the_latest_runs_once_found_is_read_by_its_number() {
    let hub = Hub::new();
    let head = hub.for_the_fast_workflow().await;
    let asked = named(&["tools::tests::a"], &[]);
    let call = hub.call();
    let crowding = async {
        asked_for(&hub, 1).await;
        // Its run is found: the wait looked at the runs again after it asked for it.
        let looks = hub.github().looked().len();
        until("the run was looked for again", || {
            hub.github().looked().len() >= looks + 3
        })
        .await;
        let counted_before = counted(&hub.github().looked());
        others(&hub, 150);
        until("the run was looked at by its number again and again", || {
            hub.github().run_looked().len() >= 10
        })
        .await;
        hub.github().finish_runs();
        counted_before
    };
    let (said, counted_before) = tokio::join!(hub.tests_begun_at(&asked, call, Some(CLOCK_START)), crowding);
    let said = said.unwrap().expect("nothing stopped it");
    assert!(said.starts_with(&said_of(&head, 1000)), "{said}");
    assert_eq!(hub.dispatched().len(), 1, "no other run was asked for");
    assert_eq!(
        hub.github().windows_read(),
        Vec::<u64>::new(),
        "no run made since a time was read"
    );
    let latest = hub.github().looked();
    assert_eq!(
        counted(&latest) - counted_before,
        1,
        "only the push changed the latest runs, of {} looks at them",
        latest.len()
    );
    let by_number = hub.github().run_looked();
    assert_eq!(
        counted(&by_number),
        2,
        "the run under way and the run completed, of {} looks at it",
        by_number.len()
    );
}

// A call given again after the engine started again, with a hundred and fifty runs made after the one it asked for,
// finds that run among those made since the call began, as the latest runs no longer reach it nor back to the call: it
// asks for no other run, and waits for that one. The time asked for is a minute before the call began.
#[tokio::test]
async fn a_call_given_again_with_its_run_pushed_off_the_latest_runs_finds_it_among_the_runs_made_since_it_began() {
    let hub = Hub::new();
    let head = hub.for_the_fast_workflow().await;
    let asked = named(&["tools::tests::a"], &[]);
    let call = hub.call();
    cut_off(&hub, hub.tests_begun_at(&asked, call, Some(CLOCK_START))).await;
    others(&hub, 150);
    let finishing = async {
        until("the runs made since the call began were read", || {
            !hub.github().windows_read().is_empty()
        })
        .await;
        hub.github().finish_runs();
    };
    let (said, ()) = tokio::join!(hub.tests_begun_at(&asked, call, Some(CLOCK_START)), finishing);
    let said = said.unwrap().expect("nothing stopped it");
    assert!(said.starts_with(&said_of(&head, 1000)), "{said}");
    assert_eq!(
        hub.dispatched().len(),
        1,
        "the run asked for before is the run waited for"
    );
    assert_eq!(hub.github().windows_read(), [CLOCK_START - 60_000]);
}

// Where the runs made since the call began are more than GitHub gives, a thousand, and the run asked for is not among
// those it gives, the call fails saying GitHub's list cannot show whether the run was made, and asks for no other run:
// a run that is not found is not a run that was not made.
#[tokio::test]
async fn a_run_that_the_runs_since_the_call_began_cannot_show_is_not_taken_for_one_never_made() {
    let hub = Hub::new();
    hub.for_the_fast_workflow().await;
    let asked = named(&["tools::tests::a"], &[]);
    let call = hub.call();
    cut_off(&hub, hub.tests_begun_at(&asked, call, Some(CLOCK_START))).await;
    others(&hub, WINDOW + 100);
    let failed = hub
        .tests_begun_at(&asked, call, Some(CLOCK_START))
        .await
        .expect_err("the run cannot be told of");
    assert!(
        failed.why.starts_with("RUN-WINDOW-PASSED fast.yml 1000 "),
        "{}",
        failed.why
    );
    assert!(failed.hindrance.is_none(), "no wait mends it: {failed:?}");
    assert_eq!(hub.dispatched().len(), 1, "no other run was asked for");
    assert_eq!(hub.github().windows_read().len(), 1);
    // The fake's list ends as GitHub's does: a window of exactly a thousand runs is not known to be all of them.
    let complete = || async {
        hub.github()
            .runs_since("probe.yml", "main", 0)
            .await
            .expect("read")
            .complete
    };
    for _ in 1..WINDOW {
        hub.github().ran("probe.yml", "main", Vec::new());
    }
    assert!(complete().await, "one fewer than a thousand is all");
    hub.github().ran("probe.yml", "main", Vec::new());
    assert!(!complete().await);
}

// Where the runs made since are more than a thousand but the run asked for is among the thousand GitHub gives, it is
// the run waited for: GitHub's cut does not fail what it did not hide.
#[tokio::test]
async fn a_run_among_the_thousand_runs_since_the_call_began_is_used_though_there_are_more() {
    let hub = Hub::new();
    let head = hub.for_the_fast_workflow().await;
    let asked = named(&["tools::tests::a"], &[]);
    let call = hub.call();
    // A hundred runs, then the call's, which is made at 100 seconds after the first and numbered 1100; its time asked
    // for is a minute before the call began, so the runs made before it that count are the sixty last ones.
    others(&hub, 100);
    let began = CLOCK_START + 100_000;
    cut_off(&hub, hub.tests_begun_at(&asked, call, Some(began))).await;
    others(&hub, 950);
    let finishing = async {
        until("the runs made since the call began were read", || {
            !hub.github().windows_read().is_empty()
        })
        .await;
        hub.github().finish_runs();
    };
    let (said, ()) = tokio::join!(hub.tests_begun_at(&asked, call, Some(began)), finishing);
    let said = said.unwrap().expect("nothing stopped it");
    assert!(said.starts_with(&said_of(&head, 1100)), "{said}");
    assert_eq!(hub.dispatched().len(), 1);
    assert_eq!(hub.github().windows_read(), [began - 60_000]);
}

// A call asks for no runs made since a time where the latest runs say all there are, or reach back to the call. Each of
// the two is enough, and each is tried where the other does not hold: a handful of runs made after the call began,
// which are all there are and reach back to nothing; and a hundred and fifty made before it began, of which the latest
// hundred are not all there are but reach back past the call. A call that finds none of its own among them asks for
// one.
#[tokio::test]
async fn a_call_that_finds_no_run_among_latest_runs_that_show_it_was_not_made_reads_no_runs_since_a_time() {
    for (made, began) in [(3, CLOCK_START), (150, CLOCK_START + 150 * 1000 + 120_000)] {
        let hub = finds_none_of_its_own(made, began).await;
        assert_eq!(hub.github().windows_read(), Vec::<u64>::new(), "{made}");
    }
}

// Where the latest runs are not all there are and do not reach back to the call, the runs made since it began are read,
// and where they are all there are and none is the call's, the call's run was not made: it asks for one, once, and does
// not fail as it does where GitHub cut the runs made since short.
#[tokio::test]
async fn a_call_whose_run_is_not_among_all_the_runs_made_since_it_began_asks_for_a_run() {
    let hub = finds_none_of_its_own(150, CLOCK_START).await;
    assert_eq!(hub.github().windows_read(), [CLOCK_START - 60_000]);
}

#[tokio::test]
async fn an_ordinary_lookup_still_uses_a_window_that_ends_short_of_github_s_reported_total() {
    let hub = Hub::new();
    let head = hub.committed().await;
    hub.github()
        .fast(&head, vec![passed("test")], Some(("test-results", junit_green())));
    others(&hub, 150);
    hub.github().short_run_window();
    let asked = named(&["tools::tests::a"], &[]);
    let result = hub
        .tests_begun_at(&asked, hub.call(), Some(CLOCK_START))
        .await
        .expect("the short page ended the ordinary lookup")
        .expect("the run was read");
    assert!(result.starts_with(&said_of(&head, 1150)), "{result}");
    assert_eq!(hub.dispatched().len(), 1);
    assert_eq!(hub.github().windows_read(), [CLOCK_START - 60_000]);
}

// Where the latest runs are not every run there is and do not show the run was not made, and the call's time is not
// known, the call fails saying so and asks for no run: it does not read what it cannot know as a run not made.
#[tokio::test]
async fn a_call_with_no_time_it_began_at_does_not_take_a_run_it_cannot_find_for_one_not_made() {
    let hub = Hub::new();
    hub.for_the_fast_workflow().await;
    others(&hub, 150);
    let asked = named(&["tools::tests::a"], &[]);
    let failed = hub
        .tests_begun_at(&asked, hub.call(), None)
        .await
        .expect_err("it is not told the call's time");
    assert_eq!(failed.why, "RUN-UNKNOWN-BEGAN fast.yml");
    assert_eq!(hub.dispatched().len(), 0, "no run was asked for");
}

// A call given again three times, the first run it asked for cancelled while the engine was stopped and the second
// going on, with a hundred and fifty runs made after both so that neither is among the latest runs nor does the page
// reach back to the call: it finds both among the runs made since the call began, passes over the cancelled one, which
// judged nothing, follows the other, and asks for no third. Reference: the cancelled run judged nothing (the test of a
// request given again whose run was cancelled, in `again`), and GitHub's list of the runs made since a time holds every
// run of it in the window, cancelled or not.
#[tokio::test]
async fn a_call_given_again_with_a_cancelled_and_a_live_run_pushed_off_the_latest_runs_follows_the_live_one() {
    let hub = Hub::new();
    let head = hub.for_the_fast_workflow().await;
    let asked = named(&["tools::tests::a"], &[]);
    let call = hub.call();
    cut_off(&hub, hub.tests_begun_at(&asked, call, Some(CLOCK_START))).await;
    hub.github().cancel_runs();
    // Given again, it finds only a cancelled run among a page that is all there is, and asks for another.
    cut_off(&hub, hub.tests_begun_at(&asked, call, Some(CLOCK_START))).await;
    others(&hub, 150);
    let finishing = async {
        until("the runs made since the call began were read", || {
            !hub.github().windows_read().is_empty()
        })
        .await;
        hub.github().finish_runs();
    };
    let (said, ()) = tokio::join!(hub.tests_begun_at(&asked, call, Some(CLOCK_START)), finishing);
    let said = said.unwrap().expect("nothing stopped it");
    assert!(said.starts_with(&said_of(&head, 1001)), "{said}");
    assert_eq!(hub.dispatched().len(), 2, "no third run was asked for");
    assert_eq!(hub.github().windows_read(), [CLOCK_START - 60_000]);
}
