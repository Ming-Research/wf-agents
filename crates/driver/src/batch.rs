//! The batch of the tool `act` ([`ACT`]): the acts by which a project's architect keeps the project's items, asked for
//! in one call of the tool and made all of them or none ([`Driver::act_batch`]).
//!
//! Each act works on copies of what the driver holds, as [`Driver::change`] does: an item an add makes, a change of an
//! item, and what happens to a work an act reaches, each judged against what the acts before it leave. Every act that
//! is refused is said with why, and the acts after it are still judged, so that every refusal is said at once. What the
//! store judges by what the whole batch leaves the batch judges so too, whatever the order of the acts: an observation
//! taken into an item the batch leaves cancelled, and a pull request closed that a work of the project the batch leaves
//! going has as its own or continues. Where no act is refused, what the whole batch leaves is judged as what one act
//! leaves is (an item left with no parent, a main dependency going round, an item left with more open children than
//! the most, an item of another project drawn under one of the project's), and the items it leaves past the warning
//! are said. A batch with a refusal changes nothing, and the call is given the refusals as its result. A change the
//! store still refuses as the batch is kept is such a refusal too: nothing of the batch is kept, and the call is
//! answered with it, so that a call given again after a stop meets the same refusal and stops nothing.
//!
//! A batch that is made is kept in one scope of the store with the call's result: the items its adds make, with the
//! number each got under the call, the changes of items, the works its acts reached and the work that asked, which
//! holds the call and its result. So a call is
//! answered exactly when what it made is kept, and a call that was not answered as the engine stopped made nothing; the
//! batch is carried out again once the call is given again, and nothing is done twice (principle
//! `effects-known-as-done`). Only once it is kept are the copies made what the driver holds; then what follows from
//! them is given, as after a change: the blocks of what the items wait for written, and the free slots given away. No
//! act begins a round itself: what can begin then begins in the engine's order.
//!
//! Where a project is watched, the call of the batch opens a scope of the store as it begins and commits it as it ends,
//! as every call of the driver that keeps something does ([`crate::watched`]), and the batch's own scope stands within
//! it: the batch, what follows from it and the entries of what happened it causes are kept together or not at all. The
//! call is the architect's, so its own project is told nothing its acts made, and is told what followed from them, such
//! as a pause it did not make that is over; another project is told what the batch caused there, such as an item it
//! depends on cancelled.
//!
//! The acts of a batch share one reason, which is kept as the reason of each act that keeps one: a change of an item, a
//! cancel, a reopen, an end outside the engine, a text written, a letting on and a follow. A pause keeps its own words
//! on what it waits for, and so does an add, which adds its item paused, the batch's reason standing where it gives
//! none. Each act is kept as made by the architect of the project, with the run and the call that asked for it
//! ([`Actor::Architect`]).
//!
//! An act reaches only the project's own items: the items of the project of the work that asks, which is the work of
//! the project's root, an item on a flow whose items stand at a root. On an item that stands at a root on such a flow
//! it only says something in the item's talk and changes which items the item depends on, which adds or removes the
//! items under it; any other act there is refused. Another project's item is only depended on by an item of the
//! project's own, and is never drawn under it, or takes in an observation of the project, which changes nothing of
//! it. No item is added on a flow whose items stand at a root, and a work the
//! engine paused is let on or reopened by the owner alone, whatever pause was made over the engine's since, until the
//! owner has switched on that the architects answer; the same switch lets the architect let a work go on past a limit
//! it waits at ([`BatchAct::GoOn`]). An item ends as merged outside the engine only by a pull request the host of the
//! project says is merged into its main, which the service asks before the batch is made ([`MergedSaid`]).
//! Of the questions to the owner, the one in which a cell asks how its work is to be split, as the cell's file names it
//! (`split_question`), is answered always; any other is answered only while the owner has switched on that the
//! architects answer, and never one that the flow's files say the owner alone answers.
//!
//! Beside the items, an act may tell another project's architect something, as an entry of what other projects'
//! architects said to it written into that project's root ([`ARCHITECTS`]); ask the overseer for something, a request
//! the store keeps among the overseer's messages, which stands until the overseer answers it; add an observation, of
//! the project or, of a fault of the flow or the engine, of the engine's project; take an observation of the project
//! that no item has taken in into an item, or delete one; and close a pull request of the project's repository. The
//! entries, the requests, the observations added and changed, and the pull requests to close are kept in the batch's
//! scope with the rest, so that a batch keeps all of them or none. A pull request is closed outside the store, by the
//! project's host, once the batch is kept: the batch is kept with what its call's result says of it in place of the
//! result ([`PullClosing`]), and the call is answered once the host has said what came of each close, so that its
//! result says only what is known. Until then the batch is one whose call has no result, and the call given again makes
//! nothing again; its closes are carried out again after a stop, which the host finds closed where they were.

use std::collections::{BTreeMap, BTreeSet};

use decide::{BlockId, CellId, End, HaltId, Outsider, Room, Seq};
use engine::{Effect, Event, Gate, Refused};
use flow::agents::fill;
use store::{
    BatchOutcome, Change, Continues, Dependents, First, Item, ItemChange, ItemNumber, NewObservation,
    ObservationChange, Place, PullClose, PullClosing, Selection, Storage, WorkHead, WorkNumber,
};
use work::{
    Acted, Actor, Ask, Halt, Taken, Time, Work,
    remark::{Awaits, Reservation},
};

use crate::changes::{self, Asked, Crowded, NotMade, Planned};
use crate::entries::ARCHITECTS;
use crate::owner::{self, Ends};
use crate::watched::{BatchWaits, GivenWaits, WaitKey, current_waits};
use crate::{
    ADDED_UNDER, Dependency, Driver, Failed, Fault, FirstWrite, Held, Placing, Policy, Standing, TEXT, Todo, open_items,
};

/// The tool by which a project's architect keeps the project's items: a call of it is one batch of acts.
pub const ACT: &str = "act";

/// An item an act of a batch names: one the driver holds, or the one an earlier add of the batch makes, by its place
/// among the batch's adds, the first being 0.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Named {
    Item(ItemNumber),
    Added(usize),
}

/// An item an act of a batch adds, of the project of the architect that asks: it runs as the items it stands under leave
/// it, last among their dependencies.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Adding {
    pub title: String,
    /// The name of the level it is given, which whoever asks has checked against the installation's levels.
    pub level: String,
    /// The name of the flow its work runs on.
    pub flow: String,
    /// The items it stands under: each comes to depend on it as it is added. At least one.
    pub under: Vec<Named>,
    pub tags: Vec<String>,
    /// What its work starts from, where it is not the head of main.
    pub continues: Option<Continues>,
    /// What people write for it as it is added, in order.
    pub writes: Vec<FirstWrite>,
    /// Whether the owner follows it from the start.
    pub follow: bool,
}

/// A change of an item an act of a batch asks for: one of the item itself, or its cancel, reopen or end as merged
/// outside the engine by a pull request of this number.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Changing {
    Title(String),
    /// A level by its name, which whoever asks has checked against the installation's levels.
    Level(String),
    Tagged(String),
    Untagged(String),
    DependsOn(Named),
    NoLongerDependsOn(Named),
    /// The item's dependency on this one is made that one's main one: that one is drawn under the item.
    Main(Named),
    Continues(Option<Continues>),
    HoldsBeforeMerge(bool),
    RepairsMain(Option<String>),
    /// The item is put on hold for this reason, or, with none, its own hold is lifted.
    Hold(Option<String>),
    /// The named item, among what this item depends on, is moved to this place.
    Order {
        moved: Named,
        to: Spot,
    },
    /// What this item depends on that has not ended is put in this order, each named once: the changes of the order
    /// that make it, as few as do.
    OrderLayer(Vec<Named>),
    Cancel,
    Reopen,
    MergedOutside(u64),
}

/// Where an act of a batch moves an item to among what its parent depends on, the item it goes before named as an act
/// names an item.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Spot {
    First,
    Last,
    Before(Named),
}

/// One act of a batch, on the item it names.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BatchAct {
    PublishNotice(String),
    WithdrawNotice(u64),
    Add(Adding),
    Change {
        item: Named,
        change: Changing,
    },
    /// Starts the named line's next round in a new session.
    NewSession {
        item: Named,
        line: String,
    },
    /// Writes this text in a block people write.
    Write {
        item: Named,
        block: BlockId,
        content: String,
    },
    Insert {
        item: Named,
        block: BlockId,
        version: u64,
        after_line: u64,
        text: String,
    },
    /// Lifts the engine's pause of the item's work, as the owner does, while the owner has switched on that the
    /// architects answer; before that only the owner does.
    Resume {
        item: Named,
    },
    /// Lets the item's work go on past the limit it waits at, a cell's or its run's, as the owner does, while the owner
    /// has switched on that the architects answer.
    GoOn {
        item: Named,
    },
    Follow {
        item: Named,
    },
    /// Remarks on this version of a question, by its number among the versions of its cell's questions.
    Remark {
        item: Named,
        question: String,
        version: u64,
        text: String,
        reservation: Option<Reservation>,
        /// What it says the version awaits before the architect can answer.
        awaits: Option<Awaits>,
    },
    /// Answers this version of the question, taking this option, counted from one, for the batch's reason: the
    /// question in which a cell asks how its work is to be split, always; any other, only while the owner has
    /// switched on that the architects answer.
    Answer {
        item: Named,
        question: String,
        version: u64,
        option: u64,
    },
    /// Says this in the item's talk, as the architect, as having read it up to the message numbered `after`.
    Talk {
        item: Named,
        to: work::talk::Who,
        after: u64,
        text: String,
        wait: Option<String>,
    },
    /// As [`BatchAct::Talk`], to a line, of something that asks for nothing ([`Event::Fyi`]).
    Fyi {
        item: Named,
        to: work::talk::Who,
        after: u64,
        text: String,
    },
    /// Puts a choice to the owner in the named item's talk: one that asks whether the item, on hold by its own hold, is
    /// to start ([`work::talk::ItemQuestion::controls_start`]) only of such an item.
    AskItem {
        item: Named,
        question: work::talk::ItemQuestion,
    },
    /// Takes back the question the architect asked in the message of this number of the item's talk, for this reason,
    /// while the owner has not chosen.
    WithdrawItemQuestion {
        item: Named,
        message: u64,
        reason: String,
    },
    /// Tells these words to the architect of a project, as an entry of what other projects' architects said to it, in
    /// each work of that project that keeps that record, its root's; or to the overseer, as a request the store keeps.
    Tell {
        to: Hearer,
        words: String,
    },
    /// Adds an observation, reported by the architect's project.
    Observe(Observing),
    /// Takes the observation of this number, of the project's and taken in by no item, into the item.
    TakeIn {
        observation: u64,
        item: Named,
    },
    /// Deletes the observation of this number, of the project's and taken in by no item, found out of date.
    Delete {
        observation: u64,
    },
    /// Closes the pull request of this number on the host of the project's repository, saying these words on it, once
    /// the batch is kept.
    ClosePull {
        pull: u64,
        said: String,
    },
}

/// Whom an act `tell` tells: the architect of the project of this name, or the overseer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Hearer {
    Architect(String),
    Overseer,
}

impl Hearer {
    /// Whom the act names: the overseer by its name ([`work::OVERSEER`]), any other name a project's architect.
    pub fn named(name: String) -> Hearer {
        match name == work::OVERSEER {
            true => Hearer::Overseer,
            false => Hearer::Architect(name),
        }
    }
}

/// An observation an act of a batch adds, reported by the architect's project.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Observing {
    pub title: String,
    pub tags: Vec<String>,
    pub text: String,
    /// The project it is of, where it is not the architect's own: the engine's, for a fault of the flow or the engine.
    pub of: Option<String>,
}

