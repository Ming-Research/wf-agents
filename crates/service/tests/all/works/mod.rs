//! The loop with the test carriers, over a store in a temporary directory, on the trial flow and its script
//! (`tests/trial`). Each test takes the loop one thing at a time, as the loop takes them, with the runtime's time paused
//! so that each round ends when the script says; after every step it checks what the loop must always keep:
//!
//! - every todo handed out is answered once, or is still to be done;
//! - nothing is handed out that the store does not hold as to be done.
//!
//! The tests are kept in modules by subject, so that a new test goes into the module of what it tests.

mod accounts;
mod acting;
mod acts;
mod asking_forks;
mod cancelling;
mod checkpointing;
mod continuing;
mod contract;
mod declarations;
mod dependencies;
mod failing;
mod figures;
mod forking;
mod going;
mod held_calls;
mod launches;
mod looking;
mod main_line;
mod main_unreadable;
mod measured_turns;
mod moving_on;
mod naming;
mod pausing;
mod pinging;
mod sampling;
mod shared_wait;
mod stopped;
mod stopping;
mod usage;

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::sync::{Arc, LazyLock, Mutex};
use std::time::Duration;

use decide::{Decision, HaltId, RunId, Waited, Who};
use driver::{FirstWrite, NewItem, Todo};
use engine::{Effect, Event};
use flow::Compiled;
use service::{
    AccountChange, Act, Acted, CallReply, Carriers, Clock, Inbox, Message, Ping, PingReply, PullMergedSaid, Refusal,
    Release, ReleaseReply, Round, RoundReply, Rounds, Script, Scripted, Service, TokioClock, ToolCall, Tools,
};
use store::{ItemNumber, Storage, Store, WorkNumber};
use tokio::sync::oneshot;
use work::{Ask, Halt, RanOn, Spent, Time, Took, Work};

/// An item of the trial flow with a request, depending on these items: its work begins nothing until its item is opened in
/// the running scope ([`Trial::let_on`]).
pub fn new_item(title: &str, depends_on: &[u64]) -> NewItem {
    NewItem {
        title: title.to_string(),
        level: Some("1".to_string()),
        default_level: "1".to_string(),
        project: "trial".to_string(),
        depends_on: depends_on.iter().copied().map(ItemNumber).collect(),
        tags: Vec::new(),
        continues: None,
        flow: "trial".to_string(),
        writes: vec![FirstWrite {
            block: "request".into(),
            content: format!("{title}, please."),
            value: None,
        }],
        follow: false,
        under: Vec::new(),
        root: false,
    }
}

/// Gives the loop what the owner does, and gives what the loop answered and what came of its taking it.
pub fn act_on(
    service: &mut Service,
    work: WorkNumber,
    act: Act,
) -> (Result<Acted, Refusal>, Result<(), service::Fault>) {
    let (reply, mut answer) = oneshot::channel();
    let taken = service.take(Message::Act {
        work,
        act,
        by: service::Actor::Owner,
        reply,
    });
    (answer.try_recv().expect("the loop answers at once"), taken)
}

/// Lets the work on through the loop, as the owner does: opens its item in the running scope where it is outside
/// it, then lifts the engine's pause of it where one holds it; a work neither holds back runs already. Gives what the
/// loop answered and what came of its taking it, of the last thing done.
pub fn let_on(service: &mut Service, work: WorkNumber) -> (Result<(), Refusal>, Result<(), service::Fault>) {
    let kept = service.driver().work(work).expect("the driver has the work");
    if decide::stop_value(&kept.flow.flow, &kept.work.records).is_some() {
        let item = kept.head.item;
        let (reply, mut answer) = oneshot::channel();
        let taken = service.take(Message::Scope {
            act: service::ScopeAct::Open(item),
            by: service::Actor::Owner,
            reply,
        });
        let answer = answer.try_recv().expect("the loop answers at once");
        if answer.is_err() || taken.is_err() {
            return (answer.map(|_| ()), taken);
        }
    }
    let kept = service.driver().work(work).expect("the driver has the work");
    if !decide::paused(&kept.work.records) {
        return (Ok(()), Ok(()));
    }
    let (answer, taken) = act_on(service, work, Act::Resume { why: None });
    (answer.map(|_| ()), taken)
}

/// Adds the item through the loop, which must take it. An item with no place, under an item or as a root, stands under
/// a home ([`add_home`]).
pub fn add_to(service: &mut Service, item: NewItem) -> (ItemNumber, WorkNumber) {
    let item = if item.root || !item.under.is_empty() {
        item
    } else {
        let home = add_home(service, "trial");
        NewItem {
            under: vec![home],
            ..item
        }
    };
    add_placed(service, item)
}

/// Adds the item, which has its place, through the loop, which must take it.
fn add_placed(service: &mut Service, item: NewItem) -> (ItemNumber, WorkNumber) {
    let (reply, mut answer) = oneshot::channel();
    service
        .take(Message::Add {
            item,
            by: service::Actor::Owner,
            reply,
        })
        .expect("the loop takes it");
    let (item, work, _) = answer
        .try_recv()
        .expect("the loop answers at once")
        .expect("the item is added");
    (item, work)
}

/// A home for an item a test adds with no place, under this root of its project, paused for good with a reason: an item
/// of its own on the deliver flow, since a project has one root and the items of a test depend on one another, which no
/// one home stands over.
pub fn home_under(project: &str, root: ItemNumber) -> NewItem {
    NewItem {
        project: project.to_string(),
        flow: "deliver".to_string(),
        under: vec![root],
        root: false,
        ..home()
    }
}

/// Adds a home for an item a test adds with no place, in this project, through the loop, and the root of the project
/// first where it has none: the number of the home.
pub fn add_home(service: &mut Service, project: &str) -> ItemNumber {
    let root = match service.driver().root_of(project) {
        Some(root) => root,
        None => {
            let root = NewItem {
                project: project.to_string(),
                ..home()
            };
            add_placed(service, root).0
        }
    };
    add_placed(service, home_under(project, root)).0
}

/// The root of the tree of the project `trial`, paused for good with a reason: the item the homes of the items a test adds
/// with no place stand under.
pub fn home() -> NewItem {
    NewItem {
        title: "Home".to_string(),
        level: Some("1".to_string()),
        default_level: "1".to_string(),
        project: "trial".to_string(),
        flow: "home".to_string(),
        root: true,
        ..NewItem::default()
    }
}

/// When the tests' clock starts: 2026-11-10, at midnight.
pub const START: Time = Time(1_794_268_800_000);

/// The slots of the loops of the tests that do not count them: more than any of them has works.
pub const SLOTS: usize = 1000;

/// The slots of the project of the tests' items, `trial`, in the loops of the tests that do not count them: [`SLOTS`].
pub fn slots() -> std::collections::BTreeMap<String, usize> {
    [("trial".to_string(), SLOTS)].into()
}

/// The projects of the tests' items: `trial`, which the scripted carriers give their slots.
pub fn projects() -> service::Projects {
    service::Projects::one("trial")
}

/// The directory of the trial flow, `flow`, and its script, `script.toml`.
pub fn trial_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/trial")
}

/// The trial flow, compiled once for the test program: every loop opened and everything handed out reads it.
static TRIAL_FLOW: LazyLock<Compiled> = LazyLock::new(|| {
    let source = flow::read(&trial_dir().join("flow")).expect("the trial flow is read");
    let has = flow::Has {
        sources: BTreeSet::from([
            driver::DEPENDENCIES.to_string(),
            driver::RUNNING.to_string(),
            flow::ANSWER.to_string(),
        ]),
        acts: BTreeSet::from(["merge".to_string()]),
        ..Default::default()
    };
    flow::compile(&source, &has).expect("the trial flow compiles")
});

/// The trial flow, compiled.
pub fn trial_flow() -> Compiled {
    TRIAL_FLOW.clone()
}

