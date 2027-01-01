//! The engine as a process: one loop that drives every work, the interfaces of what carries out what is to be done,
//! and the test implementations of those, which follow a script.
//!
//! One task owns the [`Driver`] and takes what happens in order, from one channel: what
//! came of a round or a call, an act of the owner, an item to add, a read for the pages. It reads the clock and gives
//! the time to the driver; nothing else reads it. After each thing it hands each [`Todo`] to what carries it out, and
//! tells whoever listens which works changed. It holds nothing of a work between two things that happen (principle
//! `state-from-records`): what a carrier is given is read from the driver as it is handed out, and what was to be
//! done is given again by the driver when the process starts again (property `a-stop-changes-nothing`).
//!
//! What carries a todo out is reached through interfaces (principle `outside-behind-interfaces`): [`Rounds`] for the
//! rounds of the cells an agent carries out and for those that are the engine's own acts, and [`Tools`] for the calls
//! a tool answers. A run at a limit is carried out by nobody: it waits for the owner's answer, which comes as an act.
//! A withdrawn call that waits for the owner is answered by the loop itself. What a work that ended
//! holds outside the engine is let go by the carrier of the engine's acts, which made it ([`Rounds::release`]).
//!
//! A carrier that cannot carry a round out says the round failed, with the kind of its cause where it tells one apart,
//! and one that finds as a round ends that its work is to wait for the owner, as when it has spent more than it may,
//! says so with the end: the engine handles the failure as its kind says, and pauses the work with the reason where
//! that is the handling, which is in its records and on the page. Nothing of it is held here: after a restart a work so
//! paused is handed out nothing but the rounds of a run that answers the owner, and the round that failed is not handed
//! out again until the owner lets the work on.
//!
//! The loop is also what tells the time to what waits for it. A wait of a run before a round that failed in passing is
//! tried again is a call the engine makes: the loop gives it its result once its time has come, and answers it as
//! withdrawn itself where its run is abandoned first. A wait every work shares the driver says when to look at
//! ([`Driver::wake`]): the loop tells the driver the time then, checking the outside of the agents' rounds first where
//! the driver asks it to ([`Outside`]), and looking at the network to the acts' host ([`Network`]). Neither is held but
//! as a timer, which is set again from the records when the process starts again.
//!
//! The owner's opening and closing of the running scope come to the loop as acts of their own, which the driver keeps
//! and writes to each work it reaches as the datum `running`; so do the accounts
//! the agents' program may run under, added, removed and taken by the owner. An account is added once its token has
//! been checked by the check of the outside and kept by what keeps the tokens ([`Tokens`]), and its token let go of
//! once it is removed; a round, a ping and a check of the outside are each given the account in use as they are handed
//! out, none where none is, which no agent's call runs under (decision no-default-credential). What the agents' service
//! says of an account's usage, a carrier says under the account its call was handed out with, and the driver takes it as
//! the current usage in memory only, so a start knows none of it; the store keeps the changes of the windows as
//! history. As the loop begins, a look is taken under every account, and as the
//! owner opens the accounts, under each whose usage was last heard of long enough ago, with the check of the outside,
//! off the loop (crate `driver`, module `usage`). How many rounds of agents of each project's works go on at once is
//! what the carriers say of the project as the loop opens ([`Carriers::slots`]), and then what the settings put in force
//! say ([`Handle::apply_settings`]), which the driver takes at once; it gives no more.
//!
//! - `act_tool`: the tool `act`, a batch of acts on a project's items, which the loop makes with the driver it holds
//!   as the call is handed out, before the other calls handed out with it.
//! - `carriers`: the interfaces, what each is given, and how it says what came of it.
//! - `clock`: the clock, read by the loop alone.
//! - `levels`: the levels of the items, which choose what their agents' rounds run on.
//! - [`script`]: what the test carriers do, as a TOML file says.
//! - `scripted`: the test carriers, which follow a script.
//! - `words`: the faults and the refusals in words.

#[cfg(test)]
#[macro_use]
extern crate test_support;

pub mod act_tool;
mod carriers;
pub mod checkpointing;
mod clock;
mod conversation;
mod fork_tool;
pub mod item_text;
mod levels;
mod live;
pub mod machine;
mod projects;
pub mod sampling;
pub mod script;
mod scripted;
mod standing;
mod titles;
mod words;

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::sync::{Arc, Mutex, PoisonError};

use decide::{BlockId, CellId, HaltId, Outsider, RunId, Seq};
use driver::batch::{BatchAct, Changing, MergedSaid};
use driver::history::{FORK_LATER_LIMIT, LastRefusal, LaterRounds, LaterRoundsPage};
use driver::{Asked, CandidateReading, Driver, Failed, Found, Lacks, Launch, NewItem, Source, Todo, Wake};
use engine::{Effect, Event};
use flow::{CellSpec, Compiled, Kind};
use store::{AccountKind, EndHow, Item, ItemNumber, Storage, WorkNumber};
use tokio::sync::{broadcast, mpsc, oneshot, watch};
pub use work::Actor;
use work::{Ask, Halt, RanOn, Time};

pub use act_tool::{Acting, observation_number};
pub use carriers::{
    Account, AccountProgram, Back, BranchesSaid, CallReply, Carriers, Changes, Diff, Diffstat, Doing, Doings,
    FileChanged, Fork, ForkAttempt, ForkDiagnostic, ForkEnd, ForkFailed, ForkFile, ForkIo, ForkLeft, ForkPreparation,
    ForkPreview, ForkProblem, ForkProgress, ForkRecovery, ForkResend, ForkResultFile, ForkTeller, ForkTreeTrial,
    Forked, Heard, HostBranch, HostRead, Hosting, KeptTokens, LOOK, Login, Mark, MeasureCancel, MeasurementStatus,
    MeasurementWatch, Network, OfWork, OpenPull, Outside, Ping, PingReply, PreviewCache, Pricing, Pull, PullClosed,
    PullClosedSaid, PullMerged, PullMergedSaid, PullUnasked, PullsSaid, RecoveryCall, RecoveryRead, RecoveryReply,
    RehearsalRefusal, Release, ReleaseReply, ResendProblem, Returned, Round, RoundReply, Rounds, Saying, Seen, Teller,
    Telling, Token, Tokens, Told, ToolCall, Tools, Try, Views, YEAR_MS,
};
pub use clock::{Clock, RuntimeStopwatch, Stopwatch, SystemClock, TokioClock};
pub use driver::record_fault_words;
pub use driver::{
    Along, Awaited, Children, Crowded, Going, InUse, Instead, Judging, Opened, OpenedProject, ProgramRead, Queued,
    Reported, Said, TurnHeld, Under, Window, WorkUse,
};
pub use fork_tool::{result as fork_tool_result, written as fork_written};
pub use levels::{Level, Levels, LevelsFault, ordered as ordered_levels};
pub use live::Swap;
pub use projects::Projects;
pub use script::Script;
pub use scripted::Scripted;
pub use standing::{Standing, Times};
pub use titles::{title_fits, word_count};
pub use words::{crowded_words, failed_words, store_fault_words};

/// How many changes are kept for a listener that has not read them yet. One that falls further behind is told that
/// everything may have changed.
const CHANGES: usize = 256;

pub use engine::GO_ON;

fn observations_of(now: Time, heard: &Heard) -> std::borrow::Cow<'_, [(Time, Said)]> {
    match &heard.observations {
        Some(observations) => std::borrow::Cow::Borrowed(observations),
        None => std::borrow::Cow::Owned(heard.usage.iter().map(|said| (now, said.clone())).collect()),
    }
}

/// The loop: the driver, and what carries out what it gives to be done.
pub struct Service {
    driver: Driver,
    /// The flows the driver was given, by name, to be handed to the carriers.
    flows: BTreeMap<String, Arc<Compiled>>,
    carriers: Arc<Carriers>,
    clock: Arc<dyn Clock>,
    /// How long the loop takes what comes to it is told by this, not by the clock of times.
    stopwatch: Arc<dyn Stopwatch>,
    /// How long the loop was busy since the last sample was kept.
    busy: Busy,
    pub builders: Arc<machine::Monitor>,
    /// The way into the loop's own channel, which the carriers' replies are given. Held by the loop, so that the
    /// channel never closes while the loop runs.
    to: mpsc::UnboundedSender<Message>,
    changed: broadcast::Sender<Changed>,
    /// When the driver is to be told the time next, with the timer that will tell the loop so.
    wake: Option<(Wake, tokio::task::AbortHandle)>,
    /// The next usage expiry has its own timer so an external check cannot delay it.
    usage_wake: Option<(Time, tokio::task::AbortHandle)>,
    /// The works a keep-warm ping of which is under way: how many are, for each line of the work, and what is to be
    /// done for the work that waits for them, so that nothing runs beside a ping that it must not: no round of the
    /// ping's line, whose session the ping's program is in, and no letting go of what the work holds, as its
    /// worktree, under the program the ping runs. Lost in a stop, when the driver gives what is to be done again.
    pinging: BTreeMap<WorkNumber, Pinging>,
    /// What was to be done for a work that lacked what it names, and was not given: the work is paused, and what it
    /// lacked is given again once the owner, or a batch of the tool `act`, lets it on. Lost in a stop, when the driver
    /// gives what is to be done again.
    held_back: BTreeMap<WorkNumber, Vec<Todo>>,
    /// The calls of `run_tests` not handed to their carrier because their work is held back ([`held_back`]): each is
    /// handed on once the work goes on, and dropped where the call is withdrawn. Lost in a stop, when the driver gives
    /// what is to be done again and they are kept here again.
    waiting_calls: BTreeMap<(WorkNumber, HaltId), Todo>,
    /// What a carrier gave of a work, or the loop answered itself, that the store did not take as the work was held, in
    /// the order it came: nothing of it was kept, the work is paused, and it is given again once the owner, or a batch
    /// of the tool `act`, lets the work on, so that a round that ended is not left under way for ever. Lost in a stop,
    /// when the driver gives what is to be done again.
    held_events: BTreeMap<WorkNumber, Vec<HeldEvent>>,
    /// Whether the loop added or changed an observation while taking what it takes now, which whoever listens is told.
    observed: bool,
    /// Whether a batch of the tool `act` changed the items while the loop took what it takes now, which whoever listens
    /// is told.
    acted: bool,
    /// The lock every handle takes to add an account.
    adding: Arc<tokio::sync::Mutex<()>>,
    /// The usage limit of each account that stands, as last told to whoever listens: told again once it changed.
    limits: BTreeMap<String, driver::Limit>,
    /// Each project whose main is red or could not be read, and since when, as last told to whoever listens: told again
    /// once it changed.
    mains: Mains,
    /// Whether the watch of a project's main said something since whoever listens was last told: what it read may
    /// change which mains could not be read.
    main_looked: bool,
    /// The calls of the tool `fork` that were handed out in this process, by work and call: a fork under way, with the
    /// way to cut it where the call is withdrawn, or one that answered. A call handed out before a stop is in none.
    forking: Arc<Mutex<BTreeMap<(WorkNumber, HaltId), Forking>>>,
    /// The batches of the tool `act`, by work and call, whose pull requests this process is closing: each is closed
    /// once in a process. One begun before a stop is in none, and is begun again.
    closing: BTreeSet<(WorkNumber, HaltId)>,
    /// The calls of the tool `act` whose batch ends items as merged outside the engine, by work and call, while the
    /// project's host is asked about their pull requests.
    merged_asked: BTreeMap<(WorkNumber, HaltId), MergedAsked>,
    /// Works with a call that can still ask for a measurement turn.
    measurements: BTreeMap<WorkNumber, MeasurementProgress>,
    measurement_publication: Arc<Mutex<()>>,
}

struct MeasurementProgress {
    state: watch::Sender<MeasurementStatus>,
    waiting: BTreeSet<Under>,
}

/// Where a call of the tool `fork` stands.
enum Forking {
    /// The fork is under way. Withdrawal tells it to stop, and the loop answers an isolated call immediately.
    Running { cut: watch::Sender<bool>, isolated: bool },
    /// The isolated task returned, and the loop has yet to keep its result.
    TrialResultPending { cut: bool },
    /// The call was answered.
    Replied,
}

enum HeldEvent {
    Happened(Event),
    TrialEnd {
        event: Event,
        kept: oneshot::Sender<bool>,
    },
    TrialResult {
        call: HaltId,
        target: WorkNumber,
        result: String,
    },
}

enum TrialNext {
    Answered,
    Withdrawn,
    Refused(ForkFailed),
    Reuse(work::Took, Box<work::fork_tree::Reading>),
    Start(Box<Fork>),
}

enum TrialCall {
    Answered,
    Withdrawn,
    Wanted,
}

fn trial_call(driver: &Driver, caller: WorkNumber, call: HaltId) -> TrialCall {
    let Some(kept) = driver.work(caller) else {
        return TrialCall::Answered;
    };
    let records = &kept.work.records;
    let Some(halted) = records.halted_of(call) else {
        return TrialCall::Answered;
    };
    if records.done_at(call).is_some() {
        return TrialCall::Answered;
    }
    if records.run_abandoned(halted.run) || matches!(kept.decision(), decide::Decision::Ended(_)) {
        return TrialCall::Withdrawn;
    }
    TrialCall::Wanted
}

/// How long the loop took what came to it, in all and by kind of thing, in nanoseconds, since the last sample was kept.
#[derive(Debug, Default)]
struct Busy {
    /// How long it took in all.
    all: u64,
    /// How long it took the one thing that took it longest.
    longest: u64,
    /// What it took each kind of thing, with the kind's two words, the second empty where the first says it all. The
    /// words are what the code fixes, and none a work, an item or a person said. A kind stays once named, so that a
    /// thing of it allocates no text again.
    kinds: Vec<(&'static str, String, Spent)>,
}

/// What the loop took the things of one kind, in nanoseconds.
#[derive(Clone, Copy, Debug, Default)]
struct Spent {
    things: u64,
    all: u64,
    longest: u64,
}

impl Busy {
    /// The place of the kind of these words, for [`Busy::add`].
    fn kind(&mut self, first: &'static str, second: &str) -> usize {
        match (self.kinds.iter()).position(|(one, other, _)| *one == first && other == second) {
            Some(place) => place,
            None => {
                self.kinds.push((first, second.to_string(), Spent::default()));
                self.kinds.len() - 1
            }
        }
    }

    /// One thing of the kind at this place that took this long.
    fn add(&mut self, kind: usize, nanos: u64) {
        self.all = self.all.saturating_add(nanos);
        self.longest = self.longest.max(nanos);
        let spent = &mut self.kinds[kind].2;
        spent.things += 1;
        spent.all = spent.all.saturating_add(nanos);
        spent.longest = spent.longest.max(nanos);
    }

    /// The loop's busy and longest milliseconds and what the sample keeps of each kind it took a thing of, the counting
    /// begun again.
    fn take(&mut self) -> (u64, u64, Vec<store::KindSample>) {
        let kinds = (self.kinds.iter_mut())
            .filter(|(_, _, spent)| spent.things > 0)
            .map(|(first, second, spent)| {
                let spent = std::mem::take(spent);
                store::KindSample {
                    kind: match second.is_empty() {
                        true => (*first).to_string(),
                        false => format!("{first} {second}"),
                    },
                    things: spent.things,
                    total_ms: spent.all / 1_000_000,
                    max_ms: spent.longest / 1_000_000,
                }
            })
            .collect();
        let all = std::mem::take(&mut self.all);
        let longest = std::mem::take(&mut self.longest);
        (all / 1_000_000, longest / 1_000_000, kinds)
    }
}

/// The words of the kind of this thing, by which the loop's time is summed: of what happened to a work, the name of the
/// event, with the tool a result is of or the kind of run a record of the CI is of; of a read, the name the compiler gives
/// what reads; of anything else, its own name. The names are written out here, since they are kept and asked for by.
fn thing_of<'a>(driver: &'a Driver, message: &'a Message) -> (&'static str, &'a str) {
    match message {
        Message::Happened { work, event } | Message::HappenedAndKept { work, event, .. } => {
            let second = match event {
                Event::Done { halt, .. } | Event::Brought { halt, .. } | Event::Queried { halt, .. } => {
                    match driver.work(*work).and_then(|kept| kept.work.halts.get(halt)) {
                        Some(Halt::Asked(Ask::Tool { name, .. })) => name,
                        Some(Halt::Asked(Ask::Person { .. })) => "person",
                        Some(Halt::AtLimit(_)) => "limit",
                        Some(Halt::Wait { .. }) => "wait",
                        None => "unknown",
                    }
                }
                Event::Timed { reading } => source_name(reading.source),
                _ => "",
            };
            (event_name(event), second)
        }
        Message::BatchLanding { .. } => ("BatchLanding", ""),
        Message::Read(reader) => (reader.of, ""),
        Message::ForkBegins { .. } => ("ForkBegins", ""),
        Message::TrialResult { .. } => ("TrialResult", ""),
        Message::Act { .. } => ("Act", ""),
        Message::Sampled { .. } => ("Sampled", ""),
        Message::Nightly { .. } => ("Nightly", ""),
        Message::MainReadings { .. } => ("MainReadings", ""),
        Message::NightlyList { .. } => ("NightlyList", ""),
        Message::MainLine { .. } => ("MainLine", ""),
        Message::NightlyDeclared { .. } => ("NightlyDeclared", ""),
        Message::DeclarationRead { .. } => ("DeclarationRead", ""),
        Message::Scope { .. } => ("Scope", ""),
        Message::Ending { .. } => ("Ending", ""),
        Message::Stop { .. } => ("Stop", ""),
        Message::KeepWarm { .. } => ("KeepWarm", ""),
        Message::SetMovingOn { .. } => ("SetMovingOn", ""),
        Message::SetArchitectAnswers { .. } => ("SetArchitectAnswers", ""),
        Message::Settings { .. } => ("Settings", ""),
        Message::Account { .. } => ("Account", ""),
        Message::Add { .. } => ("Add", ""),
        Message::Change { .. } => ("Change", ""),
        Message::OrderLayer { .. } => ("OrderLayer", ""),
        Message::Tell { .. } => ("Tell", ""),
        Message::Outside { .. } => ("Outside", ""),
        Message::MainUnreadable { .. } => ("MainUnreadable", ""),
        Message::WorkObservation { .. } => ("WorkObservation", ""),
        Message::Due { .. } => ("Due", ""),
        Message::HostRead { .. } => ("HostRead", ""),
        Message::PullsClosed { .. } => ("PullsClosed", ""),
        Message::PullsAsked { .. } => ("PullsAsked", ""),
        Message::Tick { .. } => ("Tick", ""),
        Message::UsageExpired { .. } => ("UsageExpired", ""),
        Message::UsageObserved { .. } => ("UsageObserved", ""),
        Message::UsageDue { .. } => ("UsageDue", ""),
        Message::UsageRead { .. } => ("UsageRead", ""),
        Message::Look { .. } => ("Look", ""),
        Message::Looked { .. } => ("Looked", ""),
        Message::Answered { .. } => ("Answered", ""),
        Message::Along { .. } => ("Along", ""),
        Message::Machine { .. } => ("Machine", ""),
        Message::MeasurementsRecovered { .. } => ("MeasurementsRecovered", ""),
        Message::MeasurementRecoveryFailed { .. } => ("MeasurementRecoveryFailed", ""),
        Message::CheckoutLeft { .. } => ("CheckoutLeft", ""),
    }
}

/// The name of the kind of this event.
fn event_name(event: &Event) -> &'static str {
    match event {
        Event::Look => "Look",
        Event::WaitWake { .. } => "WaitWake",
        Event::Wrote { .. } => "Wrote",
        Event::WroteForRound { .. } => "WroteForRound",
        Event::AdoptedMain { .. } => "AdoptedMain",
        Event::LetGo { .. } => "LetGo",
        Event::ReleaseExchange { .. } => "ReleaseExchange",
        Event::Paused { .. } => "Paused",
        Event::SlotHeld { .. } => "SlotHeld",
        Event::Followed { .. } => "Followed",
        Event::Unfollowed { .. } => "Unfollowed",
        Event::Cleared { .. } => "Cleared",
        Event::Marked { .. } => "Marked",
        Event::Talked { .. } => "Talked",
        Event::Fyi { .. } => "Fyi",
        Event::AskedInTalk { .. } => "AskedInTalk",
        Event::AnsweredInTalk { .. } => "AnsweredInTalk",
        Event::WithdrewInTalk { .. } => "WithdrewInTalk",
        Event::Resumed => "Resumed",
        Event::Cancelled { .. } => "Cancelled",
        Event::MergedOutside { .. } => "MergedOutside",
        Event::Reopened { .. } => "Reopened",
        Event::EndRound { .. } => "EndRound",
        Event::CancelMeasure { .. } => "CancelMeasure",
        Event::Returned { .. } => "Returned",
        Event::Failed { .. } => "Failed",
        Event::Done { .. } => "Done",
        Event::Verified { .. } => "Verified",
        Event::Brought { .. } => "Brought",
        Event::Queried { .. } => "Queried",
        Event::Held { .. } => "Held",
        Event::Said { .. } => "Said",
        Event::SaidToRound { .. } => "SaidToRound",
        Event::Answer { .. } => "Answer",
        Event::Remarked { .. } => "Remarked",
        Event::Anew { .. } => "Anew",
        Event::Ran { .. } => "Ran",
        Event::Filled { .. } => "Filled",
        Event::Measured { .. } => "Measured",
        Event::LeftBehind { .. } => "LeftBehind",
        Event::SaidSession { .. } => "SaidSession",
        Event::BeganOn { .. } => "BeganOn",
        Event::MainConflicted { .. } => "MainConflicted",
        Event::RestoreKept { .. } => "RestoreKept",
        Event::RestoreCame { .. } => "RestoreCame",
        Event::Pinged { .. } => "Pinged",
        Event::ForkBegan { .. } => "ForkBegan",
        Event::Forked { .. } => "Forked",
        Event::ForkRead { .. } => "ForkRead",
        Event::ForkPaid { .. } => "ForkPaid",
        Event::Pulled { .. } => "Pulled",
        Event::Merged { .. } => "Merged",
        Event::LotChecked { .. } => "LotChecked",
        Event::MergeSent { .. } => "MergeSent",
        Event::WorkflowCancel { .. } => "WorkflowCancel",
        Event::CheckCi { .. } => "CheckCi",
        Event::MergeSettled { .. } => "MergeSettled",
        Event::MergesNotLanded { .. } => "MergesNotLanded",
        Event::Timed { .. } => "Timed",
        Event::ShortOfTime { .. } => "ShortOfTime",
        Event::Released => "Released",
        Event::NotReleased { .. } => "NotReleased",
    }
}

/// The name of the kind of run of the CI.
fn source_name(source: work::Source) -> &'static str {
    match source {
        work::Source::Fast => "Fast",
        work::Source::First => "First",
        work::Source::Full => "Full",
        work::Source::Command => "Command",
        work::Source::Nightly => "Nightly",
        work::Source::Measure => "Measure",
        work::Source::Search => "Search",
        work::Source::MainFull => "MainFull",
        work::Source::Precheck => "Precheck",
    }
}

/// How many entries of the kind an event keeps the work holds, by which a carrier that waits to see the event kept is
/// told that the work kept it: merge requests, workflow cancellations, the heads rounds began on, or restores.
fn kept_count(event: &Event) -> fn(&work::Work) -> usize {
    match event {
        Event::WorkflowCancel { .. } => |work| work.workflow_cancellations.len(),
        Event::CheckCi { .. } => |work| work.check_ci.len(),
        Event::BeganOn { .. } => |work| work.began_on.len(),
        Event::RestoreKept { .. } => |work| work.restores.len(),
        Event::RestoreCame { .. } => |work| work.restored.len(),
        // default: the other event a carrier waits to see kept is the merge request the engine sends.
        _ => |work| work.records.merge_sent.len(),
    }
}

/// What a read runs, given the works and the time of the loop's clock.
type Run = dyn FnOnce(&Driver, Time) + Send;

/// A read of the works as the driver holds them, at the time the loop's clock gives.
pub struct Reader {
    /// The name the compiler gives the function that reads, by which the loop counts what reads take it.
    of: &'static str,
    run: Box<Run>,
}

/// What the owner does to an account: adds it, with what its credential is and the agents' program it is added for,
/// removes it, takes it as the one the agents run under, or marks it open to moves (the engine may take it at a usage
/// limit) or closed to them.
#[derive(Clone, Debug, PartialEq)]
pub enum AccountChange {
    Add {
        kind: AccountKind,
        program: String,
        heard: Option<Heard>,
    },
    Remove,
    Take,
    OpenToMoves {
        open: bool,
    },
    UsageCeiling {
        window: String,
        percent: Option<f64>,
    },
}

/// A change of the running scope, which says which items run ([`Driver::open_item`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScopeAct {
    /// The item and every item of its project it depends on, directly or through items that run, run where they are not
    /// on hold.
    Open(ItemNumber),
    /// The item is closed: what it brought into the scope runs no more unless another open item brings it.
    Close(ItemNumber),
    /// The root of every project is opened: everything runs that is not on hold.
    OpenAll,
    /// Every item is closed: nothing runs.
    CloseAll,
}

/// What the loop takes, one at a time, in the order it came.
pub enum Message {
    BatchLanding {
        work: WorkNumber,
        run: RunId,
        tip: String,
        action: driver::mq::Landing,
        kept: oneshot::Sender<bool>,
    },
    /// Something happened to a work: what came of a round or a call, said by what carried it out.
    Happened {
        work: WorkNumber,
        event: Event,
    },
    /// Something happened to a work that what carries it out waits to see kept before it goes on: answered `true`
    /// once the event is kept with the work, and `false` where the work did not keep it, as where the work refused it
    /// or the store did not take it: such an event is not kept to be given again, for what waits for it does not go on
    /// without it. An answer that never comes, as the loop ends, is no answer that it was kept.
    HappenedAndKept {
        work: WorkNumber,
        event: Event,
        kept: oneshot::Sender<bool>,
    },
    /// A fork of the round of this number of the run, the fork of this number of that round, begins: the loop records
    /// it before the fork's program is started and says so in the reply, or refuses it, saying why, while the engine is
    /// to stop and where the work does not take it or the store does not keep it.
    ForkBegins {
        work: WorkNumber,
        run: RunId,
        round: usize,
        n: usize,
        reading: Option<Box<work::fork_tree::Reading>>,
        /// The work that asked for the fork and pays for it, where that is another than the work forked.
        payer: Option<u64>,
        reply: oneshot::Sender<Result<driver::prices::ForkPrices, ForkFailed>>,
    },
    /// The isolated trial's result, whose caller and project are checked as the result is kept.
    TrialResult {
        work: WorkNumber,
        call: HaltId,
        target: WorkNumber,
        result: String,
    },
    /// The owner, a session or the architect of a project acts on a work.
    Act {
        work: WorkNumber,
        act: Act,
        by: Actor,
        reply: oneshot::Sender<Result<Acted, Refusal>>,
    },
    /// What the engine measured of its own load over a stretch: the loop keeps it with the time its clock gives and how
    /// long it was busy.
    Sampled {
        stretch: sampling::Stretch,
    },
    /// What the engine read of a nightly workflow of a project on main.
    Nightly {
        read: store::NightlyRead,
    },
    /// The steps a run of a nightly workflow measured at commits of main.
    MainReadings {
        run: store::MainReadings,
    },
    /// The tests a whole run of a nightly workflow that lists the project's tests ran.
    NightlyList {
        list: store::NightlyList,
    },
    /// What the watch of a project's main read of its first-parent commits, with the pull requests the host says they came
    /// in by, and of its commits not by the installation's identity; none where the host has no pull requests; or why it
    /// could not.
    MainLine {
        project: String,
        read: Result<Option<driver::main_line::Read>, String>,
    },
    /// The nightly workflows a project's declaration names, as the engine starts and as a declaration it reads again
    /// changes them.
    NightlyDeclared {
        project: String,
        workflows: Vec<String>,
    },
    /// The engine read a project's declaration, as it started or after main moved.
    DeclarationRead {
        read: store::DeclarationReading,
    },
    /// The owner, or a session on their word, opens or closes items in the running scope.
    Scope {
        act: ScopeAct,
        by: Actor,
        reply: oneshot::Sender<Result<Option<driver::Opened>, Refusal>>,
    },
    /// The launch the loop runs for ends, and with it the loop, at once: the signal the program was sent, the fault that
    /// stopped it or the server that ended; `why` says which, in words.
    Ending {
        how: EndHow,
        why: String,
    },
    /// The engine is asked to stop: once what is under way has ended, or, where `at_once`, at once; with what the owner
    /// chose for the works going on when it starts again.
    Stop {
        at_once: bool,
        works: store::OnRestart,
        reply: oneshot::Sender<Result<(), Refusal>>,
    },
    /// The owner has the sessions of works that wait kept warm, or has them kept no longer.
    KeepWarm {
        warm: bool,
        reply: oneshot::Sender<Result<(), Refusal>>,
    },
    /// The owner lets the engine move to another account at a usage limit, or does not.
    SetMovingOn {
        moving: bool,
        reply: oneshot::Sender<Result<(), Refusal>>,
    },
    /// The owner lets the architects answer the questions put to the owner, or does not.
    SetArchitectAnswers {
        answering: bool,
        reply: oneshot::Sender<Result<(), Refusal>>,
    },
    /// The owner saved settings and the engine puts them in force.
    Settings {
        application: Box<Application>,
        reply: oneshot::Sender<Result<(), Refusal>>,
    },
    /// The owner adds, removes or takes the account of this name; one added has its token kept already, and one
    /// removed has its token let go of once this is kept.
    Account {
        name: String,
        change: AccountChange,
        reply: oneshot::Sender<Result<(), Refusal>>,
    },
    /// An item is added, with its work; answered with their numbers, and each item it left with more open children
    /// than the warning.
    Add {
        item: NewItem,
        by: Actor,
        reply: oneshot::Sender<Result<AddedItem, Refusal>>,
    },
    /// Whoever plans the work changes items, for one reason, all of the changes or none: a level is one whoever asks
    /// has checked; the reply says whether each changed its item, and each item they left with more open children
    /// than the warning.
    Change {
        why: String,
        changes: Vec<(ItemNumber, Asked)>,
        by: Actor,
        reply: oneshot::Sender<Result<ItemsChanged, Refusal>>,
    },
    /// Whoever plans the work puts the layer of an item, the items it depends on that have not ended, in this order, for
    /// one reason: the reply says whether each move that makes it changed the order, as `Change` says it of each change,
    /// and each item they left with more open children than the warning.
    OrderLayer {
        why: String,
        item: ItemNumber,
        items: Vec<ItemNumber>,
        by: Actor,
        reply: oneshot::Sender<Result<ItemsChanged, Refusal>>,
    },
    /// The overseer, said by `by`, tells the architect of the project of this name these words, as having read the
    /// project's messages with the overseer up to the one numbered `after`: answered with the number the words took
    /// among them.
    Tell {
        project: String,
        after: u64,
        words: String,
        by: Actor,
        reply: oneshot::Sender<Result<Option<u64>, Refusal>>,
    },
    /// A source outside the works says this now of the project of this name: the head of the project's main branch,
    /// for one.
    Outside {
        project: String,
        source: String,
        content: String,
    },
    /// The watch of the main branch of the project of this name could not read its head, for this reason: the driver
    /// keeps it, with since when, until a head is said ([`Message::Outside`]), for the owner's page to say.
    MainUnreadable {
        project: String,
        why: String,
    },
    /// An observation from the carrier about an act that can finish even though it met a problem.
    WorkObservation {
        /// A sender waiting for confirmation may repeat the same words after a stop.
        kept: Option<oneshot::Sender<()>>,
        work: WorkNumber,
        title: String,
        text: String,
    },
    /// An update of a checkout of the project left something to be said.
    CheckoutLeft {
        project: String,
        left: store::CheckoutLeft,
    },
    /// The works are read, as the driver holds them now.
    Read(Reader),
    /// The time of the engine's wait, this halt of this work, has come.
    Due {
        work: WorkNumber,
        halt: HaltId,
    },
    /// The host of the project of the work that made this call of the tool [`LOOK`] was read for its views, which the
    /// loop works out now, as `input` asks: their result brought in what the engine's records do not hold, and is kept.
    HostRead {
        work: WorkNumber,
        call: HaltId,
        input: String,
        read: HostRead,
    },
    /// The host of the project of a batch of the tool `act` that closes pull requests said what came of each close, in
    /// the order the batch asked them: the loop answers the call that asked for the batch.
    PullsClosed {
        work: WorkNumber,
        call: HaltId,
        said: Vec<PullClosedSaid>,
    },
    /// The host of the project of a batch of the tool `act` that ends items as merged outside the engine said of each
    /// pull request whether it is merged: the loop takes the call's todo up again and makes the batch.
    PullsAsked {
        todo: Todo,
        said: MergedSaid,
    },
    /// The time the driver asked to be told has come; where it asked for a check of the outside of the agents' rounds,
    /// the check heard this, under the account of this name, the one in use as it was taken, and where it asked for a
    /// look at the network to the acts' host, the look found it reached or not.
    Tick {
        wake: Wake,
        heard: Option<Heard>,
        under: Option<String>,
        addition: Option<usize>,
        host_reached: Option<bool>,
    },
    /// An account's reading or provider restriction has expired.
    UsageExpired {
        at: Time,
    },
    /// Ordered observations of the account used by a carrier.
    UsageObserved {
        account: String,
        addition: Option<usize>,
        observations: Vec<(Time, Said)>,
    },
    /// A call of a try of a round, or of a fork, was made under the account of this name, whose program says nothing of
    /// the usage in its stream: the loop reads the usage by the program's own start where it was last heard of long
    /// enough ago, and none is under way.
    UsageDue {
        account: String,
    },
    /// What the program's own read of the usage of the account of this name found: the usage, or why it could not be
    /// read, none where the program has no such read for it.
    UsageRead {
        account: String,
        addition: Option<usize>,
        at: Time,
        read: ProgramRead,
    },
    /// The owner opens the accounts: a look is taken under each whose usage was last heard of long enough ago, and the
    /// reply names them.
    Look {
        reply: oneshot::Sender<Result<Vec<String>, Refusal>>,
    },
    /// A look under the account of this name, which began at `began`, heard this.
    Looked {
        account: String,
        addition: Option<usize>,
        began: Time,
        heard: Heard,
    },
    /// The service the round under way of this run reaches answered it: the agents' service an agent's round, with a
    /// message that is no error, or the host an act, at a request of it that the host answered without an error.
    Answered {
        work: WorkNumber,
        run: RunId,
    },
    /// What carries out a round or a call of this work says where it stands now, or that it no longer says so.
    Along {
        work: WorkNumber,
        under: Under,
        along: Option<Along>,
        /// The work's pause number when this visit to the measurement queue began.
        measurement_pause: Option<u64>,
    },
    /// What a wait of this work says of the machine whose runner label this is, which the projects' CI runs on.
    Machine {
        work: WorkNumber,
        machine: String,
        seen: driver::load::Seen,
    },
    MeasurementsRecovered(Vec<store::Recovery>),
    MeasurementRecoveryFailed {
        recovery: store::Recovery,
        why: String,
    },
}

/// What the owner, or the architect, does to a work.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Act {
    /// Writes a block people write.
    Write {
        block: BlockId,
        content: String,
        value: Option<String>,
        /// The reason given for the text written: kept with who wrote it.
        why: Option<String>,
    },
    /// Lets the cell go on at its limit: the work waits at the cell for the owner past the cell's limit. Any other cell
    /// is refused.
    LetGo { cell: CellId },
    /// Release one exchange at its first withheld input.
    ReleaseExchange { wait: decide::ExchangeWait },
    /// Lets the run that reached its limit go on, as the engine's own result of this halt: [`GO_ON`].
    GoOn { halt: HaltId },
    /// Lets the work on again from the engine's pause, as after a round that failed, saying why where a reason is
    /// given: kept with who let it on. The owner's own letting on from the page gives none.
    Resume { why: Option<String> },
    /// Cancels the work's item, for this reason where one is given.
    Cancel { why: Option<String> },
    /// Ends the agent's round of the work that is under way, to have the run given it again, for this reason: the
    /// owner's act, or the overseer's for them.
    EndRound { why: String },
    /// Cancels a measurement of a call of the tool that runs the project's tests, by its name, or, where the call
    /// names it more than once, by its place among those it names too, for this reason: the owner's act, or the
    /// overseer's for them.
    CancelMeasure {
        call: HaltId,
        name: String,
        place: Option<usize>,
        why: String,
    },
    /// Says these words to a cell of the work's flow, or to a line of it: to the cell the engine chooses.
    Say { to: engine::spoken::To, words: String },
    /// Answers this version of a question, by its number among the versions of its cell's questions, taking this
    /// option, counted from one, with why where whoever answers gives a reason.
    Answer {
        question: String,
        version: u64,
        option: u64,
        /// The reason a session that answers for the owner gives; the owner's own answer has none.
        why: Option<String>,
    },
    /// Chooses the option of this question in the item's talk: the owner's, or the overseer's for them, with why.
    AnswerItemQuestion {
        message: u64,
        version: u64,
        option: u64,
        why: Option<String>,
    },
    /// Writes the architect's remark on this version of a question, by its number among the versions of its cell's
    /// questions, for the owner to read with it.
    Remark {
        question: String,
        version: u64,
        text: String,
    },
    /// Follows the work's item, for this reason where one is given; one followed already is left as it is.
    Follow { why: Option<String> },
    /// Stops following the work's item, for this reason where one is given.
    Unfollow { why: Option<String> },
    /// Clears what is new in the sections of the work's item's card: all that was written up to this place is read. A
    /// place the work has not reached is refused.
    Clear { upto: u64 },
    /// Marks a message of the work's item's conversation read or unread. An item not followed, and a message the work
    /// does not have, are refused.
    Mark { of: decide::Heard, read: bool },
    /// Says this in the work's item's talk, as the owner or the architect, as having read it up to the message numbered
    /// `after` (none, 0).
    Talk {
        to: work::talk::Who,
        after: u64,
        text: String,
    },
}

/// An item added: its number, its work's, and each item the add left with more open children than the warning.
pub type AddedItem = (ItemNumber, WorkNumber, Vec<Crowded>);

/// Changes asked together and made: whether each changed its item, and each item they left with more open children
/// than the warning.
pub type ItemsChanged = (Vec<bool>, Vec<Crowded>, Vec<String>);

/// What came of an act the loop took: of one that says the owner's words, the cell the engine gave them to; of a
/// cancel, each item it left with more open children than the warning; of one that says something in the item's talk,
/// the number the message took there.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Acted {
    pub reached: Option<CellId>,
    pub crowded: Vec<Crowded>,
    /// What is said of each item whose main dependency the act moved, a sentence each ([`moved_mains`]).
    pub moved: Vec<String>,
    pub said: Option<u64>,
    /// Where words said wait because the work is held back, by the cell its walk holds it at.
    pub held_at: Option<CellId>,
}

/// Each project whose main is red, with since when, and each whose main could not be read, with since when: what the
/// System view's Now part says of the mains, which whoever listens is told of where it changed.
type Mains = (Vec<(String, u64)>, Vec<(String, u64)>);

/// The mains the driver says are red or could not be read now ([`Mains`]).
fn mains_of(driver: &Driver) -> Mains {
    let red = (driver.red_main().into_iter()).map(|red| (red.project, red.since.0));
    let unreadable = (driver.unreadable_main().into_iter()).map(|main| (main.project, main.since.0));
    (red.collect(), unreadable.collect())
}

/// Something happened: these works grew, an item was added where `items`, the copies of the database changed where
/// `copies`, the accounts, their usage or their usage limits changed where `accounts`, and what an agent's round under
/// way has come to changed where `going`, and what the engine read of a project's nightly workflows changed where
/// `nightly`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Changed {
    pub works: Vec<WorkNumber>,
    pub items: bool,
    pub copies: bool,
    pub accounts: bool,
    /// The observations changed: one was added or changed.
    pub observations: bool,
    /// What the agents' rounds under way have come to so far changed, which no record of a work holds: only the
    /// reading of it is told, and no work grew.
    pub going: bool,
    /// What the engine read of a project's nightly workflows on main changed: a reading differed from the one before.
    pub nightly: bool,
    /// Which projects' mains are red or could not be read, or since when, changed from what the last notice that said
    /// so was told.
    pub main: bool,
}

impl Changed {
    /// Whether it says only that what the agents' rounds under way have come to changed: it names no work and sets no
    /// other flag, since no record of a work holds it. What reads a work, an item, the copies, the accounts or the
    /// observations has nothing to read again for it.
    pub fn only_going(&self) -> bool {
        self.going
            && self.works.is_empty()
            && !self.items
            && !self.copies
            && !self.accounts
            && !self.observations
            && !self.nightly
    }
}

/// What stops the loop. Started again, the process goes on from the store.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Fault {
    /// The driver stopped.
    Driver(driver::Fault),
    /// The clock could not be read, in its own words.
    Clock(String),
    /// What was said to have come of something to be done, by its carrier or by the loop itself, was of a work the
    /// driver has none of, or for another reason that is not the work's. What a work refuses is no fault of the loop:
    /// the engine pauses that work alone.
    Answer { work: WorkNumber, failed: Failed },
    /// The driver returned from a recovery step with no new charge for the fork.
    ForkEndNotKept {
        work: WorkNumber,
        run: RunId,
        round: usize,
        n: usize,
    },
    /// The driver gave something to be done that names what its work does not hold.
    Stray { todo: Todo, missing: Missing },
}

/// What a todo names that its work does not hold.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Missing {
    Work,
    Flow(String),
    Cell(CellId),
    Run(decide::RunId),
    /// What the round under way of the run was given.
    Given(decide::RunId),
    Halt(HaltId),
    /// The records of the work, which ended, for this reason, a clause.
    Records(String),
}

/// Why what was asked of the loop was not done.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// The driver did not do it.
    Failed(Failed),
    /// The item question is for the owner, or the overseer for them, to answer.
    ItemAnswerNeedsOwner,
    /// The overseer answers an item question only with why.
    ItemAnswerNeedsWhy,
    /// The question's answer may start the item, which the owner alone decides.
    ItemAnswerStartsTheItem,
    /// A round is ended by the owner, or the overseer for them.
    EndRoundNeedsOwner,
    /// A round is ended only with why.
    EndRoundNeedsWhy,
    /// The work has no round of an agent under way, the only kind ended: an act of the engine's own, a check or a merge,
    /// is not.
    NoAgentRound(WorkNumber),
    /// A measurement is cancelled by the owner, or the overseer for them.
    CancelMeasureNeedsOwner,
    /// A measurement is cancelled only with why.
    CancelMeasureNeedsWhy,
    /// The work has no call of the tests under way that measures the named measurement at the place given: what the
    /// call measures, each with its place and inputs, where the call is under way.
    NoMeasurement(HaltId, Vec<String>),
    /// The call names the measurement more than once: each with its place and inputs.
    SeveralMeasurements(Vec<String>),
    /// The measurement came to its end, so there is nothing left of it to cancel.
    MeasurementEnded,
    /// The call is no run at its limit, which is all the owner lets go on.
    NotAtItsLimit(HaltId),
    /// The token of an account to be added was not kept, or the login of one did not pass its check, for this reason, in
    /// words: no account was added.
    NotKept(String),
    /// No token can be kept or given, for this reason, as what keeps the tokens says ([`Tokens::closed`]): no account
    /// is added or taken.
    Closed(String),
    /// The work is held at fault: nothing more is decided of it, and what was to happen to it was not kept.
    AtFault(WorkNumber),
    /// The words told a project's architect are this many bytes, more than the most one `tell` takes, the bound of
    /// what its architect is given of each entry of what it is told: nothing was told.
    TooLong { bytes: usize, most: usize },
    /// Changes were asked, `asked` of them together, and each of these ends an item as merged outside the engine by a
    /// pull request that the host of the item's project does not say is merged into its main: none of the changes was
    /// made.
    PullNotMerged { asked: usize, refused: Vec<PullNotMerged> },
    /// The settings were not put in force, for this reason, in words: nothing was changed.
    Settings(String),
    /// The loop has ended.
    Gone,
}

/// A change that ends an item as merged outside the engine, refused for its pull request: the place it was given at
/// among the changes asked together, the first being 0, the item, the pull request, and why.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PullNotMerged {
    pub at: usize,
    pub item: ItemNumber,
    pub pull: u64,
    pub why: PullNot,
}

/// Why a pull request is not taken as merged.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PullNot {
    /// The item belongs to no project, so there is no host to ask.
    NoProject,
    /// The host says it is not merged into the project's main, in its words.
    NotMerged(String),
    /// The host could not say, for this reason. Where it only could not answer for now, `after` is in how many seconds it
    /// may be asked again; where no wait mends it, none.
    Unasked { why: String, after: Option<u64> },
}

/// A batch of the tool `act` that waits for the host to say whether its pull requests are merged.
#[derive(Default)]
struct MergedAsked {
    /// What the host said; none until it has.
    said: Option<MergedSaid>,
    /// The work's other calls handed out meanwhile, which are carried out after the batch, so that their reads see what
    /// it made.
    behind: Vec<Todo>,
}

/// Asks the host of each pull request's project, all at once, whether it is merged into the project's main, and gives
/// each that is not taken as merged by the key it came with, and why. One of no project is not asked about.
async fn unmerged<K: Send + 'static>(
    carriers: &Arc<Carriers>,
    now: Time,
    pulls: Vec<(K, Option<String>, u64)>,
) -> Vec<(K, PullNot)> {
    let mut refused = Vec::new();
    let mut asked = Vec::new();
    for (key, project, pull) in pulls {
        match project {
            None => refused.push((key, PullNot::NoProject)),
            Some(project) => {
                let carriers = carriers.clone();
                asked.push((
                    key,
                    tokio::spawn(async move { carriers.pull_merged(&project, pull).await }),
                ));
            }
        }
    }
    for (key, said) in asked {
        let said = said.await.unwrap_or_else(|e| {
            Err(PullUnasked {
                why: format!("it could not be asked: {e}"),
                hindrance: None,
            })
        });
        let why = match said {
            Ok(PullMerged::Merged) => continue,
            Ok(PullMerged::NotMerged(why)) => PullNot::NotMerged(why),
            Err(PullUnasked { why, hindrance }) => PullNot::Unasked {
                why,
                after: ask_again_in(hindrance, now),
            },
        };
        refused.push((key, why));
    }
    refused
}

/// How long to wait before asking a host again, in seconds, where it could only not answer for now: as it said, which is
/// in this many seconds or at a time of the clock, and a minute where it did not say; at least a second. None where no
/// wait mends the failure.
fn ask_again_in(hindrance: Option<decide::Hindrance>, now: Time) -> Option<u64> {
    let hindrance = hindrance?;
    Some(match hindrance.retry {
        Some(decide::Retry::In(seconds)) => seconds.max(1),
        Some(decide::Retry::At(at)) => at.saturating_sub(now.0 / 1000).max(1),
        None => ASK_AGAIN,
    })
}

/// How many seconds to wait before asking a host again that could not answer for now and did not say when to.
const ASK_AGAIN: u64 = 60;

/// The loop's channel, from which it takes what happens.
pub struct Inbox(mpsc::UnboundedReceiver<Message>);

impl Inbox {
    /// The next thing to take, once it has come.
    pub async fn recv(&mut self) -> Option<Message> {
        self.0.recv().await
    }
}

/// What whoever watches a project's main and reads its declaration tells the loop: [`Handle`] does, and a test of what is
/// told is given what records it.
pub trait ToTheLoop: Send + Sync + 'static {
    /// The engine read the project's declaration, for the loop to keep.
    fn declaration_read(&self, read: store::DeclarationReading);
    /// The nightly workflows the project's declaration names now.
    fn nightly_declared(&self, project: &str, workflows: Vec<String>);
    /// What the project's main says now, as the source [`driver::MAIN`].
    fn main_said(&self, project: &str, content: &str);
    /// The watch could not read the head of the project's main.
    fn main_unreadable(&self, project: &str, why: &str);
    /// An update of a checkout of the project left something to be said, which the loop says once in an observation.
    fn checkout_left(&self, project: &str, left: store::CheckoutLeft);
    fn work_observation(&self, work: store::WorkNumber, title: String, text: String) -> oneshot::Receiver<()>;
}

impl ToTheLoop for Handle {
    fn declaration_read(&self, read: store::DeclarationReading) {
        Handle::declaration_read(self, read);
    }

    fn nightly_declared(&self, project: &str, workflows: Vec<String>) {
        Handle::nightly_declared(self, project, workflows);
    }

    fn main_said(&self, project: &str, content: &str) {
        self.outside(project, driver::MAIN, content);
    }

    fn main_unreadable(&self, project: &str, why: &str) {
        Handle::main_unreadable(self, project, why);
    }

    fn checkout_left(&self, project: &str, left: store::CheckoutLeft) {
        Handle::checkout_left(self, project, left);
    }

    fn work_observation(&self, work: store::WorkNumber, title: String, text: String) -> oneshot::Receiver<()> {
        let (kept, answer) = oneshot::channel();
        // default: a closed loop drops the sender, so the answer never comes and the observation stays due.
        let _ = self.to.send(Message::WorkObservation {
            work,
            title,
            text,
            kept: Some(kept),
        });
        answer
    }
}

/// The way to the loop for whoever is not the loop: the pages and the commands.
#[derive(Clone)]
pub struct Handle {
    pub builders: Arc<machine::Monitor>,
    to: mpsc::UnboundedSender<Message>,
    changed: broadcast::Sender<Changed>,
    /// Shared with the loop so each handle can read what the carriers kept without copying their settings and words.
    carriers: Arc<Carriers>,
    /// One account added at a time: a token is kept under a name only once no account of that name is found added.
    adding: Arc<tokio::sync::Mutex<()>>,
}

/// Whether settings may be put in force with the account in use and the works that have not ended: none where they
/// may, else why not, in words ([`Application::check`]).
pub type Check = Box<dyn FnOnce(&Judging) -> Result<(), String> + Send>;

/// Settings to put in force while the engine runs ([`Handle::apply_settings`]).
pub struct Application {
    /// The text of the settings, which the store keeps with the moment they were put in force.
    pub text: String,
    /// Whether the settings may be put in force with the account in use and these works not ended: none where they do,
    /// else why not, in words. It runs on the loop, with them as the loop holds them, so that no work begins and no
    /// account is taken between the check and the settings taking effect.
    pub check: Check,
    /// Puts the settings in force in every carrier and every page, and gives what the loop and the driver hold of them.
    /// It runs on the loop, after the check passed and before the driver takes the settings, and so is one step with
    /// them: no round or request sees some of them in force and some not.
    pub commit: Box<dyn FnOnce() -> Settled + Send>,
}

/// What the loop and the driver hold of settings put in force ([`Application::commit`]).
pub struct Settled {
    /// What the settings give the sessions and the keep-warm pings.
    pub policy: Option<driver::Policy>,
    /// How many rounds of agents of each project the settings name its works may have under way at once.
    pub slots: BTreeMap<String, usize>,
    /// How many open children an act may leave an item with.
    pub children: Option<Children>,
    /// The level of an item on a flow whose items stand at a root.
    pub root_level: Option<String>,
    /// What the address of a run of CI begins with, of each project whose host has a page for its runs.
    pub run_pages: BTreeMap<String, String>,
    /// The project the observations the engine adds of its own are of.
    pub engine_project: String,
    /// The look at the network to the host the acts reach; none where no network reaches it.
    pub host: Option<Arc<dyn Network>>,
    /// The levels the tool `act` checks a level and a title against.
    pub levels: Levels,
}

/// An account added: where its token met its usage limit as it was checked, when the limit resets, where that was
/// said.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AccountAdded {
    pub at_limit: bool,
    pub resets: Option<Time>,
}

impl Service {
    /// Opens the driver on the store with these flows, hands out everything that is to be done, and gives the loop
    /// with its channel.
    pub fn open(
        store: Box<dyn Storage + Send>,
        flows: Vec<Compiled>,
        carriers: Carriers,
        clock: Arc<dyn Clock>,
        launch: Launch,
    ) -> Result<(Service, Inbox), Fault> {
        Service::open_with(store, flows, carriers, clock, launch, None)
    }

    /// [`Service::open`], keeping of each work that ended what `pages` works out of it for whoever shows the works
    /// ([`Driver::open_with`]).
    pub fn open_with(
        store: Box<dyn Storage + Send>,
        flows: Vec<Compiled>,
        carriers: Carriers,
        clock: Arc<dyn Clock>,
        launch: Launch,
        pages: Option<driver::PageOf>,
    ) -> Result<(Service, Inbox), Fault> {
        let now = clock.now().map_err(Fault::Clock)?;
        let by_name = (flows.iter())
            .map(|flow| (flow.name.clone(), Arc::new(flow.clone())))
            .collect();
        let policy = carriers.agents.policy();
        let slots = carriers.slots.clone();
        let (mut driver, todos) =
            Driver::open_with(store, flows, slots, policy, now, launch, pages).map_err(Fault::Driver)?;
        engine_log::say!("{}", driver.texts_left());
        if let Some(children) = carriers.children {
            driver.hold_children(children);
        }
        if let Some(level) = carriers.root_level.clone() {
            driver.hold_root_level(level);
        }
        driver.hold_run_pages(carriers.run_pages.clone());
        // What the engine could not hold of a work's records as it started is told the architect beside the others.
        // From here a failure of opening ends the launch the driver kept as a fault, as one of the driver's own does.
        let observed = match driver.note_unreadable(now, &carriers.engine_project) {
            Ok(observed) => observed,
            Err(fault) => {
                let fault = Fault::Driver(fault);
                end_launch_as_fault(&mut driver, now, fault.to_string());
                return Err(fault);
            }
        };
        // The tokens of the accounts removed are let go of until they are, a removal before a stop among them.
        if let Some(failed) = let_go_of(&*carriers.tokens, &driver.accounts().removed()) {
            engine_log::say!("The tokens of accounts removed could not be let go of, and are tried again: {failed}");
        }
        let (to, inbox) = mpsc::unbounded_channel();
        let (changed, _) = broadcast::channel(CHANGES);
        let limits = driver.limits();
        let mains = mains_of(&driver);
        let mut service = Service {
            driver,
            flows: by_name,
            carriers: Arc::new(carriers),
            clock,
            stopwatch: Arc::new(RuntimeStopwatch::new()),
            busy: Busy::default(),
            builders: Arc::default(),
            to,
            changed,
            wake: None,
            usage_wake: None,
            pinging: BTreeMap::new(),
            held_back: BTreeMap::new(),
            waiting_calls: BTreeMap::new(),
            held_events: BTreeMap::new(),
            observed,
            acted: false,
            adding: Arc::default(),
            limits,
            mains,
            main_looked: false,
            forking: Arc::default(),
            closing: BTreeSet::new(),
            merged_asked: BTreeMap::new(),
            measurements: BTreeMap::new(),
            measurement_publication: Arc::default(),
        };
        if let Err(fault) = service.recover_measurements().and_then(|()| service.hand(now, todos)) {
            end_launch_as_fault(&mut service.driver, now, fault.to_string());
            return Err(fault);
        }
        // The pull requests of a batch kept before the stop are closed now: the host finds closed those it closed.
        if let Err(fault) = service.close_pulls() {
            end_launch_as_fault(&mut service.driver, now, fault.to_string());
            return Err(fault);
        }
        service.set_wake();
        Ok((service, Inbox(inbox)))
    }

    fn recover_measurements(&mut self) -> Result<(), Fault> {
        let saved: BTreeMap<_, _> = self
            .driver
            .measurement_recoveries()
            .map_err(Fault::Driver)?
            .into_iter()
            .map(|recovery| (recovery.target.clone(), recovery))
            .collect();
        let mut outstanding = saved.clone();
        let calls: Vec<_> = self
            .driver
            .unsettled()
            .flat_map(|kept| {
                kept.work.records.open_halts().into_iter().filter_map(move |halted| {
                    let project = kept.item.project.as_deref()?;
                    let Halt::Asked(Ask::Tool { name, input }) = kept.work.halts.get(&halted.halt)? else {
                        return None;
                    };
                    (name == driver::timed::RUN_TESTS).then(|| {
                        (
                            kept.head.number,
                            halted.halt,
                            project.to_string(),
                            input.clone(),
                            kept.work.time_of(halted.at),
                        )
                    })
                })
            })
            .collect();
        for (work, halt, project, input, since) in calls {
            let turns = self.driver.measurement_turns(work, halt).map_err(Fault::Driver)?;
            let call = RecoveryCall {
                work,
                halt,
                project: &project,
                input: &input,
                since,
                turns: &turns.unfinished,
            };
            for recovery in self.carriers.tools.measurement_recovery(&call) {
                outstanding
                    .entry(recovery.target.clone())
                    .and_modify(|saved| {
                        if recovery.since < saved.since {
                            *saved = recovery.clone();
                        }
                    })
                    .or_insert(recovery);
            }
        }
        let added: Vec<_> = outstanding
            .iter()
            .filter(|(target, recovery)| saved.get(*target) != Some(*recovery))
            .map(|(_, recovery)| recovery.clone())
            .collect();
        self.driver
            .keep_measurement_recoveries(&added, false)
            .map_err(Fault::Driver)?;
        if !outstanding.is_empty() {
            let recoveries = outstanding.into_values().collect();
            self.carriers
                .tools
                .recover_measurements(recoveries, RecoveryReply::new(self.to.clone()));
        }
        Ok(())
    }

    /// The way to the loop.
    pub fn handle(&self) -> Handle {
        Handle {
            builders: self.builders.clone(),
            to: self.to.clone(),
            changed: self.changed.clone(),
            carriers: self.carriers.clone(),
            adding: self.adding.clone(),
        }
    }

    /// The driver, as it is between two things the loop takes.
    pub fn driver(&self) -> &Driver {
        &self.driver
    }

    /// Takes what comes, in order, until something stops the loop, or the stop the engine was asked for lets it end:
    /// at once where it was asked to stop at once, else once nothing is under way and the end of what was is kept
    /// ([`Driver::may_end`]). Before it takes anything, it looks under every account ([`Service::take_looks`]). It gives
    /// how the launch ended, as it kept it.
    pub async fn run(mut self, mut inbox: Inbox) -> Result<EndHow, Fault> {
        if let Err(fault) = self.recover_forks().await {
            self.fail_launch(fault.to_string());
            return Err(fault);
        }
        // The accounts' current usage is kept in memory only (crate `driver`, module `usage`), so the engine
        // knows nothing of any account's as it starts. It looks under every account at once, as the owner's opening of
        // the accounts does: the owner's page, the architect's `look` and the commands then have the usage of each, and
        // whether it can run, a look's time after the start, whether or not a call is made under it.
        if let Err(fault) = self.now().map(|now| self.take_looks(now)) {
            self.fail_launch(fault.to_string());
            return Err(fault);
        }
        while let Some(message) = inbox.recv().await {
            let ending = match &message {
                Message::Ending { how, .. } => Some(*how),
                _ => None,
            };
            if let Err(fault) = self.take(message) {
                self.fail_launch(fault.to_string());
                return Err(fault);
            }
            if let Some(how) = ending {
                return Ok(how);
            }
            if let Some(stop) = self.driver.stopping()
                && self.driver.may_end()
            {
                let why = match stop.at_once {
                    true => "the owner asked the engine to stop at once",
                    false => "the owner asked the engine to stop once what was under way had ended",
                };
                let now = self.now()?;
                (self.driver.end_launch(now, EndHow::Stopped, why.to_string()))
                    .map_err(|e| Fault::Driver(driver::Fault::Store(e)))?;
                return Ok(EndHow::Stopped);
            }
        }
        unreachable!("the loop holds a way into its own channel, which therefore never closes")
    }

    /// Keeps that the launch ended as a fault, for this reason, where the store can still keep it; where it cannot, the
    /// fault the process gives is what is left to say. It is what a process that fails after the loop was opened and
    /// before it was run says, as the loop says it for its own fault.
    pub fn fail_launch(&mut self, why: String) {
        // default: a clock that fails cannot time the end, and the fault given is what is left to say.
        if let Ok(now) = self.now() {
            end_launch_as_fault(&mut self.driver, now, why);
        }
    }

    /// Records what each fork took that began and was not recorded as ended ([`work::unended_forks`]): the process of
    /// the engine that began it ended first, and nothing of this process has begun one yet, so every such fork is one
    /// of an earlier process. What it took is what the carrier says its kept stream does; not known where that cannot
    /// be read. Each charge must be durable before the next fork is recovered, since an end closes the earliest
    /// outstanding start of its round.
    pub async fn recover_forks(&mut self) -> Result<(), Fault> {
        for fork in self.driver.take_fork_recovery() {
            let (number, run, round, n) = (fork.work, fork.start.run, fork.start.round, fork.start.n);
            let left = ForkLeft {
                work: number,
                program: fork.program,
                prices: fork.prices,
                run,
                round,
                n,
                next_file: fork.next_file,
                reading: fork.start.reading,
            };
            let payer = fork.start.payer;
            let ForkRecovery { took, reading, on } = self.carriers.agents.recover_fork(left).await;
            let now = self.now()?;
            // A work that cannot be read stops the start, as a charge that is not kept does: the charge must be kept
            // before the next fork's. A work with an open fork is held whole, so none is expected here.
            let first_new = (self.driver.work_or_why(number))
                .map_err(|failed| answer(number, failed))?
                .work
                .forked
                .len();
            let not_kept = || Fault::ForkEndNotKept {
                work: number,
                run,
                round,
                n,
            };
            let event = fork_end(run, round, took, reading.clone(), payer, on);
            let given = match self.driver.happened(now, number, event.clone()) {
                given @ (Ok(_) | Err(Failed::Refused { .. })) => given,
                Err(failed) => return Err(answer(number, failed)),
            };
            // The driver can return success after reloading the work, or a refusal from updating it after the save.
            // In either case its work reflects the durable records. Check for this charge before handling the reply.
            let saved = self
                .driver
                .work(number)
                .and_then(|kept| kept.work.forked.get(first_new));
            if !saved.is_some_and(|fork| {
                (fork.run, fork.round, fork.took, fork.reading.as_deref()) == (run, round, took, reading.as_ref())
            }) {
                return Err(match given {
                    Ok(_) => not_kept(),
                    Err(failed) => answer(number, failed),
                });
            }
            let todos = self.carried(now, number, &Source::of_carrier(&event), event, given)?;
            self.hand(now, todos)?;
        }
        Ok(())
    }

    /// Takes one thing as [`Service::take_it`] does, and counts how long it took.
    pub fn take(&mut self, message: Message) -> Result<(), Fault> {
        // Named before it is handled, as handling it can end the wait that says which tool a result is of.
        let (first, second) = thing_of(&self.driver, &message);
        let kind = self.busy.kind(first, second);
        let began = self.stopwatch.nanos();
        let taken = self.take_it(message);
        self.driver.rest();
        // A read told whoever asked it; of what a change or a step of the engine met, the settling after it included,
        // the log is told.
        for (work, fault) in self.driver.take_unread() {
            let why = words::failed_words(&Failed::Unreadable { work, fault });
            engine_log::say!("What was taken went on without a work: {why}.");
        }
        self.busy.add(kind, self.stopwatch.nanos().saturating_sub(began));
        taken
    }

    /// The loop takes this stopwatch to tell how long it was busy, in place of the runtime's own.
    pub fn set_stopwatch(&mut self, stopwatch: Arc<dyn Stopwatch>) {
        self.stopwatch = stopwatch;
    }

    /// Takes one thing: gives it to the driver, hands out what is to be done, and tells whoever listens what changed.
    fn take_it(&mut self, message: Message) -> Result<(), Fault> {
        let before = self.driver.growth();
        // A keep-warm ping begins without a work record. The bar counts its item until the ping ends.
        let pinging = self.pinging.len();
        let mut items = false;
        let mut accounts = false;
        // Whether the rounds the service answered changed, which the usage limits that stand are worked out from.
        let mut answered = false;
        // Whether the engine's own state changed, which no record of a work holds.
        let mut engine = false;
        if !matches!(message, Message::Read(_)) {
            self.driver.took();
        }
        match message {
            Message::Read(reader) => {
                let now = self.now()?;
                (reader.run)(&self.driver, now);
                return Ok(());
            }
            Message::Happened { work, event } => {
                let now = self.now()?;
                let pinged = match &event {
                    Event::Pinged { line, .. } => Some(line.clone()),
                    _ => None,
                };
                // A run of the fast workflow that said the seconds of its steps may show a step became slower.
                let steps = matches!(&event, Event::Timed { reading }
                    if reading.source.of_fast_workflow() && !reading.steps.is_empty());
                // A fast request that gave the times of its jobs may be slow for its project, or may make the project's
                // fast jobs take more of the machine in an hour than they usually do.
                let jobs = matches!(&event, Event::Timed { reading }
                    if driver::requests::is_request(reading) && !reading.jobs.is_empty());
                // A slice of a measurement that failed may make a step fail for a second work.
                let measured = matches!(&event, Event::Timed { reading } if reading.source == work::Source::Measure);
                let mut todos = self.give_event(now, work, event)?;
                if measured {
                    let said = (self.driver)
                        .note_machine_faults(now, &self.carriers.engine_project, work)
                        .map_err(Fault::Driver)?;
                    self.observed |= said > 0;
                }
                if steps {
                    let said = (self.driver)
                        .note_slow_steps(now, &self.carriers.engine_project, work)
                        .map_err(Fault::Driver)?;
                    // The observations changed, which whoever listens is told as with any the engine adds.
                    self.observed |= said > 0;
                }
                if jobs {
                    let said = (self.driver)
                        .note_fast_load(now, &self.carriers.engine_project, work)
                        .map_err(Fault::Driver)?;
                    self.observed |= said > 0;
                }
                // What was held back for the work's pings goes on once nothing holds it back.
                if let Some(line) = &pinged
                    && let Some(pinging) = self.pinging.get_mut(&work)
                {
                    todos.extend(pinging.ended(line));
                    if pinging.lines.is_empty() {
                        self.pinging.remove(&work);
                    }
                }
                self.hand(now, todos)?;
            }
            Message::BatchLanding {
                work,
                run,
                tip,
                action,
                kept,
            } => {
                let now = self.now()?;
                let (ok, todos) = self
                    .driver
                    .batch_landing(now, work, run, &tip, action)
                    .map_err(Fault::Driver)?;
                // default: the carrier may already have stopped waiting.
                let _ = kept.send(ok);
                self.hand(now, todos)?;
            }
            Message::HappenedAndKept { work, event, kept } => {
                let now = self.now()?;
                let todos = if matches!(event, Event::ForkRead { .. }) {
                    self.give_trial_end(now, work, event, kept)?
                } else {
                    let count = kept_count(&event);
                    let (said, todos) = self.give_event_asked_if_kept(now, work, event, count)?;
                    // default: The asker has gone where its channel is closed.
                    let _ = kept.send(said);
                    todos
                };
                self.hand(now, todos)?;
            }
            Message::TrialResult {
                work,
                call,
                target,
                result,
            } => {
                let now = self.now()?;
                let todos = self.give_trial_result(now, work, call, target, result)?;
                self.hand(now, todos)?;
            }
            Message::ForkBegins {
                work,
                run,
                round,
                n,
                reading,
                payer,
                reply,
            } => {
                // No fork begins once the engine is to stop: what it would take may go unrecorded.
                if self.driver.stopping().is_some() {
                    // default: the asker of the reply has stopped waiting, so there is no one to give it to.
                    let _ = reply.send(Err(ForkFailed::before_start(
                        "The engine is to stop: no fork begins.",
                        ForkPreparation::EngineStopping,
                    )));
                    return Ok(());
                }
                let now = self.now()?;
                // The work refuses a beginning of a round it never had, and the store may not keep one: the carrier is
                // told only what the work holds, so that no program starts whose cost no record would hold. What the
                // store did not keep is not held to be given again, since no fork begins, and a fork asked after it
                // takes its number.
                let program = reading.as_ref().map(|reading| reading.program.clone());
                let began = Event::ForkBegan {
                    run,
                    round,
                    n,
                    reading,
                    payer,
                };
                let (begun, todos) = self.give_event_asked_if_kept(now, work, began, |work| work.fork_began.len())?;
                let said = match (begun, program) {
                    (true, Some(program)) => Ok(self
                        .driver
                        .tally(work)
                        .map(|tally| tally.fork_prices(&program))
                        // default: without a tally there are no known price reports for the trial.
                        .unwrap_or_default()),
                    (true, None) => Ok(self.driver.fork_prices(work, run, round)),
                    (false, _) => Err(ForkFailed::before_start(
                        "The engine did not keep that the fork begins.",
                        ForkPreparation::BeginningNotRecorded,
                    )),
                };
                // default: the asker of the reply has stopped waiting, so there is no one to give it to.
                let _ = reply.send(said);
                self.hand(now, todos)?;
            }
            Message::Outside {
                project,
                source,
                content,
            } => {
                let now = self.now()?;
                let todos = (self.driver.outside(now, &project, &source, &content)).map_err(Fault::Driver)?;
                // A head of main said ends the main's not being read, whether or not a work grew by it.
                self.main_looked |= source == driver::MAIN;
                self.hand(now, todos)?;
            }
            Message::Sampled { stretch } => {
                let now = self.now()?;
                let (loop_busy_ms, loop_longest_ms, kinds) = self.busy.take();
                let sample = store::Sample {
                    time: now,
                    launch: self.driver.launched().id,
                    span_ms: stretch.span_ms,
                    cpu_ms: stretch.cpu_ms,
                    loop_busy_ms,
                    loop_longest_ms,
                    routes: stretch.routes,
                    machines: self.builders.take(),
                    kinds,
                };
                self.driver.keep_sample(&sample).map_err(Fault::Driver)?;
            }
            Message::Nightly { read } => {
                // A reading that says no more than the one kept is kept nowhere twice, and tells nobody.
                if self.driver.keep_nightly(read).map_err(Fault::Driver)? {
                    self.publish_measurements(self.now()?)?;
                    self.tell_nightly();
                }
            }
            Message::CheckoutLeft { project, left } => {
                let now = self.now()?;
                let engine = &self.carriers.engine_project;
                let said = match &left {
                    store::CheckoutLeft::Unfinished(update) => {
                        (self.driver).note_unfinished_update(now, engine, &project, update)
                    }
                    store::CheckoutLeft::Behind(behind) => {
                        (self.driver).note_behind_checkout(now, engine, &project, behind)
                    }
                }
                .map_err(Fault::Driver)?;
                self.observed |= said > 0;
            }
            Message::MainReadings { run } => {
                let now = self.now()?;
                let said = (self.driver)
                    .keep_main_readings(now, &self.carriers.engine_project, run)
                    .map_err(Fault::Driver)?;
                // The observations changed, which whoever listens is told as with any the engine adds.
                self.observed |= said > 0;
            }
            Message::NightlyList { list } => {
                self.driver.keep_nightly_list(list).map_err(Fault::Driver)?;
            }
            Message::DeclarationRead { read } => {
                let now = self.now()?;
                let said = (self.driver)
                    .keep_declaration(now, &self.carriers.engine_project, &read)
                    .map_err(Fault::Driver)?;
                // The observations changed, which whoever listens is told as with any the engine adds.
                self.observed |= said;
                let mut todos = Vec::new();
                self.driver.bring_reach(now, &mut todos).map_err(Fault::Driver)?;
                self.hand(now, todos)?;
            }
            Message::NightlyDeclared { project, workflows } => {
                self.driver.declare_nightly(&project, &workflows);
                self.publish_measurements(self.now()?)?;
                self.tell_nightly();
            }
            Message::MainUnreadable { project, why } => {
                let now = self.now()?;
                self.driver.main_unreadable(now, &project, &why);
                self.main_looked = true;
            }
            Message::WorkObservation {
                work,
                title,
                text,
                kept,
            } => {
                let now = self.now()?;
                self.driver
                    .note_work_observation(now, work, (title, text), &self.carriers.engine_project, kept.is_some())
                    .map_err(Fault::Driver)?;
                self.observed = true;
                if let Some(kept) = kept {
                    // default: a stopped sender will ask again.
                    let _ = kept.send(());
                }
            }
            Message::MainLine { project, read } => {
                let now = self.now()?;
                self.driver.main_line(now, &project, read);
                self.main_looked = true;
            }
            Message::Due { work, halt } => {
                // A wait withdrawn with its run has its result already, and the timer that went on is told nothing.
                let open = (self.driver.work(work)).is_some_and(|kept| {
                    let records = &kept.work.records;
                    records.halted.iter().any(|c| c.halt == halt) && !records.done.iter().any(|d| d.halt == halt)
                });
                if open {
                    let now = self.now()?;
                    let event = Event::Done {
                        halt,
                        result: self.carriers.halts.waited.clone(),
                    };
                    let todos = self.give_event(now, work, event)?;
                    self.hand(now, todos)?;
                }
            }
            Message::HostRead {
                work,
                call,
                input,
                read,
            } => {
                // A call withdrawn while the host was read has its result already, and what was read is dropped; a call
                // made again as its result was lost, which a run still open is given, waits for it, and is answered.
                // The records say which, with the texts the work holds: a text not held is no sign that a call is open,
                // as the text of a call withdrawn is not kept either.
                let open = (self.driver.work(work)).is_some_and(|kept| kept.work.waits_for_answer(call));
                if open && let Some(views) = self.carriers.views.clone() {
                    let now = self.now()?;
                    let project = (self.driver.work(work)).and_then(|kept| kept.item.project.clone());
                    let (result, waits) =
                        views.look_call(&self.driver, now, (work, project.as_deref()), call, &input, Some(&read));
                    // What the host said is held by no record of the engine's: the result is kept, so that a round
                    // given it after a stop is given the same, and the host is not read again for it.
                    let todos = self.give_event(now, work, Event::tool_result(call, result, waits, true))?;
                    self.hand(now, todos)?;
                }
            }
            Message::PullsClosed { work, call, said } => {
                self.closing.remove(&(work, call));
                // A batch whose call has its result, as one answered before a stop, waits for nothing.
                let closings =
                    (self.driver.pull_closings()).map_err(|fault| Fault::Driver(driver::Fault::Store(fault)))?;
                if let Some(closing) = closings
                    .iter()
                    .find(|closing| closing.work == work && closing.call == call)
                {
                    let result = match self.carriers.acting.as_deref() {
                        Some(acting) => act_tool::closed(acting, closing, &said),
                        // default: a batch that closes pull requests is made only where the carriers have the tool's
                        // words, so none is missing here; what the batch made is said as it was kept.
                        None => closing.made.clone(),
                    };
                    let now = self.now()?;
                    let todos = self.give_event(
                        now,
                        work,
                        Event::tool_result(call, result, closing.progress.clone(), false),
                    )?;
                    self.hand(now, todos)?;
                }
            }
            Message::PullsAsked { todo, said } => {
                if let Effect::Halt { halt, .. } = &todo.effect {
                    let key = (todo.work, *halt);
                    // default: an entry is made as the host is asked, and only this answer takes it away.
                    let asked = self.merged_asked.entry(key).or_default();
                    asked.said = Some(said);
                    let behind = std::mem::take(&mut asked.behind);
                    let now = self.now()?;
                    let made = self.act_call(now, &todo)?;
                    // Nothing is left of the answer where the call was answered or withdrawn meanwhile.
                    self.merged_asked.remove(&key);
                    // default: a call the batch is not made for has nothing to hand on.
                    let mut todos = made.unwrap_or_default();
                    todos.extend(behind);
                    self.hand(now, todos)?;
                }
            }
            Message::Tick {
                wake,
                heard,
                under,
                addition,
                host_reached,
            } => {
                if self.wake.as_ref().is_some_and(|(set, _)| *set == wake) {
                    self.wake = None;
                }
                let now = self.now()?;
                let heard = heard.filter(|_| {
                    under
                        .as_ref()
                        .is_none_or(|name| addition.is_some() && addition == self.driver.accounts().addition(name))
                });
                let in_use = self.driver.accounts().in_use().map(str::to_string);
                let todos = if let (Some(check), Some(heard)) = (&wake.candidate, &heard) {
                    let (changed, todos) = self
                        .driver
                        .candidate_read(
                            now,
                            wake.at,
                            check,
                            CandidateReading {
                                found: heard.found.clone(),
                                reports: &observations_of(now, heard),
                                not_read: heard.not_read.clone(),
                            },
                        )
                        .map_err(Fault::Driver)?;
                    accounts |= changed;
                    todos
                } else {
                    accounts |= self.driver.advance_usage(now);
                    // A check also tells the Settings page what the service said under that account.
                    let mut found = heard.as_ref().map(|heard| heard.found.clone());
                    if let (Some(account), Some(heard)) = (&under, &heard) {
                        accounts |= self.observe_check(now, wake.at, account, heard)?.accounts;
                        accounts |= self.driver.looked(now, account, &heard.found, None);
                        accounts |= self.driver.usage_not_read(account, heard.not_read.clone());
                        found = Some(self.driver.provider_result(account, heard.found.clone()));
                    }
                    let check = found.map(|found| driver::Check {
                        under: under.clone(),
                        began: wake.at,
                        found,
                    });
                    self.driver.tick(now, check, host_reached).map_err(Fault::Driver)?
                };
                // An account the engine took is the pages' to be told.
                accounts |= self.driver.accounts().in_use() != in_use.as_deref();
                // What a check to move to an account found is the engine's own state, which no work's record holds.
                engine = accounts || wake.candidate.is_some();
                self.hand(now, todos)?;
            }
            Message::UsageExpired { at } => {
                if self.usage_wake.as_ref().is_none_or(|(set, _)| *set != at) {
                    return Ok(());
                }
                self.usage_wake = None;
                let now = self.now()?;
                let todos = self.driver.expire_usage(now).map_err(Fault::Driver)?;
                accounts = true;
                engine = true;
                self.hand(now, todos)?;
            }
            Message::Answered { work, run } => {
                answered = true;
                let now = self.now()?;
                let todos = self.driver.answered(now, work, run).map_err(Fault::Driver)?;
                self.hand(now, todos)?;
            }
            Message::UsageObserved {
                account,
                addition,
                observations,
            } => {
                let now = self.now()?;
                if addition.is_some() && addition == self.driver.accounts().addition(&account) {
                    let usage = self
                        .driver
                        .observe_usage(now, &account, &observations)
                        .map_err(Fault::Driver)?;
                    engine = usage.dispatch;
                    accounts = usage.accounts;
                    if engine {
                        let todos = self.driver.tick(now, None, None).map_err(Fault::Driver)?;
                        self.hand(now, todos)?;
                    }
                }
            }
            Message::UsageDue { account } => {
                let now = self.now()?;
                if self.driver.read_due(now, &account)
                    && let Some(checked) = self.account_named(&account)
                {
                    let (to, outside, clock) = (self.to.clone(), self.carriers.outside.clone(), self.clock.clone());
                    let addition = checked.addition;
                    tokio::spawn(async move {
                        let mut read = outside.read_usage(checked).await;
                        let at = match clock.now() {
                            Ok(at) => at,
                            Err(why) => {
                                read = Some(Err(format!("The usage could not be timed: {why}")));
                                now
                            }
                        };
                        // default: the send fails only where the loop has ended, and no one is left to hear the read.
                        let _ = to.send(Message::UsageRead {
                            account,
                            addition,
                            at,
                            read,
                        });
                    });
                }
                return Ok(());
            }
            Message::UsageRead {
                account,
                addition,
                at,
                read,
            } => {
                let now = self.now()?;
                if addition.is_none() || addition != self.driver.accounts().addition(&account) {
                    return Ok(());
                }
                // default: a failed read supplies no observation, and usage_read keeps its error for Settings.
                if let Some(Ok(said)) = &read {
                    let usage = self
                        .driver
                        .observe_usage(now, &account, &[(at, said.clone())])
                        .map_err(Fault::Driver)?;
                    engine = usage.dispatch;
                    accounts = usage.accounts;
                }
                accounts |= self.driver.usage_read(at, &account, read);
                if engine {
                    let todos = self.driver.tick(now, None, None).map_err(Fault::Driver)?;
                    self.hand(now, todos)?;
                }
            }
            Message::Look { reply } => {
                let now = self.now()?;
                let looks = self.take_looks(now);
                // default: the asker of the reply has stopped waiting, so there is no one to give it to.
                let _ = reply.send(Ok(looks));
                return Ok(());
            }
            Message::Looked {
                account,
                addition,
                began,
                heard,
            } => {
                let now = self.now()?;
                if addition.is_none() || addition != self.driver.accounts().addition(&account) {
                    return Ok(());
                }
                let usage = self.observe_check(now, began, &account, &heard)?;
                engine = usage.dispatch;
                accounts = usage.accounts;
                // A look that finds the account well is a check that does: it ends the account's usage limit, and the
                // rounds that held begin.
                let (changed, todos) = (self.driver)
                    .look_found(now, began, &account, &heard.found, None)
                    .map_err(Fault::Driver)?;
                accounts |= changed;
                accounts |= self.driver.usage_not_read(&account, heard.not_read.clone());
                self.hand(now, todos)?;
                if engine {
                    let todos = self.driver.tick(now, None, None).map_err(Fault::Driver)?;
                    self.hand(now, todos)?;
                }
            }
            Message::Along {
                work,
                under,
                along,
                measurement_pause,
            } => {
                let measurement = self.measurements.get_mut(&work);
                if let Some(pause) = measurement_pause {
                    let Some(measurement) = measurement else {
                        return Ok(());
                    };
                    let state = measurement.state.borrow();
                    if state.paused || state.pause != pause {
                        return Ok(());
                    }
                    measurement.waiting.insert(under);
                } else if let Some(measurement) = measurement {
                    measurement.waiting.remove(&under);
                }
                // What an agent's round has come to is told alone: it changes with every call of the round, and
                // nothing of the work's records did, so that what reads a work's records is not told to read them.
                let going = matches!(along, Some(Along::Going(_)));
                // What a work does now may have changed, though no record of it grew.
                let now = self.now()?;
                if self.driver.along(work, under, along) {
                    // default: nobody may be listening to the notice.
                    let _ = self.changed.send(Changed {
                        works: if going { Vec::new() } else { vec![work] },
                        items: false,
                        copies: false,
                        accounts: false,
                        observations: false,
                        going,
                        nightly: false,
                        main: false,
                    });
                }
                // A work that begins to wait for the turn on a machine, or stops, changes the stretches measurements hold
                // it in; an agent's round says nothing of a machine.
                if !going {
                    let said = (self.driver)
                        .note_machines(now, &self.carriers.engine_project)
                        .map_err(Fault::Driver)?;
                    if said > 0 {
                        // default: nobody may be listening to the notice.
                        let _ = self.changed.send(Changed {
                            works: Vec::new(),
                            items: false,
                            copies: false,
                            accounts: false,
                            observations: true,
                            going: false,
                            nightly: false,
                            main: false,
                        });
                    }
                }
                return Ok(());
            }
            Message::Machine { work, machine, seen } => {
                let now = self.now()?;
                let said = (self.driver)
                    .machine_seen(now, &self.carriers.engine_project, work, &machine, seen)
                    .map_err(Fault::Driver)?;
                // The observations changed, which whoever listens is told as with any the engine adds.
                self.observed |= said > 0;
            }
            Message::MeasurementsRecovered(recoveries) => {
                self.driver
                    .keep_measurement_recoveries(&recoveries, true)
                    .map_err(Fault::Driver)?;
            }
            Message::MeasurementRecoveryFailed { recovery, why } => {
                let now = self.now()?;
                self.driver
                    .note_measurement_recovery_fault(now, &self.carriers.engine_project, &recovery, why)
                    .map_err(Fault::Driver)?;
                self.observed = true;
            }
            Message::Act { work, act, by, reply } => {
                let now = self.now()?;
                let resumes = matches!(&act, Act::Resume { .. });
                match self.act(now, work, act, &by) {
                    Ok((mut todos, acted)) => {
                        // What the work lacked of what was given for it, and what the store did not take of what
                        // was given of it, is given again once the owner lets it on.
                        let mut held = Vec::new();
                        if resumes {
                            // default: a work nothing was held back for has nothing to give again.
                            todos.extend(self.held_back.remove(&work).unwrap_or_default());
                            // default: a work whose events the store took all of has none to give again.
                            held = self.held_events.remove(&work).unwrap_or_default();
                        }
                        self.publish_measurements(now)?;
                        // default: the asker of the reply has stopped waiting, so there is no one to give it to.
                        let _ = reply.send(Ok(acted));
                        self.hand(now, todos)?;
                        self.give_held(now, work, held)?;
                    }
                    Err(refusal) => {
                        // The store did not take what the owner asked, as the work was held: the owner is told, and
                        // the work is paused, as it is for what a carrier gave.
                        let unsaved = match &refusal {
                            Refusal::Failed(Failed::Unsaved(fault)) => self.unsaved(now, work, fault, None),
                            _ => Ok(Vec::new()),
                        };
                        let stopped = stopped(&refusal);
                        // default: the asker of the reply has stopped waiting, so there is no one to give it to.
                        let _ = reply.send(Err(refusal));
                        if let Some(fault) = stopped {
                            return Err(fault);
                        }
                        self.hand(now, unsaved?)?;
                    }
                }
            }
            Message::Scope { act, by, reply } => {
                let now = self.now()?;
                // What an open did is read against what ran before it.
                let opening = match act {
                    ScopeAct::Open(item) => Some(Some(item)),
                    ScopeAct::OpenAll => Some(None),
                    ScopeAct::Close(_) | ScopeAct::CloseAll => None,
                };
                let before = opening.map(|_| self.driver.running_items());
                let done = match act {
                    ScopeAct::Open(item) => self.driver.open_item(now, item, &by),
                    ScopeAct::Close(item) => self.driver.close_item(now, item, &by),
                    ScopeAct::OpenAll => self.driver.open_all(now, &by),
                    ScopeAct::CloseAll => self.driver.close_all(now, &by),
                };
                match done {
                    Ok(todos) => {
                        self.publish_measurements(now)?;
                        let opened = (opening.zip(before)).map(|(named, before)| self.driver.opened(&before, named));
                        // default: the asker of the reply has stopped waiting, so there is no one to give it to.
                        let _ = reply.send(Ok(opened));
                        self.hand(now, todos)?;
                        // What every work does now may have changed, though no record of one grew, and how each item
                        // stands as to running.
                        let works: Vec<WorkNumber> = self.driver.works().map(|kept| kept.head.number).collect();
                        // default: nobody may be listening to the notice.
                        let _ = self.changed.send(Changed {
                            works,
                            items: true,
                            copies: false,
                            accounts: false,
                            observations: std::mem::take(&mut self.observed),
                            going: false,
                            nightly: false,
                            main: false,
                        });
                        return Ok(());
                    }
                    Err(failed) => {
                        let refusal = Refusal::Failed(failed);
                        let stopped = stopped(&refusal);
                        // default: the asker of the reply has stopped waiting, so there is no one to give it to.
                        let _ = reply.send(Err(refusal));
                        if let Some(fault) = stopped {
                            return Err(fault);
                        }
                    }
                }
            }
            Message::Ending { how, why } => {
                let now = self.now()?;
                (self.driver.end_launch(now, how, why)).map_err(|e| Fault::Driver(driver::Fault::Store(e)))?;
                return Ok(());
            }
            Message::Stop { at_once, works, reply } => {
                let now = self.now()?;
                match self.driver.ask_to_stop(now, at_once, works) {
                    Ok(todos) => {
                        // default: the asker of the reply has stopped waiting, so there is no one to give it to.
                        let _ = reply.send(Ok(()));
                        self.hand(now, todos)?;
                        // What every work does now may have changed, though no record of one grew.
                        let works: Vec<WorkNumber> = self.driver.works().map(|kept| kept.head.number).collect();
                        // default: nobody may be listening to the notice.
                        let _ = self.changed.send(Changed {
                            works,
                            items: false,
                            copies: false,
                            accounts: false,
                            observations: false,
                            going: false,
                            nightly: false,
                            main: false,
                        });
                        return Ok(());
                    }
                    Err(failed) => {
                        let refusal = Refusal::Failed(failed);
                        let stopped = stopped(&refusal);
                        // default: the asker of the reply has stopped waiting, so there is no one to give it to.
                        let _ = reply.send(Err(refusal));
                        if let Some(fault) = stopped {
                            return Err(fault);
                        }
                    }
                }
            }
            Message::KeepWarm { warm, reply } => {
                let now = self.now()?;
                match self.driver.keep_warm(now, warm) {
                    Ok(()) => {
                        // default: the asker of the reply has stopped waiting, so there is no one to give it to.
                        let _ = reply.send(Ok(()));
                        // No record of a work grew: the notice says only that something happened, on which the pages
                        // read the engine again. A ping that has come due is given at the wake the driver asks for.
                        // default: nobody may be listening to the notice.
                        let _ = self.changed.send(Changed {
                            works: Vec::new(),
                            items: false,
                            copies: false,
                            accounts: false,
                            observations: false,
                            going: false,
                            nightly: false,
                            main: false,
                        });
                        return Ok(());
                    }
                    Err(failed) => {
                        let refusal = Refusal::Failed(failed);
                        let stopped = stopped(&refusal);
                        // default: the asker of the reply has stopped waiting, so there is no one to give it to.
                        let _ = reply.send(Err(refusal));
                        if let Some(fault) = stopped {
                            return Err(fault);
                        }
                    }
                }
            }
            Message::SetMovingOn { moving, reply } => {
                let now = self.now()?;
                match self.driver.set_moving_on(now, moving) {
                    Ok(todos) => {
                        // default: the asker of the reply has stopped waiting, so there is no one to give it to.
                        let _ = reply.send(Ok(()));
                        self.hand(now, todos)?;
                        // What every work does now may have changed, though no record of one grew; and what the
                        // accounts say did.
                        let works: Vec<WorkNumber> = self.driver.works().map(|kept| kept.head.number).collect();
                        // default: nobody may be listening to the notice.
                        let _ = self.changed.send(Changed {
                            works,
                            items: false,
                            copies: false,
                            accounts: true,
                            observations: false,
                            going: false,
                            nightly: false,
                            main: false,
                        });
                    }
                    Err(failed) => {
                        let refusal = Refusal::Failed(failed);
                        let stopped = stopped(&refusal);
                        // default: the asker of the reply has stopped waiting, so there is no one to give it to.
                        let _ = reply.send(Err(refusal));
                        if let Some(fault) = stopped {
                            return Err(fault);
                        }
                    }
                }
            }
            Message::SetArchitectAnswers { answering, reply } => {
                let now = self.now()?;
                match self.driver.set_architect_answers(now, answering) {
                    Ok(todos) => {
                        // default: the asker of the reply has stopped waiting, so there is no one to give it to.
                        let _ = reply.send(Ok(()));
                        self.hand(now, todos)?;
                        // The block each project's architect is told by grew in its work, and the page reads the
                        // engine again for the switch.
                        let works: Vec<WorkNumber> = self.driver.works().map(|kept| kept.head.number).collect();
                        // default: nobody may be listening to the notice.
                        let _ = self.changed.send(Changed {
                            works,
                            items: false,
                            copies: false,
                            accounts: false,
                            observations: false,
                            going: false,
                            nightly: false,
                            main: false,
                        });
                    }
                    Err(failed) => {
                        let refusal = Refusal::Failed(failed);
                        let stopped = stopped(&refusal);
                        // default: the asker of the reply has stopped waiting, so there is no one to give it to.
                        let _ = reply.send(Err(refusal));
                        if let Some(fault) = stopped {
                            return Err(fault);
                        }
                    }
                }
            }
            Message::Settings { application, reply } => {
                let now = self.now()?;
                let Application { text, check, commit } = *application;
                match check(&self.driver.judging()) {
                    Err(why) => {
                        // default: the asker of the reply has stopped waiting, so there is no one to give it to.
                        let _ = reply.send(Err(Refusal::Settings(why)));
                    }
                    Ok(()) => {
                        let settled = commit();
                        self.carriers = Arc::new(Carriers {
                            slots: settled.slots.clone(),
                            engine_project: settled.engine_project,
                            host: settled.host,
                            acting: self.carriers.acting.as_ref().map(|acting| {
                                Arc::new(Acting {
                                    levels: settled.levels,
                                    ..(**acting).clone()
                                })
                            }),
                            children: settled.children,
                            root_level: settled.root_level.clone(),
                            run_pages: settled.run_pages.clone(),
                            ..(*self.carriers).clone()
                        });
                        let applied = driver::Applied {
                            text,
                            policy: settled.policy,
                            slots: settled.slots,
                            children: settled.children,
                            root_level: settled.root_level,
                            run_pages: settled.run_pages,
                        };
                        match self.driver.apply_settings(now, applied) {
                            Ok(todos) => {
                                // default: the asker of the reply has stopped waiting, so there is no one to give it to.
                                let _ = reply.send(Ok(()));
                                self.hand(now, todos)?;
                                engine = true;
                            }
                            Err(failed) => {
                                let refusal = Refusal::Failed(failed);
                                let stopped = stopped(&refusal);
                                // default: the asker of the reply has stopped waiting, so there is no one to give it to.
                                let _ = reply.send(Err(refusal));
                                if let Some(fault) = stopped {
                                    return Err(fault);
                                }
                            }
                        }
                    }
                }
            }
            Message::Account { name, change, reply } => {
                let now = self.now()?;
                let done = match change {
                    AccountChange::Add { kind, program, heard } => {
                        let added = match kind {
                            AccountKind::Login => self.driver.add_login_account(now, &name, &program),
                            AccountKind::Token => self.driver.add_account(now, &name, &program),
                        };
                        match (added, heard) {
                            (Ok(mut todos), Some(heard)) => {
                                let usage = self
                                    .driver
                                    .observe_usage(now, &name, &observations_of(now, &heard))
                                    .map_err(Fault::Driver)?;
                                if usage.dispatch {
                                    todos.extend(self.driver.tick(now, None, None).map_err(Fault::Driver)?);
                                }
                                self.driver.usage_not_read(&name, heard.not_read);
                                Ok(todos)
                            }
                            (added, _) => added,
                        }
                    }
                    AccountChange::Remove => self.driver.remove_account(now, &name).map(|()| Vec::new()),
                    AccountChange::Take => self.driver.take_account(now, &name),
                    AccountChange::OpenToMoves { open } => self.driver.set_open_to_moves(now, &name, open),
                    AccountChange::UsageCeiling { window, percent } => {
                        self.driver.set_usage_ceiling(now, &name, &window, percent)
                    }
                };
                match done {
                    Ok(todos) => {
                        // default: the asker of the reply has stopped waiting, so there is no one to give it to.
                        let _ = reply.send(Ok(()));
                        self.hand(now, todos)?;
                        // What every work does now may have changed, though no record of one grew; and the accounts
                        // did.
                        let works: Vec<WorkNumber> = self.driver.works().map(|kept| kept.head.number).collect();
                        // default: nobody may be listening to the notice.
                        let _ = self.changed.send(Changed {
                            works,
                            items: false,
                            copies: false,
                            accounts: true,
                            observations: false,
                            going: false,
                            nightly: false,
                            main: false,
                        });
                    }
                    Err(failed) => {
                        let refusal = Refusal::Failed(failed);
                        let stopped = stopped(&refusal);
                        // default: the asker of the reply has stopped waiting, so there is no one to give it to.
                        let _ = reply.send(Err(refusal));
                        if let Some(fault) = stopped {
                            return Err(fault);
                        }
                    }
                }
            }
            Message::Add { item, by, reply } => {
                let now = self.now()?;
                match self.driver.add(now, item, &by) {
                    Ok((item, work, todos, crowded)) => {
                        items = true;
                        // default: the asker of the reply has stopped waiting, so there is no one to give it to.
                        let _ = reply.send(Ok((item, work, crowded)));
                        self.hand(now, todos)?;
                    }
                    Err(failed) => {
                        let refusal = Refusal::Failed(failed);
                        let stopped = stopped(&refusal);
                        // default: the asker of the reply has stopped waiting, so there is no one to give it to.
                        let _ = reply.send(Err(refusal));
                        if let Some(fault) = stopped {
                            return Err(fault);
                        }
                    }
                }
            }
            Message::Tell {
                project,
                after,
                words,
                by,
                reply,
            } => {
                let now = self.now()?;
                // The words are held to the bound of one `tell`, as the architect is given its entries within it. With
                // no tool `act` beside the flows, no architect runs, and none can be told.
                let most = self.carriers.acting.as_ref().and_then(|acting| acting.tool.tell_bytes);
                let told = match most {
                    Some(most) if words.len() > most => Err(Refusal::TooLong {
                        bytes: words.len(),
                        most,
                    }),
                    Some(_) => {
                        let sayer = driver::entries::Sayer::Overseer { by: &by, after };
                        (self.driver.tell(now, &project, sayer, &words)).map_err(Refusal::Failed)
                    }
                    None => Err(Refusal::Failed(Failed::NoArchitect(project))),
                };
                match told {
                    Ok(told) => {
                        // default: the asker of the reply has stopped waiting, so there is no one to give it to.
                        let _ = reply.send(Ok(told.message));
                        self.hand(now, told.todos)?;
                    }
                    Err(refusal) => {
                        let stopped = stopped(&refusal);
                        // default: the asker of the reply has stopped waiting, so there is no one to give it to.
                        let _ = reply.send(Err(refusal));
                        if let Some(fault) = stopped {
                            return Err(fault);
                        }
                    }
                }
            }
            Message::OrderLayer {
                why,
                item,
                items: wanted,
                by,
                reply,
            } => {
                let now = self.now()?;
                match self.driver.order_layer(now, Some(&why), &by, item, &wanted) {
                    Ok((changed, todos, crowded)) => {
                        items = changed.iter().any(|changed| *changed);
                        // default: the asker of the reply has stopped waiting, so there is no one to give it to.
                        let _ = reply.send(Ok((changed, crowded, Vec::new())));
                        self.hand(now, todos)?;
                    }
                    Err(failed) => {
                        let refusal = Refusal::Failed(failed);
                        let stopped = stopped(&refusal);
                        // default: the asker of the reply has stopped waiting, so there is no one to give it to.
                        let _ = reply.send(Err(refusal));
                        if let Some(fault) = stopped {
                            return Err(fault);
                        }
                    }
                }
            }
            Message::Change {
                why,
                changes,
                by,
                reply,
            } => {
                let now = self.now()?;
                let mains = self.driver.mains().clone();
                match self.driver.change(now, Some(&why), &by, changes) {
                    Ok((changed, todos, crowded)) => {
                        items = changed.iter().any(|changed| *changed);
                        let moved = words::moved_mains(&mains, self.driver.mains());
                        // default: the asker of the reply has stopped waiting, so there is no one to give it to.
                        let _ = reply.send(Ok((changed, crowded, moved)));
                        self.hand(now, todos)?;
                    }
                    Err(failed) => {
                        let refusal = Refusal::Failed(failed);
                        let stopped = stopped(&refusal);
                        // default: the asker of the reply has stopped waiting, so there is no one to give it to.
                        let _ = reply.send(Err(refusal));
                        if let Some(fault) = stopped {
                            return Err(fault);
                        }
                    }
                }
            }
        }
        self.finish_held()?;
        self.set_wake();
        self.note_looped(before)?;
        self.tell(
            before,
            items,
            accounts,
            answered,
            engine || pinging != self.pinging.len(),
        );
        Ok(())
    }

    /// Says each looped session of a work that grew in this step ([`driver::sessions::Looped`]), with the system prompt
    /// the looped session began with, as the agents' carrier kept it, read only then. A stop between the step that began
    /// the next session and this loses nothing: the session's line goes on looping, and its next new session is found
    /// again.
    fn note_looped(&mut self, before: u64) -> Result<(), Fault> {
        for work in self.driver.grown_since(before) {
            for looped in self.driver.looped(work) {
                let now = self.now()?;
                // default: a system prompt the carrier kept none of, or could not read, is said not to be known.
                let system = (self.carriers.system(work, &looped.line, looped.session).ok().flatten()).map(|s| s.len());
                let said = (self.driver)
                    .note_looped(now, &self.carriers.engine_project, work, &looped, system)
                    .map_err(Fault::Driver)?;
                // The observations changed, which whoever listens is told as with any the engine adds.
                self.observed |= said > 0;
            }
        }
        Ok(())
    }

    /// Sets the timer that tells the loop the time the driver asks to be told next, where that changed. The one set
    /// before is stopped only where its time has not come: one whose time has come may be checking the outside, or
    /// about to tell the loop, and tells it, which costs one look at the works more. Where the driver asks for a check
    /// of the outside or a look at the network, it is taken off the loop as the time comes.
    fn set_wake(&mut self) {
        let expiry = self.driver.usage_expiry();
        self.set_usage_wake(expiry);
        // At the same time, expire the usage first and reconsider checks with the new state.
        let wake = self.driver.wake().filter(|wake| expiry.is_none_or(|at| wake.at < at));
        if self.wake.as_ref().map(|(w, _)| w) == wake.as_ref() {
            return;
        }
        // default: a clock that cannot be read leaves the wake as it stands, and the next thing the loop takes reads
        // the clock with `?` and stops on its fault.
        let now = self.clock.now().ok();
        if let Some((set, timer)) = self.wake.take()
            && now.is_some_and(|now| set.at > now)
        {
            timer.abort();
        }
        let Some(wake) = wake else {
            return;
        };
        // Start the timer here so a delay in polling the task does not postpone the wake.
        let timer = tokio::time::sleep(self.until(wake.at));
        let (to, outside, host) = (
            self.to.clone(),
            self.carriers.outside.clone(),
            self.carriers.host.clone(),
        );
        // The outside is checked under the account the wake names, to move to it, else the one in use as the time is
        // set: taking another sets it anew.
        let under = wake
            .candidate
            .as_ref()
            .map(|check| check.account.clone())
            .or_else(|| self.driver.accounts().in_use().map(str::to_string));
        let checked = under.as_deref().and_then(|name| self.account_named(name));
        let addition = checked.as_ref().and_then(|account| account.addition);
        let set = wake.clone();
        let timer = tokio::spawn(async move {
            timer.await;
            let heard = match wake.check {
                true => Some(outside.check(checked).await),
                false => None,
            };
            // A host no network reaches is reached.
            let host_reached = match (wake.look_at_host, host) {
                (true, Some(host)) => Some(looked(move || host.reached()).await),
                (true, None) => Some(true),
                (false, _) => None,
            };
            // default: the send fails only where the loop has ended, so no one is left to wake.
            let _ = to.send(Message::Tick {
                wake,
                heard,
                under,
                addition,
                host_reached,
            });
        });
        self.wake = Some((set, timer.abort_handle()));
    }

    fn set_usage_wake(&mut self, at: Option<Time>) {
        if self.usage_wake.as_ref().map(|(set, _)| *set) == at {
            return;
        }
        if let Some((_, timer)) = self.usage_wake.take() {
            timer.abort();
        }
        let Some(at) = at else { return };
        let timer = tokio::time::sleep(self.until(at));
        let to = self.to.clone();
        let task = tokio::spawn(async move {
            timer.await;
            // default: the send fails only where nobody is left to hear it.
            let _ = to.send(Message::UsageExpired { at });
        });
        self.usage_wake = Some((at, task.abort_handle()));
    }

    /// The account of this name as the carriers are handed it, with what its credential is as it was added; none where
    /// no account of the name was ever added.
    fn account_named(&self, name: &str) -> Option<Account> {
        self.driver.accounts().credential_record(name)
    }

    fn observe_check(
        &mut self,
        now: Time,
        began: Time,
        account: &str,
        heard: &Heard,
    ) -> Result<driver::UsageChange, Fault> {
        self.driver
            .observe_check(now, began, account, &heard.found, &observations_of(now, heard))
            .map_err(Fault::Driver)
    }

    /// Takes a look under each account whose usage was last heard of long enough ago, or never ([`Driver::looks`]), off
    /// the loop: each is the check of the outside under its account, and tells the loop what it heard as it ends
    /// ([`Message::Looked`]). The accounts are said changed where any is looked under. Gives the names of the accounts
    /// looked under.
    fn take_looks(&mut self, now: Time) -> Vec<String> {
        let looks = self.driver.looks(now);
        for name in &looks {
            // A look is taken only under an account added, which has its credential's kind on record.
            let Some(checked) = self.account_named(name) else {
                continue;
            };
            let (to, outside, account) = (self.to.clone(), self.carriers.outside.clone(), name.clone());
            let addition = checked.addition;
            tokio::spawn(async move {
                let heard = outside.check(Some(checked)).await;
                // default: the send fails only where the loop has ended, and no one is left to hear the look.
                let _ = to.send(Message::Looked {
                    account,
                    addition,
                    began: now,
                    heard,
                });
            });
        }
        if !looks.is_empty() {
            self.tell_accounts();
        }
        looks
    }

    /// The account the rounds of the work of this item run under, as the carriers are handed it: the one the item is
    /// pinned to, which no usage limit moves it from; else the account in use. None where none is.
    fn account_of(&self, item: &Item) -> Option<Account> {
        match &item.account {
            Some(pin) => self.account_named(&pin.account),
            None => {
                let name = self.driver.accounts().in_use()?;
                self.account_named(name)
            }
        }
    }

    /// How long from now until this time; nothing where it has come, or the clock cannot be read, when the time is
    /// taken to have come.
    fn until(&self, at: Time) -> std::time::Duration {
        // default: a clock that cannot be read takes the time to have come, as the doc says, and the next thing the
        // loop takes reads the clock with `?` and stops on its fault.
        let now = self.clock.now().unwrap_or(at);
        std::time::Duration::from_millis(at.0.saturating_sub(now.0))
    }

    fn now(&self) -> Result<Time, Fault> {
        self.clock.now().map_err(Fault::Clock)
    }

    /// The message of the talk that this name of a question is, `item-question-N`, as the lists of what waits name it,
    /// where no cell of the work asks a question of that name.
    fn talk_question_named(&self, work: WorkNumber, question: &str) -> Option<u64> {
        // default: a name that is not `item-question-N` names no message of the talk.
        let message = question.strip_prefix("item-question-")?.parse().ok()?;
        let asked = (self.driver.work(work)).is_some_and(|kept| kept.work.records.latest_asked(question).is_some());
        (!asked).then_some(message)
    }

    /// Whether the actor may choose an option of the question of the talk: the owner, or the overseer for them with
    /// why, but not where an option acts on the item's start, which the owner alone decides.
    fn may_answer_in_talk(&self, work: WorkNumber, message: u64, by: &Actor, why: Option<&str>) -> Result<(), Refusal> {
        if *by == Actor::Owner {
            return Ok(());
        }
        if !by.is_owner_or_overseer() {
            return Err(Refusal::ItemAnswerNeedsOwner);
        }
        if why.is_none_or(|why| why.trim().is_empty()) {
            return Err(Refusal::ItemAnswerNeedsWhy);
        }
        let starts = (self.driver.work(work))
            .and_then(|kept| work::talk::question(kept.work, message))
            .is_some_and(|question| question.controls_start());
        match starts {
            true => Err(Refusal::ItemAnswerStartsTheItem),
            false => Ok(()),
        }
    }

    /// The owner's act as what happened to the work, given to the driver, with what came of it: of words said, the cell
    /// the engine chose for them, as it chooses it on the work as it stands before it takes them.
    fn act(&mut self, now: Time, work: WorkNumber, act: Act, by: &Actor) -> Result<(Vec<Todo>, Acted), Refusal> {
        let mut acted = Acted::default();
        // What the person did is kept with who did it, and with the reason given for a text they wrote or for a letting
        // on.
        let mut person = work::Acted::by(by.clone());
        let event = match act {
            Act::Write {
                block,
                content,
                value,
                why,
            } => {
                person.why = why;
                Event::Wrote {
                    block,
                    by: Outsider::Person,
                    content,
                    matters: true,
                    value,
                }
            }
            Act::LetGo { cell } => Event::LetGo { cell },
            Act::ReleaseExchange { wait } => Event::ReleaseExchange { wait },
            Act::GoOn { halt } => {
                // A work there is none of is refused as the driver refuses every act on it.
                let not_at_limit = (self.driver.work(work))
                    .is_some_and(|kept| !matches!(kept.work.halts.get(&halt), Some(Halt::AtLimit(_))));
                if not_at_limit {
                    return Err(Refusal::NotAtItsLimit(halt));
                }
                Event::Done {
                    halt,
                    result: GO_ON.to_string(),
                }
            }
            Act::Resume { why } => {
                person.why = why;
                Event::Resumed
            }
            Act::Cancel { why } => {
                // A cancel is a change of the item, judged as every change is.
                let item = (self.driver.work_or_why(work)).map_err(Refusal::Failed)?.item.number;
                let asked = vec![(item, Asked::Cancel)];
                let mains = self.driver.mains().clone();
                let (_, todos, crowded) =
                    (self.driver.change(now, why.as_deref(), by, asked)).map_err(Refusal::Failed)?;
                acted.crowded = crowded;
                acted.moved = words::moved_mains(&mains, self.driver.mains());
                return Ok((todos, acted));
            }
            Act::EndRound { why } => {
                if !by.is_owner_or_overseer() {
                    return Err(Refusal::EndRoundNeedsOwner);
                }
                if why.trim().is_empty() {
                    return Err(Refusal::EndRoundNeedsWhy);
                }
                let kept = (self.driver.work_or_why(work)).map_err(Refusal::Failed)?;
                let records = &kept.work.records;
                let runs: Vec<RunId> = (records.unended_runs().into_iter())
                    .filter(|run| records.run_open(*run))
                    .filter(|run| {
                        (records.started_of(*run))
                            .is_some_and(|started| kept.cell(&started.cell).is_some_and(|cell| cell.agent))
                    })
                    .collect();
                if runs.is_empty() {
                    return Err(Refusal::NoAgentRound(work));
                }
                person.why = Some(why);
                let mut todos = Vec::new();
                for run in runs {
                    let ended = Event::EndRound { run };
                    todos.extend((self.driver.happened_by(now, work, Some(&person), ended)).map_err(Refusal::Failed)?);
                }
                return Ok((todos, acted));
            }
            Act::CancelMeasure { call, name, place, why } => {
                if !by.is_owner_or_overseer() {
                    return Err(Refusal::CancelMeasureNeedsOwner);
                }
                if why.trim().is_empty() {
                    return Err(Refusal::CancelMeasureNeedsWhy);
                }
                let kept = (self.driver.work_or_why(work)).map_err(Refusal::Failed)?;
                let place = measurement_of(kept.work, call, &name, place)?;
                let cancel = MeasureCancel {
                    work,
                    call,
                    item: kept.item,
                    place,
                    by,
                    why: &why,
                };
                if !self.carriers.tools.cancel_measure(&cancel) {
                    return Err(Refusal::MeasurementEnded);
                }
                person.why = Some(why);
                Event::CancelMeasure { call, place }
            }
            Act::Say { to, words } => {
                let kept = (self.driver.work_or_why(work)).map_err(Refusal::Failed)?;
                // The owner's words go to a cell that takes the owner's messages, a session's to one that takes agents'.
                let owner = *by == Actor::Owner;
                // default: `receiver_of(..).ok()` only fills `reached`, and where it is an error the `Said` event that
                // follows is refused by the engine with the `NoOneSpokenTo` reason.
                acted.reached = engine::spoken::receiver_of(kept.flow, kept.work, &to, owner).ok();
                // Older callers name a cell or line. On a flow with line messages the
                // selected cell identifies the line, but the entry belongs to it
                // even when another cell will take the next delivery.
                if let Some(cell) = &acted.reached
                    && kept.flow.flow.line_input(cell, owner).is_some()
                    && let Some(line) = kept.cell(cell).and_then(|c| c.line.clone())
                {
                    Event::Talked {
                        who: match by {
                            Actor::Owner => work::talk::Who::Owner,
                            Actor::Session(_) | Actor::Architect { .. } => work::talk::Who::Architect,
                            Actor::Line { .. } => unreachable!("a line sends through its own tool"),
                        },
                        to: work::talk::Who::Line(line),
                        after: work::talk::latest(kept.work),
                        text: words,
                    }
                } else {
                    Event::Said { to, words }
                }
            }
            Act::Answer {
                question,
                version,
                option,
                why,
            } => match self.talk_question_named(work, &question) {
                Some(message) => {
                    self.may_answer_in_talk(work, message, by, why.as_deref())?;
                    person.why = why;
                    Event::AnsweredInTalk {
                        message,
                        version,
                        option,
                    }
                }
                None => Event::Answer {
                    question,
                    version,
                    option,
                    why,
                },
            },
            Act::AnswerItemQuestion {
                message,
                version,
                option,
                why,
            } => {
                self.may_answer_in_talk(work, message, by, why.as_deref())?;
                person.why = why;
                Event::AnsweredInTalk {
                    message,
                    version,
                    option,
                }
            }
            Act::Remark {
                question,
                version,
                text,
            } => {
                // Read back once the driver has kept it, as a message of the talk is: a work held at fault keeps
                // nothing more of what happens to it.
                let remarks = |driver: &Driver| driver.work(work).map(|kept| kept.work.remarks.len());
                let kept = (self.driver.work_or_why(work)).map_err(Refusal::Failed)?;
                let before = kept.work.remarks.len();
                let remarked = Event::Remarked {
                    reservation: None,
                    awaits: None,
                    question,
                    version,
                    text,
                };
                let todos = (self.driver.happened_by(now, work, Some(&person), remarked)).map_err(Refusal::Failed)?;
                if remarks(&self.driver) != Some(before + 1) {
                    return Err(Refusal::AtFault(work));
                }
                return Ok((todos, acted));
            }
            Act::Follow { why } => Event::Followed { added: false, why },
            Act::Unfollow { why } => Event::Unfollowed { why },
            Act::Clear { upto } => Event::Cleared { upto: Seq(upto) },
            Act::Mark { of, read } => Event::Marked { of, read },
            Act::Talk { to, after, text } => {
                let who = match by {
                    Actor::Line { .. } => unreachable!("a line sends through its own tool"),
                    Actor::Owner => work::talk::Who::Owner,
                    Actor::Session(_) | Actor::Architect { .. } => work::talk::Who::Architect,
                };
                // The message is the talk's next, and is read back once the driver has kept it: a work held at fault
                // keeps nothing more of what happens to it.
                let kept = (self.driver.work_or_why(work)).map_err(Refusal::Failed)?;
                let latest = work::talk::latest(kept.work);
                let todos = (self
                    .driver
                    .happened_by(now, work, Some(&person), Event::Talked { who, to, after, text }))
                .map_err(Refusal::Failed)?;
                let kept = (self.driver.work(work)).is_some_and(|kept| work::talk::latest(kept.work) == latest + 1);
                if !kept {
                    return Err(Refusal::AtFault(work));
                }
                acted.said = Some(latest + 1);
                return Ok((todos, acted));
            }
        };
        let spoke = matches!(event, Event::Said { .. } | Event::Talked { .. });
        let todos = (self.driver.happened_by(now, work, Some(&person), event)).map_err(Refusal::Failed)?;
        // Words that wake no cell while the work is held back are answered as waiting, and where.
        if spoke {
            acted.held_at = match (self.driver.work(work)).map(|kept| kept.decision()) {
                Some(decide::Decision::Paused { cell } | decide::Decision::Stopped { cell, .. }) => Some(cell),
                _ => None,
            };
        }
        Ok((todos, acted))
    }

    /// Publishes saved changes that affect eligibility before handing out effects or acknowledging the changes.
    fn publish_measurements(&mut self, now: Time) -> Result<(), Fault> {
        let mut cleared = false;
        let driver = &mut self.driver;
        let mut failures = BTreeMap::new();
        let mut updates = Vec::new();
        self.measurements.retain(|work, measurement| {
            let watched = measurement.state.receiver_count() != 0;
            let kept = driver.work(*work);
            let paused = kept.as_ref().is_none_or(held_back);
            let repairs_main = watched
                && kept.is_some_and(|kept| {
                    let (Some(project), Some(id)) = (&kept.item.project, &kept.item.repairs_main) else {
                        return false;
                    };
                    failures
                        .entry(project.clone())
                        .or_insert_with(|| driver.main_failure_ids(project))
                        .contains(id)
                });
            let before = measurement.state.borrow();
            if watched && (before.paused != paused || before.repairs_main != repairs_main) {
                updates.push((measurement.state.clone(), paused, repairs_main));
            }
            if !watched || paused {
                for under in std::mem::take(&mut measurement.waiting) {
                    cleared |= driver.along(*work, under, None);
                }
            }
            watched
        });
        if !updates.is_empty() {
            let _publication = self
                .measurement_publication
                .lock()
                // default: a poisoned lock does not change the saved states published here.
                .unwrap_or_else(PoisonError::into_inner);
            for (state, paused, repairs_main) in updates {
                state.send_modify(|status| {
                    if paused && !status.paused {
                        status.pause_at(now);
                    }
                    status.paused = paused;
                    status.repairs_main = repairs_main;
                });
            }
        }
        if cleared {
            let said = driver
                .note_machines(now, &self.carriers.engine_project)
                .map_err(Fault::Driver)?;
            self.observed |= said > 0;
        }
        Ok(())
    }

    fn watch_measurements(&mut self, work: WorkNumber) -> Option<MeasurementWatch> {
        let kept = self.driver.work(work)?;
        let repairs_main = kept.item.project.as_ref().is_some_and(|project| {
            kept.item
                .repairs_main
                .as_ref()
                .is_some_and(|id| self.driver.main_failure_ids(project).contains(id))
        });
        let status = MeasurementStatus {
            paused: held_back(&kept),
            repairs_main,
            ..MeasurementStatus::default()
        };
        Some(MeasurementWatch {
            receiver: self
                .measurements
                .entry(work)
                .or_insert_with(|| MeasurementProgress {
                    state: watch::Sender::new(status),
                    waiting: BTreeSet::new(),
                })
                .state
                .subscribe(),
            publication: self.measurement_publication.clone(),
        })
    }

    /// Keeps a call of `run_tests` of a work that is held back, said to wait until it goes on, so that nothing is
    /// pushed or run for a work that does nothing with the result; gives whether it was kept. A withdrawal drops the
    /// call it kept, and still goes to the carrier, which answers it as withdrawn.
    fn keep_waiting(&mut self, todo: &Todo) -> bool {
        if let Effect::Withdraw { halt } = &todo.effect {
            self.waiting_calls.remove(&(todo.work, *halt));
            return false;
        }
        let Effect::Halt { halt, .. } = &todo.effect else {
            return false;
        };
        if !asks_for_tests(&todo.effect) || !self.driver.work(todo.work).is_some_and(|kept| held_back(&kept)) {
            return false;
        }
        self.driver
            .along(todo.work, Under::Call(*halt), Some(Along::WaitingForResume));
        self.waiting_calls.insert((todo.work, *halt), todo.clone());
        true
    }

    /// A call of `run_tests` that waited for its work to go on, which does so now; taken from those kept.
    fn call_to_go_on(&mut self) -> Option<Todo> {
        let key = (self.waiting_calls.keys())
            .find(|(work, _)| self.driver.work(*work).is_some_and(|kept| !held_back(&kept)))
            .copied()?;
        let todo = self.waiting_calls.remove(&key)?;
        self.driver.along(key.0, Under::Call(key.1), None);
        Some(todo)
    }

    /// Hands out what is to be done, and gives the driver what the loop answers itself, until nothing is left. A batch
    /// of the tool `act` is made before every other call handed out with it, so that the reads a return asks beside
    /// its batch, `look`, `query` and `version`, see what the batch made.
    fn hand(&mut self, now: Time, todos: Vec<Todo>) -> Result<(), Fault> {
        self.publish_measurements(now)?;
        let (batches, others): (Vec<Todo>, Vec<Todo>) = todos.into_iter().partition(is_batch);
        let mut queue = VecDeque::from(batches);
        queue.extend(others);
        while let Some(todo) = queue.pop_front().or_else(|| self.call_to_go_on()) {
            let Some(todo) = self.behind_batch(todo) else {
                continue;
            };
            if self.keep_waiting(&todo) {
                continue;
            }
            if let Some(todos) = self.conversation_call(now, &todo)? {
                queue.extend(todos);
                continue;
            }
            if let Some(todos) = self.act_call(now, &todo)? {
                self.publish_measurements(now)?;
                queue.extend(todos);
                continue;
            }
            // A ping runs beside no round of its line and no letting go of what its work holds: these wait for the
            // pings that hold them to end, and a round stopped before it was given is not given. Everything else
            // is done beside it.
            match &todo.effect {
                Effect::Ping { line, .. } => self.pinging.entry(todo.work).or_default().begins(line),
                Effect::Stop { run } => {
                    if let Some(pinging) = self.pinging.get_mut(&todo.work) {
                        pinging
                            .held
                            .retain(|(_, t)| !matches!(t.effect, Effect::Round { run: r, .. } if r == *run));
                    }
                }
                Effect::Round { .. } | Effect::Release { .. } => {
                    let line = self.line_of(&todo);
                    if let Some(pinging) = self.pinging.get_mut(&todo.work)
                        && pinging.holds(line.as_deref(), &todo.effect)
                    {
                        pinging.held.push((line, todo));
                        continue;
                    }
                }
                _ => {}
            }
            // What a request of `run_tests` is refused to place measurements on, which the store's observations say.
            let machine_faults = match asks_for_tests(&todo.effect) {
                true => self
                    .driver
                    .machine_faults(&self.carriers.engine_project, todo.work)
                    .map_err(Fault::Driver)?,
                false => Vec::new(),
            };
            // The turns measurements of this call took and no end was kept for, which the call, given again after a stop,
            // takes the turn of a slice whose run it finds on a machine already from: only this call's are read.
            let measurement_turns = match &todo.effect {
                Effect::Halt { halt, .. } if asks_for_tests(&todo.effect) => {
                    self.driver.measurement_turns(todo.work, *halt).map_err(Fault::Driver)?
                }
                _ => store::MeasurementTurns::default(),
            };
            let measurement = if asks_for_tests(&todo.effect) {
                self.watch_measurements(todo.work)
            } else {
                None
            };
            // An agents' round takes the settings in force as it is given and keeps them to its end: what its carrier
            // reports of it is taken under the application of those settings.
            if let Effect::Round { run, cell, .. } = &todo.effect
                && self.takes_settings_as_given(todo.work, cell)
            {
                self.driver.round_given(todo.work, *run);
            }
            let given = match self.give(now, &todo, machine_faults, measurement_turns, measurement) {
                Ok(given) => given,
                // The driver gave something for a work it does not hold: it is at fault, and the loop stops.
                Err(Missing::Work) => {
                    return Err(Fault::Stray {
                        todo,
                        missing: Missing::Work,
                    });
                }
                // The work lacks what it was given something to be done for: the engine pauses that work alone.
                Err(missing) => {
                    queue.extend(self.lacking(now, todo, missing)?);
                    continue;
                }
            };
            if let Some(event) = given {
                queue.extend(self.give_event(now, todo.work, event)?);
            }
        }
        Ok(())
    }

    /// Gives the driver what a carrier gave of a work, or what the loop answered itself, and gives what it gives for it
    /// ([`Service::carried`]).
    fn give_event(&mut self, now: Time, work: WorkNumber, event: Event) -> Result<Vec<Todo>, Fault> {
        let from = Source::of_carrier(&event);
        // Kept for the store not taking it, which the driver, taking the event, cannot give back.
        let kept = event.clone();
        let given = self.driver.happened(now, work, event);
        self.carried(now, work, &from, kept, given)
    }

    /// Gives the driver an event of a work as [`Service::give_event`] does, and says whether the work kept it: the
    /// count `count` reads off the work, which the event is to raise, rose, and the event was not held back for the
    /// store. An event the store did not take is held to be given again once the owner lets the work on; one asked about
    /// here is not, for what waits for the answer does not go on without it, and given again it would keep what was
    /// never done.
    fn give_event_asked_if_kept(
        &mut self,
        now: Time,
        work: WorkNumber,
        event: Event,
        count: fn(&work::Work) -> usize,
    ) -> Result<(bool, Vec<Todo>), Fault> {
        // default: a work the driver does not hold has kept nothing, so none is counted, before and after alike.
        let kept_of = |this: &Self| this.driver.work(work).map_or(0, |kept| count(kept.work));
        // default: a work with nothing held back holds none, and none is the count of what is held.
        let held_of = |this: &Self| this.held_events.get(&work).map_or(0, Vec::len);
        let (kept_before, held_before) = (kept_of(self), held_of(self));
        let todos = self.give_event(now, work, event)?;
        let kept = kept_of(self) > kept_before && held_of(self) == held_before;
        if !kept && let Some(events) = self.held_events.get_mut(&work) {
            events.truncate(held_before);
            if events.is_empty() {
                self.held_events.remove(&work);
            }
        }
        Ok((kept, todos))
    }

    /// Confirms an isolated end only after the target kept it. A held end retains the waiting sender.
    fn give_trial_end(
        &mut self,
        now: Time,
        work: WorkNumber,
        event: Event,
        kept: oneshot::Sender<bool>,
    ) -> Result<Vec<Todo>, Fault> {
        if self.held_events.contains_key(&work) && self.waits_for_resume(work) {
            let events = self.held_events.get_mut(&work).expect("the work holds events");
            events.push(HeldEvent::TrialEnd { event, kept });
            return Ok(Vec::new());
        }
        let Event::ForkRead {
            run,
            round,
            took,
            reading,
            ..
        } = &event
        else {
            unreachable!("an isolated fork end");
        };
        let from = Source::of_carrier(&event);
        let mut retried = false;
        loop {
            let before = self.driver.work(work).map(|held| held.work.forked.len());
            let given = self.driver.happened(now, work, event.clone());
            let saved = before.and_then(|before| self.driver.work(work)?.work.forked.get(before));
            if saved.is_some_and(|end| {
                (end.run, end.round, end.took, end.reading.as_deref()) == (*run, *round, *took, Some(reading.as_ref()))
            }) {
                // default: A task that stopped waiting still has its durable end.
                let _ = kept.send(true);
                return self.carried(now, work, &from, event, given);
            }
            let wait = self.waits_for_resume(work);
            if !wait && !retried && matches!(given, Err(Failed::Unsaved(_))) {
                // The driver reloaded the work after this failure. A stopped target gets one more attempt on it.
                retried = true;
                continue;
            }
            let todos = self.pause_trial(now, work, &from, given)?;
            if wait {
                self.held_events
                    .entry(work)
                    .or_default()
                    .push(HeldEvent::TrialEnd { event, kept });
            } else {
                // default: A caller that left needs no failure reply. The durable start can still be recovered.
                let _ = kept.send(false);
            }
            return Ok(todos);
        }
    }

    /// Whether what is held for the work waits for it to be let on: an ended work, and one that is stopping, is let on by
    /// nothing.
    fn waits_for_resume(&self, work: WorkNumber) -> bool {
        self.driver.work(work).is_some_and(|held| {
            !matches!(held.decision(), decide::Decision::Ended(_)) && decide::stopping(&held.work.records).is_none()
        })
    }

    /// Finishes with what is held for a work that nothing lets on, as when it was cancelled. What it lacked is dropped,
    /// for nothing of it is to be done, and so is the end of a halt that has its result, as a wait withdrawn with the
    /// work has. The rest of what the store did not take of it is given once more, so that a round that ended is not left
    /// under way for ever; what the store does not take again is dropped, as the pause or the observation of it says.
    fn finish_held(&mut self) -> Result<(), Fault> {
        let works: BTreeSet<WorkNumber> = (self.held_back.keys().chain(self.held_events.keys()))
            .copied()
            .filter(|work| !self.waits_for_resume(*work))
            .collect();
        for work in works {
            // default: a work with only what it lacked held has no event to give.
            for event in self.held_events.remove(&work).unwrap_or_default() {
                // Given again, it would be refused, and the refusal said as an observation.
                if let HeldEvent::Happened(Event::Done { halt, .. }) = &event
                    && (self.driver.work(work)).is_some_and(|kept| kept.work.records.done_at(*halt).is_some())
                {
                    continue;
                }
                let now = self.now()?;
                let todos = self.give_one(now, work, event)?;
                self.hand(now, todos)?;
                self.held_events.remove(&work);
            }
            self.held_back.remove(&work);
        }
        Ok(())
    }

    /// Rechecks the calling halt and its project every time the result is given, including after a failed save.
    fn give_trial_result(
        &mut self,
        now: Time,
        work: WorkNumber,
        call: HaltId,
        target: WorkNumber,
        result: String,
    ) -> Result<Vec<Todo>, Fault> {
        let cut = {
            // default: Each registration is whole even if a task panicked while holding the lock.
            let mut forks = self.forking.lock().unwrap_or_else(PoisonError::into_inner);
            let cut = match forks.get(&(work, call)) {
                Some(Forking::Running { cut, .. }) => *cut.borrow(),
                Some(Forking::TrialResultPending { cut }) => *cut,
                _ => false,
            };
            forks.insert((work, call), Forking::TrialResultPending { cut });
            cut
        };
        let forget = |this: &Self| {
            this.forking
                .lock()
                // default: Each registration is whole even if a task panicked while holding the lock.
                .unwrap_or_else(PoisonError::into_inner)
                .remove(&(work, call));
        };
        let ready = match trial_call(&self.driver, work, call) {
            TrialCall::Answered => {
                forget(self);
                return Ok(Vec::new());
            }
            TrialCall::Withdrawn => self.carriers.halts.withdrawn.clone(),
            TrialCall::Wanted if cut => self.carriers.halts.withdrawn.clone(),
            TrialCall::Wanted => match trial_project(&self.driver, work, target) {
                Ok(_) => result.clone(),
                Err(problem) => {
                    let Some(tool) = &self.carriers.fork_tool else {
                        return Ok(Vec::new());
                    };
                    fork_tool::failure(
                        tool,
                        "",
                        &ForkFailed::before_start("The recorded project could not authorize the trial.", problem),
                    )
                }
            },
        };
        let held = HeldEvent::TrialResult { call, target, result };
        if let Some(events) = self.held_events.get_mut(&work) {
            events.push(held);
            return Ok(Vec::new());
        }
        let event = Event::Done {
            halt: call,
            result: ready,
        };
        let given = self.driver.happened(now, work, event.clone());
        if matches!(trial_call(&self.driver, work, call), TrialCall::Answered) {
            forget(self);
            return self.carried(now, work, &Source::of_carrier(&event), event, given);
        }
        let todos = self.pause_trial(now, work, &Source::of_carrier(&event), given)?;
        self.held_events.entry(work).or_default().push(held);
        Ok(todos)
    }

    /// Give the usual work-local account of a trial event the driver did not keep.
    fn pause_trial(
        &mut self,
        now: Time,
        work: WorkNumber,
        from: &Source,
        given: Result<Vec<Todo>, Failed>,
    ) -> Result<Vec<Todo>, Fault> {
        match given {
            Err(Failed::Unsaved(fault)) => self.unsaved(now, work, &fault, None),
            Err(Failed::Refused { refused, .. }) => {
                let paused = self
                    .driver
                    .pause_refused(now, work, from, &refused, &self.carriers.engine_project)
                    .map_err(Fault::Driver)?;
                self.observed |= paused.observed;
                Ok(paused.todos)
            }
            Err(failed @ Failed::Unreadable { work: unread, .. }) => self.unread(now, unread, from, &failed),
            Err(failed) => Err(answer(work, failed)),
            Ok(todos) => Ok(todos),
        }
    }

    /// Gives again what the store did not take of a work, in the order it came. If one is held again, the rest
    /// goes back with it.
    fn give_held(&mut self, now: Time, work: WorkNumber, events: Vec<HeldEvent>) -> Result<(), Fault> {
        for event in events {
            if let Some(held) = self.held_events.get_mut(&work) {
                held.push(event);
                continue;
            }
            let todos = self.give_one(now, work, event)?;
            self.hand(now, todos)?;
        }
        Ok(())
    }

    /// Gives again one thing held for a work.
    fn give_one(&mut self, now: Time, work: WorkNumber, event: HeldEvent) -> Result<Vec<Todo>, Fault> {
        match event {
            HeldEvent::Happened(event) => self.give_event(now, work, event),
            HeldEvent::TrialEnd { event, kept } => self.give_trial_end(now, work, event, kept),
            HeldEvent::TrialResult { call, target, result } => self.give_trial_result(now, work, call, target, result),
        }
    }

    /// What the driver gave for what a carrier gave of a work, or for what the loop answered itself, which was this
    /// event. A work that refuses it is paused by the engine, saying from where it came and why it was refused, or,
    /// where it had ended, the engine adds an observation which says it, and the other works go on. Where the store
    /// did not take it as the work was held, the work is paused or the observation is added in the same way, and the
    /// event is given again once the owner lets the work on. Where the records of a work that ended cannot be read, an
    /// observation says it and the event is dropped ([`Service::unread`]). Only a driver that stopped, or a carrier that
    /// gave of a work there is none of, stops the loop.
    fn carried(
        &mut self,
        now: Time,
        work: WorkNumber,
        from: &Source,
        event: Event,
        given: Result<Vec<Todo>, Failed>,
    ) -> Result<Vec<Todo>, Fault> {
        match given {
            Ok(todos) => Ok(todos),
            Err(Failed::Refused { refused, .. }) => {
                let engine = &self.carriers.engine_project;
                let paused = (self.driver.pause_refused(now, work, from, &refused, engine)).map_err(Fault::Driver)?;
                self.observed |= paused.observed;
                Ok(paused.todos)
            }
            Err(Failed::Unsaved(fault)) => self.unsaved(now, work, &fault, Some(event)),
            Err(failed @ Failed::Unreadable { work: unread, .. }) => self.unread(now, unread, from, &failed),
            Err(failed) => Err(answer(work, failed)),
        }
    }

    /// The engine's answer to what came of a work that ended and whose records cannot be read: it adds an observation
    /// which says from where it came, why it was not taken, and that nothing of it was kept. It is not held to be given
    /// again, since nothing lets an ended work on. The end of a fork is not lost so: a work with an open fork is held
    /// whole.
    fn unread(&mut self, now: Time, work: WorkNumber, from: &Source, failed: &Failed) -> Result<Vec<Todo>, Fault> {
        let why = format!("{}. Nothing of what came was kept", words::failed_words(failed));
        let engine = &self.carriers.engine_project;
        let paused = (self.driver)
            .pause_refused(now, work, from, &engine::Refused::Unreadable(why), engine)
            .map_err(Fault::Driver)?;
        self.observed |= paused.observed;
        Ok(paused.todos)
    }

    /// The engine's answer to a save the store did not take as the work was held, nothing of what happened being kept:
    /// it pauses the work, saying why, or, where the work had ended, adds an observation which says it. What a carrier
    /// gave, the `event`, is held to be given again once the owner lets the work on, which the pause does not give.
    fn unsaved(
        &mut self,
        now: Time,
        work: WorkNumber,
        fault: &store::Fault,
        event: Option<Event>,
    ) -> Result<Vec<Todo>, Fault> {
        let engine = &self.carriers.engine_project;
        let paused = (self.driver.pause_unsaved(now, work, fault, engine)).map_err(Fault::Driver)?;
        self.observed |= paused.observed;
        if let Some(event) = event
            && !paused.observed
        {
            self.held_events
                .entry(work)
                .or_default()
                .push(HeldEvent::Happened(event));
        }
        Ok(paused.todos)
    }

    /// The engine's answer to a todo that names what its work lacks: it pauses the work, saying what was to be done and
    /// what it lacks, or, where the work had ended, adds an observation which says it. A todo of a work that is paused
    /// is kept, to be given again once the owner lets the work on, which the pause itself does not give.
    fn lacking(&mut self, now: Time, todo: Todo, missing: Missing) -> Result<Vec<Todo>, Fault> {
        let lacks = match missing {
            Missing::Work => unreachable!("a todo of a work there is none of stops the loop"),
            Missing::Flow(flow) => Lacks::Flow(flow),
            Missing::Cell(cell) => Lacks::Cell(cell),
            Missing::Run(run) => Lacks::Run(run),
            Missing::Given(run) => Lacks::Given(run),
            Missing::Halt(call) => Lacks::Halt(call),
            Missing::Records(why) => Lacks::Records(why),
        };
        let engine = &self.carriers.engine_project;
        let paused = (self.driver.pause_stray(now, todo.work, &todo.effect, &lacks, engine)).map_err(Fault::Driver)?;
        self.observed |= paused.observed;
        if !paused.observed {
            self.held_back.entry(todo.work).or_default().push(todo);
        }
        Ok(paused.todos)
    }

    /// The line whose session the round of the todo runs in, as the version of the flow the work is on places its cell;
    /// none of any other todo, and of a round of an engine's act or of a cell that version has not.
    fn line_of(&self, todo: &Todo) -> Option<String> {
        let Effect::Round { cell, .. } = &todo.effect else {
            return None;
        };
        let kept = self.driver.work(todo.work)?;
        let flow = self.flows.get(&kept.head.flow)?;
        cell_spec(flow, cell)?.line.clone()
    }

    /// Gives one todo to what carries it out, with what it needs read from the driver now; or gives what the loop
    /// answers to it itself, as it stands at `now`.
    fn give(
        &self,
        now: Time,
        todo: &Todo,
        machine_faults: Vec<driver::machine_fault::NotPlaced>,
        measurement_turns: store::MeasurementTurns,
        measurement: Option<MeasurementWatch>,
    ) -> Result<Option<Event>, Missing> {
        let work = todo.work;
        let kept = self.driver.work_or_why(work).map_err(|failed| match failed {
            Failed::Unreadable { .. } => Missing::Records(words::failed_words(&failed)),
            _ => Missing::Work,
        })?;
        let flow = (self.flows.get(&kept.head.flow).cloned()).ok_or_else(|| Missing::Flow(kept.head.flow.clone()))?;
        let records = &kept.work.records;
        let round = |run, cell: &CellId, number, given| -> Result<(Round, Kind), Missing> {
            let spec = cell_spec(&flow, cell).ok_or_else(|| Missing::Cell(cell.clone()))?;
            let lines = self.driver.lines(work, spec);
            let known_tests = known_for(spec.kind, || self.driver.merged_tests(work));
            let ahead = match spec.kind {
                Kind::Engine => self.driver.ahead_works(work),
                Kind::Agent => BTreeMap::new(),
            };
            let round = Round {
                work,
                flow: flow.clone(),
                cell: spec.clone(),
                run,
                number,
                given,
                item: kept.item.clone(),
                kept: Arc::new(kept.work.clone()),
                lines,
                known_tests,
                ahead,
                account: self.account_of(kept.item),
                named_items: BTreeMap::new(),
                project_notice: None,
            };
            Ok((round, spec.kind))
        };
        match &todo.effect {
            Effect::Round {
                run,
                cell,
                number,
                given,
            } => {
                let (mut round, kind) = round(*run, cell, *number, given.clone())?;
                round.named_items = self.named_items(now, &round);
                if round.cell.project_notice(&flow).is_some()
                    && !engine::replies_only(&flow, &round.kept, *run)
                    && let Some(project) = round.item.project.as_deref()
                {
                    round.project_notice = self
                        .driver
                        .project_notice(project)
                        .map_err(|fault| Missing::Records(fault.to_string()))?
                        .and_then(|notice| notice.text.map(|text| (notice.revision, text)));
                }
                let reply = RoundReply::new(work, *run, self.to.clone());
                self.rounds(kind).give(round, reply);
            }
            Effect::Ping { line, session } => {
                let ping = Ping {
                    work,
                    flow,
                    line: line.clone(),
                    session: *session,
                    item: kept.item.clone(),
                    kept: Arc::new(kept.work.clone()),
                    account: self.account_of(kept.item),
                };
                let reply = PingReply::new(work, line.clone(), *session, self.to.clone());
                self.carriers.agents.ping(ping, reply);
            }
            Effect::Stop { run } => {
                let started = (records.started.iter().find(|s| s.run == *run)).ok_or(Missing::Run(*run))?;
                let number = records.rounds_of(*run).0;
                let given = (kept.work.given.get(&(*run, number))).ok_or(Missing::Given(*run))?;
                let (round, kind) = round(*run, &started.cell, number, given.clone())?;
                let reply = RoundReply::new(work, *run, self.to.clone());
                self.rounds(kind).stop(round, reply);
            }
            Effect::Tell { run, telling } => {
                let started = (records.started.iter().find(|s| s.run == *run)).ok_or(Missing::Run(*run))?;
                let number = records.rounds_of(*run).0;
                let given = (kept.work.given.get(&(*run, number))).ok_or(Missing::Given(*run))?;
                let (round, kind) = round(*run, &started.cell, number, given.clone())?;
                let mut telling = (**telling).clone();
                // An entry that names an item is put into the round as a round is given it: the message or the choice
                // it points to.
                let named = (round.flow.blocks.get(&telling.block)).and_then(|b| b.item_named(&telling.entry));
                if let Some(item) = named.and_then(ItemNumber::from_written)
                    && let Some(version) = telling.versions.first().cloned()
                    && let Some(said) =
                        (self.talk_answer(&round, &version, item)).or_else(|| self.talk_message(&round, &version, item))
                {
                    telling.entry = said;
                }
                self.rounds(kind).tell(round, telling);
            }
            // A fork is asked of the session of a round of another work, which only the loop reads.
            Effect::Halt {
                halt: call,
                what: Halt::Asked(Ask::Tool { name, input }),
                ..
            } if name == driver::timed::FORK && self.carriers.fork_tool.is_some() => {
                return Ok(self.ask_fork(work, *call, input));
            }
            // The views of the items are worked out from the driver, which only the loop holds, as they stand now: the
            // call has its result at once, or once the host its views read was read.
            Effect::Halt {
                halt: call,
                what: Halt::Asked(Ask::Tool { name, input }),
                ..
            } if name == LOOK && self.carriers.views.is_some() => {
                return Ok(self.views(now, (work, kept.item.project.as_deref()), *call, input));
            }
            Effect::Halt {
                halt,
                what: Halt::Asked(Ask::Tool { name, input }),
                ..
            } if name == item_text::NAME && self.carriers.item_text_tool.is_some() => {
                let tool = self.carriers.item_text_tool.as_ref().expect("the tool is configured");
                let result = item_text::answer(&self.driver, tool, input);
                return Ok(Some(Event::Done { halt: *halt, result }));
            }
            Effect::Halt {
                halt: call,
                run,
                what: Halt::Asked(Ask::Tool { name, input }),
            } => {
                let order = ToolCall {
                    work,
                    flow,
                    run: *run,
                    call: *call,
                    name: name.clone(),
                    input: input.clone(),
                    item: kept.item.clone(),
                    kept: Arc::new(kept.work.clone()),
                    measurement,
                    test_time: (name == driver::timed::RUN_TESTS)
                        .then(|| self.driver.test_time(work))
                        .flatten(),
                    fast_medians: Arc::new(match name == driver::timed::RUN_TESTS {
                        true => self.driver.fast_medians(work),
                        false => BTreeMap::new(),
                    }),
                    fast_usual: match name == driver::timed::RUN_TESTS {
                        true => self.driver.fast_usual(work, input),
                        false => Arc::default(),
                    },
                    queue_lines: match name == driver::timed::RUN_TESTS {
                        true => self.driver.queue_thresholds(),
                        false => Arc::default(),
                    },
                    red_on_main: if name == driver::timed::RUN_TESTS {
                        self.driver.red_tests(work)
                    } else {
                        Vec::new()
                    },
                    red_checks_on_main: if name == driver::timed::RUN_TESTS {
                        self.driver.red_checks(work)
                    } else {
                        Vec::new()
                    },
                    built_on: self.driver.built_on_for_call(work, name),
                    machine_faults,
                    turns_without_end: measurement_turns.unfinished,
                    ended_turns: measurement_turns.ended,
                };
                self.carriers
                    .tools
                    .call(order, CallReply::new(work, *call, self.to.clone()));
            }
            // The engine's wait has its result once its time has come.
            Effect::Halt {
                halt,
                what: Halt::Wait { until, .. },
                ..
            } => {
                let (after, to, halt) = (self.until(*until), self.to.clone(), *halt);
                tokio::spawn(async move {
                    tokio::time::sleep(after).await;
                    // default: the send fails only where the loop has ended, and the halt is handed out again when the
                    // process starts again.
                    let _ = to.send(Message::Due { work, halt });
                });
            }
            // A run at its limit waits for the owner's answer.
            Effect::Halt { .. } => {}
            Effect::Withdraw { halt: call } => match kept.work.halts.get(call) {
                // A fork under way is told to stop. An isolated fork's charge is saved separately from this reply.
                Some(Halt::Asked(Ask::Tool { name, .. }))
                    if name == driver::timed::FORK && self.carriers.fork_tool.is_some() =>
                {
                    // default: a poisoned lock is taken over, as each entry of the table is whole once it is inserted.
                    let forks = self.forking.lock().unwrap_or_else(PoisonError::into_inner);
                    match forks.get(&(work, *call)) {
                        Some(Forking::Running { cut, isolated }) => {
                            cut.send_replace(true);
                            if !isolated {
                                return Ok(None);
                            }
                        }
                        Some(Forking::Replied) => return Ok(None),
                        Some(Forking::TrialResultPending { .. }) | None => {}
                    }
                    return Ok(records.done_at(*call).is_none().then(|| Event::Done {
                        halt: *call,
                        result: self.carriers.halts.withdrawn.clone(),
                    }));
                }
                // A call of the views is answered as it is handed out, or once the host it reads was read: one not
                // answered was never handed out in this process, or waits for the host, and is answered as withdrawn
                // here, what the host says after being dropped. One answered keeps its answer, whether or not the
                // work holds its text.
                Some(Halt::Asked(Ask::Tool { name, .. })) if name == LOOK && self.carriers.views.is_some() => {
                    let answered = records.done.iter().any(|done| done.halt == *call);
                    return Ok((!answered).then(|| Event::Done {
                        halt: *call,
                        result: self.carriers.halts.withdrawn.clone(),
                    }));
                }
                // A batch is made as its call is handed out, and kept with its result, so a call with no result made
                // nothing: it is answered as withdrawn here, and nothing of it is made.
                Some(Halt::Asked(Ask::Tool { name, .. }))
                    if name == driver::batch::ACT && self.carriers.acting.is_some() =>
                {
                    let answered = records.done.iter().any(|done| done.halt == *call);
                    return Ok((!answered).then(|| Event::Done {
                        halt: *call,
                        result: self.carriers.halts.withdrawn.clone(),
                    }));
                }
                Some(Halt::Asked(Ask::Tool { name, input })) => {
                    let called = (records.halted.iter().find(|c| c.halt == *call)).ok_or(Missing::Halt(*call))?;
                    let order = ToolCall {
                        work,
                        flow,
                        run: called.run,
                        call: *call,
                        name: name.clone(),
                        input: input.clone(),
                        item: kept.item.clone(),
                        kept: Arc::new(kept.work.clone()),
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
                    };
                    self.carriers
                        .tools
                        .withdraw(order, CallReply::new(work, *call, self.to.clone()));
                }
                Some(Halt::Asked(Ask::Person { .. }) | Halt::AtLimit(_) | Halt::Wait { .. }) => {
                    return Ok(Some(Event::Done {
                        halt: *call,
                        result: self.carriers.halts.withdrawn.clone(),
                    }));
                }
                None => return Err(Missing::Halt(*call)),
            },
            // The engine's acts make the work's branch and worktree, and its pull request where the host has them.
            Effect::Release { end } => {
                let release = Release {
                    work,
                    end: *end,
                    completion_proof: (*end == decide::End::Completed)
                        .then(|| kept.completion_proof())
                        .flatten(),
                    flow,
                    item: kept.item.clone(),
                    kept: Arc::new(kept.work.clone()),
                };
                self.carriers
                    .acts
                    .release(release, ReleaseReply::new(work, self.to.clone()));
            }
        }
        Ok(None)
    }

    /// Resolve each delivered reference independently. Append the bounded work
    /// details only to the latest entry for each item, even on a busy talk.
    fn named_items(&self, now: Time, round: &Round) -> BTreeMap<(BlockId, Seq), String> {
        let asking = (round.work, round.item.project.as_deref());
        let named = context::named_item_entries(&round.flow, &round.kept, round.run, round.number);
        let latest = context::latest_named_items(&named);
        named
            .into_iter()
            .filter_map(|(version, item)| {
                let item = ItemNumber::from_written(&item)?;
                // An entry of the owner's choice names its question, version and option; every other names a message.
                let said = self
                    .talk_answer(round, &version, item)
                    .or_else(|| self.talk_message(round, &version, item));
                let view = self
                    .carriers
                    .views
                    .as_ref()
                    .filter(|_| latest.contains_key(&version))
                    .map(|views| views.item(&self.driver, now, asking, item));
                let contents = match (said, view) {
                    (Some(said), Some(view)) => format!("{said}\n\n{view}"),
                    (Some(text), None) | (None, Some(text)) => text,
                    (None, None) => return None,
                };
                Some((version, contents))
            })
            .collect()
    }

    /// The work of the item, where the item is of this project.
    fn of_project(&self, item: ItemNumber, project: Option<&str>) -> Option<WorkNumber> {
        let number = self.driver.work_of_item(item)?;
        let listed = self.driver.work_listed(number)?;
        (listed.item.project.as_deref()? == project?).then_some(number)
    }

    /// Why the records of the work cannot be read, as a sentence; none where they can.
    fn unreadable(&self, number: WorkNumber) -> Option<String> {
        match self.driver.work_or_why(number) {
            Err(failed @ Failed::Unreadable { .. }) => Some(Refusal::Failed(failed).to_string()),
            _ => None,
        }
    }

    /// The message a talk entry names, read independently of the paged item view, with the header that says what to do
    /// with it: of the owner's, whether the architect's answers on the item cover it already.
    fn talk_message(&self, round: &Round, version: &(BlockId, Seq), item: ItemNumber) -> Option<String> {
        use driver::entries::{TALK_AGENT, TALK_DETAILS, TALK_MISSING, TALK_OWNER, TALK_REPLIED, TALKS, talk_number};
        let block = round.flow.blocks.get(&version.0)?;
        if block.writers.outside.as_deref() != Some(TALKS) {
            return None;
        }
        // default: of an entry that cannot be read nothing is said, and the round is refused as it is given that
        // version.
        let content = round.kept.content(&version.0, version.1).ok()?;
        let number = self.of_project(item, round.item.project.as_deref());
        if let Some(why) = number.and_then(|number| self.unreadable(number)) {
            return Some(why);
        }
        let referenced = || {
            let content = content.as_deref()?;
            let n = talk_number(block, content)?;
            let number = number?;
            let target = self.driver.work(number)?;
            let message = work::talk::message(target.work, n).filter(|m| m.to == work::talk::Who::Architect)?;
            // default: a work whose words cannot be read has no answer of the architect's that covers the message.
            let answered =
                (self.driver.words(number)).and_then(|w| w.answered_by.get(work::talk::Who::Architect.name()));
            Some((message, answered.is_some_and(|&after| after >= n)))
        };
        let Some((message, replied)) = referenced() else {
            return Some(block.writes.must(TALK_MISSING).to_owned());
        };
        let key = match (&message.who, replied) {
            (work::talk::Who::Owner, true) => TALK_REPLIED,
            (work::talk::Who::Owner, false) => TALK_OWNER,
            _ => TALK_AGENT,
        };
        let header = flow::agents::fill(block.writes.must(key), &[("sender", message.who.name())]);
        Some(flow::agents::fill(
            block.writes.must(TALK_DETAILS),
            &[
                ("message", &message.n.to_string()),
                ("sender", message.who.name()),
                ("header", &header),
                ("words", &message.text),
            ],
        ))
    }

    /// Reads the exact answer named by a talk entry, independently of the paged item view.
    fn talk_answer(&self, round: &Round, version: &(BlockId, Seq), item: ItemNumber) -> Option<String> {
        use driver::entries::{TALK_ANSWER, TALK_ANSWER_DETAILS, TALK_ANSWER_UNAVAILABLE, TALK_ANSWER_WHY, TALKS};
        use flow::agents::{fill, filled_place};

        let block = round.flow.blocks.get(&version.0)?;
        if block.writers.outside.as_deref() != Some(TALKS) {
            return None;
        }
        let reference = block.writes.get(TALK_ANSWER)?;
        // default: an entry that cannot be read is left to the round's own reading of it.
        let content = round.kept.content(&version.0, version.1).ok().flatten()?;
        let part = |name| {
            let value = filled_place(reference, content.trim_end_matches('\n'), name)?;
            // default: a value that cannot be a reference number does not identify an item answer.
            value.parse::<u64>().ok()
        };
        let message = part("message")?;
        let question_version = part("version")?;
        let option = part("option")?;
        // default: an entry written by a flow that named no chooser was the owner's.
        let chooser = filled_place(reference, content.trim_end_matches('\n'), "chooser").unwrap_or("The owner");
        let number = self.of_project(item, round.item.project.as_deref());
        if let Some(why) = number.and_then(|number| self.unreadable(number)) {
            return Some(why);
        }
        let read = || {
            let found = self.driver.work(number?)?;
            let question = work::talk::question(found.work, message)?;
            let accepted = work::talk::answer(found.work, message, question_version)?;
            if question.version != question_version || accepted.option != option {
                return None;
            }
            let chosen = question.option(option)?;
            let mut details = fill(
                block.writes.must(TALK_ANSWER_DETAILS),
                &[
                    ("chooser", chooser),
                    ("ask", &question.ask),
                    ("does", &chosen.way.does),
                    ("follows", &chosen.way.follows),
                ],
            );
            let why = found.work.acted_for(accepted.at).and_then(|acted| acted.why.as_deref());
            if let Some(why) = why {
                details = format!(
                    "{details}\n{}",
                    fill(block.writes.must(TALK_ANSWER_WHY), &[("why", why)])
                );
            }
            let action = match chosen.action {
                work::talk::ChoiceAction::Record => return Some(details),
                work::talk::ChoiceAction::Unhold => "answer_unhold",
                work::talk::ChoiceAction::KeepOnHold => "answer_keep_on_hold",
                work::talk::ChoiceAction::Cancel => "answer_cancel",
            };
            Some(format!("{details}\n{}", block.writes.must(action)))
        };
        // default: a broken reference is reported in the entry that named it.
        Some(read().unwrap_or_else(|| block.writes.must(TALK_ANSWER_UNAVAILABLE).to_owned()))
    }

    /// Asks the fork a call of the tool `fork` asks for, in a task of its own, which answers the call once the fork
    /// has ended: with what the fork wrote in the block asked, in the words of the tool's file ([`fork_tool::result`]).
    /// What the request asks that cannot be asked, or a work there is none of, is the call's result at once.
    fn ask_fork(&self, work: WorkNumber, call: HaltId, input: &str) -> Option<Event> {
        // default: the caller names the tool only where the carriers have its words.
        let words = self.carriers.fork_tool.clone()?;
        let done = |result: String| Some(Event::Done { halt: call, result });
        let request: fork_tool::Request = match serde_json::from_str(input) {
            Ok(request) => request,
            Err(e) => return done(fork_tool::said(&words, "unreadable", &[("error", &e.to_string())])),
        };
        if let Some(error) = request.unknown() {
            return done(fork_tool::said(&words, "unreadable", &[("error", &error)]));
        }
        let target = WorkNumber(request.work);
        let asked = match request.asked() {
            Ok(asked) => asked,
            Err(error) => return done(fork_tool::said(&words, "unreadable", &[("error", &error)])),
        };
        match &asked {
            fork_tool::Asked::Preview { read_tree: true, .. } => {
                return done(fork_tool::said(&words, "preview_read_tree", &[]));
            }
            &fork_tool::Asked::Preview { run, round, .. } => {
                self.ask_preview(work, call, (target, RunId(run), round), words);
                return None;
            }
            fork_tool::Asked::Question(question) if question.read_tree => {
                self.ask_tree_trial(work, call, target, question.clone(), words);
                return None;
            }
            fork_tool::Asked::Question(_) | fork_tool::Asked::Resend(_) => {}
        }
        let (cut_by, cut) = watch::channel(false);
        let cut_seen = cut.clone();
        let teller = ForkTeller::new(target, self.to.clone()).asked_by(work);
        // The block the answer is read from; a resent message asks for none.
        let (into, prepared) = match asked {
            fork_tool::Asked::Question(question) => {
                let into = question.into;
                let asked = (question.question, into.clone());
                let prepared = fork_of(
                    &self.driver,
                    (target, RunId(question.run), question.round),
                    asked,
                    (teller, cut),
                );
                (Some(into), prepared)
            }
            fork_tool::Asked::Resend(resend) => {
                let prepared = prepare_resend(&self.driver, work, target, &resend, (teller, cut));
                (None, prepared)
            }
            // default: a preview was answered above and asks no fork.
            fork_tool::Asked::Preview { .. } => return None,
        };
        let fork = match prepared {
            None => return done(fork_tool::said(&words, "no_work", &[("work", &target.to_string())])),
            Some(Err(failed)) => {
                // default: a resend names no block, and no refusal of one names it.
                return done(fork_tool::failure(&words, into.as_deref().unwrap_or_default(), &failed));
            }
            Some(Ok(fork)) => fork,
        };
        let key = (work, call);
        // default: a poisoned lock is taken over, as each entry of the table is whole once it is inserted.
        (self.forking.lock().unwrap_or_else(PoisonError::into_inner)).insert(
            key,
            Forking::Running {
                cut: cut_by,
                isolated: false,
            },
        );
        let (agents, to, forks) = (self.carriers.agents.clone(), self.to.clone(), self.forking.clone());
        let (reply, withdrawn) = (
            CallReply::new(work, call, self.to.clone()),
            self.carriers.halts.withdrawn.clone(),
        );
        tokio::spawn(async move {
            let asked = run_fork(agents, to, fork).await;
            let result = match *cut_seen.borrow() {
                true => withdrawn,
                false => match &into {
                    Some(into) => fork_tool_result(&words, into, &asked),
                    None => fork_tool::resent(&words, &asked),
                },
            };
            // default: a poisoned lock is taken over, as each entry of the table is whole once it is inserted.
            (forks.lock().unwrap_or_else(PoisonError::into_inner)).insert(key, Forking::Replied);
            reply.done(result);
        });
        None
    }

    /// Answers a call that asks what a fork of a round would find ([`Handle::fork_preview`]), in a task of its own, as
    /// a fork is answered: it starts no program and keeps nothing with the work forked.
    fn ask_preview(
        &self,
        work: WorkNumber,
        call: HaltId,
        (target, run, round): (WorkNumber, RunId, Option<usize>),
        words: flow::agents::Tool,
    ) {
        let key = (work, call);
        let (sender, cut) = watch::channel(false);
        // default: a poisoned lock is taken over, as each entry of the table is whole once it is inserted.
        (self.forking.lock().unwrap_or_else(PoisonError::into_inner)).insert(
            key,
            Forking::Running {
                cut: sender,
                isolated: false,
            },
        );
        let handle = self.handle();
        let forks = self.forking.clone();
        let (reply, withdrawn) = (
            CallReply::new(work, call, self.to.clone()),
            self.carriers.halts.withdrawn.clone(),
        );
        tokio::spawn(async move {
            let previewed = handle.fork_preview(target, run, round).await;
            let result = match previewed {
                _ if *cut.borrow() => withdrawn,
                Ok(None) => fork_tool::said(&words, "no_work", &[("work", &target.to_string())]),
                Ok(Some(Ok(preview))) => fork_tool::previewed(&words, &preview),
                Ok(Some(Err(failed))) => fork_tool::failure(&words, "", &failed),
                // default: the driver could not be read, so nothing is known to say of the round.
                Err(_) => fork_tool::said(&words, "task_failed", &[]),
            };
            // default: a poisoned lock is taken over, as each entry of the table is whole once it is inserted.
            (forks.lock().unwrap_or_else(PoisonError::into_inner)).insert(key, Forking::Replied);
            reply.done(result);
        });
    }

    fn ask_tree_trial(
        &self,
        work: WorkNumber,
        call: HaltId,
        target: WorkNumber,
        request: fork_tool::Question,
        words: flow::agents::Tool,
    ) {
        let key = (work, call);
        let (sender, cut) = watch::channel(false);
        {
            // default: Each registration is whole once inserted, even if another task panicked with the lock.
            let mut forks = self.forking.lock().unwrap_or_else(PoisonError::into_inner);
            if forks.contains_key(&key) {
                return;
            }
            forks.insert(
                key,
                Forking::Running {
                    cut: sender,
                    isolated: true,
                },
            );
        }
        let handle = self.handle();
        let agents = self.carriers.agents.clone();
        let withdrawn = self.carriers.halts.withdrawn.clone();
        tokio::spawn(async move {
            let into = request.into.clone();
            let began = ForkTeller::new(target, handle.to.clone()).asked_by(work);
            let cut_seen = cut.clone();
            let next = handle
                .read(move |driver| {
                    match trial_call(driver, work, call) {
                        TrialCall::Answered => return TrialNext::Answered,
                        TrialCall::Withdrawn => return TrialNext::Withdrawn,
                        TrialCall::Wanted => {}
                    }
                    let project = match trial_project(driver, work, target) {
                        Ok(project) => project,
                        Err(problem) => {
                            return TrialNext::Refused(ForkFailed::before_start(
                                "The works must belong to the same recorded project.",
                                problem,
                            ));
                        }
                    };
                    let previous = driver
                        .work(target)
                        .zip(driver.tally(target))
                        .and_then(|(kept, tally)| tally.fork_trial(kept.work, work.0, call));
                    let mut round = request.round;
                    let mut previous_reading = None;
                    if let Some(previous) = previous
                        && let Some(reading) = &previous.reading
                    {
                        if reading.project != project
                            || reading.target != target.0
                            || reading.caller != work.0
                            || reading.call != call
                            || reading.run != RunId(request.run)
                            || reading.run != previous.run
                            || reading.round != previous.round
                            || reading.into != request.into
                            || round.is_some_and(|asked| asked != reading.round)
                        {
                            return TrialNext::Refused(ForkFailed::before_start(
                                "The saved trial does not match this call.",
                                ForkPreparation::TreeReadUnavailable,
                            ));
                        }
                        use work::fork_tree::End;
                        let uncertain = reading.starts.iter().find(|start| start.ended == End::Indeterminate);
                        if uncertain.is_none() && reading.starts.iter().any(|start| start.ended == End::Answered) {
                            return TrialNext::Reuse(previous.took, reading.clone());
                        }
                        if let Some(stopped) =
                            uncertain.or_else(|| reading.starts.last().filter(|start| start.ended == End::Refused))
                        {
                            if let Some(stop) = stopped.stop {
                                let mut diagnostic = ForkDiagnostic::started(ForkProgress {
                                    end: ForkEnd::Isolated(stop),
                                    question_calls: None,
                                    problem: None,
                                });
                                diagnostic.reading = Some((**reading).clone());
                                return TrialNext::Refused(ForkFailed {
                                    why: "The prior isolated fork stopped before its answer could be verified.".into(),
                                    diagnostic: Box::new(diagnostic),
                                    took: Some(previous.took),
                                    left: 0,
                                    on: None,
                                });
                            }
                            return TrialNext::Refused(ForkFailed::before_start(
                                "The prior trial's saved exchange could not be verified.",
                                ForkPreparation::TreeReadUnavailable,
                            ));
                        }
                        round = Some(reading.round);
                        previous_reading = Some(reading.clone());
                    }
                    let prepared = prepare_fork_with_trial(
                        driver,
                        (target, RunId(request.run), round),
                        Some((request.question, request.into)),
                        (began, cut),
                        Some((work, call)),
                        None,
                    );
                    match prepared {
                        Some(Ok((mut fork, _))) => {
                            fork.tree_trial.as_mut().expect("isolated request").previous = previous_reading;
                            TrialNext::Start(Box::new(fork))
                        }
                        Some(Err(failed)) => TrialNext::Refused(failed),
                        None => TrialNext::Refused(ForkFailed::before_start(
                            "The target's recorded project is unavailable.",
                            ForkPreparation::TreeProjectUnavailable,
                        )),
                    }
                })
                .await;
            let result = match next {
                Ok(TrialNext::Answered | TrialNext::Withdrawn) => withdrawn.clone(),
                Ok(TrialNext::Refused(failed)) => fork_tool::failure(&words, &into, &failed),
                Ok(TrialNext::Start(fork)) if !*cut_seen.borrow() => {
                    let asked = run_fork(agents, handle.to.clone(), *fork).await;
                    fork_tool_result(&words, &into, &asked)
                }
                Ok(TrialNext::Reuse(took, reading)) if !*cut_seen.borrow() => {
                    match agents.trial_answer(&reading).await {
                        Ok(answer) => fork_tool::recovered(&words, &into, &answer, took, &reading),
                        Err(failed) => fork_tool::failure(&words, &into, &failed),
                    }
                }
                Ok(TrialNext::Start(_) | TrialNext::Reuse(..)) => withdrawn,
                // default: The driver read failed. Report an indeterminate trial and start no program.
                Err(_) => fork_tool::said(&words, "task_failed", &[]),
            };
            // default: If the service has stopped, startup recovery still sees the outstanding call.
            let _ = handle.to.send(Message::TrialResult {
                work,
                call,
                target,
                result,
            });
        });
    }

    /// The result of a call of the tool [`LOOK`] the work `asking` made, whose item is of the project it names: the
    /// views it asks for, worked out from the driver as it stands at `now` ([`Views::look`]). Views that read the host
    /// of that project are worked out once the host was read, in a task of its own that reads it once for the call,
    /// its open pull requests and its branches side by side, and says what it read to the loop
    /// ([`Message::HostRead`]); the call has its result then, which is kept, as it brought in what the records do not
    /// hold, where a result worked out from the records alone is not.
    fn views(&self, now: Time, asking: (WorkNumber, Option<&str>), call: HaltId, input: &str) -> Option<Event> {
        // default: the caller names the tool only where the carriers have what works out its views.
        let views = self.carriers.views.as_ref()?;
        let list = views.reads_host(input);
        if let Some(project) = asking.1 {
            let items = if list {
                Vec::new()
            } else {
                views.pull_items(&self.driver, project, input)
            };
            if list || !items.is_empty() {
                let (acts, to) = (self.carriers.acts.clone(), self.to.clone());
                let (work, project, input) = (asking.0, project.to_string(), input.to_string());
                tokio::spawn(async move {
                    let (for_pulls, for_branches) = (acts.clone(), acts);
                    let (of_pulls, of_branches) = (project.clone(), project.clone());
                    let pulls = tokio::spawn(async move {
                        match items.as_slice() {
                            [work] => for_pulls.work_pulls(&of_pulls, *work).await,
                            _ => for_pulls.open_pulls(&of_pulls).await,
                        }
                    });
                    let branches = tokio::spawn(async move {
                        if list {
                            for_branches.branches(&of_branches).await
                        } else {
                            Ok(None)
                        }
                    });
                    let pulls = (pulls.await).unwrap_or_else(|e| Err(format!("it could not be asked: {e}")));
                    let branches = (branches.await).unwrap_or_else(|e| Err(format!("it could not be asked: {e}")));
                    let read = HostRead {
                        project,
                        pulls,
                        branches,
                    };
                    // default: the send fails only where the loop has ended, and then no round waits for the call.
                    let _ = to.send(Message::HostRead {
                        work,
                        call,
                        input,
                        read,
                    });
                });
                return None;
            }
        }
        let (result, waits) = views.look_call(&self.driver, now, asking, call, input, None);
        Some(Event::tool_result(call, result, waits, false))
    }

    /// Makes the batch a call of the tool `act` asks for, where the todo hands one out and the carriers have the tool,
    /// and gives what is to be done after it; none for any other todo, which is handed out as any is. The batch changes
    /// items through the driver, which only the loop holds, and is kept with the call's result in one write, so it is
    /// made here, as the call is handed out ([`driver::Driver::act_batch`]). A call that has its result already made
    /// its batch, and nothing is made again; a call after another of the same return is answered as refused, as a
    /// return holds one batch, which only a call kept before a return was held to one request of `act` can be, a
    /// return that asks two being sent back as it is read; and a request that cannot be read is answered with why,
    /// nothing being made.
    ///
    /// A batch that closes pull requests is kept without the call's result, and the host is asked to close them off
    /// the loop ([`Service::close_pulls`]): the call is answered once the host has said what came of each
    /// ([`Message::PullsClosed`]). Such a call, handed out again or withdrawn while it waits, made its batch, which is
    /// not made again: the call waits for the host as before.
    fn act_call(&mut self, now: Time, todo: &Todo) -> Result<Option<Vec<Todo>>, Fault> {
        let (call, input) = match &todo.effect {
            Effect::Halt {
                halt,
                what: Halt::Asked(Ask::Tool { name, input }),
                ..
            } if name == driver::batch::ACT => (*halt, Some(input)),
            Effect::Withdraw { halt } => (*halt, None),
            _ => return Ok(None),
        };
        let Some(acting) = self.carriers.acting.clone() else {
            return Ok(None);
        };
        let work = todo.work;
        // A work the driver does not hold is the loop's fault, which handing the todo out finds.
        let Some(kept) = self.driver.work(work) else {
            return Ok(None);
        };
        if kept.work.records.done.iter().any(|done| done.halt == call) {
            return Ok(input.map(|_| Vec::new()));
        }
        let closings = (self.driver.pull_closings()).map_err(|fault| Fault::Driver(driver::Fault::Store(fault)))?;
        if closings
            .iter()
            .any(|closing| closing.work == work && closing.call == call)
        {
            self.close_pulls()?;
            return Ok(Some(Vec::new()));
        }
        // A call withdrawn that made no batch is answered as any call of the tool is.
        let Some(input) = input else {
            return Ok(None);
        };
        // A call refused before a batch is read of it is answered as a refused batch's is: that its batch was refused
        // is kept with the answer.
        let refuse = |this: &mut Self, result: String| {
            let event = Event::Done {
                halt: call,
                result: result.clone(),
            };
            let given = this.driver.refuse_batch_call(now, (work, call), result);
            this.carried(now, work, &Source::of_carrier(&event), event, given)
        };
        if self.driver.batch_asked_before(work, call) {
            return refuse(self, act_tool::second(&acting)).map(Some);
        }
        let mut read = match act_tool::read(&acting, input, &self.carriers.engine_project) {
            Ok(read) => read,
            Err(result) => return refuse(self, result).map(Some),
        };
        // An item ends as merged outside the engine only by a pull request the project's host says is merged into its
        // main, which is asked off the loop: nothing is kept before it has said, and a call handed out again after a
        // stop is asked about again. A batch of a work of no project is refused whole, and asks nothing.
        let pulls: BTreeSet<u64> = (read.acts.iter())
            .filter_map(|act| match act {
                BatchAct::Change {
                    change: Changing::MergedOutside(pull),
                    ..
                } if *pull != 0 => Some(*pull),
                _ => None,
            })
            .collect();
        let said = match (pulls.is_empty(), kept.item.project.clone()) {
            (false, Some(project)) => match self.merged_asked.get(&(work, call)).map(|asked| &asked.said) {
                Some(None) => return Ok(Some(Vec::new())),
                Some(Some(said)) => said.clone(),
                None => {
                    self.ask_merged(now, todo, project, pulls);
                    return Ok(Some(Vec::new()));
                }
            },
            _ => MergedSaid::new(),
        };
        let (why, acts) = (std::mem::take(&mut read.why), std::mem::take(&mut read.acts));
        let batch = self.driver.act_batch(now, (work, call), &why, acts, &said, |batched| {
            act_tool::result(&acting, &read, batched)
        });
        match batch {
            Ok((batched, mut todos)) => {
                self.acted |= batched.made();
                self.observed |= batched.observations_changed;
                if batched.closing {
                    self.close_pulls()?;
                }
                // What was held back for a work the batch let on is given again, as when the owner lets it on: what the
                // work lacked, and what the store did not take of it, after what the batch gives.
                let mut held = Vec::new();
                for resumed in &batched.resumed {
                    // default: a work nothing was held back for has nothing to give again.
                    todos.extend(self.held_back.remove(resumed).unwrap_or_default());
                    if let Some(events) = self.held_events.remove(resumed) {
                        held.push((*resumed, events));
                    }
                }
                if held.is_empty() {
                    return Ok(Some(todos));
                }
                self.hand(now, todos)?;
                for (resumed, events) in held {
                    self.give_held(now, resumed, events)?;
                }
                Ok(Some(Vec::new()))
            }
            // The store did not take the call's result, nothing of the batch being kept: the work is paused, and the
            // call is handed out again once the owner lets it on, when its batch is made anew.
            Err(Failed::Unsaved(fault)) => {
                let engine = &self.carriers.engine_project;
                let paused = (self.driver.pause_unsaved(now, work, &fault, engine)).map_err(Fault::Driver)?;
                self.observed |= paused.observed;
                if !paused.observed {
                    self.held_back.entry(work).or_default().push(todo.clone());
                }
                Ok(Some(paused.todos))
            }
            // What the driver refused of the call itself is what the work refused of what came from the call.
            Err(failed) => {
                let event = Event::Done {
                    halt: call,
                    result: String::new(),
                };
                let from = Source::of_carrier(&event);
                self.carried(now, work, &from, event, Err(failed)).map(Some)
            }
        }
    }

    /// The todo, unless it is a call of a work whose batch waits for the host, which is kept to be carried out after the
    /// batch. A call withdrawn meanwhile is kept no more.
    fn behind_batch(&mut self, todo: Todo) -> Option<Todo> {
        let waiting =
            (self.merged_asked.iter_mut()).find(|((work, _), asked)| *work == todo.work && asked.said.is_none());
        let Some((&(_, batch), asked)) = waiting else {
            return Some(todo);
        };
        match &todo.effect {
            Effect::Halt {
                halt,
                what: Halt::Asked(_),
                ..
            } if *halt != batch => {
                if !asked.behind.contains(&todo) {
                    asked.behind.push(todo);
                }
                None
            }
            Effect::Withdraw { halt } => {
                asked
                    .behind
                    .retain(|kept| !matches!(&kept.effect, Effect::Halt { halt: of, .. } if of == halt));
                Some(todo)
            }
            _ => Some(todo),
        }
    }

    /// Asks the host of the project, in a task of its own, whether each of these pull requests is merged into its main,
    /// for the batch of the call `todo` gives; the task says what the host said to the loop ([`Message::PullsAsked`]).
    fn ask_merged(&mut self, now: Time, todo: &Todo, project: String, pulls: BTreeSet<u64>) {
        let Effect::Halt { halt, .. } = &todo.effect else {
            return;
        };
        self.merged_asked.insert((todo.work, *halt), MergedAsked::default());
        let (carriers, to, todo) = (self.carriers.clone(), self.to.clone(), todo.clone());
        tokio::spawn(async move {
            let asked = (pulls.iter())
                .map(|&pull| (pull, Some(project.clone()), pull))
                .collect();
            let refused = unmerged(&carriers, now, asked).await;
            let mut said: MergedSaid = pulls.into_iter().map(|pull| (pull, Ok(()))).collect();
            said.extend(
                refused
                    .into_iter()
                    .map(|(pull, why)| (pull, Err(words::pull_why(&why)))),
            );
            // default: the send fails only where the loop has ended, and the call is handed out again when the process
            // starts again.
            let _ = to.send(Message::PullsAsked { todo, said });
        });
    }

    /// Asks the host of each batch of the tool `act` that waits for its pull requests to be closed, and that this
    /// process has not asked already, to close them, in a task of its own, one after another in the order the batch
    /// asked them, off the loop; the task says what the host said of each to the loop ([`Message::PullsClosed`]).
    ///
    /// On GitHub a close costs three starts of `gh`, the program through which the engine makes every call of GitHub:
    /// one reads the pull request, so that one merged or closed already is left as it is and a close asked again after
    /// a stop says nothing twice, and two say the words on it and close it, as a work's own pull request is closed. No
    /// request of GitHub's says words on a pull request and closes it at once.
    fn close_pulls(&mut self) -> Result<(), Fault> {
        let closings = (self.driver.pull_closings()).map_err(|fault| Fault::Driver(driver::Fault::Store(fault)))?;
        for closing in closings {
            if !self.closing.insert((closing.work, closing.call)) {
                continue;
            }
            let (acts, to) = (self.carriers.acts.clone(), self.to.clone());
            tokio::spawn(async move {
                let mut said = Vec::with_capacity(closing.closes.len());
                for close in closing.closes {
                    said.push(acts.close_pull(&closing.project, close.pull, close.said).await);
                }
                let message = Message::PullsClosed {
                    work: closing.work,
                    call: closing.call,
                    said,
                };
                // default: the send fails only where the loop has ended, and the closes are asked again when the
                // process starts again, the host finding closed those it closed.
                let _ = to.send(message);
            });
        }
        Ok(())
    }

    /// Whether the round of this cell of the work is an agent's, which takes the settings in force as it is given and
    /// keeps them to its end ([`carry::Agents`]); the engine's acts take theirs as each use of them begins.
    fn takes_settings_as_given(&self, work: WorkNumber, cell: &CellId) -> bool {
        (self.driver.work(work))
            .and_then(|kept| self.flows.get(&kept.head.flow))
            .and_then(|flow| cell_spec(flow, cell))
            .is_some_and(|spec| spec.kind == Kind::Agent)
    }

    /// What carries out the rounds of cells of this kind.
    fn rounds(&self, kind: Kind) -> &dyn Rounds {
        &**self.carriers.rounds(kind)
    }

    /// Tells whoever listens which works grew since `before` ([`Driver::growth`]), whether an item was added, whether an observation was
    /// added or changed, and whether the accounts changed, as `accounts` says or as the usage limits that stand
    /// did. The limits are worked out from every work's rounds and the rounds the service answered, so they are worked
    /// out again only where a work grew or, as `answered` says, the service answered a round. Where `engine` says the
    /// engine's own state changed, whoever listens is told even where nothing else changed: the notice says that
    /// something happened, on which the pages read the engine again.
    fn tell(&mut self, before: u64, items: bool, accounts: bool, answered: bool, engine: bool) {
        let works = self.driver.grown_since(before);
        let mut accounts = accounts;
        if !works.is_empty() || answered {
            let limits = self.driver.limits();
            accounts |= limits != self.limits;
            self.limits = limits;
        }
        // A work's records say whether a main is red, and the watch of main whether one could be read.
        let mut main = false;
        if !works.is_empty() || answered || engine || std::mem::take(&mut self.main_looked) {
            let mains = mains_of(&self.driver);
            main = mains != self.mains;
            self.mains = mains;
        }
        let observations = std::mem::take(&mut self.observed);
        let items = items || std::mem::take(&mut self.acted);
        if !works.is_empty() || items || accounts || engine || observations || main {
            // default: nobody may be listening.
            let _ = self.changed.send(Changed {
                works,
                items,
                copies: false,
                accounts,
                observations,
                going: false,
                nightly: false,
                main,
            });
        }
    }

    /// Tells whoever listens that what the engine read of the nightly workflows changed, and whether which projects'
    /// mains are red changed with it: a nightly workflow that failed on main makes it red, and one that passed again, or
    /// is no longer declared, may end that.
    fn tell_nightly(&mut self) {
        let mains = mains_of(&self.driver);
        let main = mains != self.mains;
        self.mains = mains;
        // default: nobody may be listening.
        let _ = self.changed.send(Changed {
            works: Vec::new(),
            items: false,
            copies: false,
            accounts: false,
            observations: false,
            going: false,
            nightly: true,
            main,
        });
    }

    /// Tells whoever listens that the accounts or their usage changed, and nothing else.
    fn tell_accounts(&self) {
        // default: nobody may be listening.
        let _ = self.changed.send(Changed {
            works: Vec::new(),
            items: false,
            copies: false,
            accounts: true,
            observations: false,
            going: false,
            nightly: false,
            main: false,
        });
    }
}

impl Handle {
    /// The project the engine works on itself, which works of no project are taken as of.
    pub fn engine_project(&self) -> &str {
        &self.carriers.engine_project
    }

    /// Reads the works as the driver holds them, between two things the loop takes.
    pub async fn read<T: Send + 'static>(
        &self,
        read: impl FnOnce(&Driver) -> T + Send + 'static,
    ) -> Result<T, Refusal> {
        let of = std::any::type_name_of_val(&read);
        self.read_named(of, move |driver, _| read(driver)).await
    }

    /// Reads the works as the driver holds them, between two things the loop takes, at the time the loop's clock
    /// gives then: what holds now, such as the wait every work shares, is read by it.
    pub async fn read_at<T: Send + 'static>(
        &self,
        read: impl FnOnce(&Driver, Time) -> T + Send + 'static,
    ) -> Result<T, Refusal> {
        let of = std::any::type_name_of_val(&read);
        self.read_named(of, read).await
    }

    /// Reads as [`Handle::read_at`] does, the loop counting the time under the name `of`. A read that met a work whose
    /// records cannot be read is refused with why, as what it gives leaves that work out.
    async fn read_named<T: Send + 'static>(
        &self,
        of: &'static str,
        read: impl FnOnce(&Driver, Time) -> T + Send + 'static,
    ) -> Result<T, Refusal> {
        let (reply, answer) = oneshot::channel();
        let read = Reader {
            of,
            run: Box::new(move |driver: &Driver, now: Time| {
                let given = driver.reading(|| read(driver, now)).map_err(Refusal::Failed);
                // default: the reply fails only where the asker stopped waiting, so there is no one to give the read to.
                let _ = reply.send(given);
            }),
        };
        self.to.send(Message::Read(read)).map_err(|_| Refusal::Gone)?;
        answer.await.map_err(|_| Refusal::Gone)?
    }

    /// The time now by the loop's clock, which nothing else reads (principle `outside-behind-interfaces`).
    pub async fn now(&self) -> Result<Time, Refusal> {
        self.read_at(|_, now| now).await
    }

    /// Tells whoever listens that the copies of the database changed: a step of keeping them ended. The notice holds no
    /// record; whoever listens reads the state again. The copies are written beside the loop, so it is not the loop
    /// that says so.
    pub fn copies_changed(&self) {
        // default: nobody may be listening.
        let _ = self.changed.send(Changed {
            works: Vec::new(),
            items: false,
            copies: true,
            accounts: false,
            observations: false,
            going: false,
            nightly: false,
            main: false,
        });
    }

    /// Tells whoever listens that an item changed beside the loop: what git says of a work's changes was looked at
    /// again and was not what it was. The notice holds no record; whoever listens reads the items again.
    pub fn items_changed(&self) {
        // default: nobody may be listening.
        let _ = self.changed.send(Changed {
            works: Vec::new(),
            items: true,
            copies: false,
            accounts: false,
            observations: false,
            going: false,
            nightly: false,
            main: false,
        });
    }

    /// Tells whoever listens that the observations changed: one was added, or changed. The notice holds no record;
    /// whoever listens reads them again. They are written beside the loop, so it is not the loop that says so.
    pub fn observations_changed(&self) {
        // default: nobody may be listening.
        let _ = self.changed.send(Changed {
            works: Vec::new(),
            items: false,
            copies: false,
            accounts: false,
            observations: true,
            going: false,
            nightly: false,
            main: false,
        });
    }

    /// Says what a source outside the works says now of the project of this name, for the loop to write into the works
    /// of that project's items; nothing where the loop has ended.
    pub fn outside(&self, project: &str, source: &str, content: &str) {
        let message = Message::Outside {
            project: project.to_string(),
            source: source.to_string(),
            content: content.to_string(),
        };
        // default: the send fails only where the loop has ended, as the doc says ("nothing where the loop has ended").
        let _ = self.to.send(message);
    }

    /// Says what an update of a checkout of the project of this name left, for the loop to say in an observation;
    /// nothing where the loop has ended.
    pub fn checkout_left(&self, project: &str, left: store::CheckoutLeft) {
        let project = project.to_string();
        // default: the send fails only where the loop has ended, as the doc says ("nothing where the loop has ended").
        let _ = self.to.send(Message::CheckoutLeft { project, left });
    }

    /// Says what the engine measured of its own load over a stretch, for the loop to keep with when it ended and how long
    /// it was busy; whether the loop is still there to keep it.
    pub fn sampled(&self, stretch: sampling::Stretch) -> bool {
        self.to.send(Message::Sampled { stretch }).is_ok()
    }

    /// Says what the engine read of a nightly workflow of a project on main, for the loop to keep; nothing where the loop
    /// has ended.
    pub fn nightly(&self, read: store::NightlyRead) {
        // default: the send fails only where the loop has ended, as the doc says ("nothing where the loop has ended").
        let _ = self.to.send(Message::Nightly { read });
    }

    /// Says the steps a run of a nightly workflow measured at commits of main, for the loop to keep and judge; nothing
    /// where the loop has ended.
    pub fn main_readings(&self, run: store::MainReadings) {
        // default: the send fails only where the loop has ended, as the doc says ("nothing where the loop has ended").
        let _ = self.to.send(Message::MainReadings { run });
    }

    /// Says the tests a whole run of a nightly workflow that lists the project's tests ran, for the loop to keep; nothing
    /// where the loop has ended.
    pub fn nightly_list(&self, list: store::NightlyList) {
        // default: the send fails only where the loop has ended, as the doc says ("nothing where the loop has ended").
        let _ = self.to.send(Message::NightlyList { list });
    }

    /// Says that the launch ends, as the loop is to end at once, and how: nothing where the loop has ended already.
    pub fn ending(&self, how: EndHow, why: String) {
        // default: the send fails only where the loop has ended, and then the end is kept or cannot be.
        let _ = self.to.send(Message::Ending { how, why });
    }

    /// Says that the engine read a project's declaration, for the loop to keep; nothing where the loop has ended.
    pub fn declaration_read(&self, read: store::DeclarationReading) {
        // default: the send fails only where the loop has ended, as the doc says.
        let _ = self.to.send(Message::DeclarationRead { read });
    }

    /// Says the nightly workflows a project's declaration names, as the engine starts and as a declaration it reads again
    /// changes them; nothing where the loop has ended.
    pub fn nightly_declared(&self, project: &str, workflows: Vec<String>) {
        let message = Message::NightlyDeclared {
            project: project.to_string(),
            workflows,
        };
        // default: the send fails only where the loop has ended, as the doc says ("nothing where the loop has ended").
        let _ = self.to.send(message);
    }

    /// Says that the watch of the main branch of the project of this name could not read its head, and why, for the
    /// loop to keep until a head is said ([`Handle::outside`]); nothing where the loop has ended.
    pub fn main_unreadable(&self, project: &str, why: &str) {
        let message = Message::MainUnreadable {
            project: project.to_string(),
            why: why.to_string(),
        };
        // default: new in this work, and the send fails only where the loop has ended, as its doc says; the unread head
        // itself is kept by the loop (test:
        // a_head_the_watch_could_not_read_is_kept_since_its_first_look_and_a_head_said_ends_it).
        let _ = self.to.send(message);
    }

    /// Says what the watch of the main branch of the project of this name read of its first-parent commits, or why it
    /// could not, for the loop to keep; nothing where the loop has ended.
    pub fn main_line(&self, project: &str, read: Result<Option<driver::main_line::Read>, String>) {
        let message = Message::MainLine {
            project: project.to_string(),
            read,
        };
        // default: the send fails only where the loop has ended, as the doc says.
        let _ = self.to.send(message);
    }

    /// Opens or closes items in the running scope, as the owner, or a session on their word, asks ([`ScopeAct`]).
    /// An open gives what it did ([`driver::Opened`]); a close gives none.
    pub async fn scope(&self, act: ScopeAct, by: Actor) -> Result<Option<driver::Opened>, Refusal> {
        let (reply, answer) = oneshot::channel();
        (self.to)
            .send(Message::Scope { act, by, reply })
            .map_err(|_| Refusal::Gone)?;
        answer.await.map_err(|_| Refusal::Gone)?
    }

    /// Asks the engine to stop: once what is under way has ended, or, where `at_once`, at once. From then no round of
    /// any work begins; the loop ends as the stop lets it ([`Service::run`]). `works` is what the owner chose for the
    /// works going on when the engine starts again.
    pub async fn stop(&self, at_once: bool, works: store::OnRestart) -> Result<(), Refusal> {
        let (reply, answer) = oneshot::channel();
        (self.to)
            .send(Message::Stop { at_once, works, reply })
            .map_err(|_| Refusal::Gone)?;
        answer.await.map_err(|_| Refusal::Gone)?
    }

    /// Has the sessions of works that wait kept warm, or has them kept no longer: the engine's own state, which holds
    /// when it starts again.
    pub async fn keep_warm(&self, warm: bool) -> Result<(), Refusal> {
        let (reply, answer) = oneshot::channel();
        (self.to)
            .send(Message::KeepWarm { warm, reply })
            .map_err(|_| Refusal::Gone)?;
        answer.await.map_err(|_| Refusal::Gone)?
    }

    /// Lets the engine move to another account at the usage limit of the one in use, or does not: the engine's own
    /// state, which holds when it starts again.
    pub async fn set_moving_on(&self, moving: bool) -> Result<(), Refusal> {
        let (reply, answer) = oneshot::channel();
        (self.to)
            .send(Message::SetMovingOn { moving, reply })
            .map_err(|_| Refusal::Gone)?;
        answer.await.map_err(|_| Refusal::Gone)?
    }

    /// Lets the architects answer the questions put to the owner, or does not: the engine's own state, which holds when
    /// it starts again.
    pub async fn set_architect_answers(&self, answering: bool) -> Result<(), Refusal> {
        let (reply, answer) = oneshot::channel();
        (self.to)
            .send(Message::SetArchitectAnswers { answering, reply })
            .map_err(|_| Refusal::Gone)?;
        answer.await.map_err(|_| Refusal::Gone)?
    }

    /// Puts settings in force while the engine runs, once the check of the application finds no work they would take
    /// something from and its commit has put them in every carrier: the engine takes them at once, which is the next
    /// round that uses each part for the carriers, and the next request for the pages. Refused, with nothing changed,
    /// where the check finds fault.
    pub async fn apply_settings(&self, application: Application) -> Result<(), Refusal> {
        let (reply, answer) = oneshot::channel();
        (self.to)
            .send(Message::Settings {
                application: Box::new(application),
                reply,
            })
            .map_err(|_| Refusal::Gone)?;
        answer.await.map_err(|_| Refusal::Gone)?
    }

    /// What keeps the credentials of the accounts.
    pub fn tokens(&self) -> &dyn Tokens {
        &*self.carriers.tokens
    }

    /// What each agents' program an account may be added for says of its accounts.
    pub fn account_programs(&self) -> Arc<Vec<AccountProgram>> {
        self.carriers.account_programs.get()
    }

    /// Whether an account may be added for this agents' program: one the settings give a table of, which the check of
    /// the outside has a command and a model for, whichever the engine runs; or why not.
    fn offered(&self, program: &str) -> Result<(), Refusal> {
        let programs = self.carriers.account_programs.get();
        if programs.iter().any(|offered| offered.name == program) {
            return Ok(());
        }
        let names: Vec<&str> = programs.iter().map(|p| p.name.as_str()).collect();
        Err(Refusal::NotKept(format!(
            "no account is added for the agents' program {program:?}: the settings give a table of {}",
            names.join(", ")
        )))
    }

    /// Adds an account under this name for the agents' program of this name with this token, and says whether the token
    /// was at its usage limit as it was checked, and when that resets. The program is refused where it is not one the
    /// carriers offer, the name where it is no account's name or is one's added and not removed (whichever agents'
    /// program it was added for), the token where it is no token's shape, and the account where what keeps the tokens
    /// says none can be kept. Then the token is checked, by the check of that program's outside under it, off the loop,
    /// which may take as long as its short request: one the service refuses is not kept, saying the service's words;
    /// one at its usage limit is kept, saying its reset; and one that could not be checked, the network or the service
    /// not reached, is not kept, saying why. The token is kept before the account is added, and nothing of it is said in
    /// any words; what the service said of its usage is the account's once it is added.
    pub async fn add_account(&self, program: String, name: String, token: Token) -> Result<AccountAdded, Refusal> {
        self.offered(&program)?;
        if let Some(why) = driver::accounts::name_fault(&name) {
            return Err(Refusal::Failed(Failed::AccountName(why)));
        }
        if let Some(why) = driver::accounts::token_fault(token.secret()) {
            return Err(Refusal::NotKept(why));
        }
        let _one = self.adding.lock().await;
        let asked = name.clone();
        let held = self
            .read(move |driver| driver.accounts().holder(&asked).map(str::to_string))
            .await?;
        if let Some(program) = held {
            return Err(Refusal::Failed(Failed::NameInUse { name, program }));
        }
        if let Some(why) = self.carriers.tokens.closed() {
            return Err(Refusal::Closed(why));
        }
        // What the check says holds no token: the check takes it out, should the program have said it back.
        let heard = self.carriers.outside.check_token(&program, token.clone()).await;
        let added = match heard.found {
            Found::Well => AccountAdded {
                at_limit: false,
                resets: None,
            },
            Found::Down {
                failure: decide::run::Failure::UsageLimit,
                resets,
                ..
            } => AccountAdded { at_limit: true, resets },
            Found::Down {
                failure: decide::run::Failure::CannotRun,
                why,
                ..
            } => {
                return Err(Refusal::NotKept(format!("the service refused the token: {why}")));
            }
            Found::Down { why, .. } => {
                return Err(Refusal::NotKept(format!(
                    "the token could not be checked, so it was not kept: {why}; add it again"
                )));
            }
        };
        let tokens = self.carriers.tokens.clone();
        let kept_as = name.clone();
        let kept = tokio::task::spawn_blocking(move || tokens.keep(&kept_as, &token)).await;
        match kept {
            Ok(Ok(())) => {}
            Ok(Err(why)) => return Err(Refusal::NotKept(why)),
            Err(e) => return Err(Refusal::NotKept(format!("the token could not be kept: {e}"))),
        }
        self.account(
            name,
            AccountChange::Add {
                kind: AccountKind::Token,
                program,
                heard: Some(heard),
            },
        )
        .await?;
        Ok(added)
    }

    /// Adds an account under this name for the agents' program of this name whose credential is a login directory the
    /// owner has signed the program in in, and says whether the account was at its usage limit as it was checked, and
    /// when that resets. The program and the name are refused as for a token's. The login is checked by the check of the
    /// outside of that program under its directory, off the loop, which may take as long as its short request: a login
    /// the program or the service refuses, or that is not there, is not added, saying the words found; one at its usage
    /// limit is added, saying its reset; and one that could not be checked, the network or the service not reached, is
    /// not added, saying why.
    pub async fn add_login_account(&self, program: String, name: String) -> Result<AccountAdded, Refusal> {
        self.offered(&program)?;
        if let Some(why) = driver::accounts::name_fault(&name) {
            return Err(Refusal::Failed(Failed::AccountName(why)));
        }
        let _one = self.adding.lock().await;
        let asked = name.clone();
        let held = self
            .read(move |driver| driver.accounts().holder(&asked).map(str::to_string))
            .await?;
        if let Some(program) = held {
            return Err(Refusal::Failed(Failed::NameInUse { name, program }));
        }
        if let Some(why) = self.carriers.tokens.closed() {
            return Err(Refusal::Closed(why));
        }
        let heard = self.carriers.outside.check_login(&program, name.clone()).await;
        let added = match heard.found {
            Found::Well => AccountAdded {
                at_limit: false,
                resets: None,
            },
            Found::Down {
                failure: decide::run::Failure::UsageLimit,
                resets,
                ..
            } => AccountAdded { at_limit: true, resets },
            Found::Down {
                failure: decide::run::Failure::CannotRun,
                why,
                ..
            } => {
                return Err(Refusal::NotKept(format!("the login was refused: {why}")));
            }
            Found::Down { why, .. } => {
                return Err(Refusal::NotKept(format!(
                    "the login could not be checked, so it was not added: {why}; add it again"
                )));
            }
        };
        self.account(
            name,
            AccountChange::Add {
                kind: AccountKind::Login,
                program,
                heard: Some(heard),
            },
        )
        .await?;
        Ok(added)
    }

    /// The owner opens the accounts: a look is taken under each whose usage was last heard of long enough ago, or
    /// never, off the loop, the accounts said changed as each ends; gives the names of the accounts looked under.
    pub async fn look(&self) -> Result<Vec<String>, Refusal> {
        let (reply, answer) = oneshot::channel();
        self.to.send(Message::Look { reply }).map_err(|_| Refusal::Gone)?;
        answer.await.map_err(|_| Refusal::Gone)?
    }

    /// Takes the account of this name as the one the agents run under: every round handed out from now on runs under
    /// it, and the outside is checked at once under it where the agents' rounds wait for it, as they do while none is
    /// in use. It is refused where what keeps the tokens says none can be given.
    pub async fn take_account(&self, name: String) -> Result<(), Refusal> {
        if let Some(why) = self.carriers.tokens.closed() {
            return Err(Refusal::Closed(why));
        }
        self.account(name, AccountChange::Take).await
    }

    /// Marks the account of this name open to moves, which is that the engine may take it at a usage limit, or closed to
    /// them: the engine's own state, which holds when it starts again. It is refused where there is no such account.
    pub async fn set_account_open_to_moves(&self, name: String, open: bool) -> Result<(), Refusal> {
        self.account(name, AccountChange::OpenToMoves { open }).await
    }

    pub async fn set_usage_ceiling(&self, name: String, window: String, percent: Option<f64>) -> Result<(), Refusal> {
        self.account(name, AccountChange::UsageCeiling { window, percent })
            .await
    }

    /// Removes the account of this name, which is not the one in use, and then lets go of the token of every account
    /// removed, until it is: gives the tokens that could not be let go of, with why, the account being removed all the
    /// same and its token let go of again at the next removal and as the engine opens.
    pub async fn remove_account(&self, name: String) -> Result<Option<String>, Refusal> {
        self.account(name, AccountChange::Remove).await?;
        let removed = self.read(|driver| driver.accounts().removed()).await?;
        let tokens = self.carriers.tokens.clone();
        let let_go = tokio::task::spawn_blocking(move || let_go_of(&*tokens, &removed)).await;
        // default: a failed join of the letting go is turned into `Some(why)`, so the failure is given to the caller
        // and not taken as none failed.
        Ok(let_go.unwrap_or_else(|e| Some(e.to_string())))
    }

    /// The owner adds, removes or takes the account of this name, as the driver keeps it.
    async fn account(&self, name: String, change: AccountChange) -> Result<(), Refusal> {
        let (reply, answer) = oneshot::channel();
        (self.to)
            .send(Message::Account { name, change, reply })
            .map_err(|_| Refusal::Gone)?;
        answer.await.map_err(|_| Refusal::Gone)?
    }

    /// Adds an item with its work, which is added paused unless it is added going on, and gives their
    /// numbers, with each item it left with more open children than the warning.
    pub async fn add(&self, item: NewItem, by: Actor) -> Result<AddedItem, Refusal> {
        let (reply, answer) = oneshot::channel();
        self.to
            .send(Message::Add { item, by, reply })
            .map_err(|_| Refusal::Gone)?;
        answer.await.map_err(|_| Refusal::Gone)?
    }

    /// Changes items, for this reason, all of the changes or none, and says whether each changed its item: a level is
    /// one the caller has checked against the installation's levels; and each item they left with more open children
    /// than the warning.
    pub async fn change(
        &self,
        why: String,
        changes: Vec<(ItemNumber, Asked)>,
        by: Actor,
    ) -> Result<ItemsChanged, Refusal> {
        self.pulls_are_merged(&changes).await?;
        let (reply, answer) = oneshot::channel();
        (self.to.send(Message::Change {
            why,
            changes,
            by,
            reply,
        }))
        .map_err(|_| Refusal::Gone)?;
        answer.await.map_err(|_| Refusal::Gone)?
    }

    /// Puts the layer of an item, the items it depends on that have not ended, in this order, for this reason, and says
    /// whether each move that makes it changed the order, with each item it left with more open children than the
    /// warning; refused, naming the items it leaves out or names wrongly, where the order is not the layer's.
    pub async fn order_layer(
        &self,
        why: String,
        item: ItemNumber,
        items: Vec<ItemNumber>,
        by: Actor,
    ) -> Result<ItemsChanged, Refusal> {
        let (reply, answer) = oneshot::channel();
        (self.to.send(Message::OrderLayer {
            why,
            item,
            items,
            by,
            reply,
        }))
        .map_err(|_| Refusal::Gone)?;
        answer.await.map_err(|_| Refusal::Gone)?
    }

    /// The overseer, said by `by`, tells the architect of the project these words, as having read the project's
    /// messages with the overseer up to the one numbered `after`, and says the number the words took among them.
    pub async fn tell(&self, project: String, after: u64, words: String, by: Actor) -> Result<Option<u64>, Refusal> {
        let (reply, answer) = oneshot::channel();
        (self.to.send(Message::Tell {
            project,
            after,
            words,
            by,
            reply,
        }))
        .map_err(|_| Refusal::Gone)?;
        answer.await.map_err(|_| Refusal::Gone)?
    }

    /// Asks the host of each item's project, off the loop and all at once, whether the pull request that a change names
    /// to end the item as merged outside the engine is merged into the project's main, and refuses all the changes, each
    /// refused named by its place, where one is not. A change for an item that is not there, or with no pull request
    /// number, is not asked about: the loop refuses it, and says why, as it does without this. No change that ends no
    /// item so asks the host.
    async fn pulls_are_merged(&self, changes: &[(ItemNumber, Asked)]) -> Result<(), Refusal> {
        let named: Vec<(usize, ItemNumber, u64)> = (changes.iter().enumerate())
            .filter_map(|(at, (item, asked))| match asked {
                Asked::MergedOutside(pull) if *pull != 0 => Some((at, *item, *pull)),
                _ => None,
            })
            .collect();
        if named.is_empty() {
            return Ok(());
        }
        let items: Vec<ItemNumber> = named.iter().map(|(_, item, _)| *item).collect();
        let (projects, now) = self
            .read_at(move |driver, now| {
                (
                    items
                        .iter()
                        .map(|item| driver.project_of_item(*item))
                        .collect::<Vec<_>>(),
                    now,
                )
            })
            .await?;
        // default: an item that is not there is refused by the loop, in its own words.
        let asked = (named.into_iter().zip(projects))
            .filter_map(|((at, item, pull), project)| project.map(|project| ((at, item, pull), project, pull)))
            .collect();
        let mut refused: Vec<PullNotMerged> = (unmerged(&self.carriers, now, asked).await.into_iter())
            .map(|((at, item, pull), why)| PullNotMerged { at, item, pull, why })
            .collect();
        if refused.is_empty() {
            return Ok(());
        }
        refused.sort_by_key(|refused| refused.at);
        Err(Refusal::PullNotMerged {
            asked: changes.len(),
            refused,
        })
    }

    /// Does what the owner does to a work, and says what came of it.
    pub async fn act(&self, work: WorkNumber, act: Act, by: Actor) -> Result<Acted, Refusal> {
        let (reply, answer) = oneshot::channel();
        self.to
            .send(Message::Act { work, act, by, reply })
            .map_err(|_| Refusal::Gone)?;
        answer.await.map_err(|_| Refusal::Gone)?
    }

    /// Each change from now on.
    pub fn changes(&self) -> broadcast::Receiver<Changed> {
        self.changed.subscribe()
    }

    /// What the round of this number of the run was told and what came back of it, as the carrier of its cell's kind
    /// kept them, or, for a cell the flow no longer has, as the first carrier that kept anything of it: none where
    /// there is no such work, and inside, none where the work has no such round, or why it could not be read. Which
    /// carrier it is is read between two things the loop takes, and what it kept on a thread of its own, so that the
    /// loop goes on taking what happens while the disk is read.
    pub async fn told(
        &self,
        work: WorkNumber,
        run: RunId,
        round: usize,
    ) -> Result<Option<Result<Option<Told>, String>>, Refusal> {
        let kind = self
            .read(move |driver| {
                let kept = driver.work(work)?;
                if !kept.work.given.contains_key(&(run, round)) {
                    return Some(None);
                }
                let started = kept.work.records.started.iter().find(|s| s.run == run);
                let kind = started.and_then(|s| kind_of(&kept, &s.cell));
                // What each try ran on, as the records say, by the try's number.
                let ran: BTreeMap<usize, RanOn> = (kept.work.ran.iter())
                    .filter(|r| r.run == run && r.round == round)
                    .map(|r| (r.attempt, r.on.clone()))
                    .collect();
                Some(Some((kind, ran)))
            })
            .await?;
        let (kind, ran) = match kind {
            None => return Ok(None),
            Some(None) => return Ok(Some(Ok(None))),
            Some(Some(found)) => found,
        };
        let carriers = self.carriers.clone();
        let told = tokio::task::spawn_blocking(move || carriers.told(kind, work, run, round)).await;
        Ok(Some(match told {
            Ok(told) => told.map(|mut told| {
                // A try the records say nothing of keeps what its carrier read of it, as from the file a try kept
                // before tries were recorded.
                for (n, t) in (1..).zip(told.tries.iter_mut()) {
                    if let Some(on) = ran.get(&n) {
                        t.ran = Some(on.clone());
                    }
                }
                Some(told)
            }),
            Err(e) => Err(format!("what was kept of it could not be read: {e}")),
        }))
    }

    /// The system prompt the line's session of this number, the line's first being none, began with, as the agents'
    /// carrier kept it for the work: none where there is no such work, and inside, none where nothing was kept of it,
    /// or why it could not be read. It is read off the loop, as [`Handle::told`] reads.
    pub async fn system(
        &self,
        work: WorkNumber,
        line: String,
        session: u32,
    ) -> Result<Option<Result<Option<String>, String>>, Refusal> {
        if !self.read(move |driver| driver.work(work).is_some()).await? {
            return Ok(None);
        }
        let carriers = self.carriers.clone();
        let system = tokio::task::spawn_blocking(move || carriers.system(work, &line, session)).await;
        Ok(Some(match system {
            Ok(system) => system,
            Err(e) => Err(format!("what was kept of it could not be read: {e}")),
        }))
    }

    /// Asks a fork of the session the round of this number of the run ran in, the run's last round that ended where
    /// none is named, a question, through the agents' carrier, off the loop: none where there is no such work, and
    /// inside, what the fork answered or why it could not be asked. The fork runs in a task of its own, so that what it
    /// took is kept with the work whether or not whoever asked is still there to be answered; one who gives the request
    /// up cuts it, its answer being read by no one, and it ends having taken what its stream says.
    pub async fn fork(
        &self,
        work: WorkNumber,
        run: RunId,
        round: Option<usize>,
        (question, into): (String, String),
        paged_later_rounds: bool,
    ) -> Result<Option<Result<(Forked, ForkLaterPage), String>>, Refusal> {
        let (cut_by, cut) = watch::channel(false);
        let teller = ForkTeller::new(work, self.to.clone());
        let asked = self
            .read(move |driver| prepare_fork(driver, (work, run, round), (question, into), (teller, cut)))
            .await?;
        let (fork, later) = match asked {
            None => return Ok(None),
            Some(Err(failed)) => return Ok(Some(Err(failed.why))),
            Some(Ok(fork)) => fork,
        };
        if !paged_later_rounds && later.len() > FORK_LATER_LIMIT {
            return Ok(Some(Err(format!(
                "This fork would leave out {} later rounds. Upgrade the command line to read them a page at a time.",
                later.len()
            ))));
        }
        let round = (fork.run, fork.round);
        let (agents, to) = (self.carriers.agents.clone(), self.to.clone());
        // Whoever asked gives the request up by dropping this, which cuts the fork.
        let _cut_by = CutOnDrop(cut_by);
        Ok(Some(match run_fork(agents, to, fork).await {
            Ok(forked) => forked
                .map(|forked| (forked, ForkLaterPage::first(work, round, &later)))
                .map_err(|failed| failed.to_string()),
            Err(why) => Err(why),
        }))
    }

    /// What a fork of the round of this number of the run would find ([`Rounds::preview`]), the run's last round that
    /// ended where none is named: none where there is no such work, and inside, what was found or why the fork would be
    /// refused.
    pub async fn fork_preview(
        &self,
        work: WorkNumber,
        run: RunId,
        round: Option<usize>,
    ) -> Result<Option<Result<ForkPreview, ForkFailed>>, Refusal> {
        let (_keep, cut) = watch::channel(false);
        let teller = ForkTeller::new(work, self.to.clone());
        let asked = self
            .read(move |driver| {
                let prepared = prepare_fork_with_trial(driver, (work, run, round), None, (teller, cut), None, None)?;
                Some(prepared.map(|(fork, _)| {
                    let program = fork.origin.as_ref().and_then(|origin| origin.last.as_ref());
                    let reports = program
                        .zip(driver.tally(work))
                        .map(|(last, tally)| tally.fork_prices(&last.on.program))
                        // default: with no recorded try or tally there are no known price reports.
                        .unwrap_or_default();
                    (fork, reports)
                }))
            })
            .await?;
        Ok(match asked {
            None => None,
            Some(Err(failed)) => Some(Err(failed)),
            Some(Ok((fork, reports))) => Some(self.carriers.agents.preview(fork, reports).await),
        })
    }

    /// Reads more omitted rounds within the range of the original fork request.
    pub async fn fork_later(&self, mark: ForkLaterMark) -> Result<Option<ForkLaterPage>, Refusal> {
        self.read(move |driver| fork_later_page(driver, mark)).await
    }

    /// What the agent of the round of this number of the run did from the mark on, as the carrier of its cell's kind
    /// keeps it as it comes, and whether the round had ended as the records stood just before it was read, so that
    /// what was read of a round that had ended is all it did: none where there is no such work, and inside, none where
    /// the work has no such round, or why it could not be read. It is read off the loop, as [`Handle::told`] reads.
    pub async fn doing(
        &self,
        (work, run, round): (WorkNumber, RunId, usize),
        from: Mark,
    ) -> Result<Option<Result<Option<(Doings, bool)>, String>>, Refusal> {
        let kind = self
            .read(move |driver| {
                let kept = driver.work(work)?;
                if !kept.work.given.contains_key(&(run, round)) {
                    return Some(None);
                }
                let records = &kept.work.records;
                let started = records.started.iter().find(|s| s.run == run);
                let kind = started.and_then(|s| kind_of(&kept, &s.cell));
                // A round has ended once its run has come back from as many rounds.
                let ended = records.rounds_of(run).1 >= round;
                Some(Some((kind, ended)))
            })
            .await?;
        let (kind, ended) = match kind {
            None => return Ok(None),
            Some(None) => return Ok(Some(Ok(None))),
            Some(Some(found)) => found,
        };
        let carriers = self.carriers.clone();
        let doing = tokio::task::spawn_blocking(move || carriers.doing(kind, (work, run, round), from)).await;
        Ok(Some(match doing {
            Ok(doing) => doing.map(|doings| Some((doings, ended))),
            Err(e) => Err(format!("what was kept of it could not be read: {e}")),
        }))
    }

    /// What the repository of each work's project says of it beside its records, in the order asked, as the carrier
    /// of the engine's acts works it out off the loop; that carrier sets how many works are looked at at once, over
    /// every read.
    pub async fn seen(&self, of: Vec<OfWork>) -> Vec<Result<Seen, String>> {
        let asked: Vec<_> = (of.into_iter())
            .map(|of| {
                let carriers = self.carriers.clone();
                tokio::spawn(async move { carriers.seen(of).await })
            })
            .collect();
        let mut seen = Vec::with_capacity(asked.len());
        for asked in asked {
            seen.push(
                asked
                    .await
                    .unwrap_or_else(|e| Err(format!("it could not be worked out: {e}"))),
            );
        }
        seen
    }

    /// The pull requests open on the host of each of these projects' repositories, as the carrier of the engine's acts
    /// asks each host off the loop, all at once, each project with what its host said: none where its host has no
    /// pull requests, or why it could not say.
    pub async fn open_pulls(&self, projects: Vec<String>) -> Vec<(String, PullsSaid)> {
        let asked: Vec<_> = (projects.into_iter())
            .map(|project| {
                let carriers = self.carriers.clone();
                let name = project.clone();
                (project, tokio::spawn(async move { carriers.open_pulls(&name).await }))
            })
            .collect();
        let mut said = Vec::with_capacity(asked.len());
        for (project, asked) in asked {
            let pulls = (asked.await).unwrap_or_else(|e| Err(format!("it could not be asked: {e}")));
            said.push((project, pulls));
        }
        said
    }

    /// Each file the work changed, as the carrier of the engine's acts works it out off the loop: none where there is
    /// no such work, and inside, none where nothing tells what it changed, or why it could not be worked out.
    pub async fn changes_of(&self, work: WorkNumber) -> Result<Option<Result<Option<Changes>, String>>, Refusal> {
        let Some(of) = self.of_work(work).await? else {
            return Ok(None);
        };
        Ok(Some(self.carriers.changes(of).await))
    }

    /// The unified diff of the file of this path the work changed, as the carrier of the engine's acts works it out
    /// off the loop: none where there is no such work, and inside, none where the work changed no file of the path, or
    /// why it could not be worked out.
    pub async fn diff(&self, work: WorkNumber, path: String) -> Result<Option<Result<Option<Diff>, String>>, Refusal> {
        let Some(of) = self.of_work(work).await? else {
            return Ok(None);
        };
        Ok(Some(self.carriers.diff(of, path).await))
    }

    /// The work as the carrier of its project's repository is asked of it for its changes; none where there is no
    /// such work.
    async fn of_work(&self, work: WorkNumber) -> Result<Option<OfWork>, Refusal> {
        self.read(move |driver| driver.work(work).map(|kept| OfWork::of(&kept, None)))
            .await
    }
}

/// Keeps that the launch the driver runs on ended as a fault, for this reason, where the store can still keep it.
fn end_launch_as_fault(driver: &mut Driver, now: Time, why: String) {
    // default: a store that fails is what may have stopped the engine, and the fault it gives says so.
    let _ = driver.end_launch(now, EndHow::Fault, why);
}

/// Lets go of the token of each account of these names, which are removed, a token not found being let go of: gives
/// each that could not be, by its name, with why; none where every one was.
fn let_go_of(tokens: &dyn Tokens, accounts: &[driver::accounts::Removed]) -> Option<String> {
    let failed: Vec<String> = (accounts.iter())
        .filter_map(|(name, kind, program)| {
            tokens
                .let_go(name, *kind, program)
                .err()
                .map(|why| format!("{name}: {why}"))
        })
        .collect();
    (!failed.is_empty()).then(|| failed.join("; "))
}

/// Whether a todo is a call of the tool that runs the project's tests.
fn asks_for_tests(effect: &Effect) -> bool {
    matches!(effect, Effect::Halt { what: Halt::Asked(Ask::Tool { name, .. }), .. } if name == driver::timed::RUN_TESTS)
}

/// The specification of the cell in the flow.
fn cell_spec<'a>(flow: &'a Compiled, cell: &CellId) -> Option<&'a CellSpec> {
    flow.cells.iter().find(|spec| spec.id == *cell)
}

/// The keep-warm pings of a work that are under way, and what is held back for them.
#[derive(Default)]
struct Pinging {
    /// How many pings are under way, of each line.
    lines: BTreeMap<String, usize>,
    /// What waits for them, each with the line of the round it is, none for a letting go: in the order it came.
    held: Vec<(Option<String>, Todo)>,
}

impl Pinging {
    /// A ping of the line is under way.
    fn begins(&mut self, line: &str) {
        *self.lines.entry(line.to_string()).or_default() += 1;
    }

    /// Whether a ping holds the todo back: a round of a cell of a line whose session is pinged, and the letting go of
    /// what the work holds while any ping of it is under way.
    fn holds(&self, line: Option<&str>, effect: &Effect) -> bool {
        match effect {
            Effect::Round { .. } => line.is_some_and(|line| self.lines.contains_key(line)),
            Effect::Release { .. } => !self.lines.is_empty(),
            _ => false,
        }
    }

    /// A ping of the line has ended: what nothing holds back now, in the order it came.
    fn ended(&mut self, line: &str) -> Vec<Todo> {
        if let Some(under_way) = self.lines.get_mut(line) {
            *under_way -= 1;
            if *under_way == 0 {
                self.lines.remove(line);
            }
        }
        let (free, held): (Vec<_>, Vec<_>) = std::mem::take(&mut self.held)
            .into_iter()
            .partition(|(line, todo)| !self.holds(line.as_deref(), &todo.effect));
        self.held = held;
        free.into_iter().map(|(_, todo)| todo).collect()
    }
}

/// The tests the merged checks of the work's project have, which a round is given: only a round of an engine's own cell
/// is, the check before a merge being such a cell's, and the tests are read from the driver for no other.
fn known_for(
    kind: Kind,
    merged: impl FnOnce() -> Arc<BTreeSet<work::timed::NamedTest>>,
) -> Arc<BTreeSet<work::timed::NamedTest>> {
    match kind {
        Kind::Engine => merged(),
        Kind::Agent => Arc::default(),
    }
}

/// Who runs the cell of the work, an agent or the engine's act, as the version the work is on has it: none of a cell
/// that version has not, or of a work on none kept, whose round both carriers are asked of.
fn kind_of(kept: &driver::Kept<'_>, cell: &CellId) -> Option<Kind> {
    kept.cell(cell)
        .map(|c| if c.agent { Kind::Agent } else { Kind::Engine })
}

/// The place, among those the call of the tests names, of the measurement to cancel: the one of this name, at this place
/// where one is given. Refused where the call has its result or names no such measurement, and, with no place given,
/// where it names it more than once.
fn measurement_of(work: &work::Work, call: HaltId, name: &str, place: Option<usize>) -> Result<usize, Refusal> {
    let under_way = work.records.open_halts().iter().any(|open| open.halt == call);
    let input = match work.halts.get(&call) {
        Some(Halt::Asked(Ask::Tool { name, input })) if under_way && name == driver::timed::RUN_TESTS => input,
        _ => return Err(Refusal::NoMeasurement(call, Vec::new())),
    };
    let asked = serde_json::from_str::<serde_json::Value>(input)
        // default: a request that reads as no JSON measures nothing.
        .ok()
        .and_then(|read| read.get("measure").and_then(|measure| measure.as_array().cloned()));
    // default: a request that names no measurement measures none.
    let asked = asked.unwrap_or_default();
    let named = |at: usize| asked[at].get("name").and_then(|name| name.as_str()).map(str::trim);
    let said = |at: usize| {
        // default: a measurement the request gives no inputs takes its declaration's.
        let inputs = asked[at].get("inputs").map(ToString::to_string).unwrap_or_default();
        // default: an entry of the request with no name is shown as unnamed.
        let name = named(at).unwrap_or("?");
        format!("place {at}: {name} {inputs}")
    };
    let of_name: Vec<usize> = (0..asked.len()).filter(|at| named(*at) == Some(name)).collect();
    match (place, of_name.as_slice()) {
        (Some(place), _) if of_name.contains(&place) => Ok(place),
        (None, [only]) => Ok(*only),
        (None, [_, _, ..]) => Err(Refusal::SeveralMeasurements(
            of_name.iter().map(|at| said(*at)).collect(),
        )),
        _ => Err(Refusal::NoMeasurement(call, (0..asked.len()).map(said).collect())),
    }
}

/// Whether the todo hands out a call of the tool `act`, whose batch is made before every other call handed out with it.
fn is_batch(todo: &Todo) -> bool {
    matches!(&todo.effect, Effect::Halt { what: Halt::Asked(Ask::Tool { name, .. }), .. } if name == driver::batch::ACT)
}

/// What the work keeps of a fork of the round of this number of the run that ended, whether it answered or failed
/// having run: the processes its program left running, which were stopped before its end was given, where it left
/// any, then what it took; nothing for one refused before its program ran, which took nothing and left nothing,
/// unless the work recorded that it began, which only an entry of what it took ends.
fn fork_events(
    run: RunId,
    round: usize,
    asked: &Result<Forked, ForkFailed>,
    (began, beginning): (bool, Option<&work::fork_tree::Reading>),
    payer: Option<u64>,
) -> Vec<Event> {
    let (took, left, reading, on) = match asked {
        Ok(forked) => (
            Some(forked.took),
            forked.left,
            &forked.diagnostic.reading,
            forked.on.clone(),
        ),
        Err(failed) => (
            failed.took,
            failed.left,
            &failed.diagnostic.reading,
            failed.on.clone().map(|on| *on),
        ),
    };
    let left = (left > 0).then_some(Event::LeftBehind {
        of: work::Left::Fork { run, round },
        processes: left,
    });
    // A fork whose beginning was recorded is ended by an entry of what it took: nothing, where it made no call.
    let took = took.or(began.then_some(work::Took::NOTHING));
    let reading = reading.as_ref().or(beginning);
    let took = took.map(|took| fork_end(run, round, took, reading.cloned(), payer, on));
    left.into_iter().chain(took).collect()
}

fn fork_end(
    run: RunId,
    round: usize,
    took: work::Took,
    reading: Option<work::fork_tree::Reading>,
    payer: Option<u64>,
    on: Option<work::RanAs>,
) -> Event {
    match reading {
        Some(reading) => Event::ForkRead {
            run,
            round,
            took,
            reading: Box::new(reading),
            payer,
            on,
        },
        None => Event::Forked {
            run,
            round,
            took,
            payer,
            on,
        },
    }
}

/// What cuts a fork when whoever asked it gives the request up: dropped, it sets the way the fork's carrier is told to
/// stop it by.
struct CutOnDrop(watch::Sender<bool>);

impl Drop for CutOnDrop {
    fn drop(&mut self) {
        // A fork that has ended has no one to tell, and the value is kept for a receiver that is still there.
        self.0.send_replace(true);
    }
}

/// The original work, round and last first try, and how far its omitted rounds have been read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ForkLaterMark {
    pub work: WorkNumber,
    pub round: (RunId, usize),
    pub through: Seq,
    pub offset: usize,
}

/// Omitted rounds in one CLI reply and where to continue.
#[derive(Debug, PartialEq, Eq)]
pub struct ForkLaterPage {
    pub round: (RunId, usize),
    pub page: LaterRoundsPage,
    pub next: Option<ForkLaterMark>,
}

impl ForkLaterPage {
    fn first(work: WorkNumber, round: (RunId, usize), later: &LaterRounds) -> Self {
        let page = later.first_page();
        let next = later
            .through()
            .filter(|_| page.remaining > 0)
            .map(|through| ForkLaterMark {
                work,
                round,
                through,
                offset: page.rounds.len(),
            });
        Self { round, page, next }
    }
}

fn fork_later_page(driver: &Driver, mark: ForkLaterMark) -> Option<ForkLaterPage> {
    if mark.offset == 0 || !mark.offset.is_multiple_of(FORK_LATER_LIMIT) {
        return None;
    }
    let kept = driver.work(mark.work)?;
    let page = driver
        .tally(mark.work)?
        .fork_later_page(kept.work, mark.round, mark.through, mark.offset)?;
    let next = (page.remaining > 0).then(|| ForkLaterMark {
        offset: mark.offset + page.rounds.len(),
        ..mark
    });
    Some(ForkLaterPage {
        round: mark.round,
        page,
        next,
    })
}

/// Runs a fork in a task of its own, so that what it took is kept with the work whether or not whoever asked is still
/// there to be answered: what it answered or why it could not be asked, and where its task ended without saying what it
/// took, why. A fork that ran took what it cost, whether or not it answered, and may have left processes running, which
/// were stopped; the work keeps both. One refused before its program ran took nothing and left nothing.
async fn run_fork(
    agents: Arc<dyn Rounds>,
    to: mpsc::UnboundedSender<Message>,
    fork: Fork,
) -> Result<Result<Forked, ForkFailed>, String> {
    let (work, run, round) = (fork.work, fork.run, fork.round);
    let (teller, teller_after) = (fork.teller.clone(), fork.teller.clone());
    let sent = to.clone();
    let task = tokio::spawn(async move {
        let forked = agents.fork(fork).await;
        // default: a failed fork has no completed usage report and still gives its events through fork_events.
        if let Ok(forked) = &forked {
            carriers::send_usage(&sent, &forked.account, forked.account_addition, forked.usage.clone());
        }
        let recorded = teller.recorded();
        let beginning = teller.reading().filter(|_| recorded);
        for event in fork_events(run, round, &forked, (recorded, beginning), teller.payer()) {
            if let Err(why) = keep_fork_event(&sent, work, event).await {
                return Err(fork_end_not_saved(why));
            }
        }
        // The tool's reply gives only the facts known of the fork's failure; the text the failure gave, a path in it, is
        // kept here.
        if let Err(failed) = &forked {
            engine_log::say!("{work}: the fork failed: {}", failed.why);
        }
        forked
    });
    match task.await {
        Ok(forked) => Ok(forked),
        Err(e) => {
            // A fork whose task ended without saying what it took: what it took is not known, and the work keeps
            // that, as it keeps the end of every fork it recorded the beginning of.
            if teller_after.recorded() {
                let took = work::Took::not_known();
                let reading = teller_after.reading().cloned().map(|mut reading| {
                    for start in &mut reading.starts {
                        start.ended = work::fork_tree::End::Indeterminate;
                    }
                    reading
                });
                let ended = fork_end(run, round, took, reading, teller_after.payer(), None);
                if let Err(why) = keep_fork_event(&to, work, ended).await {
                    return Ok(Err(fork_end_not_saved(why)));
                }
            }
            engine_log::say!("{work}: the fork's task failed: {e}");
            Err(format!("The fork's task failed: {e}"))
        }
    }
}

fn fork_end_not_saved(why: String) -> ForkFailed {
    use work::fork_tree::{Reason, Stage, Stop};
    ForkFailed {
        why,
        diagnostic: Box::new(ForkDiagnostic::started(ForkProgress {
            end: ForkEnd::Isolated(Stop {
                stage: Stage::Evidence,
                reason: Reason::Evidence,
            }),
            question_calls: None,
            problem: None,
        })),
        took: None,
        left: 0,
        on: None,
    }
}

async fn keep_fork_event(to: &mpsc::UnboundedSender<Message>, work: WorkNumber, event: Event) -> Result<(), String> {
    if matches!(event, Event::ForkRead { .. }) {
        let (kept, answer) = oneshot::channel();
        to.send(Message::HappenedAndKept { work, event, kept })
            .map_err(|_| "The engine stopped before recording the isolated fork.")?;
        if answer.await != Ok(true) {
            return Err("The isolated fork's end was not kept.".into());
        }
    } else {
        // default: An ordinary fork can still give its answer after the engine loop ends.
        let _ = to.send(Message::Happened { work, event });
    }
    Ok(())
}

/// A fork of a round of a work, read from the driver as the work is kept: none where there is no such work, and inside,
/// the fork, or why none can be asked. The round asked is the run's last that has ended where none is named, and one
/// that has not ended is refused. A question that says nothing, and no block to write the answer in, are refused first,
/// for the command line and the tool alike: a fork is paid for with something to answer and somewhere to write it.
pub fn fork_of(
    driver: &Driver,
    (work, run, round): (WorkNumber, RunId, Option<usize>),
    (question, into): (String, String),
    (teller, cut): (ForkTeller, watch::Receiver<bool>),
) -> Option<Result<Fork, ForkFailed>> {
    prepare_fork(driver, (work, run, round), (question, into), (teller, cut))
        .map(|prepared| prepared.map(|(fork, _)| fork))
}

/// The words of the flow version the round began on that say how a version stands in a message; none where the store
/// holds them not, or they lack what is needed, and the caller refuses the replacement; why not, where the store cannot
/// be read, which is no sign that they were not kept.
fn kept_words(
    driver: &Driver,
    work: WorkNumber,
    run: RunId,
    round: usize,
) -> Result<Option<context::resend::Words>, store::Fault> {
    let Some((given, results)) = driver.round_words(work, run, round)? else {
        return Ok(None);
    };
    // default: words that lack what is needed are told as not kept.
    Ok(context::resend::Words::read(&given, &results).ok())
}

/// The version of the block that a resent message is to show, by its number among the block's versions; why none can be
/// given: the work has none of that number, or it cannot be read, which is no sign that there is none.
fn resend_version(
    flow: &Compiled,
    work: &work::Work,
    block: &decide::BlockId,
    number: u64,
) -> Result<context::message::Version, ResendProblem> {
    let none = || ResendProblem::Version {
        block: block.as_str().to_string(),
        version: number,
    };
    let at = work.records.place(block, number).ok_or_else(none)?;
    context::version_of(flow, work, block, at).map_err(|why| match work.content(block, at) {
        Ok(None) => none(),
        // default: whatever this second read gives, the first failed, and its own words are logged.
        _ => {
            engine_log::say!("a version to be resent cannot be read: {why}");
            ResendProblem::VersionUnread {
                block: block.as_str().to_string(),
                version: number,
            }
        }
    })
}

/// A fork that is sent the message of a round of `target` again, or why none can be: none where there is no such work.
/// It begins at the end of the last earlier round that reached the session, and runs with the model and effort of the
/// resent round.
fn prepare_resend(
    driver: &Driver,
    caller: WorkNumber,
    target: WorkNumber,
    resend: &fork_tool::Resend,
    start: (ForkTeller, watch::Receiver<bool>),
) -> Option<Result<Fork, ForkFailed>> {
    let refuse = |why: String, problem| Some(Err(ForkFailed::before_start(why, problem)));
    let unsent = |why: &str, problem| refuse(why.to_string(), ForkPreparation::Resend(problem));
    // The store's own words may hold a path of this machine: they go to the engine's log, not to the asker.
    let unread_flow = |fault: store::Fault| {
        engine_log::say!("the flow version of a round to be resent cannot be read: {fault}");
        unsent(
            "The words of the round's flow version cannot be read.",
            ResendProblem::FlowUnread,
        )
    };
    let kept = driver.work(target)?;
    if trial_project(driver, caller, target).is_err() {
        return unsent(
            "The works must belong to the same recorded project.",
            ResendProblem::Project,
        );
    }
    let tally = driver.tally(target)?;
    let (run, round) = (RunId(resend.run), resend.round);
    let Some(last) = tally.last_try(kept.work, run, round) else {
        return refuse(
            format!("{target} has no round {round} of run {} that ran.", run.0),
            ForkPreparation::RoundUnavailable,
        );
    };
    if let Some(work::Back::Failed { failure, why, .. }) = kept.work.back.get(&(run, round)).map(|back| &**back)
        && decide::run::refused_for_safety(*failure, why)
    {
        return unsent(
            "The service's safety check flagged the round's message.",
            ResendProblem::Flagged,
        );
    }
    let Some((begin_run, begin_round)) = tally.round_before(kept.work, run, round) else {
        return unsent(
            "The round is the first its session held.",
            ResendProblem::NoEarlierRound,
        );
    };
    // Words of the flow are needed only to put another version in: a message that goes as it was kept needs none.
    let words = match resend.replace.is_empty() {
        true => None,
        false => match kept_words(driver, target, run, round) {
            Ok(Some(words)) => Some(words),
            Ok(None) => {
                return unsent(
                    "The words of the round's flow version were not kept.",
                    ResendProblem::WordsNotKept,
                );
            }
            Err(fault) => return unread_flow(fault),
        },
    };
    let mut replacements = Vec::new();
    for (replace, words) in (resend.replace.iter()).filter_map(|replace| Some((replace, words.as_ref()?))) {
        let block = decide::BlockId::from(replace.block.as_str());
        let version = match resend_version(kept.flow, kept.work, &block, replace.with) {
            Ok(version) => version,
            Err(problem @ ResendProblem::VersionUnread { .. }) => {
                return unsent("The version of the block cannot be read.", problem);
            }
            Err(problem) => return unsent("The block has no such version to give.", problem),
        };
        let declared = kept.flow.blocks.get(&block);
        // No file by the block's name is a block the round's version declares for each cell or line, or does not hold.
        let then = match driver.round_block(target, run, round, &replace.block) {
            Ok(then) => then,
            Err(fault) => return unread_flow(fault),
        };
        // Whether a message now leaves part of the version out, as an answered question of the engine's.
        let place = decide::Seq(version.place);
        let shortened = context::shortened(&kept.work.records, place, None, &version.content, "").is_some();
        if !words.given_as_kept(declared, then.as_deref(), &version, shortened) {
            return unsent(
                "A message does not give the block as it is kept.",
                ResendProblem::NotAsKept {
                    block: replace.block.clone(),
                },
            );
        }
        let is_choice = context::resend::is_choice(declared, then.as_deref());
        replacements.push(context::resend::Replacement {
            block: replace.block.clone(),
            shown: replace.version,
            text: words.section(&replace.block, is_choice, &version),
        });
    }
    let resent = carriers::ForkResend {
        run,
        round,
        words,
        replacements,
        model: last.on.model.clone(),
        effort: last.on.effort.clone(),
    };
    prepare_fork_with_trial(
        driver,
        (target, begin_run, Some(begin_round)),
        None,
        start,
        None,
        Some(resent),
    )
    .map(|prepared| prepared.map(|(fork, _)| fork))
}

fn prepare_fork(
    driver: &Driver,
    target: (WorkNumber, RunId, Option<usize>),
    asked: (String, String),
    start: (ForkTeller, watch::Receiver<bool>),
) -> Option<Result<(Fork, LaterRounds), ForkFailed>> {
    prepare_fork_with_trial(driver, target, Some(asked), start, None, None)
}

fn prepare_fork_with_trial(
    driver: &Driver,
    (work, run, round): (WorkNumber, RunId, Option<usize>),
    asked: Option<(String, String)>,
    (teller, cut): (ForkTeller, watch::Receiver<bool>),
    reading: Option<(WorkNumber, HaltId)>,
    resend: Option<carriers::ForkResend>,
) -> Option<Result<(Fork, LaterRounds), ForkFailed>> {
    let refuse = |why, problem| Some(Err(ForkFailed::before_start(why, problem)));
    // A preview and a resent message ask nothing and write nowhere.
    if let Some((question, into)) = &asked {
        if question.trim().is_empty() {
            return refuse("The question says nothing.".to_string(), ForkPreparation::EmptyQuestion);
        }
        if into.trim().is_empty() {
            return refuse(
                "The block the answer is written in is not named.".to_string(),
                ForkPreparation::MissingDestination,
            );
        }
    }
    // default: a preview and a resent message ask nothing and write nowhere.
    let (question, into) = asked.unwrap_or_default();
    let kept = driver.work(work)?;
    let authorized = match reading {
        Some((caller, call)) => match trial_project(driver, caller, work) {
            Ok(project) => Some((caller, call, project.to_owned())),
            Err(problem) => return refuse("The works must belong to the same recorded project.".into(), problem),
        },
        None => None,
    };
    let tally = driver.tally(work)?;
    let ended = matches!(kept.decision(), decide::Decision::Ended(_));
    let ran = tally.last_tried_round(run);
    // Of a work that has not ended, a round has ended once its run has come back from as many rounds. One under way is
    // not forked: its session is being written, and the round's last message is not yet there to begin at. A work that
    // has ended has no round under way, whether or not each round it was cut in came back.
    let back = match ended {
        true => usize::MAX,
        false => tally.returned(run),
    };
    let Some(round) = round.or(ran.map(|ran| ran.min(back)).filter(|round| *round > 0)) else {
        return refuse(
            match ran {
                None => format!("{work} has no round of run {} that ran.", run.0),
                Some(_) => format!("{work} has no round of run {} that has ended.", run.0),
            },
            ForkPreparation::RoundUnavailable,
        );
    };
    if tally.last_try(kept.work, run, round).is_none() {
        return refuse(
            format!("{work} has no round {round} of run {} that ran.", run.0),
            ForkPreparation::RoundUnavailable,
        );
    }
    if round > back {
        return refuse(
            format!(
                "Round {round} of run {} of {work} has not ended: ask a round that has, of which the run has {back}.",
                run.0
            ),
            ForkPreparation::RoundUnderWay,
        );
    }
    // A fork begins at the round's last message, and that of a round the service's safety check flagged is the message
    // it refused: the fork would send it again and be refused too. The rounds before it are forked as any other.
    if let Some(work::Back::Failed { failure, why, .. }) = kept.work.back.get(&(run, round)).map(|back| &**back)
        && decide::run::refused_for_safety(*failure, why)
    {
        return refuse(
            format!(
                "Round {round} of run {} of {work} was flagged by the service's safety check, and a fork of it would \
                 begin with the message refused: ask an earlier round.",
                run.0
            ),
            ForkPreparation::Flagged,
        );
    }
    let placement = tally.round_line(run, round);
    let Some((mut origin, later)) = tally.fork_origin(kept.work, run, round) else {
        let (why, problem) = match placement {
            Some(driver::versions::RoundLine::Engine) => (
                "The round's cell runs in no session.".to_string(),
                ForkPreparation::SessionUnavailable,
            ),
            Some(driver::versions::RoundLine::BeforeVersions) => (
                format!(
                    "The version of the flow {work} ran on was not kept: which session its round ran in is not known."
                ),
                ForkPreparation::RoundSessionUnreadable,
            ),
            _ => (
                "The round's line could not be read from the version of the flow it began on.".to_string(),
                ForkPreparation::RoundSessionUnreadable,
            ),
        };
        return refuse(why, problem);
    };
    let Some(reads_only) = placement.and_then(driver::versions::RoundLine::reads_only) else {
        return refuse(
            "The version of the flow the round began on does not say whether the line's agents only read.".to_string(),
            ForkPreparation::RoundPermissionsUnavailable,
        );
    };
    origin.last_refused = origin.last.as_ref().and_then(|last| {
        let under_way = !ended && last.round > tally.returned(last.run);
        if under_way {
            return Some(LastRefusal::UnderWay);
        }
        match kept.work.back.get(&(last.run, last.round)).map(|back| &**back) {
            Some(work::Back::Failed { failure, why, .. }) if decide::run::refused_for_safety(*failure, why) => {
                Some(LastRefusal::Flagged)
            }
            _ => None,
        }
    });
    let tree_trial = match authorized {
        None => None,
        Some((caller, call, project)) => match driver.fork_tree(work, run, round) {
            Ok((tries, entry_directories)) => Some(ForkTreeTrial {
                caller,
                call,
                project,
                tries,
                entry_directories,
                previous: None,
            }),
            Err(driver::ForkTreeError::NoVersion) => {
                return refuse(
                    "The requested round has no verifiable design tree version.".into(),
                    ForkPreparation::TreeVersionUnavailable,
                );
            }
            Err(driver::ForkTreeError::Unreadable(why)) => {
                return refuse(
                    format!("The original design tree cannot be read: {why}."),
                    ForkPreparation::TreeReadUnavailable,
                );
            }
            Err(error) => {
                return refuse(
                    format!("The original design tree's permissions or format could not be read: {error:?}"),
                    ForkPreparation::TreeReadUnavailable,
                );
            }
        },
    };
    let accounts = match origin.last.as_ref() {
        Some(last) => driver.fork_accounts(
            &last.on.program,
            last.on.account.as_deref(),
            kept.item.account.as_ref().map(|pin| pin.account.as_str()),
        ),
        // default: the carrier reports the missing session before using the account view.
        None => Default::default(),
    };
    let fork = Fork {
        work,
        reads_only,
        item: kept.item.clone(),
        origin: Some(origin),
        // The files the sent message names hold the results cut from it.
        results: if tree_trial.is_none() {
            let (run, round) = resend
                .as_ref()
                // default: a fork asked a question is given the results of the round it begins at.
                .map_or((run, round), |resend| (resend.run, resend.round));
            carriers::ForkResultFile::of_round(tally, kept.work, run, round)
        } else {
            Vec::new()
        },
        tree_trial,
        resend,
        run,
        round,
        question,
        into,
        ended,
        accounts,
        teller,
        cut,
    };
    Some(Ok((fork, later)))
}

fn trial_project(driver: &Driver, caller: WorkNumber, target: WorkNumber) -> Result<&str, ForkPreparation> {
    let project = |work| {
        driver
            .work_listed(work)?
            .item
            .project
            .as_deref()
            .filter(|name| !name.trim().is_empty())
    };
    match (project(caller), project(target)) {
        (Some(asking), Some(original)) if asking == original => Ok(original),
        (Some(_), Some(_)) => Err(ForkPreparation::TreeProjectMismatch),
        _ => Err(ForkPreparation::TreeProjectUnavailable),
    }
}

/// The fault of an answer that stops the loop. A refusal or a recoverable save failure normally pauses only its work
/// ([`Service::carried`]). Startup recovery also needs each charge kept before it can go on.
fn answer(work: WorkNumber, failed: Failed) -> Fault {
    match failed {
        Failed::Stopped { fault, .. } => Fault::Driver(fault),
        failed => Fault::Answer { work, failed },
    }
}

/// The fault that stopped the driver, where the refusal says it stopped.
fn stopped(refusal: &Refusal) -> Option<Fault> {
    match refusal {
        Refusal::Failed(Failed::Stopped { fault, .. }) => Some(Fault::Driver(fault.clone())),
        _ => None,
    }
}

/// What a look at the acts' host found, run in a task of its own: whether it reached the host. A look that panicked
/// found it not reached, and says so: the wait for the host goes on and the System view says it is not reached, where
/// taking it as no look at all would leave the last look standing, which may be that it was reached.
async fn looked(look: impl FnOnce() -> bool + Send + 'static) -> bool {
    match tokio::task::spawn_blocking(look).await {
        Ok(reached) => reached,
        Err(e) => {
            engine_log::say!("the look at the acts' host failed, so it is taken as not reached: {e}");
            false
        }
    }
}

/// Whether the work's rounds are held back now, so that its `run_tests` calls and its next measurement slice wait and a
/// visit of the machine queue it has under way ends: the engine paused it, or its item is on hold or out of the running
/// scope.
fn held_back(kept: &driver::Kept<'_>) -> bool {
    decide::walk::paused(&kept.work.records) || decide::stop_value(&kept.flow.flow, &kept.work.records).is_some()
}

#[cfg(test)]
mod tests {
    //! Which carrier a round of a work is read from, and what a fork of it reads its session by, as the version of the
    //! flow the work is on has them, what a keep-warm ping holds back, and which round is given the tests of the merged
    //! checks.

    use std::path::Path;

    use decide::{End, Pauser};
    use flow::Has;
    use store::{First, Item, WorkHead};
    use work::Work;

    use super::*;

    // A look at the acts' host that panics found the host not reached, and is not no look: the driver is told it was not
    // reached. Fails where the panic is dropped as no look, which leaves the last look standing.
    #[tokio::test]
    async fn a_look_at_the_acts_host_that_panics_found_it_not_reached() {
        assert!(looked(|| true).await);
        assert!(!looked(|| false).await);
        assert!(!looked(|| panic!("the look at the host broke")).await);
    }

    // What the work keeps of a fork is what it took where its program ran, whether it answered or not, with what its
    // program left running before it where it left any, and nothing of one refused before it ran, unless the work
    // recorded that it began: that is ended by what it took, nothing where it took nothing, so that each fork that
    // began has the one entry that ends it. Fails where a begun fork that took nothing is left with no end.
    #[test]
    fn a_fork_that_ran_is_kept_whether_it_answered_or_failed_and_one_refused_before_it_ran_is_not() {
        let cost = work::Took {
            usd_micros: 400_000,
            uncached_tokens: 120,
            ..work::Took::NOTHING
        };
        let forked = |left| Forked {
            into: "found".to_string(),
            answer: None,
            text: "It said this.".to_string(),
            diagnostic: ForkDiagnostic::started(ForkProgress {
                end: ForkEnd::Returned,
                question_calls: None,
                problem: None,
            }),
            took: cost,
            read: Some(9_000),
            first_context: Some(10_000),
            compacted_first: false,
            held: Some(10_000),
            expired: None,
            round: (RunId(7), 1),
            kept: "/k/7-1.fork.1.answer".to_string(),
            account: "work".to_string(),
            instead: None,
            usage: Vec::new(),
            account_addition: None,
            left,
            on: None,
        };
        let took = Event::Forked {
            run: RunId(7),
            round: 1,
            took: cost,
            payer: None,
            on: None,
        };
        let left = |processes| Event::LeftBehind {
            of: work::Left::Fork {
                run: RunId(7),
                round: 1,
            },
            processes,
        };
        assert_eq!(
            fork_events(RunId(7), 1, &Ok(forked(0)), (false, None), None),
            std::slice::from_ref(&took)
        );
        assert_eq!(
            fork_events(RunId(7), 1, &Ok(forked(2)), (false, None), None),
            [left(2), took.clone()]
        );
        let failed = |left| ForkFailed {
            why: "The fork wrote no answer.".to_string(),
            diagnostic: Box::new(ForkDiagnostic::started(ForkProgress {
                end: ForkEnd::MissingReturn,
                question_calls: None,
                problem: None,
            })),
            took: Some(cost),
            left,
            on: None,
        };
        assert_eq!(
            fork_events(RunId(7), 1, &Err(failed(0)), (false, None), None),
            std::slice::from_ref(&took)
        );
        assert_eq!(
            fork_events(RunId(7), 1, &Err(failed(1)), (false, None), None),
            [left(1), took.clone()]
        );
        let refused = ForkFailed::from("No account is in use.");
        assert!(fork_events(RunId(7), 1, &Err(refused.clone()), (false, None), None).is_empty());
        // The same, of a fork whose beginning the work recorded, is ended by an entry of nothing taken.
        let nothing = Event::Forked {
            run: RunId(7),
            round: 1,
            took: work::Took::NOTHING,
            payer: None,
            on: None,
        };
        assert_eq!(fork_events(RunId(7), 1, &Err(refused), (true, None), None), [nothing]);
        // One that took something is ended by that, begun or not.
        assert_eq!(
            fork_events(RunId(7), 1, &Err(failed(0)), (true, None), None),
            std::slice::from_ref(&took)
        );
    }

    /// The item of one work on the deliver flow and the work's head, as the store keeps them, with an earlier version
    /// of the flow, on which `V1` is an agent's and `W1` the engine's, where the flow installed has `V1` as the engine's
    /// and no `W1`.
    struct Stored {
        installed: Compiled,
        outline: flow::Outline,
        head: WorkHead,
        item: Item,
        work: Work,
    }

    impl Stored {
        fn new() -> Stored {
            let installed = repo_flows::deliver();
            let mut outline = flow::Outline::of(&installed);
            let v1 = (outline.cells.iter_mut())
                .find(|c| c.id.as_str() == "V1")
                .expect("the one cell");
            let mut w1 = v1.clone();
            v1.agent = true;
            w1.id = CellId::from("W1");
            outline.cells.push(w1);
            let first = First {
                title: "A work".to_string(),
                level: None,
                project: None,
                depends_on: Vec::new(),
                tags: Vec::new(),
                continues: None,
            };
            Stored {
                head: WorkHead {
                    number: WorkNumber(1),
                    item: ItemNumber(1),
                    flow: installed.name.clone(),
                    added: Time(0),
                },
                item: Item::new(ItemNumber(1), Time(0), first, Vec::new()),
                work: Work::default(),
                installed,
                outline,
            }
        }

        /// The earlier version, on which the work ended cancelled.
        fn earlier(&self) -> driver::On {
            driver::On::Earlier {
                version: "earlier".to_string(),
                outline: Arc::new(self.outline.clone()),
                end: End::Cancelled,
                reading: Default::default(),
            }
        }

        /// The work on this version.
        fn kept<'a>(&'a self, on: &'a driver::On) -> driver::Kept<'a> {
            driver::Kept {
                head: &self.head,
                item: &self.item,
                flow: &self.installed,
                on,
                accounts: None,
                passed: &[],
                work: &self.work,
            }
        }
    }

    // The two tests below read a work on an earlier version as that version has it, and one on none kept as none, so
    // that a reading of the flow installed fails each. Milliseconds: what each catches is one reading of the service's,
    // which no test of a running service reaches.

    // The carrier a round of a cell is read from is the one the version has the cell run by; of a work on none kept,
    // none, so that both carriers are asked.
    #[test]
    fn a_rounds_carrier_is_the_one_the_version_the_work_is_on_has_its_cell_run_by_and_none_of_a_work_on_none_kept() {
        let stored = Stored::new();
        let earlier = stored.earlier();
        let kept = stored.kept(&earlier);
        assert_eq!(kind_of(&kept, &CellId::from("V1")), Some(Kind::Agent));
        assert_eq!(kind_of(&kept, &CellId::from("W1")), Some(Kind::Engine));
        let none = driver::On::NotKept { end: End::Cancelled };
        assert_eq!(kind_of(&stored.kept(&none), &CellId::from("V1")), None);
    }

    // The tests of the merged checks go to a round of an engine's own cell, which is the one that judges a check, and to no
    // agent's round, for which they are not even read. Milliseconds.
    #[test]
    fn the_tests_of_the_merged_checks_are_given_to_a_round_of_the_engine_only_and_read_for_no_other() {
        let merged = || Arc::new(BTreeSet::from([work::timed::NamedTest::of("carry", "tools::tests::a")]));
        assert_eq!(known_for(Kind::Engine, merged).len(), 1);
        let agent = known_for(Kind::Agent, || panic!("the tests are read for an agent's round"));
        assert!(agent.is_empty());
    }

    #[test]
    fn a_fork_is_refused_when_the_version_the_round_ran_on_was_not_kept() {
        let mut stored = fork_history_records(1, false, 1);
        stored.work.flows = Default::default();
        let (driver, number) = open_fork_history(stored, None);
        let failed = fork_of(
            &driver,
            (number, RunId(1), Some(1)),
            ("Why?".to_string(), "found".to_string()),
            (ForkTeller::to_none(number, Default::default()), watch::channel(false).1),
        )
        .expect("the work exists")
        .expect_err("the version was not kept");
        assert_eq!(
            failed.why,
            "The version of the flow W1 ran on was not kept: which session its round ran in is not known."
        );
        let tool = &repo_flows::beside().tools["fork"];
        assert_eq!(
            fork_tool::failure(tool, "found", &failed),
            "The fork's program did not start. The round's flow version could not identify its session."
        );
        assert_eq!(
            failed.diagnostic.attempt,
            ForkAttempt::NotStarted(ForkPreparation::RoundSessionUnreadable)
        );
    }

    #[test]
    fn an_isolated_fork_needs_a_recorded_project_even_when_a_work_asks_it_of_itself() {
        let (driver, number) = open_fork_history(fork_history_records(1, false, 1), None);
        assert_eq!(
            trial_project(&driver, number, number),
            Err(ForkPreparation::TreeProjectUnavailable)
        );
        let (_stop, cut) = watch::channel(false);
        let failed = prepare_fork_with_trial(
            &driver,
            (number, RunId(1), Some(1)),
            Some(("Read the tree".into(), "found".into())),
            (ForkTeller::to_none(number, Default::default()), cut),
            Some((number, HaltId(5))),
            None,
        )
        .unwrap()
        .unwrap_err();
        assert_eq!(
            failed.diagnostic.attempt,
            ForkAttempt::NotStarted(ForkPreparation::TreeProjectUnavailable)
        );
        assert!(failed.took.is_none());
    }

    #[tokio::test]
    async fn an_isolated_fork_end_must_be_saved_before_its_task_can_reply() {
        let (to, mut inbox) = mpsc::unbounded_channel();
        let reading: work::fork_tree::Reading = serde_json::from_value(serde_json::json!({
            "caller":1,"call":2,"target":3,"project":"project","run":2,"round":1,"attempt":1,
            "message":"m-1","program":"claude","model":"sonnet","commit":"commit","tree":"tree",
            "fork":1,"into":"found","form_digest":"form","starts":[]
        }))
        .unwrap();
        let event = fork_end(RunId(2), 1, work::Took::NOTHING, Some(reading), None, None);
        let task = tokio::spawn(async move { keep_fork_event(&to, WorkNumber(3), event).await });
        let Some(Message::HappenedAndKept { kept, .. }) = inbox.recv().await else {
            panic!("the task must request confirmation of the isolated end");
        };
        assert!(!task.is_finished());
        kept.send(false).expect("the task waits for the store");
        assert!(task.await.unwrap().is_err());
    }

    /// A completed work with one growing session, or with the first two attempts in an earlier session.
    /// The final run may retry its task before the requested round.
    fn fork_history_records(length: u64, another_session: bool, last_run_rounds: usize) -> Stored {
        let mut stored = Stored::new();
        stored.outline = flow::Outline::of(&stored.installed);
        stored
            .outline
            .lines
            .extend(["engineer", "plan_reviewer"].map(|name| flow::outline::OutlinedLine {
                name: name.to_string(),
                reads_only: Some(false),
                anew_at_limit: false,
            }));
        let cell = &mut stored.outline.cells[0];
        cell.agent = true;
        cell.line = Some("engineer".to_string());
        let cell = cell.id.clone();
        let work = &mut stored.work;
        work.added_on("earlier".to_string());
        work.moments.push(work::Moment {
            from: Seq(1),
            at: Time(1),
            launch: None,
            applied: None,
        });
        let mut at = 8;
        for run in 1..=length {
            if another_session && run == 3 {
                work.sessions.push(work::Session {
                    at: Seq(at - 1),
                    line: "engineer".to_string(),
                    why: work::Why::Owner,
                });
            }
            let run = RunId(run);
            work.records.push_started(decide::Started {
                run,
                cell: cell.clone(),
                at: Seq(at),
                because: Vec::new(),
                basis: Default::default(),
            });
            let rounds = if run.0 == length { last_run_rounds } else { 1 };
            for round in 1..=rounds {
                let failed = round < rounds;
                work.records.push_rounds(decide::Round { run, at: Seq(at + 1) });
                work.ran.push(work::Ran {
                    at: Seq(at + 2),
                    run,
                    round,
                    attempt: 1,
                    on: RanOn {
                        program: "claude".to_string(),
                        level: "1".to_string(),
                        model: "model".to_string(),
                        effort: None,
                        directory: None,
                        account: None,
                    },
                });
                work.given.insert((run, round), work::Given::Task);
                work.records.push_returned(decide::Returned {
                    run,
                    at: Seq(at + 4),
                    ended: if failed {
                        decide::Ending::Failed
                    } else {
                        decide::Ending::CameBack
                    },
                    calls_line: None,
                    failed: None,
                });
                if failed {
                    work.back.insert(
                        (run, round),
                        Arc::new(work::Back::Failed {
                            why: "The program failed.".to_string(),
                            failure: decide::run::Failure::Passing,
                            resets: None,
                            hindrance: None,
                            outside: Vec::new(),
                        }),
                    );
                }
                let report = match (run.0, round) {
                    (1, 1) => Some((3_000, 1_000, 0)),
                    (2, 1) => Some((30_000, 0, 100_000)),
                    _ => None,
                };
                let spent = if let Some((usd_micros, uncached_tokens, cached_tokens)) = report {
                    work.measured.push(work::Measured {
                        at: Seq(at + 3),
                        run,
                        round,
                        attempt: 1,
                        measures: work::Measures::default(),
                    });
                    work::Spent {
                        took: work::Took {
                            usd_micros,
                            uncached_tokens,
                            cached_tokens,
                            cache_written_tokens: Some(0),
                            ..work::Took::NOTHING
                        },
                        ..work::Spent::NOTHING
                    }
                } else {
                    work::Spent::NOTHING
                };
                work.spent.insert((run, round), spent);
                at += 8;
            }
            work.records.push_abandoned(decide::Abandoned {
                at: Seq(at - 3),
                run,
                guarded: false,
                why: None,
            });
        }
        work.records.push_cancels(Seq(at - 2));
        stored
    }

    fn store_fork_history(stored: &Stored, later: Option<&flow::Outline>) -> (store::Store, WorkNumber) {
        keep_fork_history(store::Store::in_memory().expect("the store"), stored, later)
    }

    fn keep_fork_history(
        mut store: store::Store,
        stored: &Stored,
        later: Option<&flow::Outline>,
    ) -> (store::Store, WorkNumber) {
        for (version, outline) in [
            ("earlier", Some(&stored.outline)),
            ("later", later),
            ("bare", later),
            ("formed", later),
            ("choice", later),
        ] {
            if let Some(outline) = outline {
                store
                    .keep_flow(&store::KeptFlow {
                        version: version.to_string(),
                        name: stored.head.flow.clone(),
                        files: message_words(version),
                        outline: outline.to_json(),
                    })
                    .expect("the outline is kept");
            }
        }
        let first = First {
            title: stored.item.title.clone(),
            level: None,
            project: stored.item.project.clone(),
            depends_on: Vec::new(),
            tags: Vec::new(),
            continues: None,
        };
        let (_, number) = store
            .add(&first, &stored.head.flow, Time(0), &stored.work, Default::default())
            .expect("the work is kept");
        (store, number)
    }

    /// The words of a message each flow version keeps: `earlier` heads a version given whole as an edition, `later`
    /// keeps the repository's words, and `bare` keeps none.
    fn message_words(version: &str) -> BTreeMap<String, (String, String)> {
        let given = include_str!("../../../flow/agents/message/given.toml");
        let results = include_str!("../../../flow/agents/message/results.toml");
        let given = match version {
            "earlier" | "formed" | "choice" => {
                given.replace("## `{block}`, version {number}", "## `{block}`, edition {number}")
            }
            "later" => given.to_string(),
            _ => return BTreeMap::new(),
        };
        // The flow installed here does not hold `plan_agent`, so the round's version alone says how it is given.
        let declared = match version {
            "formed" => "names_item = true\n",
            "choice" => "values = [\"yes\", \"no\"]\n",
            _ => "what = \"The plan.\"\n",
        };
        [
            ("../agents/message/given.toml", given),
            ("../agents/message/results.toml", results.to_string()),
        ]
        .into_iter()
        .chain([("blocks/plan/plan_agent.toml", declared.to_string())])
        .map(|(path, text)| (path.to_string(), (work::digest(&text), text)))
        .collect()
    }

    fn open_fork_history(stored: Stored, later: Option<flow::Outline>) -> (Driver, WorkNumber) {
        let (store, number) = store_fork_history(&stored, later.as_ref());
        let (driver, _) = Driver::open(
            Box::new(store),
            vec![stored.installed],
            BTreeMap::new(),
            None,
            Time(10),
            Launch::new("test", &["claude"]),
        )
        .expect("the driver opens");
        (driver, number)
    }

    /// A cancelled work whose rounds met the named account's limit at the given times.
    fn store_fork_failures(
        store: &mut store::Store,
        stored: &Stored,
        account: &str,
        failures: impl IntoIterator<Item = u64>,
    ) {
        let mut work = Work::default();
        work.added_on("earlier".to_string());
        let cell = stored.outline.cells[0].id.clone();
        let mut at = 8;
        for (i, time) in failures.into_iter().enumerate() {
            let run = RunId(i as u64 + 1);
            work.moments.push(work::Moment {
                from: Seq(at),
                at: Time(time),
                launch: None,
                applied: None,
            });
            work.records.push_started(decide::Started {
                at: Seq(at),
                run,
                cell: cell.clone(),
                because: Vec::new(),
                basis: Default::default(),
            });
            work.records.push_rounds(decide::Round { at: Seq(at + 1), run });
            work.ran.push(work::Ran {
                at: Seq(at + 2),
                run,
                round: 1,
                attempt: 1,
                on: RanOn {
                    program: "claude".to_string(),
                    level: "1".to_string(),
                    model: "model".to_string(),
                    effort: None,
                    directory: None,
                    account: Some(account.to_string()),
                },
            });
            work.records.push_returned(decide::Returned {
                at: Seq(at + 3),
                run,
                ended: decide::Ending::Failed,
                calls_line: None,
                failed: None,
            });
            work.back.insert(
                (run, 1),
                Arc::new(work::Back::Failed {
                    why: "The account reached its usage limit.".to_string(),
                    failure: decide::run::Failure::UsageLimit,
                    resets: Some(Time(time + 100)),
                    hindrance: None,
                    outside: Vec::new(),
                }),
            );
            work.records.push_abandoned(decide::Abandoned {
                at: Seq(at + 4),
                run,
                guarded: false,
                why: None,
            });
            at += 8;
        }
        work.records.push_cancels(Seq(at));
        let first = First {
            title: format!("Limits for {account}"),
            level: None,
            project: None,
            depends_on: Vec::new(),
            tags: Vec::new(),
            continues: None,
        };
        store
            .add(&first, &stored.head.flow, Time(0), &work, Default::default())
            .expect("the work is kept");
    }

    #[cfg(debug_assertions)]
    #[test]
    fn preparing_a_fork_reads_bounded_account_and_limit_records() {
        use store::{AccountAct, AccountKind, AccountRecord, AccountTaker};

        let read = |(events, checks, rounds, failures, contributing_works), backup_program: &str| {
            let mut stored = fork_history_records(1, false, 1);
            stored.work.ran[0].on.account = Some("session".to_string());
            let (mut store, number) = store_fork_history(&stored, None);
            let mut record = |name, what, program: &str| {
                store
                    .keep_account(&AccountRecord {
                        name,
                        what,
                        at: Time(1),
                        kind: (what == AccountAct::Added).then_some(AccountKind::Token),
                        program: (what == AccountAct::Added).then(|| program.to_string()),
                        taker: AccountTaker::Owner,
                        left_resets: None,
                        left_ceiling: None,
                    })
                    .expect("the account operation is kept");
            };
            record("session".to_string(), AccountAct::Added, "claude");
            record("backup".to_string(), AccountAct::Added, backup_program);
            record("backup".to_string(), AccountAct::Taken, backup_program);
            let others: Vec<_> = (0..16).map(|i| format!("other-{i}")).collect();
            for name in &others {
                record(name.clone(), AccountAct::Added, "claude");
            }
            for _ in 0..events {
                record(others[0].clone(), AccountAct::ClosedToMoves, "claude");
                record(others[0].clone(), AccountAct::OpenedToMoves, "claude");
            }
            store_fork_failures(&mut store, &stored, &others[0], std::iter::repeat_n(15, rounds));
            store_fork_failures(
                &mut store,
                &stored,
                "session",
                [10].into_iter().chain(std::iter::repeat_n(15, failures)).chain([20]),
            );
            for _ in 0..contributing_works {
                store_fork_failures(&mut store, &stored, "session", [15]);
            }
            let (mut driver, _) = Driver::open(
                Box::new(store),
                vec![stored.installed],
                BTreeMap::new(),
                None,
                Time(30),
                Launch::new("test", &["claude", "codex"]),
            )
            .expect("the driver opens");
            for name in std::iter::once("session").chain(others.iter().take(checks).map(String::as_str)) {
                driver
                    .look_found(Time(30), Time(5), name, &Found::Well, None)
                    .expect("the check is taken");
            }
            let (entries, copies) = (decide::entries_read(), decide::entries_copied());
            let (request, reads) = driver::fork_reads::count(|| {
                fork_of(
                    &driver,
                    (number, RunId(1), Some(1)),
                    ("Why?".to_string(), "found".to_string()),
                    (ForkTeller::to_none(number, Default::default()), watch::channel(false).1),
                )
                .expect("the work exists")
                .expect("the request")
            });
            assert!(reads.accounts <= 3, "{reads:?}");
            assert!(reads.checks <= 1, "{reads:?}");
            assert!(reads.recoveries <= 1, "{reads:?}");
            assert!(reads.failures <= 1, "{reads:?}");
            assert_eq!(reads.earliest_searches, 0, "{reads:?}");
            assert_eq!(reads.maintenance, 0, "{reads:?}");
            assert_eq!(decide::entries_copied() - copies, 0);
            (request.accounts, reads, decide::entries_read() - entries)
        };
        let (short, reads, entries) = read((2, 2, 2, 2, 2), "claude");
        assert_eq!(short.resets, Some(Time(120)));
        assert_eq!(reads.limits, 1);
        assert_eq!(reads.checks, 1);
        assert_eq!(reads.failures, 1);
        let baseline = (entries, reads.rounds);
        let mut growth = Vec::new();
        for (history, volume) in [
            ("unrelated account operations", (24, 2, 2, 2, 2)),
            ("unrelated successful checks", (2, 16, 2, 2, 2)),
            ("unrelated rounds", (2, 2, 48, 2, 2)),
            ("session account failures", (2, 2, 2, 48, 2)),
            ("works with session account failures", (2, 2, 2, 2, 24)),
        ] {
            let (long, after, long_entries) = read(volume, "claude");
            assert_eq!(long, short, "{volume:?}");
            assert_eq!(after.searches, reads.searches, "{volume:?}");
            assert_eq!(after.limits, 1, "{volume:?}");
            let long = (long_entries, after.rounds);
            if long != baseline {
                growth.push((history, long));
            }
        }
        assert!(
            growth.is_empty(),
            "records and retained rounds read grew from {baseline:?} to {growth:?}"
        );
        assert_eq!(reads.rounds, 0, "the limit index supplies the failure candidates");
        let (different, after, _) = read((2, 2, 2, 2, 2), "codex");
        assert_eq!(different.preferred, short.preferred);
        assert!(different.fallback.is_none());
        assert_eq!((after.limits, after.checks, after.failures), (0, 0, 0));
    }

    fn fork_history(length: u64, another_session: bool, last_run_rounds: usize) -> (Driver, WorkNumber) {
        open_fork_history(fork_history_records(length, another_session, last_run_rounds), None)
    }

    /// What a message sent again is prepared as, of work of the project `p` whose two runs of one session each ran one
    /// round, the second on another model and effort and given the result of another call, the work moved to the flow
    /// version `later` since, and the first block `plan_agent` written once. It is asked by the work itself, or by
    /// another work of the project named `asker`.
    fn resent(
        change: impl FnOnce(&mut Stored),
        asker: Option<&str>,
        round: (u64, usize),
        with: u64,
    ) -> Result<Fork, ForkPreparation> {
        resent_of(2, change, asker, round, with)
    }

    /// [`resent`] of a work of this many runs.
    fn resent_of(
        runs: u64,
        change: impl FnOnce(&mut Stored),
        asker: Option<&str>,
        round: (u64, usize),
        with: u64,
    ) -> Result<Fork, ForkPreparation> {
        resent_on(None, runs, change, asker, round, with)
    }

    /// [`resent_of`], with the store in this file where one is given, whose kept flow files are taken from it once the
    /// driver has opened, so that reading them fails.
    fn resent_on(
        file: Option<&Path>,
        runs: u64,
        change: impl FnOnce(&mut Stored),
        asker: Option<&str>,
        round: (u64, usize),
        with: u64,
    ) -> Result<Fork, ForkPreparation> {
        let mut stored = fork_history_records(runs, false, 1);
        stored.item.project = Some("p".to_string());
        let on = &mut stored.work.ran[1].on;
        (on.model, on.effort) = ("other".to_string(), Some("max".to_string()));
        for (run, call, at) in [(1, HaltId(901), 32), (2, HaltId(902), 34)] {
            stored.work.records.push_halted(decide::Halted {
                halt: call,
                run: RunId(run),
                on: None,
                at: Seq(at),
            });
            stored.work.records.push_done(decide::Done {
                halt: call,
                at: Seq(at + 1),
            });
            let asked = work::Halt::Asked(work::Ask::Tool {
                name: "query".to_string(),
                input: String::new(),
            });
            stored.work.halts.insert(call, asked);
            stored.work.results.insert(call, format!("of run {run}").into());
            // The round already has what it was given, which is kept once.
            stored.work.given.remove(&(RunId(run), 1));
            (stored.work.given).insert((RunId(run), 1), work::Given::Results(vec![call]));
        }
        stored.work.records.push_written(decide::Written {
            at: Seq(30),
            block: "plan_agent".into(),
            by: decide::Outsider::Person,
            matters: true,
            value: None,
            empty: false,
            said_to: None,
            exchange: None,
        });
        stored
            .work
            .contents
            .insert(("plan_agent".into(), Seq(30)), "New.".into());
        stored.work.flows.push(work::OnFlow {
            at: Seq(31),
            version: Some("later".to_string()),
        });
        change(&mut stored);
        let later = stored.outline.clone();
        let store = match file {
            Some(file) => store::Store::open(file),
            None => store::Store::in_memory(),
        };
        let (mut store, number) = keep_fork_history(store.expect("the store"), &stored, Some(&later));
        let caller = match asker {
            None => number,
            Some(project) => {
                let first = First {
                    title: "Ask".to_string(),
                    level: None,
                    project: Some(project.to_string()),
                    depends_on: Vec::new(),
                    tags: Vec::new(),
                    continues: None,
                };
                let mut work = Work::default();
                work.added_on("earlier".to_string());
                let added = store.add(&first, &stored.head.flow, Time(0), &work, Default::default());
                added.expect("the asking work is kept").1
            }
        };
        let (driver, _) = Driver::open(
            Box::new(store),
            vec![stored.installed],
            BTreeMap::new(),
            None,
            Time(10),
            Launch::new("test", &["claude"]),
        )
        .expect("the driver opens");
        if let Some(file) = file {
            let other = rusqlite::Connection::open(file).expect("the database opens");
            other
                .execute("ALTER TABLE flow_files RENAME TO lost", [])
                .expect("the kept files are taken");
        }
        let asked = fork_tool::Resend {
            run: round.0,
            round: round.1,
            replace: vec![fork_tool::Replace {
                block: "plan_agent".to_string(),
                version: 4,
                with,
                other: Default::default(),
            }],
            other: Default::default(),
        };
        let told = (ForkTeller::to_none(number, Default::default()), watch::channel(false).1);
        prepare_resend(&driver, caller, number, &asked, told)
            .expect("the work exists")
            .map_err(|failed| match failed.diagnostic.attempt {
                ForkAttempt::NotStarted(why) => why,
                ForkAttempt::Started(_) => panic!("a program was started: {}", failed.why),
            })
    }

    // A message sent again begins at the end of the round before it in its session, runs on the model and effort the
    // resent round ran on, has the files of that round's cut results, and writes the version asked in the words of the
    // flow version that round began on, not the one the work is on since. Fails where it begins at the resent round or
    // the session's end, runs or restores results as the round before did, or writes in the later words.
    #[test]
    fn a_resend_begins_at_the_round_before_and_runs_as_the_resent_round_did() {
        let fork = resent(|_| {}, Some("p"), (2, 1), 1).expect("prepared");
        assert_eq!((fork.run, fork.round), (RunId(1), 1));
        assert!(fork.question.is_empty() && fork.into.is_empty());
        let results: Vec<&str> = fork.results.iter().map(|file| &*file.text).collect();
        assert!(results.contains(&"of run 2"), "{results:?}");
        let resend = fork.resend.expect("a message to send");
        assert_eq!((resend.run, resend.round), (RunId(2), 1));
        assert_eq!(
            (resend.model.as_str(), resend.effort.as_deref()),
            ("other", Some("max"))
        );
        let [replaced] = resend.replacements.as_slice() else {
            panic!("one replacement: {:?}", resend.replacements);
        };
        assert_eq!((replaced.block.as_str(), replaced.shown), ("plan_agent", 4));
        assert!(
            replaced.text.starts_with("## `plan_agent`, edition 1"),
            "{}",
            replaced.text
        );
        assert!(replaced.text.contains("New."), "{}", replaced.text);
    }

    // A round that put nothing into its session left nothing to begin at, and its next round was told as if it had not
    // run (`work::sessions::wrote_into`): the second of three runs is such a round. Fails where the fork is begun at it.
    #[test]
    fn a_resend_begins_at_the_last_round_that_reached_the_session() {
        let unreached = |stored: &mut Stored| {
            stored.work.spent.remove(&(RunId(2), 1));
            assert!(!work::sessions::wrote_into(&stored.work, RunId(2), 1));
        };
        let fork = resent_of(3, unreached, None, (3, 1), 1).expect("prepared");
        assert_eq!((fork.run, fork.round), (RunId(1), 1));
    }

    // The same where the session's only earlier round put nothing into it: the resent round began the session. Fails
    // where a fork is prepared at a try that left nothing to begin at.
    #[test]
    fn a_resend_of_the_first_round_to_reach_its_session_is_refused_as_the_first() {
        let unreached = |stored: &mut Stored| {
            stored.work.spent.remove(&(RunId(1), 1));
            assert!(!work::sessions::wrote_into(&stored.work, RunId(1), 1));
        };
        assert_eq!(
            resent(unreached, None, (2, 1), 1).err(),
            Some(ForkPreparation::Resend(ResendProblem::NoEarlierRound))
        );
    }

    // The heading of a choice says its value, and whether the block is a choice is as the round's version declares it:
    // the flow installed here holds no `plan_agent`. Fails where the value is left out of the heading.
    #[test]
    fn a_resend_writes_a_choice_with_its_value() {
        let choice = |stored: &mut Stored| {
            stored.work.flows[0].version = Some("choice".to_string());
            stored.work.records.push_written(decide::Written {
                at: Seq(36),
                block: "plan_agent".into(),
                by: decide::Outsider::Person,
                matters: true,
                value: Some("yes".to_string()),
                empty: false,
                said_to: None,
                exchange: None,
            });
            (stored.work.contents).insert(("plan_agent".into(), Seq(36)), "Agreed.".into());
        };
        let fork = resent(choice, None, (2, 1), 2).expect("prepared");
        let resend = fork.resend.expect("a message to send");
        let text = &resend.replacements[0].text;
        assert!(
            text.starts_with("## `plan_agent`, edition 2, with the value `yes`"),
            "{text}"
        );
    }

    // A version whose content cannot be read is not told as a version there is none of. Fails where the failed read is
    // refused as `no_version`.
    #[test]
    fn a_resend_of_a_version_that_cannot_be_read_says_so() {
        struct Lost;
        impl work::TextSource for Lost {
            fn read(&self, _: &work::TextKey) -> Result<Arc<str>, String> {
                Err("gone".to_string())
            }
        }
        let mut stored = fork_history_records(1, false, 1);
        stored.work.records.push_written(decide::Written {
            at: Seq(30),
            block: "plan_agent".into(),
            by: decide::Outsider::Person,
            matters: true,
            value: None,
            empty: false,
            said_to: None,
            exchange: None,
        });
        let block = decide::BlockId::from("plan_agent");
        let key = work::TextKey::Version {
            work: 1,
            block: block.clone(),
            at: Seq(30),
        };
        let lost = work::Text::stored(key, 4, Arc::new(Lost));
        stored.work.contents.insert((block.clone(), Seq(30)), lost);
        let refused = |number| resend_version(&stored.installed, &stored.work, &block, number).err();
        assert_eq!(
            refused(1),
            Some(ResendProblem::VersionUnread {
                block: "plan_agent".to_string(),
                version: 1
            })
        );
        assert_eq!(
            refused(2),
            Some(ResendProblem::Version {
                block: "plan_agent".to_string(),
                version: 2
            })
        );
    }

    // A store that cannot be read is not told as words that were not kept. Fails where the failed read of the round's
    // flow version is refused as `words_not_kept`.
    #[test]
    fn a_resend_whose_flow_version_cannot_be_read_says_so() {
        let dir = tempfile::tempdir().expect("a directory");
        let file = dir.path().join("store.db");
        let refused = resent_on(Some(&file), 2, |_| {}, None, (2, 1), 1).err();
        assert_eq!(refused, Some(ForkPreparation::Resend(ResendProblem::FlowUnread)));
    }

    // A message leaves the file difference out of an answered question of the engine's, so no version of one is sent
    // whole in its place (item #1833); unanswered, the same version is. Fails where a resend would send the difference
    // that the round was not given.
    #[test]
    fn a_resend_of_an_answered_question_without_its_difference_is_refused() {
        let why = |problem| Some(ForkPreparation::Resend(problem));
        let engine_asked = |answered: bool| {
            move |stored: &mut Stored| {
                let records = &mut stored.work.records;
                records.push_questions(decide::Questioned {
                    name: "files".to_string(),
                    cell: "plan".into(),
                    run: RunId(1),
                    engine: true,
                    waits: false,
                    withdrawn: false,
                    at: Seq(29),
                });
                if answered {
                    records.push_answers(decide::Answered {
                        question: "files".to_string(),
                        version: Seq(29),
                        option: 1,
                        why: None,
                        at: Seq(37),
                    });
                }
                (stored.work.contents).insert(("plan_agent".into(), Seq(30)), "Asked.\n```diff\n+a\n```".into());
            }
        };
        assert_eq!(resent(engine_asked(false), None, (2, 1), 1).err(), None);
        assert_eq!(
            resent(engine_asked(true), None, (2, 1), 1).err(),
            why(ResendProblem::NotAsKept {
                block: "plan_agent".to_string()
            })
        );
    }

    // What cannot be sent is refused before any program starts, saying which. Fails where a fork is prepared for the
    // first round of a session, a work of another project than the asker's, a flagged message, words that were not
    // kept or a version there is none of.
    #[test]
    fn a_resend_that_cannot_be_made_says_why() {
        let why = |problem| Some(ForkPreparation::Resend(problem));
        assert_eq!(
            resent(|_| {}, None, (1, 1), 1).err(),
            why(ResendProblem::NoEarlierRound)
        );
        assert_eq!(
            resent(|_| {}, None, (9, 1), 1).err(),
            Some(ForkPreparation::RoundUnavailable)
        );
        assert_eq!(
            resent(|_| {}, None, (2, 1), 2).err(),
            why(ResendProblem::Version {
                block: "plan_agent".to_string(),
                version: 2
            })
        );
        // A version too long for a message to give whole would reach the fork whole, which the round was never given.
        assert_eq!(
            resent(
                |stored| {
                    let long = "x".repeat(64_001);
                    (stored.work.contents).insert(("plan_agent".into(), Seq(30)), long.into());
                },
                None,
                (2, 1),
                1
            )
            .err(),
            why(ResendProblem::NotAsKept {
                block: "plan_agent".to_string()
            })
        );
        // The round's version declared the block as one a message forms.
        assert_eq!(
            resent(
                |stored| stored.work.flows[0].version = Some("formed".to_string()),
                None,
                (2, 1),
                1
            )
            .err(),
            why(ResendProblem::NotAsKept {
                block: "plan_agent".to_string()
            })
        );
        assert_eq!(
            resent(|stored| stored.item.project = None, None, (2, 1), 1).err(),
            why(ResendProblem::Project)
        );
        assert_eq!(resent(|_| {}, Some("q"), (2, 1), 1).err(), why(ResendProblem::Project));
        assert_eq!(
            resent(
                |stored| {
                    stored.work.back.insert(
                        (RunId(2), 1),
                        Arc::new(work::Back::Failed {
                            why: "Flagged by the service's safety check.".to_string(),
                            failure: decide::run::Failure::Flagged,
                            resets: None,
                            hindrance: None,
                            outside: Vec::new(),
                        }),
                    );
                },
                None,
                (2, 1),
                1
            )
            .err(),
            why(ResendProblem::Flagged)
        );
        assert_eq!(
            resent(
                |stored| stored.work.flows[0].version = Some("bare".to_string()),
                None,
                (2, 1),
                1
            )
            .err(),
            why(ResendProblem::WordsNotKept)
        );
    }

    #[test]
    fn a_fork_uses_the_session_of_the_flow_version_its_round_began_on() {
        for old_id in [Some("review-session"), None] {
            check_forks_across_a_flow_move(old_id);
        }
    }

    fn check_forks_across_a_flow_move(old_id: Option<&str>) {
        let mut stored = fork_history_records(1, false, 2);
        let later = stored.outline.clone();
        stored.outline.cells[0].line = Some("plan_reviewer".to_string());
        let work = &mut stored.work;
        let first_report = Seq(work.records.returned[0].at.0 + 1);
        work.flows.push(work::OnFlow {
            at: Seq(first_report.0 + 1),
            version: Some("later".to_string()),
        });
        let run = RunId(1);
        let second_report = Seq(work.ran[1].at.0 + 1);
        for (round, at, id) in [(1, first_report, old_id), (2, second_report, Some("engineer-session"))] {
            if let Some(id) = id {
                work.said_sessions.push(work::SaidSession {
                    at,
                    run,
                    round,
                    attempt: 1,
                    id: id.to_string(),
                });
            }
        }
        let (driver, number) = open_fork_history(stored, Some(later));
        let tally = driver.tally(number).expect("the work history");
        for (round, line, id) in [(1, "plan_reviewer", old_id), (2, "engineer", Some("engineer-session"))] {
            assert_eq!(tally.line_of_round(run, round), Some(line));
            let fork = fork_of(
                &driver,
                (number, run, Some(round)),
                ("Why?".to_string(), "found".to_string()),
                (ForkTeller::to_none(number, Default::default()), watch::channel(false).1),
            )
            .expect("the work exists")
            .expect("the request");
            let origin = fork.origin.expect("the round's session");
            assert_eq!(
                (origin.line.as_str(), origin.session_id.as_deref(), origin.first_later),
                (line, id, None),
                "the fork's session for round {round}"
            );
        }
    }

    #[test]
    fn a_fork_uses_historical_permissions_when_a_line_changes_or_is_removed() {
        for (kept_rule, same_line, messages_only) in [
            (Some(true), true, false),
            (Some(true), false, false),
            (None, true, false),
            (Some(false), true, true),
        ] {
            let mut stored = fork_history_records(1, false, 2);
            let line = if same_line { "engineer" } else { "plan_reviewer" };
            let mut later = stored.outline.clone();
            if !same_line {
                later.lines.retain(|l| l.name != line);
                let old_id = later.cells[0].id.clone();
                let new_id = CellId::from("V9");
                later.cells[0].id = new_id.clone();
                later.earlier_ids.push(flow::outline::Renumbering {
                    ids: [(old_id, new_id.clone())].into(),
                    taken_out: Vec::new(),
                });
                stored.installed.cells[0].id = new_id;
                stored.installed.earlier_ids.clone_from(&later.earlier_ids);
            }
            stored.outline.cells[0].line = Some(line.to_string());
            stored
                .outline
                .lines
                .iter_mut()
                .find(|l| l.name == line)
                .unwrap()
                .reads_only = kept_rule;
            if messages_only {
                let mut saved = serde_json::to_value(&stored.outline).unwrap();
                saved["cells"][0]["messages_only"] = serde_json::Value::Bool(true);
                stored.outline = serde_json::from_value(saved).unwrap();
            }
            let work = &mut stored.work;
            work.flows.push(work::OnFlow {
                at: Seq(work.records.returned[0].at.0 + 1),
                version: Some("later".to_string()),
            });
            let (driver, number) = open_fork_history(stored, Some(later));
            let request = fork_of(
                &driver,
                (number, RunId(1), Some(1)),
                ("Why?".to_string(), "found".to_string()),
                (ForkTeller::to_none(number, Default::default()), watch::channel(false).1),
            )
            .expect("the work exists");
            if let Some(reads_only) = kept_rule {
                let fork = request.expect("the request");
                assert_eq!(fork.reads_only, messages_only || reads_only);
            } else {
                let failed = request.expect_err("no historical permission");
                let tool = &repo_flows::beside().tools["fork"];
                assert_eq!(
                    fork_tool::failure(tool, "found", &failed),
                    "The fork's program did not start. The round's flow version did not say whether the line was read-only."
                );
                assert_eq!(
                    failed.diagnostic.attempt,
                    ForkAttempt::NotStarted(ForkPreparation::RoundPermissionsUnavailable)
                );
            }
        }
    }

    #[test]
    fn a_fork_request_reads_only_its_origin_and_does_not_copy_the_work() {
        let read = |length: u64, another_session: bool| {
            let (driver, number) = fork_history(length, another_session, 1);
            let request = |run| {
                let (before, copies) = (decide::entries_read(), decide::entries_copied());
                let fork: Fork = fork_of(
                    &driver,
                    (number, run, Some(1)),
                    ("Why?".to_string(), "found".to_string()),
                    (ForkTeller::to_none(number, Default::default()), watch::channel(false).1),
                )
                .expect("the work exists")
                .expect("the request");
                let reads = decide::entries_read() - before;
                assert_eq!(decide::entries_copied() - copies, 0);
                assert_eq!((fork.run, fork.round), (run, 1));
                (fork, reads)
            };
            let (first, first_reads) = request(RunId(1));
            let (_, last_reads) = request(RunId(length));
            (
                first,
                [first_reads, last_reads],
                driver.fork_prices(number, RunId(1), 1),
            )
        };
        let (fork, short, prices) = read(4, false);
        for (small, large) in short.into_iter().zip(read(64, false).1) {
            // Only the extra comparisons of a halving search may grow with the matching history.
            assert!(large <= small + 6, "the request grew from {small} reads to {large}");
        }
        assert_eq!(
            read(64, true).1[0],
            read(4, true).1[0],
            "unrelated attempts are not read"
        );

        assert!(fork.ended);
        // The driver opened with no keep-warm policy, but the fork of its ended work still has its price reports.
        let shape = driver::prices::Shape {
            written: 1.25,
            output: Some(5.0),
            read_most: 0.1,
        };
        let learned = prices.learned_for("claude", ["model"], &shape);
        let price = &learned[&("claude".to_string(), "model".to_string())];
        assert!((price.input - 3.0).abs() < 1e-12);
        assert!((price.read - 0.3).abs() < 1e-12);
    }

    #[test]
    fn fork_continuations_keep_the_original_end_after_an_index_is_rebuilt_with_more_rounds() {
        let (driver, work) = fork_history(43, false, 1);
        let round = (RunId(1), 1);
        let (_, later) = prepare_fork(
            &driver,
            (work, round.0, Some(round.1)),
            ("Why?".to_string(), "found".to_string()),
            (ForkTeller::to_none(work, Default::default()), watch::channel(false).1),
        )
        .expect("the work exists")
        .expect("the fork is prepared");
        let before = LaterRounds::entries_read();
        let first = ForkLaterPage::first(work, round, &later);
        assert_eq!(LaterRounds::entries_read() - before, 20);
        assert_eq!(first.page.remaining, 22);

        let grown_len = 64u64;
        let (grown, grown_work) = fork_history(grown_len, false, 1);
        assert_eq!(grown_work, work);
        let second_mark = first.next.expect("there is another page");
        let before = (LaterRounds::entries_read(), decide::entries_read());
        let second = fork_later_page(&grown, second_mark).expect("the range is still available");
        assert_eq!(LaterRounds::entries_read() - before.0, 20);
        // The lower search reads one index entry per comparison. The upper search reads an index entry and a try
        // per comparison, then checks equality once. Reading the rows must leave both searches logarithmic.
        let probes = u64::from(grown_len.ilog2() + 1);
        let read = decide::entries_read() - before.1;
        assert!(
            read <= 20 + probes + 2 * (probes + 1),
            "the 20 rows and index probes read {read} entries"
        );
        assert_eq!(second.page.remaining, 2);
        assert_eq!(fork_later_page(&grown, second_mark).as_ref(), Some(&second));
        let last_mark = second.next.expect("two more rounds remain");
        let last = fork_later_page(&grown, last_mark).expect("the last page");
        assert!(last.next.is_none());
        assert_eq!(last.page.remaining, 0);
        let actual: Vec<_> = [first.page, second.page, last.page]
            .into_iter()
            .flat_map(|page| page.rounds)
            .collect();
        let expected: Vec<_> = (2..=43).map(|run| (RunId(run), 1)).collect();
        assert_eq!(actual, expected);
        // Offset 60 is aligned and fits the rebuilt index, but it is past the original range.
        for offset in [0, 42, 60, usize::MAX] {
            assert!(
                fork_later_page(&grown, ForkLaterMark { offset, ..last_mark }).is_none(),
                "the request must refuse offset {offset}"
            );
        }
        assert!(
            fork_later_page(
                &grown,
                ForkLaterMark {
                    through: Seq(0),
                    ..last_mark
                }
            )
            .is_none()
        );
        let records = grown.work(work).expect("the work").work;
        assert!(records.fork_began.is_empty() && records.forked.is_empty());
    }

    #[test]
    fn a_fork_request_skips_task_rounds_of_its_run() {
        let read = |round| {
            let (driver, number) = fork_history(1, false, round);
            let before = decide::entries_read();
            let request = fork_of(
                &driver,
                (number, RunId(1), Some(round)),
                ("Why?".to_string(), "found".to_string()),
                (ForkTeller::to_none(number, Default::default()), watch::channel(false).1),
            )
            .expect("the work exists")
            .expect("the request");
            let read = decide::entries_read() - before;
            assert!(request.results.is_empty());
            read
        };
        let short = read(4);
        let long = read(64);
        // There can be extra probes in the search for the round's attempt, but no reads of the task records.
        assert!(long <= short + 6, "the request grew from {short} reads to {long}");
    }

    #[test]
    fn a_fork_restores_results_without_reading_failed_retries() {
        let read = |rounds| {
            let stored = Stored::new();
            let mut work = stored.work;
            let mut tally = driver::history::Tally::default();
            let model_of = |_: &str, model: &str| model.to_string();
            let run = RunId(1);
            let [first, repeated, retried, later] = [3, 1, 2, 4].map(HaltId);
            for call in [first, repeated, retried, later] {
                work.halts.insert(
                    call,
                    work::Halt::Asked(work::Ask::Tool {
                        name: "query".to_string(),
                        input: String::new(),
                    }),
                );
                work.results.insert(call, "the result".into());
            }
            work.moments.push(work::Moment {
                from: Seq(1),
                at: Time(1),
                launch: None,
                applied: None,
            });
            work.records.push_started(decide::Started {
                at: Seq(2),
                run,
                cell: stored.outline.cells[0].id.clone(),
                because: Vec::new(),
                basis: Default::default(),
            });
            for round in 1..=rounds + 1 {
                let failed = (2..rounds).contains(&round);
                let calls = if round == 1 {
                    vec![first, repeated]
                } else if round <= rounds {
                    vec![retried, repeated]
                } else {
                    vec![later]
                };
                let at = 2 * round as u64 + 1;
                work.records.push_rounds(decide::Round { run, at: Seq(at) });
                work.given.insert((run, round), work::Given::Results(calls));
                work.records.push_returned(decide::Returned {
                    run,
                    at: Seq(at + 1),
                    ended: if failed {
                        decide::Ending::Failed
                    } else {
                        decide::Ending::CameBack
                    },
                    calls_line: None,
                    failed: None,
                });
                let back = if failed {
                    work::Back::Failed {
                        why: "The program failed.".to_string(),
                        failure: decide::run::Failure::Passing,
                        resets: None,
                        hindrance: None,
                        outside: Vec::new(),
                    }
                } else {
                    work::Back::HandedIn(Vec::new())
                };
                work.back.insert((run, round), back.into());
                if round == 1 {
                    tally.catch_up_outline(&stored.outline, &work, &model_of);
                }
            }
            let tally_id = tally.id();
            tally.catch_up_outline(&stored.outline, &work, &model_of);
            assert_eq!(
                tally.id(),
                tally_id,
                "the tally kept the earlier result round as it caught up"
            );
            [rounds - 1, rounds].map(|target| {
                let before = decide::entries_read();
                let results = ForkResultFile::of_round(&tally, &work, run, target);
                let reads = decide::entries_read() - before;
                assert_eq!(
                    results.iter().map(|result| result.call).collect::<Vec<_>>(),
                    [first, repeated, retried]
                );
                reads
            })
        };
        let short = read(4);
        let long = read(64);
        assert_eq!(long, short, "the same results should read the same records");
    }

    fn round(run: u64) -> Todo {
        Todo {
            work: WorkNumber(1),
            effect: Effect::Round {
                run: RunId(run),
                cell: CellId::from("V1"),
                number: 1,
                given: work::Given::Task,
            },
        }
    }

    fn release() -> Todo {
        Todo {
            work: WorkNumber(1),
            effect: Effect::Release { end: End::Merged },
        }
    }

    // A ping holds back the rounds of its own line and the letting go of what the work holds, and nothing else: a round
    // of another line, of an act, and every other todo go on beside it.
    #[test]
    fn a_ping_holds_back_the_rounds_of_its_line_and_the_letting_go_and_no_other_todo() {
        let mut pinging = Pinging::default();
        pinging.begins("engineer");
        let (round, release) = (round(1), release());
        assert!(pinging.holds(Some("engineer"), &round.effect), "its own line's round");
        assert!(!pinging.holds(Some("review"), &round.effect), "another line's round");
        assert!(!pinging.holds(None, &round.effect), "a round of an act");
        assert!(pinging.holds(None, &release.effect), "the letting go");
        let call = Effect::Withdraw { halt: HaltId(1) };
        assert!(!pinging.holds(None, &call), "a call is no session's program");
    }

    // What waits for pings goes on as the pings that hold it end: a round of a line once its own line's last ping has
    // ended, the letting go once none of the work's is under way, each in the order it came.
    #[test]
    fn what_waits_for_pings_goes_on_as_the_pings_that_hold_it_end() {
        let mut pinging = Pinging::default();
        pinging.begins("engineer");
        pinging.begins("engineer");
        pinging.begins("review");
        pinging.held.push((Some("engineer".to_string()), round(1)));
        pinging.held.push((None, release()));
        pinging.held.push((Some("review".to_string()), round(2)));
        // One of the engineer's two pings ends: nothing waits for less than all of a line's.
        assert!(pinging.ended("engineer").is_empty());
        // The review's ends: its round goes on, and the engineer's and the letting go still wait.
        assert_eq!(pinging.ended("review"), [round(2)]);
        // The engineer's last ends: its round goes on, then the letting go, as none is under way.
        assert_eq!(pinging.ended("engineer"), [round(1), release()]);
        assert!(pinging.lines.is_empty() && pinging.held.is_empty());
    }

    /// The loop on a store in a directory of its own, with the test carriers and the trial flow, and its one work, of the
    /// project `trial`, its item opened: its first round is given and never answered, as nothing takes the carriers'
    /// replies.
    struct Going {
        _dir: tempfile::TempDir,
        path: std::path::PathBuf,
        service: Service,
        inbox: Inbox,
        work: WorkNumber,
    }

    impl Going {
        fn new() -> Going {
            let dir = tempfile::tempdir().expect("a directory");
            let path = dir.path().join("store.sqlite");
            let store = store::Store::open(&path).expect("the store opens");
            let source = flow::read(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/trial/flow")).expect("the flow");
            let has = Has {
                sources: [
                    driver::DEPENDENCIES.to_string(),
                    driver::RUNNING.to_string(),
                    flow::ANSWER.to_string(),
                ]
                .into(),
                acts: ["merge".to_string()].into(),
                ..Has::default()
            };
            let trial = flow::compile(&source, &has).expect("the trial flow compiles");
            let carriers = Scripted::new(Script::default()).carriers(&Projects::one("trial"));
            let clock = Arc::new(TokioClock::new(Time(1_800_000_000_000)));
            let deliver = repo_flows::home();
            let (mut service, inbox) = Service::open(
                Box::new(store),
                vec![trial, deliver],
                carriers,
                clock,
                Launch::new("test", &["claude"]),
            )
            .expect("it opens");
            let home = NewItem {
                title: "Home".to_string(),
                level: Some("1".to_string()),
                default_level: "1".to_string(),
                project: "trial".to_string(),
                flow: "home".to_string(),
                root: true,
                ..NewItem::default()
            };
            let (reply, mut answer) = oneshot::channel();
            service
                .take(Message::Add {
                    item: home,
                    by: Actor::Owner,
                    reply,
                })
                .expect("the loop takes it");
            let (home, _, _) = answer.try_recv().expect("answered").expect("the home is added");
            let item = NewItem {
                title: "Greet the user".to_string(),
                level: Some("1".to_string()),
                default_level: "1".to_string(),
                project: "trial".to_string(),
                depends_on: Vec::new(),
                tags: Vec::new(),
                continues: None,
                flow: "trial".to_string(),
                writes: vec![driver::FirstWrite {
                    block: "request".into(),
                    content: "Greet the user, please.".to_string(),
                    value: None,
                }],
                follow: false,
                under: vec![home],
                root: false,
            };
            let (reply, mut answer) = oneshot::channel();
            service
                .take(Message::Add {
                    item,
                    by: Actor::Owner,
                    reply,
                })
                .expect("the loop takes it");
            let (item, work, _) = answer.try_recv().expect("answered").expect("the item is added");
            let (reply, mut answer) = oneshot::channel();
            let open = Message::Scope {
                act: ScopeAct::Open(item),
                by: Actor::Owner,
                reply,
            };
            service.take(open).expect("the loop takes it");
            answer.try_recv().expect("answered").expect("the item is opened");
            Going {
                _dir: dir,
                path,
                service,
                inbox,
                work,
            }
        }

        /// The owner acts on the work, and the loop takes it.
        fn acts(&mut self, act: Act) {
            let (reply, mut answer) = oneshot::channel();
            let work = self.work;
            self.service
                .take(Message::Act {
                    work,
                    act,
                    by: Actor::Owner,
                    reply,
                })
                .expect("the loop takes it");
            answer.try_recv().expect("answered").expect("the act is done");
        }

        /// The work is cancelled and has let go of what it held, the driver holds its records no more, and what the store
        /// keeps of it cannot be read ([`Going::readable`]). Gives why, as the driver says it.
        async fn unreadable(&mut self) -> Failed {
            self.acts(Act::Cancel {
                why: Some("It is not needed.".to_string()),
            });
            loop {
                let message = tokio::time::timeout(std::time::Duration::from_secs(3_600), self.inbox.recv())
                    .await
                    .expect("something comes")
                    .expect("the channel stays open");
                let let_go = matches!(
                    &message,
                    Message::Happened {
                        event: Event::Released,
                        ..
                    }
                );
                self.service.take(message).expect("the loop takes it");
                if let_go {
                    break;
                }
            }
            self.service.driver.rest_with(0);
            assert_eq!(self.service.driver.settled_whole(), 0);
            self.sets_why("x'ff'");
            let failed = self.service.driver.work_or_why(self.work).map(drop);
            self.service.driver.take_unread();
            let failed = failed.expect_err("the work cannot be read");
            assert!(matches!(&failed, Failed::Unreadable { work, .. } if *work == self.work));
            failed
        }

        /// The store gives the records of the work again.
        fn readable(&self) {
            self.sets_why("'It is not needed.'");
        }

        /// Sets the reason of the cancel in the store to this SQL value: bytes that are no text cannot be read.
        fn sets_why(&self, value: &str) {
            let changed = rusqlite::Connection::open(&self.path)
                .expect("the database opens")
                .execute(
                    &format!("UPDATE cancelled SET why = {value} WHERE work = ?1"),
                    [self.work.0],
                )
                .expect("the reason is set");
            assert_eq!(changed, 1);
        }

        /// What the engine observed of the work.
        fn observed(&self) -> Vec<store::Observation> {
            store::Observations::open(&self.path)
                .expect("they open")
                .all()
                .expect("they read")
                .into_iter()
                .filter(|observation| observation.engine_work == Some(self.work))
                .collect()
        }

        /// The pause that holds the work, with who paused it and the reason, where it is paused.
        fn pause(&self) -> Option<(Pauser, String)> {
            let kept = self.service.driver().work(self.work).expect("the work");
            // default: a pause that says no why gives an empty reason to compare.
            decide::pause(&kept.work.records).map(|pause| (pause.by, pause.why.clone().unwrap_or_default()))
        }

        /// What the loop hands out for the work, given at the time the loop's clock gives.
        fn hands(&mut self, todo: Todo) -> Result<(), Fault> {
            let now = self.service.now().expect("the clock reads");
            self.service.hand(now, vec![todo])
        }

        /// A stopping of a run the work never started: what the work lacks.
        fn stray(&self) -> Todo {
            Todo {
                work: self.work,
                effect: Effect::Stop { run: RunId(9) },
            }
        }
    }

    #[tokio::test(start_paused = true)]
    async fn a_carriers_work_observation_is_kept_without_pausing_the_work() {
        let mut going = Going::new();
        let title = "Could not cancel all workflows";
        let text = "Merge check run 7, round 1.\nproof.yml (GitHub run 1000): no reply to the cancellation request.";
        for _ in 0..2 {
            let (kept, answer) = oneshot::channel();
            going
                .service
                .take(Message::WorkObservation {
                    kept: Some(kept),
                    work: going.work,
                    title: title.to_string(),
                    text: text.to_string(),
                })
                .expect("the loop keeps the observation");
            answer.await.unwrap();
            assert_eq!(going.observed().len(), 1);
        }
        let kept = going.observed();
        assert_eq!(kept[0].title.as_deref(), Some(title));
        assert_eq!(kept[0].text, text);
        assert_eq!(going.pause(), None);
    }

    // A todo that names what its work lacks pauses that work alone, as the engine, saying what and why; it is kept for
    // the work, and given again once the owner lets the work on, which pauses it again while it lacks the same.
    #[tokio::test(start_paused = true)]
    async fn a_todo_that_names_what_its_work_lacks_pauses_it_and_is_given_again_once_the_owner_lets_it_on() {
        let mut going = Going::new();
        assert_eq!(going.pause(), None);
        let todo = going.stray();
        going.hands(todo.clone()).expect("the loop goes on");
        let (by, why) = going.pause().expect("the work is paused");
        assert_eq!(by, Pauser::Engine);
        assert_eq!(
            why,
            "The engine handed out the stopping of run 9 for the work, which the work lacks. The cause: the work has no \
             run 9."
        );
        assert_eq!(going.service.held_back.get(&going.work), Some(&vec![todo.clone()]));
        // The owner lets it on: what it lacked is given again, and the work is paused again, as it lacks it still.
        going.acts(Act::Resume { why: None });
        assert_eq!(going.pause().map(|(by, _)| by), Some(Pauser::Engine));
        assert_eq!(going.service.held_back.get(&going.work), Some(&vec![todo]));
        assert!(going.service.driver().fault().is_none());
    }

    // What was kept of a paused work, to be given once it is let on, goes as the work is cancelled: nothing lets an
    // ended work on. No other test cancels a work that holds something back.
    #[tokio::test(start_paused = true)]
    async fn a_work_cancelled_while_paused_keeps_nothing_to_be_given() {
        let mut going = Going::new();
        let todo = going.stray();
        going.hands(todo).expect("the loop goes on");
        assert!(!going.service.held_back.is_empty());
        going.acts(Act::Cancel { why: None });
        assert!(going.service.held_back.is_empty(), "{:?}", going.service.held_back);
    }

    // A round that ended as the store did not take it is held for the work; a cancel lets nothing on, so the loop gives
    // it once more, and the cancelled work ends.
    #[tokio::test(start_paused = true)]
    async fn a_work_cancelled_while_holding_an_unsaved_round_end_takes_it_and_ends() {
        let mut going = Going::new();
        let run = going
            .service
            .driver()
            .work(going.work)
            .expect("the work")
            .work
            .records
            .started[0]
            .run;
        let event = Event::Failed {
            run,
            why: "it failed".to_string(),
            failure: decide::run::Failure::Passing,
            resets: None,
            hindrance: None,
            spent: work::Spent::NOTHING,
            stopped_after_ms: None,
        };
        // What the loop does where the store did not take what a carrier gave.
        let fault = store::Fault::Diverged {
            table: "moments",
            entry: store::Entry::At(decide::Seq(1)),
            how: store::Divergence::Changed,
        };
        let now = going.service.now().expect("the time");
        let todos = (going.service.unsaved(now, going.work, &fault, Some(event))).expect("the work is paused");
        going.service.hand(now, todos).expect("the loop goes on");
        assert!(!going.service.held_events.is_empty(), "the round end is held");
        going.acts(Act::Cancel { why: None });
        assert!(going.service.held_events.is_empty());
        let kept = going.service.driver().work(going.work).expect("the work");
        assert!(
            matches!(kept.decision(), decide::Decision::Ended(_)),
            "{:?}",
            kept.decision()
        );
    }

    // The driver gave something to be done for a work it does not hold: it and the loop do not agree on the works, and
    // there is no work to pause, so the loop stops.
    #[tokio::test(start_paused = true)]
    async fn a_todo_for_a_work_the_driver_has_none_of_stops_the_loop() {
        let mut going = Going::new();
        let none = Todo {
            work: WorkNumber(99),
            effect: Effect::Stop { run: RunId(1) },
        };
        assert_eq!(
            going.hands(none.clone()),
            Err(Fault::Stray {
                todo: none,
                missing: Missing::Work
            })
        );
        assert_eq!(going.pause(), None, "the work there is, is not paused for it");
    }

    // A work that had ended has no pause to say what it lacks: the engine adds an observation of its own project,
    // reported by the work's project, which says the work, what was handed out and why, and whoever listens is told that
    // the observations changed. The todo is not kept: nothing lets an ended work on.
    #[tokio::test(start_paused = true)]
    async fn a_todo_that_names_what_a_work_that_ended_lacks_adds_an_observation_of_the_engine() {
        let mut going = Going::new();
        going.acts(Act::Cancel { why: None });
        let mut changes = going.service.handle().changes();
        let todo = going.stray();
        going.hands(todo).expect("the loop goes on");
        assert_eq!(going.pause(), None, "it has ended, and a pause would say nothing");
        assert!(going.service.held_back.is_empty());
        let before = going.service.driver.growth();
        going.service.tell(before, false, false, false, false);
        let told = changes.try_recv().expect("whoever listens is told");
        assert!(told.observations, "{told:?}");
        assert!(!going.service.observed);
        let observations = store::Observations::open(&going.path)
            .expect("they open")
            .all()
            .expect("they read");
        assert_eq!(observations.len(), 1);
        let o = &observations[0];
        assert_eq!(o.engine_work, Some(going.work));
        assert_eq!(o.project.as_deref(), Some(Scripted::ENGINE_PROJECT));
        assert_eq!(o.reported_by.as_deref(), Some("trial"));
        assert!(o.text.contains(&format!("the work {}", going.work)), "{}", o.text);
        assert!(o.text.contains("the stopping of run 9"), "{}", o.text);
        assert!(o.text.contains("the work has no run 9"), "{}", o.text);
    }

    // What comes of an ended work whose records cannot be read, however it comes, is said by an observation with the
    // reason and stops nothing: whoever waits to know whether it was kept is told that it was not, an event of another
    // work is taken after it, and the ended work is as it was once the store gives it. Fails where the loop stops, where
    // an event is dropped with nothing said, or where the observation needs the work's records.
    #[tokio::test(start_paused = true)]
    async fn what_comes_of_an_ended_work_that_cannot_be_read_is_said_and_stops_no_other_work() {
        let mut going = Going::new();
        let other = WorkNumber(1);
        assert_ne!(going.work, other);
        let lost = going.work;
        let before = going.service.driver().work(lost).expect("the work").work.timed.len();
        let why = words::failed_words(&going.unreadable().await);
        let timed = |work| Message::Happened {
            work,
            event: stepped(work::Source::Fast, 1, 0, None, 1_000),
        };
        let taken = going.service.take(timed(lost));
        assert_eq!(taken, Ok(()), "one unreadable work stopped the loop");
        let reading: work::fork_tree::Reading = serde_json::from_value(serde_json::json!({
            "caller": 1, "call": 2, "target": lost.0, "project": "trial", "run": 1, "round": 1, "attempt": 1,
            "message": "m-1", "program": "claude", "model": "sonnet", "commit": "commit", "tree": "tree",
            "fork": 1, "into": "found", "form_digest": "form", "starts": []
        }))
        .expect("the reading reads");
        let waited_for = [
            Event::MergeSent {
                pull: 7,
                checked: "0123abc".to_string(),
            },
            Event::ForkRead {
                payer: None,
                run: RunId(1),
                round: 1,
                took: work::Took::NOTHING,
                reading: Box::new(reading),
                on: None,
            },
        ];
        for event in waited_for {
            let (kept, mut answer) = oneshot::channel();
            let message = Message::HappenedAndKept {
                work: lost,
                event,
                kept,
            };
            assert_eq!(going.service.take(message), Ok(()));
            assert_eq!(answer.try_recv(), Ok(false), "it was said to be kept");
        }
        let todo = going.stray();
        assert_eq!(going.hands(todo), Ok(()));
        let observed = going.observed();
        assert_eq!(observed.len(), 4, "{observed:?}");
        for said in &observed {
            assert!(
                said.text.contains(&lost.to_string()) && said.text.contains(&why),
                "{}",
                said.text
            );
            assert_eq!(said.reported_by.as_deref(), Some("trial"));
        }
        assert!(going.service.held_events.is_empty() && going.service.held_back.is_empty());
        going.service.take(timed(other)).expect("the loop takes it");
        let timed_of = |going: &Going, work| going.service.driver().work(work).expect("the work").work.timed.len();
        assert_eq!(timed_of(&going, other), 1, "the event of the other work is not kept");
        going.readable();
        assert_eq!(timed_of(&going, lost), before);
        assert_eq!(going.service.driver().fault(), None);
    }

    // Each act that names an ended work whose records cannot be read is refused with that and the reason. Fails where an
    // act says that there is no such work.
    #[tokio::test(start_paused = true)]
    async fn an_act_on_an_ended_work_that_cannot_be_read_is_refused_as_that_and_not_as_no_work() {
        let mut going = Going::new();
        let failed = going.unreadable().await;
        let text = || "It is done.".to_string();
        let acts = [
            Act::Cancel { why: None },
            Act::EndRound { why: text() },
            Act::CancelMeasure {
                call: HaltId(1),
                name: "rebuild".to_string(),
                place: None,
                why: text(),
            },
            Act::Say {
                to: engine::spoken::To::Line("engineer".to_string()),
                words: text(),
            },
            Act::Remark {
                question: "a-question".to_string(),
                version: 1,
                text: text(),
            },
            Act::Talk {
                to: work::talk::Who::Architect,
                after: 0,
                text: text(),
            },
            Act::GoOn { halt: HaltId(1) },
            Act::Unfollow { why: Some(text()) },
        ];
        for act in acts {
            let said = format!("{act:?}");
            let (reply, mut answer) = oneshot::channel();
            let message = Message::Act {
                work: going.work,
                act,
                by: Actor::Owner,
                reply,
            };
            assert_eq!(going.service.take(message), Ok(()), "{said}");
            let refused = answer.try_recv().expect("answered").map(drop);
            assert_eq!(refused, Err(Refusal::Failed(failed.clone())), "{said}");
        }
    }

    // An agent that reads the texts or the conversation of an ended item whose records cannot be read, and the
    // architect given a message of its talk or the owner's choice there, are told that, with the reason. Fails where one
    // is told that the item, the role, the message or the choice is unavailable, or is sent to check the recipients.
    #[tokio::test(start_paused = true)]
    async fn an_agent_is_told_that_the_records_of_an_ended_item_cannot_be_read() {
        let mut going = Going::new();
        let (item, given) = {
            let kept = going.service.driver().work(going.work).expect("the work");
            let run = kept.work.records.rounds.first().expect("a round began").run;
            (kept.item.clone(), kept.work.given[&(run, 1)].clone())
        };
        let why = Refusal::Failed(going.unreadable().await).to_string();
        let driver = &going.service.driver;
        let tools = &repo_flows::beside().tools;
        let asked = serde_json::json!({ "item": item.number.0 }).to_string();
        let texts = item_text::answer(driver, &tools[item_text::NAME], &asked);
        let architect = Actor::Architect {
            project: "trial".to_string(),
            work: 1,
            run: RunId(1),
            call: HaltId(1),
        };
        let asked = serde_json::json!({ "item": item.number.0, "before": 0 }).to_string();
        let tool = &tools[driver::entries::CONVERSATION];
        let read = conversation::read(tool, driver, WorkNumber(1), Some(architect), &asked);
        let conversation = read.expect_err("it cannot be read");

        let flow = keeper();
        let block = BlockId::from(driver::entries::TALKS);
        let mut kept = Work::default();
        let message = "The owner wrote message 1";
        let choice = "The owner chose option 1 of version 1 of question 1";
        for (at, entry) in [(Seq(1), message), (Seq(2), choice)] {
            let entry = format!("{entry} in the talk of {}.", item.number);
            kept.contents.insert((block.clone(), at), entry.as_str().into());
        }
        let round = Round {
            work: WorkNumber(1),
            cell: flow.cells[0].clone(),
            flow: Arc::new(flow),
            run: RunId(1),
            number: 1,
            given,
            item: item.clone(),
            kept: Arc::new(kept),
            lines: Default::default(),
            known_tests: Default::default(),
            ahead: Default::default(),
            account: None,
            named_items: BTreeMap::new(),
            project_notice: None,
        };
        let message = going
            .service
            .talk_message(&round, &(block.clone(), Seq(1)), item.number);
        let choice = going.service.talk_answer(&round, &(block, Seq(2)), item.number);
        // All four together, so that one run shows each place that says something else.
        assert_eq!(
            [Some(texts), Some(conversation), message, choice],
            [(); 4].map(|()| Some(why.clone()))
        );
    }

    /// A flow whose one cell is given the messages of the items' talks, as the repository's file defines them.
    fn keeper() -> Compiled {
        let flow = "name = \"keeper\"\nroot = true\norder = [\"keep\"]\ndata = [\"talks\"]\n\
                    [limits]\nruns = 3\nreturns = 2\ncalls = 3\nleaves = 3\n";
        let keep = "title = \"Keep\"\nkind = \"agent\"\nline = \"main\"\ntask = \"Keep the items.\"\n\
                    watches = [\"talks\"]\noutputs = [\"kept\"]\n[kinds]\ntalks = { latest_entries = 20 }\n";
        let source = flow::Source {
            flow: flow.to_string(),
            cells: test_support::texts(&[("keep", keep)]),
            files: test_support::texts(&[
                ("lines/main.toml", ""),
                ("blocks/kept.toml", "shown = true\n"),
                ("../data/talks.toml", include_str!("../../../flow/data/talks.toml")),
            ]),
        };
        let has = Has {
            sources: [driver::entries::TALKS.to_string()].into(),
            texts: driver::texts(),
            ..Has::default()
        };
        flow::compile(&source, &has).expect("the flow compiles")
    }

    /// The run of this number of the fast workflow, read as `source`, which stood on the commit `c<n>` of main, made at
    /// `n` and merged by the work `merged`, whose compiling of a crate took `millis` on the machine `m`.
    fn stepped(source: work::Source, run: u64, n: u64, merged: Option<u64>, millis: u64) -> Event {
        Event::Timed {
            reading: work::Reading {
                asking: format!("call/{run}"),
                source,
                commit: "c0ffee".to_string(),
                workflow: "fast.yml".to_string(),
                again: 0,
                slice: 0,
                measure: String::new(),
                base: Some(work::timed::Base {
                    commit: format!("c{n:03}"),
                    time: n,
                    work: merged,
                }),
                steps: vec![work::timed::Step {
                    command: "rust".to_string(),
                    step: "compiling".to_string(),
                    unit: "carry".to_string(),
                    machine: Some("m".to_string()),
                    millis,
                    job: Some("job".to_string()),
                    job_passed: Some(true),
                    status: None,
                }],
                jobs: Vec::new(),
                tests: Vec::new(),
                run: None,
                picked: None,
                measured_slice: None,
            },
        }
    }

    // A run of the fast workflow that shows a step slower from a commit of main is said as the loop takes it: the
    // engine adds an observation of its own project, of the work whose merge made the commit, and whoever listens is
    // told that the observations changed. The runs before it say nothing, and a run after it, though the step stays
    // slow, adds none.
    #[tokio::test(start_paused = true)]
    async fn a_fast_run_that_shows_a_step_slower_adds_an_observation_of_the_engine_and_tells_those_who_listen() {
        slower_step_is_said(work::Source::Fast);
    }

    // A run of the checks a project runs first is a run of the fast workflow: where it is the one that shows a step
    // slower, after a history of fast requests, the loop says it as it takes it, as for a fast request. Fails where
    // the loop looks at the steps of fast requests alone.
    #[tokio::test(start_paused = true)]
    async fn a_run_of_the_first_checks_that_shows_a_step_slower_is_said_as_the_loop_takes_it() {
        slower_step_is_said(work::Source::First);
    }

    /// Gives the loop runs of the fast workflow on 24 commits of main whose step took as long, then runs read as
    /// `source` on the commits from the one that made the step slower, and checks what is said and when.
    fn slower_step_is_said(source: work::Source) {
        let mut going = Going::new();
        let work = going.work;
        let mut changes = going.service.handle().changes();
        let mut told = false;
        let mut give = |going: &mut Going, n: u64, merged: Option<u64>, millis: u64| -> bool {
            let source = if n < 24 { work::Source::Fast } else { source };
            for run in 0..2 {
                let message = Message::Happened {
                    work,
                    event: stepped(source, n * 2 + run, n, merged, millis),
                };
                going.service.take(message).expect("the loop takes it");
            }
            let mut told = false;
            while let Ok(changed) = changes.try_recv() {
                told |= changed.observations;
            }
            told
        };
        let observations = |going: &Going| {
            store::Observations::open(&going.path)
                .expect("open")
                .all()
                .expect("read")
        };
        for n in 0..24 {
            told |= give(&mut going, n, None, 1_000);
        }
        assert!(!told, "nothing was slower");
        assert!(observations(&going).is_empty());
        // The commit that made the step slower names the work; one group past the line is not yet a run of them.
        assert!(!give(&mut going, 24, Some(work.0), 4_000));
        assert!(observations(&going).is_empty());
        assert!(give(&mut going, 25, None, 4_000), "whoever listens is told");
        let said = observations(&going);
        assert_eq!(said.len(), 1);
        assert_eq!(said[0].engine_work, Some(work));
        // It is of the project of the work whose runs were slower.
        assert_eq!(said[0].project.as_deref(), Some("trial"));
        assert!(
            said[0].text.contains("c024") && said[0].text.contains("compiling"),
            "{}",
            said[0].text
        );
        // The step stays slow: it is not said again.
        assert!(!give(&mut going, 26, None, 4_000));
        assert_eq!(observations(&going).len(), 1);
    }

    // How long a host that could not answer for now is told to be asked again comes from one place: in so many seconds as
    // it said, at the time it said less the time now (a second at least, where the time has come), a minute where it
    // said nothing, and no wait where none mends the failure. Fails where any of them is worked out another way.
    #[test]
    fn a_host_that_could_not_answer_for_now_is_asked_again_when_it_said_or_after_a_minute() {
        use decide::{Hindrance, Obstacle, Retry};
        let hindered = |retry| {
            Some(Hindrance {
                obstacle: Obstacle::Limit,
                retry,
            })
        };
        let now = Time(1_800_000_000_000);
        // Each case is worked out and all are compared at once, so that a wrong one shows beside the others.
        let asked = [
            ask_again_in(hindered(Some(Retry::In(120))), now),
            ask_again_in(hindered(Some(Retry::In(0))), now),
            ask_again_in(hindered(Some(Retry::At(1_800_000_090))), now),
            ask_again_in(hindered(Some(Retry::At(1_799_999_000))), now),
            ask_again_in(hindered(None), now),
            ask_again_in(None, now),
        ];
        assert_eq!(asked, [Some(120), Some(1), Some(90), Some(1), Some(60), None]);
    }
}