/// What an act of a batch may not reach.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OutOfReach {
    NoticeNotCurrent,
    /// The work that asks is no project's root: its item is of no project, or not on a flow whose items stand at a
    /// root. Every act of the batch is refused.
    NotARoot,
    /// The item is of another project than the architect's, or of none.
    OtherProject(ItemNumber),
    /// The item stands at a root, on a flow whose items do: of the acts on it, only a message in its talk and a change
    /// of the items it depends on are taken.
    OnRoot(ItemNumber),
    /// The item would be added on this flow, of which a project has one item that the owner adds.
    RootFlow(String),
    /// The item, of another project, would be drawn under the architect's item.
    MainOfOther(ItemNumber),
    /// The item's work was paused by the engine, and not let on since, whatever pause was made over the engine's, and
    /// the owner has not switched on that the architects answer: the owner alone lets it on, or reopens it.
    HeldByEngine(ItemNumber),
    /// The item's work is paused because the provider's safety check refused a round: the owner and the overseer let
    /// it on, never the architect.
    SafetyHold(ItemNumber),
    /// The question asks whether the item is to start, and the item is not on hold by a hold of its own.
    NotOnHold(ItemNumber),
    /// The item's work is not at a limit that is the owner's to let it go on past.
    NotAtLimit(ItemNumber),
    /// The item's work waited at a limit when the batch began. The acts at these places, counted from zero,
    /// removed its wait in the batch's trial.
    LimitRemovedInBatch {
        item: ItemNumber,
        cell: CellId,
        acts: Vec<usize>,
    },
    /// The item's work is at a limit, and the owner has not switched on that the architects answer: the owner alone
    /// lets it go on.
    GoOnOff(ItemNumber),
    ControlsOff(ItemNumber),
    MergeCheckStarted(ItemNumber),
    HoldSetBySomeoneElse(ItemNumber),
    /// The item, of another project or of none, would be drawn under this item of the architect's project: what the
    /// whole batch leaves would make the dependency of this item on it its main one, which was no item's of the
    /// project before.
    DrawnUnder {
        item: ItemNumber,
        under: ItemNumber,
    },
    /// The host of the project does not say the pull request of this number is merged into its main, for this reason, in
    /// words: an item ends as merged outside the engine only by one it does.
    Unmerged {
        pull: u64,
        why: String,
    },
    /// The question is no one a cell asks how its work is to be split, and the owner has not switched on that the
    /// architects answer.
    AnsweringOff(String),
    /// The question is one the engine asks that the owner alone answers.
    OwnersOnly(String),
    /// The act names the item of the add at this place among the batch's adds, and the batch has no such add before
    /// the act.
    NoSuchAdd(usize),
    /// The act names the item of the add at this place among the batch's adds, which was refused.
    AddRefused(usize),
    /// The act would tell the architect of its own project.
    OwnProject,
    WaitNotForOwner,
    ReservationAnswersOff,
    /// The remark says what a question awaits, and the owner has not switched on that the architects answer.
    AwaitsAnswersOff,
    /// The remark says both that the question awaits something and that it is the owner's.
    AwaitsReserved,
    /// The remark says the question awaits this item, whose work has ended: nothing more comes of it.
    AwaitsEnded(ItemNumber),
    /// No work of the project of this name keeps what other projects' architects say: it has no root on a flow that
    /// keeps it, or there is no such project.
    NoArchitect(String),
    /// The pull request of this number is the item's work's own, or the one the item continues, and the item has not
    /// ended: the engine closes it as the work ends.
    PullOfWork {
        pull: u64,
        item: ItemNumber,
    },
    /// There is no observation of this number of the architect's project: it is of another project, deleted, or none.
    OtherObservation(u64),
    /// The observation of this number was taken in by the item, whose work is not cancelled.
    TakenIn {
        observation: u64,
        item: ItemNumber,
    },
    /// The item's work is cancelled, and an observation it took in would be lost with it.
    Cancelled(ItemNumber),
    /// The block is not one the architect writes (`flow::Block::architect_writes`): people do not write it, or it
    /// has a list of values, which a write without a value cannot give.
    NotYours(BlockId),
    InsertMissing(BlockId),
    InsertUnreadable(BlockId),
    InsertStale {
        block: BlockId,
        version: u64,
        latest: u64,
    },
    InsertLine {
        block: BlockId,
        line: u64,
    },
    /// The named failure is not currently confirmed on the architect’s project.
    MainFailureNotCurrent,
}

/// What an act of a batch names that an earlier act of the batch names already.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Twice {
    /// A pull request to close, by its number.
    Pull(u64),
    /// An observation to change, by its number.
    Observation(u64),
}

/// Why an act of a batch, or the batch as a whole, was refused.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BatchRefused {
    OutOfReach(OutOfReach),
    Twice(Twice),
    /// What the driver refuses of the act as it refuses the same act asked on its own, or what it refuses of what the
    /// whole batch leaves.
    Failed(Failed),
}

/// A refusal: of the act at this place in the batch, the first being 0, or, with none, of what the whole batch leaves.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Refusal {
    pub at: Option<usize>,
    pub why: BatchRefused,
}

/// What the host of the project of a batch said of each pull request the batch ends an item by as merged outside the
/// engine: that it is merged into the project's main, or why it is not taken as merged.
pub type MergedSaid = BTreeMap<u64, Result<(), String>>;

/// What came of a batch: made where nothing was refused, and nothing of it made otherwise.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Batched {
    /// The number each add of the batch gave its item, in the order of the adds; of a batch refused, the number it
    /// would have given, which no item has.
    pub added: Vec<ItemNumber>,
    /// Each refusal, in the order of the acts, then that of what the whole batch leaves.
    pub refused: Vec<Refusal>,
    /// Each item the batch left with more open children than the warning, of a batch made.
    pub crowded: Vec<Crowded>,
    /// Whether the batch, made, closes pull requests: its call is answered once the project's host has said what came
    /// of each close ([`Driver::pull_closings`]), and not as the batch is kept.
    pub closing: bool,
    /// Each work the batch, made, let on, in the order of their numbers: what was held back for one as it was paused is
    /// given again, as when the owner lets it on.
    pub resumed: Vec<WorkNumber>,
    /// Whether the batch kept a new observation or changed a kept one.
    pub observations_changed: bool,
}

impl Batched {
    /// Whether the batch was made.
    pub fn made(&self) -> bool {
        self.refused.is_empty()
    }
}

/// An item an add of the batch makes: what the store adds of it, the items it stands under, and its work as the acts
/// leave it.
struct New {
    first: First,
    flow: String,
    under: Vec<ItemNumber>,
    held: Held,
}

/// A step of what the batch leaves of the items, in the order the acts made them, by which what the whole batch leaves
/// is judged.
enum Leave {
    /// An item added, standing under these items.
    Add { item: Box<Item>, under: Vec<ItemNumber> },
    /// A change of an item.
    Change(ItemNumber, ItemChange),
    /// How the item's work has ended now: none where it was reopened.
    Ended(ItemNumber, Option<End>),
}

/// What changed for a `go_on` target that was at a limit when the batch began.
struct LimitChange {
    cell: CellId,
    released_by: Vec<usize>,
    /// Dependencies waited for as the acts so far leave the items.
    waiting: Vec<ItemNumber>,
    /// For each dependency changed since the last block write, the act that changed it.
    dependency_acts: BTreeMap<ItemNumber, usize>,
}

impl LimitChange {
    fn still_at_limit(&self, held: &Held) -> bool {
        held.limited.as_ref() == Some(&self.cell)
    }

    fn dependency_positions(&self) -> Vec<usize> {
        let mut acts: Vec<usize> = self.dependency_acts.values().copied().collect();
        acts.sort_unstable();
        acts.dedup();
        acts
    }

    fn refusal(&self, item: ItemNumber, acts: Vec<usize>) -> Option<BatchRefused> {
        (!acts.is_empty()).then(|| {
            BatchRefused::OutOfReach(OutOfReach::LimitRemovedInBatch {
                item,
                cell: self.cell.clone(),
                acts,
            })
        })
    }

    fn plan(&mut self, at: usize, waiting: Vec<ItemNumber>) {
        let removed = self.waiting.iter().filter(|on| waiting.binary_search(on).is_err());
        let added = waiting.iter().filter(|on| self.waiting.binary_search(on).is_err());
        for on in removed.chain(added) {
            // Changing membership twice leaves it as the block last saw it.
            if self.dependency_acts.remove(on).is_none() {
                self.dependency_acts.insert(*on, at);
            }
        }
        self.waiting = waiting;
    }

    /// After both parts of a trial succeeded, record which one removed the original cell's limit.
    fn happened(&mut self, at: usize, before: bool, after_block: Option<bool>, after: bool) {
        if let Some(limited) = after_block {
            if limited {
                self.released_by.clear();
            } else if before {
                self.released_by = self.dependency_positions();
            }
            self.dependency_acts.clear();
        }
        // default: a trial with no dependency write left the limit as it stood before the trial.
        let stood = after_block.unwrap_or(before);
        if after {
            self.released_by.clear();
        } else if stood {
            self.released_by = vec![at];
        }
    }
}

/// What the acts of a batch make, worked out on copies of what the driver holds before anything is kept.
#[derive(Default)]
struct Copies {
    notices: Vec<store::ProjectNotice>,
    /// How many acts of the batch so far are adds, those refused among them.
    adds: usize,
    /// Each work an act reached, as the acts leave it.
    works: BTreeMap<WorkNumber, Held>,
    /// The waiting marks changed by the acts so far.
    marks: BatchWaits,
    /// Each item the adds make, in the order of the adds.
    added: Vec<New>,
    /// Each change of an item that changes it, in the order the acts made them.
    changes: Vec<(ItemNumber, ItemChange)>,
    /// The items as changes of them are judged, as the acts so far leave them; none before an act changed one.
    planned: Option<BTreeMap<ItemNumber, Planned>>,
    /// The initial limits of the batch's `go_on` targets and the acts that removed them.
    limits: BTreeMap<WorkNumber, LimitChange>,
    leaves: Vec<Leave>,
    effects: Vec<Todo>,
    /// The works whose items' dependencies the acts change, and those reopened.
    dependencies: BTreeSet<WorkNumber>,
    /// The items cancelled, ended outside the engine or reopened.
    touched: BTreeSet<ItemNumber>,
    /// The works let on.
    resumed: BTreeSet<WorkNumber>,
    /// Each observation the acts add, in the order of the acts.
    observed: Vec<NewObservation>,
    /// Each change of an observation the acts make, in the order of the acts.
    observations: Vec<(u64, ObservationChange)>,
    /// The place in the batch of the act of each change of an observation, in the same order.
    observation_acts: Vec<usize>,
    /// The words of each request the acts make of the overseer, in the order of the acts.
    requests: Vec<String>,
    /// Each other project whose architect the acts tell: its waits for this project's words are brought back once.
    told: BTreeSet<String>,
    /// Each pull request the acts close, in the order of the acts.
    closes: Vec<PullClose>,
    /// The place in the batch of the act of each close, in the same order.
    close_acts: Vec<usize>,
    /// The batch as it is kept to wait for the host to close its pull requests, where it closes any, once it is made.
    closing: Option<PullClosing>,
}

impl Copies {
    /// The item an add of the batch made, where one did.
    fn new_of(&self, item: ItemNumber) -> Option<&New> {
        self.added.iter().find(|new| new.held.head.item == item)
    }

    fn set_plan(&mut self, at: usize, driver: &Driver, planned: BTreeMap<ItemNumber, Planned>) {
        for (work, limit) in &mut self.limits {
            let waiting = waited_in_plan(&planned, &driver.works[work].item);
            limit.plan(at, waiting);
        }
        self.planned = Some(planned);
    }
}

/// What must still be true of a wait for an act of the batch to count as progress.
enum Disposition {
    Cleared,
    Explained,
    Reserved(Seq),
    Awaited(Seq),
}

/// The acts of one batch as they are made on the copies: the driver as it stands, the project's and root's the batch
/// reaches, the batch's reason and maker, the time, the numbers the store gives the next item and work, and the
/// observations the acts name, as the store holds them.
struct OnCopies<'d> {
    notice: Option<store::ProjectNotice>,
    driver: &'d Driver,
    owner_messages: Vec<crate::watched::OwnerMessage>,
    project: String,
    now: Time,
    why: &'d str,
    by: &'d Actor,
    next: (ItemNumber, WorkNumber),
    /// Each observation of the project an act names that the store holds and has not deleted, with the item that took
    /// it in, where an item whose work is not cancelled did.
    observations: BTreeMap<u64, Option<ItemNumber>>,
    /// What the project's host said of each pull request the batch ends an item by.
    pulls: &'d MergedSaid,
}

/// The work an act of a batch makes something happen to: the one an add of the batch makes, by its place among the
/// batch's adds, or one the driver holds.
#[derive(Clone, Copy)]
enum Target {
    Added(usize),
    Work(WorkNumber),
}

impl Driver {
    /// Whether a return of the work asked for another call of [`ACT`] before this one: the calls of one return are made
    /// together, after the round's last return, and a return holds one batch, so a second is refused.
    pub fn batch_asked_before(&self, work: WorkNumber, call: HaltId) -> bool {
        let Some(held) = self.whole(work) else {
            return false;
        };
        let records = &held.work.records;
        let Some(this) = records.halted.iter().find(|halted| halted.halt == call) else {
            return false;
        };
        // The calls of the return that asked for this one were made after that return was kept, and before this one.
        let returned = (records.returned.iter())
            .filter(|returned| returned.run == this.run && returned.at < this.at)
            .map(|returned| returned.at)
            .max();
        (records.halted.iter())
            .filter(|halted| halted.run == this.run && halted.at < this.at && Some(halted.at) > returned)
            .any(|halted| {
                matches!(held.work.halts.get(&halted.halt), Some(Halt::Asked(Ask::Tool { name, .. })) if name == ACT)
            })
    }

    /// Makes a batch of acts the work `asking`, the work of its project's root, asked for by its call `call` of the
    /// tool [`ACT`], all of them or none, for one reason, `why`, and answers the call with what `result` says of what
    /// came of it; gives what came of it, with what is to be done. A batch that is refused changes nothing, and its
    /// refusals are the call's result. A batch that is made is kept with the call's result in one scope of the store,
    /// before anything follows from it; a change the store refuses then refuses the batch, nothing of it being kept,
    /// and the store failing stops the driver, nothing of the batch being kept. A batch made that closes pull requests
    /// is kept with what `result` says in place of the call's result, and the call is answered once the host has said
    /// what came of each close ([`Driver::pull_closings`]).
    ///
    /// Refused itself, nothing being kept, where the work does not wait for the call: it has no such call, the call
    /// has its result, or its batch is kept as it waits for the host to close pull requests.
    ///
    /// The call is the architect's, as each act is, and opens a scope of the store as it begins and commits it as it
    /// ends ([`Driver::open_watch`]), so that the batch, the call's result, what follows from them and the entries of
    /// what happened they cause are kept together or not at all; its own project is told nothing its acts made.
    pub fn act_batch(
        &mut self,
        now: Time,
        (asking, call): (WorkNumber, HaltId),
        why: &str,
        acts: Vec<BatchAct>,
        pulls: &MergedSaid,
        result: impl Fn(&Batched) -> String,
    ) -> Result<(Batched, Vec<Todo>), Failed> {
        let architect = self.architect_asking(asking, call);
        let scoped = self.open_watch_by(architect.as_ref().map(|(_, by)| by))?;
        let done = self.act_batch_in_scope(now, (asking, call), architect, why, (acts, pulls), result);
        self.close_watch(scoped, done)
    }