/// The two repository flows that have ordinary recipients for project notices.
fn notice_flows() -> [Compiled; 2] {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../flow");
    let names = |words: &str| words.split_whitespace().map(str::to_string).collect();
    let has = flow::Has {
        sources: names(
            "completion_hold reach_declaration answer asked dependencies handed_in main start running head test_times                         expected_files protected_reasons ahead precheck lot merge_mode batch_return merge_first fork_runs test_runs tree conversation",
        ),
        acts: names(
            "start check mergeable reach enter ahead precheck landable merge conclude prepare_completion check_completion complete_unchanged",
        ),
        tools: names("fork item_text query run_tests version conversation"),
        ..Default::default()
    };
    ["engineer", "study"].map(|name| {
        let source = flow::read(&root.join(name)).expect("the notice recipient flow is read");
        flow::compile(&source, &has).expect("the notice recipient flow compiles")
    })
}

/// The trial with the design tree as a block the build reads.
fn tree_flow(files: bool) -> Compiled {
    static WITH_FILES: LazyLock<Compiled> = LazyLock::new(|| compile_tree_flow(true));
    static WITHOUT_FILES: LazyLock<Compiled> = LazyLock::new(|| compile_tree_flow(false));
    if files { &*WITH_FILES } else { &*WITHOUT_FILES }.clone()
}

fn compile_tree_flow(files: bool) -> Compiled {
    let mut source = flow::read(&trial_dir().join("flow")).expect("the trial flow is read");
    let build = source.cells.get_mut("build").expect("the trial flow has a build");
    let kinds = "[kinds]\n";
    assert!(build.contains(kinds), "the build says how it is given its data");
    *build = format!(
        "reads = [\"tree\"]\n{}",
        build.replace(kinds, "[kinds]\ntree = \"last_and_latest\"\n")
    );
    let mut allowed = include_str!("../../../../../flow/agents/allowed.toml").to_string();
    if !files {
        assert!(allowed.contains("\"files\", "), "agents may read files");
        allowed = allowed.replace("\"files\", ", "");
    }
    source.files.extend(
        [
            (
                "blocks/tree.toml",
                include_str!("../../../../../flow/data/tree.toml").to_string(),
            ),
            ("../agents/allowed.toml", allowed),
            (
                "../agents/tree.toml",
                include_str!("../../../../../flow/agents/tree.toml").to_string(),
            ),
        ]
        .map(|(path, text)| (path.to_string(), text)),
    );
    let has = flow::Has {
        sources: BTreeSet::from([
            driver::DEPENDENCIES.to_string(),
            driver::RUNNING.to_string(),
            flow::ANSWER.to_string(),
            flow::TREE.to_string(),
        ]),
        acts: BTreeSet::from(["merge".to_string()]),
        ..Default::default()
    };
    flow::compile(&source, &has).expect("the flow with a tree compiles")
}

/// The trial flow whose build takes the owner's messages to its line, compiled once.
fn messages_flow() -> Compiled {
    static FLOW: LazyLock<Compiled> = LazyLock::new(|| {
        let mut source = flow::read(&trial_dir().join("flow")).expect("the trial flow is read");
        let build = source.cells.get_mut("build").expect("the trial flow has a build");
        let watched = r#"watches = ["plan", "opinions"]"#;
        assert!(build.contains(watched), "the build says what it watches");
        *build = build
            .replace(watched, r#"watches = ["plan", "opinions", "engineer_owner_messages"]"#)
            .replace("[kinds]\n", "[kinds]\nengineer_owner_messages = { new_entries = 3 }\n");
        source.files.insert(
            "../data/of_a_line/owner_messages.toml".to_string(),
            include_str!("../../../../../flow/data/of_a_line/owner_messages.toml").to_string(),
        );
        let has = flow::Has {
            sources: BTreeSet::from([
                driver::DEPENDENCIES.to_string(),
                driver::RUNNING.to_string(),
                flow::ANSWER.to_string(),
                flow::CONVERSATION.to_string(),
            ]),
            acts: BTreeSet::from(["merge".to_string()]),
            ..Default::default()
        };
        flow::compile(&source, &has).expect("the flow with owner messages compiles")
    });
    FLOW.clone()
}

/// The trial flow whose build reads the head of main, which a red of main is told by, compiled once.
fn main_flow() -> Compiled {
    static FLOW: LazyLock<Compiled> = LazyLock::new(|| {
        let mut source = flow::read(&trial_dir().join("flow")).expect("the trial flow is read");
        let build = source.cells.get_mut("build").expect("the trial flow has a build");
        let kinds = "[kinds]\n";
        assert!(build.contains(kinds), "the build says how it is given its data");
        *build = format!(
            "reads = [\"main\"]\n{}",
            build.replace(kinds, "[kinds]\nmain = \"last_and_latest\"\n")
        );
        source.files.insert(
            "blocks/main.toml".to_string(),
            include_str!("../../../../../flow/data/main.toml").to_string(),
        );
        let has = flow::Has {
            sources: BTreeSet::from([
                driver::DEPENDENCIES.to_string(),
                driver::RUNNING.to_string(),
                driver::MAIN.to_string(),
                flow::ANSWER.to_string(),
            ]),
            acts: BTreeSet::from(["merge".to_string()]),
            ..Default::default()
        };
        flow::compile(&source, &has).expect("the flow that reads main compiles")
    });
    FLOW.clone()
}

/// The name of the flow of a project's root in the tests ([`keeper_flow`]).
pub const KEEPER: &str = "keeper";

/// The flow of a project's root in the tests: the trial flow, named [`KEEPER`], whose items stand at a root
/// (`root = true`), so that its work is a project's architect, and its build may ask for the tool `act`. It reads no
/// dependencies and no running scope, so that it runs at once and opening its root opens none of the trial's items.
pub fn keeper_flow() -> Compiled {
    let mut source = flow::read(&trial_dir().join("flow")).expect("the trial flow is read");
    let named = "name = \"trial\"";
    assert!(source.flow.contains(named), "the trial flow names itself so");
    source.flow = source
        .flow
        .replacen(named, &format!("name = \"{KEEPER}\"\nroot = true"), 1);
    let plan = source.cells.get_mut("plan").expect("the trial flow has a plan");
    *plan = plan.replace("requires = { test = \"ready\" }\n", "");
    source.files.remove("tests/ready.toml");
    source.files.remove("blocks/dependencies.toml");
    source.files.remove("blocks/running.toml");
    let has = flow::Has {
        sources: BTreeSet::from([
            driver::DEPENDENCIES.to_string(),
            driver::RUNNING.to_string(),
            flow::ANSWER.to_string(),
        ]),
        acts: BTreeSet::from(["merge".to_string()]),
        ..Default::default()
    };
    flow::compile(&source, &has).expect("the keeper's flow compiles")
}

/// The text of the trial flow's script, read once for the test program.
pub fn trial_script_text() -> &'static str {
    static TEXT: LazyLock<String> =
        LazyLock::new(|| std::fs::read_to_string(trial_dir().join("script.toml")).expect("the script is read"));
    &TEXT
}

/// The trial flow's script.
pub fn trial_script() -> Script {
    Script::read(trial_script_text()).expect("the script reads")
}

/// A thing to be done that a carrier answers: a round, which its end or its stop answers, or a tool's call, which
/// its result or its withdrawing answers.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Unit {
    Round(WorkNumber, RunId, usize),
    Call(WorkNumber, HaltId),
    /// What the work held, let go once it ended.
    Release(WorkNumber),
}

/// The loop over a store in a directory of its own, with carriers that record what they are handed.
pub struct Trial {
    /// Kept so that the store's directory lives as long as the trial.
    _dir: tempfile::TempDir,
    path: PathBuf,
    script: Script,
    clock: Arc<TokioClock>,
    service: Service,
    inbox: Inbox,
    /// What the carriers were handed since the process last started.
    handed: Arc<Mutex<BTreeSet<Unit>>>,
    /// How often the loop took an answer to each unit, over every start of the process.
    answered: BTreeMap<Unit, usize>,
    /// How many things the loop took, over every start.
    pub steps: usize,
    /// The keep-warm pings handed out and not yet answered, where the agents' sessions are kept warm.
    pings: Option<Pings>,
    /// What the forks asked of the agents' sessions are to answer, the first first, where they are kept warm.
    forks: Forks,
    /// The check of the outside of the agents' rounds, where it is not the script's, which always finds it well.
    outside: Option<Arc<dyn service::Outside>>,
    /// The result a halt the engine ends itself has, in the carriers' words.
    halts: flow::agents::Halts,
    /// The items open in the running scope as the process last stopped, which its start closed: none where the start
    /// closed nothing.
    closed_at_start: BTreeSet<ItemNumber>,
}

