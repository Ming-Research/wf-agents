//! A cell reads views of the items by the tool `look`, which the loop answers itself through what works out the views
//! (`service::Views`), since only the loop holds the driver they are worked out from. Views that read the host of the
//! asking work's project are worked out once the loop read the host off the loop, once for the call, and their result
//! is kept, as it brought in what the records do not hold; a result worked out from the records alone is not. The
//! views here are the test's, which say what they were asked; the page's are tested with the page's code (crate `web`,
//! `routes::look`).

use std::collections::BTreeSet;
use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, Mutex};

use decide::HaltId;
use service::{
    BranchesSaid, HostBranch, HostRead, Message, OpenPull, PullClosed, PullClosedSaid, PullsSaid, Release,
    ReleaseReply, Round, RoundReply, Rounds, Script, Scripted,
};
use store::{Storage, Store, WorkNumber};
use tokio::sync::Notify;
use work::{Ask, Halt, Time, Work};

use super::Recording;
use crate::works::{Forks, Trial, trial_script_text};

/// The trial's script, the build asking for views by this request where it asks the CI.
fn script_asking(request: &str) -> Script {
    let ci = r#"asks = [{ tool = "ci", input = "the work's branch" }]"#;
    let text = trial_script_text();
    assert!(text.contains(ci), "the trial's build asks the CI");
    Script::read(&text.replace(ci, &format!("asks = [{{ tool = \"look\", input = '{request}' }}]")))
        .expect("the script reads")
}

/// A call the views were asked: the work that asked, its project, the time, the request, and what the host said where
/// the loop read it for the call.
type Call = (WorkNumber, Option<String>, Time, String, Option<HostRead>);

const ITEM_PULL: &str = r#"{"item": 2, "part": "pull"}"#;

/// Views that say what each call asked of them, and keep it; a request that names `pulls` reads the host.
#[derive(Default)]
struct Asked {
    calls: Mutex<Vec<Call>>,
}

impl service::Views for Asked {
    fn prepare_call(
        self: Arc<Self>,
        _: &driver::Driver,
        _: (WorkNumber, Option<&str>),
        _: HaltId,
        input: &str,
    ) -> service::PreparedViews {
        let pulls = input.contains("pulls");
        let items = if input == ITEM_PULL {
            vec![WorkNumber(2)]
        } else {
            Vec::new()
        };
        let input = input.to_string();
        service::PreparedViews {
            reads: service::ViewReads {
                pulls,
                items,
                queue: input.contains("queue"),
            },
            render: Box::new(move |driver, now, (work, project), _, host| {
                let held = driver.work(work).is_some();
                let call = (work, project.map(str::to_string), now, input.clone(), host.cloned());
                self.calls.lock().expect("the calls").push(call);
                (
                    format!("Views of {input} for {work}, of {project:?}, which the driver holds: {held}."),
                    Vec::new(),
                )
            }),
        }
    }

    // The trial flow has no datum whose versions name an item, so no round of it is given one.
    fn item(&self, _: &driver::Driver, _: Time, asking: (WorkNumber, Option<&str>), item: store::ItemNumber) -> String {
        panic!(
            "the views of {item} are asked for {}, whose flow names no item",
            asking.0
        )
    }
}

/// What the host of the trial's project says where the views of `look` read it, and each read and close the acts asked
/// of it, by what was asked and of which project, in order; and what it says of closing a pull request, which it closes
/// once, as GitHub does, an open one closed and one closed already left as it is. Every ask to close is kept, a second
/// one of the same pull request as finding it closed, so that a test sees a pull request asked to close twice.
pub(super) struct HostAsked {
    pulls: PullsSaid,
    branches: BranchesSaid,
    panic_in_branches: bool,
    queue_gate: Option<Arc<QueueGate>>,
    asked: Mutex<Vec<(&'static str, String)>>,
    /// What it says of closing a pull request; with none, that it keeps no pull requests, as the local repository.
    closing: Option<PullClosedSaid>,
    /// Each pull request it closed, once, with the words said on it, in order.
    closed: Mutex<Vec<(u64, String)>>,
    /// Each pull request it was asked to close and found closed already, in order, once for each such ask.
    found_closed: Mutex<Vec<u64>>,
}

#[derive(Default)]
struct QueueGate {
    started: Notify,
    finish: Notify,
}

impl HostAsked {
    fn new(pulls: PullsSaid, branches: BranchesSaid) -> HostAsked {
        HostAsked {
            pulls,
            branches,
            panic_in_branches: false,
            queue_gate: None,
            asked: Mutex::new(Vec::new()),
            closing: None,
            closed: Mutex::new(Vec::new()),
            found_closed: Mutex::new(Vec::new()),
        }
    }

