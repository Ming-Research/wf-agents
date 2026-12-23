//! The machine the engine places a request's run on among those its workflow may run on, as a call of `run_tests` shows
//! it: the work's build where it has an idle runner, else the first declared that has one, else where the build is,
//! GitHub's own machines never being where the build is; the machine is given to the workflow as an input and kept with
//! the run's reading, with why; and a run asked for before the engine started again stays on the machine its title
//! names. The rules themselves, one by one, are the unit tests of [`super::super::machines`].

use driver::load::{RunnersSeen, Seen, UnreadableLayer};
use store::{LayerKind, RunnerLayer};

use super::super::fake::{CLOCK_START, REPOSITORY};
use super::super::machines::HoldOf;
use super::again::cut_off;
use super::fast::{junit_green, measured, measuring, named, timings};
use super::loads::runner;
use super::*;

/// The tests' project with its fast workflow allowed on the machines `14900k` and `nuc`, in that order.
fn on_two_machines(config: &mut Config) {
    config.runners = ["github", "14900k", "nuc"].map(str::to_string).to_vec();
    config.ci.as_mut().expect("a declaration").fast.runners = ["14900k", "nuc"].map(str::to_string).to_vec();
}

/// GitHub lists one runner of each machine, busy as these say.
fn lists_runners(hub: &Hub, busy_14900k: bool, busy_nuc: bool) {
    let runners = vec![
        runner("big-1", true, Some(busy_14900k), "14900k"),
        runner("small-1", true, Some(busy_nuc), "nuc"),
    ];
    hub.github().lists_runners(Ok(runners), None);
}

/// The machine the one run GitHub was asked for was given in the input `runner`.
fn dispatched_to(hub: &Hub) -> String {
    let [Asked::Dispatch { inputs, .. }] = &hub.dispatched()[..] else {
        panic!("one run was asked for: {:?}", hub.dispatched())
    };
    (inputs.iter())
        .find(|(name, _)| name == "runner")
        .map(|(_, machine)| machine.clone())
        .expect("the workflow is given its machine")
}

/// A request of the fast workflow for a test, as a call of the work whose build is on `built_on`; what the host said of
/// the run it placed, through the channel.
async fn asks(hub: &Hub, built_on: Option<&str>) -> tokio::sync::mpsc::UnboundedReceiver<service::Message> {
    let (to, said) = tokio::sync::mpsc::unbounded_channel();
    let reply = service::CallReply::new(WORK, HaltId(1), to);
    let mut stop = (Stop::never().hosting(reply.hosting())).built_on_machine(built_on.map(str::to_string));
    let place = hub.place();
    (hub.host
        .run_tests(
            &branch(&place),
            &named(&["tools::tests::a"], &[]),
            hub.call(),
            &tokio::sync::Mutex::new(()),
            &mut stop,
        )
        .await)
        .expect("run")
        .expect("nothing stopped it");
    said
}

/// A request of the fast workflow for a test, as a call of the work whose build is on `built_on`; the readings the host
/// said of the run it placed.
async fn asks_as_the_work_of(hub: &Hub, built_on: Option<&str>) -> Vec<work::Reading> {
    super::ends::timed(&mut asks(hub, built_on).await)
}

/// What the host said of each machine's runners while it placed a request, by the machine, in order.
async fn reads_of_runners_said_by(hub: &Hub, built_on: Option<&str>) -> Vec<(String, RunnersSeen)> {
    let mut said = asks(hub, built_on).await;
    let mut read = Vec::new();
    while let Ok(message) = said.try_recv() {
        if let service::Message::Machine {
            machine,
            seen: Seen::Runners(runners),
            ..
        } = message
        {
            read.push((machine, runners));
        }
    }
    read
}

/// The machine and the reason a reading says it was placed by.
fn placed_by(readings: &[work::Reading]) -> (String, String) {
    let [reading] = readings else {
        panic!("one run was read: {readings:?}")
    };
    let picked = reading.picked.clone().expect("the run says where it was placed");
    (picked.machine, picked.why)
}