/// The keep-warm pings handed out and not yet answered, each with its reply.
type Pings = Arc<Mutex<Vec<(Ping, PingReply)>>>;

/// The forks the agents' carrier is asked, as it was given them, the answers it gives, in order, and what else it does
/// with them and with those the engine ended on.
#[derive(Clone, Default)]
struct Forks {
    /// The words of the tool `fork`, where a cell of the work may ask a fork by it.
    tool: Option<flow::agents::Tool>,
    answers: Arc<Mutex<std::collections::VecDeque<Result<service::Forked, service::ForkFailed>>>>,
    asked: Arc<Mutex<Vec<service::Fork>>>,
    saved: Arc<Mutex<Vec<(work::fork_tree::Reading, String)>>>,
    script: Arc<Mutex<ForkScript>>,
    /// What works out the views of the tool `look`, which the loop answers a call of itself, where a cell may ask it.
    views: Option<Arc<dyn service::Views>>,
    /// The host the acts ask for the views of `look` that read it, where a cell's views read one.
    host: Option<Arc<looking::HostAsked>>,
    /// The tools whose results the trial's store does not keep, as their files say; none where this is empty.
    not_kept: BTreeSet<String>,
    /// The tool `act`, whose batches the loop makes itself, where a cell may ask it.
    acting: Option<Arc<service::Acting>>,
    /// The calls of tools the loop gave the tools' carrier, in the order given, as they were given.
    called: Arc<Mutex<Vec<Called>>>,
    recoveries: Option<RecoveryStarts>,
    /// Set, the trial flow keeps the design tree ([`tree_flow`]), whose agents may or may not read files as it says,
    /// and each round of the build says it was filled with the tree's latest version.
    tree: Option<bool>,
    /// Set, the trial flow's build takes the owner's messages to its line ([`messages_flow`]).
    messages: bool,
    /// Set, the trial flow's build reads the head of main ([`main_flow`]).
    main: bool,
}

type RecoveryStarts = Arc<Mutex<Vec<(usize, Vec<store::Recovery>)>>>;

/// A call of a tool the loop gave the tools' carrier, with what it was given besides the tool's name and its input.
#[derive(Clone, Debug)]
pub struct Called {
    pub work: WorkNumber,
    pub call: HaltId,
    pub tool: String,
    /// The turns on a machine that measurements of the call took and no end was kept for.
    pub turns_without_end: Vec<store::TurnTaken>,
    pub measurement: Option<service::MeasurementWatch>,
    /// What the engine read of the project's CI that the call was given.
    pub ci: CiGiven,
}

/// What the loop gives a call of `run_tests` of what the engine read of the project's CI.
#[derive(Clone, Debug)]
pub struct CiGiven {
    pub test_time: Option<f64>,
    pub fast_medians: BTreeMap<String, f64>,
    pub red_on_main: Vec<driver::red_main::RedTest>,
    pub red_checks_on_main: Vec<driver::red_main::RedCheck>,
}

/// What the agents' carrier does with the forks it is asked beside answering them, and with those the engine ended on.
#[derive(Default)]
struct ForkScript {
    /// Whether the next fork it is asked waits until whoever asked it gives the request up, and then ends as one cut,
    /// having taken what [`what_a_cut_fork_took`] says.
    waits: bool,
    /// Whether the next fork it is asked says it begins and then breaks, as a carrier with a fault does: its task ends
    /// without saying what it took.
    panics: bool,
    /// The forks the engine was found to have ended on, as the loop asked it what they took.
    lefts: Vec<service::ForkLeft>,
    trial_answers_read: usize,
}

/// What the test's carrier says a ping or a fork ran on.
pub fn ran() -> work::RanAs {
    work::RanAs {
        program: "claude".to_string(),
        model: "opus".to_string(),
        account: Some(ACCOUNT.to_string()),
    }
}

/// What a fork the engine ended on took, as the carrier says where the loop asks it.
pub fn what_a_left_fork_took() -> Took {
    Took {
        usd_micros: 33_000,
        uncached_tokens: 7,
        cached_tokens: 1_000,
        output_tokens: 9,
        ..Took::NOTHING
    }
}

/// What a fork that waited and was cut took.
pub fn what_a_cut_fork_took() -> Took {
    Took {
        usd_micros: 12_000,
        uncached_tokens: 5,
        cached_tokens: 500,
        output_tokens: 4,
        ..Took::NOTHING
    }
}

impl Trial {
    /// What the agents' service said of the usage of the account of this name, as a call under it reports it now.
    pub fn reading(&self, account: &str, said: driver::Said) -> Message {
        Message::UsageObserved {
            account: account.to_string(),
            addition: self.service.driver().accounts().addition(account),
            observations: vec![(self.clock.now().expect("the tests' clock tells the time"), said)],
        }
    }

    /// The loop with the trial's script, on an empty store.
    pub fn open() -> Trial {
        Trial::with(trial_script())
    }

    /// The loop with this script, on an empty store.
    pub fn with(script: Script) -> Trial {
        Trial::opened(script, None, None)
    }

    /// The loop with this script, on an empty store, the outside of the agents' rounds checked by this.
    pub fn with_outside(script: Script, outside: Arc<dyn service::Outside>) -> Trial {
        Trial::opened(script, None, Some(outside))
    }

    /// The loop with the trial's script, on an empty store, the result of a halt the engine ends itself being these
    /// words.
    pub fn with_halts(halts: flow::agents::Halts) -> Trial {
        Trial::opened_with(trial_script(), (None, None), halts)
    }

    /// The loop with this script, on an empty store, the result of a halt the engine ends itself being these words.
    pub fn with_script_and_halts(script: Script, halts: flow::agents::Halts) -> Trial {
        Trial::opened_with(script, (None, None), halts)
    }

    /// The loop with the trial's script, on an empty store, whose agents' rounds run in sessions kept warm: every round
    /// runs on one model, and a line that waits has its session pinged 55 minutes after its last call, at most twice
    /// in a wait. The owner has taken an account, which a session is kept warm only under.
    pub fn warm() -> Trial {
        let mut trial = Trial::opened(trial_script(), Some(Pings::default()), None);
        trial.take_account(ACCOUNT);
        trial
    }

    /// The loop as [`Trial::warm`] has it, with this script.
    pub fn warm_scripted(script: Script) -> Trial {
        let mut trial = Trial::opened(script, Some(Pings::default()), None);
        trial.take_account(ACCOUNT);
        trial
    }

    /// The loop as [`Trial::warm`] has it, with this script, the outside of the agents' rounds checked by this.
    pub fn warm_with(script: Script, outside: Arc<dyn service::Outside>) -> Trial {
        let mut trial = Trial::opened(script, Some(Pings::default()), Some(outside));
        trial.take_account(ACCOUNT);
        trial
    }

    /// The owner adds an account of this name, and takes it as the one the agents run under.
    fn take_account(&mut self, name: &str) {
        for what in [store::AccountAct::Added, store::AccountAct::Taken] {
            self.account(name, what);
        }
    }

    /// The owner adds, removes or takes the account of this name; an account is added for Claude.
    pub fn account(&mut self, name: &str, what: store::AccountAct) {
        self.account_for(name, what, "claude");
    }

    /// The owner adds, removes or takes the account of this name; an account is added for this program.
    pub fn account_for(&mut self, name: &str, what: store::AccountAct, program: &str) {
        let change = match what {
            store::AccountAct::Added => AccountChange::Add {
                kind: store::AccountKind::Token,
                program: program.to_string(),
                heard: None,
            },
            store::AccountAct::Removed => AccountChange::Remove,
            store::AccountAct::Taken => AccountChange::Take,
            store::AccountAct::OpenedToMoves => AccountChange::OpenToMoves { open: true },
            store::AccountAct::ClosedToMoves => AccountChange::OpenToMoves { open: false },
        };
        self.change_account(name, change);
    }