    /// A host with no pull requests or branches to read, which says this of each pull request it is asked to close.
    pub(super) fn closing(said: PullClosedSaid) -> HostAsked {
        HostAsked {
            closing: Some(said),
            ..HostAsked::new(Ok(None), Ok(None))
        }
    }

    pub(super) fn asked(&self) -> Vec<(&'static str, String)> {
        self.asked.lock().expect("the reads").clone()
    }

    /// Each pull request it closed, with the words said on it, in order.
    pub(super) fn closed(&self) -> Vec<(u64, String)> {
        self.closed.lock().expect("the closes").clone()
    }

    /// Each pull request it was asked to close and found closed already, once for each such ask, in order.
    pub(super) fn found_closed(&self) -> Vec<u64> {
        self.found_closed.lock().expect("the closes found").clone()
    }

    /// How many times it was asked to close a pull request of this project, whatever it said.
    pub(super) fn asked_to_close(&self, project: &str) -> usize {
        (self.asked().iter())
            .filter(|(what, of)| *what == "close" && of == project)
            .count()
    }
}

/// The trial's acts, whose host says what [`HostAsked`] is given.
pub(super) struct Hosting {
    pub(super) acts: Arc<Recording>,
    pub(super) host: Arc<HostAsked>,
}

impl Rounds for Hosting {
    fn give(&self, round: Round, reply: RoundReply) {
        self.acts.give(round, reply);
    }

    fn stop(&self, round: Round, reply: RoundReply) {
        self.acts.stop(round, reply);
    }

    fn release(&self, release: Release, reply: ReleaseReply) {
        self.acts.release(release, reply);
    }

    fn queue(
        &self,
        project: &str,
    ) -> Pin<Box<dyn Future<Output = Result<service::QueueReading, service::QueueIssue>> + Send + '_>> {
        self.host
            .asked
            .lock()
            .expect("the reads")
            .push(("queue", project.to_string()));
        let gate = self.host.queue_gate.clone();
        Box::pin(async move {
            if let Some(gate) = gate {
                gate.started.notify_one();
                gate.finish.notified().await;
            }
            tokio::task::yield_now().await;
            Ok(service::QueueReading {
                began: Time(1),
                ended: Time(2),
                repositories: Vec::new(),
            })
        })
    }

    fn open_pulls(&self, project: &str) -> Pin<Box<dyn Future<Output = PullsSaid> + Send + '_>> {
        self.host
            .asked
            .lock()
            .expect("the reads")
            .push(("pulls", project.to_string()));
        let said = self.host.pulls.clone();
        Box::pin(async move { said })
    }

    fn work_pulls(&self, project: &str, work: WorkNumber) -> Pin<Box<dyn Future<Output = PullsSaid> + Send + '_>> {
        self.host
            .asked
            .lock()
            .expect("the reads")
            .push(("work_pulls", format!("{project}/{work}")));
        let said = self.host.pulls.clone();
        Box::pin(std::future::ready(said))
    }

    fn branches(&self, project: &str) -> Pin<Box<dyn Future<Output = BranchesSaid> + Send + '_>> {
        self.host
            .asked
            .lock()
            .expect("the reads")
            .push(("branches", project.to_string()));
        let said = self.host.branches.clone();
        let panic_in_branches = self.host.panic_in_branches;
        Box::pin(async move {
            assert!(!panic_in_branches, "the branch read failed");
            said
        })
    }

    fn close_pull(
        &self,
        project: &str,
        number: u64,
        said: String,
    ) -> Pin<Box<dyn Future<Output = PullClosedSaid> + Send + '_>> {
        self.host
            .asked
            .lock()
            .expect("the reads")
            .push(("close", project.to_string()));
        let answer = match &self.host.closing {
            None => Ok(PullClosed::NoPulls),
            Some(Ok(PullClosed::Closed)) => {
                let mut closed = self.host.closed.lock().expect("the closes");
                match closed.iter().any(|(pull, _)| *pull == number) {
                    true => self.host.found_closed.lock().expect("the closes found").push(number),
                    false => closed.push((number, said)),
                }
                Ok(PullClosed::Closed)
            }
            Some(other) => other.clone(),
        };
        Box::pin(async move { answer })
    }
}