// A request goes to the machine of the work's build where it has an idle runner, and its workflow is given that machine:
// the first declared would take it were the build nowhere. The reading of its run says the machine and why. Fails where
// the build's machine is not given to the pick (the first declared takes the run), where the machine is not given to
// the workflow, or where the reading says none.
#[tokio::test]
async fn a_request_goes_to_the_machine_of_the_works_build_that_has_an_idle_runner_and_says_where_and_why() {
    let hub = Hub::new().with(on_two_machines);
    let head = hub.committed().await;
    hub.github()
        .fast(&head, vec![passed("test")], Some(("test-results", junit_green())));
    lists_runners(&hub, false, false);
    let readings = asks_as_the_work_of(&hub, Some("nuc")).await;
    assert_eq!(dispatched_to(&hub), "nuc");
    assert_eq!(placed_by(&readings), ("nuc".to_string(), "build_here".to_string()));
}

// Where the machine of the work's build has no idle runner, the first declared that has one takes the run: here the
// build's runner is busy and the first declared is idle. Fails where the run waits for the build's machine or goes to a
// machine with no idle runner, or where the runners are listed once for each machine declared.
#[tokio::test]
async fn a_request_goes_to_the_first_declared_machine_with_an_idle_runner_where_the_builds_has_none() {
    let hub = Hub::new().with(on_two_machines);
    let head = hub.committed().await;
    hub.github()
        .fast(&head, vec![passed("test")], Some(("test-results", junit_green())));
    lists_runners(&hub, false, true);
    let readings = asks_as_the_work_of(&hub, Some("nuc")).await;
    assert_eq!(dispatched_to(&hub), "14900k");
    assert_eq!(placed_by(&readings), ("14900k".to_string(), "first".to_string()));
    assert_eq!(
        hub.github().runners_asked(),
        1,
        "the runners of both machines are listed once, not once for each machine"
    );
}

/// The tests' project with its fast workflow allowed on the machine `14900k`, then on GitHub's own machines.
fn on_14900k_then_github(config: &mut Config) {
    on_two_machines(config);
    config.ci.as_mut().expect("a declaration").fast.runners = ["14900k", "github"].map(str::to_string).to_vec();
}

// A work whose latest run was on GitHub's own machines has no build there, since they keep none between runs: its next
// request goes to the first declared machine where that has an idle runner, and to GitHub's own only where it has none,
// as the first that has one. Fails where the run on GitHub's own machines is taken for the work's build, which keeps
// every later request of the work there though the first declared machine is idle.
#[tokio::test]
async fn a_request_of_a_work_last_run_on_githubs_own_machines_goes_to_the_first_declared_with_an_idle_runner() {
    for (busy_14900k, placed) in [(false, "14900k"), (true, "github")] {
        let hub = Hub::new().with(on_14900k_then_github);
        let head = hub.committed().await;
        hub.github()
            .fast(&head, vec![passed("test")], Some(("test-results", junit_green())));
        lists_runners(&hub, busy_14900k, false);
        let readings = asks_as_the_work_of(&hub, Some("github")).await;
        assert_eq!(dispatched_to(&hub), placed, "the 14900k busy: {busy_14900k}");
        assert_eq!(
            placed_by(&readings),
            (placed.to_string(), "first".to_string()),
            "the 14900k busy: {busy_14900k}"
        );
    }
}

/// One online runner of the machine `14900k`, busy or idle as `busy` says, or saying nothing of it.
fn runner_of_14900k(busy: Option<bool>) -> super::super::api::Runner {
    runner("big-1", true, busy, "14900k")
}

/// What GitHub says where the token may not read a list of runners.
fn refused_list() -> super::super::api::Layer {
    Err("HTTP 403: Resource not accessible by integration".to_string())
}

