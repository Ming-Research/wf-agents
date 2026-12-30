//! What reaches the carriers of each project, and what a work whose item has no project the settings name, or a project
//! held for its declaration, is answered: its round fails or ends with nothing, its call is answered in the words
//! beside the flows or with why the project is held, and, where its item has no project at all, it is let go of.

use std::sync::{Arc, Mutex};

use decide::{End, HaltId, RunId};
use engine::Event;
use flow::Compiled;
use service::{
    CallReply, Message, OfWork, PullMerged, Release, ReleaseReply, Round, RoundReply, Rounds, ToolCall, Tools,
};
use store::{First, Item, ItemNumber, WorkNumber};
use tokio::sync::mpsc;
use work::{Given, Spent, Work};

use super::*;

const WORK: WorkNumber = WorkNumber(4);

/// What reaches the carriers of the project `one`: each thing given them, by what it is and the work's item.
#[derive(Default)]
struct Reached(Mutex<Vec<String>>);

impl Reached {
    fn note(&self, what: &str, item: &Item) {
        self.0.lock().unwrap().push(format!("{what} #{}", item.number.0));
    }
}

impl Rounds for Reached {
    fn give(&self, round: Round, _: RoundReply) {
        self.note("give", &round.item);
    }

    fn stop(&self, round: Round, _: RoundReply) {
        self.note("stop", &round.item);
    }

    fn release(&self, release: Release, _: ReleaseReply) {
        self.note("release", &release.item);
    }

    fn seen(&self, asked: OfWork) -> Pin<Box<dyn Future<Output = Result<Seen, String>> + Send + '_>> {
        self.note("seen", &asked.item);
        Box::pin(async { Ok(Seen::default()) })
    }

    fn changes(&self, asked: OfWork) -> Pin<Box<dyn Future<Output = Result<Option<Changes>, String>> + Send + '_>> {
        self.note("changes", &asked.item);
        Box::pin(async { Ok(None) })
    }

    fn diff(
        &self,
        asked: OfWork,
        _: String,
    ) -> Pin<Box<dyn Future<Output = Result<Option<Diff>, String>> + Send + '_>> {
        self.note("diff", &asked.item);
        Box::pin(async { Ok(None) })
    }
}

impl Tools for Reached {
    fn call(&self, call: ToolCall, _: CallReply) {
        self.note("call", &call.item);
    }

    fn withdraw(&self, call: ToolCall, _: CallReply) {
        self.note("withdraw", &call.item);
    }
}

/// The words beside the flows of a call answered for a work whose item has no project these name.
fn said() -> NoProject {
    NoProject {
        unnamed: "Nothing was run: {project} is not named.".to_string(),
        none: "Nothing was run: no project.".to_string(),
    }
}

/// Why the project `held` is held.
const HELD: &str =
    "refs/heads/main:wf-agents.toml, the project's declaration on main where works branch from, cannot be read";

/// Words, unlike the files' own, for the result of a call withdrawn.
const WITHDRAWN: &str = "Dropped, no answer came.";

/// The carriers of the one project `one`, and what reaches them, and the project `held`, which is held.
fn by_project<T: ?Sized>(reached: Arc<T>) -> ByProject<T> {
    ByProject {
        queue_projects: None,
        of: service::Swap::new(
            [
                ("one".to_string(), Ok(reached)),
                ("held".to_string(), Err(HELD.to_string())),
            ]
            .into(),
        ),
        said: said(),
        withdrawn: WITHDRAWN.to_string(),
    }
}

/// The flow of the end-to-end tests, which has every act.
fn flow() -> Arc<Compiled> {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/real/flow");
    let source = flow::read(&dir).unwrap();
    let names = |names: &[&str]| names.iter().map(|n| n.to_string()).collect();
    let has = flow::Has {
        sources: names(&["tree", "main", "running"]),
        acts: names(&["start", "check", "merge"]),
        ..Default::default()
    };
    Arc::new(flow::compile(&source, &has).unwrap())
}

