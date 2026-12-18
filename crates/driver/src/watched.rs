//! What the architect of a project watches, and the entries of [`HAPPENED`] the driver adds for it.
//!
//! The architect of a project is the work of the project's root item, whose flow keeps the record of what happened
//! ([`HAPPENED`]): the works that keep it watch the project. What they watch is a small set worked out of the records
//! of the project's other works and of what the engine read of the project's main ([`Watched`]): whether main is red on
//! a test, a check or a full workflow of its checks; each nightly workflow of the project that failed on main, and each
//! that has not run as it usually does or whose runs GitHub refused to give; the items whose work ended, and how; the
//! pauses of a person each of whose items has ended; the works the engine paused, saying why; the works that wait at a
//! limit the owner lets them go on past; the works that are stuck; the questions to the owner that stand unanswered, at
//! their versions, the question in which a cell asks how its work is to be split told apart by the cell's file; how
//! many observations each work's runs kept from their returns; each observation of the project the engine added since
//! the driver opened; each round that ended past a line the engine draws from the rounds before it ([`crate::judged`]);
//! the items of other projects that an item of the project depends on and that were cancelled; and which items its
//! architect could let on, with how many of them the project's free slots could hold.
//!
//! The driver keeps the set of each project in memory. Each call of the driver that keeps something works the sets out
//! again as it ends ([`Driver::filled`]), finds what changed ([`happened`]), and keeps the new sets. It writes most
//! entries of [`HAPPENED`] with the change. A slot follow-up can wait for acknowledgment. The call
//! opens a scope of the store as it begins, where a project is watched, and commits it as it ends
//! ([`Driver::open_watch`], [`Driver::close_watch`]), keeping its entries and the facts that caused them together.
//! Nightly readings and engine observations added outside those calls are told by the next call that keeps something.
//!
//! A notice of a free slot is written where the project has room again after it was full, or where a candidate its
//! last notice lacked appears while room remains: an item, or the same item under a new pause. More usable slots, a
//! lost candidate, and a candidate its last notice held that is lost and back earn none. A pending slot notice covers
//! a reopening after the project fills with no such candidate and no more usable slots. If a round has received the
//! notice, the driver keeps the reopening with that version across restarts and writes a follow-up with acknowledgment
//! if the opportunity still stands. The batch wait counts from the first new entry's write.
//!
//! What costs more than the rest to work out is worked out again only where what it is read from changed: what is kept
//! of a work, only where the work's revision changed ([`Driver::revision`]); whether main is red, only where a work of
//! the project, one kept apart as an end told among them, kept a reading or a merge, its block of main changed, or it
//! ended, came or went ([`MainKey`]); the rounds past their lines, only of a work a round of which ended since; the
//! nightly workflows, only where the engine read or was told something new of them.
//!
//! What is told of an end is only that it came. Once a work's end is in a set the driver keeps, which tells it or, as
//! the driver opens, stands for what stood before, the work leaves what each call works the sets out of, and is kept
//! apart with what the architect was told of it ([`ToldEnd`]): the sets then hold only ends not yet told, so that a
//! project whose works never end for good is not read whole at every call (principle
//! what-grows-is-read-in-bounded-parts). Whether an item ended, which a pause over, an item that could start and an
//! item of another project cancelled are read by, is read of both. A work kept apart comes back at the next call where
//! what the sets read of it changed: its end, as one reopened; or, its end the same, its key of main, as a reading of
//! the checks taken after a cancel, or how many of its rounds ended, as a round under way at a cancel that ended
//! after it, whose crossing of its lines is told as any round's is. What was told of it before, its end among it, is
//! put into the set it is compared with, so that none of it is told again, and a work that ended as it did is kept
//! apart again as the call ends. One whose records changed in nothing the sets read, as by words in its talk or by
//! letting go of what it held, stays apart, and costs no working out.
//!
//! As the driver opens, the sets are worked out of the works as the store kept them, before the opening's own steps,
//! and what the opening causes is then told, in one scope of the store with the opening ([`Driver::open`]): a work it
//! pauses for a look it refused, and how a work stands as the flow installed reads it, where the opening moved the work
//! onto that flow or found its records to be no work's. How such a work stood before is not known, as no version but
//! the one installed is compiled: it is taken as going on and not stuck, so that what the flow installed reads of it
//! is told. The nightly workflows a project declares are taken as the engine finds them when it is told of them, as it
//! starts: what they say stood before ([`Driver::nightly_declared`]).
//!
//! A call made by the architect of a project tells that architect all that changed in its project in the call but what
//! its own acts made, as the records say who made it ([`Driver::made_by`]): an item it ended, a pause it made that was
//! over as it was made, an item it made depend on an item of another project that was cancelled, and a slot free
//! where only items its acts reached could start. What followed from its acts is told: a pause it did not make that
//! is over, a work the engine paused as the slots were given away, a slot that came free.
//!
//! A round under way crosses the line the engine draws from its cell's past rounds by the clock, which no call of the
//! driver marks: it is told as the round ends. A work whose state the page cannot work out, which the page calls
//! Broken, is the page's alone: the driver has no such state to compare, and tells only that a work is stuck.

mod check;
pub(crate) use check::WaitNames;

pub use check::{CheckedOwnerWait, OwnerWaitStatus, UncheckedWait};

use std::collections::{BTreeMap, BTreeSet};
use std::ops::Bound::{Excluded, Included};

use decide::run::Unmet;
use decide::{BlockId, CellId, End, HaltId, Outsider, Pauser, RunId, Seq};
use engine::Event;
use flow::agents::fill;
use store::{ItemNumber, NewObservation, SlotCandidate, SlotNotice, SlotNoticeChange, Storage, WorkNumber};
use work::{Actor, Time};

use crate::entries::{HAPPENED, OWNER_WAITS};
use crate::nightly::Reason;
use crate::owner::{self, Ends};
use crate::{Driver, Failed, Fault, Held, MAIN, Source, Standing, Todo, attention, cell_now, judged};

/// The texts the engine fills for an entry of [`HAPPENED`], which its block gives in its `writes`: one for each kind of
/// thing that happened, and the words they are made of. In each, `{item}` is an item by its number and title.
/// - `main_red`: main of the project went red, `{failing}` the tests, checks and full workflows that fail on its head;
///   `main_green`: no test, check or full workflow of its checks fails on its head any more.
/// - `nightly_failed`: the nightly workflow `{workflow}` failed on main, in the run `{run}`; `nightly_not_run`: it has
///   not run as it usually does, saying `{why}`; `nightly_unreadable`: GitHub refused to give its runs, saying `{why}`.
/// - `ended`: the item's work ended as the cell `{cell}` that ends it finished.
/// - `merged_outside`: the item was ended as merged outside the engine by the pull request `{pull}`, by `{who}`.
/// - `cancelled`: the item was cancelled by `{who}`.
/// - `pause_over`: every item the pause of the item's work waited for, `{items}`, has merged or was cancelled.
/// - `held`: the engine paused the item's work, saying `{why}`.
/// - `at_limit`: the item's work waits at the limit of the cell `{cell}`, which the owner lets it go on past.
/// - `stuck`: no cell of the item's work will write what it waits for; `at_fault`: its records cannot be a work's.
/// - `asked`: the cell `{cell}` of the item's work asked the owner the question `{question}`, at version `{version}`;
///   `split`: the same, of the question in which the cell asks how its work is to be split.
/// - `observed`: the cell `{cell}` of the item's work reported an observation, whose first words are `{words}`.
/// - `engine_observed`: the engine added the observation `{observation}` of the project, saying `{said}`.
/// - `past_lines`: a round of the cell `{cell}` of the item's work went past the line drawn from past rounds, in
///   `{what}`: `past_cost`, `past_time` or `past_both`.
/// - `cancelled_elsewhere`: the item `{other}` of the project `{project}`, which the item depends on, was cancelled by
///   `{who}`.
/// - `slot_free`: the project has a free slot and `{count}` of its items could start, among them `{item}`.
/// - `owner`, `session` (`{name}`), `architect` (`{project}`), `engine`: who did it; `because`, `{why}`: the first
///   words of the reason they gave, after the sentence, where they gave one; `between`, between two items or names.
/// - `not_found`: what stands in place of a part of an entry the records do not give, the entry being written all the
///   same.
pub const HAPPENED_WORDS: [&str; 30] = [
    "main_red",
    "main_green",
    "nightly_failed",
    "nightly_not_run",
    "nightly_unreadable",
    "ended",
    "merged_outside",
    "cancelled",
    "pause_over",
    "held",
    "at_limit",
    "stuck",
    "at_fault",
    "asked",
    "split",
    "observed",
    "engine_observed",
    "past_lines",
    "past_cost",
    "past_time",
    "past_both",
    "cancelled_elsewhere",
    "slot_free",
    "owner",
    "session",
    "architect",
    "because",
    "between",
    "engine",
    "not_found",
];

/// How many characters of a reason an entry gives at most: its first words, so that an entry stays one short line.
const REASON_CHARS: usize = 160;

/// What the architect of a project watches of the project's works and its main, as they stand.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Watched {
    /// Whether main of the project is red on a test, a named check or a full workflow of its checks, as the readings on
    /// its head say ([`crate::red_main`]): a nightly workflow that failed is told of the workflow.
    pub main_red: bool,
    /// Each nightly workflow of the project's declaration whose latest run that judged anything failed on main, by its
    /// name, with when the streak of its failures began.
    pub nightly_failed: BTreeSet<(String, Time)>,
    /// Each nightly workflow of the project's declaration that has not run on main as it usually does, or whose runs
    /// GitHub refused to give for a cause no wait mends, by its name, with since when its latest reading says so.
    pub nightly_unknown: BTreeSet<(String, Time)>,
    /// How each item of the project whose work ended ended, of the works the set is worked out of: an end a set held is
    /// told, and its work is kept apart from then on, but in a call it comes back in ([`ToldEnd`]).
    pub ended: BTreeMap<ItemNumber, End>,
    /// Each item whose work a person paused waiting for items, each of which has merged or was cancelled, with the
    /// place of the pause in the work's records.
    pub pauses_over: BTreeSet<(ItemNumber, Seq)>,
    /// Each item whose work the engine paused, saying why, with the place of the pause in the work's records.
    pub held: BTreeSet<(ItemNumber, Seq)>,
    /// Each item whose work waits at a limit that the owner lets it go on past, by the cell it waits at and how many
    /// times the work's cells were let go on, so that a stop after a letting go is another stop.
    pub at_limit: BTreeSet<(ItemNumber, String, usize)>,
    owner_waits: BTreeMap<(ItemNumber, WaitKey), String>,
    /// Every wait that stood, of the works the set is worked out of, only added to: an occurrence of a wait is told
    /// once, and one that stands again once its work's cell has run is the same occurrence.
    stood: BTreeSet<(ItemNumber, WaitKey)>,
    /// Each item whose work is stuck, and whether it is so because its records cannot be a work's.
    pub stuck: BTreeMap<ItemNumber, bool>,
    /// Each question to the owner that stands unanswered.
    pub questions: BTreeSet<Question>,
    /// How many observations the runs of each item's work kept from their returns, where they kept any, of the works
    /// the set is worked out of: a work kept apart as an end told is none of them, but in a call it comes back in.
    pub observed: BTreeMap<ItemNumber, usize>,
    /// Each observation of the project the engine added since the driver opened, by its number.
    pub engine_observed: BTreeSet<u64>,
    /// Each round of an item's work that ended past a line drawn from the rounds before it, by the item, the run and
    /// the round's number in the run, with whether it went past the line of its cost and the line of its time, of the
    /// works the set is worked out of: a work kept apart as an end told is none of them, but in a call it comes back
    /// in.
    pub past_lines: BTreeMap<(ItemNumber, RunId, usize), (bool, bool)>,
    /// Each item of the project with an item of another project that it depends on and that was cancelled.
    pub cancelled_elsewhere: BTreeSet<(ItemNumber, ItemNumber)>,
    /// The works that could start and how many of them the free slots could hold.
    slots: SlotOpening,
}

/// A project's capacity for its current candidates, apart from its architect's own use of slots.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SlotOpening {
    candidates: Vec<SlotCandidate>,
    usable: usize,
}