// A machine whose idle runners cannot be counted is not taken for one that has an idle runner: where the repository's
// list of runners is refused and the organisation's lists the machine's only runner busy, the request goes to GitHub's
// own machines, as the first with an idle runner, though the machine is where the work's build is; before, the refused
// list made the count unknown and the unknown count idle, so that every request queued on the machine. Fails where the
// request is dispatched to `14900k`.
#[tokio::test]
async fn a_machine_whose_repository_list_is_refused_and_whose_listed_runner_is_busy_does_not_take_the_request() {
    let hub = Hub::new().with(on_14900k_then_github);
    let head = hub.committed().await;
    hub.github()
        .fast(&head, vec![passed("test")], Some(("test-results", junit_green())));
    hub.github()
        .lists_runners(refused_list(), Some(Ok(vec![runner_of_14900k(Some(true))])));
    let readings = asks_as_the_work_of(&hub, Some("14900k")).await;
    assert_eq!(dispatched_to(&hub), "github");
    assert_eq!(placed_by(&readings), ("github".to_string(), "first".to_string()));
}

// The runners the lists that can be read give are counted where another list cannot be read: an idle runner of the
// organisation's list takes the request, as the work's build, though the repository's list is refused. Fails where the
// refused list makes the whole count unknown, which sends the request to GitHub's own machines.
#[tokio::test]
async fn a_machine_whose_repository_list_is_refused_takes_the_request_for_an_idle_runner_of_the_other_list() {
    let hub = Hub::new().with(on_14900k_then_github);
    let head = hub.committed().await;
    hub.github()
        .fast(&head, vec![passed("test")], Some(("test-results", junit_green())));
    hub.github()
        .lists_runners(refused_list(), Some(Ok(vec![runner_of_14900k(Some(false))])));
    let readings = asks_as_the_work_of(&hub, Some("14900k")).await;
    assert_eq!(dispatched_to(&hub), "14900k");
    assert_eq!(placed_by(&readings), ("14900k".to_string(), "build_here".to_string()));
}

// Where neither list can be read nothing is known of the machine, which is none with an idle runner: the request goes
// to GitHub's own machines. Fails where the machine's runners that cannot be listed are taken as idle.
#[tokio::test]
async fn a_machine_whose_lists_of_runners_are_both_refused_does_not_take_the_request() {
    let hub = Hub::new().with(on_14900k_then_github);
    let head = hub.committed().await;
    hub.github()
        .fast(&head, vec![passed("test")], Some(("test-results", junit_green())));
    hub.github().lists_runners(refused_list(), Some(refused_list()));
    let readings = asks_as_the_work_of(&hub, Some("14900k")).await;
    assert_eq!(dispatched_to(&hub), "github");
    assert_eq!(placed_by(&readings), ("github".to_string(), "first".to_string()));
}

// A runner whose busy state GitHub does not give is neither busy nor idle: it is not counted as an idle runner, so that
// the request goes on to the next machine. Fails where it is counted idle.
#[tokio::test]
async fn a_runner_that_does_not_say_whether_it_is_busy_is_not_counted_as_idle() {
    let hub = Hub::new().with(on_14900k_then_github);
    let head = hub.committed().await;
    hub.github()
        .fast(&head, vec![passed("test")], Some(("test-results", junit_green())));
    hub.github().lists_runners(Ok(vec![runner_of_14900k(None)]), None);
    let readings = asks_as_the_work_of(&hub, Some("14900k")).await;
    assert_eq!(dispatched_to(&hub), "github");
    assert_eq!(placed_by(&readings), ("github".to_string(), "first".to_string()));
}