/// The item of this number, of this project or of none.
fn item(number: u64, project: Option<&str>) -> Item {
    let first = First {
        title: "Greet the user".to_string(),
        level: None,
        project: project.map(str::to_string),
        depends_on: Vec::new(),
        tags: Vec::new(),
        continues: None,
    };
    Item::new(ItemNumber(number), work::Time(0), first, Vec::new())
}

fn round(item: Item) -> Round {
    let flow = flow();
    Round {
        work: WORK,
        cell: flow.cells[0].clone(),
        flow,
        run: RunId(1),
        number: 1,
        given: Given::Task,
        item,
        kept: Arc::new(Work::default()),
        lines: Default::default(),
        known_tests: Default::default(),
        ahead: Default::default(),
        account: None,
        named_items: Default::default(),
    }
}

fn call(item: Item) -> ToolCall {
    ToolCall {
        work: WORK,
        flow: flow(),
        run: RunId(1),
        call: HaltId(2),
        name: "run_tests".to_string(),
        input: String::new(),
        item,
        kept: Arc::new(Work::default()),
        measurement: None,
        test_time: None,
        fast_medians: Arc::default(),
        fast_usual: Arc::default(),
        queue_lines: Arc::default(),
        red_on_main: Vec::new(),
        red_checks_on_main: Vec::new(),
        built_on: None,
        machine_faults: Vec::new(),
        turns_without_end: Vec::new(),
        ended_turns: Vec::new(),
    }
}

fn release(item: Item) -> Release {
    Release {
        completion_proof: None,
        work: WORK,
        end: End::Cancelled,
        flow: flow(),
        item,
        kept: Arc::new(Work::default()),
    }
}

/// What was said down the channel, each event once.
fn said_down(mut from: mpsc::UnboundedReceiver<Message>) -> Vec<Event> {
    let mut events = Vec::new();
    while let Ok(message) = from.try_recv() {
        if let Message::Happened { work, event } = message {
            assert_eq!(work, WORK);
            events.push(event);
        }
    }
    events
}

// What the loop gives the works of a project's items reaches that project's carriers, and nothing of a work whose item
// has another project or none reaches them.
#[test]
fn what_the_loop_gives_reaches_the_carriers_of_the_works_project() {
    let reached = Arc::new(Reached::default());
    let rounds = by_project::<dyn Rounds>(reached.clone());
    let tools = by_project::<dyn Tools>(reached.clone());
    let (to, from) = mpsc::unbounded_channel();
    for project in [Some("one"), Some("two"), None] {
        let number = if project == Some("one") { 1 } else { 2 };
        rounds.give(
            round(item(number, project)),
            RoundReply::new(WORK, RunId(1), to.clone()),
        );
        rounds.stop(
            round(item(number, project)),
            RoundReply::new(WORK, RunId(1), to.clone()),
        );
        rounds.release(release(item(number, project)), ReleaseReply::new(WORK, to.clone()));
        tools.call(call(item(number, project)), CallReply::new(WORK, HaltId(2), to.clone()));
        tools.withdraw(call(item(number, project)), CallReply::new(WORK, HaltId(2), to.clone()));
    }
    assert_eq!(
        *reached.0.lock().unwrap(),
        ["give #1", "stop #1", "release #1", "call #1", "withdraw #1"]
    );
    drop(to);
    assert_eq!(said_down(from).len(), 10, "each of the others answered once");
}

// A round of a work whose item has a project the settings do not name, or none, fails, saying why; stopped, it ends with
// nothing handed in.
#[test]
fn a_round_of_an_item_of_no_project_named_fails_saying_why_and_stopped_ends_with_nothing() {
    let rounds = by_project::<dyn Rounds>(Arc::new(Reached::default()));
    for (project, why) in [
        (
            Some("two"),
            "the item #2 belongs to the project two, which the installation's settings do not name",
        ),
        (None, "the item #2 belongs to no project"),
    ] {
        let (to, from) = mpsc::unbounded_channel();
        rounds.give(round(item(2, project)), RoundReply::new(WORK, RunId(1), to.clone()));
        rounds.stop(round(item(2, project)), RoundReply::new(WORK, RunId(1), to));
        let events = said_down(from);
        assert_eq!(events.len(), 2, "{events:?}");
        let Event::Failed { why: said, spent, .. } = &events[0] else {
            panic!("the round failed: {events:?}");
        };
        assert!(said.starts_with(why), "{said}");
        assert_eq!(*spent, Spent::NOTHING);
        let Event::Returned { came, spent, .. } = &events[1] else {
            panic!("the stopped round ended: {events:?}");
        };
        assert_eq!((came, spent), (&engine::Came::hands_in(Vec::new()), &Spent::NOTHING));
    }
}