impl SlotOpening {
    /// Whether a candidate is among these that `known` lacks: an item, or the same item under another pause or other
    /// conditions of release, which is compared whole.
    fn adds_to(&self, known: &[SlotCandidate]) -> bool {
        self.candidates.iter().any(|candidate| !known.contains(candidate))
    }
}

/// A question to the owner that stands unanswered: of the item's work, under its name, at its latest version, by the
/// place of the entry that asked it, and whether it is the question in which its cell asks how its work is to be split.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Question {
    pub item: ItemNumber,
    pub name: String,
    pub at: Seq,
    pub split: bool,
}

/// One occurrence of a wait, as the records identify it.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum WaitKey {
    Question(Seq),
    ItemQuestion(u64),
    RunLimit(HaltId),
    CellLimit(CellId, usize),
    Exchange(decide::ExchangeWait),
    Paused(Seq),
    /// A pause a person made for the owner to decide.
    Decides(Seq),
    Write(BlockId, Option<Seq>),
}

impl WaitKey {
    /// The first line of the kept entry identifies it independently of how the item and wait are described.
    pub(crate) fn reference(&self, item: ItemNumber) -> String {
        let at = match self {
            Self::Question(at) => format!("question/{}", at.0),
            Self::ItemQuestion(message) => format!("item-question/{message}"),
            Self::RunLimit(halt) => format!("run-limit/{}", halt.0),
            Self::Exchange(wait) => format!(
                "exchange/{}/{}/{}",
                wait.pair.sender, wait.pair.recipient, wait.version.0
            ),
            Self::CellLimit(cell, passed) => format!("cell-limit/{cell}/{passed}"),
            Self::Paused(at) => format!("pause/{}", at.0),
            Self::Decides(pause) => return owner::OwnerPauseRef { item, pause: *pause }.to_string(),
            Self::Write(block, at) => match at {
                Some(at) => format!("write/{block}/{}", at.0),
                None => format!("write/{block}"),
            },
        };
        format!("{item}/{at}")
    }
}

#[derive(Default)]
struct Notices {
    waits: Vec<(BlockId, String)>,
    happened: Vec<Happened>,
}

/// The write that a slot notice must be saved as before the driver keeps its identity.
struct SlotWrite {
    block: BlockId,
    content: String,
    opening: SlotOpening,
}

pub(crate) enum Handoff<'a> {
    None,
    Enabled,
    Installed {
        watchers: &'a BTreeSet<WorkNumber>,
        moved: &'a BTreeSet<ItemNumber>,
    },
}

impl Handoff<'_> {
    fn includes(&self, work: &WorkNumber) -> bool {
        match self {
            Self::None => false,
            Self::Enabled => true,
            Self::Installed { watchers, .. } => watchers.contains(work),
        }
    }
}

/// One thing that happened in a project, which its architect is told of as one entry of [`HAPPENED`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Happened {
    /// Main of the project went red on a test, a check or a full workflow of its checks.
    MainRed,
    /// No test, check or full workflow of the checks of the project fails on the head of its main any more.
    MainGreen,
    /// The nightly workflow failed on main.
    NightlyFailed { workflow: String },
    /// The nightly workflow has not run on main as it usually does, or GitHub refused to give its runs.
    NightlyUnknown { workflow: String },
    /// The item's work ended, so.
    Ended { item: ItemNumber, end: End },
    /// Every item the pause of the item's work waited for has merged or was cancelled.
    PauseOver { item: ItemNumber },
    /// The engine paused the item's work, saying why.
    Held { item: ItemNumber },
    /// The item's work waits at the limit of this cell, which the owner lets it go on past.
    AtLimit { item: ItemNumber, cell: String },
    /// The item's work is stuck; `fault`, because its records cannot be a work's.
    Stuck { item: ItemNumber, fault: bool },
    /// A question to the owner was asked, or asked anew.
    Asked(Question),
    /// The item's work's runs kept the observation that is `nth` among those they kept, counting from one.
    Observed { item: ItemNumber, nth: usize },
    /// The engine added the observation of this number to the project.
    EngineObserved { number: u64 },
    /// The round of the item's work, of the run and of this number in it, ended past the line drawn from the rounds
    /// before it of its cost, of its time, or of both.
    PastLines {
        item: ItemNumber,
        run: RunId,
        number: usize,
        cost: bool,
        time: bool,
    },
    /// The item `other`, of another project, which the item depends on, was cancelled.
    CancelledElsewhere { item: ItemNumber, other: ItemNumber },
    /// A new opportunity to let on an item while the project has a free slot.
    SlotFree(SlotOpening),
}

/// What happened in a project between two sets of what its architect watches, in the order an entry of each is written:
/// main and its nightly workflows, then what ended, then what waits, then what was asked and observed, then the rounds
/// past their lines, then a new opportunity to fill a slot. A thing is new where `now` holds it and `before` does not: main red,
/// or no longer red where `before` had it red, the one thing told as it goes; a nightly workflow failed or not run
/// since a time `before` did not hold; an item ended, or ended otherwise than before; a pause over, a pause of the
/// engine, a work waiting at a limit, a work stuck, a question at a version, an observation of the engine's, a round
/// past its lines and an item of another project cancelled that `before` did not hold; each observation past those
/// `before` counted; and a slot free where none was, or a candidate `before` did not hold while there is room. What
/// else `before` holds and `now` does not, such as a question answered, an item reopened or a slot taken, and more
/// usable slots or a candidate gone while there is room, is no entry.
pub fn happened(before: &Watched, now: &Watched) -> Vec<Happened> {
    let mut found = Vec::new();
    match (before.main_red, now.main_red) {
        (false, true) => found.push(Happened::MainRed),
        (true, false) => found.push(Happened::MainGreen),
        _ => {}
    }
    for (workflow, _) in now.nightly_failed.difference(&before.nightly_failed) {
        found.push(Happened::NightlyFailed {
            workflow: workflow.clone(),
        });
    }
    for (workflow, _) in now.nightly_unknown.difference(&before.nightly_unknown) {
        found.push(Happened::NightlyUnknown {
            workflow: workflow.clone(),
        });
    }
    for (item, end) in &now.ended {
        if before.ended.get(item) != Some(end) {
            found.push(Happened::Ended { item: *item, end: *end });
        }
    }
    for (item, other) in now.cancelled_elsewhere.difference(&before.cancelled_elsewhere) {
        found.push(Happened::CancelledElsewhere {
            item: *item,
            other: *other,
        });
    }
    for (item, _) in now.pauses_over.difference(&before.pauses_over) {
        found.push(Happened::PauseOver { item: *item });
    }
    for (item, _) in now.held.difference(&before.held) {
        found.push(Happened::Held { item: *item });
    }
    for (item, cell, _) in now.at_limit.difference(&before.at_limit) {
        found.push(Happened::AtLimit {
            item: *item,
            cell: cell.clone(),
        });
    }
    for (item, fault) in &now.stuck {
        if before.stuck.get(item) != Some(fault) {
            found.push(Happened::Stuck {
                item: *item,
                fault: *fault,
            });
        }
    }
    for question in now.questions.difference(&before.questions) {
        found.push(Happened::Asked(question.clone()));
    }
    for (item, count) in &now.observed {
        // default: an item `before` counted no observation of had kept none.
        let had = before.observed.get(item).copied().unwrap_or(0);
        found.extend((had + 1..=*count).map(|nth| Happened::Observed { item: *item, nth }));
    }
    for number in now.engine_observed.difference(&before.engine_observed) {
        found.push(Happened::EngineObserved { number: *number });
    }
    for (&(item, run, number), &(cost, time)) in &now.past_lines {
        if !before.past_lines.contains_key(&(item, run, number)) {
            found.push(Happened::PastLines {
                item,
                run,
                number,
                cost,
                time,
            });
        }
    }
    if now.slots.usable > 0 && (before.slots.usable == 0 || now.slots.adds_to(&before.slots.candidates)) {
        found.push(Happened::SlotFree(now.slots.clone()));
    }
    found
}

/// What whether main of a project is red is read from, of one of its works ([`crate::red_main`]): how many readings
/// and how many merges its records keep, the place of the latest version of its block of main, and whether it has
/// ended. Whether main is red is worked out again only where this changed for a work of the project, or a work came or
/// went.
pub(crate) type MainKey = (usize, usize, Option<Seq>, bool);

/// A round of a work that ended past a line drawn from the rounds before it: its run, its number in the run, and
/// whether it went past the line of its cost and the line of its time.
type Past = (RunId, usize, bool, bool);

/// What whether main of the project is red is read from, of the work as it is held now.
fn main_key(held: &Held) -> MainKey {
    let block = (held.on.outline()).and_then(|outline| {
        (outline.from.iter())
            .find(|(_, source)| source.as_str() == MAIN)
            .map(|(block, _)| block)
    });
    let latest = block.and_then(|block| {
        (held
            .work
            .contents
            .range((block.clone(), Seq(0))..=(block.clone(), Seq(u64::MAX))))
        .next_back()
        .map(|((_, at), _)| *at)
    });
    let ended = held.standing != Standing::Going;
    (held.work.timed.len(), held.work.merges.len(), latest, ended)
}

/// What the architect watches of one work, worked out of the work as the driver held it at a revision: kept from one
/// call to the next, and worked out again only of a work whose revision changed ([`Driver::revision`]).
#[derive(Clone, Debug)]
pub(crate) struct OfWork {
    revision: u64,
    item: ItemNumber,
    project: Option<String>,
    end: Option<End>,
    /// The pause that holds the work, where it is the work's own and not one of a batch: who paused it, its place in
    /// the records, and the items it waits for.
    pause: Option<(Pauser, Seq, Vec<ItemNumber>)>,
    /// The cell at whose limit the work waits, where the owner lets it go on past that, and how many times a cell of
    /// the work was let go on.
    limited: Option<(String, usize)>,
    owner_waits: BTreeMap<WaitKey, String>,
    /// The keys of every wait of the work that stood, only added to.
    stood: BTreeSet<WaitKey>,
    /// Whether the work is stuck, and whether it is so because its records cannot be a work's.
    stuck: Option<bool>,
    /// Each question of the work that stands unanswered: its name, the place of its latest version, and whether it is
    /// the question in which its cell asks how its work is to be split.
    questions: Vec<(String, Seq, bool)>,
    /// How many observations the work's runs kept from their returns.
    observed: usize,
    depends_on: Vec<ItemNumber>,
    /// Whether the work's pause qualifies for ordinary architect scheduling ([`crate::Kept::planning_pause`]).
    planning_pause: bool,
    /// What whether main of the project is red is read from, of the work.
    main: MainKey,
    /// How many rounds of the work ended, as its records say: where more did than before, those that ended since are
    /// judged against their lines.
    rounds_ended: usize,
    /// Each round of the work that ended past a line drawn from the rounds before it ([`Driver::past_lines`]).
    past: Vec<Past>,
}

impl OfWork {
    /// What the architect watches of the work as it is held now, the rounds past their lines left to be judged.
    fn of(held: &Held) -> OfWork {
        #[cfg(test)]
        WORKED_OUT.with(|worked_out| worked_out.set(worked_out.get() + 1));
        let records = &held.work.records;
        let end = match held.standing {
            Standing::Ended(end) => Some(end),
            Standing::Going | Standing::AtFault => None,
        };
        let pause = (decide::pause(records).filter(|pause| pause.batch.is_none())).map(|pause| {
            (
                pause.by,
                pause.at,
                pause.waits_for.iter().copied().map(ItemNumber).collect(),
            )
        });
        let stuck = match held.standing {
            Standing::AtFault => Some(true),
            Standing::Ended(_) => None,
            // Stalled as the planner's lines read it: a stalled work that its own pause holds is its pauser's to let
            // on, and one that waits on the owner is the owner's.
            Standing::Going if held.stalled => attention::still(&held.kept()).then_some(false),
            Standing::Going => None,
        };
        let questions = match end {
            Some(_) => Vec::new(),
            None => (decide::questions::unanswered(records, None).into_iter())
                .map(|(name, standing)| {
                    let cell = cell_now(&held.flow, &held.on, &standing.latest.cell);
                    let spec = cell.and_then(|cell| held.flow.cells.iter().find(|spec| spec.id == cell));
                    let split = spec.is_some_and(|spec| spec.split_question.as_deref() == Some(name));
                    (name.to_string(), standing.latest.at, split)
                })
                .collect(),
        };
        OfWork {
            revision: held.revision,
            item: held.item.number,
            project: held.item.project.clone(),
            end,
            pause,
            limited: (held.limited.as_ref()).map(|cell| (cell.to_string(), records.let_go.len())),
            stuck,
            owner_waits: BTreeMap::new(),
            stood: BTreeSet::new(),
            questions,
            observed: held.work.observed.positions().len(),
            depends_on: held.item.depends_on.clone(),
            planning_pause: held.kept().planning_pause().is_some(),
            main: main_key(held),
            rounds_ended: records.returned.len(),
            past: Vec::new(),
        }
    }