// A placement says to the work's loop what it read of each machine's runners, a list it could not read included, with
// whose list it was and GitHub's words, so that a machine whose runners cannot be counted is seen where no run waits
// for it. Fails where nothing is said at a placement, where a list not read is left out, or where the name of the
// repository or of its organisation is not the one the list is of.
#[tokio::test]
async fn a_placement_says_what_it_read_of_each_machines_runners_and_the_lists_it_could_not_read() {
    let hub = Hub::new().with(on_14900k_then_github);
    let head = hub.committed().await;
    hub.github()
        .fast(&head, vec![passed("test")], Some(("test-results", junit_green())));
    hub.github()
        .lists_runners(refused_list(), Some(Ok(vec![runner_of_14900k(Some(true))])));
    let read = reads_of_runners_said_by(&hub, Some("14900k")).await;
    assert_eq!(
        read,
        [(
            "14900k".to_string(),
            RunnersSeen {
                source: REPOSITORY.to_string(),
                online: 1,
                busy: 1,
                unreadable: vec![UnreadableLayer {
                    layer: RunnerLayer {
                        kind: LayerKind::Repository,
                        name: REPOSITORY.to_string(),
                    },
                    why: refused_list().expect_err("refused"),
                }],
            }
        )],
        "GitHub's own machines are none of the runners listed"
    );
}

// A count that claims to be whole is told to the work's loop only where every runner of the machine says whether it is
// busy: where one does not, and every list was read, nothing is told, as the wait for a run tells nothing. Fails where
// the placement tells the runner as one that is not busy, which makes the machine's busy runners fewer than they are.
#[tokio::test]
async fn a_placement_tells_no_count_of_a_machine_one_of_whose_runners_does_not_say_whether_it_is_busy() {
    let hub = Hub::new().with(on_14900k_then_github);
    let head = hub.committed().await;
    hub.github()
        .fast(&head, vec![passed("test")], Some(("test-results", junit_green())));
    hub.github().lists_runners(
        Ok(vec![
            runner_of_14900k(None),
            runner("big-2", true, Some(true), "14900k"),
        ]),
        None,
    );
    let read = reads_of_runners_said_by(&hub, Some("14900k")).await;
    assert_eq!(read, [], "GitHub did not say whether big-1 is busy");
    assert_eq!(dispatched_to(&hub), "github", "and it is not counted as idle either");
}

// Where a list could not be read, what the other lists give is already said to be at least that many, so a runner that
// does not say whether it is busy is counted online and not busy, and the list not read is told. Fails where the list
// not read is left out because of the runner, or where the runner is left out of the count of those online.
#[tokio::test]
async fn a_placement_tells_the_list_not_read_whatever_the_runners_of_the_others_say() {
    let hub = Hub::new().with(on_14900k_then_github);
    let head = hub.committed().await;
    hub.github()
        .fast(&head, vec![passed("test")], Some(("test-results", junit_green())));
    hub.github()
        .lists_runners(refused_list(), Some(Ok(vec![runner_of_14900k(None)])));
    let read = reads_of_runners_said_by(&hub, Some("14900k")).await;
    let [(machine, seen)] = &read[..] else {
        panic!("one machine's runners were said: {read:?}")
    };
    assert_eq!(machine, "14900k");
    assert_eq!((seen.online, seen.busy), (1, 0));
    assert_eq!(
        (seen.unreadable.iter())
            .map(|unreadable| (unreadable.layer.kind, unreadable.layer.name.as_str()))
            .collect::<Vec<_>>(),
        [(LayerKind::Repository, REPOSITORY)]
    );
}

// The organisation's list that is refused is named by the organisation, whose name is the owner of the repository, and not
// by the repository; the count is of the list read. Fails where the list is named by the repository's full name.
#[tokio::test]
async fn an_organisations_list_that_is_refused_is_named_by_the_organisation() {
    let hub = Hub::new().with(on_14900k_then_github);
    let head = hub.committed().await;
    hub.github()
        .fast(&head, vec![passed("test")], Some(("test-results", junit_green())));
    hub.github()
        .lists_runners(Ok(vec![runner_of_14900k(Some(false))]), Some(refused_list()));
    let read = reads_of_runners_said_by(&hub, Some("14900k")).await;
    let [(_, seen)] = &read[..] else {
        panic!("one machine's runners were said: {read:?}")
    };
    assert_eq!((seen.online, seen.busy), (1, 0));
    assert_eq!(
        (seen.unreadable.iter())
            .map(|unreadable| (unreadable.layer.kind, unreadable.layer.name.as_str()))
            .collect::<Vec<_>>(),
        [(LayerKind::Organisation, "acme")]
    );
}