    /// The architect that makes the batch the work asks for by this call, with the name of its project: the architect
    /// of the work's project, where the work has the call and its item stands at a root, on a flow whose items do; none
    /// otherwise.
    fn architect_asking(&self, asking: WorkNumber, call: HaltId) -> Option<(String, Actor)> {
        let held = self.whole(asking)?;
        let run = (held.work.records.halted.iter())
            .find(|halted| halted.halt == call)?
            .run;
        let rooted = held.on.architect();
        let project = (held.item.project.clone()).filter(|_| rooted)?;
        let by = Actor::Architect {
            project: project.clone(),
            work: asking.0,
            run,
            call,
        };
        Some((project, by))
    }

    /// [`Driver::act_batch`], within the scope of the store its call opened, made by `architect`, the architect of the
    /// project and its name, where the work that asks is a project's root.
    fn act_batch_in_scope(
        &mut self,
        now: Time,
        (asking, call): (WorkNumber, HaltId),
        architect: Option<(String, Actor)>,
        why: &str,
        (acts, pulls): (Vec<BatchAct>, &MergedSaid),
        result: impl Fn(&Batched) -> String,
    ) -> Result<(Batched, Vec<Todo>), Failed> {
        self.going()?;
        // A batch kept as it waits for the host to close pull requests was made, though its call has no result yet.
        let closing = match self.store.pull_closings() {
            Ok(closings) => (closings.iter()).any(|closing| closing.work == asking && closing.call == call),
            Err(fault) => return Err(self.stop(Fault::Store(fault), false)),
        };
        self.make_whole(asking)?;
        let held = self.whole(asking).ok_or(Failed::NoSuchWork(asking))?;
        let records = &held.work.records;
        let Some(halt) = records.halted_of(call) else {
            return Err(Failed::refused(&held.flow, Refused::NoSuchHalt(call)));
        };
        if closing || records.done.iter().any(|done| done.halt == call) {
            return Err(Failed::refused(&held.flow, Refused::AlreadyDone(call)));
        }
        let next = self.next_numbers();
        let adds = acts.iter().filter(|act| matches!(act, BatchAct::Add(_))).count() as u64;
        let mut batched = Batched {
            added: (0..adds).map(|k| ItemNumber(next.0.0 + k)).collect(),
            ..Batched::default()
        };
        let Some((project, by)) = architect else {
            batched.refused.push(Refusal {
                at: None,
                why: BatchRefused::OutOfReach(OutOfReach::NotARoot),
            });
            return self.refuse_batch(now, (asking, call), batched, &result);
        };
        let observations = match self.observations_named(&project, &acts) {
            Ok(observations) => observations,
            Err(fault) => return Err(self.stop(Fault::Store(fault), false)),
        };
        let notice = if acts
            .iter()
            .any(|act| matches!(act, BatchAct::PublishNotice(_) | BatchAct::WithdrawNotice(_)))
        {
            match self.project_notice(&project) {
                Ok(notice) => notice,
                Err(fault) => return Err(self.stop(Fault::Store(fault), false)),
            }
        } else {
            None
        };
        let on = OnCopies {
            notice,
            driver: self,
            owner_messages: self.owner_messages_given(asking, halt.run),
            project: project.clone(),
            now,
            why,
            by: &by,
            next,
            observations,
            pulls,
        };
        let delivered = self.delivered_waits(asking, call);
        let mut dispositions = BTreeMap::new();
        let mut copies = Copies {
            limits: on.initial_limits(&acts),
            ..Copies::default()
        };
        for (at, act) in acts.into_iter().enumerate() {
            let candidates = on.dispositions(&copies, &act, &delivered);
            if let Err(refused) = on.act(at, act, &mut copies) {
                batched.refused.push(Refusal {
                    at: Some(at),
                    why: refused,
                });
            } else {
                dispositions.extend(candidates.into_iter().filter(|(reference, (item, disposition))| {
                    on.disposition_holds(&copies, *item, reference, disposition)
                }));
            }
        }
        // What the store judges by what the whole batch leaves is judged so here, each refusal said at its act.
        let left = on.refused_by_what_it_leaves(&copies);
        if !left.is_empty() {
            batched.refused.extend(left);
            batched.refused.sort_by_key(|refusal| refusal.at);
        }
        if batched.made() {
            match on.what_it_leaves(&copies.leaves) {
                Ok(crowded) => batched.crowded = crowded,
                Err(failed) => batched.refused.push(Refusal {
                    at: None,
                    why: BatchRefused::Failed(failed),
                }),
            }
            batched.refused.extend(on.drawn_under(&copies.leaves));
            // Every item the batch changes is changed with its work, whichever act named it.
            let changed = (copies.changes.iter().map(|(item, _)| *item))
                .chain(copies.added.iter().flat_map(|new| new.under.iter().copied()))
                .chain(copies.observations.iter().filter_map(|(_, change)| match change {
                    ObservationChange::TakenIn(item) => Some(*item),
                    _ => None,
                }));
            for item in changed.collect::<BTreeSet<_>>() {
                if let Err(why) = on.readable(item) {
                    batched.refused.push(Refusal { at: None, why });
                }
            }
        }
        if !batched.made() {
            batched.crowded.clear();
            return self.refuse_batch(now, (asking, call), batched, &result);
        }
        batched.closing = !copies.closes.is_empty();
        batched.resumed = copies.resumed.iter().copied().collect();
        let progress = dispositions
            .into_iter()
            .filter_map(|(reference, (item, disposition))| {
                on.disposition_holds(&copies, item, &reference, &disposition)
                    .then(|| delivered[&reference].1.clone())
            })
            .collect();
        let said = result(&batched);
        // The call has its result as the last thing the batch does to the work that asked, in the room the engine
        // leaves a work a thing happened to; one that closes pull requests is answered once the host has said what came
        // of each, and the batch is kept with what its result says of it.
        let done = match batched.closing {
            true => {
                copies.closing = Some(PullClosing {
                    work: asking,
                    call,
                    project,
                    made: said,
                    progress,
                    closes: std::mem::take(&mut copies.closes),
                    at: now,
                });
                None
            }
            false => Some(Event::tool_result(call, said, progress, false)),
        };
        let room = self.room(Some(asking), false, now);
        let policy = self.policy.as_ref();
        let held = (copies.works)
            .entry(asking)
            .or_insert_with(|| self.works[&asking].clone());
        let mut effects = Vec::new();
        for event in block_now(self, copies.planned.as_ref(), held).into_iter().chain(done) {
            let did = on_copy(held, policy, now, (event, Vec::new()), room, None)
                .map_err(|refused| Failed::refused(&held.flow, refused))?;
            effects.extend(did);
        }
        let todos: Vec<Todo> = effects.into_iter().map(|effect| held.todo(effect)).collect();
        copies.effects.extend(todos);
        let observation_acts = copies.observation_acts.clone();
        let observations_changed = !copies.observed.is_empty() || !copies.observations.is_empty();
        match self.keep_batch(now, (asking, call), (why, &by), copies)? {
            Keeping::Kept(todos) => {
                batched.observations_changed = observations_changed;
                Ok((batched, todos))
            }
            // The store refused a change the batch judged it would take: nothing of the batch was kept, and the call is
            // answered with the store's refusals, each at its act, as any refusal of the batch is.
            Keeping::Refused(refused) => {
                batched.refused = (refused.into_iter())
                    .map(|not| Refusal {
                        at: observation_acts.get(not.at).copied(),
                        why: of_the_store(not.observation, not.why),
                    })
                    .collect();
                (batched.crowded, batched.closing, batched.resumed) = (Vec::new(), false, Vec::new());
                self.refuse_batch(now, (asking, call), batched, &result)
            }
        }
    }

    /// The batches of the tool [`ACT`] that close pull requests and whose calls wait for the host to say what came of
    /// each close, as the store keeps them, the earliest first.
    pub fn pull_closings(&self) -> Result<Vec<PullClosing>, store::Fault> {
        self.store.pull_closings()
    }

    /// What came of each batch of the tool [`ACT`] the work's calls `calls` asked for, as the store keeps it with the
    /// batch, by the call, in one read of the store: whether it was made, and the number each add gave its item, which
    /// names an add made with no `as` by its item. None of a call whose batch was not answered, or was answered before
    /// the store kept these.
    pub fn batch_outcomes(
        &self,
        work: WorkNumber,
        calls: &[HaltId],
    ) -> Result<BTreeMap<HaltId, store::BatchOutcome>, store::Fault> {
        self.store.batch_outcomes(work, calls)
    }

    /// Each observation of the project that an act of the batch takes in or deletes, which the store holds and has not
    /// deleted, with the item that took it in, where an item whose work is not cancelled did. One read of the store for
    /// each, of the observations of the project numbered as it is or lower, the newest first.
    fn observations_named(
        &self,
        project: &str,
        acts: &[BatchAct],
    ) -> Result<BTreeMap<u64, Option<ItemNumber>>, store::Fault> {
        let named: BTreeSet<u64> = (acts.iter())
            .filter_map(|act| match act {
                BatchAct::TakeIn { observation, .. } | BatchAct::Delete { observation } => Some(*observation),
                _ => None,
            })
            .collect();
        let mut found = BTreeMap::new();
        for number in named {
            let selection = Selection {
                project: Some(project.to_string()),
                from: Some(number),
                limit: Some(1),
                ..Selection::everything()
            };
            let listing = self.store.observations(&selection)?;
            if let Some(observation) = listing
                .shown
                .into_iter()
                .find(|observation| observation.number == number)
            {
                let taken = if observation.handled {
                    observation.taken_in_by
                } else {
                    None
                };
                found.insert(number, taken);
            }
        }
        Ok(found)
    }

    /// The numbers the store gives the next item added and its work: one past the last of each the driver holds, as the
    /// store numbers them.
    fn next_numbers(&self) -> (ItemNumber, WorkNumber) {
        // default: with no item held, the store numbers the first item 1.
        let item = self.of_item.keys().next_back().map_or(1, |last| last.0 + 1);
        // default: with no work held, the store numbers the first work 1.
        let work = self.works.last_number().map_or(1, |last| last.0 + 1);
        (ItemNumber(item), WorkNumber(work))
    }

    /// Answers the call of a batch that was refused, with what `result` says of its refusals: nothing of the batch is
    /// made, and the call is answered as a refused batch's is ([`Driver::answer_refused`]).
    fn refuse_batch(
        &mut self,
        now: Time,
        (asking, call): (WorkNumber, HaltId),
        batched: Batched,
        result: &impl Fn(&Batched) -> String,
    ) -> Result<(Batched, Vec<Todo>), Failed> {
        let todos = self.answer_refused(now, (asking, call), result(&batched))?;
        Ok((batched, todos))
    }

    /// Answers a call of the tool [`ACT`] that the loop refuses before reading a batch of it: a second batch of one
    /// return, or a request that does not read. The call's result is `result`, and it is answered as a refused batch's
    /// is ([`Driver::answer_refused`]), as the architect's call, in a scope of the store it opens as it begins and
    /// commits as it ends ([`Driver::open_watch`]).
    pub fn refuse_batch_call(
        &mut self,
        now: Time,
        (asking, call): (WorkNumber, HaltId),
        result: String,
    ) -> Result<Vec<Todo>, Failed> {
        let architect = self.architect_asking(asking, call);
        let scoped = self.open_watch_by(architect.as_ref().map(|(_, by)| by))?;
        let done = self
            .going()
            .and_then(|()| self.answer_refused(now, (asking, call), result));
        self.close_watch(scoped, done)
    }

    /// Answers the call of a batch that made nothing with `result`, keeping under the call that its batch was refused,
    /// both in one scope of the store or neither, so that the owner's page tells it from a batch made and a call given
    /// again finds nothing kept of it. A refusal of the event keeps neither; the store failing stops the driver, having
    /// kept neither.
    fn answer_refused(
        &mut self,
        now: Time,
        (asking, call): (WorkNumber, HaltId),
        result: String,
    ) -> Result<Vec<Todo>, Failed> {
        if let Err(fault) = self.store.open_scope() {
            return Err(self.stop(Fault::Store(fault), false));
        }
        let refused = BatchOutcome {
            made: false,
            adds: Vec::new(),
        };
        let done = match self.store.keep_batch_outcome(asking, call, &refused) {
            Ok(()) => self.happened_by_in_scope(now, asking, None, Event::Done { halt: call, result }),
            Err(fault) => Err(self.stop(Fault::Store(fault), false)),
        };
        let ended = match done.is_ok() {
            true => self.store.commit_scope(),
            false => self.store.roll_back_scope(),
        };
        match ended {
            Ok(()) => done,
            Err(fault) => Err(self.stop(Fault::Store(fault), false)),
        }
    }