    /// Whether the work's records cannot be a work's, so that nothing is decided of it: it is none of the items the
    /// architect could start, as letting it on decides nothing.
    fn at_fault(&self) -> bool {
        self.stuck == Some(true)
    }

    /// Takes how the work stood before the driver opened as not known, the opening having moved it onto the flow
    /// installed or found its records to be no work's: as going on and not stuck. It is worked out again at the next
    /// call, its revision being nought, which no work is given, as revisions are counted from one.
    fn standing_not_known(&mut self) {
        self.end = None;
        self.stuck = None;
        self.revision = 0;
    }
}

/// A work whose end a set of what the architects watch held, which is told, kept apart from the works the sets are
/// worked out of: its revision, so that a change of it is seen; its item and its project, and how it ended, which the
/// pauses over, the items that could start and the items of other projects cancelled read; what else the sets read of
/// it, its key of main and how many of its rounds ended, whose change brings it back; and what its architect was told
/// of it besides its end, its count of observations and its rounds past their lines, which are put back into the set a
/// call compares with where the work comes back, so that none of it is told again.
#[derive(Clone, Debug)]
pub(crate) struct ToldEnd {
    revision: u64,
    item: ItemNumber,
    project: Option<String>,
    end: End,
    main: MainKey,
    rounds_ended: usize,
    observed: usize,
    past: Vec<Past>,
}