    fn change_account(&mut self, name: &str, change: AccountChange) {
        let (reply, mut answer) = oneshot::channel();
        self.take(Message::Account {
            name: name.to_string(),
            change,
            reply,
        });
        (answer.try_recv())
            .expect("the loop answers at once")
            .expect("the account is done");
    }

    /// The owner lets the engine move to another account at a usage limit, or does not.
    pub fn set_moving_on(&mut self, moving: bool) {
        let (reply, mut answer) = oneshot::channel();
        self.take(Message::SetMovingOn { moving, reply });
        (answer.try_recv())
            .expect("the loop answers at once")
            .expect("the switch is set");
    }

    /// The loop with this script, on an empty store, its sessions kept warm where `pings` holds the pings in hand, and
    /// the outside checked by `outside` where one is given.
    fn opened(script: Script, pings: Option<Pings>, outside: Option<Arc<dyn service::Outside>>) -> Trial {
        Trial::opened_with(script, (pings, outside), Scripted::halts())
    }

    /// The loop as [`Trial::with_script_and_halts`] opens it, the build taking the owner's messages to its line, which
    /// it replies to with the tool `conversation` the loop answers itself.
    pub fn with_owner_messages(script: Script, halts: flow::agents::Halts) -> Trial {
        let forks = Forks {
            messages: true,
            acting: Some(acting::acting()),
            not_kept: ["conversation".to_owned()].into(),
            ..Forks::default()
        };
        Trial::opened_by(script, (None, None), halts, forks)
    }

    /// The loop as [`Trial::warm_scripted`] has it, the build reading the head of main: the driver then judges by the
    /// settings put in force.
    pub fn with_main(script: Script, halts: flow::agents::Halts) -> Trial {
        let forks = Forks {
            main: true,
            ..Forks::default()
        };
        let mut trial = Trial::opened_by(script, (Some(Pings::default()), None), halts, forks);
        trial.take_account(ACCOUNT);
        trial
    }

    /// The loop as [`Trial::opened`] opens it, the result of a halt the engine ends itself being these words.
    fn opened_with(
        script: Script,
        carried: (Option<Pings>, Option<Arc<dyn service::Outside>>),
        halts: flow::agents::Halts,
    ) -> Trial {
        Trial::opened_by(script, carried, halts, Forks::default())
    }

    /// The loop as [`Trial::opened_with`] opens it, its forks being these.
    fn opened_by(
        script: Script,
        (pings, outside): (Option<Pings>, Option<Arc<dyn service::Outside>>),
        halts: flow::agents::Halts,
        forks: Forks,
    ) -> Trial {
        let dir = tempfile::tempdir().expect("a directory for the store");
        let path = dir.path().join("store.sqlite");
        let clock = Arc::new(TokioClock::new(START));
        let handed = Arc::new(Mutex::new(BTreeSet::new()));
        let carried = (pings.as_ref(), outside.as_ref(), &forks);
        let (service, inbox) = open(&path, &script, &clock, &handed, carried, &halts);
        let trial = Trial {
            _dir: dir,
            path,
            script,
            clock,
            service,
            inbox,
            handed,
            answered: BTreeMap::new(),
            steps: 0,
            pings,
            forks,
            outside,
            halts,
            closed_at_start: BTreeSet::new(),
        };
        trial.check();
        trial
    }

    /// The works with a keep-warm ping in hand.
    pub fn pinged(&self) -> BTreeSet<WorkNumber> {
        let pings = self
            .pings
            .as_ref()
            .map(|pings| pings.lock().expect("the pings").iter().map(|(p, _)| p.work).collect());
        pings.unwrap_or_default()
    }

    /// The account each keep-warm ping in hand was handed out with, in order.
    pub fn ping_accounts(&self) -> Vec<Option<service::Account>> {
        let pings = self.pings.as_ref().expect("sessions kept warm");
        let pings = pings.lock().expect("the pings");
        pings.iter().map(|(ping, _)| ping.account.clone()).collect()
    }

    /// The first keep-warm ping in hand ends, having read the session from the cache.
    pub fn ping_ends(&mut self) {
        let pings = self.pings.as_ref().expect("sessions kept warm");
        let (_, reply) = pings.lock().expect("the pings").remove(0);
        reply.ended(
            Spent {
                took: Took {
                    cached_tokens: 14_000,
                    ..Took::NOTHING
                },
                ..Spent::NOTHING
            },
            Some(ran()),
        );
    }

    /// Stops the process and starts it again on the same store: what was under way is lost with it, and the loop
    /// hands out again what is to be done. What the start closes of the running scope is kept to be opened again.
    pub fn restart(&mut self) {
        let was_open = self.service.driver().scope().clone();
        self.handed = Arc::new(Mutex::new(BTreeSet::new()));
        if let Some(pings) = &self.pings {
            pings.lock().expect("the pings").clear();
        }
        let carried = (self.pings.as_ref(), self.outside.as_ref(), &self.forks);
        let (service, inbox) = open(
            &self.path,
            &self.script,
            &self.clock,
            &self.handed,
            carried,
            &self.halts,
        );
        self.service = service;
        self.inbox = inbox;
        self.closed_at_start = match self.service.driver().scope().is_empty() {
            true => was_open,
            false => BTreeSet::new(),
        };
        self.check();
    }

    /// Stops the process and starts it again, and the owner, having looked, opens again at once what the start closed.
    pub fn restart_and_lift(&mut self) {
        self.restart();
        self.open_what_the_start_closed();
    }

    /// Whether the process's last start closed the running scope, and the works it reached stand still until the owner
    /// opens their items again.
    pub fn held_by_its_start(&self) -> bool {
        !self.closed_at_start.is_empty()
    }

    /// The owner opens again each item the process's last start closed.
    pub fn open_what_the_start_closed(&mut self) {
        for item in std::mem::take(&mut self.closed_at_start) {
            self.scope(service::ScopeAct::Open(item));
        }
    }

    /// The owner opens or closes items in the running scope.
    pub fn scope(&mut self, act: service::ScopeAct) {
        let (reply, mut answer) = oneshot::channel();
        self.take(Message::Scope {
            act,
            by: service::Actor::Owner,
            reply,
        });
        self.steps += 1;
        (answer.try_recv())
            .expect("the loop answers at once")
            .expect("the scope's change is taken");
    }

    /// The owner lets the work on: opens its item in the running scope where it is outside it, then lifts the
    /// engine's pause of it where one holds it; a work neither holds back runs already.
    pub fn let_on(&mut self, work: WorkNumber) {
        let kept = self.service.driver().work(work).expect("the driver has the work");
        if decide::stop_value(&kept.flow.flow, &kept.work.records).is_some() {
            let item = kept.head.item;
            self.scope(service::ScopeAct::Open(item));
        }
        if decide::paused(&self.work(work).records) {
            self.act(work, Act::Resume { why: None }).expect("the work is let on");
        }
    }

    /// Takes the next thing that comes, once it comes, and checks what must always hold; says what it was, or none
    /// where nothing more comes.
    pub async fn step(&mut self) -> Option<Event> {
        let message = self.next_message().await?;
        Some(self.taken(message))
    }

    /// The next thing that comes, once it comes, not yet taken by the loop; none where nothing more comes.
    pub async fn next_message(&mut self) -> Option<Message> {
        // An hour of the paused clock passes at once where nothing is under way.
        tokio::time::timeout(Duration::from_secs(3600), self.inbox.recv())
            .await
            .ok()?
    }