    /// Keeps what a batch made, in one scope of the store, then makes the copies what the driver holds, and gives what
    /// follows, as after a change: the items added stand under their items, the changes of items are made, the blocks
    /// of what the works wait for are written where they say otherwise, and the free slots are given away. Where the
    /// store refuses a change of an observation, nothing of the batch is kept, and the refusals are given; where the
    /// store fails, the driver stops, nothing of the batch being kept.
    fn keep_batch(
        &mut self,
        now: Time,
        asking: (WorkNumber, HaltId),
        (why, by): (&str, &Actor),
        copies: Copies,
    ) -> Result<Keeping, Failed> {
        let Copies {
            works,
            added,
            changes,
            effects,
            mut dependencies,
            touched,
            resumed,
            observed,
            observations,
            requests,
            notices,
            closing,
            ..
        } = copies;
        // A work let on while every work was paused may be the first to need the account a check found well.
        let first_to_go_on = !resumed.is_empty() && self.no_work_goes_on();
        let made = Made {
            asking,
            added: &added,
            changes: &changes,
            works: &works,
            observed: &observed,
            observations: &observations,
            requests: &requests,
            notices: &notices,
            closing: closing.as_ref(),
        };
        match write_batch(self.store.as_mut(), now, (why, by), &made) {
            Ok(Ok(())) => {}
            Ok(Err(refused)) => return Ok(Keeping::Refused(refused)),
            Err(fault) => return Err(self.stop(fault, false)),
        }
        // Kept: what is held is made what was kept.
        let mut affected: BTreeSet<_> = works.keys().copied().collect();
        for (number, held) in works {
            self.works.insert(number, held);
        }
        for new in added {
            let (item, work) = (new.held.head.item, new.held.head.number);
            for parent in &new.under {
                let Some(of_parent) = self.of_item.get(parent).copied() else {
                    continue;
                };
                dependencies.insert(of_parent);
                self.change_item(
                    of_parent,
                    Change {
                        at: now,
                        what: ItemChange::DependsOn(item),
                        why: Some(ADDED_UNDER.to_string()),
                        by: Some(by.clone()),
                    },
                );
            }
            affected.insert(work);
            self.works.insert(work, new.held);
            self.of_item.insert(item, work);
            self.item_added(item);
        }
        for (item, change) in changes {
            let Some(work) = self.of_item.get(&item).copied() else {
                continue;
            };
            if matches!(change, ItemChange::DependsOn(_) | ItemChange::NoLongerDependsOn(_)) {
                dependencies.insert(work);
            }
            if matches!(change, ItemChange::HoldsBeforeMerge(_)) {
                affected.insert(work);
            }
            let change = Change {
                at: now,
                what: change,
                why: Some(why.to_string()),
                by: Some(by.clone()),
            };
            // A level can give the line's rounds another model, which its session is not kept warm for.
            if self.change_item(work, change)
                && let Some(change) = self.works.get_mut(&work)
            {
                change.held.warm_again(self.policy.as_ref());
            }
        }
        // The main dependencies as the store keeps them after the batch, which may have moved some.
        match self.store.mains() {
            Ok(mains) => self.set_mains(mains),
            Err(fault) => return Err(self.stop(Fault::Store(fault), true)),
        }
        if let Err(fault) = self.keep_times(now) {
            return Err(self.stop(fault, true));
        }
        if first_to_go_on
            && !self.no_work_goes_on()
            && let Err(fault) = self.move_if_due(now)
        {
            return Err(self.stop(fault, true));
        }
        let todos = self.after_item_changes(now, (&dependencies, &touched), &affected, effects)?;
        Ok(Keeping::Kept(todos))
    }
}

/// What came of keeping a batch made: kept, with what is to be done; or refused by the store, each change of an
/// observation it refused with why, nothing of the batch being kept.
enum Keeping {
    Kept(Vec<Todo>),
    Refused(Vec<store::NotMade>),
}

/// Why an act of a batch is refused, of the store's refusal of the change of this observation the act asked for: the
/// refusal the batch gives of the same thing where it judges it itself.
fn of_the_store(observation: u64, why: store::Refusal) -> BatchRefused {
    match why {
        store::Refusal::NoSuchObservation | store::Refusal::Deleted => {
            BatchRefused::OutOfReach(OutOfReach::OtherObservation(observation))
        }
        store::Refusal::NoSuchItem(item) => BatchRefused::Failed(Failed::NoSuchItem(item)),
        store::Refusal::ItemCancelled(item) => BatchRefused::OutOfReach(OutOfReach::Cancelled(item)),
        store::Refusal::BadTag(tag) => BatchRefused::Failed(Failed::BadTag(tag)),
        store::Refusal::BlankTitle => BatchRefused::Failed(Failed::BlankTitle),
    }
}

/// Apply a line insertion to the exact latest version in the batch's trial copy.
fn insert_in(work: &Work, block: &BlockId, version: u64, after_line: u64, text: &str) -> Result<String, OutOfReach> {
    let latest = work.records.next_number(block) - 1;
    if latest == 0 {
        return Err(OutOfReach::InsertMissing(block.clone()));
    }
    if version != latest {
        return Err(OutOfReach::InsertStale {
            block: block.clone(),
            version,
            latest,
        });
    }
    let at = work
        .records
        .place(block, version)
        .ok_or_else(|| OutOfReach::InsertMissing(block.clone()))?;
    let content = work
        .content(block, at)
        .map_err(|_| OutOfReach::InsertUnreadable(block.clone()))?
        .ok_or_else(|| OutOfReach::InsertMissing(block.clone()))?;
    let mut end = 0;
    let mut lines = work::text::physical_lines(&content);
    let missing_line = || OutOfReach::InsertLine {
        block: block.clone(),
        line: after_line,
    };
    let index = after_line.checked_sub(1).ok_or_else(missing_line)?;
    let index = usize::try_from(index).map_err(|_| missing_line())?;
    let target = lines
        .by_ref()
        .inspect(|line| end += line.len())
        .nth(index)
        .ok_or_else(missing_line)?;
    let terminated = target.ends_with('\n');
    let separator = if content[..end]
        .rfind('\n')
        .is_some_and(|lf| lf > 0 && content.as_bytes()[lf - 1] == b'\r')
    {
        "\r\n"
    } else {
        "\n"
    };
    let mut out = String::with_capacity(content.len() + text.len() + separator.len());
    out.push_str(&content[..end]);
    if !terminated {
        out.push_str(separator);
    }
    out.push_str(text);
    if terminated && !text.ends_with('\n') {
        out.push_str(separator);
    }
    out.push_str(&content[end..]);
    Ok(out)
}

/// What a batch made that the store keeps: the work that asked for it and its call (`asking`); the items its adds make,
/// in the order of the adds; the changes of items, in the order made; the works its acts reached, the work that asked
/// among them, with the entries it tells other projects' architects; the observations it adds and the changes of
/// observations it makes, and the words of each request it makes of the overseer, each in the order of the acts; and,
/// where it closes pull requests, the batch as it is kept to wait for the host.
struct Made<'a> {
    asking: (WorkNumber, HaltId),
    added: &'a [New],
    changes: &'a [(ItemNumber, ItemChange)],
    works: &'a BTreeMap<WorkNumber, Held>,
    observed: &'a [NewObservation],
    observations: &'a [(u64, ObservationChange)],
    requests: &'a [String],
    notices: &'a [store::ProjectNotice],
    closing: Option<&'a PullClosing>,
}

/// Keeps what a batch made in one scope of the store: each item added, with its work and the items it stands under, in
/// the order of the adds, and, under the call that asked for the batch, that it was made and the number each add got;
/// then the changes of items, in the order made, with the works the acts reached and the work that asked; then the
/// observations added and changed, the changes for the batch's reason; then the requests of the overseer, each made by
/// the architect that asks; and last the batch as it waits for the host to close pull requests. All of it is kept; or
/// none of it, where the store refuses a change of an observation, which is given with why, or where a write fails or
/// the store numbers an item otherwise than the driver did, which is the fault given.
fn write_batch(
    store: &mut dyn Storage,
    now: Time,
    (why, by): (&str, &Actor),
    made: &Made<'_>,
) -> Result<Result<(), Vec<store::NotMade>>, Fault> {
    fn writes(
        store: &mut dyn Storage,
        now: Time,
        (why, by): (&str, &Actor),
        made: &Made<'_>,
    ) -> Result<Result<(), Vec<store::NotMade>>, Fault> {
        for new in made.added {
            let dependents = Dependents {
                items: &new.under,
                why: Some(ADDED_UNDER),
                by: Some(by),
            };
            let kept = (store.add(&new.first, &new.flow, now, &new.held.work, dependents)).map_err(Fault::Store)?;
            let asked = (new.held.head.item, new.held.head.number);
            if kept != asked {
                return Err(Fault::Numbered { asked, kept });
            }
        }
        let outcome = BatchOutcome {
            made: true,
            adds: made.added.iter().map(|new| new.held.head.item).collect(),
        };
        let (work, call) = made.asking;
        (store.keep_batch_outcome(work, call, &outcome)).map_err(Fault::Store)?;
        let saved: Vec<(WorkNumber, &Work)> = (made.works.iter())
            .map(|(number, held)| (*number, &held.work))
            .collect();
        (store.change(now, Some(why), made.changes, &saved, Some(by))).map_err(Fault::Store)?;
        for observation in made.observed {
            store.add_observation(observation, now).map_err(Fault::Store)?;
        }
        if !made.observations.is_empty() {
            // Each change was judged against the store's own reading of the observations it names and against what the
            // whole batch leaves; a change the store still refuses refuses the batch, and nothing is kept. It is no
            // fault of the store's: given again, the same batch meets the same refusal.
            let changed = (store.change_observations(why, made.observations, now)).map_err(Fault::Store)?;
            if let Err(refused) = changed {
                return Ok(Err(refused));
            }
        }
        for notice in made.notices {
            store.keep_project_notice(by, why, now, notice).map_err(Fault::Store)?;
        }
        for words in made.requests {
            store.keep_overseer_request(by, words, now).map_err(Fault::Store)?;
        }
        if let Some(closing) = made.closing {
            store.keep_pull_closing(closing).map_err(Fault::Store)?;
        }
        Ok(Ok(()))
    }
    store.open_scope().map_err(Fault::Store)?;
    match writes(store, now, (why, by), made) {
        Ok(Ok(())) => store.commit_scope().map_err(Fault::Store).map(Ok),
        Ok(Err(refused)) => {
            store.roll_back_scope().map_err(Fault::Store)?;
            Ok(Err(refused))
        }
        Err(fault) => {
            store.roll_back_scope().map_err(Fault::Store)?;
            Err(fault)
        }
    }
}

/// The write of the work's block of what it waits for, as the batch so far leaves what its item depends on and how each
/// of those has ended, where the block says otherwise ([`Driver::block`]); none of a work that has ended, whose block
/// is written no more. With `planned` none, no act of the batch changed an item, and the block is as the driver holds
/// it.
fn block_now(driver: &Driver, planned: Option<&BTreeMap<ItemNumber, Planned>>, held: &Held) -> Option<Event> {
    if held.standing != Standing::Going {
        return None;
    }
    let Some(planned) = planned else {
        return driver.wanted(held);
    };
    crate::block_waiting_for(&held.flow, &dependencies_in_plan(planned, &held.item), &held.work)
}

/// The items the item depends on, as the batch so far leaves them: the plan's reading of what [`Driver::dependencies`]
/// reads of the driver, which the block of what a work waits for ([`block_now`]) is written from and
/// [`waited_in_plan`] takes the items it waits for from. An item the plan does not hold has no work yet, and no title.
fn dependencies_in_plan<'a>(planned: &'a BTreeMap<ItemNumber, Planned>, item: &'a Item) -> Vec<Dependency<'a>> {
    let depends_on = planned
        .get(&item.number)
        // default: an item no act of the batch has judged depends on what the driver holds it to.
        .map_or(&item.depends_on, |item| &item.item.depends_on);
    depends_on
        .iter()
        .map(|&item| {
            let dep = planned.get(&item);
            Dependency {
                item,
                title: dep.map(|dep| dep.item.title.as_str()),
                ended: dep.and_then(|dep| dep.ended),
            }
        })
        .collect()
}

/// The item's open dependencies in the order the item names them, as the batch so far leaves them: those its work has
/// not ended and those that have no work yet.
fn waited_in_plan(planned: &BTreeMap<ItemNumber, Planned>, item: &Item) -> Vec<ItemNumber> {
    open_items(&dependencies_in_plan(planned, item))
}

/// Records an act and who did it on a copy of a work. Round admission and automatic session changes read the item
/// after the batch is kept. A refusal can leave the copy part changed, so its caller discards it on refusal.
pub(crate) fn on_copy(
    held: &mut Held,
    policy: Option<&Policy>,
    now: Time,
    (event, mut following): (Event, Vec<Event>),
    room: Room,
    acted: Option<&Acted>,
) -> Result<Vec<Effect>, Refused> {
    let before = held.work.tick();
    let taken = Taken {
        at: now,
        launch: held.launch,
        applied: held.applied,
        round: None,
    };
    let effects = match held.on.end() {
        Some(end) => {
            let let_go = &held.brief.flow.waits.paused.let_go;
            engine::handle_ended(end, let_go, &mut held.work, taken, event)?
        }
        None => engine::handle_then(
            &held.brief.flow,
            &mut held.work,
            taken,
            event,
            room,
            Gate::Every,
            &mut |flow, work| {
                let mut events = std::mem::take(&mut following);
                events.extend(crate::start(flow, work));
                events
            },
        )?,
    };
    if held.work.tick() != before {
        crate::stamp(&mut held.work, before, acted);
    }
    held.update(policy)?;
    Ok(effects)
}