#[cfg(test)]
thread_local! {
    /// How many times what the architect watches of a work was worked out on this thread ([`OfWork::of`]): what a test
    /// of what a call costs reads.
    pub(crate) static WORKED_OUT: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    /// How many times what is kept of a work was read to work out the set of what its project's architect watches on
    /// this thread ([`Driver::watched_of`]): a work whose end was told is none of them.
    pub(crate) static SET_READ: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    /// How many times whether main of a project is red was worked out for what its architect watches on this thread
    /// ([`Driver::red_watched`]).
    pub(crate) static RED_WORKED_OUT: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// The projects watched now: each project with a work not ended whose flow keeps the record of what happened, with
/// those works, which are its architect.
type Watching = BTreeMap<String, BTreeSet<WorkNumber>>;

/// What the nightly workflows of a project say, as what its architect watches holds it: those that failed on main,
/// and those that have not run as they usually do or whose runs GitHub refused to give ([`Watched::nightly_failed`],
/// [`Watched::nightly_unknown`]).
type Nightlies = (BTreeSet<(String, Time)>, BTreeSet<(String, Time)>);

/// What the driver keeps beside the sets of what the architects watch, so as not to work it out again at each call,
/// and what no work's records hold.
#[derive(Clone, Debug, Default)]
pub(crate) struct Beside {
    /// Of each project watched, whether its main is red ([`Watched::main_red`]), with what that was worked out of: the
    /// key of each work of the project ([`MainKey`]).
    reds: BTreeMap<String, (BTreeMap<WorkNumber, MainKey>, bool)>,
    /// What the nightly workflows of each project say, with the count of changes of what the engine read or was told
    /// of them that it was worked out after ([`crate::nightly::Nightly::changes`]).
    nightly: Option<(u64, BTreeMap<String, Nightlies>)>,
    /// Each observation the engine added since the driver opened: the project it is of, its number, and its title or,
    /// where it has none, its first words.
    observed: Vec<(String, u64, String)>,
    /// Each work whose end a set held, which is told, by its number, kept apart from the works the sets are worked out
    /// of ([`ToldEnd`]).
    told_ended: BTreeMap<WorkNumber, ToldEnd>,
    /// Waits that still stand after the work ended and was put apart.
    ended_waits: BTreeMap<WorkNumber, BTreeMap<WaitKey, String>>,
    /// The latest unconsumed entry for each wait, by the receiving work.
    wait_queues: BTreeMap<WorkNumber, WaitQueue>,
    /// The last notice loaded for each recipient, with its follow-up fact if one is still pending.
    slot_notices: BTreeMap<WorkNumber, Option<SlotNotice>>,
}

#[derive(Clone, Debug, Default)]
struct WaitQueue {
    revision: Option<u64>,
    consumed: Seq,
    indexed: Seq,
    latest_by_reference: BTreeMap<String, Seq>,
}

impl WaitQueue {
    /// Index the new entries and discard those every watcher has consumed.
    fn update(&mut self, held: &Held, block: &BlockId) {
        if self.revision == Some(held.revision) {
            return;
        }
        let consumed = wait_queue_boundary(held, block, false);
        if consumed < self.consumed {
            *self = Self::default();
        }
        let forget_through = consumed.min(self.indexed);
        if forget_through > self.consumed {
            for ((_, version), text) in held.work.contents.range((
                Excluded((block.clone(), self.consumed)),
                Included((block.clone(), forget_through)),
            )) {
                if let Some(reference) = text.lines().next()
                    && self.latest_by_reference.get(reference) == Some(version)
                {
                    self.latest_by_reference.remove(reference);
                }
            }
        }
        self.revision = Some(held.revision);
        self.consumed = consumed;
        self.indexed = self.indexed.max(consumed);
        for ((_, version), text) in held.work.contents.range((
            Excluded((block.clone(), self.indexed)),
            Included((block.clone(), Seq(u64::MAX))),
        )) {
            if let Some(reference) = text.lines().next() {
                self.latest_by_reference.insert(reference.to_string(), *version);
            }
            self.indexed = *version;
        }
    }
}

/// An owner request in the bounded input of one architect run.
pub(crate) struct OwnerMessage {
    pub(crate) item: ItemNumber,
    pub(crate) number: u64,
    block: BlockId,
}

impl Driver {
    /// Read the prefix as of the issuing run. A later run may take more entries,
    /// even among calls of the same cell, and an explicit page read takes none.
    pub(crate) fn owner_messages_given(&self, work: WorkNumber, run: RunId) -> Vec<OwnerMessage> {
        let Some(held) = self.works.get(&work).filter(|held| held.on.stands_at_root()) else {
            return Vec::new();
        };
        let records = &held.work.records;
        let Some(start) = records.started_of(run) else {
            return Vec::new();
        };
        let Some(place) = held.flow.flow.place(&start.cell) else {
            return Vec::new();
        };
        let mut owner_messages = Vec::new();
        for input in &held.flow.cells[place].given {
            let block = &held.flow.blocks[&input.block];
            if block.writers.outside.as_deref() != Some(crate::entries::TALKS)
                || !matches!(input.kind, flow::InputKind::NewEntries(_))
            {
                continue;
            }
            let Some(&Some(through)) = start.basis.get(&input.block) else {
                continue;
            };
            let consumed = decide::view::consumed_version_before(records, &start.cell, &input.block, start.at);
            // default: without a previous receipt the slice starts before the first entry.
            let from = consumed.unwrap_or_default();
            for text in Self::entry_texts(held, &input.block, from, through) {
                if let Some(item) = block.item_named(text).and_then(ItemNumber::from_written)
                    && let Some(number) = crate::entries::talk_number(block, text)
                    && let Some(target) = self.held_of(item)
                    && target.item.project == held.item.project
                    && let Some(message) = work::talk::message(&target.work, number)
                    && message.who == work::talk::Who::Owner
                    && message.to == work::talk::Who::Architect
                {
                    owner_messages.push(OwnerMessage {
                        item,
                        number,
                        block: input.block.clone(),
                    });
                }
            }
        }
        owner_messages
    }

    /// Of a run of a cell that takes its line's owner messages, where the return names them as dealt with, or where the
    /// run began while the work is paused and the return asks for no call: the latest the run was given, where the line
    /// has not replied to it. A run that began during the pause is there to reply, and its return is taken only once it
    /// has, whatever it names (decision a-paused-work-holds-an-answer-and-answers-messages). None of a run of no such
    /// cell.
    fn unreplied_line_messages(
        &self,
        work: WorkNumber,
        run: RunId,
        names: &[BlockId],
        asks: bool,
    ) -> Option<Vec<Unmet>> {
        let held = self.works.get(&work).filter(|held| !held.on.stands_at_root())?;
        let records = &held.work.records;
        let started = records.started_of(run)?;
        let block = held.flow.flow.line_input(&started.cell, true)?;
        let spec = &held.flow.cells[held.flow.flow.place(&started.cell)?];
        let line = spec.line.as_ref()?;
        let named = names.iter().find(|name| {
            *name == block || (spec.watches.iter()).any(|w| w.name == name.as_str() && w.blocks.contains(block))
        });
        let paused = decide::began_while_paused(records.paused_since(), started.at);
        let name = named.or((paused && !asks).then_some(block));
        let (Some(name), Some(given)) = (name, records.told(started, block, None)) else {
            return Some(Vec::new());
        };
        if engine::spoken::replied_through(&held.work, block, line) >= Some(given) {
            return Some(Vec::new());
        }
        // default: a version the records hold names its message; one that cannot be read is still owed, by its place.
        let message = engine::spoken::named(&held.work, block, given).unwrap_or_else(|_| format!("@{}", given.0));
        Some(vec![Unmet::NotReplied {
            block: name.clone(),
            reference: format!("{}/{message}", held.item.number),
        }])
    }

    /// The owner's messages a return names as dealt with that are owed a reply: of the architect's, each it was given
    /// that its committed answers do not cover; of a line's, the latest it was given where the line's replies do not
    /// cover it ([`engine::spoken::replied_through`]).
    pub(crate) fn unanswered_owner_messages(
        &self,
        work: WorkNumber,
        run: RunId,
        dealt_with: Option<&[BlockId]>,
        asks: bool,
    ) -> Vec<Unmet> {
        // default: a return that says nothing of what it dealt with, as one that asks for calls, names no message.
        let names = dealt_with.unwrap_or_default();
        if let Some(unreplied) = self.unreplied_line_messages(work, run, names, asks) {
            return unreplied;
        }
        if names.is_empty() {
            return Vec::new();
        }
        let owner_messages = self.owner_messages_given(work, run);
        if owner_messages.is_empty() {
            return Vec::new();
        }
        let held = &self.works[&work];
        let cell = &held
            .work
            .records
            .started_of(run)
            .expect("owner messages belong to a started run")
            .cell;
        let spec = &held.flow.cells[held
            .flow
            .flow
            .place(cell)
            .expect("owner messages belong to a cell of this flow")];
        owner_messages
            .into_iter()
            .filter_map(|owner_message| {
                let name = names.iter().find(|name| {
                    spec.watches
                        .iter()
                        .any(|watch| watch.name == name.as_str() && watch.blocks.contains(&owner_message.block))
                })?;
                let target = self.held_of(owner_message.item)?;
                (target.words.architect_answered < owner_message.number).then(|| Unmet::OwnerMessage {
                    block: name.clone(),
                    reference: format!("{}/{}", owner_message.item, owner_message.number),
                })
            })
            .collect()
    }

    /// Opens the scope of the store that a call of the driver keeps what it does in, together with the entries of what
    /// happened that it causes, where a project is watched, and takes who makes the call: gives whether a scope was
    /// opened, which [`Driver::close_watch`] is then given. Fails where the driver is stopped, or stops as the store
    /// cannot open the scope, having kept nothing.
    pub(crate) fn open_watch(&mut self, by: Option<&Actor>) -> Result<bool, Fault> {
        if let Some(fault) = &self.fault {
            return Err(fault.clone());
        }
        self.acting = by.cloned();
        if self.watched.is_empty() {
            return Ok(false);
        }
        match self.store.open_scope() {
            Ok(()) => Ok(true),
            Err(fault) => {
                self.acting = None;
                let fault = Fault::Store(fault);
                self.stop(fault.clone(), false);
                Err(fault)
            }
        }
    }

    /// [`Driver::open_watch`], for a call that says whether it kept what it was asked.
    pub(crate) fn open_watch_by(&mut self, by: Option<&Actor>) -> Result<bool, Failed> {
        self.open_watch(by)
            .map_err(|fault| Failed::Stopped { fault, kept: false })
    }

    /// Ends a call of the driver whose scope [`Driver::open_watch`] opened, where `scoped` says it opened one: where
    /// the call went through, or was refused, what it kept is committed, the entries it caused with it; where the
    /// driver stopped, nothing of the call is kept, and the call says it kept nothing. Where the store cannot commit or
    /// roll back the scope, the driver stops on that fault, having kept nothing.
    pub(crate) fn close_watch<T>(&mut self, scoped: bool, done: Result<T, Failed>) -> Result<T, Failed> {
        let stopped = matches!(done, Err(Failed::Stopped { .. }));
        match (self.end_watch(scoped, !stopped), done) {
            (Err(fault), _) => Err(Failed::Stopped { fault, kept: false }),
            (Ok(()), Err(Failed::Stopped { fault, kept })) => Err(Failed::Stopped {
                fault,
                kept: kept && !scoped,
            }),
            (Ok(()), done) => done,
        }
    }

    /// [`Driver::close_watch`], for a call that gives the fault that stopped the driver: where it gives one, nothing of
    /// the call is kept.
    pub(crate) fn close_watch_of_fault<T>(&mut self, scoped: bool, done: Result<T, Fault>) -> Result<T, Fault> {
        match (self.end_watch(scoped, done.is_ok()), done) {
            (Err(fault), _) => Err(fault),
            (Ok(()), done) => done,
        }
    }

    /// Commits the scope a call opened, where `keep`, or rolls it back, where `scoped` says it opened one, and forgets
    /// who made the call. Where the store cannot, the driver stops on that fault.
    fn end_watch(&mut self, scoped: bool, keep: bool) -> Result<(), Fault> {
        self.acting = None;
        if !scoped {
            return Ok(());
        }
        let ended = match keep {
            true => self.store.commit_scope(),
            false => self.store.roll_back_scope(),
        };
        ended.map_err(|fault| {
            let fault = Fault::Store(fault);
            self.stop(fault.clone(), false);
            fault
        })
    }

    /// Updates what each project watches and writes the entries due ([`Driver::told_now`]). A repeated opening can
    /// be recorded for a follow-up written with acknowledgment. After writing entries, gives away the slots again
    /// and adds the work to do to `todos`. A project watched for the first time is told nothing. The architect's
    /// own acts are filtered out ([`Driver::made_by`]). A store failure is returned.
    pub(crate) fn notice(&mut self, now: Time, todos: &mut Vec<Todo>) -> Result<(), Fault> {
        self.notice_with(now, Handoff::None, todos)
    }

    pub(crate) fn notice_with(&mut self, now: Time, handoff: Handoff<'_>, todos: &mut Vec<Todo>) -> Result<(), Fault> {
        let mut told = self.told_now(now, &handoff)?;
        let mut batch = BTreeMap::new();
        for (&work, held) in &self.works {
            if held.standing != Standing::Going || held.item.project.is_none() {
                continue;
            }
            let starting = matches!(&handoff, Handoff::Installed { watchers, .. } if watchers.contains(&work));
            let mut writes = Vec::new();
            let mut slot = None;
            if starting {
                writes.extend(self.wanted(held).map(|event| (Source::Dependencies, event)));
            }
            if let Some((block, content)) = self.answering_change(held) {
                writes.push(outside_write(block, content));
            }
            if let Some(notices) = told.get_mut(&work).filter(|notices| !notices.waits.is_empty()) {
                writes.extend(
                    std::mem::take(&mut notices.waits)
                        .into_iter()
                        .map(|(block, content)| outside_write(block, content)),
                );
                for notice in notices.happened.drain(..) {
                    if let Some((event, slot_write)) = self.notice_write(work, notice) {
                        if slot_write.is_some() {
                            slot = slot_write;
                        }
                        writes.push(event);
                    }
                }
            }
            // On startup this work was left for its first walk with the handoff.
            if writes.is_empty() && starting {
                writes.push((Source::Look, Event::Look));
            }
            if !writes.is_empty() {
                batch.insert(work, (writes, slot));
            }
        }
        let mut wrote = !batch.is_empty();
        for (work, (writes, slot)) in batch {
            let mut writes = writes.into_iter();
            if let Some((from, event)) = writes.next() {
                let before = slot.as_ref().map(|_| self.works[&work].work.records.written.len());
                let following = writes.map(|(_, event)| event).collect();
                let holding = self.holding();
                self.step_with(now, work, (from, event, following, None), false, &holding, todos)?;
                if let Some((slot, before)) = slot.zip(before) {
                    self.keep_written_slot(work, before, slot)?;
                }
                self.index_wait_queue(work);
            }
        }
        for (work, notices) in told {
            for notice in notices.happened {
                if let Some((event, slot)) = self.notice_write(work, notice) {
                    let before = slot.as_ref().map(|_| self.works[&work].work.records.written.len());
                    self.step_one(now, work, event, false, todos)?;
                    if let Some((slot, before)) = slot.zip(before) {
                        self.keep_written_slot(work, before, slot)?;
                    }
                    wrote = true;
                }
            }
        }
        if wrote {
            todos.extend(self.give_away(now)?);
        }
        Ok(())
    }

    fn notice_write(&self, work: WorkNumber, notice: Happened) -> Option<((Source, Event), Option<SlotWrite>)> {
        let (block, content) = self.entry(work, &notice)?;
        let slot = match notice {
            Happened::SlotFree(opening) => Some(SlotWrite {
                block: block.clone(),
                content: content.clone(),
                opening,
            }),
            _ => None,
        };
        Some((outside_write(block, content), slot))
    }

    /// Keep the identity only when this step saved the notice. If the recipient was paused or isolated after a
    /// refused write, its held records can contain earlier entries of the same block and none from this step.
    fn keep_written_slot(&mut self, work: WorkNumber, before: usize, slot: SlotWrite) -> Result<(), Fault> {
        let kept = &self.works[&work].work;
        let SlotWrite {
            block,
            content,
            opening,
        } = slot;
        let version = kept.records.written.after(before).iter().rev().find_map(|written| {
            (written.block == block
                && written.by == Outsider::Outside
                && kept
                    .contents
                    .get(&(block.clone(), written.at))
                    .is_some_and(|text| text.as_ref() == content))
            .then_some(written.at)
        });
        let Some(version) = version else {
            return Ok(());
        };
        self.store
            .keep_slot_notice(
                work,
                version,
                SlotNoticeChange::Written {
                    candidates: &opening.candidates,
                    usable: opening.usable,
                },
            )
            .map_err(Fault::Store)?;
        self.beside_watched.slot_notices.insert(
            work,
            Some(SlotNotice {
                version,
                candidates: opening.candidates,
                usable: opening.usable,
                deferred: false,
            }),
        );
        Ok(())
    }

    /// Compares what each architect watches and gives the entries due to each work that keeps the record. Filters the
    /// architect's own acts and checks whether a repeated opening is due now or at acknowledgment. Keeps the new
    /// sets and sets aside the works whose ends they hold ([`ToldEnd`]).
    fn told_now(&mut self, now: Time, handoff: &Handoff<'_>) -> Result<BTreeMap<WorkNumber, Notices>, Fault> {
        let watching = self.watching();
        let sets = self.watched_now(&watching, now);
        self.beside_watched.wait_queues.retain(|work, _| {
            self.works
                .get(work)
                .is_some_and(|held| held.standing == Standing::Going)
        });
        self.beside_watched.slot_notices.retain(|work, _| {
            self.works
                .get(work)
                .is_some_and(|held| held.standing == Standing::Going)
        });
        for &work in watching.values().flatten() {
            self.index_wait_queue(work);
        }
        let mut told = BTreeMap::new();
        for (project, set) in &sets {
            let before = self.watched.get(project);
            let works = &watching[project];
            let own = (self.acting.as_ref())
                .filter(|by| matches!(by, Actor::Architect { work, .. } if works.contains(&WorkNumber(*work))));
            let mut found: Vec<_> = before
                .into_iter()
                .flat_map(|before| happened(before, set))
                .filter(|happened| own.is_none_or(|by| !self.made_by(by, happened)))
                .collect();
            let slot_from = before
                .map(|before| &before.slots)
                .filter(|_| matches!(found.last(), Some(Happened::SlotFree(_))));
            if slot_from.is_some() {
                found.truncate(found.len() - 1);
            }
            for &work in works {
                let waits = self.architect_answers && self.watches_waits(work);
                let immediate = if waits {
                    self.wait_entries(work, set, before, handoff)
                } else {
                    Vec::new()
                };
                let mut happened: Vec<_> = found
                    .iter()
                    .filter(|event| !waits || !set.covers_wait(event))
                    .cloned()
                    .collect();
                let held = &self.works[&work];
                if let Some((block, _)) = record_of(&held.flow, HAPPENED)
                    && slot_notice_due(
                        &mut self.beside_watched.slot_notices,
                        self.store.as_mut(),
                        held,
                        block,
                        &set.slots,
                        slot_from,
                    )
                    .map_err(Fault::Store)?
                {
                    happened.push(Happened::SlotFree(set.slots.clone()));
                }
                if !immediate.is_empty() || !happened.is_empty() {
                    told.insert(
                        work,
                        Notices {
                            waits: immediate,
                            happened,
                        },
                    );
                }
            }
        }
        self.watched = sets;
        self.keep_ends_apart();
        Ok(told)
    }

    /// The wait entries the calling run was given and its cell has yet to acknowledge.
    pub(crate) fn delivered_waits(&self, work: WorkNumber, halt: HaltId) -> GivenWaits {
        let Some(run) = self.wait_call_run(work, halt) else {
            return BTreeMap::new();
        };
        let Some((.., waits)) = self.waits_given(work, run) else {
            return BTreeMap::new();
        };
        waits
    }

    fn wait_call_run(&self, work: WorkNumber, halt: HaltId) -> Option<RunId> {
        Some(self.works.get(&work)?.work.records.halted_of(halt)?.run)
    }

    /// The block of waits the flow says the dispositions of are verified (`verifies_dispositions`) that the run of the
    /// work was given new entries of, and the wait each entry tells of, by its reference: the entries from the one its
    /// cell last dealt with to the one the run's basis names. None where the run was given none, or the work is no
    /// project's root.
    fn waits_given(&self, work: WorkNumber, run: RunId) -> Option<(BlockId, Seq, GivenWaits)> {
        let (held, block, from, through) = self.wait_slice(work, run)?;
        let waits = Self::entry_texts(held, &block, from, through)
            .filter_map(|text| {
                let reference = text.lines().next()?;
                let (item, _) = reference.split_once('/')?;
                let item = ItemNumber::from_written(item)?;
                let source = self.held_of(item)?;
                if source.item.project != held.item.project {
                    return None;
                }
                Some((
                    reference.to_owned(),
                    (
                        item,
                        decide::records::WaitDisposition {
                            work: source.head.number.0,
                            reference: reference.to_owned(),
                        },
                    ),
                ))
            })
            .collect();
        Some((block, from, waits))
    }

    fn wait_slice(&self, work: WorkNumber, run: RunId) -> Option<(&Held, BlockId, Seq, Seq)> {
        let held = self.works.get(&work).filter(|held| held.on.stands_at_root())?;
        let records = &held.work.records;
        let decide::records::CallEvidence::Track {
            block, from, through, ..
        } = engine::handle::track_calls(&held.flow, records, run)?
        else {
            return None;
        };
        let start = records.started_of(run)?;
        let from = from
            .max(decide::view::consumed_version(records, &start.cell, &block))
            // default: where the cell dealt with none of the block and none was given, the slice begins before the
            // first version, which no place is before.
            .unwrap_or_default();
        Some((held, block, from, through))
    }

    fn entry_texts<'a>(
        held: &'a Held,
        block: &BlockId,
        from: Seq,
        through: Seq,
    ) -> impl Iterator<Item = &'a str> + use<'a> {
        held.work
            .contents
            .range((
                Excluded((block.clone(), from.min(through))),
                Included((block.clone(), through)),
            ))
            .map(|(_, text)| text.as_ref())
    }

    /// Of a return of the work's run that names these as dealt with, each wait it was given that still stands though
    /// it names the block of waits, with the name it names it by: the references of the entries of the run's slice whose wait stands
    /// now and that no verified disposition cleared or explained among the calls made since the cell last dealt with
    /// the block (a run that asks for calls ends, so those calls are of the runs before this one). Each is the thing
    /// wrong it is sent back for: [`Unmet::WaitAnswerable`] where the architect may answer the wait itself, so that no
    /// remark or talk explains it, and [`Unmet::WaitStands`] where it may leave it to the owner.
    ///
    /// None are found, and the return is taken as before, where the owner has not switched on that the architects
    /// answer (the waits are the owner's then, and no act of the run could clear or explain one), where the return does
    /// not say what it dealt with (the engine's acts, and returns read before a return named it), where it names no
    /// block of waits the run was given, and for an entry whose work's cell is running, which waits for no one, so that
    /// whether its wait stands is not known.
    pub(crate) fn standing_waits(
        &self,
        now: Time,
        work: WorkNumber,
        run: RunId,
        dealt_with: Option<&[BlockId]>,
    ) -> Vec<Unmet> {
        let Some(dealt_with) = dealt_with.filter(|named| !named.is_empty() && self.architect_answers) else {
            return Vec::new();
        };
        let Some((block, since, waits)) = self.waits_given(work, run) else {
            return Vec::new();
        };
        let held = &self.works[&work];
        let spec = (held.work.records.started_of(run))
            .and_then(|start| held.flow.flow.place(&start.cell))
            .map(|place| &held.flow.cells[place]);
        // A name in `dealt_with` is a datum, or a group of the cell's watches, which stands for the blocks it holds.
        let names = |named: &BlockId| match spec.and_then(|spec| spec.watches.iter().find(|w| w.name == named.as_str()))
        {
            Some(watched) => watched.blocks.contains(&block),
            None => *named == block,
        };
        // The name the return gave the block by, which is what it is sent back for and what a later return is not held
        // to: the group's, where it named the block by one.
        let Some(named) = dealt_with.iter().find(|named| names(named)) else {
            return Vec::new();
        };
        let disposed = held.work.records.dispositions_since(since);
        waits
            .into_iter()
            .filter(|(_, (_, proof))| !disposed.contains(proof))
            .filter_map(|(reference, (item, _))| {
                let reach = self.wait_owed(item, &reference, now)?;
                let (block, reference) = (named.clone(), reference);
                match reach {
                    owner::Reach::Untouched => None,
                    owner::Reach::Clear => Some(Unmet::WaitAnswerable { block, reference }),
                    owner::Reach::ClearOrLeave | owner::Reach::Leave => Some(Unmet::WaitStands { block, reference }),
                }
            })
            .collect()
    }

    /// What an act of the architect can do to the wait of this reference as it stands now ([`Self::owner_wait_reach`]), as the
    /// live decision of its item's work says it: none where the wait does not stand, the work's cell is running, which
    /// waits for no one, or the decision cannot be read.
    fn wait_owed(&self, item: ItemNumber, reference: &str, now: Time) -> Option<owner::Reach> {
        let held = self.held_of(item)?;
        let (going_on, waits) = current_state(held, self.room(Some(held.head.number), true, now))?;
        if going_on {
            return None;
        }
        (waits.iter())
            .find(|(key, _)| key.reference(item) == reference)
            .map(|(_, wait)| self.owner_wait_reach(held.kept(), &wait.ends))
    }

    fn watches_waits(&self, work: WorkNumber) -> bool {
        self.works
            .get(&work)
            .is_some_and(|held| held.on.outline().is_some_and(watches_owner_waits))
    }

    fn index_wait_queue(&mut self, work: WorkNumber) {
        if let Some(held) = self.works.get(&work)
            && let Some((block, _)) = record_of(&held.flow, OWNER_WAITS)
        {
            self.beside_watched
                .wait_queues
                .entry(work)
                .or_default()
                .update(held, block);
        }
    }

    /// New blockers, or current blockers on handoff that have no copy available to the next run.
    fn wait_entries(
        &self,
        work: WorkNumber,
        current: &Watched,
        before: Option<&Watched>,
        handoff: &Handoff<'_>,
    ) -> Vec<(BlockId, String)> {
        let held = &self.works[&work];
        let Some((block, declared)) = record_of(&held.flow, OWNER_WAITS) else {
            return Vec::new();
        };
        let all = handoff.includes(&work);
        let pending = self
            .beside_watched
            .wait_queues
            .get(&work)
            .filter(|_| !matches!(handoff, Handoff::None))
            .map(|queue| (queue, wait_queue_boundary(held, block, true)));
        current
            .owner_waits
            .iter()
            .filter_map(|(key, notice)| {
                let (item, wait) = key;
                let moved = matches!(handoff, Handoff::Installed { moved, .. } if moved.contains(item));
                if !all && !moved && before.is_none_or(|before| before.stood.contains(key)) {
                    return None;
                }
                let reference = wait.reference(*item);
                if pending.is_some_and(|(queue, boundary)| {
                    queue
                        .latest_by_reference
                        .get(&reference)
                        .is_some_and(|&version| version > boundary)
                }) {
                    return None;
                }
                let text = fill(
                    declared.writes.must("entry"),
                    &[("reference", &reference), ("item", &self.named(*item)), ("why", notice)],
                );
                Some((block.clone(), text))
            })
            .collect()
    }

    /// Works out what the architect of each project watches as the driver opens, of the works as the store kept them,
    /// before the opening's own steps, so that what those cause is told ([`Driver::notice`]). Of each work in `anew`,
    /// which the opening moved onto the flow installed or found its records to be no work's, how it stood before is not
    /// known, and is taken as going on and not stuck. Nothing is written.
    pub(crate) fn watch_as_opened(&mut self, now: Time, anew: &BTreeSet<WorkNumber>) {
        let watching = self.watching();
        self.work_out(&watching, now);
        for number in anew {
            if let Some(of) = self.of_works.get_mut(number) {
                of.standing_not_known();
            }
        }
        self.watched = self.sets_of(&watching);
        self.keep_ends_apart();
    }

    /// Keeps apart each work whose end the sets the driver now keeps hold, which is told, and every work of a project
    /// no architect watches that ended, of which nothing is told: from then on it is read for whether its item ended
    /// alone, and for whether what the sets read of it changed ([`ToldEnd`]). The keys whether main of its project is
    /// red was worked out with lose it too, so that keeping it apart does not work that out again; a change of its key
    /// brings it back, and so works it out again.
    fn keep_ends_apart(&mut self) {
        let ended: Vec<(WorkNumber, End)> = (self.of_works.iter())
            .filter_map(|(number, of)| Some((*number, of.end?)))
            .collect();
        for (number, end) in ended {
            // Each number was just read of what is kept, so the work is there.
            let Some(of) = self.of_works.remove(&number) else {
                continue;
            };
            if let Some(project) = &of.project
                && let Some((keys, _)) = self.beside_watched.reds.get_mut(project)
            {
                keys.remove(&number);
            }
            let told = ToldEnd {
                revision: of.revision,
                item: of.item,
                project: of.project,
                end,
                main: of.main,
                rounds_ended: of.rounds_ended,
                observed: of.observed,
                past: of.past,
            };
            if !of.owner_waits.is_empty() {
                self.beside_watched.ended_waits.insert(number, of.owner_waits);
            }
            self.beside_watched.told_ended.insert(number, told);
        }
    }

    /// Whether the flow of any work keeps the record of what happened, so that a project may be watched.
    pub(crate) fn watches_any(&self) -> bool {
        (self.flows.values())
            .any(|installed| keeps_what_happened(&installed.flow) || watches_owner_waits(&installed.outline))
    }

    /// Takes an observation the engine added, of this number, which the architect of its project is told of at the
    /// next call of the driver that keeps something ([`Watched::engine_observed`]).
    pub(crate) fn engine_observed(&mut self, new: &NewObservation, number: u64) {
        let said = match &new.title {
            Some(title) => title.clone(),
            None => first_words(&new.text),
        };
        (self.beside_watched.observed).push((new.project.clone(), number, said));
    }

    /// Takes what the nightly workflows of each project watched say now as what they said before, which tells no one:
    /// the engine is told what a project declares as it starts, and what it then finds of the workflows stood before.
    pub(crate) fn nightly_declared(&mut self) {
        let projects: Vec<String> = self.watched.keys().cloned().collect();
        for project in projects {
            let (failed, unknown) = self.nightly_watched(&project);
            if let Some(set) = self.watched.get_mut(&project) {
                (set.nightly_failed, set.nightly_unknown) = (failed, unknown);
            }
        }
    }

    /// Each project watched now, with the works of it that watch it: those that have not ended and whose flow keeps the
    /// record of what happened. Where no flow installed keeps it, none is watched, and no work is read.
    fn watching(&self) -> Watching {
        let keeping: BTreeSet<&str> = (self.flows.values())
            .filter(|installed| keeps_what_happened(&installed.flow) || watches_owner_waits(&installed.outline))
            .map(|installed| installed.flow.name.as_str())
            .collect();
        let mut watching = Watching::new();
        if keeping.is_empty() {
            return watching;
        }
        for held in self.works.values() {
            let Some(project) = &held.item.project else {
                continue;
            };
            if held.standing == Standing::Going && keeping.contains(held.head.flow.as_str()) {
                watching.entry(project.clone()).or_default().insert(held.head.number);
            }
        }
        watching
    }

    /// What the architect of each project watched now watches, as the works stand.
    fn watched_now(&mut self, watching: &Watching, now: Time) -> BTreeMap<String, Watched> {
        self.work_out(watching, now);
        self.sets_of(watching)
    }

    /// Works out again what is kept of each work only where the work changed since ([`OfWork`]), and judges the rounds
    /// that ended since against their lines: nothing of the architects' own works, which no architect watches. Where
    /// no project is watched, nothing is kept.
    fn work_out(&mut self, watching: &Watching, now: Time) {
        if watching.is_empty() {
            self.of_works.clear();
            self.beside_watched = Beside::default();
            return;
        }
        let architects: BTreeSet<WorkNumber> = watching.values().flatten().copied().collect();
        let watch_waits: BTreeSet<&str> = watching
            .iter()
            .filter(|(_, works)| works.iter().any(|&work| self.watches_waits(work)))
            .map(|(project, _)| project.as_str())
            .collect();
        let mut at_once = None;
        let mut of_works = std::mem::take(&mut self.of_works);
        of_works.retain(|number, _| self.works.contains_key(number) && !architects.contains(number));
        let mut told_ended = std::mem::take(&mut self.beside_watched.told_ended);
        let mut ended_waits = std::mem::take(&mut self.beside_watched.ended_waits);
        ended_waits.retain(|number, _| self.works.contains_key(number));
        // An architect's own work is none the sets read; an end told is kept though the driver no longer holds its
        // work, as whether its item ended is still read of it.
        for number in &architects {
            told_ended.remove(number);
            ended_waits.remove(number);
        }
        let mut back = Vec::new();
        let mut to_judge = BTreeSet::new();
        for (number, held) in &self.works {
            if architects.contains(number) {
                continue;
            }
            let watches_wait = || held.item.project.as_deref().is_some_and(|p| watch_waits.contains(p));
            // A work whose end was told stays apart while nothing the sets read of it changed, though its records did,
            // as by words in its talk; one whose end changed, as one reopened, or whose key of main or count of rounds
            // ended did, comes back, with what was told of it put into the set the call compares with
            // ([`Driver::told_before`]), so that none of it is told again.
            if let Some(told) = told_ended.get_mut(number) {
                if told.revision == held.revision {
                    continue;
                }
                let same = held.standing == Standing::Ended(told.end)
                    && main_key(held) == told.main
                    && held.work.records.returned.len() == told.rounds_ended;
                if same {
                    told.revision = held.revision;
                    ended_waits.remove(number);
                    if watches_wait() && decide::engine_hold(&held.work.records).is_some() {
                        let waits = work_waits(held, decide::Room::FREE);
                        if !waits.is_empty() {
                            ended_waits.insert(*number, waits);
                        }
                    }
                    continue;
                }
            }
            if let Some(told) = told_ended.remove(number) {
                back.push(told);
                ended_waits.remove(number);
            }
            let old = of_works.get(number);
            if old.is_some_and(|of| of.revision == held.revision) {
                continue;
            }
            let mut of = OfWork::of(held);
            if watches_wait() {
                match held.standing {
                    Standing::Going => {
                        let at = at_once.get_or_insert_with(|| self.at_once());
                        of.owner_waits = work_waits(held, self.room_at(*number, at));
                    }
                    Standing::Ended(_) if decide::engine_hold(&held.work.records).is_some() => {
                        of.owner_waits = work_waits(held, decide::Room::FREE);
                    }
                    _ => {}
                }
                // A key names one occurrence of a wait, so the keys are only added to: the occurrence is told once,
                // whatever the work does between (it waits for no one while its cell runs), and a wait that stands
                // again once its cell has run is not told again.
                if let Some(old) = old {
                    of.stood.clone_from(&old.stood);
                }
                of.stood.extend(of.owner_waits.keys().cloned());
            }
            match old {
                // No round of the work ended since: the rounds past their lines are those judged before.
                Some(old) if old.rounds_ended == of.rounds_ended => of.past = old.past.clone(),
                _ if of.rounds_ended > 0 => {
                    to_judge.insert(*number);
                }
                _ => {}
            }
            of_works.insert(*number, of);
        }
        if !to_judge.is_empty() {
            let mut past = self.past_lines(&to_judge, now);
            for number in &to_judge {
                if let (Some(of), Some(rounds)) = (of_works.get_mut(number), past.remove(number)) {
                    of.past = rounds;
                }
            }
        }
        self.of_works = of_works;
        self.beside_watched.told_ended = told_ended;
        self.beside_watched.ended_waits = ended_waits;
        for told in &back {
            self.told_before(told);
        }
    }

    /// Puts what the architect of its project was told of a work kept apart as an end told into the set the call
    /// compares with, as the work comes back: its end, its count of observations and its rounds past their lines,
    /// which are then no new thing. A work that comes back reopened leaves its end out of the new set, which is no
    /// entry; one that comes back as it ended, its key of main or a round changed, is told only what is new.
    fn told_before(&mut self, told: &ToldEnd) {
        let Some(set) = (told.project.as_ref()).and_then(|project| self.watched.get_mut(project)) else {
            return;
        };
        set.ended.insert(told.item, told.end);
        if told.observed > 0 {
            set.observed.insert(told.item, told.observed);
        }
        (set.past_lines)
            .extend((told.past.iter()).map(|&(run, round, cost, time)| ((told.item, run, round), (cost, time))));
    }

    /// What the architect of each project watched watches, from what is kept of each work, of main and of the
    /// observations the engine added.
    fn sets_of(&mut self, watching: &Watching) -> BTreeMap<String, Watched> {
        let of_works = std::mem::take(&mut self.of_works);
        let mut sets = BTreeMap::new();
        for (project, works) in watching {
            let (mut set, keys) = self.watched_of(project, works, &of_works);
            set.main_red = self.red_watched(project, keys);
            (set.nightly_failed, set.nightly_unknown) = self.nightly_watched(project);
            set.engine_observed = (self.beside_watched.observed.iter())
                .filter(|(of, ..)| of == project)
                .map(|(_, number, _)| *number)
                .collect();
            sets.insert(project.clone(), set);
        }
        for (number, waits) in &self.beside_watched.ended_waits {
            let told = &self.beside_watched.told_ended[number];
            if let Some(set) = told.project.as_ref().and_then(|project| sets.get_mut(project)) {
                set.owner_waits
                    .extend(waits.iter().map(|(key, why)| ((told.item, key.clone()), why.clone())));
                set.stood.extend(waits.keys().map(|key| (told.item, key.clone())));
            }
        }
        self.of_works = of_works;
        sets
    }

    /// What the architect of the project watches of its works, these being its works, from what is kept of each work,
    /// with the key of each work of the project that whether main is red is read from ([`MainKey`]).
    fn watched_of(
        &self,
        project: &str,
        architect: &BTreeSet<WorkNumber>,
        of: &BTreeMap<WorkNumber, OfWork>,
    ) -> (Watched, BTreeMap<WorkNumber, MainKey>) {
        // `of` is what is kept of each work, taken out of the driver for the call.
        let ended_as = |item: &ItemNumber| ended_in(&self.of_item, of, &self.beside_watched.told_ended, item);
        let ended = |item: &ItemNumber| ended_as(item).is_some();
        let mut watched = Watched::default();
        let mut keys = BTreeMap::new();
        for (number, one) in of {
            #[cfg(test)]
            SET_READ.with(|read| read.set(read.get() + 1));
            if one.project.as_deref() != Some(project) || architect.contains(number) {
                continue;
            }
            keys.insert(*number, one.main);
            if one.observed > 0 {
                watched.observed.insert(one.item, one.observed);
            }
            watched.owner_waits.extend(
                one.owner_waits
                    .iter()
                    .map(|(key, notice)| ((one.item, key.clone()), notice.clone())),
            );
            watched
                .stood
                .extend(one.stood.iter().map(|key| (one.item, key.clone())));
            (watched.past_lines)
                .extend((one.past.iter()).map(|&(run, round, cost, time)| ((one.item, run, round), (cost, time))));
            if let Some(end) = one.end {
                watched.ended.insert(one.item, end);
                continue;
            }
            match &one.pause {
                Some((Pauser::Person, at, waits)) => {
                    if !waits.is_empty() && waits.iter().all(ended) {
                        watched.pauses_over.insert((one.item, *at));
                    }
                    if one.planning_pause && !one.at_fault() {
                        let conditions = |items: &[ItemNumber]| -> Option<Vec<_>> {
                            let mut ends = items
                                .iter()
                                .map(|item| ended_as(item).map(|(_, end)| (*item, end)))
                                .collect::<Option<Vec<_>>>()?;
                            ends.sort_unstable_by_key(|&(item, _)| item);
                            Some(ends)
                        };
                        if let (Some(waits_for), Some(dependencies)) = (conditions(waits), conditions(&one.depends_on))
                        {
                            watched.slots.candidates.push(SlotCandidate {
                                item: one.item,
                                pause: *at,
                                waits_for,
                                dependencies,
                            });
                        }
                    }
                }
                Some((Pauser::Engine, at, _)) => {
                    watched.held.insert((one.item, *at));
                }
                None => {}
            }
            if let Some((cell, let_go)) = &one.limited {
                watched.at_limit.insert((one.item, cell.clone(), *let_go));
            }
            if let Some(fault) = one.stuck {
                watched.stuck.insert(one.item, fault);
            }
            watched
                .questions
                .extend(one.questions.iter().map(|(name, at, split)| Question {
                    item: one.item,
                    name: name.clone(),
                    at: *at,
                    split: *split,
                }));
            for on in &one.depends_on {
                let elsewhere = ended_as(on).filter(|(of, _)| *of != Some(project));
                if elsewhere.is_some_and(|(_, end)| end == End::Cancelled) {
                    watched.cancelled_elsewhere.insert((one.item, *on));
                }
            }
        }
        // The architect's own works say the head of main as well, in their blocks of main, which whether it is red is
        // read by.
        for number in architect {
            if let Some(held) = self.works.get(number) {
                keys.insert(*number, main_key(held));
            }
        }
        if !watched.slots.candidates.is_empty() {
            watched
                .slots
                .candidates
                .sort_unstable_by_key(|candidate| candidate.item);
            watched.slots.usable = self
                .slots_free_beside(project, architect)
                .min(watched.slots.candidates.len());
        }
        (watched, keys)
    }

    /// Whether main of the project is red on a test, a check or a full workflow of its checks ([`Watched::main_red`]):
    /// worked out again only where the key of a work of the project changed, or a work came or went, since it was last
    /// worked out.
    fn red_watched(&mut self, project: &str, keys: BTreeMap<WorkNumber, MainKey>) -> bool {
        if let Some((kept, red)) = self.beside_watched.reds.get(project)
            && *kept == keys
        {
            return *red;
        }
        #[cfg(test)]
        RED_WORKED_OUT.with(|worked_out| worked_out.set(worked_out.get() + 1));
        let red = self.red_of_checks(project).is_some();
        (self.beside_watched.reds).insert(project.to_string(), (keys, red));
        red
    }

    /// What the nightly workflows of the project say ([`Nightlies`]): worked out again, for every project, only where
    /// the engine read or was told something new of them since it was last worked out.
    fn nightly_watched(&mut self, project: &str) -> Nightlies {
        let changes = self.nightly.changes();
        if (self.beside_watched.nightly.as_ref()).is_none_or(|(after, _)| *after != changes) {
            let mut by_project: BTreeMap<String, Nightlies> = BTreeMap::new();
            for (of, failure) in self.nightly.failed() {
                let failed = (failure.workflow, failure.since);
                by_project.entry(of).or_default().0.insert(failed);
            }
            for unknown in (self.nightly.unknown().into_iter()).filter(|unknown| unknown.is_for_the_planner()) {
                let since = (unknown.workflow, unknown.since);
                by_project.entry(unknown.project).or_default().1.insert(since);
            }
            self.beside_watched.nightly = Some((changes, by_project));
        }
        let of_project = (self.beside_watched.nightly.as_ref()).and_then(|(_, by_project)| by_project.get(project));
        // default: a project no nightly workflow of which failed or did not run has none in either.
        of_project.cloned().unwrap_or_default()
    }

    /// Each round of these works that ended past a line drawn from the rounds before it ([`judged`]), by the work.
    /// None without a policy, which says how many rounds a line is drawn from, as no round is judged without one.
    fn past_lines(&self, works: &BTreeSet<WorkNumber>, now: Time) -> BTreeMap<WorkNumber, Vec<Past>> {
        let mut past: BTreeMap<WorkNumber, Vec<Past>> = BTreeMap::new();
        let Some(policy) = &self.policy else {
            return past;
        };
        // The works of the flows of those judged alone: the part of a work on another flow, as an architect's own, is no
        // history of theirs, and is not worked out.
        let flows: BTreeSet<&str> = (works.iter())
            .filter_map(|work| self.works.get(work))
            .map(|held| held.head.flow.as_str())
            .collect();
        let of: Vec<judged::Of<'_>> = (self.shown())
            .filter(|held| flows.contains(held.head.flow.as_str()))
            .map(|held| judged::Of {
                number: held.head.number,
                flow: &held.head.flow,
                part: held.part(crate::model_of(Some(policy))),
            })
            .collect();
        let judged = judged::judged(&of, |number| works.contains(&number), policy.samples, now);
        for ((work, run, number), round) in judged.rounds {
            let cost = round.cost.is_some_and(|cost| cost.past());
            let time = round.time.is_some_and(|time| time.past());
            // A round under way is told once it ended, as its judgment then stands.
            if round.rest.is_none() && (cost || time) {
                past.entry(work).or_default().push((run, number, cost, time));
            }
        }
        past
    }

    /// How many slots of the project are free, the rounds of its architect, these works, not counted among those that
    /// take one. A project the slots do not name has none free.
    fn slots_free_beside(&self, project: &str, architect: &BTreeSet<WorkNumber>) -> usize {
        let Some(&slots) = self.slots.get(project) else {
            return 0;
        };
        let taking: BTreeSet<WorkNumber> = (self.taking().into_iter())
            .filter(|work| !architect.contains(work))
            .collect();
        slots.saturating_sub(self.taken_of(&taking, Some(project), None))
    }

    /// Whether what happened is what an act of `by`, the architect of the project that makes the call, made, as the
    /// records say who made it: an item it ended; the pause of an item it made, over as it was made; an item it
    /// reached, by an add or a change, that depends on an item of another project that was cancelled; and a slot free
    /// where each item that could start is one its acts reached ([`Driver::reached_by`]). What followed from its acts
    /// and no act of its own made, such as a pause it did not make that is over, a work the engine paused, a work
    /// stuck, a question, an observation, a round past its lines, main and a nightly workflow, is not.
    fn made_by(&self, by: &Actor, happened: &Happened) -> bool {
        let acted_by = |held: &Held, at: Option<Seq>| {
            (at.and_then(|at| held.work.acted_for(at))).is_some_and(|acted| &acted.by == by)
        };
        match happened {
            Happened::Ended { item, end } => {
                (self.held_of(*item)).is_some_and(|held| acted_by(held, decide::ended_at(*end, &held.work.records)))
            }
            Happened::PauseOver { item } => (self.held_of(*item))
                .is_some_and(|held| acted_by(held, decide::pause(&held.work.records).map(|pause| pause.at))),
            Happened::CancelledElsewhere { item, .. } => self.reached_by(*item, by),
            Happened::SlotFree(opening) => opening
                .candidates
                .iter()
                .all(|candidate| self.reached_by(candidate.item, by)),
            _ => false,
        }
    }

    /// Whether an act of `by` reached the item: the item's work keeps something it did, as its add, a pause, a letting
    /// on or a cancel, or the item a change it made.
    fn reached_by(&self, item: ItemNumber, by: &Actor) -> bool {
        self.held_of(item).is_some_and(|held| {
            // Who acted on the work, as the driver keeps them as the work grows; and the item's own changes.
            held.actors.0.contains_key(by) || (held.item.changes().iter()).any(|change| change.by.as_ref() == Some(by))
        })
    }

    /// The block of [`HAPPENED`] of the work and the entry it is written of what happened, in the words its block
    /// gives; none where the work keeps no such record. Where the records do not give a part of the entry, the words
    /// `not_found` stand in its place, and the entry is written all the same.
    fn entry(&self, work: WorkNumber, happened: &Happened) -> Option<(decide::BlockId, String)> {
        let held = self.works.get(&work)?;
        let (block, declared) = record_of(&held.flow, HAPPENED)?;
        let writes = &declared.writes;
        let words = |key: &str| writes.must(key);
        let not_found = words("not_found");
        // default: a part of an entry the records do not give is said to be not found, and the entry is written all
        // the same, so that nothing that happened goes untold (principle nothing-passes-for-normal).
        let or_not_found = |found: Option<String>| found.unwrap_or_else(|| not_found.to_string());
        let project = held.item.project.as_deref();
        let text = match happened {
            Happened::MainRed => {
                let red = project.and_then(|project| self.red_of_checks(project));
                let names: Vec<String> = (red.iter())
                    .flat_map(|red| {
                        let tests = red.tests.iter().map(|test| test.name.clone());
                        let checks = red.checks.iter().map(|check| check.name.clone());
                        tests
                            .chain(checks)
                            .chain(red.workflows.iter().map(|workflow| workflow.name.clone()))
                    })
                    .collect();
                let failing = (!names.is_empty()).then(|| first_words(&names.join(words("between"))));
                fill(words("main_red"), &[("failing", &or_not_found(failing))])
            }
            Happened::MainGreen => fill(words("main_green"), &[]),
            Happened::NightlyFailed { workflow } => {
                let failed = (self.nightly.failed().into_iter())
                    .find(|(of, failure)| Some(of.as_str()) == project && &failure.workflow == workflow);
                let run = failed.map(|(_, failure)| failure.run.url);
                fill(
                    words("nightly_failed"),
                    &[("workflow", workflow), ("run", &or_not_found(run))],
                )
            }
            Happened::NightlyUnknown { workflow } => {
                let unknown = (self.nightly.unknown().into_iter())
                    .find(|unknown| Some(unknown.project.as_str()) == project && &unknown.workflow == workflow);
                let (key, why) = match unknown.map(|unknown| unknown.reason) {
                    Some(Reason::Unreadable { why, .. }) => ("nightly_unreadable", Some(first_words(&why))),
                    Some(Reason::NotRun { why, .. }) => ("nightly_not_run", Some(first_words(&why))),
                    Some(Reason::CadenceUnknown) | None => ("nightly_not_run", None),
                };
                fill(words(key), &[("workflow", workflow), ("why", &or_not_found(why))])
            }
            Happened::Ended { item, end } => self.ended_words(*item, *end, writes),
            Happened::PauseOver { item } => {
                let waited = (self.held_of(*item))
                    .and_then(|held| decide::pause(&held.work.records))
                    .filter(|pause| !pause.waits_for.is_empty())
                    .map(|pause| {
                        let named: Vec<String> =
                            (pause.waits_for.iter()).map(|on| self.named(ItemNumber(*on))).collect();
                        named.join(words("between"))
                    });
                fill(
                    words("pause_over"),
                    &[("item", &self.named(*item)), ("items", &or_not_found(waited))],
                )
            }
            Happened::Held { item } => {
                let why = (self.held_of(*item))
                    .and_then(|held| decide::pause(&held.work.records))
                    .and_then(|pause| pause.why.as_deref())
                    .map(first_words);
                fill(
                    words("held"),
                    &[("item", &self.named(*item)), ("why", &or_not_found(why))],
                )
            }
            Happened::AtLimit { item, cell } => {
                fill(words("at_limit"), &[("item", &self.named(*item)), ("cell", cell)])
            }
            Happened::Stuck { item, fault } => {
                let key = if *fault { "at_fault" } else { "stuck" };
                fill(words(key), &[("item", &self.named(*item))])
            }
            Happened::Asked(question) => {
                let asked = (self.held_of(question.item)).and_then(|asking| {
                    let latest = (asking.work.records.questions.iter()).find(|q| q.at == question.at)?;
                    let version = asking.kept().question_version(&latest.cell, question.at);
                    // default: a question asked is a version of its cell's questions; where none is found, its place
                    // in the records names it.
                    Some((latest.cell.to_string(), version.unwrap_or(question.at.0).to_string()))
                });
                // default: a question whose entry the records do not give is told all the same, its cell and version
                // said to be not found.
                let (cell, version) = asked.unwrap_or_else(|| (not_found.to_string(), not_found.to_string()));
                let key = if question.split { "split" } else { "asked" };
                let found = [
                    ("item", self.named(question.item)),
                    ("cell", cell),
                    ("question", question.name.clone()),
                    ("version", version),
                ];
                fill(
                    words(key),
                    &found.each_ref().map(|(name, value)| (*name, value.as_str())),
                )
            }
            Happened::Observed { item, nth } => {
                let observing = self.held_of(*item);
                let observed = observing.zip(nth.checked_sub(1)).and_then(|(observing, at)| {
                    let observed = observing.work.observed.positions().get(at)?;
                    Some((observing, observed))
                });
                let cell = observed.and_then(|(observing, observed)| {
                    let started =
                        (observing.work.records.started.iter()).find(|started| started.run == observed.run)?;
                    Some(started.cell.to_string())
                });
                let said = observed.and_then(|(observing, observed)| {
                    match observing
                        .work
                        .back
                        .get(&(observed.run, observed.round))
                        .map(|back| &**back)
                    {
                        Some(work::Back::Returned { said, .. }) => {
                            let text = said.observations.get(observed.n.checked_sub(1)?)?;
                            Some(first_words(text))
                        }
                        _ => None,
                    }
                });
                let found = [
                    ("item", self.named(*item)),
                    ("cell", or_not_found(cell)),
                    ("words", or_not_found(said)),
                ];
                fill(
                    words("observed"),
                    &found.each_ref().map(|(name, value)| (*name, value.as_str())),
                )
            }
            Happened::EngineObserved { number } => {
                let said = (self.beside_watched.observed.iter())
                    .find(|(_, observation, _)| observation == number)
                    .map(|(_, _, said)| said.clone());
                let found = [("observation", format!("O{number}")), ("said", or_not_found(said))];
                fill(
                    words("engine_observed"),
                    &found.each_ref().map(|(name, value)| (*name, value.as_str())),
                )
            }
            Happened::PastLines {
                item, run, cost, time, ..
            } => {
                let cell = (self.held_of(*item)).and_then(|of| {
                    let started = (of.work.records.started.iter()).find(|started| started.run == *run)?;
                    Some(started.cell.to_string())
                });
                let what = match (cost, time) {
                    (true, true) => words("past_both"),
                    (true, false) => words("past_cost"),
                    (false, _) => words("past_time"),
                };
                let found = [
                    ("item", self.named(*item)),
                    ("cell", or_not_found(cell)),
                    ("what", what.to_string()),
                ];
                fill(
                    words("past_lines"),
                    &found.each_ref().map(|(name, value)| (*name, value.as_str())),
                )
            }
            Happened::CancelledElsewhere { item, other } => {
                let (theirs, who, why) = match self.held_of(*other) {
                    Some(theirs) => {
                        let at = decide::ended_at(End::Cancelled, &theirs.work.records);
                        let (who, why) = self.who_and_why(theirs, at, writes);
                        (theirs.item.project.clone(), who, why)
                    }
                    None => (None, not_found.to_string(), String::new()),
                };
                let found = [
                    ("item", self.named(*item)),
                    ("other", self.named(*other)),
                    ("project", or_not_found(theirs)),
                    ("who", who),
                ];
                let sentence = fill(
                    words("cancelled_elsewhere"),
                    &found.each_ref().map(|(name, value)| (*name, value.as_str())),
                );
                format!("{sentence}{why}")
            }
            Happened::SlotFree(opening) => {
                let first = opening.candidates.first().map(|candidate| self.named(candidate.item));
                let found = [
                    ("count", opening.candidates.len().to_string()),
                    ("item", or_not_found(first)),
                ];
                fill(
                    words("slot_free"),
                    &found.each_ref().map(|(name, value)| (*name, value.as_str())),
                )
            }
        };
        Some((block.clone(), text))
    }

    /// The words of the entry that tells that the item's work ended, so.
    fn ended_words(&self, item: ItemNumber, end: End, writes: &flow::Texts) -> String {
        let words = |key: &str| writes.must(key);
        let not_found = words("not_found");
        let named = self.named(item);
        let Some(held) = self.held_of(item) else {
            return fill(words("ended"), &[("item", &named), ("cell", not_found)]);
        };
        let records = &held.work.records;
        let at = decide::ended_at(end, records);
        match end {
            End::Merged => {
                // The cell whose finished run ended the work: the latest that finished.
                let finished = (records.finished.iter()).max_by_key(|finished| finished.at);
                let cell = finished.and_then(|finished| {
                    let started = records.started.iter().find(|started| started.run == finished.run)?;
                    let spec = (held.flow.cells.iter()).find(|spec| spec.id == started.cell);
                    // default: a cell the installed flow no longer has is named by its id alone.
                    Some(spec.map_or_else(|| started.cell.to_string(), |spec| spec.title.clone()))
                });
                // default: a work that ended by a cell has a run that finished; where none is found, the cell is said
                // to be not found.
                let cell = cell.unwrap_or_else(|| not_found.to_string());
                fill(words("ended"), &[("item", &named), ("cell", &cell)])
            }
            End::MergedOutside => {
                let (who, why) = self.who_and_why(held, at, writes);
                let pull = records.merged_outside().map(|outside| outside.pull.to_string());
                // default: a work ended as merged outside the engine has the record of it; with none, the number is
                // said to be not found.
                let pull = pull.unwrap_or_else(|| not_found.to_string());
                let sentence = fill(
                    words("merged_outside"),
                    &[("item", &named), ("pull", &pull), ("who", &who)],
                );
                format!("{sentence}{why}")
            }
            End::Cancelled => {
                let (who, why) = self.who_and_why(held, at, writes);
                let sentence = fill(words("cancelled"), &[("item", &named), ("who", &who)]);
                format!("{sentence}{why}")
            }
        }
    }

    /// Who did the thing at this place of the work's records, and the words that give the first words of their reason,
    /// where they gave one: a cancel's or an end as merged outside the engine's own.
    fn who_and_why(&self, held: &Held, at: Option<Seq>, writes: &flow::Texts) -> (String, String) {
        let words = |key: &str| writes.must(key);
        let acted = at.and_then(|at| held.work.acted_for(at));
        let who = match acted.map(|acted| &acted.by) {
            Some(Actor::Owner) => words("owner").to_string(),
            Some(Actor::Line { line, .. }) => line.clone(),
            Some(Actor::Session(name)) => fill(words("session"), &[("name", name)]),
            Some(Actor::Architect { project, .. }) => fill(words("architect"), &[("project", project)]),
            // A thing kept before who did it was kept names no one but the engine, which kept it.
            None => words("engine").to_string(),
        };
        let records = &held.work.records;
        let why = match at {
            Some(at) if records.cancels.contains(&at) => held.work.why_cancelled.get(&at).cloned(),
            Some(_) => records.merged_outside().and_then(|outside| outside.why.clone()),
            None => None,
        };
        let why = why
            .filter(|why| !why.trim().is_empty())
            .map(|why| fill(words("because"), &[("why", &first_words(&why))]));
        // default: where no reason was given, the entry ends with its sentence.
        (who, why.unwrap_or_default())
    }

    /// The work of the item, as the driver holds it.
    fn held_of(&self, item: ItemNumber) -> Option<&Held> {
        self.of_item.get(&item).and_then(|work| self.works.get(work))
    }

    /// The item as an entry names it: its number, and its title in quotes.
    fn named(&self, item: ItemNumber) -> String {
        match self.held_of(item) {
            Some(held) => format!("{item} \"{}\"", held.item.title),
            None => item.to_string(),
        }
    }
}