    /// The loop takes what came, as [`Trial::step`] takes it, and what must always hold is checked; says what it was.
    pub fn taken(&mut self, message: Message) -> Event {
        let (work, event) = match message {
            Message::Happened { work, event } => (work, event),
            // The time a wait was for has come: the loop takes it as it comes, and nothing more is said of it.
            // So is what a look or a call said of an account's usage, what the host said for a call's views, and what
            // it said of a batch's pull requests: which are merged, and what came of closing them.
            message @ (Message::Due { .. }
            | Message::Tick { .. }
            | Message::UsageExpired { .. }
            | Message::Looked { .. }
            | Message::UsageRead { .. }
            | Message::UsageObserved { .. }
            | Message::ForkBegins { .. }
            | Message::HappenedAndKept { .. }
            | Message::TrialResult { .. }
            | Message::Read(_)
            | Message::HostRead { .. }
            | Message::PullsAsked { .. }
            | Message::PullsClosed { .. }) => {
                self.service.take(message).expect("the loop takes it");
                self.steps += 1;
                self.check();
                return Event::Look;
            }
            _ => panic!("only the carriers and the timers send to the loop in these tests"),
        };
        self.happened(work, event)
    }

    /// The loop takes what a carrier said happened to the work, the unit it answers counted as answered, and what must
    /// always hold is checked; says what it was.
    fn happened(&mut self, work: WorkNumber, event: Event) -> Event {
        let unit = match &event {
            Event::Returned { run, .. } | Event::Failed { run, .. } => {
                Some(Unit::Round(work, *run, self.began(work, *run)))
            }
            Event::Done { halt: call, .. } => Some(Unit::Call(work, *call)),
            Event::Released => Some(Unit::Release(work)),
            _ => None,
        };
        // A call held is handed out again once its wait is over, not answered.
        if let Event::Held { halt: call, .. } = &event {
            (self.handed.lock().expect("the record of what was handed out")).remove(&Unit::Call(work, *call));
        }
        if let Some(unit) = unit {
            *self.answered.entry(unit).or_default() += 1;
        }
        let taken = event.clone();
        self.service
            .take(Message::Happened { work, event })
            .expect("the loop takes it");
        self.steps += 1;
        self.check();
        taken
    }

    /// Takes what comes until the work's decision is as `wanted` says, and gives it; fails where nothing more comes
    /// before.
    pub async fn until(&mut self, work: WorkNumber, wanted: impl Fn(&Decision) -> bool) -> Decision {
        loop {
            let decision = self.decision(work);
            if wanted(&decision) {
                return decision;
            }
            if self.step().await.is_none() {
                panic!("nothing more comes, and work {} is at {decision:?}", work.0);
            }
        }
    }

    /// Takes what the owner sends, and checks what must always hold.
    pub fn take(&mut self, message: Message) {
        self.service.take(message).expect("the loop takes it");
        self.check();
    }

    /// Adds an item with a request, depending on these items.
    pub fn add(&mut self, title: &str, depends_on: &[u64]) -> (ItemNumber, WorkNumber) {
        let root = match self.service.driver().root_of("trial") {
            Some(root) => root,
            None => self.add_placed(home()).0,
        };
        let (home, _) = self.add_placed(home_under("trial", root));
        self.add_placed(NewItem {
            under: vec![home],
            ..new_item(title, depends_on)
        })
    }

    /// Adds an item, which has its place.
    fn add_placed(&mut self, item: NewItem) -> (ItemNumber, WorkNumber) {
        let (reply, mut answer) = oneshot::channel();
        self.take(Message::Add {
            item,
            by: service::Actor::Owner,
            reply,
        });
        let (item, work, _) = answer
            .try_recv()
            .expect("the loop answers at once")
            .expect("the item is added");
        (item, work)
    }

    /// Does what the owner does to the work.
    pub fn act(&mut self, work: WorkNumber, act: Act) -> Result<Acted, Refusal> {
        let (reply, mut answer) = oneshot::channel();
        self.take(Message::Act {
            work,
            act,
            by: service::Actor::Owner,
            reply,
        });
        self.steps += 1;
        answer.try_recv().expect("the loop answers at once")
    }

    /// Lets the run go on whose call at its limit the work waits for the owner on.
    pub fn let_go_on(&mut self, work: WorkNumber) {
        let call = self.owners_call(work).expect("the work waits for the owner's call");
        self.act(work, Act::GoOn { halt: call }).expect("the run is let go on");
    }

    /// The owner's call the work waits for, where it waits for one.
    pub fn owners_call(&self, work: WorkNumber) -> Option<HaltId> {
        match self.decision(work) {
            Decision::Wait { on, .. } => on.iter().find_map(|waited| match waited {
                Waited::Halt {
                    halt: call,
                    on: Some(Who::Owner),
                } => Some(*call),
                _ => None,
            }),
            _ => None,
        }
    }

    /// Takes what comes until the work waits for the owner's call, and gives it: the plan's run reaches its limit of
    /// returns after its first three rounds.
    pub async fn until_the_owners_call(&mut self, work: WorkNumber) -> HaltId {
        loop {
            if let Some(call) = self.owners_call(work) {
                return call;
            }
            if self.step().await.is_none() {
                panic!(
                    "nothing more comes, and work {} waits for no call of the owner's",
                    work.0
                );
            }
        }
    }

    /// Takes the work to its end, answering the owner's calls as they come.
    pub async fn drive(&mut self, work: WorkNumber) -> Decision {
        loop {
            let decision = self.decision(work);
            if matches!(decision, Decision::Ended(_)) {
                return decision;
            }
            if self.owners_call(work).is_some() {
                self.let_go_on(work);
                continue;
            }
            if self.step().await.is_none() {
                panic!("nothing more comes, and work {} is at {decision:?}", work.0);
            }
        }
    }

    /// What the work does next.
    pub fn decision(&self, work: WorkNumber) -> Decision {
        self.service
            .driver()
            .view(work)
            .expect("the driver has the work")
            .decision
    }

    /// Everything kept of the work.
    pub fn work(&self, work: WorkNumber) -> Work {
        self.service
            .driver()
            .work(work)
            .expect("the driver has the work")
            .work
            .clone()
    }

    /// The cells of the work's runs that finished doing their work, in the order they finished: a run whose return only
    /// asked for calls is left out.
    pub fn finished(&self, work: WorkNumber) -> Vec<String> {
        let kept = self.work(work);
        let r = &kept.records;
        // A run whose return only asked for calls made them after its last round ended.
        let asked = |run: RunId| {
            let ended = r.returned.iter().filter(|e| e.run == run).map(|e| e.at).max();
            r.halted.iter().any(|c| c.run == run && ended.is_some_and(|e| c.at > e))
        };
        (r.finished.iter())
            .filter(|finished| !asked(finished.run))
            .map(|finished| {
                let started = r.started.iter().find(|s| s.run == finished.run);
                started.expect("a finished run started").cell.to_string()
            })
            .collect()
    }

    /// How many rounds of the run began.
    fn began(&self, work: WorkNumber, run: RunId) -> usize {
        let kept = self.service.driver().work(work).expect("the driver has the work");
        kept.work.records.rounds.iter().filter(|r| r.run == run).count()
    }

    /// What the loop must always keep: every unit handed out is answered once or still to be done, and what is to be
    /// done and carried out by someone was handed out.
    fn check(&self) {
        if let Some((unit, times)) = self.answered.iter().find(|(_, times)| **times > 1) {
            panic!("{unit:?} was answered {times} times");
        }
        let handed = self.handed.lock().expect("the record of what was handed out").clone();
        let open: BTreeSet<Unit> = handed
            .into_iter()
            .filter(|unit| !self.answered.contains_key(unit))
            .collect();
        let driver = self.service.driver();
        // What is to be done for a work whose ping is in hand waits for the ping, the loop handing none of it out.
        let pinged = self.pinged();
        // A call of `run_tests` of a work held back is kept by the loop until the work goes on.
        let pending: BTreeSet<Unit> = (driver.pending().iter())
            .filter_map(|todo| Some((carried(driver, todo)?, todo)))
            .filter(|(unit, todo)| open.contains(unit) || !(pinged.contains(&unit.work()) || kept_call(driver, todo)))
            .map(|(unit, _)| unit)
            .collect();
        assert_eq!(
            open, pending,
            "what was handed out and not answered is what is to be done"
        );
    }
}