// A request given again after the engine started again, whose run is on GitHub already, stays on the machine the run's
// title names and asks for no other run, though the machines say something else now: the work's build is on the first
// declared machine and the run is on the second. Its reading says it was found. Fails where the run is placed again by
// the rules, which would put it on the first declared machine and ask for a second run.
#[tokio::test]
async fn a_request_given_again_stays_on_the_machine_its_run_was_placed_on() {
    let hub = Hub::new().with(on_two_machines);
    let head = hub.committed().await;
    hub.github()
        .fast(&head, vec![passed("test")], Some(("test-results", junit_green())));
    hub.github().runs_go_on();
    lists_runners(&hub, true, false);
    let asked = named(&["tools::tests::a"], &[]);
    let call = hub.call();
    let tests = |built_on: Option<String>, began: Option<work::Time>| {
        let (to, said) = tokio::sync::mpsc::unbounded_channel();
        let reply = service::CallReply::new(WORK, HaltId(1), to);
        let stop = Stop::never()
            .hosting(reply.hosting())
            .built_on_machine(built_on)
            .began(began);
        (stop, said)
    };
    let place = hub.place();
    let branch = branch(&place);
    let repository = tokio::sync::Mutex::new(());
    let (mut first, _first_said) = tests(None, Some(work::Time(CLOCK_START)));
    let before = hub.host.run_tests(&branch, &asked, call, &repository, &mut first);
    cut_off(&hub, before).await;
    assert_eq!(dispatched_to(&hub), "nuc");
    // The engine starts again: the machines are as they were not when the run was placed.
    lists_runners(&hub, false, true);
    let (mut again, mut said) = tests(Some("14900k".to_string()), Some(work::Time(CLOCK_START)));
    let looked = hub.github().looked().len();
    let finishing = async {
        until("the run asked for before was looked at again", || {
            hub.github().looked().len() > looked
        })
        .await;
        hub.github().finish_runs();
    };
    let (ended, ()) = tokio::join!(
        hub.host.run_tests(&branch, &asked, call, &repository, &mut again),
        finishing
    );
    ended.expect("run").expect("nothing stopped it");
    assert_eq!(hub.dispatched().len(), 1, "no second run was asked for");
    assert_eq!(
        placed_by(&super::ends::timed(&mut said)),
        ("nuc".to_string(), "from_title".to_string())
    );
}

// The runs of a call are read once for the pick and the wait that follows it together: a call given again whose run the
// latest runs no longer hold, as a hundred and fifty made after it push it off them, reads the runs made since the call
// began once, though the pick looks for its run on a machine and the wait looks for it to follow it. Fails where the pick
// and the wait each read them, which on a project whose runs are many is ten requests more for each call.
#[tokio::test]
async fn the_pick_and_the_wait_after_it_read_the_runs_made_since_the_call_began_once() {
    let hub = Hub::new().with(on_two_machines);
    let head = hub.committed().await;
    hub.github()
        .fast(&head, vec![passed("test")], Some(("test-results", junit_green())));
    hub.github().runs_go_on();
    lists_runners(&hub, false, false);
    let asked = named(&["tools::tests::a"], &[]);
    let call = hub.call();
    let place = hub.place();
    let branch = branch(&place);
    let repository = tokio::sync::Mutex::new(());
    let mut first = Stop::never().began(Some(work::Time(CLOCK_START)));
    cut_off(&hub, hub.host.run_tests(&branch, &asked, call, &repository, &mut first)).await;
    hub.github().ran_before("fast.yml", "main", &[10; 150]);
    let finishing = async {
        until("the runs made since the call began were read", || {
            !hub.github().windows_read().is_empty()
        })
        .await;
        hub.github().finish_runs();
    };
    let mut again = Stop::never().began(Some(work::Time(CLOCK_START)));
    let (ended, ()) = tokio::join!(
        hub.host.run_tests(&branch, &asked, call, &repository, &mut again),
        finishing
    );
    ended.expect("run").expect("nothing stopped it");
    assert_eq!(
        hub.dispatched().len(),
        1,
        "the run asked for before is the run waited for"
    );
    assert_eq!(hub.github().windows_read(), [CLOCK_START - 60_000]);
}