/// The flow's block that is the record of what happened ([`HAPPENED`]), with its definition, where it has one.
/// The waits the entries a run was given tell of, by the entry's reference: the item each is of, and the disposition
/// that clears it, as the engine keeps one.
type GivenWaits = BTreeMap<String, (ItemNumber, decide::records::WaitDisposition)>;

fn record_of<'a>(flow: &'a flow::Compiled, source: &str) -> Option<(&'a BlockId, &'a flow::Block)> {
    (flow.blocks.iter())
        .find(|(block, declared)| declared.writers.outside.as_deref() == Some(source) && flow.flow.adds_entries(block))
}

/// How the item's work ended, with the project it is of, where it ended: read of what is kept of its work, `of`, or of
/// the ends told kept apart, `told` ([`ToldEnd`]). None where it has not ended, or the driver holds no work of it.
fn ended_in<'a>(
    of_item: &BTreeMap<ItemNumber, WorkNumber>,
    of: &'a BTreeMap<WorkNumber, OfWork>,
    told: &'a BTreeMap<WorkNumber, ToldEnd>,
    item: &ItemNumber,
) -> Option<(Option<&'a str>, End)> {
    let work = of_item.get(item)?;
    match (of.get(work), told.get(work)) {
        (Some(kept), _) => kept.end.map(|end| (kept.project.as_deref(), end)),
        (None, Some(told)) => Some((told.project.as_deref(), told.end)),
        (None, None) => None,
    }
}