impl Unit {
    /// The work it is of.
    fn work(&self) -> WorkNumber {
        match self {
            Unit::Round(work, ..) | Unit::Call(work, _) | Unit::Release(work) => *work,
        }
    }
}

/// Whether the loop answers a call of the tool of this name itself, handing it to no carrier.
fn loops(name: &str) -> bool {
    name == driver::timed::FORK || name == service::LOOK || name == driver::batch::ACT
}

/// Whether the todo is a call of `run_tests` of a work held back: paused by the engine, or its item on hold or out of
/// the running scope.
fn kept_call(driver: &driver::Driver, todo: &Todo) -> bool {
    let asks = matches!(&todo.effect, Effect::Halt { what: Halt::Asked(Ask::Tool { name, .. }), .. }
        if name == driver::timed::RUN_TESTS);
    asks && driver.work(todo.work).is_some_and(|kept| {
        decide::walk::paused(&kept.work.records) || decide::stop_value(&kept.flow.flow, &kept.work.records).is_some()
    })
}

/// The unit a todo is, where a carrier carries it out.
fn carried(driver: &driver::Driver, todo: &Todo) -> Option<Unit> {
    let work = todo.work;
    match &todo.effect {
        Effect::Round { run, number, .. } => Some(Unit::Round(work, *run, *number)),
        Effect::Stop { run } => {
            let kept = driver.work(work)?;
            Some(Unit::Round(
                work,
                *run,
                kept.work.records.rounds.iter().filter(|r| r.run == *run).count(),
            ))
        }
        // The loop carries out a call of the tool `fork` itself, answers one of `look`, and makes the batch of one of
        // `act`, whose call waits for the host where the batch closes pull requests, so that no carrier is handed any
        // of them, or its withdrawing.
        Effect::Halt {
            what: Halt::Asked(Ask::Tool { name, .. }),
            ..
        } if loops(name) => None,
        Effect::Halt {
            halt: call,
            what: Halt::Asked(Ask::Tool { .. }),
            ..
        } => Some(Unit::Call(work, *call)),
        Effect::Halt { .. } => None,
        Effect::Withdraw { halt: call } => match driver.work(work)?.work.halts.get(call) {
            Some(Halt::Asked(Ask::Tool { name, .. })) if loops(name) => None,
            _ => Some(Unit::Call(work, *call)),
        },
        Effect::Release { .. } => Some(Unit::Release(work)),
        // A ping is carried out beside the rounds, and is no unit of one.
        Effect::Ping { .. } => None,
        // Told to a round under way, the words are its round's: no unit of their own.
        Effect::Tell { .. } => None,
    }
}

/// Opens the loop on the store at this path, with carriers following the script that record in `handed` what they
/// are given, and keep the agents' sessions warm where `pings` holds the pings in hand; the outside of the agents' rounds is checked by `outside` where one is given, and else is
/// always well.
fn open(
    path: &Path,
    script: &Script,
    clock: &Arc<TokioClock>,
    handed: &Arc<Mutex<BTreeSet<Unit>>>,
    (pings, outside, forks): (Option<&Pings>, Option<&Arc<dyn service::Outside>>, &Forks),
    halts: &flow::agents::Halts,
) -> (Service, Inbox) {
    let store = (Store::open(path).expect("the store opens")).not_keeping_results_of(forks.not_kept.clone());
    let recording = Arc::new(Recording {
        scripted: Scripted::new(script.clone()),
        handed: handed.clone(),
        reader: Mutex::new(Store::open(path).expect("the store opens beside the loop's")),
        not_kept: forks.not_kept.clone(),
        called: forks.called.clone(),
        recoveries: forks.recoveries.clone(),
    });
    let agents: Arc<dyn Rounds> = match pings {
        Some(pings) => Arc::new(Warm {
            recording: recording.clone(),
            pings: pings.clone(),
            forks: forks.clone(),
        }),
        None => recording.clone(),
    };
    let acts: Arc<dyn Rounds> = match &forks.host {
        Some(host) => Arc::new(looking::Hosting {
            acts: recording.clone(),
            host: host.clone(),
        }),
        None => recording.clone(),
    };
    let carriers = Carriers {
        agents,
        acts,
        tools: recording.clone(),
        outside: (outside.cloned()).unwrap_or_else(|| Arc::new(recording.scripted.clone())),
        host: Some(Arc::new(recording.scripted.clone())),
        slots: slots(),
        engine_project: Scripted::ENGINE_PROJECT.to_string(),
        children: None,
        root_level: None,
        run_pages: Default::default(),
        tokens: Arc::new(service::KeptTokens::new()),
        account_programs: service::Swap::new(Vec::new()),
        halts: halts.clone(),
        fork_tool: forks.tool.clone(),
        conversation_tool: forks.acting.as_ref().map(|_| {
            toml::from_str(include_str!("../../../../../flow/agents/tools/conversation.toml"))
                .expect("the messages tool reads")
        }),
        item_text_tool: None,
        views: forks.views.clone(),
        acting: forks.acting.clone(),
    };
    let clock: Arc<dyn service::Clock> = clock.clone();
    // A project's root that keeps the items, where the loop has the tool it keeps them by.
    let trial = match (forks.messages, forks.main) {
        (true, _) => messages_flow(),
        (false, true) => main_flow(),
        (false, false) => forks.tree.map_or_else(trial_flow, tree_flow),
    };
    let mut flows = vec![trial, repo_flows::home(), repo_flows::deliver()];
    if forks.acting.is_some() {
        flows.push(keeper_flow());
    }
    Service::open(
        Box::new(store),
        flows,
        carriers,
        clock,
        driver::Launch::new("test", &["claude", "codex"]),
    )
    .expect("the loop opens")
}

/// The model every round of the agents runs on where their sessions are kept warm.
const MODEL: &str = "the model";

/// The account the owner takes where the agents' sessions are kept warm.
const ACCOUNT: &str = "work";

/// What a round runs on where the agents' sessions are kept warm, under the account it was handed out with: the program
/// the account was added for, `claude` where it has none.
fn ran_on(account: Option<&service::Account>) -> RanOn {
    RanOn {
        program: (account.map(|account| account.program.clone())).unwrap_or_else(|| "claude".to_string()),
        level: "1".to_string(),
        model: MODEL.to_string(),
        effort: None,
        directory: None,
        account: account.map(|account| account.name.clone()),
    }
}

/// The agents' recording carrier, whose rounds run in sessions kept warm: each round's try says what it runs on, and
/// each ping is kept in hand until the test answers it.
struct Warm {
    recording: Arc<Recording>,
    pings: Pings,
    forks: Forks,
}

impl Rounds for Warm {
    fn give(&self, round: Round, reply: RoundReply) {
        reply.teller().ran_on(1, ran_on(round.account.as_ref()));
        if self.forks.tree.is_some() && round.cell.id.as_str() == "build" {
            let versions = round.kept.contents.keys().filter(|(block, _)| block.0 == "tree");
            if let Some((block, version)) = versions.max_by_key(|(_, version)| *version) {
                let fill = work::Fill::Whole {
                    block: block.clone(),
                    version: *version,
                };
                reply.teller().filled(1, vec![fill]);
            }
        }
        self.recording.give(round, reply);
    }

    fn stop(&self, round: Round, reply: RoundReply) {
        self.recording.stop(round, reply);
    }

    fn release(&self, release: Release, reply: ReleaseReply) {
        self.recording.release(release, reply);
    }

    fn policy(&self) -> Option<driver::Policy> {
        Some(driver::Policy {
            samples: 19,
            program: Some("claude".to_string()),
            model_of: Box::new(|_, model| model.to_string()),
            new_session_at: Box::new(|_, _, _| None),
            model: Box::new(|_, _, _| Some(MODEL.to_string())),
            changed: None,
            // Both programs the tests name keep a session an hour in their cache.
            warm: ["claude", "codex"]
                .map(|program| {
                    let warm = driver::Warm {
                        life_ms: 3_600_000,
                        after_ms: 3_300_000,
                        unmeasured_pings: 2,
                        shape: driver::prices::Shape {
                            written: 2.0,
                            output: Some(5.0),
                            read_most: 0.1,
                        },
                        budget: None,
                    };
                    (program.to_string(), warm)
                })
                .into(),
        })
    }