// A work whose item belongs to no project is let go of as it ends, since it made nothing in any repository; one of a
// project the settings do not name is not, saying why, since that project's repository may hold what it made.
#[test]
fn a_work_of_no_project_is_let_go_of_and_one_of_a_project_not_named_says_why_it_is_not() {
    let rounds = by_project::<dyn Rounds>(Arc::new(Reached::default()));
    let (to, from) = mpsc::unbounded_channel();
    rounds.release(release(item(2, None)), ReleaseReply::new(WORK, to.clone()));
    rounds.release(release(item(3, Some("two"))), ReleaseReply::new(WORK, to));
    let events = said_down(from);
    assert_eq!(events.len(), 2, "{events:?}");
    assert_eq!(events[0], Event::Released);
    let Event::NotReleased { why } = &events[1] else {
        panic!("it is not let go of: {events:?}");
    };
    assert!(why.contains("the project two"), "{why}");
}

// A call of a work whose item has no project the settings name is answered in the words beside the flows, the
// project's name filled in; withdrawn, it has the result of a call withdrawn.
#[test]
fn a_call_of_an_item_of_no_project_named_is_answered_in_the_words_beside_the_flows() {
    let tools = by_project::<dyn Tools>(Arc::new(Reached::default()));
    let (to, from) = mpsc::unbounded_channel();
    tools.call(call(item(2, Some("two"))), CallReply::new(WORK, HaltId(2), to.clone()));
    tools.call(call(item(3, None)), CallReply::new(WORK, HaltId(2), to.clone()));
    tools.withdraw(call(item(3, None)), CallReply::new(WORK, HaltId(2), to));
    let results: Vec<String> = (said_down(from).into_iter())
        .map(|event| match event {
            Event::Done { result, .. } => result,
            other => panic!("the call has a result: {other:?}"),
        })
        .collect();
    assert_eq!(
        results,
        [
            "Nothing was run: two is not named.",
            "Nothing was run: no project.",
            WITHDRAWN
        ]
    );
}

// The words beside the flows say both cases, and the project's name is the one place they fill.
#[test]
fn the_words_beside_the_flows_say_a_call_of_no_project_named() {
    let beside = repo_flows::beside();
    let said = &beside.installation.no_project;
    assert!(said.unnamed.contains("{project}"), "{}", said.unnamed);
    assert!(!said.none.contains('{'), "{}", said.none);
}

/// The work of this item as the driver gives it to be looked at.
fn of_work(item: Item) -> OfWork {
    OfWork {
        work: WORK,
        item,
        merged: None,
        outside: None,
    }
}

// What a work changed is asked of the carrier of its item's project; where the item has a project the settings do not
// name, or none, there is nothing to say of it, and no carrier is asked. Well under a millisecond alone; no other test
// holds this to the carriers of more than one project.
#[tokio::test]
async fn what_a_work_changed_is_asked_of_its_projects_carrier_and_is_nothing_where_it_has_none() {
    let reached = Arc::new(Reached::default());
    let rounds = by_project::<dyn Rounds>(reached.clone());
    for project in [Some("one"), Some("two"), None] {
        let number = if project == Some("one") { 1 } else { 2 };
        let of = || of_work(item(number, project));
        assert!(rounds.seen(of()).await.is_ok());
        assert!(matches!(rounds.changes(of()).await, Ok(None)));
        assert!(matches!(rounds.diff(of(), "farewell.txt".to_string()).await, Ok(None)));
    }
    assert_eq!(*reached.0.lock().unwrap(), ["seen #1", "changes #1", "diff #1"]);
}