/// Whether the flow keeps the record of what happened: its works are the architect of their project.
fn keeps_what_happened(flow: &flow::Compiled) -> bool {
    record_of(flow, HAPPENED).is_some()
}

pub(crate) fn watches_owner_waits(outline: &flow::Outline) -> bool {
    outline.cells.iter().any(|cell| {
        cell.watches.iter().any(|watch| {
            watch
                .blocks
                .iter()
                .any(|block| outline.from.get(block).is_some_and(|source| source == OWNER_WAITS))
        })
    })
}

/// The earliest cursor of the watchers. For a handoff, include what their open runs could still consume.
fn wait_queue_boundary(held: &Held, block: &BlockId, include_open: bool) -> Seq {
    let records = &held.work.records;
    let open = include_open.then(|| records.open_runs());
    (held.flow.flow.cells().iter())
        .filter(|cell| cell.runs_on.contains(block))
        .map(|cell| {
            let given = open
                .iter()
                .flatten()
                .filter_map(|&run| {
                    let start = records.started_of(run)?;
                    if start.cell != cell.id {
                        return None;
                    }
                    start.basis.get(block).copied().flatten()
                })
                .max();
            decide::view::consumed_version(records, &cell.id, block)
                .max(given)
                // default: a watcher that dealt with none of the block and was given none has taken nothing, so its
                // cursor is before the first version.
                .unwrap_or_default()
        })
        .min()
        // default: no cell of the flow watches the block, so nothing reads a copy: every queued copy counts as unread.
        .unwrap_or_default()
}