    fn ping(&self, ping: Ping, reply: PingReply) {
        self.pings.lock().expect("the pings").push((ping, reply));
    }

    fn fork(
        &self,
        fork: service::Fork,
    ) -> std::pin::Pin<Box<dyn std::future::Future<Output = Result<service::Forked, service::ForkFailed>> + Send + '_>>
    {
        self.forks.asked.lock().expect("the forks asked").push(fork.clone());
        let forks = self.forks.clone();
        if fork.tree_trial.is_some() {
            return Box::pin(isolated(fork, forks));
        }
        Box::pin(async move {
            let (waits, panics) = {
                let mut script = forks.script.lock().expect("the forks");
                (std::mem::take(&mut script.waits), std::mem::take(&mut script.panics))
            };
            if panics {
                fork.teller.begins(fork.run, fork.round, 1).await?;
                panic!("the carrier of the fork broke");
            }
            if waits {
                // The carrier says the fork begins, as it does before its program is started, and its program runs until
                // whoever asked has given the request up.
                fork.teller.begins(fork.run, fork.round, 1).await?;
                let mut cut = fork.cut.clone();
                cut.wait_for(|cut| *cut)
                    .await
                    .expect("the way to cut it is not dropped");
                return Err(service::ForkFailed {
                    why: "The fork's program was stopped before it ended.".to_string(),
                    diagnostic: Box::new(service::ForkDiagnostic::started(service::ForkProgress {
                        end: service::ForkEnd::Stopped,
                        question_calls: None,
                        problem: None,
                    })),
                    took: Some(what_a_cut_fork_took()),
                    left: 0,
                    on: None,
                });
            }
            let answer = forks.answers.lock().expect("the forks").pop_front();
            let answer = answer.expect("a fork is asked that the test gave no answer for");
            // A fork refused before its program ran begins nothing; one that ran says it begins, which the loop refuses
            // once it is to stop.
            let ran = match &answer {
                Ok(_) => true,
                Err(failed) => failed.took.is_some(),
            };
            if ran {
                fork.teller.begins(fork.run, fork.round, 1).await?;
            }
            answer
        })
    }

    fn preview(
        &self,
        fork: service::Fork,
        _reports: driver::prices::ForkPrices,
    ) -> std::pin::Pin<
        Box<dyn std::future::Future<Output = Result<service::ForkPreview, service::ForkFailed>> + Send + '_>,
    > {
        Box::pin(async move {
            Ok(service::ForkPreview {
                round: (fork.run, fork.round),
                held: Some(12_000),
                cache: service::PreviewCache::Expired(5),
                estimate: Some((100_000, 100_000)),
                blocks: vec!["found".to_string()],
            })
        })
    }

    fn fork_left(
        &self,
        left: service::ForkLeft,
    ) -> std::pin::Pin<Box<dyn std::future::Future<Output = Took> + Send + '_>> {
        self.forks.script.lock().expect("the forks").lefts.push(left);
        Box::pin(async { what_a_left_fork_took() })
    }

    fn recover_fork(
        &self,
        left: service::ForkLeft,
    ) -> std::pin::Pin<Box<dyn std::future::Future<Output = service::ForkRecovery> + Send + '_>> {
        Box::pin(async move {
            let reading = left.reading.as_deref().and_then(|begin| {
                self.forks
                    .saved
                    .lock()
                    .expect("the saved answers")
                    .iter()
                    .find_map(|(saved, _)| {
                        (saved.target == begin.target && saved.fork == begin.fork && saved.call == begin.call)
                            .then(|| saved.clone())
                    })
            });
            let took = self.fork_left(left).await;
            service::ForkRecovery {
                took,
                reading,
                on: Some(ran()),
            }
        })
    }

    fn trial_answer<'a>(
        &'a self,
        reading: &'a work::fork_tree::Reading,
    ) -> std::pin::Pin<Box<dyn std::future::Future<Output = Result<String, service::ForkFailed>> + Send + 'a>> {
        Box::pin(async move {
            self.forks.script.lock().expect("the forks").trial_answers_read += 1;
            self.forks
                .saved
                .lock()
                .expect("the saved answers")
                .iter()
                .find(|(recorded, _)| recorded == reading)
                .map(|(_, answer)| answer.clone())
                .ok_or_else(|| {
                    service::ForkFailed::before_start(
                        "No matching test answer.",
                        service::ForkPreparation::TreeReadUnavailable,
                    )
                })
        })
    }
}

/// The test carrier's isolated fork: it records the beginning with the source it was handed, then answers as the test
/// says, or runs until it is given up, leaving an interrupted record to be recovered.
async fn isolated(fork: service::Fork, forks: Forks) -> Result<service::Forked, service::ForkFailed> {
    use work::fork_tree::{End, Reading, Start};
    let trial = fork.tree_trial.clone().expect("an isolated fork");
    let tried = trial.tries.last().expect("an attempt of the round");
    let (commit, tree) = (tried.tree.as_deref())
        .and_then(|version| version.split_once(' '))
        .expect("the original tree");
    let mut reading = Reading {
        caller: trial.caller.0,
        call: trial.call,
        target: fork.work.0,
        project: trial.project.clone(),
        run: fork.run,
        round: fork.round,
        attempt: tried.ran.attempt,
        message: "original-message".into(),
        program: tried.ran.on.program.clone(),
        model: tried.ran.on.model.clone(),
        effort: tried.ran.on.effort.clone(),
        commit: commit.into(),
        tree: tree.into(),
        fork: trial.previous.as_ref().map_or(1, |previous| previous.fork + 1),
        into: fork.into.clone(),
        form_digest: "form".into(),
        starts: vec![Start {
            number: 1,
            version: None,
            opening: "opening".into(),
            question: "question".into(),
            replies: Vec::new(),
            ended: End::Interrupted,
            answer_digest: None,
            stop: None,
            cache: Default::default(),
        }],
    };
    fork.teller.begins_reading(&reading).await?;
    if std::mem::take(&mut forks.script.lock().expect("the forks").waits) {
        (forks.saved.lock().expect("the saved answers")).push((reading, String::new()));
        let mut cut = fork.cut.clone();
        // default: The engine stopping drops the way to cut the fork, which ends its program as a cut does.
        let _ = cut.wait_for(|cut| *cut).await;
        return Err(service::ForkFailed::before_start(
            "The fork's program was stopped.",
            service::ForkPreparation::GivenUp,
        ));
    }
    let answer = forks.answers.lock().expect("the forks").pop_front();
    let mut answer = answer.expect("a fork is asked that the test gave no answer for")?;
    reading.starts[0].ended = End::Answered;
    reading.starts[0].answer_digest = Some("verified".into());
    answer.diagnostic.reading = Some(reading);
    Ok(answer)
}

/// The scripted carriers, recording what they are handed after checking that the store holds it as to be done.
struct Recording {
    scripted: Scripted,
    handed: Arc<Mutex<BTreeSet<Unit>>>,
    /// A store opened beside the loop's on the same file, through which what is handed out is read as the file holds
    /// it.
    reader: Mutex<Store>,
    /// The tools whose results the loop's store does not keep the text of, as the trial's store is told.
    not_kept: BTreeSet<String>,
    /// The calls of tools it was given, as the trial's forks keep them.
    called: Arc<Mutex<Vec<Called>>>,
    recoveries: Option<RecoveryStarts>,
}