// A project held for its declaration carries nothing out: a round of its works fails with why, and stopped ends with
// nothing; a work of it is not let go of, saying why; a call of it is answered with why, and withdrawn has the result of
// a call withdrawn; and what the loop gives the project that is not held reaches it all the same.
#[test]
fn a_held_project_carries_nothing_out_and_says_why_its_works_stop() {
    let reached = Arc::new(Reached::default());
    let rounds = by_project::<dyn Rounds>(reached.clone());
    let tools = by_project::<dyn Tools>(reached.clone());
    let (to, from) = mpsc::unbounded_channel();
    rounds.give(
        round(item(5, Some("held"))),
        RoundReply::new(WORK, RunId(1), to.clone()),
    );
    rounds.stop(
        round(item(5, Some("held"))),
        RoundReply::new(WORK, RunId(1), to.clone()),
    );
    rounds.release(release(item(5, Some("held"))), ReleaseReply::new(WORK, to.clone()));
    tools.call(call(item(5, Some("held"))), CallReply::new(WORK, HaltId(2), to.clone()));
    tools.withdraw(call(item(5, Some("held"))), CallReply::new(WORK, HaltId(2), to.clone()));
    rounds.give(round(item(1, Some("one"))), RoundReply::new(WORK, RunId(1), to.clone()));
    drop(to);
    assert_eq!(
        *reached.0.lock().unwrap(),
        ["give #1"],
        "nothing reaches a project that is held"
    );
    let events = said_down(from);
    assert_eq!(events.len(), 5, "{events:?}");
    let Event::Failed { why, spent, .. } = &events[0] else {
        panic!("the round failed: {events:?}");
    };
    assert_eq!(
        *why,
        format!("the item #5 belongs to the project held, which is held: {HELD}")
    );
    assert_eq!(*spent, Spent::NOTHING);
    assert!(matches!(&events[1], Event::Returned { .. }), "{events:?}");
    let Event::NotReleased { why } = &events[2] else {
        panic!("it is not let go of: {events:?}");
    };
    assert!(why.contains(HELD), "{why}");
    let Event::Done { result, .. } = &events[3] else {
        panic!("the call has a result: {events:?}");
    };
    assert_eq!(
        *result,
        format!("the item #5 belongs to the project held, which is held: {HELD}")
    );
    assert!(
        matches!(&events[4], Event::Done { result, .. } if result == WITHDRAWN),
        "{events:?}"
    );
}

// What the page asks of a held project's work is answered with why, not with nothing: its worktree and its changes may
// be there. A work of no project, or of one the settings do not name, has none, and is answered with nothing.
#[tokio::test]
async fn the_page_is_told_why_a_held_projects_work_cannot_be_read_and_nothing_where_there_is_none() {
    let rounds = by_project::<dyn Rounds>(Arc::new(Reached::default()));
    let of = |project: Option<&str>| OfWork {
        work: WORK,
        item: item(5, project),
        merged: None,
        outside: None,
    };
    let said = |why: Result<(), String>| why.expect_err("it is said why");
    let held = of(Some("held"));
    assert!(said(rounds.seen(held.clone()).await.map(|_| ())).contains(HELD));
    assert!(said(rounds.changes(held.clone()).await.map(|_| ())).contains(HELD));
    assert!(said(rounds.diff(held, "a.txt".to_string()).await.map(|_| ())).contains(HELD));
    for project in [None, Some("two")] {
        assert!(rounds.seen(of(project)).await.is_ok(), "{project:?}");
        assert_eq!(rounds.changes(of(project)).await, Ok(None), "{project:?}");
        assert_eq!(
            rounds.diff(of(project), "a.txt".to_string()).await,
            Ok(None),
            "{project:?}"
        );
    }
}

/// Carriers whose host says one pull request is open, by the project it is asked of.
struct Hosted;

impl Rounds for Hosted {
    fn give(&self, _: Round, _: RoundReply) {}

    fn stop(&self, _: Round, _: RoundReply) {}