/// Whether a notice of a free slot is due. The architect is told of a candidate its last notice lacked, and of a
/// project that was full and has room again; a rise in usable slots, a candidate gone, or one its last notice held,
/// lost and back, tells it nothing new. While the previous notice is pending, a reopening from full with no such
/// candidate and no more usable slots is coalesced into it: a given notice can already have prompted a look, so the
/// later opening is kept with it until acknowledgment. A newer written notice replaces the old one and its follow-up.
fn slot_notice_due(
    notices: &mut BTreeMap<WorkNumber, Option<SlotNotice>>,
    store: &mut dyn Storage,
    held: &Held,
    block: &BlockId,
    now: &SlotOpening,
    changed_from: Option<&SlotOpening>,
) -> Result<bool, store::Fault> {
    let changed = changed_from.is_some();
    let work = held.head.number;
    let last = match notices.entry(work) {
        std::collections::btree_map::Entry::Occupied(entry) => entry.into_mut(),
        std::collections::btree_map::Entry::Vacant(entry) => entry.insert(store.latest_slot_notice(work)?),
    };
    let Some(last) = last else {
        return Ok(changed);
    };
    if !changed && !last.deferred {
        return Ok(false);
    }
    let records = &held.work.records;
    // A flow move can retire the datum. Check where the old notice reads on the installed flow before using
    // that datum's consumption cursor.
    if records.written_at(block, last.version).is_none() {
        return Ok(changed);
    }
    let news = now.adds_to(&last.candidates);
    // A project with no candidate before it was not full: it had nothing to let on.
    let from_full = changed_from.is_some_and(|before| before.usable == 0 && !before.candidates.is_empty());
    if wait_queue_boundary(held, block, false) >= last.version {
        if (changed && (from_full || news)) || (last.deferred && !news && now.usable > 0) {
            return Ok(true);
        }
        if last.deferred {
            store.keep_slot_notice(work, last.version, SlotNoticeChange::Resolved)?;
            last.deferred = false;
        }
        return Ok(false);
    }
    if changed_from.is_none() {
        return Ok(false);
    }
    if news || (from_full && now.usable > last.usable) {
        return Ok(true);
    }
    if !from_full {
        return Ok(false);
    }
    if !last.deferred
        && held.flow.flow.cells().iter().any(|cell| {
            cell.runs_on.contains(block)
                && records
                    .latest_run_with_round(&cell.id)
                    .and_then(|run| records.run_told(run, block))
                    .is_some_and(|given| given >= last.version)
        })
    {
        store.keep_slot_notice(work, last.version, SlotNoticeChange::Deferred)?;
        last.deferred = true;
    }
    Ok(false)
}