/// The call of the tool `look` the work made, where it made one, and its result where it has one.
fn look_made(work: &Work) -> Option<(HaltId, Option<String>)> {
    let call = (work.halts.iter()).find_map(|(call, what)| {
        matches!(what, Halt::Asked(Ask::Tool { name, .. }) if name == service::LOOK).then_some(*call)
    })?;
    Some((
        call,
        work.results
            .get(&call)
            .map(|r| r.read().expect("the text is held").to_string()),
    ))
}

/// The call of the tool `look` the work made, and its result where it has one.
fn look_call(work: &Work) -> (HaltId, Option<String>) {
    let call = (work.halts.iter())
        .find_map(|(call, what)| {
            matches!(what, Halt::Asked(Ask::Tool { name, .. }) if name == service::LOOK).then_some(*call)
        })
        .expect("the work asked for the tool look");
    (
        call,
        work.results
            .get(&call)
            .map(|r| r.read().expect("the text is held").to_string()),
    )
}

// Reads: a cell's call of `look` is answered by the loop through the views, at once and once, with the request as the
// cell made it, the asking work's number and its item's project, and the loop's time, reading the driver the loop
// holds; no carrier of the tools is handed it, which the trial's check of what was handed out holds, and the work goes
// on to its end. Fails where the call goes to the tools, which have no such tool, where the views are asked for another
// work or project, or where the call is answered twice.
#[tokio::test(start_paused = true)]
async fn a_cells_call_of_look_is_answered_by_the_loop_through_the_views_for_the_asking_work_and_its_project() {
    let request = r#"[{"item": 3}]"#;
    let views = Arc::new(Asked::default());
    let forks = Forks {
        views: Some(views.clone()),
        ..Forks::default()
    };
    let mut trial = Trial::opened_by(script_asking(request), (None, None), Scripted::halts(), forks);
    let (_, work) = trial.add("Greet the user", &[]);
    trial.let_on(work);
    trial.drive(work).await;
    let (_, result) = look_call(&trial.work(work));
    let project = (trial.service.driver().work(work))
        .and_then(|kept| kept.item.project.clone())
        .expect("the item has a project");
    assert_eq!(
        result.as_deref(),
        Some(
            format!(
                "Views of {request} for {work}, of {:?}, which the driver holds: true.",
                Some(&project)
            )
            .as_str()
        )
    );
    let calls = views.calls.lock().expect("the calls").clone();
    assert_eq!(calls.len(), 1, "the call is answered once");
    let (asking, of, _, input, host) = &calls[0];
    assert_eq!(
        (*asking, of.as_deref(), input.as_str(), host),
        (work, Some(project.as_str()), request, &None)
    );
}