    fn queue_repository<'a>(
        &'a self,
        remaining: &'a mut usize,
    ) -> Pin<Box<dyn Future<Output = service::QueueCounts> + Send + 'a>> {
        Box::pin(async move {
            *remaining -= 1;
            service::QueueCounts {
                observed: true,
                self_hosted: 1,
                ..service::QueueCounts::default()
            }
        })
    }

    fn open_pulls(
        &self,
        project: &str,
    ) -> Pin<Box<dyn Future<Output = Result<Option<Vec<OpenPull>>, String>> + Send + '_>> {
        let title = project.to_string();
        Box::pin(async move {
            Ok(Some(vec![OpenPull {
                own_main: false,
                branch_work: None,
                number: 7,
                title,
                url: "https://host.example/pull/7".to_string(),
                branch: "greet".to_string(),
                draft: false,
                updated: 0,
            }]))
        })
    }

    fn pull_merged(&self, project: &str, number: u64) -> Pin<Box<dyn Future<Output = PullMergedSaid> + Send + '_>> {
        let said = if number == 7 {
            PullMerged::Merged
        } else {
            PullMerged::NotMerged(format!("{project} has no pull request {number}"))
        };
        Box::pin(async move { Ok(said) })
    }
}

// Whether a pull request is merged is asked of the named project's host alone; a project the settings do not name, or
// one held for its declaration, is said not to be asked, with why and with no wait that would mend it.
#[tokio::test]
async fn a_pull_request_is_asked_of_the_named_projects_host_and_a_project_not_named_or_held_says_so() {
    let rounds = by_project::<dyn Rounds>(Arc::new(Hosted));
    let unasked = |why: String| Err(PullUnasked { why, hindrance: None });
    // Each is asked and all are compared at once, so that a wrong answer to any shows beside the others.
    let said = vec![
        rounds.pull_merged("one", 7).await,
        rounds.pull_merged("one", 8).await,
        rounds.pull_merged("two", 7).await,
        rounds.pull_merged("held", 7).await,
    ];
    assert_eq!(
        said,
        [
            Ok(PullMerged::Merged),
            Ok(PullMerged::NotMerged("one has no pull request 8".to_string())),
            unasked("the installation's settings do not name the project two".to_string()),
            unasked(format!("the project held is held: {HELD}")),
        ]
    );
}

#[tokio::test]
async fn a_queue_read_deduplicates_configured_repositories_and_names_held_members() {
    let host: Arc<dyn Rounds> = Arc::new(Hosted);
    let mut rounds = by_project(Arc::clone(&host));
    rounds.queue_projects = Some(service::Swap::new(
        [
            ("one", "Owner/One", Some(Arc::clone(&host))),
            ("same", "owner/one", Some(Arc::clone(&host))),
            ("different", "different/one", Some(Arc::clone(&host))),
            ("other", "owner/two", Some(host)),
            ("held", "OWNER/held", None),
        ]
        .map(|(project, repo, host)| (project.to_string(), (repo.to_string(), host)))
        .into(),
    ));
    let reading = rounds.queue("one").await.unwrap();
    assert_eq!(reading.repositories.len(), 3);
    assert_eq!(reading.repositories[0].0, "OWNER/held");
    assert!(reading.repositories[0].1.gap.is_some());
    assert_eq!(reading.repositories[1].0, "Owner/One");
    assert_eq!(reading.repositories[2].0, "owner/two");
    assert!(
        reading.repositories[1..]
            .iter()
            .all(|(_, counts)| counts.self_hosted == 1 && counts.gap.is_none())
    );
    assert!(rounds.queue("local").await.is_err());
}

// The pull requests open on a project's host are asked of that project's carriers alone; a project the settings do not
// name, or one held for its declaration, is said not to be asked, with why, which says nothing of there being none.
#[tokio::test]
async fn the_open_pull_requests_are_asked_of_the_named_projects_host_and_one_not_named_says_so() {
    let rounds = by_project::<dyn Rounds>(Arc::new(Hosted));
    let open = rounds
        .open_pulls("one")
        .await
        .expect("the host says")
        .expect("it has pull requests");
    assert_eq!((open[0].number, open[0].title.as_str()), (7, "one"));
    assert_eq!(
        rounds.open_pulls("two").await,
        Err("the installation's settings do not name the project two".to_string())
    );
    assert_eq!(
        rounds.open_pulls("held").await,
        Err(format!("the project held is held: {HELD}"))
    );
}