/// The installation's machines, where every job on the machine `nuc` is dispatched by the engine.
pub(super) fn nuc_engine_only() -> Arc<Machines> {
    Arc::new(Machines::new(Arc::new(service::SystemClock)).engine_only(["nuc".to_string()]))
}

/// A measurement of the work 9 asks for the machine.
pub(super) fn measuring_on(machine: &'static str) -> HoldOf<'static> {
    HoldOf {
        machine,
        work: WorkNumber(9),
        asking: "call/9".to_string(),
        measure: "compare",
        again: 0,
        slice: 0,
        visit: 0,
        cores: None,
        too_long: Duration::from_secs(60),
    }
}

// A request whose workflow may run on two machines, the first of which a measurement holds closed from its asking, goes to
// the second: the closed machine is skipped though its runner is idle. Its reading says where and why. Fails where the
// closed machine takes the run.
#[tokio::test]
async fn a_request_for_a_machine_a_measurement_holds_closed_goes_to_the_next_machine_declared() {
    let machines = nuc_engine_only();
    let hub = Hub::new().with(|config| {
        config.machines = machines.clone();
        config.runners = ["github", "14900k", "nuc"].map(str::to_string).to_vec();
        config.ci.as_mut().expect("a declaration").fast.runners = ["nuc", "14900k"].map(str::to_string).to_vec();
    });
    let head = hub.committed().await;
    hub.github()
        .fast(&head, vec![passed("test")], Some(("test-results", junit_green())));
    lists_runners(&hub, false, false);
    let stop = Stop::never();
    let mut hold = machines.hold(&stop, measuring_on("nuc")).expect("asked");
    let turn = (machines.turn_held(&mut hold, Duration::from_millis(5)).await)
        .expect("no fault")
        .expect("the turn");
    let readings = asks_as_the_work_of(&hub, None).await;
    assert_eq!(dispatched_to(&hub), "14900k");
    assert_eq!(placed_by(&readings), ("14900k".to_string(), "first".to_string()));
    drop(turn);
}

// A request whose workflow may run on the one machine a measurement holds is not dispatched: it says it waits for the
// machine and behind which work, and goes once the measurement's request ends, on the machine, as the only one declared.
// Fails where it is dispatched while the machine is held, where it says nothing of whom it waits behind, or where it
// does not go on once the machine opens.
#[tokio::test]
async fn a_request_for_the_one_machine_declared_that_a_measurement_holds_waits_for_it_and_goes_when_it_opens() {
    let machines = nuc_engine_only();
    let hub = Hub::new().with(|config| {
        config.machines = machines.clone();
        config.runners = ["github", "nuc"].map(str::to_string).to_vec();
        config.ci.as_mut().expect("a declaration").fast.runners = vec!["nuc".to_string()];
    });
    let head = hub.committed().await;
    hub.github()
        .fast(&head, vec![passed("test")], Some(("test-results", junit_green())));
    let measuring_stop = Stop::never();
    let mut hold = machines.hold(&measuring_stop, measuring_on("nuc")).expect("asked");
    let turn = (machines.turn_held(&mut hold, Duration::from_millis(5)).await)
        .expect("no fault")
        .expect("the turn");
    let (to, mut came) = tokio::sync::mpsc::unbounded_channel();
    let reply = service::CallReply::new(WORK, HaltId(1), to);
    let saying = reply.saying();
    let held: Held<u8, service::CallReply> = Held::new();
    let mut stop = held.hold(1, reply).expect("held").saying(saying);
    let place = hub.place();
    let on = branch(&place);
    let repository = tokio::sync::Mutex::new(());
    let tests = named(&["tools::tests::a"], &[]);
    let asking = hub.host.run_tests(&on, &tests, hub.call(), &repository, &mut stop);
    tokio::pin!(asking);
    let mut said = Vec::new();
    let waits = async {
        while !matches!(said.last(), Some(Some(service::Along::WaitsForMachine { .. }))) {
            match came.recv().await {
                Some(service::Message::Along { along, .. }) => said.push(along),
                Some(_) => {}
                None => panic!("the request said nothing more"),
            }
        }
    };
    tokio::select! {
        _ = &mut asking => panic!("the request ran while the machine was held"),
        () = waits => {}
    }
    assert!(
        matches!(
            said.last(),
            Some(Some(service::Along::WaitsForMachine { machine, behind, .. }))
                if machine == "nuc" && behind.as_ref().map(|held| held.work) == Some(WorkNumber(9))
        ),
        "{said:?}"
    );
    assert!(
        hub.dispatched().is_empty(),
        "no run is asked for while the machine is held"
    );
    drop(turn);
    drop(hold);
    let result = asking.await.expect("run").expect("nothing stopped it");
    assert!(!result.is_empty(), "the request was run and read");
    assert_eq!(dispatched_to(&hub), "nuc");
}

// A run the engine placed on an engine-only machine is held in its account until the host has read the run, though GitHub
// lists none of the runs: a measurement asked for meanwhile is not dispatched, and the account counts the run. Fails
// where the placement is let go before the run is read (the account then counts none, and the measurement is dispatched
// beside the run), which the lists of GitHub, hidden here as they are for some seconds after a dispatch, cannot show.
#[tokio::test]
async fn a_run_placed_on_an_engine_only_machine_holds_it_until_read_though_github_lists_none_of_the_runs() {
    let machines = nuc_engine_only();
    let hub = Hub::new()
        .with(measuring)
        .with(|config| {
            config.machines = machines.clone();
            config.runners = ["github", "nuc"].map(str::to_string).to_vec();
            let ci = config.ci.as_mut().expect("a declaration");
            ci.fast.runners = vec!["nuc".to_string()];
            for measurement in ci.measure.values_mut() {
                measurement.runners = vec!["nuc".to_string()];
            }
        })
        .sharing();
    let head = hub.committed().await;
    hub.github()
        .fast(&head, vec![passed("test")], Some(("test-results", junit_green())));
    hub.github().of_workflow(
        "measure.yml",
        &head,
        vec![passed("bench")],
        Some(("measurement", timings())),
    );
    hub.github().lists_runners(Ok(Vec::new()), None);
    hub.github().hide_runs();
    let named_tests = named(&["tools::tests::a"], &[]);
    let fast = hub.named_check(&named_tests);
    let measurement = measured(&["compare"]);
    let meanwhile = async {
        until("the fast run was asked for", || hub.dispatched().len() == 1).await;
        assert_eq!(
            machines.placed("nuc"),
            1,
            "the run is on the account of the machine while it is read"
        );
        let measure = hub.named_check(&measurement);
        tokio::pin!(measure);
        tokio::select! {
            ended = &mut measure => panic!("the measurement ended beside the run: {ended:?}"),
            () = until("a run of the measurement was asked for", || hub.dispatched().len() > 1) => {
                panic!("the measurement was asked for beside the run the engine placed")
            }
            () = tokio::time::sleep(Duration::from_millis(40)) => {}
        }
        assert_eq!(machines.placed("nuc"), 1, "the run is on the account still");
    };
    tokio::select! {
        ended = fast => panic!("the request ended before it was read: {ended:?}"),
        () = meanwhile => {}
    }
}