#[tokio::test(start_paused = true)]
async fn a_queue_only_look_reads_the_queue_once_and_keeps_the_result() {
    let request = r#"[{"queue": 0}, {"queue": 0}]"#;
    let views = Arc::new(Asked::default());
    let host = Arc::new(HostAsked::new(Ok(None), Ok(None)));
    let forks = Forks {
        views: Some(views.clone()),
        host: Some(host.clone()),
        ..Forks::default()
    };
    let mut trial = Trial::opened_by(script_asking(request), (None, None), Scripted::halts(), forks);
    let (_, work) = trial.add("Greet the user", &[]);
    trial.let_on(work);
    trial.until_the_owners_call(work).await;
    trial.let_go_on(work);
    while !matches!(look_made(&trial.work(work)), Some((_, Some(_)))) {
        trial.step().await.expect("the host read is delivered");
    }
    let calls = views.calls.lock().expect("the calls");
    assert_eq!(calls.len(), 1);
    let read = calls[0].4.as_ref().expect("host was read");
    assert_eq!(host.asked(), [("queue", read.project.clone())]);
    assert_eq!(read.queue.as_ref().unwrap().as_ref().unwrap().began, Time(1));
    assert!(look_call(&trial.work(work)).1.is_some());
}

#[tokio::test(start_paused = true)]
async fn a_late_queue_read_leaves_a_withdrawn_look_result_in_place() {
    let gate = Arc::new(QueueGate::default());
    let views = Arc::new(Asked::default());
    let forks = Forks {
        views: Some(views.clone()),
        host: Some(Arc::new(HostAsked {
            queue_gate: Some(gate.clone()),
            ..HostAsked::new(Ok(None), Ok(None))
        })),
        ..Forks::default()
    };
    let script = Script::read(
        r#"
        [[flows.trial.rounds]]
        cell = "plan"
        asks = [{ tool = "look", input = '[{"queue":0}]' }]
        "#,
    )
    .expect("the first round asks for the queue");
    let mut trial = Trial::opened_by(script, (None, None), Scripted::halts(), forks);
    let (_, work) = trial.add("Greet the user", &[]);
    trial.let_on(work);
    let call = loop {
        if let Some((call, result)) = look_made(&trial.work(work)) {
            assert!(result.is_none());
            break call;
        }
        trial.step().await.expect("the work asks for the queue");
    };
    tokio::time::timeout(std::time::Duration::from_secs(10), gate.started.notified())
        .await
        .expect("the host begins reading");
    trial.act(work, service::Act::Cancel { why: None }).unwrap();
    while trial.work(work).result_text(call).unwrap().is_none() {
        trial
            .step()
            .await
            .expect("the service answers the withdrawal while the host is blocked");
    }
    let withdrawn = Scripted::halts().withdrawn;
    assert_eq!(
        trial.work(work).result_text(call).unwrap().as_deref(),
        Some(withdrawn.as_str())
    );

    gate.finish.notify_one();
    loop {
        let message = trial
            .next_message()
            .await
            .expect("the late host result reaches the service");
        let late = matches!(&message, Message::HostRead { work: asking, call: answered, .. } if *asking == work && *answered == call);
        trial.taken(message);
        if late {
            break;
        }
    }
    assert!(
        views.calls.lock().unwrap().is_empty(),
        "the withdrawn view was rendered"
    );
    let stored = Store::open(&trial.path).unwrap().load(work).unwrap();
    assert_eq!(stored.result_text(call).unwrap().as_deref(), Some(withdrawn.as_str()));
    assert_eq!(stored.records.done.iter().filter(|done| done.halt == call).count(), 1);
}

#[tokio::test(start_paused = true)]
async fn a_panicking_host_read_leaves_the_other_look_results_available() {
    let request = r#"[{"pulls":0},{"queue":0}]"#;
    let views = Arc::new(Asked::default());
    let host = Arc::new(HostAsked {
        panic_in_branches: true,
        ..HostAsked::new(Ok(Some(Vec::new())), Ok(None))
    });
    let forks = Forks {
        views: Some(views.clone()),
        host: Some(host),
        ..Forks::default()
    };
    let mut trial = Trial::opened_by(script_asking(request), (None, None), Scripted::halts(), forks);
    let (_, work) = trial.add("Greet the user", &[]);
    trial.let_on(work);
    trial.until_the_owners_call(work).await;
    trial.let_go_on(work);
    tokio::time::timeout(std::time::Duration::from_secs(10), async {
        while !matches!(look_made(&trial.work(work)), Some((_, Some(_)))) {
            trial.step().await.expect("the host read is delivered");
        }
    })
    .await
    .expect("a failed branch read must still deliver the look result");
    let calls = views.calls.lock().expect("the calls");
    let read = calls[0].4.as_ref().expect("host was read");
    assert_eq!(read.pulls, Ok(Some(Vec::new())));
    assert!(read.branches.is_err(), "{read:?}");
    assert!(matches!(read.queue, Some(Ok(_))), "{read:?}");
}