fn outside_write(block: BlockId, content: String) -> (Source, Event) {
    let event = Event::Wrote {
        block: block.clone(),
        by: Outsider::Outside,
        content,
        matters: true,
        value: None,
    };
    (Source::OutsideWrite { block }, event)
}

/// Current waits and their exact references, as the same decision used for notices and the owner's page gives them.
pub(crate) fn current_waits(held: &Held, room: decide::Room) -> Option<Vec<(WaitKey, owner::Waiting)>> {
    current_state(held, room).map(|(_, waits)| waits)
}

/// The same, with whether the work goes on by itself, a cell's round due or under way: it waits for no one then, so
/// that a wait that stands is not among its waits, and neither is it cleared. A run at rest whose next round the work's
/// own pause holds back does not go on by itself: the work waits for the one who lifts the pause, as the owner's page
/// says of it.
pub(crate) fn current_state(held: &Held, room: decide::Room) -> Option<(bool, Vec<(WaitKey, owner::Waiting)>)> {
    let records = &held.work.records;
    let decision = match held.standing {
        Standing::Ended(end) => decide::Decision::Ended(end),
        Standing::Going if held.on.installed() => decide::decide_in(&held.flow.flow, records, room),
        Standing::Going | Standing::AtFault => return None,
    };
    if matches!(decision, decide::Decision::Fault(_)) {
        return None;
    }
    let holder = match decision {
        decide::Decision::GoOn { .. } => engine::held(&held.flow, &held.work, room),
        _ => None,
    };
    let going_on = match decision {
        decide::Decision::GoOn { .. } => holder != Some(decide::Holder::Pause),
        decide::Decision::Run { .. }
        | decide::Decision::Busy { .. }
        | decide::Decision::Hurry { .. }
        | decide::Decision::Abandon { .. } => true,
        _ => false,
    };
    Some((
        going_on,
        named_waits(held.kept(), &decision, holder, owner::Shared::default()).collect(),
    ))
}

fn named_waits<'a>(
    kept: crate::Kept<'a>,
    decision: &decide::Decision,
    holder: Option<decide::Holder>,
    shared: owner::Shared<'_>,
) -> impl Iterator<Item = (WaitKey, owner::Waiting)> + use<'a> {
    let records = &kept.work.records;
    owner::waits_now(&kept, decision, holder, shared)
        .into_iter()
        .filter_map(|wait| {
            let key = match &wait.ends {
                Ends::Answer { question, .. } => {
                    let at = decide::questions::question(records, question, None)?.latest.at;
                    WaitKey::Question(at)
                }
                Ends::ItemAnswer { message, .. } => WaitKey::ItemQuestion(*message),
                Ends::GoOn { halt } => WaitKey::RunLimit(*halt),
                Ends::ReleaseExchange { wait } => WaitKey::Exchange(wait.clone()),
                Ends::LetGo { cell } => WaitKey::CellLimit(cell.clone(), records.let_go.len()),
                Ends::OwnerPause { pause } => WaitKey::Decides(*pause),
                Ends::Resume => WaitKey::Paused(decide::engine_hold(records)?.at),
                Ends::Write { block, .. } => {
                    let at = decide::latest_version(records, block, None);
                    WaitKey::Write(block.clone(), at)
                }
                Ends::Outside { .. } => return None,
            };
            Some((key, wait))
        })
}

/// What a work waits on the owner for, in the words an entry gives it.
fn work_waits(held: &Held, room: decide::Room) -> BTreeMap<WaitKey, String> {
    // default: a work with no decision, its records at fault or its flow not installed, goes on by no cell and waits on
    // no one here.
    let (_, waits) = current_state(held, room).unwrap_or_default();
    waits
        .into_iter()
        // The architect does not need a notice of a question it just asked. The answer comes through the talk.
        .filter(|(_, wait)| !matches!(wait.ends, Ends::ItemAnswer { .. }))
        .map(|(key, wait)| {
            let why = first_words(&wait.why);
            let why = match wait.ends {
                Ends::Answer { question, .. } => format!("{question}: {why}"),
                _ => why,
            };
            (key, why)
        })
        .collect()
}

impl Watched {
    /// A work's immediate notice covers the same pause, limit or question as this ordinary entry.
    fn covers_wait(&self, event: &Happened) -> bool {
        let (item, matches): (ItemNumber, &dyn Fn(&WaitKey) -> bool) = match event {
            Happened::Held { item } => (*item, &|key| matches!(key, WaitKey::Paused(_))),
            Happened::AtLimit { item, .. } => (*item, &|key| {
                matches!(key, WaitKey::CellLimit(..) | WaitKey::RunLimit(_))
            }),
            Happened::Asked(q) => return self.owner_waits.contains_key(&(q.item, WaitKey::Question(q.at))),
            _ => return false,
        };
        self.owner_waits
            .range((item, WaitKey::Question(Seq(0)))..)
            .take_while(|((of, _), _)| *of == item)
            .any(|((_, key), _)| matches(key))
    }
}

/// The first words of a reason, as an entry gives them: its first line, cut at [`REASON_CHARS`] characters.
fn first_words(text: &str) -> String {
    // default: an empty reason has no first line, and gives no words.
    let line = text.trim().lines().next().unwrap_or_default().trim();
    match line.char_indices().nth(REASON_CHARS) {
        Some((cut, _)) => format!("{}…", &line[..cut]),
        None => line.to_string(),
    }
}

#[cfg(test)]
mod tests;