impl OnCopies<'_> {
    fn initial_limits(&self, acts: &[BatchAct]) -> BTreeMap<WorkNumber, LimitChange> {
        let mut limits = BTreeMap::new();
        for act in acts {
            let BatchAct::GoOn {
                item: Named::Item(item),
            } = act
            else {
                continue;
            };
            if let Some(work) = self.driver.of_item.get(item)
                && let Some(held) = self.driver.works.going(work)
                && let Some(cell) = &held.limited
                && held.item.project.as_deref() == Some(self.project.as_str())
                && !held.on.architect()
            {
                limits.entry(*work).or_insert_with(|| LimitChange {
                    cell: cell.clone(),
                    released_by: Vec::new(),
                    waiting: self.driver.waited_for(&held.item.depends_on),
                    dependency_acts: BTreeMap::new(),
                });
            }
        }
        limits
    }

    fn disposition_holds(&self, copies: &Copies, item: ItemNumber, reference: &str, disposition: &Disposition) -> bool {
        let Some(held) = self.held_of(copies, item) else {
            return false;
        };
        let Some(waits) = current_waits(held, self.driver.room(Some(held.head.number), true, self.now)) else {
            return false;
        };
        let stands = waits.iter().any(|(key, _)| key.reference(item) == reference);
        match disposition {
            Disposition::Cleared => !stands,
            Disposition::Explained => stands,
            Disposition::Reserved(version) => stands && work::remark::reservation_on(&held.work, *version).is_some(),
            Disposition::Awaited(version) => stands && work::remark::awaits_on(&held.work, *version).is_some(),
        }
    }

    /// The exact live waits this act can dispose of, before trying the act on the copies.
    fn dispositions(
        &self,
        copies: &Copies,
        act: &BatchAct,
        delivered: &GivenWaits,
    ) -> Vec<(String, (ItemNumber, Disposition))> {
        if delivered.is_empty() || !self.driver.architect_answers() {
            return Vec::new();
        }
        let named = match act {
            BatchAct::Answer { item, .. }
            | BatchAct::GoOn { item }
            | BatchAct::Resume { item }
            | BatchAct::Write { item, .. }
            | BatchAct::Insert { item, .. }
            | BatchAct::Remark { item, .. }
            | BatchAct::Talk {
                item,
                to: work::talk::Who::Owner,
                wait: Some(_),
                ..
            } => *item,
            _ => return Vec::new(),
        };
        let Named::Item(item) = named else {
            return Vec::new();
        };
        let Some(held) = self.held_of(copies, item) else {
            return Vec::new();
        };
        let room = self.driver.room(Some(held.head.number), true, self.now);
        current_waits(held, room)
            .into_iter()
            .flatten()
            .filter_map(|(key, wait)| {
                let reference = key.reference(item);
                let (of, proof, _) = delivered.get(&reference)?;
                if *of != item || proof.work != held.head.number.0 {
                    return None;
                }
                // Whether the architect may leave the wait to the owner, saying why, as a disposition of it.
                let left = self.driver.owner_wait_reach(held.kept(), &wait.ends).may_leave();
                let disposition = match (act, &wait.ends) {
                    // An act on a version that is not the question's latest, or a message that says nothing, is
                    // refused by the engine, and a batch with a refused act is refused whole: only the wait is matched.
                    (BatchAct::Answer { question, .. }, Ends::Answer { question: q, .. }) if question == q => {
                        Disposition::Cleared
                    }
                    (BatchAct::GoOn { .. }, Ends::LetGo { .. } | Ends::GoOn { .. })
                    | (BatchAct::Resume { .. }, Ends::Resume) => Disposition::Cleared,
                    (
                        BatchAct::Write { block, .. } | BatchAct::Insert { block, .. },
                        Ends::Write { block: waited, .. },
                    ) if block == waited => Disposition::Cleared,
                    (
                        BatchAct::Remark {
                            question,
                            reservation,
                            awaits,
                            ..
                        },
                        Ends::Answer { question: q, .. },
                    ) if question == q => match (reservation, key) {
                        (Some(kind), WaitKey::Question(version)) if kind.is_active() => Disposition::Reserved(version),
                        (_, WaitKey::Question(version)) if awaits.is_some() => Disposition::Awaited(version),
                        (None, _) if left => Disposition::Explained,
                        _ => return None,
                    },
                    (
                        BatchAct::Talk {
                            to: work::talk::Who::Owner,
                            wait: Some(link),
                            ..
                        },
                        _,
                    ) if left && link == &reference => Disposition::Explained,
                    _ => return None,
                };
                Some((reference, (item, disposition)))
            })
            .collect()
    }

    /// Refuses what a remark says a question awaits where nothing can come of it.
    fn may_await(&self, copies: &Copies, awaits: &Awaits) -> Result<(), BatchRefused> {
        if !self.driver.architect_answers() {
            return Err(BatchRefused::OutOfReach(OutOfReach::AwaitsAnswersOff));
        }
        match awaits {
            Awaits::Overseer => Ok(()),
            Awaits::Project(project) if project == &self.project => {
                Err(BatchRefused::OutOfReach(OutOfReach::OwnProject))
            }
            Awaits::Project(project) => {
                if self.driver.keeping(project, ARCHITECTS, &|_| String::new()).is_empty() {
                    return Err(BatchRefused::OutOfReach(OutOfReach::NoArchitect(project.clone())));
                }
                Ok(())
            }
            Awaits::Item(number) => {
                let item = ItemNumber(*number);
                let Some(held) = self.held_of(copies, item) else {
                    return Err(BatchRefused::Failed(Failed::NoSuchItem(item)));
                };
                if matches!(held.standing, Standing::Ended(_)) {
                    return Err(BatchRefused::OutOfReach(OutOfReach::AwaitsEnded(item)));
                }
                Ok(())
            }
        }
    }

    /// Makes one act of a batch, the act at the place `at`, on the copies, as the acts before it left them, or says why
    /// it is refused, the copies then left as they were.
    fn act(&self, at: usize, act: BatchAct, copies: &mut Copies) -> Result<(), BatchRefused> {
        let acted = Acted::by(self.by.clone());
        let with_why = Acted {
            by: self.by.clone(),
            why: Some(self.why.to_string()),
        };
        let adds = copies.adds;
        match act {
            BatchAct::Add(adding) => {
                copies.adds += 1;
                self.add(at, adds, adding, &acted, copies)
            }
            BatchAct::Change { item, change } => {
                let item = self.named(copies, adds, item)?;
                self.own(copies, item)?;
                let asked = match change {
                    Changing::Title(title) => Asked::Item(ItemChange::Title(title)),
                    Changing::Level(level) => Asked::Item(ItemChange::Level(level)),
                    Changing::Tagged(tag) => Asked::Item(ItemChange::Tagged(tag)),
                    Changing::Untagged(tag) => Asked::Item(ItemChange::Untagged(tag)),
                    Changing::DependsOn(on) => Asked::Item(ItemChange::DependsOn(self.named(copies, adds, on)?)),
                    Changing::NoLongerDependsOn(on) => {
                        Asked::Item(ItemChange::NoLongerDependsOn(self.named(copies, adds, on)?))
                    }
                    Changing::Main(on) => {
                        let on = self.named(copies, adds, on)?;
                        // Another project's item is drawn under no item of this one.
                        if self
                            .project_of(copies, on)
                            .is_some_and(|of| of != Some(self.project.as_str()))
                        {
                            return Err(BatchRefused::OutOfReach(OutOfReach::MainOfOther(on)));
                        }
                        Asked::Item(ItemChange::Main(on))
                    }
                    Changing::Continues(continues) => Asked::Item(ItemChange::Continues(continues)),
                    Changing::HoldsBeforeMerge(holds) => {
                        self.check_merge_hold(copies, item, holds)?;
                        Asked::Item(ItemChange::HoldsBeforeMerge(holds))
                    }
                    Changing::RepairsMain(failure) => {
                        if let Some(id) = &failure
                            && !self.driver.main_failure_ids(&self.project).contains(id)
                        {
                            return Err(BatchRefused::OutOfReach(OutOfReach::MainFailureNotCurrent));
                        }
                        Asked::Item(ItemChange::RepairsMain(failure))
                    }
                    Changing::Hold(why) => Asked::Item(ItemChange::Hold(why)),
                    Changing::Order { moved, to } => Asked::Item(ItemChange::Order {
                        item: self.named(copies, adds, moved)?,
                        to: match to {
                            Spot::First => Place::First,
                            Spot::Last => Place::Last,
                            Spot::Before(before) => Place::Before(self.named(copies, adds, before)?),
                        },
                    }),
                    Changing::OrderLayer(wanted) => return self.order_layer(at, adds, item, wanted, &acted, copies),
                    Changing::Cancel => Asked::Cancel,
                    Changing::Reopen => Asked::Reopen,
                    Changing::MergedOutside(pull) => Asked::MergedOutside(pull),
                };
                // What the root depends on, and its order, are the architect's to keep; nothing else of the root is.
                let of_dependencies = matches!(
                    asked,
                    Asked::Item(
                        ItemChange::DependsOn(_)
                            | ItemChange::NoLongerDependsOn(_)
                            | ItemChange::Main(_)
                            | ItemChange::Order { .. }
                    )
                );
                if !of_dependencies && self.at_architect(copies, item) {
                    return Err(BatchRefused::OutOfReach(OutOfReach::OnRoot(item)));
                }
                match &asked {
                    Asked::Reopen => self.not_held(copies, item)?,
                    Asked::MergedOutside(pull) => self.said_merged(*pull)?,
                    Asked::Cancel | Asked::Item(_) => {}
                }
                self.change(at, item, asked, &acted, copies)
            }
            BatchAct::NewSession { item, line } => {
                let item = self.reached(copies, adds, item)?;
                self.controls(copies, item)?;
                self.happened(
                    at,
                    item,
                    Event::Anew {
                        line,
                        why: work::Why::Architect,
                    },
                    &with_why,
                    copies,
                )
            }
            BatchAct::Write { item, ref block, .. } | BatchAct::Insert { item, ref block, .. } => {
                let item = self.reached(copies, adds, item)?;
                // Only a block the architect writes is its to write: one a source outside the work writes, the
                // overseer's too, is not, and a choice is not, whoever else may write it. An undeclared block is
                // refused by the engine as it takes the write.
                let held = self.held_of(copies, item);
                let mine = held
                    .and_then(|held| held.flow.blocks.get(block))
                    .is_none_or(flow::Block::architect_writes);
                if !mine {
                    return Err(BatchRefused::OutOfReach(OutOfReach::NotYours(block.clone())));
                }
                let (block, content) = match act {
                    BatchAct::Write { block, content, .. } => (block, content),
                    BatchAct::Insert {
                        block,
                        version,
                        after_line,
                        text,
                        ..
                    } => {
                        let held = held.ok_or(BatchRefused::Failed(Failed::NoSuchItem(item)))?;
                        let content = insert_in(&held.work, &block, version, after_line, &text)
                            .map_err(BatchRefused::OutOfReach)?;
                        (block, content)
                    }
                    _ => unreachable!("only writes and inserts reach this arm"),
                };
                let wrote = Event::Wrote {
                    block,
                    by: Outsider::Person,
                    content,
                    matters: true,
                    value: None,
                };
                self.happened(at, item, wrote, &with_why, copies)
            }
            BatchAct::Resume { item } => {
                let item = self.reached(copies, adds, item)?;
                self.not_held(copies, item)?;
                self.not_safety_held(copies, item)?;
                self.happened(at, item, Event::Resumed, &with_why, copies)?;
                if let Some(work) = self.held_of(copies, item).map(|held| held.head.number) {
                    copies.resumed.insert(work);
                }
                Ok(())
            }
            BatchAct::GoOn { item } => {
                let item = self.reached(copies, adds, item)?;
                let held = self.held_of(copies, item);
                let ends = held.map(|held| {
                    let decision = decide::decide(&held.flow.flow, &held.work.records);
                    owner::limit_ends(&held.work, &decision)
                });
                match ends.as_deref() {
                    None | Some([]) => {
                        let refusal = held
                            .and_then(|held| copies.limits.get(&held.head.number))
                            .and_then(|limit| limit.refusal(item, limit.released_by.clone()))
                            // default: no act of the batch removed a limit the work stood at, so it waits at none.
                            .unwrap_or(BatchRefused::OutOfReach(OutOfReach::NotAtLimit(item)));
                        return Err(refusal);
                    }
                    Some(_) if !self.driver.architect_answers() => {
                        return Err(BatchRefused::OutOfReach(OutOfReach::GoOnOff(item)));
                    }
                    Some(_) => {}
                }
                for end in ends.into_iter().flatten() {
                    let event = match end {
                        Ends::LetGo { cell } => Event::LetGo { cell },
                        Ends::GoOn { halt } => Event::Done {
                            halt,
                            result: engine::GO_ON.to_string(),
                        },
                        Ends::Answer { .. }
                        | Ends::ItemAnswer { .. }
                        | Ends::Write { .. }
                        | Ends::Resume
                        | Ends::ReleaseExchange { .. }
                        | Ends::Outside { .. } => continue,
                    };
                    self.happened(at, item, event, &with_why, copies)?;
                }
                Ok(())
            }
            BatchAct::Follow { item } => {
                let item = self.reached(copies, adds, item)?;
                let followed = Event::Followed {
                    added: false,
                    why: Some(self.why.to_string()),
                };
                self.happened(at, item, followed, &acted, copies)
            }
            BatchAct::Remark {
                item,
                question,
                version,
                text,
                reservation,
                awaits,
            } => {
                let item = self.reached(copies, adds, item)?;
                if let Some(awaits) = &awaits {
                    self.may_await(copies, awaits)?;
                    if reservation.is_some_and(Reservation::is_active) {
                        return Err(BatchRefused::OutOfReach(OutOfReach::AwaitsReserved));
                    }
                }
                if reservation.is_some_and(Reservation::is_active) && !self.driver.architect_answers() {
                    return Err(BatchRefused::OutOfReach(OutOfReach::ReservationAnswersOff));
                }
                let remarked = Event::Remarked {
                    question,
                    version,
                    text,
                    reservation,
                    awaits,
                };
                self.happened(at, item, remarked, &acted, copies)
            }
            BatchAct::Answer {
                item,
                question,
                version,
                option,
            } => {
                let item = self.reached(copies, adds, item)?;
                self.may_answer(copies, item, &question)?;
                let answer = Event::Answer {
                    question,
                    version,
                    option,
                    why: Some(self.why.to_string()),
                };
                self.happened(at, item, answer, &acted, copies)
            }
            BatchAct::Talk {
                item,
                to,
                after,
                text,
                wait,
            } => {
                if wait.is_some() && to != work::talk::Who::Owner {
                    return Err(BatchRefused::OutOfReach(OutOfReach::WaitNotForOwner));
                }
                let item = self.named(copies, adds, item)?;
                self.own(copies, item)?;
                // A wait explanation is not an answer. A page read can include messages
                // outside the supplied queue. Preserve out-of-range numbers for the
                // usual refusal by the engine.
                let after = if to == work::talk::Who::Owner
                    && self
                        .held_of(copies, item)
                        .is_some_and(|held| after <= work::talk::latest(&held.work))
                {
                    // Zero is the position before the first message.
                    self.owner_messages
                        .iter()
                        .filter(|l| wait.is_none() && l.item == item && l.number <= after)
                        .map(|l| l.number)
                        .fold(0, u64::max)
                } else {
                    after
                };
                let talked = Event::Talked {
                    to,
                    who: work::talk::Who::Architect,
                    after,
                    text,
                };
                self.happened(at, item, talked, &acted, copies)
            }
            BatchAct::Fyi { item, to, after, text } => {
                let item = self.named(copies, adds, item)?;
                self.own(copies, item)?;
                let told = Event::Fyi {
                    who: work::talk::Who::Architect,
                    to,
                    after,
                    text,
                };
                self.happened(at, item, told, &acted, copies)
            }
            BatchAct::AskItem { item, question } => {
                let item = self.named(copies, adds, item)?;
                self.own(copies, item)?;
                if question.controls_start() {
                    if self.at_architect(copies, item) {
                        return Err(BatchRefused::OutOfReach(OutOfReach::OnRoot(item)));
                    }
                    if !self.on_hold(copies, item) {
                        return Err(BatchRefused::OutOfReach(OutOfReach::NotOnHold(item)));
                    }
                }
                self.happened(at, item, Event::AskedInTalk { question }, &acted, copies)
            }
            BatchAct::WithdrawItemQuestion { item, message, reason } => {
                let item = self.named(copies, adds, item)?;
                self.own(copies, item)?;
                self.happened(at, item, Event::WithdrewInTalk { message, reason }, &acted, copies)
            }
            BatchAct::Tell {
                to: Hearer::Architect(project),
                words,
            } => self.tell(at, &project, &words, &acted, copies),
            BatchAct::Tell {
                to: Hearer::Overseer,
                words,
            } => {
                // Kept whether or not an overseer reads it: it stands among the overseer's messages until answered.
                copies.requests.push(words);
                Ok(())
            }
            BatchAct::PublishNotice(_) | BatchAct::WithdrawNotice(_) => {
                let latest = copies.notices.last().or(self.notice.as_ref());
                // default: the first notice event in a project has revision one.
                let revision = latest.map_or(1, |notice| notice.revision + 1);
                let text = match act {
                    BatchAct::PublishNotice(text) => Some(text),
                    BatchAct::WithdrawNotice(expected)
                        if latest.is_some_and(|notice| notice.revision == expected && notice.text.is_some()) =>
                    {
                        None
                    }
                    _ => return Err(BatchRefused::OutOfReach(OutOfReach::NoticeNotCurrent)),
                };
                copies.notices.push(store::ProjectNotice { revision, text });
                Ok(())
            }
            BatchAct::Observe(observing) => self.observe(observing, copies),
            // Whether the item is cancelled is judged by what the whole batch leaves, as the store judges it
            // ([`OnCopies::refused_by_what_it_leaves`]).
            // Any project's item takes one in, as nothing of the item is changed by it.
            BatchAct::TakeIn { observation, item } => {
                let item = self.named(copies, adds, item)?;
                if self.project_of(copies, item).is_none() {
                    return Err(BatchRefused::Failed(Failed::NoSuchItem(item)));
                }
                if self.at_architect(copies, item) {
                    return Err(BatchRefused::OutOfReach(OutOfReach::OnRoot(item)));
                }
                self.untaken(observation, copies)?;
                copies
                    .observations
                    .push((observation, ObservationChange::TakenIn(item)));
                copies.observation_acts.push(at);
                Ok(())
            }
            BatchAct::Delete { observation } => {
                self.untaken(observation, copies)?;
                copies.observations.push((observation, ObservationChange::Deleted));
                copies.observation_acts.push(at);
                Ok(())
            }
            BatchAct::ClosePull { pull, said } => self.close_pull(at, pull, said, copies),
        }
    }

    /// Whether the architect may answer the question of the item's work, with any option. The question the work's flow
    /// names for splitting its work (`split_question` of a cell) is answered always. Any other is answered only while
    /// the owner has switched on that the architects answer, and never where the flow's files say the owner alone
    /// answers it (`owner_only_questions`). A question the work does not have is left to the engine to refuse, as it
    /// refuses an answer to one.
    fn may_answer(&self, copies: &Copies, item: ItemNumber, question: &str) -> Result<(), BatchRefused> {
        let Some(held) = self.held_of(copies, item) else {
            return Ok(());
        };
        owner::architect_answer(&held.flow, &held.item, self.driver.architect_answers(), question).map_err(|why| {
            let question = question.to_string();
            BatchRefused::OutOfReach(match why {
                owner::AnswerRefusal::SwitchOff => OutOfReach::AnsweringOff(question),
                owner::AnswerRefusal::OwnersOnly => OutOfReach::OwnersOnly(question),
            })
        })
    }

    /// Tells the architect of the project the words: an entry of what other projects' architects said, in the words its
    /// record gives, written into each work of the project that keeps that record, as [`Driver::tell`] writes one.
    /// Refused where the project is the architect's own, or none of its works keeps the record.
    fn tell(
        &self,
        at: usize,
        project: &str,
        words: &str,
        acted: &Acted,
        copies: &mut Copies,
    ) -> Result<(), BatchRefused> {
        if project == self.project {
            return Err(BatchRefused::OutOfReach(OutOfReach::OwnProject));
        }
        let mut back = match copies.told.insert(project.to_string()) {
            true => (self.driver).waits_heard(project, &Awaits::Project(self.project.clone())),
            false => BTreeMap::new(),
        };
        let said = |declared: &flow::Block| {
            let places = [("project", self.project.as_str()), ("words", words)];
            fill(declared.writes.must(TEXT), &places)
        };
        let keeping = self.driver.keeping(project, ARCHITECTS, &said);
        if keeping.is_empty() {
            return Err(BatchRefused::OutOfReach(OutOfReach::NoArchitect(project.to_string())));
        }
        for (work, block, content) in keeping {
            let wrote = Event::Wrote {
                block,
                by: Outsider::Outside,
                content,
                matters: true,
                value: None,
            };
            // default: most works told take nothing with the words.
            let following = back.remove(&work).unwrap_or_default();
            self.happened_to(at, Target::Work(work), (wrote, following), acted, copies)?;
        }
        Ok(())
    }

    /// Adds the observation, reported by the architect's project, of the project it names or else of that project.
    /// Refused where its title has no words or a tag is none an observation may carry.
    fn observe(&self, observing: Observing, copies: &mut Copies) -> Result<(), BatchRefused> {
        if observing.title.trim().is_empty() {
            return Err(BatchRefused::Failed(Failed::BlankTitle));
        }
        if let Some(tag) = observing.tags.iter().find(|tag| changes::tag_fault(tag).is_some()) {
            return Err(BatchRefused::Failed(Failed::BadTag(tag.clone())));
        }
        // default: an observation that names no other project is of the architect's own.
        let project = observing.of.unwrap_or_else(|| self.project.clone());
        copies.observed.push(NewObservation {
            text: observing.text,
            title: Some(observing.title),
            tags: observing.tags,
            project,
            reported_by: self.project.clone(),
            engine_work: None,
        });
        Ok(())
    }

    /// Refused where the observation is no observation of the project the store holds and has not deleted, an item
    /// whose work is not cancelled took it in, or an earlier act of the batch changes it.
    fn untaken(&self, observation: u64, copies: &Copies) -> Result<(), BatchRefused> {
        if copies.observations.iter().any(|(number, _)| *number == observation) {
            return Err(BatchRefused::Twice(Twice::Observation(observation)));
        }
        match self.observations.get(&observation) {
            None => Err(BatchRefused::OutOfReach(OutOfReach::OtherObservation(observation))),
            Some(Some(item)) => Err(BatchRefused::OutOfReach(OutOfReach::TakenIn {
                observation,
                item: *item,
            })),
            Some(None) => Ok(()),
        }
    }

    /// Closes the pull request once the batch is kept, saying the words on it: the act at the place `at`. Refused where
    /// an earlier act of the batch closes it. Whether it is the pull request of a work that has not ended is judged by
    /// what the whole batch leaves ([`OnCopies::refused_by_what_it_leaves`]).
    fn close_pull(&self, at: usize, pull: u64, said: String, copies: &mut Copies) -> Result<(), BatchRefused> {
        if copies.closes.iter().any(|close| close.pull == pull) {
            return Err(BatchRefused::Twice(Twice::Pull(pull)));
        }
        copies.closes.push(PullClose { pull, said });
        copies.close_acts.push(at);
        Ok(())
    }

    /// The refusals of the acts made that what the whole batch leaves gives, whatever the order of the acts, as the
    /// store judges the batch's writes and the host closes its pull requests only once it is kept, each at its act and
    /// in the order of the acts: an observation taken into an item whose work the batch leaves cancelled, which would
    /// be lost with it; and a pull request closed that is the own pull request of a work of the project the batch
    /// leaves going, or the one the item of such a work continues, which the engine closes as the work ends.
    fn refused_by_what_it_leaves(&self, copies: &Copies) -> Vec<Refusal> {
        let mut refused = Vec::new();
        for (at, (_, change)) in copies.observation_acts.iter().zip(&copies.observations) {
            let ObservationChange::TakenIn(item) = change else {
                continue;
            };
            // Cancelled as the store reads it: cancelled, and not reopened since.
            let cancelled = (self.held_of(copies, *item)).is_some_and(|held| held.work.records.cancelled().is_some());
            if cancelled {
                refused.push(Refusal {
                    at: Some(*at),
                    why: BatchRefused::OutOfReach(OutOfReach::Cancelled(*item)),
                });
            }
        }
        for (at, close) in copies.close_acts.iter().zip(&copies.closes) {
            if let Some(item) = self.pull_of_work(copies, close.pull) {
                refused.push(Refusal {
                    at: Some(*at),
                    why: BatchRefused::OutOfReach(OutOfReach::PullOfWork { pull: close.pull, item }),
                });
            }
        }
        refused.sort_by_key(|refusal| refusal.at);
        refused
    }

    /// The item of the project whose work, as the whole batch leaves it, has not ended and has the pull request as its
    /// own, or whose item continues it; none where there is no such item.
    fn pull_of_work(&self, copies: &Copies, pull: u64) -> Option<ItemNumber> {
        // Only a work that has not ended has a pull request that is its own still.
        let works = (self.driver.works.unsettled_numbered())
            // default: a work no act of the batch reached is as the driver holds it.
            .map(|(number, held)| copies.works.get(number).unwrap_or(held))
            .chain(copies.added.iter().map(|new| &new.held));
        for held in works {
            // An item changed by an act of the batch is as the acts leave it, what it continues among it.
            let item = match copies.planned.as_ref().and_then(|planned| planned.get(&held.head.item)) {
                Some(planned) => &planned.item,
                None => &held.item,
            };
            let ours = item.project.as_deref() == Some(self.project.as_str());
            let ended = matches!(held.standing, Standing::Ended(_));
            let its = (held.work.pulls.iter()).any(|pulled| pulled.number == pull)
                || item.continues == Some(Continues::Pull(pull));
            if ours && !ended && its {
                return Some(held.head.item);
            }
        }
        None
    }

    /// Whether the item is on a hold of its own as the acts so far leave it: the hold the store has, one an earlier act
    /// of the batch puts on or lifts, or the none an item the batch adds starts with. The batch's planned items hold
    /// what each change leaves; before any act changed an item, the item's work copy has the stored hold.
    fn on_hold(&self, copies: &Copies, item: ItemNumber) -> bool {
        match copies.planned.as_ref().and_then(|planned| planned.get(&item)) {
            Some(planned) => planned.item.hold.is_some(),
            None => self.held_of(copies, item).is_some_and(|held| held.item.hold.is_some()),
        }
    }

    /// Refused where the project's host does not say the pull request is merged into the project's main. No pull
    /// request has the number 0, which the change refuses in its own words.
    fn said_merged(&self, pull: u64) -> Result<(), BatchRefused> {
        let why = match self.pulls.get(&pull) {
            _ if pull == 0 => return Ok(()),
            Some(Ok(())) => return Ok(()),
            Some(Err(why)) => why.clone(),
            None => "the host was not asked".to_string(),
        };
        Err(BatchRefused::OutOfReach(OutOfReach::Unmerged { pull, why }))
    }

    /// Refuses to lift the engine's pause while the owner has not switched on that the architects answer: the owner
    /// alone lets such a work on then.
    fn not_held(&self, copies: &Copies, item: ItemNumber) -> Result<(), BatchRefused> {
        let held = (self.held_of(copies, item)).is_some_and(|held| decide::engine_hold(&held.work.records).is_some());
        match held && !self.driver.architect_answers() {
            true => Err(BatchRefused::OutOfReach(OutOfReach::HeldByEngine(item))),
            false => Ok(()),
        }
    }

    /// Refused where the item's work is paused for a round the provider's safety check refused ([`Work::paused_for_safety`]):
    /// the same content would be sent again to the same service, so the owner or the overseer lets it on.
    fn not_safety_held(&self, copies: &Copies, item: ItemNumber) -> Result<(), BatchRefused> {
        match self
            .held_of(copies, item)
            .is_some_and(|held| held.work.paused_for_safety())
        {
            true => Err(BatchRefused::OutOfReach(OutOfReach::SafetyHold(item))),
            false => Ok(()),
        }
    }

    /// The item an act names, `adds` adds of the batch being before it: one the driver holds, as the act gives it, or
    /// the one an earlier add made, which is refused where that add was.
    fn named(&self, copies: &Copies, adds: usize, named: Named) -> Result<ItemNumber, BatchRefused> {
        match named {
            Named::Item(item) => Ok(item),
            Named::Added(k) if k >= adds => Err(BatchRefused::OutOfReach(OutOfReach::NoSuchAdd(k))),
            Named::Added(k) => {
                let item = ItemNumber(self.next.0.0 + k as u64);
                match copies.new_of(item) {
                    Some(_) => Ok(item),
                    None => Err(BatchRefused::OutOfReach(OutOfReach::AddRefused(k))),
                }
            }
        }
    }

    /// The project of the item, none of one of no project; none at all where there is no such item.
    fn project_of<'c>(&'c self, copies: &'c Copies, item: ItemNumber) -> Option<Option<&'c str>> {
        if let Some(new) = copies.new_of(item) {
            return Some(new.first.project.as_deref());
        }
        let work = self.driver.of_item.get(&item)?;
        let held = self.driver.works.get(work)?;
        Some(held.item.project.as_deref())
    }

    /// Refused where there is no such item, or it is of another project or of none, or the records of its work cannot be
    /// read, by which an act on it is judged.
    fn own(&self, copies: &Copies, item: ItemNumber) -> Result<(), BatchRefused> {
        match self.project_of(copies, item) {
            None => Err(BatchRefused::Failed(Failed::NoSuchItem(item))),
            Some(Some(project)) if project == self.project => self.readable(item),
            Some(_) => Err(BatchRefused::OutOfReach(OutOfReach::OtherProject(item))),
        }
    }

    /// Refused where the records of the item's work cannot be read.
    fn readable(&self, item: ItemNumber) -> Result<(), BatchRefused> {
        match self.driver.of_item.get(&item) {
            Some(work) => self.driver.make_whole(*work).map_err(BatchRefused::Failed),
            None => Ok(()),
        }
    }

    /// Whether the act would change the architect itself.
    fn at_architect(&self, copies: &Copies, item: ItemNumber) -> bool {
        copies.new_of(item).is_none()
            && (self.driver.of_item.get(&item))
                .and_then(|work| self.driver.works.get(work))
                .is_some_and(|held| held.on.architect())
    }

    /// The item an act on it names, which the act reaches: of the project's, and not standing at a root.
    fn reached(&self, copies: &Copies, adds: usize, named: Named) -> Result<ItemNumber, BatchRefused> {
        let item = self.named(copies, adds, named)?;
        self.own(copies, item)?;
        if self.at_architect(copies, item) {
            return Err(BatchRefused::OutOfReach(OutOfReach::OnRoot(item)));
        }
        Ok(item)
    }

    fn controls<'c>(&'c self, copies: &'c Copies, item: ItemNumber) -> Result<&'c Held, BatchRefused> {
        if !self.driver.architect_answers() {
            return Err(BatchRefused::OutOfReach(OutOfReach::ControlsOff(item)));
        }
        self.held_of(copies, item)
            .ok_or(BatchRefused::Failed(Failed::NoSuchItem(item)))
    }

    fn check_merge_hold(&self, copies: &Copies, item: ItemNumber, holds: bool) -> Result<(), BatchRefused> {
        let held = self.controls(copies, item)?;
        let records = &held.work.records;
        if held.work.merge_may_have_landed()
            || crate::mq::reserved(held)
            || (!crate::mq::batches(&held.flow, &held.work)
                && held
                    .flow
                    .cells
                    .iter()
                    .filter(|cell| cell.act.as_deref() == Some("check"))
                    .any(|cell| {
                        records
                            .started
                            .iter()
                            .any(|run| run.cell == cell.id && records.rounds_of(run.run).0 > 0)
                    }))
        {
            return Err(BatchRefused::OutOfReach(OutOfReach::MergeCheckStarted(item)));
        }
        let staged = copies.changes.iter().rev().find_map(|(changed, change)| match change {
            ItemChange::HoldsBeforeMerge(holds) if *changed == item => Some(*holds),
            _ => None,
        });
        if !holds && staged.is_none() && held.item.holds_before_merge && !held.item.architect_holds_before_merge() {
            return Err(BatchRefused::OutOfReach(OutOfReach::HoldSetBySomeoneElse(item)));
        }
        Ok(())
    }

    /// The item's work as the acts so far leave it.
    fn held_of<'c>(&'c self, copies: &'c Copies, item: ItemNumber) -> Option<&'c Held> {
        if let Some(new) = copies.new_of(item) {
            return Some(&new.held);
        }
        let work = self.driver.of_item.get(&item)?;
        copies.works.get(work).or_else(|| self.driver.whole(*work))
    }

    /// The items as changes of them are judged, as the acts so far leave them: what the acts changed of an item and its
    /// work's end is as they left it, and whether its work merges as a run finishes is read from the work's copy, where
    /// an earlier act of the batch that let the work on begins, once the batch is kept, a run of a cell that ends it. A
    /// work the batch adds begins nothing before the batch is kept, so a later act of the batch may add an item under
    /// it, as under a deliver item made of nothing yet.
    fn planned(&self, copies: &Copies) -> BTreeMap<ItemNumber, Planned> {
        // default: before any act changed an item, the items are judged as the driver holds them.
        let mut planned = copies.planned.clone().unwrap_or_else(|| self.driver.planned());
        let works =
            (copies.works.values()).map(|held| (held, Some(self.driver.room(Some(held.head.number), false, self.now))));
        let added = (copies.added.iter()).map(|new| (&new.held, None));
        for (held, room) in works.chain(added) {
            if let Some(item) = planned.get_mut(&held.item.number) {
                let begins = room.is_some_and(|room| Self::begins_merge(held, room));
                item.reserved = crate::mq::in_landing(held);
                item.merging = changes::merging(&held.flow, &held.work) || begins || item.reserved;
                item.merge_under_way = changes::merge_under_way(&held.flow, &held.work);
                item.merge_may_have_landed = held.work.merge_may_have_landed() || crate::mq::reserved(held);
            }
        }
        planned
    }

    /// Whether the work, as the acts so far leave it, would begin a run of a cell that ends it as the batch is kept:
    /// the cell its records say runs next ends it. No round begins within the batch, so an item added under it is
    /// refused as it is when that run is open outside a batch ([`changes::merging`]).
    fn begins_merge(held: &Held, room: Room) -> bool {
        let decision = decide::decide_in(&held.flow.flow, &held.work.records, room);
        owner::would_begin(&decision, None).is_some_and(|cell| held.flow.flow.ending().contains(cell))
    }

    /// Takes one thing that happened to the item's work, on a copy of it, as the acts so far leave it: in a room that
    /// gives no slot, so that what may begin begins once the batch is kept, in the engine's order. Refused, the copies
    /// are left as they were.
    fn happened(
        &self,
        at: usize,
        item: ItemNumber,
        event: Event,
        acted: &Acted,
        copies: &mut Copies,
    ) -> Result<(), BatchRefused> {
        let target = match copies.added.iter().position(|new| new.held.head.item == item) {
            Some(k) => Target::Added(k),
            None => {
                Target::Work(*(self.driver.of_item.get(&item)).ok_or(BatchRefused::Failed(Failed::NoSuchItem(item)))?)
            }
        };
        self.happened_to(at, target, (event, Vec::new()), acted, copies)
    }

    /// Takes one thing that happened to the work, on a copy of it, as [`OnCopies::happened`] takes it.
    fn happened_to(
        &self,
        at: usize,
        target: Target,
        (event, following): (Event, Vec<Event>),
        acted: &Acted,
        copies: &mut Copies,
    ) -> Result<(), BatchRefused> {
        let driver = self.driver;
        let (room, held) = match target {
            Target::Added(k) => (
                Room {
                    slot: false,
                    turn: None,
                    check: None,
                },
                &mut copies.added[k].held,
            ),
            Target::Work(work) => {
                let room = driver.room(Some(work), false, self.now);
                (
                    room,
                    copies.works.entry(work).or_insert_with(|| driver.works[&work].clone()),
                )
            }
        };
        let mut trial = held.clone();
        let reopened = matches!(event, Event::Reopened { .. });
        let remarks = trial.work.remarks.len();
        driver
            .move_for_reopen(&mut trial, &event, self.now)
            .map_err(BatchRefused::Failed)?;
        // The block of what the work waits for says first what the batch so far leaves its item to wait for, so that
        // the thing that happens is taken as the work will stand once the batch is kept.
        let mut effects = Vec::new();
        let mut apply = |trial: &mut Held, event, following, acted| -> Result<(), Refused> {
            let did = on_copy(trial, driver.policy.as_ref(), self.now, (event, following), room, acted)?;
            effects.extend(did);
            Ok(())
        };
        let failed = |trial: &Held, refused| BatchRefused::Failed(Failed::refused(&trial.flow, refused));
        let limit = copies.limits.get_mut(&trial.head.number);
        let at_initial_limit = |trial: &Held| limit.as_ref().is_some_and(|limit| limit.still_at_limit(trial));
        let before = at_initial_limit(&trial);
        let after_block = if let Some(block) = block_now(driver, copies.planned.as_ref(), &trial) {
            apply(&mut trial, block, Vec::new(), None).map_err(|refused| failed(&trial, refused))?;
            Some(at_initial_limit(&trial))
        } else {
            None
        };
        if let Err(refused) = apply(&mut trial, event, following, Some(acted)) {
            // The act may have selected a cell limit before the pending dependency write removed it. The
            // write supplies the reason for the refusal, and the trial is still discarded.
            if before
                && after_block == Some(false)
                && let Some(limit) = limit
                && let Refused::NotAtItsLimit(cell) = &refused
                && *cell == limit.cell
                && let Some(why) = limit.refusal(trial.head.item, limit.dependency_positions())
            {
                return Err(why);
            }
            return Err(failed(&trial, refused));
        }
        let after = at_initial_limit(&trial);
        if let Some(limit) = limit {
            limit.happened(at, before, after_block, after);
        }
        if reopened && trial.standing == Standing::Going {
            copies.marks.reopened(trial.item.number, &trial.work);
        } else {
            for remark in trial.work.remarks.after(remarks) {
                copies.marks.remarked(trial.item.number, remark);
            }
        }
        *held = trial;
        let todos: Vec<Todo> = effects.into_iter().map(|effect| held.todo(effect)).collect();
        copies.effects.extend(todos);
        Ok(())
    }

    /// Puts the layer of an item, what it depends on that has not ended, in the order the act names, as the acts so far
    /// leave it: refused, with the items it leaves out or names wrongly, where the order is not the layer's, and else
    /// made as the moves of an item that [`changes::order_layer`] gives, each judged as an order of one item is.
    fn order_layer(
        &self,
        at: usize,
        adds: usize,
        item: ItemNumber,
        wanted: Vec<Named>,
        acted: &Acted,
        copies: &mut Copies,
    ) -> Result<(), BatchRefused> {
        let wanted = (wanted.into_iter())
            .map(|named| self.named(copies, adds, named))
            .collect::<Result<Vec<_>, _>>()?;
        let moves = changes::order_layer(&self.planned(copies), item, &wanted).map_err(|why| {
            BatchRefused::Failed(Failed::NotChanged {
                asked: 1,
                refused: vec![NotMade { at: 0, item, why }],
            })
        })?;
        for change in moves {
            self.change(at, item, Asked::Item(change), acted, copies)?;
        }
        Ok(())
    }

    /// Makes one change of an item, judged against what the acts so far leave: a change of the item itself is kept as
    /// the item's, and a cancel, an end outside the engine or a reopen happens to its work, for the batch's reason. A
    /// change that leaves the item as it is makes nothing.
    fn change(
        &self,
        at: usize,
        item: ItemNumber,
        asked: Asked,
        acted: &Acted,
        copies: &mut Copies,
    ) -> Result<(), BatchRefused> {
        let mut planned = self.planned(copies);
        let changed = changes::take(&mut planned, item, &asked).map_err(|why| {
            BatchRefused::Failed(Failed::NotChanged {
                asked: 1,
                refused: vec![NotMade { at: 0, item, why }],
            })
        })?;
        if !changed {
            return Ok(());
        }
        // The item's work: the one the driver holds, or the one an add of the batch makes.
        let work = match copies.new_of(item) {
            Some(new) => new.held.head.number,
            None => *(self.driver.of_item.get(&item)).ok_or(BatchRefused::Failed(Failed::NoSuchItem(item)))?,
        };
        let why = Some(self.why.to_string());
        let (event, end) = match asked {
            Asked::Item(change) => {
                if matches!(change, ItemChange::DependsOn(_) | ItemChange::NoLongerDependsOn(_)) {
                    copies.dependencies.insert(work);
                }
                copies.leaves.push(Leave::Change(item, change.clone()));
                copies.changes.push((item, change));
                copies.set_plan(at, self.driver, planned);
                return Ok(());
            }
            Asked::Cancel => (Event::Cancelled { why }, Some(End::Cancelled)),
            Asked::MergedOutside(pull) => (Event::MergedOutside { pull, why }, Some(End::MergedOutside)),
            Asked::Reopen => (
                Event::Reopened {
                    why: self.why.to_string(),
                },
                None,
            ),
        };
        self.happened(at, item, event, acted, copies)?;
        if end.is_some()
            && let Some(ended_at) = self.held_of(copies, item).and_then(|held| held.ended_at)
        {
            copies.effects.extend(
                self.driver
                    .remember_awaited_end(self.now, item, ended_at, &copies.marks, &mut copies.works)
                    .map_err(BatchRefused::Failed)?,
            );
        }
        copies.leaves.push(Leave::Ended(item, end));
        copies.touched.insert(item);
        copies.dependencies.insert(work);
        copies.set_plan(at, self.driver, planned);
        Ok(())
    }

    /// Makes an add of the batch, the `k`th, counted from 0: the item, of the project's, with its work as its first
    /// entries leave it, paused, as the driver adds an item on its own ([`Driver::add`]); each item it stands under
    /// comes to depend on it, judged as a change of that item to would be. Refused as an item added on its own is, and
    /// where it would be added on a flow whose items stand at a root or under an item of another project.
    fn add(&self, at: usize, k: usize, adding: Adding, acted: &Acted, copies: &mut Copies) -> Result<(), BatchRefused> {
        let failed = BatchRefused::Failed;
        let driver = self.driver;
        let item = ItemNumber(self.next.0.0 + k as u64);
        let work = WorkNumber(self.next.1.0 + k as u64);
        let mut under = Vec::with_capacity(adding.under.len());
        for parent in &adding.under {
            let parent = self.named(copies, k, *parent)?;
            self.own(copies, parent)?;
            under.push(parent);
        }
        if adding.title.trim().is_empty() {
            return Err(failed(Failed::BlankTitle));
        }
        if let Some(tag) = adding.tags.iter().find(|tag| changes::tag_fault(tag).is_some()) {
            return Err(failed(Failed::BadTag(tag.clone())));
        }
        let Some(installed) = driver.flows.get(&adding.flow) else {
            return Err(failed(Failed::NoSuchFlow(adding.flow)));
        };
        let flow = installed.flow.clone();
        if flow.root.is_some() {
            return Err(BatchRefused::OutOfReach(OutOfReach::RootFlow(adding.flow)));
        }
        if let Some(continues) = &adding.continues {
            if changes::continues_fault(continues).is_some() {
                return Err(failed(Failed::BadContinues(continues.clone())));
            }
            if !changes::starts(&flow) {
                return Err(failed(Failed::NoStart(adding.flow)));
            }
        }
        if under.is_empty() {
            return Err(failed(Failed::NoPlace(Placing::Nowhere)));
        }
        under.sort();
        under.dedup();
        let mut tags = adding.tags;
        tags.sort();
        tags.dedup();
        let mut kept = Work::default();
        kept.added_on(installed.version.clone());
        // The follow and the texts written for it are kept with who did them; the blocks of what it waits for and of
        // whether it runs are the engine's. Whether it runs is first read from the items it stands under as the driver
        // holds them, and is made right once the batch is kept, with every act of it.
        let mut first = Vec::new();
        if adding.follow {
            first.push((Event::Followed { added: true, why: None }, true));
        }
        first.extend(driver.block(&flow, &[], &kept).into_iter().map(|event| (event, false)));
        let standing = driver.standing_under(Some(&self.project), &under);
        first.extend(crate::running::block_running(&flow, &standing, &kept).map(|event| (event, false)));
        first.extend(adding.writes.into_iter().map(|write| {
            let wrote = Event::Wrote {
                block: write.block,
                by: Outsider::Person,
                content: write.content,
                matters: true,
                value: write.value,
            };
            (wrote, true)
        }));
        // Nothing of it begins as it is added, an act of the engine's no more than an agent's round: it is looked at in
        // a room that gives no slot, with every round held, as each act of the batch is ([`on_copy`]), and is looked at
        // again once the batch is kept, with every act of it. A deliver item added before the items it is made of in
        // the same batch so waits for them, and is not delivered made of nothing.
        let room = Room {
            slot: false,
            turn: None,
            check: None,
        };
        let gate = Gate::Every;
        let mut effects = Vec::new();
        for (event, by_person) in first.into_iter().chain([(Event::Look, false)]) {
            let before = kept.tick();
            let did = engine::handle_held(&flow, &mut kept, driver.taken_at(self.now), event, room, gate)
                .map_err(|refused| failed(Failed::refused(&flow, refused)))?;
            effects.extend(did);
            if by_person {
                crate::stamp(&mut kept, before, Some(acted));
            }
        }
        crate::stamp_added(&mut kept, acted);
        let first = First {
            title: adding.title,
            level: Some(adding.level),
            project: Some(self.project.clone()),
            depends_on: Vec::new(),
            tags,
            continues: adding.continues,
        };
        let head = WorkHead {
            number: work,
            item,
            flow: adding.flow.clone(),
            added: self.now,
        };
        let mut held = Held::new(
            head,
            Item::new(item, self.now, first.clone(), Vec::new()),
            flow.clone(),
            installed.on(),
            Vec::new(),
            kept,
            (driver.policy.as_ref(), Some(driver.launched.id)),
        )
        .map_err(|refused| failed(Failed::refused(&flow, refused)))?;
        held.applied = driver.applied;
        // Each item it stands under comes to depend on it, as a change of that item to would be judged.
        let mut planned = self.planned(copies);
        planned.insert(
            item,
            Planned {
                item: held.item.clone(),
                merging: false,
                reserved: false,
                merge_under_way: false,
                merge_may_have_landed: false,
                ended: None,
                letting_go: false,
                placed: false,
                starts: changes::starts(&flow),
                root_level: changes::root_level(&flow, driver.root_level.as_deref()),
                main_dependent: None,
            },
        );
        for parent in &under {
            let depends = Asked::Item(ItemChange::DependsOn(item));
            changes::take(&mut planned, *parent, &depends).map_err(|why| {
                failed(Failed::NotChanged {
                    asked: 1,
                    refused: vec![NotMade {
                        at: 0,
                        item: *parent,
                        why,
                    }],
                })
            })?;
        }
        let todos: Vec<Todo> = effects.into_iter().map(|effect| held.todo(effect)).collect();
        copies.set_plan(at, self.driver, planned);
        copies.effects.extend(todos);
        copies.leaves.push(Leave::Add {
            item: Box::new(held.item.clone()),
            under: under.clone(),
        });
        copies.added.push(New {
            first,
            flow: adding.flow,
            under,
            held,
        });
        Ok(())
    }

    /// What the whole batch leaves of the items, judged as what one act leaves is ([`Driver::change`]): each item it
    /// leaves with more open children than the warning, or why it is refused.
    fn what_it_leaves(&self, leaves: &[Leave]) -> Result<Vec<Crowded>, Failed> {
        self.driver
            .held_to_what_it_leaves((None, false), |items, ended, chosen| {
                self.leave(leaves, items, ended, chosen);
            })
    }

    /// Takes the steps of what the batch leaves, in the order made, into the items, how each item's work has ended and
    /// the main dependencies chosen, each of the main dependency of an item by the item that depends on it.
    fn leave(
        &self,
        leaves: &[Leave],
        items: &mut Vec<Item>,
        ended: &mut BTreeMap<ItemNumber, Option<End>>,
        chosen: &mut Vec<(ItemNumber, ItemNumber)>,
    ) {
        let change = |what: ItemChange, why: &str| Change {
            at: self.now,
            what,
            why: Some(why.to_string()),
            by: Some(self.by.clone()),
        };
        let place = |items: &[Item], number: ItemNumber| items.iter().position(|item| item.number == number);
        for leave in leaves {
            match leave {
                Leave::Add { item, under } => {
                    items.push(Item::clone(item));
                    ended.insert(item.number, None);
                    for parent in under {
                        if let Some(at) = place(items.as_slice(), *parent) {
                            items[at].changed(change(ItemChange::DependsOn(item.number), ADDED_UNDER));
                        }
                    }
                }
                Leave::Change(item, what) => {
                    if let ItemChange::Main(on) = what {
                        chosen.push((*on, *item));
                    }
                    if let Some(at) = place(items.as_slice(), *item) {
                        items[at].changed(change(what.clone(), self.why));
                    }
                }
                Leave::Ended(item, end) => {
                    ended.insert(*item, *end);
                }
            }
        }
    }

    /// The refusals of what the whole batch leaves for each item of another project, or of none, that it would draw
    /// under an item of the project: the item's main dependency, as the store chooses it from what the batch leaves
    /// ([`store::settled`]), made that of an item of the project, where it was no such item's before. The store takes a
    /// dependent of another project as the main one of an item only where no item of the item's own project depends on
    /// it, as a project's root: depending on such an item is refused. An item that an item of its own project depends
    /// on, cancelled or not, stays under that one.
    fn drawn_under(&self, leaves: &[Leave]) -> Vec<Refusal> {
        let driver = self.driver;
        let mut items: Vec<Item> = driver.works.every().map(|held| held.item.clone()).collect();
        let (mut ended, mut chosen) = (driver.ends(), Vec::new());
        self.leave(leaves, &mut items, &mut ended, &mut chosen);
        let cancelled = changes::cancelled(&ended, &driver.cancelled_unended());
        let mut wanted = driver.mains.clone();
        wanted.extend(chosen.iter().copied());
        let mains = store::settled(&items, &cancelled, &wanted, &chosen);
        let ours: BTreeSet<ItemNumber> = (items.iter())
            .filter(|item| item.project.as_deref() == Some(self.project.as_str()))
            .map(|item| item.number)
            .collect();
        (mains.iter())
            .filter(|(of, main)| !ours.contains(*of) && ours.contains(*main))
            .filter(|(of, _)| driver.mains.get(*of).is_none_or(|before| !ours.contains(before)))
            .map(|(of, main)| Refusal {
                at: None,
                why: BatchRefused::OutOfReach(OutOfReach::DrawnUnder {
                    item: *of,
                    under: *main,
                }),
            })
            .collect()
    }
}

#[cfg(test)]
mod insert_tests {
    use std::sync::Arc;

    use super::*;

    struct LostText;

    impl work::TextSource for LostText {
        fn read(&self, _: &work::TextKey) -> Result<Arc<str>, String> {
            Err("the stored text cannot be read".into())
        }
    }

    #[test]
    fn an_insert_refuses_an_absent_version_and_unreadable_current_text() {
        let mut work = Work::default();
        let block = BlockId::from("request");
        assert_eq!(
            insert_in(&work, &block, 1, 1, "new"),
            Err(OutOfReach::InsertMissing(block.clone()))
        );
        let at = work.tick();
        work.records.push_written(decide::Written {
            block: block.clone(),
            at,
            by: Outsider::Person,
            matters: true,
            value: None,
            empty: false,
            said_to: None,
            exchange: None,
        });
        let key = work::TextKey::Version {
            work: 1,
            block: block.clone(),
            at,
        };
        work.contents
            .insert((block.clone(), at), work::Text::stored(key, 10, Arc::new(LostText)));
        assert_eq!(
            insert_in(&work, &block, 1, 1, "new"),
            Err(OutOfReach::InsertUnreadable(block.clone()))
        );
        assert_eq!(work.records.next_number(&block), 2);
    }
}