// Reads: a call of `look` whose views read the host of the asking work's project is answered once the host was read,
// once for the call however many of its views read it: its open pull requests and its branches each asked once, of
// that project, and what the host said given to the views whole. Fails where the host is read once for each view, or
// of another project, or where the views are worked out before the host was read.
#[tokio::test(start_paused = true)]
async fn a_call_of_look_whose_views_read_the_host_reads_it_once_for_the_asking_project_and_gives_it_to_the_views() {
    let request = r#"[{"pulls": 0}, {"item": 2, "part": "pull"}]"#;
    let pulls: PullsSaid = Ok(Some(vec![OpenPull {
        own_main: false,
        branch_work: None,
        number: 12,
        title: "Greet the user".to_string(),
        url: "https://host.example/pull/12".to_string(),
        branch: "greet".to_string(),
        draft: false,
        updated: 0,
    }]));
    let branches: BranchesSaid = Ok(Some(vec![HostBranch {
        name: "greet".to_string(),
        commit: "a".repeat(40),
        work: None,
    }]));
    let views = Arc::new(Asked::default());
    let host = Arc::new(HostAsked::new(pulls.clone(), branches.clone()));
    let forks = Forks {
        views: Some(views.clone()),
        host: Some(host.clone()),
        ..Forks::default()
    };
    let mut trial = Trial::opened_by(script_asking(request), (None, None), Scripted::halts(), forks);
    let (_, work) = trial.add("Greet the user", &[]);
    trial.let_on(work);
    trial.drive(work).await;
    let project = (trial.service.driver().work(work))
        .and_then(|kept| kept.item.project.clone())
        .expect("the item has a project");
    let mut asked = host.asked();
    asked.sort();
    assert_eq!(
        asked,
        [("branches", project.clone()), ("pulls", project.clone())],
        "the host is read once for the call"
    );
    let (_, result) = look_call(&trial.work(work));
    assert!(
        result.is_some_and(|result| result.starts_with("Views of ")),
        "the call has its result"
    );
    let calls = views.calls.lock().expect("the calls").clone();
    assert_eq!(calls.len(), 1, "the views are worked out once, after the host was read");
    let read = HostRead {
        queue: None,
        project,
        pulls,
        branches,
    };
    assert_eq!(calls[0].4, Some(read));
}

#[tokio::test(start_paused = true)]
async fn an_item_pull_view_reads_only_the_works_branch() {
    let request = ITEM_PULL;
    let views = Arc::new(Asked::default());
    let host = Arc::new(HostAsked::new(Ok(Some(Vec::new())), Ok(None)));
    let forks = Forks {
        views: Some(views.clone()),
        host: Some(host.clone()),
        ..Forks::default()
    };
    let mut trial = Trial::opened_by(script_asking(request), (None, None), Scripted::halts(), forks);
    let (_, work) = trial.add("Greet the user", &[]);
    trial.let_on(work);
    trial.until_the_owners_call(work).await;
    trial.let_go_on(work);
    trial
        .until(work, |_| !views.calls.lock().expect("the calls").is_empty())
        .await;
    let project = trial
        .service
        .driver()
        .work(work)
        .unwrap()
        .item
        .project
        .as_deref()
        .unwrap();
    assert_eq!(host.asked(), [("work_pulls", format!("{project}/{}", WorkNumber(2)))]);
    let calls = views.calls.lock().expect("the calls");
    let read = calls[0].4.as_ref().expect("the view receives the branch read");
    assert_eq!(read.pulls, Ok(Some(Vec::new())));
    assert_eq!(read.branches, Ok(None));
}