// A project whose host is its own repository has no schedule whose runs the engine could read: a declaration that names
// nightly workflows is refused for it, saying where, and the same declaration is no fault where GitHub is the host. The
// repository's own declaration, less the nightly workflows it names, with a command that checks it, is the declaration.
#[test]
fn a_project_hosted_by_its_own_repository_that_names_nightly_workflows_is_refused_and_one_on_github_is_not() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let beside = repo_flows::beside();
    let text = std::fs::read_to_string(root.join(flow::agents::DECLARATION)).expect("the declaration is read");
    let mut declaration = Declaration::read(&text, flow::agents::DECLARATION, &beside).expect("it is a declaration");
    declaration.local = Some(flow::agents::Local {
        check: "true".to_string(),
    });
    // The repository's own names nightly workflows, which the test names for itself below.
    declaration.ci.as_mut().expect("it declares CI").nightly = None;
    let own = Project {
        repo: PathBuf::from("."),
        main: "main".to_string(),
        slots: Some(1),
        allowed_config: Vec::new(),
        github: None,
        commits: flow::agents::Commits::default(),
        identity: Default::default(),
        allowed: Default::default(),
    };
    assert_eq!(needs_of_its_host(&own, &declaration), Vec::<String>::new());
    declaration.ci.as_mut().expect("it declares CI").nightly = Some(flow::agents::CiNightly {
        workflows: vec!["nightly.yml".to_string()],
        results: "test-results".to_string(),
        step_seconds: Vec::new(),
        tests: Vec::new(),
        start_every: std::collections::BTreeMap::new(),
    });
    assert_eq!(
        needs_of_its_host(&own, &declaration),
        ["wf-agents.toml [ci.nightly] names workflows GitHub runs, and the project's host is its own repository"]
    );
    let hosted = Project {
        github: Some(crate::settings::GitHub {
            repository: "owner/name".to_string(),
            remote: "origin".to_string(),
            start_minutes: 10,
            gh: "gh".to_string(),
            runners: Vec::new(),
        }),
        ..own
    };
    assert_eq!(needs_of_its_host(&hosted, &declaration), Vec::<String>::new());
}

// The declaration and the commit of main it was read at come of one start of git, once for each project as the engine
// starts; a main that holds no file there, or a directory, is why it cannot be read, in the words that hold the project.
// Fails where reading the commit takes a start of git of its own. Milliseconds.
#[tokio::test]
async fn the_declaration_and_the_commit_it_was_read_at_are_read_by_one_start_of_git() {
    use crate::git::tests::starts::{counted, made};
    use crate::git::tests::{Repo, commit, run};
    let repo = Repo::new("true");
    let text = "tree = \"design/\"\n";
    let head = commit(&repo.project.repo, "wf-agents.toml", text);
    let (read, starts) = counted(&repo, async { declaration_text(&repo.project) }).await;
    let read = read.expect("the declaration is read");
    assert_eq!((read.text.as_str(), read.commit.as_str()), (text, head.as_str()));
    assert_eq!(read.at, "refs/heads/main:wf-agents.toml");
    made(&starts, &[("git read", 1)]);
    // A main with no such file, and one where the name is a directory.
    let without = Repo::new("true");
    let why = declaration_text(&without.project).expect_err("main holds no declaration");
    assert!(why.starts_with(HELD), "{why}");
    std::fs::create_dir(without.project.repo.join("wf-agents.toml")).expect("a directory");
    std::fs::write(without.project.repo.join("wf-agents.toml/a"), "x").expect("a file");
    run(&without.project.repo, &["add", "wf-agents.toml"]);
    run(&without.project.repo, &["commit", "-q", "-m", "A directory"]);
    let why = declaration_text(&without.project).expect_err("a directory is no declaration");
    assert!(why.starts_with(HELD) && why.contains("a tree, not a file"), "{why}");
}