impl Recording {
    /// Checks that the store holds the effect as to be done, and records the unit as handed out. A round given and then
    /// stopped, or a call made and then withdrawn, is one unit, answered once; anything else is handed out once.
    ///
    /// The store keeps no text of a result of a tool whose file says its results are not kept, unless the result
    /// brought in what the records do not hold: the work holds the texts not kept in memory alone, for the rounds given
    /// them.
    /// So what is to be done is read from the work as the store holds it, with each such text the store does not hold
    /// taken from `held`, the work as the loop held it when it handed this out; any other text missing from the store
    /// is missing still.
    fn hand(&self, work: WorkNumber, effect: Effect, unit: Unit, held: &Work, flow: &Compiled) {
        let mut kept = (self.reader.lock().expect("the store beside the loop's"))
            .load(work)
            .expect("the store has the work");
        for (call, result) in &held.results {
            let not_kept = matches!(
                held.halts.get(call),
                Some(Halt::Asked(Ask::Tool { name, .. })) if self.not_kept.contains(name)
            );
            if not_kept && !held.brought.contains_key(call) && !kept.results.contains_key(call) {
                kept.results.insert(*call, result.clone());
            }
        }
        assert!(
            engine::pending(flow, &kept).contains(&effect),
            "{effect:?} of work {} is handed out, and the store does not hold it as to be done",
            work.0
        );
        let again = matches!(effect, Effect::Stop { .. } | Effect::Withdraw { .. });
        let mut handed = self.handed.lock().expect("the record of what was handed out");
        assert!(handed.insert(unit) || again, "{unit:?} is handed out twice");
    }
}

impl Rounds for Recording {
    fn pull_merged(&self, project: &str, number: u64) -> Pin<Box<dyn Future<Output = PullMergedSaid> + Send + '_>> {
        self.scripted.pull_merged(project, number)
    }

    fn give(&self, round: Round, reply: RoundReply) {
        let effect = Effect::Round {
            run: round.run,
            cell: round.cell.id.clone(),
            number: round.number,
            given: round.given.clone(),
        };
        let unit = Unit::Round(round.work, round.run, round.number);
        self.hand(round.work, effect, unit, &round.kept, &round.flow);
        self.scripted.give(round, reply);
    }

    fn stop(&self, round: Round, reply: RoundReply) {
        let unit = Unit::Round(round.work, round.run, round.number);
        self.hand(
            round.work,
            Effect::Stop { run: round.run },
            unit,
            &round.kept,
            &round.flow,
        );
        self.scripted.stop(round, reply);
    }

    fn release(&self, release: Release, reply: ReleaseReply) {
        let effect = Effect::Release { end: release.end };
        self.hand(
            release.work,
            effect,
            Unit::Release(release.work),
            &release.kept,
            &release.flow,
        );
        self.scripted.release(release, reply);
    }
}

impl Tools for Recording {
    fn measurement_recovery(&self, call: &service::RecoveryCall<'_>) -> Vec<store::Recovery> {
        self.recoveries
            .iter()
            .map(|_| store::Recovery {
                target: store::RecoveryTarget {
                    project: call.project.to_string(),
                    branch: "main".to_string(),
                    workflow: "measure.yml".to_string(),
                    machine: "nuc".to_string(),
                },
                work: call.work,
                halt: call.halt,
                since: call.since,
            })
            .collect()
    }

    fn recover_measurements(&self, scopes: Vec<store::Recovery>, _: service::RecoveryReply) {
        if let Some(starts) = &self.recoveries {
            starts.lock().unwrap().push((self.called.lock().unwrap().len(), scopes));
        }
    }

    fn call(&self, call: ToolCall, reply: CallReply) {
        let effect = Effect::Halt {
            halt: call.call,
            run: call.run,
            what: Halt::Asked(Ask::Tool {
                name: call.name.clone(),
                input: call.input.clone(),
            }),
        };
        self.hand(
            call.work,
            effect,
            Unit::Call(call.work, call.call),
            &call.kept,
            &TRIAL_FLOW,
        );
        (self.called.lock().expect("the calls given")).push(Called {
            work: call.work,
            call: call.call,
            tool: call.name.clone(),
            turns_without_end: call.turns_without_end.clone(),
            measurement: call.measurement.clone(),
            ci: CiGiven {
                test_time: call.test_time,
                fast_medians: (*call.fast_medians).clone(),
                red_on_main: call.red_on_main.clone(),
                red_checks_on_main: call.red_checks_on_main.clone(),
            },
        });
        self.scripted.call(call, reply);
    }

    fn withdraw(&self, call: ToolCall, reply: CallReply) {
        let unit = Unit::Call(call.work, call.call);
        self.hand(
            call.work,
            Effect::Withdraw { halt: call.call },
            unit,
            &call.kept,
            &TRIAL_FLOW,
        );
        self.scripted.withdraw(call, reply);
    }
}

/// Everything kept of the work, told as a text that says the same whether or not the process stopped and started again
/// while the work went on and the owner opened again at once what the start closed: the versions of the block of the
/// running scope that say the start closed it, each after one that says the work ran, and the version after each that
/// says it runs again, are left out together with who wrote them; so are the slot the work gave back between the two
/// and the slot it was given again first after the second. The places of the other entries are told by their order and
/// time.
pub fn as_kept_by_time(work: &Work) -> String {
    let mut kept = work.clone();
    let running = decide::BlockId::from("running");
    let (mut ran, mut opening_follows) = (false, false);
    let mut left_out = Vec::new();
    kept.records.change_in_place(|r| {
        r.written = (work.records.written.iter())
            .filter(|written| {
                if written.block != running {
                    return true;
                }
                let runs = written.value.as_deref() == Some("running");
                if !runs && ran {
                    opening_follows = true;
                } else if runs && opening_follows {
                    opening_follows = false;
                } else {
                    ran |= runs;
                    return true;
                }
                left_out.push(written.at);
                false
            })
            .cloned()
            .collect()
    });
    for at in &left_out {
        kept.contents.remove(&(running.clone(), *at));
    }
    // The versions left out come in pairs, the closing and the opening after it.
    let mut slots_left_out = std::collections::BTreeSet::new();
    for pair in left_out.chunks(2) {
        let [closed, opened] = pair else { continue };
        let given_back =
            (work.records.slot_holds.iter()).find(|hold| !hold.holds && hold.at > *closed && hold.at < *opened);
        let given_again = (work.records.slot_holds.iter()).find(|hold| hold.holds && hold.at > *opened);
        if let (Some(back), Some(again)) = (given_back, given_again) {
            slots_left_out.extend([back.at, again.at]);
        }
    }
    kept.records.change_in_place(|r| {
        r.slot_holds = (work.records.slot_holds.iter())
            .filter(|hold| !slots_left_out.contains(&hold.at))
            .cloned()
            .collect()
    });
    // The owner's opening is kept with the owner, in a moment of its own: it goes with the version it wrote.
    let moments_left_out: std::collections::BTreeSet<decide::Seq> = (left_out.iter())
        .filter_map(|at| {
            let after = work.moments.partition_point(|moment| moment.from <= *at);
            after.checked_sub(1).map(|moment| work.moments[moment].from)
        })
        .collect();
    kept.acted.retain(|from, _| !moments_left_out.contains(from));
    // Which time each place belongs to is read from the moments the work was kept with, which are left out of the text.
    kept.moments = Vec::new().into();
    hold_texts(&mut kept);
    test_support::by_rank(&format!("{kept:?}"), |place| {
        format!("{:?}", work.time_of(decide::Seq(place)))
    })
}

/// Holds every long text of the work as read, so that the work printed gives the text and not where the store keeps it:
/// the place in a key is not renumbered as the places of the entries are.
fn hold_texts(work: &mut Work) {
    let held = |text: &work::Text| work::Text::from(text.read().expect("the text is read"));
    work.contents = (work.contents.iter())
        .map(|(at, text)| (at.clone(), held(text)))
        .collect();
    work.results = (work.results.iter()).map(|(call, text)| (*call, held(text))).collect();
    work.back = (work.back.iter())
        .map(|(round, back)| {
            let mut back = work::Back::clone(back);
            match &mut back {
                work::Back::HandedIn(handed) => handed.iter_mut().for_each(|h| h.content = held(&h.content)),
                work::Back::Returned { handed, read, seen, .. } => {
                    (handed.iter_mut().chain(read).chain(seen)).for_each(|h| h.content = held(&h.content))
                }
                work::Back::Asked(_) | work::Back::Failed { .. } => {}
            }
            (*round, std::sync::Arc::new(back))
        })
        .collect();
}