/// What a trial whose store keeps no result of `look`, as its file says, shows of a call of `look` made by this request
/// as the engine stops once the call has its result and starts again: the call and its result before the stop, whether
/// the store kept that result, the work's result for the call once the work has ended, whether the call was made again,
/// and what the views and the host were asked.
struct Stopped {
    call: HaltId,
    first: String,
    kept: Option<String>,
    last: Option<String>,
    made_again: bool,
    views: Vec<Call>,
    host: Vec<(&'static str, String)>,
}

/// The work asks `look` by this request; the engine stops once the call has its result, and starts again; the work goes
/// on to its end.
async fn stopped_after_the_answer(request: &str) -> Stopped {
    let views = Arc::new(Asked::default());
    let host = Arc::new(HostAsked::new(Ok(Some(Vec::new())), Ok(Some(Vec::new()))));
    let forks = Forks {
        views: Some(views.clone()),
        host: Some(host.clone()),
        not_kept: BTreeSet::from([service::LOOK.to_string()]),
        ..Forks::default()
    };
    let mut trial = Trial::opened_by(script_asking(request), (None, None), Scripted::halts(), forks);
    let (_, work) = trial.add("Greet the user", &[]);
    trial.let_on(work);
    let (call, first) = loop {
        if let Some((call, Some(result))) = look_made(&trial.work(work)) {
            break (call, result);
        }
        if trial.owners_call(work).is_some() {
            trial.let_go_on(work);
            continue;
        }
        trial
            .step()
            .await
            .expect("something comes before the call has its result");
    };
    let kept = (Store::open(&trial.path).expect("the store opens"))
        .load(work)
        .expect("the work loads")
        .results
        .get(&call)
        .map(|r| r.read().expect("the text is held").to_string());
    trial.restart_and_lift();
    trial.drive(work).await;
    let ended = trial.work(work);
    Stopped {
        call,
        first,
        kept,
        last: ended
            .results
            .get(&call)
            .map(|r| r.read().expect("the text is held").to_string()),
        made_again: ended.made_again.iter().any(|made| made.halt == call),
        views: views.calls.lock().expect("the calls").clone(),
        host: host.asked(),
    }
}

// Keeps: a call of `look` whose views read the host brought in what the records do not hold, and its result is kept
// though the tool's file says its results are not; after a stop the round is given the same result, with no new read of
// the host and no new working out of the views. Fails where a call that read the host is read again after a stop.
#[tokio::test(start_paused = true)]
async fn a_call_of_look_that_read_the_host_is_kept_and_given_again_after_a_stop() {
    let read = stopped_after_the_answer(r#"[{"pulls": 0}]"#).await;
    assert_eq!(read.kept.as_ref(), Some(&read.first), "the store keeps the result");
    assert_eq!(read.last.as_ref(), Some(&read.first), "the same result after the stop");
    assert!(!read.made_again, "the call {:?} is not made again", read.call);
    assert_eq!(read.views.len(), 1, "the views are worked out once");
    assert_eq!(read.host.len(), 2, "the host is read once: {:?}", read.host);
}

// A call of `look` whose views read only the records is not kept, as the tool's file says: after a stop it is made
// again, the views worked out anew, and its text is held only until the run given it finished. Fails where a call
// worked out from the records is kept.
#[tokio::test(start_paused = true)]
async fn a_call_of_look_worked_out_from_the_records_is_made_again_after_a_stop() {
    let worked_out = stopped_after_the_answer(r#"[{"items": 0}]"#).await;
    assert_eq!(
        worked_out.kept, None,
        "the store keeps no result worked out from the records"
    );
    assert!(
        worked_out.made_again,
        "the call {:?} is made again after the stop",
        worked_out.call
    );
    assert_eq!(worked_out.views.len(), 2, "the views are worked out again");
    // The text the store does not keep is held for the round given it alone: once the run given it finished, the work
    // holds it no more.
    assert!(
        worked_out.last.is_none(),
        "the result is held after the run given it finished"
    );
    assert!(worked_out.host.is_empty(), "no host is read: {:?}", worked_out.host);
}
