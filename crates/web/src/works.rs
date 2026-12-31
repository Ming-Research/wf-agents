//! The items and the works as the pages read them: their own types, named for what the owner reads, made from what
//! the driver holds, and read back by the command line. The page uses the driver's hold for a work it stopped, and
//! the walk's view of the records otherwise. `client/src/works-api.ts` gives the same types to the pages, field for field.
//!
//! The pages are given a work's history without the content of what was written: each write says how long its
//! content is, and the content of a version, of what a round handed in and of a call's result is asked for by itself,
//! when the owner opens it.
//!
//! A version of a datum is given and taken by its number among the datum's versions, the first being 1 (decision
//! a-version-is-numbered-within-its-datum); the place of the entry that wrote it, which the engine orders what
//! happened by, is given only to order it among the steps, and never names it.
//!
//! - [`Items`]: every item with its work in brief, for the item graph and the list of works.
//! - [`WorkPage`]: one work, as it is now and step by step from its start.
//! - [`RoundPage`], [`VersionPage`], [`HaltPage`]: the content the history leaves out.
//! - [`ToldPage`]: what a round was told and what came back of it, as its carrier kept them.
//! - [`SystemPage`]: the system prompt a line's session began with, as its carrier kept it.
//! - [`DoingPage`], [`Done`]: what the agent of a round did, as its carrier keeps it as it comes.
//! - [`ChangesPage`], [`DiffPage`]: what a work changed, as git in its project's repository says.
//! - [`Act`], [`NewItem`]: what the owner does on the pages.
//! - [`Engine`], [`EngineAct`]: the engine as a whole, the slots of each project ([`ProjectSlots`]), the works paused
//!   together and whether the sessions of works that wait are kept warm, and what the owner does to it.
//!
//! A work whose records name what it does not hold, which the engine never writes, is not shown as something it is
//! not: making its view gives [`Broken`], saying what is missing.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use context::Author;
use decide::run::{Failure as FailureOf, Limit as LimitOf, Recorded, Unmet as UnmetOf};
use decide::{
    BlockId, Cause as CauseOf, CellId, Condition as Applies, Decision, End, HaltId, Holder, Maker as MakerOf,
    Pauser as PauserOf, Records, RunId, Seq, Unrun as UnrunOf, VersionView, View, Waited as WaitedOf, Who,
};
use driver::history::{ByAPerson, Tally};
use driver::{Along, Driver, FaultHold, Kept, Under, Until as UntilOf};
use flow::Kind;
use serde::{Deserialize, Serialize};
use service::{Levels, Projects};
use store::{ItemNumber, WorkNumber};
use work::{
    Ask as AskOf, Back as BackOf, Fill as FillOf, Given as GivenOf, Halt as HaltOf, Stretch, Time, Went, Why, Work,
};

use crate::ended::Shown;
use crate::view::{Flow, OutlineView};

/// Every item, in the order of their numbers, each with its work.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Items {
    pub items: Vec<Item>,
    /// A wait every work shares, where one stands: no agent's round of any work begins.
    pub outage: Option<Outage>,
}

/// What waits on the owner in one project, from the one list the page counts (principle one-count-of-what-waits): each
/// wait of the works of the project's items, by item in the order of their numbers and, within a work, in the order it
/// waits for them. The Console counts a project's by the same rule, the waits of the project's works
/// (`client/src/console/index.tsx`, `waitingCount`).
pub struct OwnerWaits<'a> {
    pub works: Vec<(&'a Item, &'a Wait)>,
}

/// What waits on the owner in the project, from these items ([`OwnerWaits`]); of the items of no project where
/// `project` is none.
pub fn waiting_on_owner<'a>(items: &'a [Item], project: Option<&str>) -> OwnerWaits<'a> {
    let mut works: Vec<(&Item, &Wait)> = (items.iter())
        .filter(|item| item.project.as_deref() == project)
        .flat_map(|item| item.work.waits.iter().map(move |wait| (item, wait)))
        .collect();
    works.sort_by_key(|(item, _)| item.number);
    OwnerWaits { works }
}

/// A wait every work shares: a round of an agent failed for a cause outside every work, and no agent's round of any
/// work begins while it holds; the engine checks the outside by itself meanwhile.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Outage {
    /// The service whose rounds it holds: the agents', or the host's the acts reach.
    pub service: Service,
    /// The kind of the cause the latest round that failed so met: the usage limit, a command line that cannot run, no
    /// network, or a service that does not serve.
    pub failure: Failure,
    /// Why that round failed, as what carried it out said.
    pub why: String,
    /// That round: of this work, this run, this number.
    pub work: u64,
    pub run: u64,
    pub round: usize,
    /// Since when what the rounds need is down: when the first round that failed so in the wait ended.
    pub since: u64,
    /// The latest check of the outside in the wait, where one was taken.
    pub checked: Option<Checked>,
    /// When the rounds it holds may begin again.
    pub until: Until,
    /// Whether it holds rounds now: once a check found the outside well, or a look reached the acts' host, it stands
    /// until a round that began after the latest that failed so comes back, and holds every other round while that one,
    /// which goes first, is under way.
    pub holds: bool,
    /// The work whose round goes first, while it is under way and the wait holds the others for it.
    #[serde(default)]
    pub first: Option<u64>,
    /// Whether the owner has let the engine move to another account at a usage limit and some other account may yet be
    /// moved to in this wait: then the wait ends when the engine moves as well as when the limit resets.
    #[serde(default)]
    pub may_move: bool,
    /// Whether the limit that holds the rounds is the usage limit of the account the owner or the engine has left, and
    /// the account now in use has not been checked: the check is due at once, and every work goes on once it finds the
    /// account well.
    #[serde(default)]
    pub unchecked: bool,
    /// The account the latest round that failed so ran under: whose usage limit it is, where the cause is one.
    #[serde(default)]
    pub account: Option<String>,
    /// Whether it is an account's own wait, which holds the rounds of the items pinned to that account alone.
    #[serde(default)]
    pub own: bool,
    /// When the usage limit resets, as the later of the round that met it and the latest check said, where either
    /// said so.
    #[serde(default)]
    pub resets: Option<u64>,
    /// The windows of the account's usage that its service refuses calls in, where the engine has read them.
    #[serde(default)]
    pub windows: Vec<String>,
}

/// The latest check of the outside of the agents' rounds in a wait: when, how many were taken in the wait, and what it
/// found.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Checked {
    pub at: u64,
    pub taken: u32,
    pub found: Found,
    /// The account the latest check was taken under.
    #[serde(default)]
    pub account: Option<String>,
}

/// What a check of the outside found: everything well, or what is down, as a failed round's kind of cause, and why.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum Found {
    Well,
    Down { failure: Failure, why: String },
}

/// A service the works reach, each with its wait.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Service {
    /// The agents' service.
    Agents,
    /// The host of the project's repository, as the engine's acts reach it.
    Host,
}

/// When the rounds a wait holds may begin again.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum Until {
    /// Once a check of the outside of the agents' rounds, which the engine takes at this time, finds it well: at a
    /// usage limit whose reset was said, at the reset.
    Checked { at: u64 },
    /// Now: the check taken at this time found the outside well, and one round goes first.
    Well { at: u64 },
    /// Every act, once a look at the host, taken every half minute from this time, reaches it.
    Looked { at: u64 },
}

/// The kind of cause of a round that failed, as what carried it out told it apart.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Failure {
    /// In passing: tried again after a wait.
    Passing,
    /// The host only kept the engine's act from running for now: waited out, counted as no failure.
    Held,
    /// What came back could not be read: sent back.
    Unreadable,
    /// The service's safety check flagged it: the work is paused, and its line begins a new session.
    Flagged,
    /// The run guard stopped it, its context past what its cell's history explained: tried again in a new session of
    /// its line. Only records from before the guard was removed hold it.
    Guarded,
    /// The account's usage limit.
    UsageLimit,
    /// The agents' command line cannot run.
    CannotRun,
    /// The network cannot be reached.
    Offline,
    /// The agents' service is down, overloaded, throttling the account's requests or not answering in time.
    Unavailable,
    /// The prompt is too long for the model.
    PromptTooLong,
    /// The service has no model of the name the round's level gives.
    NoModel,
    /// The owner or the overseer ended the round while its agent was at work.
    Ended,
    /// A cause no kind tells apart.
    Other,
}

/// An item: a thing to be done.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Item {
    pub number: u64,
    pub title: String,
    /// The level it was given as it was added, which chooses what its agents' rounds run on; none for an item added
    /// before items had levels, whose rounds run at the default level.
    pub level: Option<String>,
    /// The project it belongs to, by the name the installation's settings give it, whose repository its works run in;
    /// none for an item added before items had projects.
    pub project: Option<String>,
    /// When it was added, in milliseconds since the start of 1970, as every time here is.
    pub added: u64,
    /// The items it depends on, in the order of their numbers.
    pub depends_on: Vec<u64>,
    /// The item whose dependency on it is its main one, as the store keeps them: the one the owner's page draws it
    /// whole under, a shadow of it standing under each other item that depends on it; none where no item depends on
    /// it.
    pub main_dependent: Option<u64>,
    /// The tags it carries, in the order of their names.
    #[serde(default)]
    pub tags: Vec<String>,
    /// The branch or pull request its work starts from, where it continues one and not the head of main; left out
    /// where it continues nothing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub continues: Option<Continues>,
    /// The account every round of its work runs under, by the account's name; left out where it is pinned to none and
    /// its work runs under the account in use.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub account: Option<Pin>,
    /// Whether its work stops before the check that precedes the merge, until the owner lets it merge; left out where
    /// it does not.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub holds_before_merge: bool,
    /// Why, by whom and when it was put first in its project's queue to check and merge, where it is; left out where
    /// it is not.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub queue_first: Option<QueueFirst>,
    /// The items it depends on, in its order of them, the first the first to be done: the order the owner's page draws
    /// them under it in, and the order its project's free slots go to them in ([`store::Item::order`]); left out where
    /// it depends on none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub order: Vec<u64>,
    /// Why it is on hold, where it is: put on hold itself, where `from` is its own number, or held with every item of its
    /// project that depends on it and has not ended, `from` naming the item put on hold ([`store::standing::Items::hold_of`]); left
    /// out where it is not on hold.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hold: Option<ItemHold>,
    /// The one work done for it, which was added with it.
    pub work: Summary,
}

/// An item put first in the queue, as the change that put it there says ([`store::Item::queue_first_put`]): `why` and
/// `by` are none for a change that kept none.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QueueFirst {
    #[serde(default)]
    pub reason: Option<String>,
    #[serde(default)]
    pub by: Option<work::Actor>,
    pub time: u64,
}

impl QueueFirst {
    pub(crate) fn of(item: &store::Item) -> Option<QueueFirst> {
        item.queue_first_put().map(|put| QueueFirst {
            reason: put.why.clone(),
            by: put.by.clone(),
            time: put.at.0,
        })
    }
}

/// Why an item is on hold: the item that was put on hold, itself or one that depends on it, the reason given, and who
/// put the hold on and when, as the change that put it on says ([`store::Item::held`]). `by` is none for a change kept
/// before who made it was kept.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ItemHold {
    pub from: u64,
    pub reason: String,
    #[serde(default)]
    pub by: Option<work::Actor>,
    pub time: u64,
}

impl ItemHold {
    /// Why the item is on hold, where it is, as the items stand among the others ([`store::standing::Items::hold_of`]),
    /// with who put the hold on and when, from the change that put it on the item it was put on; none where it is not
    /// on hold. A hold is only ever put on by a change ([`store::Item::held`]), so the item it was put on has one.
    pub(crate) fn of(standings: &store::standing::Items<'_>, item: ItemNumber) -> Option<ItemHold> {
        let hold = standings.hold_of(item)?;
        let put = standings.item(hold.from)?.held()?;
        Some(ItemHold {
            from: hold.from.0,
            reason: hold.reason,
            by: put.by.clone(),
            time: put.at.0,
        })
    }
}

/// The dependencies between an item and the others, both ways, each with whether it is the main one of the item
/// depended on: the one the owner's page draws that item whole under.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Dependencies {
    /// The items it depends on, in the order of their numbers, each with whether its dependency on that item is that
    /// item's main one.
    pub on: Vec<Dependency>,
    /// The items that depend on it, in the order of their numbers, each with whether that item's dependency on it is
    /// its main one.
    pub by: Vec<Dependency>,
}

/// A dependency between an item and another, by the other's number, and whether it is the main one of the item
/// depended on.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Dependency {
    pub item: u64,
    pub main: bool,
}

impl Dependencies {
    /// The dependencies of the item, as the driver holds the items and the main dependencies.
    pub fn of(item: &store::Item, driver: &Driver) -> Dependencies {
        let number = item.number;
        let on = (item.depends_on.iter())
            .map(|on| Dependency {
                item: on.0,
                main: driver.main_dependent(*on) == Some(number),
            })
            .collect();
        let main = driver.main_dependent(number);
        let mut by: Vec<Dependency> = (driver.works())
            .filter(|kept| kept.item.depends_on.contains(&number))
            .map(|kept| Dependency {
                item: kept.item.number.0,
                main: main == Some(kept.item.number),
            })
            .collect();
        by.sort_by_key(|dependency| dependency.item);
        Dependencies { on, by }
    }
}

/// What an item continues: a branch of its project's repository, or a pull request on its host, whose head its work
/// starts from.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum Continues {
    /// The branch of this name.
    Branch { name: String },
    /// The pull request of this number.
    Pull { number: u64 },
}

impl Continues {
    /// What the store keeps of it.
    pub fn kept(self) -> store::Continues {
        match self {
            Continues::Branch { name } => store::Continues::Branch(name),
            Continues::Pull { number } => store::Continues::Pull(number),
        }
    }

    /// What the store keeps, as the pages read it.
    pub fn of(kept: &store::Continues) -> Continues {
        match kept {
            store::Continues::Branch(name) => Continues::Branch { name: name.clone() },
            store::Continues::Pull(number) => Continues::Pull { number: *number },
        }
    }
}

/// The account an item is pinned to: its name, and the agents' program it was added for.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Pin {
    pub account: String,
    pub program: String,
}

impl Pin {
    /// What the store keeps, as the pages read it.
    pub fn of(kept: &store::Pin) -> Pin {
        Pin {
            account: kept.account.clone(),
            program: kept.program.clone(),
        }
    }
}

/// An item as it was added.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FirstItem {
    pub title: String,
    /// None for an item added before items had levels.
    pub level: Option<String>,
    pub depends_on: Vec<u64>,
    #[serde(default)]
    pub tags: Vec<String>,
    /// None for an item added continuing nothing, and then left out.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub continues: Option<Continues>,
    /// Who added it, where that was kept: the maker of the work's first pause, which the add writes.
    #[serde(default)]
    pub by: Option<work::Actor>,
}

/// A change made to an item, at this time, and why, as whoever made it said; none for a change kept before changes
/// said why.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ItemChange {
    pub time: u64,
    #[serde(default)]
    pub why: Option<String>,
    /// Who made it: the owner, a session or the architect of a project; none for a change kept before who made it was
    /// kept.
    #[serde(default)]
    pub by: Option<work::Actor>,
    pub what: ItemChanged,
}

/// What a change made to an item did.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum ItemChanged {
    /// It was given this title.
    Title { title: String },
    /// It was put at this level.
    Level { level: String },
    /// It came to depend on this item.
    DependsOn { item: u64 },
    /// It no longer depends on this item.
    NoLongerDependsOn { item: u64 },
    /// Its dependency on this item became that item's main one.
    Main { item: u64 },
    /// It came to carry this tag.
    Tagged { tag: String },
    /// It no longer carries this tag.
    Untagged { tag: String },
    /// It came to continue this, or, with none, to continue nothing.
    Continues { continues: Option<Continues> },
    /// Its work's rounds came to run under this account, or, with none, under the account in use.
    Account { account: Option<Pin> },
    /// Its work came to stop, or came no more to stop, before the check that precedes the merge.
    HoldsBeforeMerge { holds: bool },
    /// Its work came to go first, or came to go no more first, in its project's queue to check and merge.
    QueueFirst { first: bool },
    /// The item was linked to an occurrence of a failure on main, or the link was cleared.
    RepairsMain { failure: Option<String> },
    /// It was put on hold for this reason, or, with none, its own hold was lifted.
    Hold { reason: Option<String> },
    /// Of the items it depends on, this one was moved before `before`, first where `first` says, or else last.
    Order {
        item: u64,
        before: Option<u64>,
        first: bool,
    },
}

/// A work in brief.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Summary {
    pub number: u64,
    /// The item it is done for.
    pub item: u64,
    /// The name of the flow it runs on.
    pub flow: String,
    /// Its flow has no agent's cell: it does no work of its own, and delivers what its item is made of, which the page
    /// shows as a deliverable rather than as a work.
    #[serde(default)]
    pub delivers: bool,
    /// It is its project's root, the architect's, as the version it is on has it: its item needs no item of its project
    /// over it.
    #[serde(default)]
    pub root: bool,
    pub added: u64,
    /// Whether a person or the engine paused the work (a person is the owner, a session or the architect of a project,
    /// `paused_by` says which), where it is paused: no round of it begins but those of a run that answers the owner's
    /// words to its cell. A round under way goes on, and what it hands in is taken.
    pub paused: Option<Pauser>,
    /// Which person paused it, where a person did and it was kept: the owner, a session or the architect of a project.
    #[serde(default)]
    pub paused_by: Option<work::Actor>,
    /// Whether the work leads the next lot it waits for, after works put first by hand.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub leads: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mq: Option<driver::mq::Position>,
    /// What the work does now.
    pub now: Now,
    /// Which state the work is in, worked out once here from `now`, `waits` and `cells` ([`State::of`]): the page and the
    /// command line read it and say it each in its own words. Without a default: a summary that lacks it is refused.
    pub state: State,
    /// Part of the history could not be read. The summary gives what it can, including the recorded ending of an
    /// ended work. Where the summary itself could not be worked out, only the certain parts are given.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub unreadable: bool,
    /// Each cell of its flow as it stands for this work, in the order of the walk.
    pub cells: Vec<CellNow>,
    /// What all its rounds that ended took, and its keep-warm pings and its forks, which count in what it spent as its
    /// rounds do: `rounds` counts its rounds alone.
    pub spent: Spent,
    /// What the keep-warm pings of its sessions took, each ping counted as a round, none of them under way for any
    /// time the page counts.
    #[serde(default)]
    pub pinged: Spent,
    /// What the forks it pays for took, those it asked of other works' rounds with those of its own that no other work
    /// asked, each counted as a round, none of them under way for any time the page counts.
    #[serde(default)]
    pub forked: Spent,
    /// When something last happened to it; none where nothing has.
    pub last: Option<u64>,
    /// When its first round began; none before it has one.
    #[serde(default)]
    pub from: Option<u64>,
    /// Where its time went, from the owner's first letting it on, or its first round's begin where that was first, to
    /// the end of the last round or tool's call (one under way counted to now), cut into [`BAR_CELLS`] equal cells, one
    /// character each in order: `m` where an agent's rounds ran most of the cell, `t` where an engine cell's rounds or
    /// the tools' calls did; where less than half of it was run by either, what the work waited for at the cell's
    /// middle, on the records as they stood then: `o` where it waited on the owner, as the one definition of that says
    /// ([`driver::owner`]), `p` where a pause held it, its own or the retired pause of everything, `w` where it waited
    /// for the items its item depends on, `q` where it waited for its project's turn to check and merge, `s` where it
    /// waited for a slot, where a cause outside every work held its round: `l` the account's usage limit, `n` no
    /// network, `u` the agents' service not serving, and where the engine held a call or an act's round for the host:
    /// `g` GitHub's limit on its requests, `f` a fault of GitHub's, `r` no machine to run the project's CI; and `.`
    /// anything else, a stalled work among it; empty for a work with no round or a span with no length. Of a work whose
    /// flow never ends, only its latest [`RECENT_MS`], to the time it was worked out, as `bar_span` says.
    #[serde(default)]
    pub bar: String,
    /// Where the bar begins and ends, where it lays out only the latest [`RECENT_MS`] of a work whose flow never ends;
    /// none where it lays out the work's whole time.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bar_span: Option<BarSpan>,
    /// The lots the work was in over the cells of the bar, those whose time reaches the bar, from the earliest: what a
    /// block of the bar says of the lot it lay in, on pointing at it. A lot with no verdict yet, the one the work is in
    /// now, stands last.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub bar_lots: Vec<BarLot>,
    /// How many of its rounds were given back what the round before handed in, sent back as it did not do.
    #[serde(default)]
    pub sent_back: usize,
    /// Everything the work waits on the owner for now, in the order it waits for them, as the one definition of it
    /// says ([`driver::owner`]): what the count, the marks, the cards and the notifications of the pages read.
    #[serde(default)]
    pub waits: Vec<Wait>,
    /// How many of its questions put to the owner stand unanswered and hold the work at nothing now, so that the owner
    /// may answer them ahead, as one the merge will wait for: those the item window draws as not holding the work
    /// ([`QuestionPage::ahead`]). A question that holds it counts in `waits` alone.
    #[serde(default)]
    pub ahead: usize,
    /// Whether the owner follows the item. Only a followed item has news and unread messages: the card's count, the
    /// bar's and the places `m` goes to read them.
    #[serde(default)]
    pub followed: bool,
    /// What is new in the item's card to the owner, as the one definition of it says ([`driver::news`]): each section
    /// with a new version. The item window lights it while the item is open; no count reads it. Empty for an item that
    /// is not followed.
    #[serde(default)]
    pub news: Vec<Region>,
    /// The messages of the item's conversation the owner has not read, as the one definition of it says
    /// ([`driver::news`]): each reply of a cell and each message of the architect in the item's talk. The card's
    /// count, the bar's and the places `m` goes to read these. Empty for an item that is not followed.
    #[serde(default)]
    pub unread_messages: Vec<Region>,
    /// The latest place the work has, a message of the item's talk among its entries: the owner clears what is new up to
    /// it, and what is written after they looked stays new.
    #[serde(default)]
    pub seen: u64,
    /// The number of the latest message of the item's talk, which is how many it holds; none, 0. The item window reads
    /// the talk again when it changes, and only then: the talk of a project's root grows for as long as it runs.
    #[serde(default)]
    pub talked: u64,
    /// Of a work whose card shows what it did (`@did`), the place of the latest change of what it did: a run's doing,
    /// or the end of a run that did something (`history::Detail::did_changed`). The item window reads what the work did
    /// again where it moves, and only then. None of any other work, and before a run did anything.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub did_changed: Option<u64>,
    /// The level its rounds run at, by the rule that gives a round its level ([`Levels::of_round`]): its item's, or
    /// the default where its item has none; none where that rule refuses it, the item's level being none an item may
    /// be at.
    #[serde(default)]
    pub level: Option<String>,
    /// The level the rounds of the cell it stands at run at, by the same rule: its level raised as far as the cell's
    /// line says, never above the highest level one round may run at; none where it stands at no cell, as a work that
    /// ended, at an engine cell, whose acts run on no level, or where the rule refuses its level.
    #[serde(default)]
    pub cell_level: Option<String>,
    /// How many levels above its level the cell it stands at really runs: its line's `levels_above`, less what the
    /// highest level one round may run at took off it; none where it stands at no agent's cell, or where the rule
    /// refuses its level.
    #[serde(default)]
    pub raise: Option<u32>,
    /// What held the cell it stands at below what its line asks, where the highest level one round may run at did;
    /// none where nothing did.
    #[serde(default)]
    pub held: Option<Held>,
    /// The pull request the host of its repository checks it through: the latest the host found, as the work keeps
    /// it; of a work that merged before works kept theirs, the one the title of the commit its merge made names; of a
    /// work whose item was ended as merged outside the engine, the one that merged it, by the number kept of it, which
    /// the work's own pull request, closed by the engine, is not. None where it has none, as on a host with no pull
    /// requests.
    #[serde(default)]
    pub pull: Option<Pull>,
    /// What it changed: the files touched and the lines added and removed between where its branch left main and its
    /// latest head the engine looked at, as git in the project's repository says ([`Summary::saw`]). None where nothing
    /// of it is there to tell, as before its branch is made, where git could not say, which `look_failed` says, and
    /// while it is not known yet, which `look_pending` says.
    #[serde(default)]
    pub changed: Option<Diffstat>,
    /// Why git could not say what the work changed, where the engine's last look at its repository failed: none where
    /// the look ended well or none has ended ([`Summary::look_failed`]). The page says it where it would show what git
    /// says.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub look_failed: Option<String>,
    /// Whether the engine's first look at the work's repository has not ended, so that `changed`, and a `pull` the look
    /// would name, are not known yet rather than none.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub look_pending: bool,
    /// Of a work whose flow never ends, as a project's architect's: what it spent over the last 24 hours, against what
    /// it usually spends in 24 hours ([`Driver::spent_lately`]), which the project's root card shows. None of any other
    /// work, which its budget holds instead.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lately: Option<Lately>,
}

/// What a work whose flow never ends spent over the last 24 hours, against what it usually spends in 24 hours: the
/// line of what it spent over each of its own past days, where enough of them give one.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Lately {
    /// In millionths of a dollar.
    pub usd_micros: u64,
    /// Whether some of it is not known: it cost more, by an amount not known.
    pub unpriced: bool,
    /// The line of what it spent over each of its own past days; none where too few days give one, where they give
    /// none above nothing, or where nothing judges it.
    pub line: Option<Line>,
    /// Whether it is past that line: far above what the work usually spends in 24 hours.
    pub past: bool,
    /// How many of its own past days it was judged from: whole days since it was added, at most four weeks.
    pub days: usize,
    /// How many past days a line needs; none where no policy judges it.
    pub least: Option<usize>,
}

impl Lately {
    /// What the driver says of the work.
    pub(crate) fn of(lately: &driver::history::Lately) -> Lately {
        Lately {
            usd_micros: lately.usd_micros,
            unpriced: lately.unpriced,
            line: lately.line.as_ref().map(Line::of),
            past: lately.past(),
            days: lately.days,
            least: lately.least,
        }
    }
}

/// What held a cell below the level its line asks it to run at: how many levels above its item's the line asks, and the
/// key of the setting that holds a round to its highest level, none where the engine has no settings of its own.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Held {
    pub asks: u32,
    pub by: Option<String>,
}

/// A pull request on the host of a work's repository: its number, and its address.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Pull {
    pub number: u64,
    pub url: String,
}

/// How much a work changed: how many files, and how many lines added and removed in them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Diffstat {
    pub files: u64,
    pub added: u64,
    pub removed: u64,
}

/// Each file a work changed, as its summary counts them, in the order of their paths, with the commit where its branch
/// left main and the head they are between.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChangesPage {
    pub base: String,
    pub head: String,
    pub files: Vec<FileChange>,
}

/// A file a work changed: its path, and the lines added and removed, none of a binary file.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FileChange {
    pub path: String,
    pub added: u64,
    pub removed: u64,
    pub binary: bool,
}

/// The unified diff of one file a work changed, between where its changes are, up to where it was cut, with its whole
/// length in bytes where it was.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiffPage {
    pub path: String,
    pub diff: String,
    pub cut: Option<u64>,
}

/// One area of what is new to the owner in an item: a section of its card (`Summary::news`), or an unread message of its
/// conversation, a reply of a cell or a message of the architect (`Summary::unread_messages`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum Region {
    /// A section of the item's card, by its block, that has a new version. `read` is the place of the entry that wrote
    /// the version of the block the engine counts as read, which the section is compared with; none where nothing is
    /// read or the block had nothing then.
    Section { block: String, read: Option<u64> },
    /// A cell's reply to the owner: a version of its words block, by the place of the entry that wrote it and by its
    /// number among the block's versions.
    Reply { block: String, at: u64, version: u64 },
    /// A message the architect said in the item's talk, by its number in the talk.
    Talk { n: u64 },
    /// A part the page shows of every work that the card names and that is new: what the work did, by the part's word
    /// as the card names it after its mark (`did`).
    Part { part: String },
}

impl Region {
    /// The section of the card as the page gives it.
    pub(crate) fn section(section: &driver::news::Section) -> Region {
        Region::Section {
            block: section.block.to_string(),
            read: section.read.map(|at| at.0),
        }
    }

    /// The unread message as the page gives it, a reply by its version's number among its block's versions in
    /// `records`, which is refused where the records hold no such version.
    pub(crate) fn message(heard: &decide::Heard, records: &Records) -> Result<Region, Broken> {
        Ok(match heard {
            decide::Heard::Reply { block, at } => Region::Reply {
                block: block.to_string(),
                at: at.0,
                version: numbered(records, block, *at)?,
            },
            decide::Heard::Talk { n } => Region::Talk { n: *n },
        })
    }
}

/// One thing a work waits on the owner for: what names it within its work, which a notification's address and the
/// card that shows it carry; why, in a sentence, a question's own words for a question; and what the owner does that
/// ends it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Wait {
    pub key: String,
    pub why: String,
    pub ends: Ends,
    /// The project whose architect can end this wait as well as the owner.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub architect: Option<String>,
}

/// What the owner does that ends a wait on them.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum Ends {
    /// Answers this version of the work's question of this name, by one of its options: the version by its number
    /// among the versions of its cell's questions, none where it has none.
    Answer { question: String, version: Option<u64> },
    /// Chooses an option of this question in the item's talk.
    ItemAnswer {
        message: u64,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        starts: bool,
        /// Where the question stands among the work's entries, which the page reads the conversation up to.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        place: Option<u64>,
    },
    /// Lets the run that reached its limit go on, as the result of this halt.
    GoOn { halt: u64 },
    /// Lets the cell go on past its limit.
    LetGo { cell: String },
    /// Release only this exchange at its first withheld input.
    ReleaseExchange {
        sender: String,
        recipient: String,
        version: u64,
    },
    /// Writes the block with this value, which makes the precondition hold; none where the block's values do not make
    /// that plain.
    Write { block: String, value: Option<String> },
    /// Lifts the pause, which may record delivery on a work that only delivers.
    Resume {
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        can_deliver: bool,
    },
    /// Does what this says, which no control of the page does.
    Outside { what: String },
}

impl Wait {
    fn of(waiting: driver::owner::Waiting, architect: Option<&str>, can_deliver: bool) -> Wait {
        use driver::owner::Ends as EndsOf;
        Wait {
            key: waiting.key,
            why: waiting.why,
            architect: architect.map(str::to_string),
            ends: match waiting.ends {
                EndsOf::Answer { question, version } => Ends::Answer { question, version },
                EndsOf::ItemAnswer { message, starts } => Ends::ItemAnswer {
                    message,
                    starts,
                    place: None,
                },
                EndsOf::GoOn { halt } => Ends::GoOn { halt: halt.0 },
                EndsOf::ReleaseExchange { wait } => Ends::ReleaseExchange {
                    sender: wait.pair.sender,
                    recipient: wait.pair.recipient,
                    version: wait.version.0,
                },
                EndsOf::LetGo { cell } => Ends::LetGo { cell: cell.to_string() },
                EndsOf::Write { block, value } => Ends::Write {
                    block: block.to_string(),
                    value,
                },
                EndsOf::Resume => Ends::Resume { can_deliver },
                EndsOf::Outside { what } => Ends::Outside { what },
            },
        }
    }
}

fn waits_of(driver: &Driver, kept: Kept<'_>, view: &View, held: Option<Holder>, at_once: &driver::AtOnce) -> Vec<Wait> {
    let can_deliver = !matches!(view.decision, Decision::Ended(_))
        && matches!(kept.flow.cells.as_slice(), [cell] if cell.act.as_deref() == Some("deliver"));
    driver
        .waits_on_owner_at(kept.head.number, view, held, at_once)
        .into_iter()
        .map(|waiting| {
            let architect = driver.architect_for_wait(kept, &waiting.ends);
            let mut wait = Wait::of(waiting, architect, can_deliver);
            if let Ends::ItemAnswer { message, place, .. } = &mut wait.ends {
                *place = work::talk::message(kept.work, *message).map(|m| m.at.0);
            }
            wait
        })
        .collect()
}

/// What a pause of a work that a build before `ran` was said wrote reads as: it has run, so that no work is said to be
/// not started on a record that did not say.
fn ran() -> bool {
    true
}

/// How many equal cells a work's time bar is cut into.
const BAR_CELLS: u64 = 96;

/// The span a work's time bar lays out, where it is not the work's whole time: from `since` to `until`, in
/// milliseconds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BarSpan {
    pub since: u64,
    pub until: u64,
}

/// How far back from now the time of a work whose flow never ends is shown, in milliseconds: its latest seven days. Laid
/// into the bar's 96 cells, a week gives each cell under two hours, about the length of a long round, so that what the
/// work did in a day can still be told apart; its whole life, after a year, would give each cell four days, and no
/// round or wait of its own could be seen.
pub const RECENT_MS: u64 = 7 * 24 * 60 * 60 * 1000;

/// What a work does now.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum Now {
    /// The work stopped at a fault, with the cause in words.
    Fault {
        words: String,
    },
    /// The engine could not work out what the work does now, and says why in the words of what it could not read; the
    /// engine goes on with the work, and the rest of the summary is as worked out.
    Broken {
        words: String,
    },
    /// It has ended: a cell that ends it, the merge, has a record; or its item was ended as merged by a pull request
    /// outside the engine, which is said by a step of the history ([`Step::MergedOutside`]). At this time, the merge's
    /// finish or the end outside ([`decide::ended_at`]); none where its records hold no such entry, as of a work that
    /// ended before the engine kept its versions and kept no run.
    Merged {
        time: Option<u64>,
    },
    Completed {
        time: Option<u64>,
    },
    /// It has ended: its item was cancelled, at this time, the cancel's that stands; none where its records hold no
    /// cancel.
    Cancelled {
        time: Option<u64>,
    },
    /// A round of this run of this cell is under way, since this time; where it is an engine cell's act that runs as
    /// a CI run, the run's link, as the act says as it goes, and the runner its run, or the jobs of it, wait for where
    /// they wait for one.
    Round {
        cell: String,
        run: u64,
        round: usize,
        since: u64,
        #[serde(default)]
        at: Option<String>,
        #[serde(default)]
        queued_for: Option<String>,
    },
    /// It is paused at this cell, by the engine itself for this reason, as when a round failed: what it would do next
    /// is begin a round there, or, where it is stalled and its own pause holds it, it stands there. An engine of a
    /// build before the cell was said gives none, read as empty. `actor` is the person who paused it, where a person
    /// did and it was kept: the same as the summary's `paused_by`. `ran` is whether a round of it has begun, which is
    /// when the work has begun; a record of a build before it was said reads as run.
    Paused {
        #[serde(default)]
        at: String,
        by: Pauser,
        #[serde(default = "ran")]
        ran: bool,
        why: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        actor: Option<work::Actor>,
        /// The hold its item is on, which keeps it from going on once the pause is lifted; none where it is on none.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        hold: Option<Box<ItemHold>>,
        /// Whether that hold does not keep it from its next round: a check or merge of a work that has begun.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        goes_despite_hold: bool,
    },
    /// Its item is on hold, by its own hold or by the holds of every item of its project that depends on it, and the hold keeps it from
    /// its next round at this cell, which waits until the item is let go on: said before whatever else the work waits
    /// for, which is `on`, each as a wait says it, none where it waits for nothing else. `ran` is whether a round of it
    /// has begun; `hold` is the item's hold, as the item gives it.
    OnHold {
        at: String,
        ran: bool,
        hold: ItemHold,
        #[serde(default)]
        on: Vec<Waited>,
    },
    /// Its item is outside the running scope, and what it would do next is begin a round at this cell, which waits
    /// until the owner opens an item of its project that brings it into the scope. `ran` is whether a round of it has begun.
    OutOfScope {
        at: String,
        ran: bool,
    },
    /// It waits at this cell, for each of these.
    Waits {
        at: String,
        on: Vec<Waited>,
    },
    /// It is about to do something at this cell. A work is never left so between two things that happen to it.
    Next {
        cell: String,
    },
    /// It can go on by itself no further at this cell, and nothing pauses it: each key of the cell's `requires` that
    /// does not hold, none where it stands at its last cell for want of anything new to run it; and each cell that
    /// writes what it waits for, none of which runs, with why; and all that in a sentence, in the words beside the
    /// flows (`stalled`), which every reader says. It goes on once the owner, or a source outside the work, writes what
    /// runs a cell.
    Stalled {
        at: String,
        on: Vec<CellKey>,
        by: Vec<Stalling>,
        #[serde(default)]
        why: String,
    },
}

/// A key of a cell's `when` or `requires`: the named test, or the block's key as the cell's file writes it
/// (`checked = yes`); and the words shown for it, the test's or the same key.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CellKey {
    pub test: String,
    pub words: String,
}

/// A cell that writes what a stalled work waits for, and why it does not run.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Stalling {
    pub cell: String,
    pub why: Unrun,
}

/// Why a cell that writes what a stalled work waits for does not run.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum Unrun {
    /// Its condition does not hold: these keys of its `when`.
    Skipped { on: Vec<CellKey> },
    /// Nothing new runs it.
    NothingNew {},
    /// It stands at or after the cell the work stands at, whose `requires` hold it.
    Held {},
}

/// A call that waits for its turn on a machine, on which one measurement runs at a time: the machine, by its runner's
/// label, and since when it waits, in milliseconds since 1970; and the work whose measurement has the turn, which it
/// waits behind, with that measurement (`turn`), where the engine's turns know one, none where it waits behind a run on
/// the machine they do not know.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MachineWait {
    pub machine: String,
    pub since: u64,
    #[serde(default)]
    pub behind: Option<u64>,
    #[serde(default)]
    pub turn: Option<HeldTurn>,
}

/// The measurement that has a machine's turn: the request that asked for it, its name, when it took the turn, in
/// milliseconds since 1970, where the engine saw that, and the `too_long` the project declares for it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HeldTurn {
    pub asking: String,
    pub measure: String,
    #[serde(default)]
    pub began: Option<u64>,
    pub too_long_ms: u64,
}

impl HeldTurn {
    pub(crate) fn of(held: &driver::TurnHeld) -> Self {
        Self {
            asking: held.asking.clone(),
            measure: held.measure.clone(),
            began: held.began,
            too_long_ms: held.too_long_ms,
        }
    }
}

/// A call the host could not carry out for now, and held: the engine asks for it again once its wait is over.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HeldCall {
    /// When the engine's wait ends, in milliseconds since 1970.
    pub until: u64,
    /// How many times in a row the call was held.
    pub failed: u32,
    pub obstacle: Obstacle,
}

/// What kept the host from carrying a call out for now.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Obstacle {
    /// GitHub's limit on the requests it takes.
    Limit,
    /// A fault of GitHub's own.
    Fault,
    /// No machine of the project's CI took the run asked for.
    NoRunner,
    /// A fault of the network.
    Network,
}

impl Obstacle {
    fn of(obstacle: decide::Obstacle) -> Obstacle {
        match obstacle {
            decide::Obstacle::Limit => Obstacle::Limit,
            decide::Obstacle::Fault => Obstacle::Fault,
            decide::Obstacle::NoRunner => Obstacle::NoRunner,
            decide::Obstacle::Network => Obstacle::Network,
        }
    }
}

/// What a work waits for.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum Waited {
    /// The result of a halt a run rests at: from this person, or from the engine where there is none; made at this
    /// time, and, for a tool that runs as a CI run, the run's link, as the tool says as it goes, and the runner its run,
    /// or the jobs of it, wait for where they wait for one; or, for a measurement, the machine whose turn it waits for.
    Halt {
        halt: u64,
        who: Option<Person>,
        what: Halt,
        #[serde(default)]
        made: u64,
        #[serde(default)]
        at: Option<String>,
        #[serde(default)]
        queued_for: Option<String>,
        /// Where the call waits for its turn on a machine, the machine and since when.
        #[serde(default)]
        machine: Option<MachineWait>,
        /// The call, or its next measurement slice, waits for this work to resume.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        waiting_for_resume: bool,
        /// Where the call is held because the host could not carry it out for now, until when the engine waits to
        /// ask for it again.
        #[serde(default)]
        held: Option<HeldCall>,
    },
    /// A key of the cell's `requires` does not hold: the named test, or the block's key as the cell's file writes it
    /// (`dependencies = merged`); the words shown for it, the test's or the same key; and each who can make it hold, by
    /// writing a block that keeps it from holding.
    Precondition {
        test: String,
        words: String,
        by: Vec<Maker>,
    },
    /// A cell after this one, `by`, has sent it back this many times in a row, and so would the next run be: the owner
    /// lets it go on or cancels the work.
    Limit { runs: u32, by: String },
    /// Consecutive deliveries from one sender reached the receiving line's limit.
    Exchange {
        runs: u32,
        sender: String,
        recipient: String,
        version: u64,
    },
    /// The cell's last runs, this many in a row, each asked for calls and dealt with nothing, no request among them new
    /// to its row and no change of the branch new to it, and it would be entered again for their results: the owner lets
    /// it go on or cancels the work.
    Calls { runs: u32 },
    /// The cell's last returns, this many in a row, each asked for no call and left these blocks, which run it,
    /// undealt with at the same version, and nothing new has come to it: the owner lets it go on or cancels the work.
    Left { runs: u32, blocks: Vec<String> },
    /// A free slot of its project: as many rounds of agents of the project's works are under way as the project has
    /// slots, and the engine gives it the first that comes free, in its order.
    Slot {},
    /// The wait every work shares: the cell's agent's round does not begin until it is over.
    Agents { outage: Outage },
    /// The effective ceiling on the account this work uses.
    UsageCeiling {
        account: String,
        ceiling: store::CeilingReason,
        since: u64,
        until: u64,
    },
    /// The provider reported that this account has reached its usage limit.
    ProviderLimit {
        account: String,
        since: u64,
        until: Option<u64>,
        /// The windows of its usage that the service refuses calls in, where the engine has read them.
        #[serde(default)]
        windows: Vec<String>,
    },
    /// The engine was asked to stop at this time, and no new agent round begins until it has started again.
    Stopping { since: u64 },
    /// The owner's answer to the latest version of this question, which the cell waits for: one it asked with
    /// `waits`, or one it named.
    Answer { question: String },
    /// A source outside the work, as main moving: only this cell can make a precondition hold, and what its latest run
    /// wrote, `why` in the run's own words, waits for that source before the cell runs again.
    Outside { source: String, cell: String, why: String },
    /// The project's turn to check and merge, which this work holds or is before the work in having wanted: the cell
    /// waits for it since this time, from when the work first wanted it. The works of a project check and merge in
    /// lots: `lot` is the works that hold the turn together, in the order their commits are made, the holder among them,
    /// or the holder alone.
    Turn { holder: u64, lot: Vec<u64>, since: u64 },
    /// The items the work's item depends on that have not ended, by their numbers: a
    /// precondition only they make hold, as each ends.
    Items { items: Vec<u64> },
    /// A new version of this block, which runs the work's last cell, nothing new running it: each who can write one,
    /// by the flow's declaration of the block.
    New { block: String, by: Vec<Maker> },
    /// The work has not begun: the cell it stands at has never run and no block that runs it has a version; the first
    /// version of this block is owed by whoever made the item, each who can write one by the flow's declaration of
    /// the block. It is none of what waits on the owner.
    First { block: String, by: Vec<Maker> },
    /// The cell gathers what runs it: the engine runs it at `until`, once the earliest version it gathered has waited
    /// as long as its file says, or at once when `versions` of the data it gathers are new; `gathered` are new now.
    Gathering {
        until: u64,
        gathered: u32,
        versions: u32,
        data: Vec<String>,
    },
}

impl Waited {
    /// Whether it is a call that is made, or gone on with, only once the work goes on again.
    fn for_resume(&self) -> bool {
        matches!(
            self,
            Waited::Halt {
                waiting_for_resume: true,
                ..
            }
        )
    }
}

/// A person who can give what a work waits for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Person {
    Owner,
}

/// Who can make a precondition hold, by writing a block its test reads.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum Maker {
    /// The owner, as people write the block.
    Owner,
    /// This source outside the work, such as the items the work depends on as they merge.
    Outside { source: String },
    /// The cell, by what its next run writes.
    Cell { cell: String },
}

/// Who paused a work: a person, or the engine itself. `Owner` is the wire name the page reads and means any person, the
/// owner, a session or the architect of a project; which one is `Summary::paused_by`, the state's `actor` and the step's `actor`. The name
/// stays until the page shows who made each act (#414), which changes the page's reading of it with it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Pauser {
    Owner,
    Engine,
}

/// What a run rests at until it has its result.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum Halt {
    /// A tool the engine runs, with what it is run on.
    Tool { name: String, input: String },
    /// A question for a person, as a halt recorded as one is read.
    Question { who: Person, question: String },
    /// The run reached a limit: the owner lets it go on or cancels the work.
    AtLimit { limit: Limit },
    /// The engine waits until this time before the run's last round, which failed in passing or which the host only
    /// kept from running for now, the `failed`th time in a row, is tried again; in the second case, what kept it and why, in the host's words.
    Wait {
        until: u64,
        failed: u32,
        obstacle: Option<Obstacle>,
        #[serde(default)]
        why: Option<String>,
    },
}

/// The limit a run reached.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "of", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum Limit {
    /// This many returns were sent back.
    Returns { sent_back: u32 },
    /// This many calls were made.
    Calls { made: u32 },
}

/// A cell of the flow as it stands for a work.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CellNow {
    pub cell: String,
    pub state: CellState,
    /// How many of its runs finished.
    pub finished: usize,
    /// The cell's record: its latest finished run.
    pub record: Option<u64>,
    /// Its run that has neither finished nor been abandoned.
    pub open: Option<u64>,
}

/// How a cell stands for a work, the first of these that is so.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum CellState {
    /// A round of its run, an agent's, is under way.
    Running,
    /// The engine carries out something for its run that takes its time: the act of an engine cell, its round under
    /// way, or a tool's call its agent asked for, which the work waits for at the cell.
    Calling,
    /// Its run is at rest: for a call's result, or only for its next round, which may wait for the project's turn to
    /// check and merge.
    Resting,
    /// Its run's next round, once the work is let on, is its last round again: that round failed, or what it returned
    /// the engine sends back. The run is at rest, and whatever holds the round back, a pause among it, does not change
    /// this.
    Failed,
    /// Its condition is not met, and it never finished a run.
    Skipped,
    /// It has no record: it never finished a run.
    NotYet,
    /// It has a record, and a block it reads has changed in meaning since: it runs again when the walk reaches it.
    Again,
    /// Its record knows the current meaning of every block it reads, or its condition is not met now and what it wrote
    /// still counts; of a work that ended, a run of it finished.
    Done,
    /// Of a work that ended, no run of it finished (decision `a-works-past-is-drawn-from-its-outline`).
    NotRun,
}

/// How a cell with no run open stands: where its condition does not hold, done if it finished a run, since what it
/// wrote still counts (decision `conditions-and-preconditions`), and skipped if it never did; where its condition holds,
/// not yet run with no record, to run again where a block it reads has changed in meaning since, and else done.
fn settled(applies: bool, ran: bool, changed: bool) -> CellState {
    match (applies, ran) {
        (false, false) => CellState::Skipped,
        (false, true) => CellState::Done,
        (true, false) => CellState::NotYet,
        (true, true) if changed => CellState::Again,
        (true, true) => CellState::Done,
    }
}

/// What rounds took.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Spent {
    /// The cost, in millionths of a dollar.
    pub usd_micros: u64,
    /// How many of the rounds, keep-warm pings and forks it counts have a cost that is not all known: calls the agents'
    /// program reported no cost of, of a model no earlier report prices, of which `usd_micros` holds nothing. Where any
    /// does, what was spent is more than `usd_micros`, by how much is not known. Left out where none does.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub unpriced: usize,
    /// How many of them have some count of their tokens not known: where any does, each count of tokens here is at
    /// least what was taken. Left out where none does.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub uncounted: usize,
    /// The tokens sent fresh, neither read from the cache nor written to it.
    pub input_tokens: u64,
    /// The tokens written to the cache.
    pub cache_written_tokens: u64,
    /// The tokens sent and not read from the cache by rounds, pings and forks whose records do not tell those sent
    /// fresh from those written to it, as they were kept before the written ones were kept apart: neither of the two
    /// above counts them.
    pub unsplit_tokens: u64,
    /// The tokens sent that were read from the cache.
    pub cached_tokens: u64,
    /// The tokens that came back.
    pub output_tokens: u64,
    /// How long the rounds were under way, in milliseconds.
    pub working_ms: u64,
    /// How many rounds ended.
    pub rounds: usize,
}

/// Whether the count is none, so that what has none leaves it out.
fn is_zero(n: &usize) -> bool {
    *n == 0
}

/// One work: as it is now, and step by step from its start.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkPage {
    pub summary: Summary,
    /// The title of its item.
    pub title: String,
    /// The level of its item, as [`Item`] has it.
    pub level: Option<String>,
    /// The project of its item, as [`Item`] has it.
    pub project: Option<String>,
    /// The tags of its item, as [`Item`] has them.
    #[serde(default)]
    pub tags: Vec<String>,
    /// The error the program of its round under way reported and has not gone on from.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reported: Option<crate::system::Reported>,
    /// How many entries its item's record holds: its adding, each change made to it and each thing a person did to the
    /// work ([`crate::record`]), read a page at a time by its own route; none where the record could not be read.
    pub record: Option<u64>,
    /// What its item depends on and what depends on it, each with whether it is the main dependency of the item
    /// depended on.
    pub dependencies: Dependencies,
    /// The version of its flow it runs on, as its outline has it: what its history, its card and its talk with the
    /// owner are drawn from, a work going on and one that ended alike (decision `a-works-past-is-drawn-from-its-outline`).
    pub outline: OutlineView,
    /// The flow it runs on, as the flow page reads a flow, for what the owner does with a work going on; none for a work
    /// that ended.
    pub flow: Option<Flow>,
    /// Each cell now, with why it would run and what it reads, in the order of the walk; none for a work that ended.
    pub cells: Vec<CellDetail>,
    /// Every block that has a version, by name, with its versions in the order they were written: every version where
    /// the steps are the whole history, and of a part those its steps name and those the page reads beside them
    /// ([`also_shown`]).
    pub blocks: Vec<Block>,
    /// What happened to the work, in the order it happened, a run standing where it started: every step, or the part of
    /// them a read asks for ([`Cut`]); a write from outside the work is no step, but a version of its block.
    pub steps: Vec<Step>,
    /// Why the page could not read part of the history of an ended work.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub history_failed: Option<String>,
    /// What comes before the steps given, where they are a part and anything does.
    #[serde(default)]
    pub earlier: Option<Earlier>,
    /// Each question put to the owner, as it stands, in the order of their names.
    #[serde(default)]
    pub questions: Vec<QuestionPage>,
    /// Where the owner's words would go now, as the engine chooses it: to each line of the flow, in the order of the
    /// names of the lines, then about each question that stands, in the order of their names.
    #[serde(default)]
    pub speaking: Vec<Speaking>,
}

/// Which part of a work's history a read gives.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cut {
    /// Every step, from the work's first.
    Whole,
    /// The latest [`RUNS`] runs and every other step from the oldest of them on, at most [`STEPS`] steps, and each run
    /// still open from before them, at its place.
    Latest,
    /// The [`RUNS`] runs before this place and every other step from the oldest of them to it, at most [`STEPS`] steps.
    Before(u64),
}

/// How many runs a part of a work's history holds, besides the runs still open that its latest part holds from before
/// them: as many as the history chart of a work draws at first, and reads more of at a press (the owner's choice).
pub const RUNS: usize = 50;

/// How many steps a part of a work's history holds at most, besides those runs still open: a part ends at [`RUNS`] runs
/// or at this many steps, whichever comes first, so that a work with many steps of the owner's between its runs, or with
/// none, is not given whole. Four for each run, a run, the owner's write before it, a pause and a new session (chosen,
/// not measured).
pub const STEPS: usize = 4 * RUNS;

/// What comes before a part of a work's history.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Earlier {
    /// The place where the part begins: of the oldest of its [`RUNS`] runs, or of its oldest step where it holds
    /// [`STEPS`] steps first, never of a run still open the latest part holds from before them; the part before it is
    /// read before this place.
    pub before: u64,
    /// How many runs started before it, among them each run still open that the latest part holds from before it: what
    /// was read of them is told apart by its place.
    pub runs: u64,
    /// How many new sessions of a line began before it.
    pub sessions: u64,
    /// Of each cell with a run in the part, when the cell's latest run before its first run in the part began, by the
    /// cell's name, where it has one: what a row of the part's first run of the cell reads the owner's writes since by,
    /// as the whole history gives it.
    pub began: BTreeMap<String, u64>,
    /// The calls the results that started the part's runs came from, as a run gives its calls, that runs before the
    /// part made, in the order of their names: what a row names the results by. How long each took and how long its
    /// result is, against their lines, are not worked out of them, as no row reads them.
    pub halts: Vec<HaltRow>,
}

/// A part of a work's history: its steps, in the order of their places, each run still open from before them first in
/// the latest part; the versions its steps name, of the blocks they name; and what comes before it, where anything
/// does.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StepsPart {
    pub steps: Vec<Step>,
    /// Of each block a step of the part names, the versions they name ([`named_by`]), in the order they were written,
    /// with how many versions the block has, how many hold something and whose they are: none of a whole history,
    /// whose page gives every version.
    pub blocks: Vec<Block>,
    pub earlier: Option<Earlier>,
}

/// How a verdict on a lot came out for the lot as a whole, as the engine keeps it (`work::LotOutcome`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum LotResult {
    /// Its last commit passed.
    Passed,
    /// What failed fails on main as well: every work of it waits for main.
    Held,
    /// The commit of the work of this number is the first of the lot that fails.
    Failed { red: u64 },
}

/// A lot the work was in, over the cells of its bar ([`Summary::bar`]), from the first to the last: what a block of the
/// bar says on pointing at it. A lot with no verdict yet is the one the work is in now.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BarLot {
    pub from: u64,
    pub to: u64,
    pub works: Vec<u64>,
    pub result: Option<LotResult>,
    pub steps: Option<u32>,
}

/// The lot the work is in now where no verdict has been taken on it yet: the list the work is in, unless the work's latest
/// verdict was taken after the list was written, which gives the lot as a verdict.
fn lot_now(work: &Work, own: &Option<driver::OwnLot>) -> Option<driver::OwnLot> {
    let own = own.as_ref()?;
    let judged = work
        .records
        .lot_checks
        .last()
        .is_some_and(|checked| checked.at > own.at);
    (!judged).then(|| own.clone())
}

impl LotResult {
    fn of(outcome: work::LotOutcome) -> LotResult {
        match outcome {
            work::LotOutcome::Passed => LotResult::Passed,
            work::LotOutcome::Held => LotResult::Held,
            work::LotOutcome::Failed { red } => LotResult::Failed { red },
        }
    }
}

impl BarLot {
    /// The lots the work was in that reach the cells laid out over `over`, from the earliest, each over the cells its time
    /// reaches: a verdict from the start of the run of the check that took it to the verdict, the lot the work is in now
    /// from when its list was written to the end of the bar.
    fn all(work: &Work, tally: &Tally, now: Option<&driver::OwnLot>, over: (u64, u64)) -> Result<Vec<BarLot>, Broken> {
        let (from, until) = over;
        let span = until.saturating_sub(from);
        if span == 0 {
            return Ok(Vec::new());
        }
        // The cell the time falls in, the time held to the span the cells are laid out over.
        let cell = |time: u64| ((time.clamp(from, until) - from) * BAR_CELLS / span).min(BAR_CELLS - 1);
        let mut lots = Vec::new();
        let starts = &tally.detail().started;
        for checked in (work.records.lot_checks.back()).take_while(|checked| {
            // The verdicts back from the latest, as far as one whose time is before the cells.
            work.time_of(checked.at).is_none_or(|time| time.0 >= from)
        }) {
            let judged = time_at(work, checked.at, "the verdict on a lot")?;
            let run = checked.check.run;
            let start = starts
                .get(&run)
                .and_then(|&i| work.records.started.get(i))
                .ok_or_else(|| Broken(format!("run {} never started", run.0)))?;
            let began = time_at(work, start.at, &format!("the start of run {}", run.0))?;
            lots.push(BarLot {
                from: cell(began.0),
                to: cell(judged.0),
                works: checked.check.works.clone(),
                result: Some(LotResult::of(checked.check.outcome)),
                steps: Some(checked.check.steps),
            });
        }
        lots.reverse();
        if let Some(lot) = now {
            lots.push(BarLot {
                from: cell(time_at(work, lot.at, "the list of the lot the work is in")?.0),
                to: cell(until),
                works: lot.works.iter().map(|work| work.0).collect(),
                result: None,
                steps: None,
            });
        }
        Ok(lots)
    }
}

/// When the entry at this place was added; a fault of the records, said, where it has no time, which every entry the
/// store gives has ([`Work::time_of`]). `what` says which entry.
fn time_at(work: &Work, at: Seq, what: &str) -> Result<Time, Broken> {
    work.time_of(at)
        .ok_or_else(|| Broken(format!("{what}, at {}, has no time", at.0)))
}

/// What the owner's words said to a line, or about a question, would reach now, as the engine chooses it: the cell,
/// or why no cell can take them, when they are not sent (crate `engine`, module `spoken`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Speaking {
    pub to: SpokenTo,
    /// The cell the words would reach; none where no cell can take them.
    pub cell: Option<String>,
    /// Why no cell can take them, in words; none where one can.
    pub refused: Option<String>,
}

/// What the owner's words are said to.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum SpokenTo {
    /// A line of the work's flow.
    Line { line: String },
    /// A cell of the work's flow, by its id.
    Cell { cell: String },
}

impl SpokenTo {
    fn taken(self) -> engine::spoken::To {
        match self {
            SpokenTo::Line { line } => engine::spoken::To::Line(line),
            SpokenTo::Cell { cell } => engine::spoken::To::Cell(CellId(cell)),
        }
    }
}

impl Speaking {
    /// Where the owner's words would go now, to each line of the work's flow and to each cell the owner can speak to:
    /// a line one of whose cells takes them, and no other (principle who-asks-can-be-spoken-to).
    fn all(kept: &Kept) -> Vec<Speaking> {
        let spoken_to = (kept.flow.cells.iter()).filter(|c| engine::spoken::spoken_to(kept.flow, &c.id));
        let lines = (kept.flow.lines.keys())
            .filter(|line| spoken_to.clone().any(|c| c.line.as_ref() == Some(*line)))
            .map(|line| SpokenTo::Line { line: line.clone() });
        let cells = spoken_to.clone().map(|c| SpokenTo::Cell { cell: c.id.to_string() });
        (lines.chain(cells))
            .map(|to| {
                let chosen = engine::spoken::receiver(kept.flow, kept.work, &to.clone().taken());
                Speaking {
                    to,
                    // default: the cell is none where the receiver is refused, and the refusal is given beside it.
                    cell: chosen.as_ref().ok().map(|cell| cell.to_string()),
                    refused: chosen.err().map(|why| driver::no_one_clause(&kept.flow.waits, &why)),
                }
            })
            .collect()
    }
}

/// A question put to the owner, as it stands: its latest version, with the keys a return writes it with, and the
/// owner's answer to that version, where there is one.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QuestionPage {
    pub name: String,
    /// The cell it belongs to.
    pub cell: String,
    /// The version an answer names: the number of the latest among the versions of its cell's questions; none where it
    /// has none, as a question of a cell with no questions of its own.
    pub version: Option<u64>,
    /// The engine itself asked it, and not the cell's agent.
    pub engine: bool,
    pub waits: bool,
    /// The latest version withdraws it, for this reason; none while it stands.
    pub withdrawn: Option<String>,
    /// What it asks, its options and the one it recommends, counted from one; of a question withdrawn, what it last
    /// asked, none where no version that asked is kept.
    pub ask: Option<String>,
    pub options: Vec<WayPage>,
    pub recommends: Option<u64>,
    /// The owner's answer to the version `ask` is of: the latest, or of a question withdrawn the last that asked.
    pub answer: Option<AnswerPage>,
    /// The architect's remark on it, the latest, on whichever of its versions; none while it has none.
    pub remark: Option<RemarkPage>,
    /// The basis of a live reservation, where it is not already the displayed remark.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reservation: Option<RemarkPage>,
    /// What the architect's remark says the version awaits: `overseer`, another project's name or an item as `#n`;
    /// none where it says nothing, or the question is answered.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub awaits: Option<String>,
    /// Why its cell does not run now, said as a stalled work says it, where its condition does not hold; none while it
    /// does. A question of a cell that does not run holds the work at no cell.
    #[serde(default)]
    pub skipped: Option<String>,
}

/// An option of a question.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WayPage {
    pub does: String,
    pub follows: String,
}

/// The answer to a version of a question: the option taken, counted from one, and why where said.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AnswerPage {
    pub option: u64,
    /// The answer's place in the work.
    pub at: u64,
    /// The time of the answer in milliseconds since the start of 1970, where it was kept.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub time: Option<u64>,
    pub why: Option<String>,
    /// Who answered, where that was kept.
    #[serde(default)]
    pub actor: Option<work::Actor>,
    /// The place of the version of the cell's questions the engine wrote with the answer, at the place right after it,
    /// which a step of the work's history names; none where the cell has no questions of its own.
    #[serde(default)]
    pub wrote: Option<u64>,
}

/// The architect's remark on a question: the version it is on, by its number among the versions of the questions of the
/// cell the question belongs to, none where that version is another cell's; when it was written, in milliseconds since
/// the start of 1970; and what it says.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RemarkPage {
    pub version: Option<u64>,
    pub at: u64,
    pub text: String,
    /// Who wrote it, where that was kept.
    #[serde(default)]
    pub actor: Option<work::Actor>,
}

impl QuestionPage {
    /// How many of `questions` the owner may answer ahead ([`QuestionPage::is_ahead`]).
    pub(crate) fn ahead(questions: &[QuestionPage], waits: &[Wait]) -> usize {
        (questions.iter()).filter(|q| q.is_ahead(waits)).count()
    }

    /// Whether the owner may answer it ahead: it stands to be answered ([`QuestionPage::open`]) and holds the work at
    /// nothing that `waits` lists, with no wait of the key `answer-<name>`. The item window reads a question so, from
    /// the work's page and the work's waits, to draw it as holding the work or not; what `wf-agents wait` names of them
    /// is what the page counts.
    pub(crate) fn is_ahead(&self, waits: &[Wait]) -> bool {
        self.open() && !(waits.iter()).any(|w| w.key == format!("answer-{}", self.name))
    }

    /// Whether it stands to be answered, now or ahead: it is not withdrawn, asks something, and is of a version an
    /// answer names and not answered.
    pub(crate) fn open(&self) -> bool {
        self.withdrawn.is_none() && self.ask.is_some() && self.version.is_some() && self.answer.is_none()
    }

    /// Whether its latest version has a remark of the architect's.
    pub fn remarked(&self) -> bool {
        (self.remark.as_ref()).is_some_and(|remark| remark.version.is_some() && remark.version == self.version)
    }

    /// Each question of the work, as it stands, numbered as the version the work is on names each cell's questions.
    pub(crate) fn all(kept: &Kept<'_>) -> Result<Vec<QuestionPage>, Broken> {
        let work = kept.work;
        let skipped = decide::skipped(&kept.flow.flow, &work.records);
        (decide::questions::questions(&work.records).into_iter())
            .map(|(name, q)| {
                // A question the work names and does not keep is no question with nothing to ask: the work's page
                // cannot be worked out.
                let kept_of = |version: &decide::Questioned| {
                    work.question(version).ok_or_else(|| {
                        Broken(format!(
                            "the work keeps no question {name} at place {}, which its records name",
                            version.at.0
                        ))
                    })
                };
                let latest = kept_of(q.latest)?;
                let why = match latest {
                    work::Question::Withdrawn { why, .. } => Some(why.clone()),
                    work::Question::Asked { .. } => None,
                };
                let withdrawn = why.or_else(|| q.latest.withdrawn.then(String::new));
                // What a withdrawn question shows is what it last asked, with the answer to that asking: an answer to a
                // version before it answered something else.
                let (asked, answer) = match withdrawn {
                    None => (Some((q.latest, latest)), q.answer),
                    Some(_) => match decide::questions::last_asked(&work.records, name) {
                        Some((version, answer)) => (Some((version, kept_of(version)?)), answer),
                        None => (None, None),
                    },
                };
                let (ask, options, recommends) = match asked {
                    Some((
                        _,
                        work::Question::Asked {
                            ask,
                            options,
                            recommends,
                            ..
                        },
                    )) => {
                        let options = (options.iter())
                            .map(|o| WayPage {
                                does: o.does.clone(),
                                follows: o.follows.clone(),
                            })
                            .collect();
                        (Some(ask.clone()), options, *recommends)
                    }
                    Some((_, work::Question::Withdrawn { .. })) | None => (None, Vec::new(), None),
                };
                // Why its cell does not run says why a question that stands holds nothing: one answered or withdrawn
                // holds nothing and has nothing to be answered, so it says none.
                let skipped = match (skipped.get(&q.latest.cell), q.unanswered()) {
                    (Some(keys), true) => {
                        let on: Vec<CellKey> = (keys.iter())
                            .map(|key| key_of(kept, key))
                            .collect::<Result<_, Broken>>()?;
                        Some(skipped_words(&kept.flow.waits.stalled, &q.latest.cell.to_string(), &on))
                    }
                    _ => None,
                };
                let show_remark = |remark: &work::Remark| -> Result<RemarkPage, Broken> {
                    Ok(RemarkPage {
                        version: kept.question_version(&q.latest.cell, remark.version),
                        at: (work.time_of(remark.at))
                            .ok_or_else(|| {
                                Broken(format!(
                                    "the work has no time its remark on the question {name} was written at, at place {}",
                                    remark.at.0
                                ))
                            })?
                            .0,
                        text: remark.text.clone(),
                        actor: actor_of(work, remark.at),
                    })
                };
                let latest_remark = work::remark::latest(work, name);
                let remark = latest_remark.map(show_remark).transpose()?;
                let reservation = work::remark::reservation_on(work, q.latest.at)
                    .filter(|saved| q.unanswered() && Some(*saved) != latest_remark)
                    .map(show_remark)
                    .transpose()?;
                Ok(QuestionPage {
                    name: name.to_string(),
                    cell: q.latest.cell.to_string(),
                    version: kept.question_version(&q.latest.cell, q.latest.at),
                    engine: q.latest.engine,
                    waits: q.latest.waits,
                    withdrawn,
                    ask,
                    options,
                    recommends,
                    answer: answer.map(|a| AnswerPage {
                        option: a.option,
                        at: a.at.0,
                        time: work.time_of(a.at).map(|time| time.0),
                        why: a.why.clone(),
                        actor: actor_of(work, a.at),
                        // The engine writes the answer into the cell's questions in the same act, at the next place.
                        wrote: (kept.question_version(&q.latest.cell, a.at)).map(|_| a.at.0 + 1),
                    }),
                    remark,
                    reservation,
                    awaits: work::remark::awaits_on(work, q.latest.at)
                        .filter(|_| q.unanswered())
                        .map(store::awaits_words),
                    skipped,
                })
            })
            .collect()
    }
}

/// A cell now: why it would run, and the blocks it reads.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CellDetail {
    pub cell: String,
    /// What is new to the cell: why it would run were the walk to reach it with nothing holding it; empty where
    /// nothing is.
    pub needs: Vec<Cause>,
    /// The blocks that run it, in the order it lists them.
    pub inputs: Vec<Input>,
}

/// Why a cell runs.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum Cause {
    /// It had no record, as a run started before a cell ran only for what is new says.
    NoRecord,
    /// The block is new to the cell. `worked_from` is the version the cell last worked from as the run began, by its
    /// number: the latest of the one it consumed, one it wrote and one the owner ruled on, which a message to it names
    /// alike; for a cause recorded before that was recorded, the `was` it recorded, the one it consumed. `behind` says
    /// every new version was written by a cell after this one.
    Changed {
        block: String,
        worked_from: Option<u64>,
        behind: bool,
    },
    /// The results of the halts its earlier runs rested at are all in.
    Results { halts: Vec<u64> },
}

/// A block that runs a cell, as the cell consumed it and as it is now.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Input {
    pub block: String,
    /// The block's current version, by its number; none where it has none.
    pub current: Option<u64>,
    /// Whether the block is new to the cell.
    pub changed: bool,
}

/// A block with its versions.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Block {
    pub name: String,
    /// How many versions it has, those the page is not given among them. Without a default: an engine that does not
    /// say it is refused, rather than read as having none.
    pub count: u64,
    /// How many of its versions hold something (`Version::empty`), those the page is not given among them: what the
    /// window says of a section's earlier versions. Without a default, as `count`.
    pub held: u64,
    /// The cell whose runs wrote every version of it that holds something, where one cell alone did; none where the
    /// owner or the outside wrote one of them, or two cells did, or none holds anything: what the window reads of whom a
    /// section of the card is.
    pub writer: Option<String>,
    /// How many lines its latest version that holds something has, counted as its file's `most_lines` counts them
    /// ([`flow::lines`]), of a block whose file says the most lines a version holds: what a folded section of the card
    /// says of it, beside that bound. None of any other block, where no version holds anything, or of a block given
    /// alone, as on a page of its versions.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lines: Option<u64>,
    pub versions: Vec<Version>,
}

/// A version of a block: one write of it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Version {
    /// The place of the entry that wrote it, which orders it among the work's steps and names none of them.
    pub at: u64,
    /// Its number among the versions of its block, the first being 1, which names it.
    pub number: u64,
    pub time: u64,
    pub by: Writer,
    /// The version at which the meaning it has last changed, by its number: itself, or an earlier one; none where the
    /// block has said nothing yet, as of a first version handed in as changing nothing.
    pub meaning: Option<u64>,
    /// The block's value, where it is a choice.
    pub value: Option<String>,
    /// The cell it is said to, where a record kept before a cell's words were its own says one: as the owner's entry of
    /// the one record of what is said was.
    pub said_to: Option<String>,
    /// How long its content is, in characters; none where it cannot be read.
    pub chars: Option<usize>,
    /// Why its content cannot be read, where it cannot. Left out where it can.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unreadable: Option<String>,
    /// Whether it holds nothing, as the engine recorded it and a test of content reads it.
    pub empty: bool,
    /// Whether it is a cell's reply to the owner, as the one definition of a reply says ([`driver::news::replies`]).
    #[serde(default)]
    pub reply: bool,
    /// Whether it is no news to the owner: it holds nothing, the item is not followed, it stands at or before what the
    /// owner cleared, or it was written from outside the work (the engine's own records of what came from elsewhere, and
    /// the owner's words to a cell, which the engine writes so); of a cell's reply, whether the owner has read it.
    #[serde(default)]
    pub read: bool,
    /// Whether it is the owner's words to a cell that the cell has been told: a run of the cell the block is the words
    /// of started from this version or a later one, or had one put into its round ([`driver::news::taken_of`]). False
    /// of a version that is no words to a cell, and of one no run has been told of.
    #[serde(default)]
    pub taken: bool,
    /// Of a cell's reply, the number of the owner's words among the block's versions that it answers: the latest of them
    /// the run that wrote it was told of, which the replies before it did not answer already
    /// ([`driver::news::Said::replies_to`]). None of any other version, and of a reply that answers none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub replies_to: Option<u64>,
}

/// What the owner's page is told of a version of a work beside its record: whether it is a cell's reply to the owner,
/// whether it is the owner's words a cell was told, and whether the owner has not read it, read for the versions the
/// page shows alone from what the driver keeps of the work's words blocks ([`driver::news::Words`]) and the owner's read
/// marks.
struct Told<'k> {
    words: &'k driver::news::Words,
    /// Whether the item is followed: of one that is not, no reply is unread.
    followed: bool,
    /// What reads whether a message is read, read once for the page ([`work::conversation::Reading`]).
    reading: work::conversation::Reading<'k>,
}

impl<'k> Told<'k> {
    fn of(kept: &Kept<'k>, words: &'k driver::news::Words) -> Told<'k> {
        Told {
            words,
            followed: kept.work.records.followed(),
            reading: work::conversation::Reading::of(kept.work),
        }
    }

    /// Whether the block's version at this place is a cell's reply to the owner ([`driver::news::replies_of`]).
    fn reply(&self, block: &BlockId, at: Seq) -> bool {
        self.words.of(block).is_some_and(|said| said.is_reply(at))
    }

    /// Whether the version is the owner's words its cell was told ([`driver::news::taken_of`]): a person's or the
    /// outside's version at or before the latest version a run of the cell was told of.
    fn taken(&self, block: &BlockId, version: &VersionView) -> bool {
        matches!(version.by, decide::Writer::Person | decide::Writer::Outside)
            && self.words.of(block).is_some_and(|said| said.takes(version.at))
    }

    /// The number of the owner's words among the block's versions that the reply at this place answers
    /// ([`driver::news::Said::replies_to`]).
    fn replies_to(&self, records: &Records, block: &BlockId, at: Seq) -> Option<u64> {
        let owner = self.words.of(block)?.replies_to(at)?;
        records.number(block, owner)
    }

    /// Whether the owner has not read the reply at this place of the block: the item is followed and the reply not read,
    /// as the owner's news counts it ([`driver::news::news`]).
    fn unread_reply(&self, block: &BlockId, at: Seq) -> bool {
        let heard = decide::Heard::Reply {
            block: block.clone(),
            at,
        };
        self.followed && !self.reading.is_read(&heard)
    }
}

/// The version of the block as the owner's page gives it, numbered among the block's versions as the walk reads them
/// (`versions`), which hold it.
fn version_of(
    kept: Kept<'_>,
    told: &Told<'_>,
    block: &BlockId,
    versions: &[VersionView],
    version: &VersionView,
) -> Result<Version, Broken> {
    let number = number_among(versions, block, version.at)?;
    let meaning = (version.meaning.map(|at| number_among(versions, block, at))).transpose()?;
    version_numbered(kept, told, block, version, number, meaning)
}

/// The version of the block as the page shows it ([`version_of`]), with its number among the block's versions and the
/// number of the version its meaning is from, where it has one.
fn version_numbered(
    kept: Kept<'_>,
    told: &Told<'_>,
    block: &BlockId,
    version: &VersionView,
    number: u64,
    meaning: Option<u64>,
) -> Result<Version, Broken> {
    let work = kept.work;
    let by = writer_of(kept, block, version)?;
    let reply = told.reply(block, version.at);
    let (chars, unreadable) = chars(work, block, version.at)?;
    Ok(Version {
        at: version.at.0,
        number,
        time: time(work, version.at)?,
        read: version.empty
            || match reply {
                // A reply is read as the owner reads it, message by message.
                true => !told.unread_reply(block, version.at),
                false => !driver::news::is_new(work, version.at, version.by == decide::Writer::Outside),
            },
        by,
        meaning,
        value: version.value.clone(),
        said_to: said_to(work, block, version),
        chars,
        unreadable,
        empty: version.empty,
        reply,
        taken: told.taken(block, version),
        replies_to: told.replies_to(&work.records, block, version.at),
    })
}

/// How many lines the latest of these versions of a block that holds something has, as `content` gives it by its place,
/// counted as a block's `most_lines` counts them ([`flow::lines`]); none of a block whose file bounds no lines
/// (`bounded`), or where no version holds anything.
fn lines_of(bounded: bool, versions: &[Version], content: impl Fn(u64) -> Option<Arc<str>>) -> Option<u64> {
    let latest = (versions.iter().rev()).find(|version| bounded && !version.empty)?;
    content(latest.at).map(|text| flow::lines(&text) as u64)
}

impl Block {
    /// The block of this name with these versions, in the order they were written: how many it has, how many hold
    /// something, and the one cell that wrote each of those, where one did.
    fn of(block: &BlockId, versions: Vec<Version>) -> Block {
        let holding: Vec<&Version> = versions.iter().filter(|version| !version.empty).collect();
        let cell = |version: &&Version| match &version.by {
            Writer::Run { cell, .. } => Some(cell.clone()),
            Writer::Owner | Writer::Architect { .. } | Writer::Session { .. } | Writer::Unknown | Writer::Outside => {
                None
            }
        };
        let writers: BTreeSet<Option<String>> = holding.iter().map(cell).collect();
        let writer = match writers.len() {
            1 => writers.into_iter().next().flatten(),
            _ => None,
        };
        Block {
            name: block.to_string(),
            count: versions.len() as u64,
            held: holding.len() as u64,
            writer,
            lines: None,
            versions,
        }
    }
}

/// Who wrote a version of a block, as a round is told it: of a person's write, by words to a cell or by an answer, the
/// owner, the architect (who writes for the owner), a session by its name, or no one, where the work kept none; the
/// outside, or an act of the engine; or a cell.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum Writer {
    Owner,
    /// The architect of the named project, in the engine; no session's name makes it the architect.
    Architect {
        project: String,
    },
    Session {
        name: String,
    },
    /// A person wrote it, and the work kept no one for it: a thing done before who did it was kept.
    Unknown,
    Outside,
    /// A cell, by this run of it.
    Run {
        run: u64,
        cell: String,
    },
}

impl Writer {
    /// Whether a person wrote it: the owner, the architect, a session, or one the work kept no one for.
    pub fn by_a_person(&self) -> bool {
        matches!(
            self,
            Writer::Owner | Writer::Architect { .. } | Writer::Session { .. } | Writer::Unknown
        )
    }
}

/// One thing that happened to a work.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum Step {
    /// A cell ran.
    Run(Run),
    /// A person or the outside wrote a block.
    Wrote {
        at: u64,
        time: u64,
        block: String,
        by: Writer,
        /// Whether the write changed the block's meaning.
        changed: bool,
        value: Option<String>,
        chars: Option<usize>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        unreadable: Option<String>,
        /// Who wrote it, where a person did and it was kept, and the reason they gave for a text.
        #[serde(default)]
        actor: Option<work::Actor>,
        #[serde(default)]
        why: Option<String>,
    },
    /// An owner or overseer let the waiting exchange continue.
    ReleaseExchange {
        at: u64,
        time: u64,
        sender: String,
        recipient: String,
        version: u64,
        #[serde(default)]
        actor: Option<work::Actor>,
        #[serde(default)]
        why: Option<String>,
    },
    /// The cell was let go on at its limit, for this reason where whoever let it go on gave one. Which person did is
    /// `actor`, where it was kept.
    LetGo {
        at: u64,
        time: u64,
        cell: String,
        #[serde(default)]
        actor: Option<work::Actor>,
        #[serde(default)]
        why: Option<String>,
    },
    /// The work was paused: by a person, or by the engine itself for this reason. Which person is `actor`, where it
    /// was kept.
    Paused {
        at: u64,
        time: u64,
        by: Pauser,
        why: Option<String>,
        #[serde(default)]
        actor: Option<work::Actor>,
    },
    /// The work was let on again, for this reason where whoever let it on gave one. Which person did is `actor`, where
    /// it was kept.
    Resumed {
        at: u64,
        time: u64,
        #[serde(default)]
        actor: Option<work::Actor>,
        #[serde(default)]
        why: Option<String>,
    },
    /// The identified owner wait was withdrawn while the work stayed paused.
    OwnerWaitWithdrawn {
        at: u64,
        time: u64,
        pause: u64,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        item_question: Option<u64>,
        #[serde(default)]
        actor: Option<work::Actor>,
    },
    /// The work's item was cancelled, for this reason where whoever cancelled it gave one.
    Cancelled {
        at: u64,
        time: u64,
        why: Option<String>,
        #[serde(default)]
        actor: Option<work::Actor>,
    },
    /// The work's item was ended as merged by a pull request outside the engine, for this reason where whoever ended it
    /// gave one. The pull request is shown once, as the work's own (`Summary::pull`).
    MergedOutside {
        at: u64,
        time: u64,
        why: Option<String>,
        #[serde(default)]
        actor: Option<work::Actor>,
    },
    /// The work's item, cancelled, was reopened, for this reason: the work runs again as its item stands in the running
    /// scope and by its holds.
    Reopened {
        at: u64,
        time: u64,
        why: String,
        #[serde(default)]
        actor: Option<work::Actor>,
    },
    /// A new session of the line began, or begins with the line's next round, for this reason.
    Session {
        at: u64,
        time: u64,
        line: String,
        why: SessionWhy,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        actor: Option<work::Actor>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        reason: Option<String>,
    },
}

/// Why a line began a new session.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum SessionWhy {
    Batch,
    /// The context of the line's session, as its last round ended, reached the installation's number, in tokens, its
    /// line's file saying that its session is not compacted; the records kept before hold sessions begun for a size
    /// past a limit the engine held every line to.
    Limit {
        context: u64,
        limit: u64,
    },
    /// The line's rounds run with another agents' program than this one, which the session was begun with.
    Program {
        was: String,
    },
    /// The line's rounds run on another model than this one, which the session was begun on.
    Model {
        was: String,
    },
    /// What a new session of the line would begin with, its system prompt or its form of return, is not what its
    /// session began with, or cannot be made; with the tokens of context of the session it left, where one was told.
    Changed {
        context: Option<u64>,
    },
    /// The line's rounds run under another account than the session was begun under.
    Account,
    /// The owner asked for one.
    Owner,
    Architect,
    /// The service's safety check flagged the line's last round.
    Flagged,
    /// The run guard stopped the line's last round, which only records from before the guard was removed hold.
    Guarded,
    /// The line's last round failed for a prompt too long for the model.
    TooLong,
    /// The agents' program no longer had the session the line was in.
    Lost,
    /// The agents' program compacted the line's session during a round.
    Compacted,
}

impl SessionWhy {
    pub(crate) fn of(why: &Why) -> SessionWhy {
        match why {
            Why::Limit { context, limit } => SessionWhy::Limit {
                context: *context,
                limit: *limit,
            },
            Why::Program { was } => SessionWhy::Program { was: was.clone() },
            Why::Model { was } => SessionWhy::Model { was: was.clone() },
            Why::Changed { context } => SessionWhy::Changed { context: *context },
            Why::Account { .. } => SessionWhy::Account,
            Why::Owner => SessionWhy::Owner,
            Why::Batch => SessionWhy::Batch,
            Why::Architect => SessionWhy::Architect,
            Why::Flagged => SessionWhy::Flagged,
            Why::Guarded => SessionWhy::Guarded,
            Why::TooLong => SessionWhy::TooLong,
            Why::Lost => SessionWhy::Lost,
            Why::Compacted => SessionWhy::Compacted,
        }
    }
}

/// One run of a cell.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Run {
    pub run: u64,
    pub cell: String,
    /// The place of the entry that started it.
    pub at: u64,
    pub time: u64,
    /// Why the cell ran.
    pub because: Vec<Cause>,
    /// The version of each block it reads or may write that it started from; none where the block had no version.
    pub basis: Vec<Basis>,
    /// Its rounds, in order.
    pub rounds: Vec<Round>,
    /// Its halts, in the order they were made.
    pub halts: Vec<HaltRow>,
    /// How it ended; none while it is open.
    pub end: Option<RunEnd>,
    /// What its rounds that ended took.
    pub spent: Spent,
}

/// A block a run started from, at this version, by its number.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Basis {
    pub block: String,
    pub version: Option<u64>,
}

/// An ask to end a round while its agent was at work.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AskedToEnd {
    /// Who asked, where it was kept.
    pub actor: Option<work::Actor>,
    pub why: String,
    /// Whether the round had come back before the stop reached it, so that what came back was taken.
    pub came_back_first: bool,
}

/// Whether a round came back with what is taken: calls it asks for or work it hands in. One that failed, for whatever
/// cause, gave nothing to take.
fn came_back(back: Option<&Back>) -> bool {
    matches!(back, Some(Back::Asked { .. } | Back::HandedIn { .. }))
}

/// One round of a run.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Round {
    /// Which round of the run it is, the first being one.
    pub number: usize,
    pub began: u64,
    /// When it ended; none while it is under way.
    pub ended: Option<u64>,
    /// What it was given.
    pub given: Given,
    /// What came back; none while it is under way, and for a round that ended after its run was abandoned, when
    /// what came back was dropped.
    pub back: Option<Back>,
    /// What it took; none while it is under way.
    pub spent: Option<Spent>,
    /// The context it ended with, in tokens; none while it is under way and where it is not known.
    pub context: Option<u64>,
    /// How often its session was compacted during it.
    pub compactions: u32,
    /// The session of its line it runs in; none for a round of a cell that is not on a line, as an engine's act is.
    /// Worked out for a work's page only, as are its tries.
    pub session: Option<RoundSession>,
    /// Each try of it the records hold, in order; none for a try that began before tries were recorded.
    pub tries: Vec<RoundTry>,
    /// Who asked to end this round while its agent was at work, and why; none where no one asked.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub asked_to_end: Option<AskedToEnd>,
    /// What the last try of a round that failed because its prompt was too long was sent. Worked out for a work's page
    /// only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sent: Option<Sent>,
    /// How it missed its session's prompt cache, where it did. Worked out for a work's page only, as are its tries.
    pub missed: Option<Missed>,
    /// Whether what it took was worked out from its calls at the models' prices, its program having printed no result
    /// to say it, as of a round that crashed: an estimate. Worked out for a work's page only.
    #[serde(default)]
    pub estimated: bool,
    /// What it cost and how long it took, or has taken so far while it is under way, against the lines of their
    /// history. Worked out for a work's page only.
    #[serde(default)]
    pub judged: Judged,
}

/// What a round cost and how long it took against the lines of their history, as they stood when it began: worked out
/// whenever it is read, and stopping nothing (principle `judged-by-own-history`).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Judged {
    /// What it cost, in millionths of a dollar, against what rounds of its kind on its model cost: none while it is
    /// under way, for a round of an act, which costs nothing, and where too few rounds tell the line.
    pub cost: Option<Against>,
    /// How long it took, or has taken so far while it is under way, in milliseconds: none where too few rounds tell
    /// the line.
    pub time: Option<Against>,
}

/// A measure against the line of its history.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Against {
    /// The measure: millionths of a dollar for a cost, milliseconds for a time, bytes for a size.
    pub value: u64,
    /// Its line, in the same units.
    pub line: Line,
    /// Whether the measure is past its line.
    pub past: bool,
}

/// The line of a measure's history, which stands past the largest of the values of its kind that are left once the top
/// one in twenty is set aside, by as much as that is past their median.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Line {
    /// Where it stands, in the measure's units, to the nearest whole one.
    pub value: u64,
    /// How many values gave it.
    pub samples: usize,
    /// What gave it.
    pub scope: Scope,
}

impl Line {
    pub(crate) fn of(line: &driver::history::Line) -> Line {
        Line {
            value: line.value.round() as u64,
            samples: line.samples,
            scope: Scope::of(line.scope),
        }
    }
}

/// What gave a line.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Scope {
    /// The rounds of the cell.
    Cell,
    /// Every agent's round of the flow.
    Flow,
    /// The calls of the tool.
    Tool,
    /// The rounds of the line.
    Line,
    /// The work's own past days.
    Days,
}

impl Scope {
    pub(crate) fn of(scope: driver::history::Scope) -> Scope {
        match scope {
            driver::history::Scope::Cell => Scope::Cell,
            driver::history::Scope::Flow => Scope::Flow,
            driver::history::Scope::Tool => Scope::Tool,
            driver::history::Scope::Line => Scope::Line,
            driver::history::Scope::Days => Scope::Days,
        }
    }
}

impl Against {
    pub(crate) fn of(against: &driver::judged::Against) -> Against {
        Against {
            value: against.value.round() as u64,
            line: Line::of(&against.line),
            past: against.past(),
        }
    }
}

impl Judged {
    pub(crate) fn of(round: &driver::judged::Round) -> Judged {
        Judged {
            cost: round.cost.as_ref().map(Against::of),
            time: round.time.as_ref().map(Against::of),
        }
    }
}

/// How a round missed its session's prompt cache: it went on in its session within the cache's lifetime, and its first
/// call read from the cache less than half of what the session held.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Missed {
    /// The tokens its first call read from the cache.
    pub read: u64,
    /// The tokens its session held.
    pub held: u64,
    /// What comes before the session's messages in the prompt and differs from the call before, by name: the cause by
    /// design; none where nothing does, and the miss is a fault of wf-agents unless `unknown`.
    pub differs: Vec<String>,
    /// Whether the records do not say why it missed: none of the parts differs by what they hold, and they do not hold
    /// what both calls were given, or the first prompt is shorter than what the session held with no compaction
    /// recorded.
    pub unknown: bool,
}

/// The session of its line a round runs in.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RoundSession {
    pub line: String,
    /// Which of the line's sessions it is, as the records count them: the line's first is none.
    pub number: u32,
}

/// What a try was sent: the characters of the whole message, where kept, and each thing filled into its session.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Sent {
    pub message: Option<u64>,
    pub parts: Vec<SentPart>,
}

/// One thing filled into a session, and how many characters it is, where the records say.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SentPart {
    pub what: String,
    pub chars: Option<u64>,
}

/// What the last try of the round was sent, of these fillings, with the results' lengths by halt.
fn sent_of(
    work: &work::Work,
    round: (RunId, usize),
    attempt: usize,
    fills: &[usize],
    results: &BTreeMap<u64, u64>,
) -> Result<Sent, Broken> {
    let message = (work.measured.iter())
        .rfind(|m| (m.run, m.round, m.attempt) == (round.0, round.1, attempt))
        .map(|m| m.measures.given);
    let version = |block: &BlockId, at: Seq| -> Result<(u64, Option<u64>), Broken> {
        let chars = (work.contents.get(&(block.clone(), at)))
            .and_then(|content| counted(content.read()).0)
            // default: a version that cannot be read is listed with its length not recorded.
            .and_then(|chars| u64::try_from(chars).ok());
        Ok((numbered(&work.records, block, at)?, chars))
    };
    let mut parts = Vec::new();
    for &position in fills {
        for fill in &work.filled[position].fills {
            let (what, chars) = match fill {
                FillOf::Part { part, chars, .. } => (format!("the {part} part of the message"), *chars),
                FillOf::ProjectNotice { chars, .. } => ("the project notice".to_string(), Some(*chars)),
                FillOf::Whole { block, version: at } => {
                    let (number, chars) = version(block, *at)?;
                    (format!("{block} version {number}"), chars)
                }
                FillOf::Change {
                    block,
                    version: at,
                    since,
                } => {
                    let (number, chars) = version(block, *at)?;
                    let since = numbered(&work.records, block, *since)?;
                    (
                        format!("{block} version {number}, as changed since version {since}"),
                        chars,
                    )
                }
                FillOf::Results(halts) => {
                    for halt in halts {
                        parts.push(SentPart {
                            what: format!("the result of halt {}", halt.0),
                            chars: results.get(&halt.0).copied(),
                        });
                    }
                    continue;
                }
                FillOf::SentBack { round } => (format!("why round {round} was sent back"), None),
            };
            parts.push(SentPart { what, chars });
        }
    }
    Ok(Sent { message, parts })
}

/// A try of a round, as the records hold it: what it ran on, and what was filled into its session.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RoundTry {
    /// Its number in its round, the first being one.
    pub attempt: usize,
    pub ran: RanOn,
    /// Each time something was filled into its session, in order, what was: what the session lacked of what the
    /// round's cell is given, as the flow's files name it. A try is filled again where its session is begun anew under
    /// it.
    pub filled: Vec<Vec<Fill>>,
}

/// One thing filled into a session, as the flow's files name it, each version by its number.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum Fill {
    /// A part of the message that the session keeps, by its `part` in the flow's message.
    Part { part: String },
    /// A version of a datum of the cell's context, whole.
    Whole { block: String, version: u64 },
    /// A version of a datum, as what changed in it since an earlier version, which the session held.
    Change { block: String, version: u64, since: u64 },
    /// The results of these halts.
    Results { halts: Vec<u64> },
    /// Why what the round of this number of the same run returned was sent back.
    SentBack { round: usize },
}

/// What a round is given.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum Given {
    /// The first round: the cell's task.
    Task,
    /// The results of the halts the round before rested at.
    Results { halts: Vec<u64> },
    /// Why what the round before handed in was sent back.
    SentBack { unmet: Vec<Unmet> },
}

/// Why what came back does not meet what the flow requires: the key its words have in `[faults]` of
/// `agents/return/sent_back.toml`, and what was recorded of it, each value under its name, as the file writes them.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Unmet {
    pub key: String,
    pub values: Vec<UnmetValue>,
}

/// A value recorded of a thing wrong with a return, under the name of its field.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct UnmetValue {
    pub name: String,
    pub value: String,
}

/// What came back at the end of a round.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum Back {
    /// Calls were asked for.
    Asked { asks: Vec<Ask> },
    /// These blocks were handed in.
    HandedIn { blocks: Vec<Handed> },
    /// Nothing came back: the round failed, for this reason, of this kind of cause; `resets` says when the usage limit
    /// it reached resets, where the round's report said.
    Failed {
        why: String,
        failure: Failure,
        resets: Option<u64>,
    },
}

/// What an agent asks for at the end of a round.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum Ask {
    Tool { name: String, input: String },
    Question { who: Person, question: String },
}

/// A block as a round hands it in, without its content.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Handed {
    pub block: String,
    /// Whether the run says the change matters to the cells that read the block.
    pub matters: bool,
    pub value: Option<String>,
    /// None, with `unreadable` saying why, where its content cannot be read.
    pub chars: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unreadable: Option<String>,
}

/// A halt of a run: a call of a tool, a limit the run reached, or a wait of the engine's.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HaltRow {
    pub halt: u64,
    pub what: Halt,
    /// Who answered the question halt or let the run go on at its limit, where the engine kept the act.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub actor: Option<work::Actor>,
    /// When it was made.
    pub made: u64,
    /// When it had its result; none while it has none.
    pub done: Option<u64>,
    /// How long its result is, in characters; none while it has none, and none where the work does not hold its
    /// result, as one of a tool whose results are not kept once the engine read the work from the store again.
    pub chars: Option<usize>,
    /// Why the call's result cannot be read, where it cannot: it then has no count. Left out where it can.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unreadable: Option<String>,
    /// Where the call has its result and the work does not hold it, the try of a round whose message gave the result,
    /// as the records of what was filled into the sessions say: the page shows the result as that message gave it.
    /// None, and left out, where the work holds the result, or no try was given it yet.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sent_in: Option<TryOf>,
    /// How long a call of a tool took, or has taken so far while it has no result, in milliseconds, against the line
    /// of the calls of its tool as it stood when it was made. Worked out for a work's page only.
    #[serde(default)]
    pub time: Option<Against>,
    /// How long the result of a call of a tool is, in bytes, as the engine keeps it and tells an agent it is cut,
    /// against the line of the results of the calls of its tool as it stood when it was made: none while it has no
    /// result. Worked out for a work's page only.
    #[serde(default)]
    pub size: Option<Against>,
}

/// A try of a round of a run, the round's first being one and the try's first in its round being one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TryOf {
    pub run: u64,
    pub round: usize,
    pub attempt: usize,
}

/// How a run ended.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum RunEnd {
    /// It finished, and wrote these blocks: each is the version of its block written at `at`.
    Finished { at: u64, time: u64, writes: Vec<Handed> },
    /// It was abandoned, and wrote nothing; with why, where the engine says why it abandoned it, as of an act whose
    /// result was discarded (`[abandoned]` of the flow's waits words).
    Abandoned {
        at: u64,
        time: u64,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        why: Option<String>,
    },
}

/// The content of a version of a block, the version by its number.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VersionPage {
    pub block: String,
    pub number: u64,
    pub content: String,
}

/// One round in full: the results it was given and the content of each block it handed in.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RoundPage {
    pub run: u64,
    pub number: usize,
    /// The results it was given, where it was given results: each halt with its result.
    pub results: Vec<HaltPage>,
    /// The content of each block it handed in, where it handed blocks in, in the order it gave them.
    pub handed: Vec<HandedContent>,
}

/// The content of a block a round handed in.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HandedContent {
    pub block: String,
    pub content: String,
}

/// What a round was told and what came back of it, each try in order, as its carrier kept them; no try where it kept
/// nothing, as of a round of the engine's own acts.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ToldPage {
    pub tries: Vec<TryPage>,
    /// How many later tries were left out, those before them being as much as is read of a round.
    pub left_out: usize,
}

/// One try of a round.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TryPage {
    /// The message it was told, as it was written, up to where it was cut.
    pub message: String,
    /// The message's whole length in bytes, where it was cut before its end.
    pub cut: Option<u64>,
    pub back: TryBack,
    /// What it ran on as it began; none where the records say nothing of it, as of an act of the engine's own.
    pub ran: Option<RanOn>,
}

/// What a try of an agent's round ran on, as the work's records say it was when the try began, or, for a try kept
/// before tries were recorded, as its carrier kept it beside the try.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RanOn {
    pub level: String,
    pub model: String,
    /// That level's reasoning effort.
    pub effort: Option<String>,
}

/// The projects the installation names, by their names in order: those an item may be added to.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectsPage {
    pub names: Vec<String>,
}

impl ProjectsPage {
    /// The page of these projects.
    pub fn of(projects: &Projects) -> ProjectsPage {
        ProjectsPage {
            names: projects.names().to_vec(),
        }
    }
}

/// Changes of items whoever plans the work asks for together, for one reason: made in the order given, each judged
/// against what those before it make, all of them or none.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ItemChanges {
    /// Why they are made, in a sentence: kept with each.
    pub why: String,
    pub changes: Vec<ChangeAsked>,
}

/// A change of an item, as whoever plans the work asks for it. Each kind is a struct, as an [`Act`] is.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum ChangeAsked {
    /// The item is given this title, in the owner's language; its merge is named by a line its work writes.
    Title { item: u64, title: String },
    /// The item is put at this level, among those the settings name and at most the highest an item may be at.
    Level { item: u64, level: String },
    /// The item comes to depend on this one, until its work ends: a work that has started waits for it where it stands.
    DependsOn { item: u64, on: u64 },
    /// The item no longer depends on this one, until its work ends.
    NoLongerDependsOn { item: u64, on: u64 },
    /// The item's dependency on this one becomes that one's main one, until the item's work ends: the owner's page
    /// draws that one whole under the item.
    Main { item: u64, on: u64 },
    /// The item comes to carry this tag.
    Tag { item: u64, tag: String },
    /// The item no longer carries this tag.
    Untag { item: u64, tag: String },
    /// The item comes to continue this branch or pull request, or, with none, to continue nothing, until its work's
    /// branch is made.
    Continues { item: u64, continues: Option<Continues> },
    /// The item is pinned to this account, by its name, or, with none, to none: every round of its work runs under it.
    Account { item: u64, account: Option<String> },
    /// The item's work stops, or stops no more, before the check that precedes the merge, until the owner lets it
    /// merge.
    HoldsBeforeMerge { item: u64, holds: bool },
    /// The item's work goes first, or goes no more first, in its project's queue to check and merge: the next lot lists
    /// it ahead of the works that wait without this, and it passes every check as they do.
    QueueFirst { item: u64, first: bool },
    /// The item is put on hold, for this reason: its work begins no round until it is let go on, nor does any item of its
    /// project only items on hold wait for. A project's root is refused.
    Hold { item: u64, why: String },
    /// The item's own hold is lifted. An item not put on hold itself is refused.
    Unhold { item: u64 },
    /// The item is moved, among what the item `under` depends on, before the item `before`, first where `first` says,
    /// or else last: the free slots of a project go to its items in that order.
    Order {
        item: u64,
        under: u64,
        before: Option<u64>,
        #[serde(default)]
        first: bool,
    },
    /// The item is cancelled: nothing of its work goes on.
    Cancel { item: u64 },
    /// The item is ended as merged by this pull request, which was merged outside the engine: nothing of its work goes
    /// on, and the item is never reopened.
    MergedOutside { item: u64, pull: u64 },
    /// The item, cancelled, is reopened: its work goes on from its records where its item runs.
    Reopen { item: u64 },
}

/// The layer of an item, the items it depends on that have not ended, put in this order, for one reason: made as the
/// moves of an item that put it so, all of them or none, and refused where the order is not the layer's.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct LayerOrdered {
    /// Why it is made, in a sentence: kept with each move.
    pub why: String,
    /// The item whose layer it is.
    pub item: u64,
    /// The items of the layer, each once, in the order they are to stand in.
    pub items: Vec<u64>,
}

/// Whether each change of those asked together changed its item, in the order asked: it was so already where not, as
/// when the item was at that level already; and what the changes say of each item they left with more open children
/// than the warning, each a sentence ([`service::crowded_words`]), left out where there is none.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ItemsChanged {
    pub changed: Vec<bool>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub warnings: Vec<String>,
}

impl ChangeAsked {
    /// The item it changes: of an order, the item whose order of what it depends on it is.
    pub fn item(&self) -> u64 {
        match self {
            ChangeAsked::Order { under, .. } => *under,
            ChangeAsked::Title { item, .. }
            | ChangeAsked::Level { item, .. }
            | ChangeAsked::DependsOn { item, .. }
            | ChangeAsked::NoLongerDependsOn { item, .. }
            | ChangeAsked::Main { item, .. }
            | ChangeAsked::Tag { item, .. }
            | ChangeAsked::Untag { item, .. }
            | ChangeAsked::Continues { item, .. }
            | ChangeAsked::Account { item, .. }
            | ChangeAsked::HoldsBeforeMerge { item, .. }
            | ChangeAsked::QueueFirst { item, .. }
            | ChangeAsked::Hold { item, .. }
            | ChangeAsked::Unhold { item }
            | ChangeAsked::Cancel { item }
            | ChangeAsked::MergedOutside { item, .. }
            | ChangeAsked::Reopen { item } => *item,
        }
    }

    /// The change as the loop takes it, a level being one of these, or why that level is no item's.
    pub fn taken(self, levels: &Levels) -> Result<(ItemNumber, driver::Asked), String> {
        use driver::Asked;
        use store::ItemChange as C;
        let item = ItemNumber(self.item());
        let asked = match self {
            ChangeAsked::Title { title, .. } => {
                levels
                    .title_fits(&title)
                    .map_err(|why| format!("the item's title: {why}"))?;
                Asked::Item(C::Title(title))
            }
            ChangeAsked::Level { level, .. } => Asked::Item(C::Level(
                levels
                    .of_item(Some(&level))
                    .map_err(|why| format!("the item's level: {why}"))?,
            )),
            ChangeAsked::DependsOn { on, .. } => Asked::Item(C::DependsOn(ItemNumber(on))),
            ChangeAsked::NoLongerDependsOn { on, .. } => Asked::Item(C::NoLongerDependsOn(ItemNumber(on))),
            ChangeAsked::Main { on, .. } => Asked::Item(C::Main(ItemNumber(on))),
            ChangeAsked::Tag { tag, .. } => Asked::Item(C::Tagged(tag)),
            ChangeAsked::Untag { tag, .. } => Asked::Item(C::Untagged(tag)),
            ChangeAsked::Continues { continues, .. } => Asked::Item(C::Continues(continues.map(Continues::kept))),
            // The program the account was added for is filled in by the loop, which knows the accounts.
            ChangeAsked::Account { account, .. } => Asked::Item(C::Account(account.map(|account| store::Pin {
                account,
                program: String::new(),
            }))),
            ChangeAsked::HoldsBeforeMerge { holds, .. } => Asked::Item(C::HoldsBeforeMerge(holds)),
            ChangeAsked::QueueFirst { first, .. } => Asked::Item(C::QueueFirst(first)),
            ChangeAsked::Hold { why, .. } => Asked::Item(C::Hold(Some(why))),
            ChangeAsked::Unhold { .. } => Asked::Item(C::Hold(None)),
            ChangeAsked::Order {
                item, before, first, ..
            } => Asked::Item(C::Order {
                item: ItemNumber(item),
                to: match (before, first) {
                    (Some(before), _) => store::Place::Before(ItemNumber(before)),
                    (None, true) => store::Place::First,
                    (None, false) => store::Place::Last,
                },
            }),
            ChangeAsked::Cancel { .. } => Asked::Cancel,
            ChangeAsked::MergedOutside { pull, .. } => Asked::MergedOutside(pull),
            ChangeAsked::Reopen { .. } => Asked::Reopen,
        };
        Ok((item, asked))
    }
}

/// What came back of a try: only what the page shows of what the program printed, never the whole of it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum TryBack {
    /// Nothing that was kept: the try is under way, or it was stopped, never got as far as its program, or its program
    /// printed no result.
    Nothing,
    Returned {
        /// The agent's closing words; none where they are the structured return itself.
        text: Option<String>,
        /// The structured return, as pretty-printed JSON.
        structured: Option<String>,
        /// What the program printed of how the try went, each by the key it printed it under, in the order it
        /// printed them, with its value: a number or a text.
        printed: Vec<(String, serde_json::Value)>,
    },
    /// The program said the try failed, for this reason.
    Failed { why: String },
    /// What was kept of it could not be read, for this reason.
    Unreadable { why: String },
}

/// The system prompt a line's session began with, as it was kept with the session: every round of the session is
/// given it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SystemPage {
    pub line: String,
    /// Which of the line's sessions it is, as the records count them: the line's first is none.
    pub session: u32,
    pub text: String,
}

/// What the agent of a round did from its start, as its program said it as it went: each thing in the order done,
/// every try in order.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DoingPage {
    pub doing: Vec<Done>,
}

/// A thing an agent did, with the try of its round it did it in, the first being one.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Done {
    pub attempt: usize,
    #[serde(flatten)]
    pub doing: Doing,
}

/// A thing an agent was seen doing.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum Doing {
    /// It used the tool of this name, on this where its input names what: a command, a path, a pattern.
    Tool { name: String, on: Option<String> },
    /// It said this; the start of it where it is long.
    Said { text: String },
    /// Its session was being compacted.
    Compacting,
}

impl Fill {
    fn of(fill: &FillOf, records: &Records) -> Result<Fill, Broken> {
        Ok(match fill {
            FillOf::Part { part, .. } => Fill::Part { part: part.clone() },
            FillOf::ProjectNotice { .. } => Fill::Part {
                part: flow::PROJECT_NOTICE.to_string(),
            },
            FillOf::Whole { block, version } => Fill::Whole {
                block: block.to_string(),
                version: numbered(records, block, *version)?,
            },
            FillOf::Change { block, version, since } => Fill::Change {
                block: block.to_string(),
                version: numbered(records, block, *version)?,
                since: numbered(records, block, *since)?,
            },
            FillOf::Results(halts) => Fill::Results {
                halts: halts.iter().map(|halt| halt.0).collect(),
            },
            FillOf::SentBack { round } => Fill::SentBack { round: *round },
        })
    }
}

impl Doing {
    fn of(doing: service::Doing) -> Doing {
        match doing {
            service::Doing::Tool { name, on } => Doing::Tool { name, on },
            service::Doing::Said(text) => Doing::Said { text },
            service::Doing::Compacting => Doing::Compacting,
        }
    }
}

impl Done {
    pub fn of((attempt, doing): (usize, service::Doing)) -> Done {
        Done {
            attempt,
            doing: Doing::of(doing),
        }
    }
}

impl DoingPage {
    pub fn of(done: Vec<(usize, service::Doing)>) -> DoingPage {
        DoingPage {
            doing: done.into_iter().map(Done::of).collect(),
        }
    }
}

impl ChangesPage {
    pub fn of(changes: service::Changes) -> ChangesPage {
        ChangesPage {
            base: changes.base,
            head: changes.head,
            files: (changes.files.into_iter())
                .map(|file| FileChange {
                    path: file.path,
                    added: file.added,
                    removed: file.removed,
                    binary: file.binary,
                })
                .collect(),
        }
    }
}

impl DiffPage {
    pub fn of(diff: service::Diff) -> DiffPage {
        DiffPage {
            path: diff.path,
            diff: diff.text,
            cut: diff.cut,
        }
    }
}

/// A halt with its result.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HaltPage {
    pub halt: u64,
    pub what: Halt,
    /// Its result, as the work reads it (`work::Work::result_text`): of a call of `version`, the version's content;
    /// none while it has none, and none where the work does not hold it, as of a tool whose results are not kept once
    /// the engine read the work from the store again: the call's row says which try was given it
    /// ([`HaltRow::sent_in`]).
    pub result: Option<String>,
}

/// What the owner does to a work on the pages, and what the owner or the architect does to it by a command. Each kind
/// is a struct, those with no field too, so that a field it does not know is refused: a kind with no field at all would
/// take any.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum Act {
    /// Writes a block people write: what the item is about, an opinion for a cell, a choice.
    Write {
        block: String,
        content: String,
        /// The block's value, where it is a choice.
        value: Option<String>,
        /// Why the text is written, which a text written needs: a version of what the item is about is not rewritten
        /// with no reason. A choice written by its value alone needs none.
        #[serde(default)]
        why: Option<String>,
    },
    /// Lets the cell go on at its limit.
    LetGo { cell: String },
    /// Release only this exchange at its first withheld input.
    ReleaseExchange {
        sender: String,
        recipient: String,
        version: u64,
    },
    /// Lets the run at its limit go on, as the engine's own result of this halt.
    GoOn { halt: u64 },
    /// Lets the work on again from the engine's pause, saying why where a reason is given: the owner's page gives none.
    Resume {
        #[serde(default)]
        why: Option<String>,
    },
    /// Cancels the work's item, saying why where a reason is given, such as the item it was joined into.
    Cancel {
        #[serde(default)]
        why: Option<String>,
    },
    /// Ends the agent's round of the work that is under way, to have the run given it again, saying why: the owner's
    /// act, or the overseer's for them.
    EndRound { why: String },
    /// Cancels a measurement of a call of the tests under way, by its name and, where the call names it more than once,
    /// its place among those it names, saying why: the owner's act, or the overseer's for them.
    CancelMeasure {
        call: u64,
        name: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        place: Option<usize>,
        why: String,
    },
    /// Answers a version of a question, the one the page shows, by its number among the versions of its cell's
    /// questions, taking an option, counted from one.
    Answer {
        question: String,
        version: u64,
        option: u64,
        /// Why a session answers for the owner; the page sends none.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        why: Option<String>,
    },
    /// Chooses an option of this question in the item's talk.
    AnswerItemQuestion {
        message: u64,
        version: u64,
        option: u64,
        /// Why the overseer answers for the owner; the page sends none.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        why: Option<String>,
    },
    /// Says words to a cell of the work's flow, or to a line of it: to the cell the engine chooses, which the work's
    /// page shows (`speaking`), and which the act answers with ([`Said`]).
    Say { to: SpokenTo, words: String },
    /// Writes the architect's remark on a version of a question, by its number among the versions of its cell's
    /// questions, for the owner to read with it.
    Remark {
        question: String,
        version: u64,
        text: String,
    },
    /// Follows the work's item, saying why where a reason is given: what is written to it from now on is new to the
    /// owner. An item followed already is left as it is.
    Follow {
        #[serde(default)]
        why: Option<String>,
    },
    /// Stops following the work's item, saying why where a reason is given.
    Unfollow {
        #[serde(default)]
        why: Option<String>,
    },
    /// Clears what is new in the sections of the work's item's card: all that was written up to this place, which the
    /// summary's `seen` says, is read. A place the work has not reached is refused.
    Clear { upto: u64 },
    /// Marks a message of the work's item's conversation read or unread. An item not followed, and a message the work
    /// does not have, are refused.
    Mark { of: Message, read: bool },
}

/// A message of an item's conversation, as an act names it: a cell's reply to the owner's words, by its words block and
/// the place of the entry that wrote it, or a message of the architect in the item's talk, by its number.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum Message {
    Reply { block: String, at: u64 },
    Talk { n: u64 },
}

impl Message {
    fn taken(self) -> decide::Heard {
        match self {
            Message::Reply { block, at } => decide::Heard::Reply {
                block: BlockId(block),
                at: Seq(at),
            },
            Message::Talk { n } => decide::Heard::Talk { n },
        }
    }
}

/// A fork of a round's session asked by whoever plans the work (design document `testing`, 27): the round, the run's
/// last that ended where none is named, the question, and the block of its return the fork writes its answer in.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ForkAsked {
    #[serde(default)]
    pub round: Option<usize>,
    pub question: String,
    pub into: String,
    /// The caller knows how to read a page and use the continuation.
    #[serde(default)]
    pub paged_later_rounds: bool,
}

/// What a fork answered, as the engine's carrier gives it ([`service::Forked`]).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ForkPage {
    /// The block of its return the fork was asked to write its answer in.
    pub into: String,
    /// Its return, as JSON text, where it wrote one; else nothing.
    pub answer: Option<String>,
    /// What its program said at its end.
    pub text: String,
    /// What it cost, in millionths of a dollar.
    pub usd_micros: u64,
    /// What its first call read from the cache and its whole prompt, and what the session held as the fork began, in
    /// tokens, where each is known.
    pub read: Option<u64>,
    #[serde(default)]
    pub first_context: Option<u64>,
    /// Whether the program compacted the session before that call, so that the fork went on in a summary.
    #[serde(default)]
    pub compacted_first: bool,
    pub held: Option<u64>,
    /// How many minutes before the cache had let go what the fork begins with, where it had: since the last call that
    /// read it, more than the cache's life had passed.
    pub expired: Option<u64>,
    #[serde(flatten)]
    pub omitted: ForkLaterPage,
    /// The file the answer is kept in, on the engine's machine.
    pub kept: String,
    /// The account the fork ran under.
    pub account: String,
    /// Why that is the account in use and not the one the session ran under, whose cache holds the session, where it
    /// is.
    pub instead: Option<ForkInstead>,
    /// How many processes its program left running in its group as it ended, which were stopped.
    #[serde(default)]
    pub left: usize,
}

/// One page of the rounds the fork left out, beginning after the round asked of.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ForkLaterPage {
    pub round: (u64, usize),
    #[serde(rename = "later")]
    pub rounds: Vec<(u64, usize)>,
    pub remaining: usize,
    pub next: Option<String>,
}

impl<'de> Deserialize<'de> for ForkLaterPage {
    fn deserialize<D: serde::Deserializer<'de>>(decoder: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        struct Fields {
            round: (u64, usize),
            later: Vec<(u64, usize)>,
            remaining: usize,
            next: Option<String>,
        }

        let Fields {
            round,
            later,
            remaining,
            next,
        } = Fields::deserialize(decoder)?;
        if remaining > 0 && next.as_deref().is_none_or(|mark| mark.trim().is_empty()) {
            return Err(serde::de::Error::custom(
                "The fork page reports more omitted rounds without a continuation mark.",
            ));
        }
        Ok(Self {
            round,
            rounds: later,
            remaining,
            next,
        })
    }
}

impl From<service::ForkLaterPage> for ForkLaterPage {
    fn from(later: service::ForkLaterPage) -> Self {
        Self {
            round: (later.round.0.0, later.round.1),
            rounds: later
                .page
                .rounds
                .into_iter()
                .map(|(run, round)| (run.0, round))
                .collect(),
            remaining: later.page.remaining,
            next: later.next.map(|mark| {
                let service::ForkLaterMark {
                    work: WorkNumber(work),
                    round: (RunId(run), round),
                    through: Seq(through),
                    offset,
                } = mark;
                format!("{work}-{run}-{round}-{through}-{offset}")
            }),
        }
    }
}

pub(crate) fn fork_later_mark(text: &str) -> Option<service::ForkLaterMark> {
    fn take<T: std::str::FromStr>(parts: &mut std::str::Split<'_, char>) -> Option<T> {
        // default: an invalid number makes the whole continuation invalid.
        parts.next()?.parse().ok()
    }

    let mut parts = text.split('-');
    let work = take(&mut parts)?;
    let run = take(&mut parts)?;
    let round = take(&mut parts)?;
    let through = take(&mut parts)?;
    let offset = take(&mut parts)?;
    parts.next().is_none().then_some(service::ForkLaterMark {
        work: WorkNumber(work),
        round: (RunId(run), round),
        through: Seq(through),
        offset,
    })
}

/// Why a fork ran under the account in use and not the one its session last ran under: that one was removed, the
/// session ran under none, or that one is at its usage limit.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum ForkInstead {
    Removed { account: String },
    NoAccount,
    AtLimit { account: String },
}

/// The round a fork preview is asked of: the run's last that ended where none is named.
#[derive(Debug, Deserialize)]
pub struct PreviewAsked {
    #[serde(default)]
    pub round: Option<usize>,
}

/// What a fork of a round would find, as the engine's carrier gives it ([`service::ForkPreview`]).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ForkPreviewPage {
    pub run: u64,
    pub round: usize,
    /// What the session held as the round ended, in tokens, where it is known.
    pub held: Option<u64>,
    pub cache: ForkCacheState,
    /// The lowest and highest a fork may cost, in millionths of a dollar, where it is known.
    pub estimate_usd_micros: Option<(u64, u64)>,
    /// The blocks `into` may name.
    pub blocks: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "camelCase")]
pub enum ForkCacheState {
    Alive,
    Expired { minutes: u64 },
    Removed { account: String },
    AtLimit { account: String },
    Pinned { account: String },
    Unknown,
}

impl From<service::ForkPreview> for ForkPreviewPage {
    fn from(preview: service::ForkPreview) -> Self {
        Self {
            run: preview.round.0.0,
            round: preview.round.1,
            held: preview.held,
            cache: match preview.cache {
                service::PreviewCache::Alive => ForkCacheState::Alive,
                service::PreviewCache::Expired(minutes) => ForkCacheState::Expired { minutes },
                service::PreviewCache::Removed(account) => ForkCacheState::Removed { account },
                service::PreviewCache::AtLimit(account) => ForkCacheState::AtLimit { account },
                service::PreviewCache::Pinned(account) => ForkCacheState::Pinned { account },
                service::PreviewCache::Unknown => ForkCacheState::Unknown,
            },
            estimate_usd_micros: preview.estimate,
            blocks: preview.blocks,
        }
    }
}

impl ForkPage {
    pub fn of(forked: service::Forked, later: service::ForkLaterPage) -> ForkPage {
        ForkPage {
            into: forked.into,
            answer: forked.answer,
            text: forked.text,
            usd_micros: forked.took.usd_micros,
            read: forked.read,
            first_context: forked.first_context,
            compacted_first: forked.compacted_first,
            held: forked.held,
            expired: forked.expired,
            omitted: later.into(),
            kept: forked.kept,
            account: forked.account,
            instead: forked.instead.map(|instead| match instead {
                service::Instead::Removed(account) => ForkInstead::Removed { account },
                service::Instead::NoAccount => ForkInstead::NoAccount,
                service::Instead::AtLimit(account) => ForkInstead::AtLimit { account },
            }),
            left: forked.left,
        }
    }
}

/// What the act that says the owner's words answers with: the cell the engine gave them to.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Said {
    pub reached: String,
    /// The cell the work is held at, where it is held back and the words wait until it goes on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub held_at: Option<String>,
}

/// An item the owner adds, with its work, which begins no round until the running scope of its project has it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NewItem {
    pub title: String,
    /// The level it is given; with none, the level the installation adds an item at where it is given none.
    #[serde(default)]
    pub level: Option<String>,
    /// The project it belongs to, one the installation names.
    pub project: String,
    /// The items it depends on, of its own project or another.
    pub depends_on: Vec<u64>,
    /// The tags it carries; none where none is given.
    #[serde(default)]
    pub tags: Vec<String>,
    /// The branch or pull request its work starts from; none where it starts from the head of main.
    #[serde(default)]
    pub continues: Option<Continues>,
    /// The name of the flow its work runs on.
    pub flow: String,
    /// What is written for it as it is added, each a block people write.
    pub writes: Vec<NewWrite>,
    /// Whether the owner follows it from the start: the command line sets it, so that what the architect adds is in the
    /// items the owner follows; the owner's page does not.
    #[serde(default)]
    pub follow: bool,
    /// The items it stands under: each comes to depend on it as it is added. An item is added under at least one, or
    /// as a root.
    #[serde(default)]
    pub under: Vec<u64>,
    /// Whether it is added as a root of the tree, which only an item whose flow says its items stand at a root
    /// (`root = true` in its `flow.toml`) may be.
    #[serde(default)]
    pub root: bool,
}

/// The engine as a whole: the program it runs, the slots of each project, the running scope, and the stop it was asked
/// for.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Engine {
    /// The launch of the engine that answers: none where an engine too old to say answers.
    #[serde(default)]
    pub running: Option<Running>,
    /// Distinct items an exit would interrupt. Older engines do not say.
    #[serde(default)]
    pub items_in_flight: Option<usize>,
    /// The slots of each project, in the order of the projects' names.
    pub slots: Vec<ProjectSlots>,
    /// Which items are open in the running scope, which says which items run: none where an engine too old to say
    /// answers.
    #[serde(default)]
    pub scope: RunningScope,
    /// Whether the sessions of works that wait are kept warm: the engine's own state, which the owner switches, on
    /// until they switch it off.
    pub keep_warm: bool,
    /// Whether the architects answer the questions put to the owner: the engine's own state, which the owner switches,
    /// off until they switch it on.
    #[serde(default)]
    pub architect_answers: bool,
    /// The stop the engine was asked for, while it stands: no new agent round begins, and the engine ends once what
    /// is under way has, or at once.
    #[serde(default)]
    pub stopping: Option<Stopping>,
}

/// The slots of a project: how many of its started works may hold one at once, and how many hold one, more than there
/// are slots where the slots were fewer when the engine started again or were made fewer since.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectSlots {
    pub project: String,
    pub slots: u64,
    pub taken: u64,
}

impl ProjectSlots {
    /// The slots of each project as the driver holds them, in the order of the projects' names.
    pub fn of(driver: &Driver) -> Vec<ProjectSlots> {
        (driver.slots().into_iter())
            .map(|(project, slots)| ProjectSlots {
                project,
                slots: slots.slots as u64,
                taken: slots.taken as u64,
            })
            .collect()
    }

    /// How many of the project's slots are free: none where as many are taken as there are, or more.
    pub fn free(&self) -> u64 {
        self.slots.saturating_sub(self.taken)
    }
}

/// The launch of the engine that answers: the program it runs, as the program says its version and the commit it was
/// built from, and since when it has run.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Running {
    pub program: String,
    /// When the launch began, in milliseconds.
    pub since: u64,
}

/// A stop of the engine that stands: since when it was asked for, whether at once, and what the owner chose for the
/// works going on when the engine starts again (`Held` or `GoOn`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Stopping {
    pub since: u64,
    pub at_once: bool,
    pub works: store::OnRestart,
}

/// The items open in the running scope, by their numbers, and whether they are the root of every project: everything
/// runs that is not on hold. None open, nothing runs.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RunningScope {
    pub open: Vec<u64>,
    pub whole: bool,
}

/// What an open did, the answer to an open: the command line says it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Opened {
    /// The projects with items that came to run, by name.
    pub projects: Vec<OpenedProject>,
    /// The items of other projects that items which came to run wait for and that do not run, by number.
    pub awaited: Vec<Awaited>,
    /// The item whose hold keeps the item opened from running, where one item was opened and is on hold.
    pub held: Option<u64>,
}

/// The items of a project that came to run by an open.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OpenedProject {
    pub project: Option<String>,
    pub running: usize,
    /// How many of them wait for items they depend on.
    pub waiting: usize,
}

/// An item of another project that an item which came to run waits for, and that does not run.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Awaited {
    pub item: u64,
    pub project: Option<String>,
    /// The item whose hold it is on, or none where it is outside the running scope.
    pub hold: Option<u64>,
}

impl Opened {
    pub fn of(opened: service::Opened) -> Opened {
        Opened {
            projects: (opened.projects.into_iter())
                .map(|p| OpenedProject {
                    project: p.project,
                    running: p.running,
                    waiting: p.waiting,
                })
                .collect(),
            awaited: (opened.awaited.into_iter())
                .map(|a| Awaited {
                    item: a.item.0,
                    project: a.project,
                    hold: a.hold.map(|h| h.0),
                })
                .collect(),
            held: opened.held.map(|h| h.0),
        }
    }
}

/// What is done to the engine as a whole through its interface, each kind a struct as an [`Act`] is: opening and closing
/// every project and the switch that keeps sessions warm are the owner's on the pages, an item opened or closed alone is
/// asked for on the command line, and the stop is asked for there too, by whoever installs a new build, which closes
/// the running scope as every start does. The owner's
/// restart on the Settings view is a stop of its own route (`POST /api/v1/settings/restart`), which checks the settings
/// first and keeps the owner's choice for the works with the stop.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum EngineAct {
    /// Opens the item in the running scope, or the root of every project where none is named: what it depends on in its
    /// project, directly or through running items, runs where it is not on hold. Answered with [`Opened`].
    Open {
        #[serde(default)]
        item: Option<u64>,
    },
    /// Closes the item in the running scope, or every item where none is named: what it brought into the scope runs no
    /// more unless another open item brings it. A round under way ends, and a check or merge under way goes on to its end.
    Close {
        #[serde(default)]
        item: Option<u64>,
    },
    /// Keeps the sessions of works that wait warm, or keeps them so no longer, as `on` says: one act for a switch the
    /// owner sets either way, so that it says where the switch now stands and not which way it was moved.
    KeepWarm { on: bool },
    /// Lets the architects answer the questions put to the owner, as their rules say, or does not, as `on` says.
    ArchitectAnswers { on: bool },
    /// Stops the engine: no new agent round begins from then, and it ends once what is under way has ended, or, where
    /// `now`, at once, cutting that off.
    Stop { now: bool },
}

/// A block written as an item is added.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NewWrite {
    pub block: String,
    pub content: String,
    pub value: Option<String>,
}

/// The item and the work that were added, with what the add says of each item it left with more open children than
/// the warning, each a sentence ([`service::crowded_words`]), left out where there is none.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Added {
    pub item: u64,
    pub work: u64,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub warnings: Vec<String>,
}

/// What a cancel of a work answers with where it left an item with more open children than the warning: what it says
/// of each, a sentence ([`service::crowded_words`]).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Warned {
    pub warnings: Vec<String>,
}

/// What is said of each item an act left with more open children than the warning, each a sentence.
pub fn warnings(crowded: &[service::Crowded]) -> Vec<String> {
    crowded.iter().map(service::crowded_words).collect()
}

/// Something happened: these works grew, an item was added where `items`, the copies of the database changed where
/// `copies`, the accounts, their usage or their usage limits changed where `accounts`, and an observation was added or
/// changed where `observations`. What an agent's round under way has come to so far changed where `going`: no work's
/// records hold it, and a notice that holds it alone names no work and sets no other flag, so that the page's parts that
/// read a work, the items or the engine have nothing to read for it; only `GET /api/v1/system/under-way` shows it. What the
/// engine read of a project's nightly workflows changed where `nightly`, and which projects' mains are red or could not be
/// read where `main`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Changed {
    pub works: Vec<u64>,
    pub items: bool,
    pub copies: bool,
    pub accounts: bool,
    pub observations: bool,
    #[serde(default)]
    pub going: bool,
    /// What the engine read of a project's nightly workflows changed. Left out where it did not.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub nightly: bool,
    /// Which projects' mains are red or could not be read, or since when, changed. Left out where it did not.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub main: bool,
}

/// Why something asked of the interface was refused, in words.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Refusal {
    pub error: String,
    /// Where the engine stopped as it was asked: whether what was asked was kept before it stopped, and so is not to
    /// be asked again. Left out of every other refusal, where nothing was kept.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kept: Option<bool>,
}

/// What a work's summary says of what the work did, where its card shows it (`@did`): the place of its latest change,
/// and the part as new where its latest doing stands after what the owner read of an item they follow; neither where
/// the card does not show it, so that no other work's summary changes.
pub(crate) fn did_of(kept: &Kept<'_>, detail: &driver::history::Detail) -> (Option<u64>, Option<Region>) {
    let card = driver::news::card_of(kept);
    let did = flow::CardPart::Did;
    if !card.contains(&flow::CardEntry::Part(did)) {
        return (None, None);
    }
    let latest = detail.did.last().map(|(at, _)| *at);
    let new = driver::news::part_is_new(kept.work, &card, did, latest).then(|| Region::Part {
        part: did.name().trim_start_matches(flow::CardPart::MARK).to_string(),
    });
    (detail.did_changed.map(|at| at.0), new)
}

/// What a work's records name and the work does not hold, in words.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Broken(pub String);

impl Item {
    /// The item of this kept work with its work in brief, as the driver holds them and what holds every work at once
    /// says, its rounds at these levels, at this time; what git says of the work is not in it ([`Summary::saw`]). A work
    /// whose summary cannot be worked out is given with what is certain of it ([`Summary::broken`]), so that it keeps
    /// no other item from being given.
    pub(crate) fn of(kept: Kept<'_>, driver: &Driver, every: &EveryWork<'_>, levels: &Levels, now: Time) -> Item {
        let mut work = Summary::worked_out(kept, driver, every, now);
        work.at_levels(levels, kept.item, kept.flow);
        Item::with(kept.item, work, driver, every)
    }

    /// The same of a work as the pages read it among many: of one that ended, from what is kept of it.
    pub(crate) fn of_listed(
        of: &Shown<'_>,
        driver: &Driver,
        every: &EveryWork<'_>,
        levels: &Levels,
        now: Time,
    ) -> Item {
        match of {
            Shown::Whole(kept) => Item::of(*kept, driver, every, levels, now),
            Shown::Ended(listed, ended) => {
                Item::with(listed.item, ended.summary(driver, listed, levels, now), driver, every)
            }
        }
    }

    /// The item with its work in brief, as the items stand among the others.
    fn with(item: &store::Item, work: Summary, driver: &Driver, every: &EveryWork<'_>) -> Item {
        Item {
            number: item.number.0,
            title: item.title.clone(),
            level: item.level.clone(),
            project: item.project.clone(),
            added: item.added.0,
            depends_on: item.depends_on.iter().map(|on| on.0).collect(),
            main_dependent: driver.main_dependent(item.number).map(|main| main.0),
            tags: item.tags.clone(),
            continues: item.continues.as_ref().map(Continues::of),
            account: item.account.as_ref().map(Pin::of),
            holds_before_merge: item.holds_before_merge,
            queue_first: QueueFirst::of(item),
            order: item.order.iter().map(|on| on.0).collect(),
            hold: ItemHold::of(every.standings(), item.number),
            work,
        }
    }
}

impl FirstItem {
    /// What the item was as it was added, added by whom `added_by` says.
    pub fn of(item: &store::Item, added_by: Option<work::Actor>) -> FirstItem {
        let first = &item.first;
        FirstItem {
            title: first.title.clone(),
            level: first.level.clone(),
            depends_on: first.depends_on.iter().map(|on| on.0).collect(),
            tags: first.tags.clone(),
            continues: first.continues.as_ref().map(Continues::of),
            by: added_by,
        }
    }
}

impl ItemChange {
    /// A change the store keeps of an item, as the pages read it.
    pub fn of(change: &store::Change) -> ItemChange {
        ItemChange {
            time: change.at.0,
            why: change.why.clone(),
            by: change.by.clone(),
            what: ItemChanged::of(&change.what),
        }
    }
}

impl ItemChanged {
    /// What a change the store keeps did, as the pages read it.
    pub fn of(what: &store::ItemChange) -> ItemChanged {
        match what {
            store::ItemChange::Title(title) => ItemChanged::Title { title: title.clone() },
            store::ItemChange::Level(level) => ItemChanged::Level { level: level.clone() },
            store::ItemChange::DependsOn(on) => ItemChanged::DependsOn { item: on.0 },
            store::ItemChange::NoLongerDependsOn(on) => ItemChanged::NoLongerDependsOn { item: on.0 },
            store::ItemChange::Main(on) => ItemChanged::Main { item: on.0 },
            store::ItemChange::Tagged(tag) => ItemChanged::Tagged { tag: tag.clone() },
            store::ItemChange::Untagged(tag) => ItemChanged::Untagged { tag: tag.clone() },
            store::ItemChange::Continues(continues) => ItemChanged::Continues {
                continues: continues.as_ref().map(Continues::of),
            },
            store::ItemChange::Account(account) => ItemChanged::Account {
                account: account.as_ref().map(Pin::of),
            },
            store::ItemChange::HoldsBeforeMerge(holds) => ItemChanged::HoldsBeforeMerge { holds: *holds },
            store::ItemChange::QueueFirst(first) => ItemChanged::QueueFirst { first: *first },
            store::ItemChange::RepairsMain(failure) => ItemChanged::RepairsMain {
                failure: failure.clone(),
            },
            store::ItemChange::Hold(reason) => ItemChanged::Hold { reason: reason.clone() },
            store::ItemChange::Order { item, to } => ItemChanged::Order {
                item: item.0,
                before: match to {
                    store::Place::Before(before) => Some(before.0),
                    store::Place::First | store::Place::Last => None,
                },
                first: *to == store::Place::First,
            },
        }
    }
}

/// Which state a work is in, the one classification the page and the command line both read, each saying it in its
/// own words.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum State {
    /// Something waits on the owner, whatever the work does otherwise.
    Owner,
    /// An agent's round is under way, or one is about to begin.
    Running,
    /// The work waits for the calls of tools the engine carries out, or for the act of an engine cell under way.
    Calling,
    /// The work waits only for the items its item depends on.
    Items,
    /// The work waits for whoever gives it what it waits for.
    Waiting,
    /// The work stands at its last cell and nothing new runs it: it has nothing to do until something new comes. A
    /// work stands so only where its last cell watches what a person or a source outside the work writes; where only
    /// cells write it, the work is stalled instead.
    Idle,
    /// A pause holds a work that has begun a round.
    Paused,
    /// A pause holds a work that has begun no round.
    NotStarted,
    /// The work's item is on hold, and the hold keeps the work from its next round.
    OnHold,
    /// The work's item is outside the running scope, which keeps the work from its next round.
    OutOfScope,
    /// The records are not those of a work, or nothing can move it.
    Stuck,
    /// The engine could not work out what the work does.
    Broken,
    Merged,
    Cancelled,
    Completed,
}

impl State {
    /// Where the state stands among the states in a count of them: the order the command line says them in. An
    /// exhaustive match, so that a state added is not built until it is given its place.
    pub const fn place(self) -> usize {
        match self {
            State::Owner => 0,
            State::Running => 1,
            State::Calling => 2,
            State::Items => 3,
            State::Waiting => 4,
            State::Idle => 5,
            State::Paused => 6,
            State::NotStarted => 7,
            State::OnHold => 8,
            State::OutOfScope => 9,
            State::Stuck => 10,
            State::Broken => 11,
            State::Merged => 12,
            State::Cancelled => 13,
            State::Completed => 14,
        }
    }

    /// The state of a work that does `now`, waits on the owner for `waits` and has these `cells`, the first of these
    /// that is so: a wait on the owner is `Owner`; a round under way or about to begin is `Calling` where the cell it
    /// stands at carries out a call, else `Running`; a wait is `Calling` where it is for the result of a tool the
    /// engine runs, `Items` where it is for items alone, `Idle` where it is for a new version of what runs the last
    /// cell alone, else `Waiting`; a pause is `Paused` where a round of the work has begun, else `NotStarted`; an
    /// item's hold is `OnHold` and the running scope `OutOfScope`; a fault and a stalled work are `Stuck`; and the rest
    /// by their names.
    pub(crate) fn of(now: &Now, waits: &[Wait], cells: &[CellNow]) -> State {
        if !waits.is_empty() {
            return State::Owner;
        }
        match now {
            Now::Round { cell, .. } => {
                if (cells.iter()).any(|c| c.cell == *cell && c.state == CellState::Calling) {
                    State::Calling
                } else {
                    State::Running
                }
            }
            Now::Next { .. } => State::Running,
            Now::Waits { on, .. } => {
                let tool = |waited: &Waited| {
                    matches!(
                        waited,
                        Waited::Halt {
                            who: None,
                            what: Halt::Tool { .. },
                            ..
                        }
                    )
                };
                if on.iter().any(tool) {
                    State::Calling
                } else if !on.is_empty() && on.iter().all(|waited| matches!(waited, Waited::Items { .. })) {
                    State::Items
                } else if !on.is_empty() && on.iter().all(|waited| matches!(waited, Waited::New { .. })) {
                    State::Idle
                } else {
                    State::Waiting
                }
            }
            Now::Paused { ran, .. } => {
                if *ran {
                    State::Paused
                } else {
                    State::NotStarted
                }
            }
            Now::OnHold { .. } => State::OnHold,
            Now::OutOfScope { .. } => State::OutOfScope,
            Now::Fault { .. } | Now::Stalled { .. } => State::Stuck,
            Now::Broken { .. } => State::Broken,
            Now::Merged { .. } => State::Merged,
            Now::Cancelled { .. } => State::Cancelled,
            Now::Completed { .. } => State::Completed,
        }
    }
}

/// What a work's summary gives of its whole life, read from what the driver keeps as the work's records grow
/// ([`driver::history::Tally`]), not from every run: what it spent, with its keep-warm pings and its forks apart, its
/// first round's begin, and its rounds given a return sent back.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct WholeLife {
    pub(crate) spent: Spent,
    pub(crate) pinged: Spent,
    pub(crate) forked: Spent,
    pub(crate) from: Option<u64>,
    sent_back: usize,
}

impl WholeLife {
    /// The work's whole life as the tally kept it; refused, in the words the work's page refuses its runs with, where
    /// the tally found an entry the page could not read them by.
    pub(crate) fn of(tally: &Tally, work: &Work) -> Result<WholeLife, Broken> {
        let (took, working_ms) = tally.took().map_err(|fault| Broken(fault.to_string()))?;
        Ok(WholeLife {
            spent: Spent::in_all(&took.rounds, working_ms)
                .with(Spent::in_all(&took.pinged.with(took.forked), 0).as_no_round()),
            pinged: Spent::in_all(&took.pinged, 0),
            forked: Spent::in_all(&took.forked, 0),
            // The first entry of the rounds is where the first round began.
            from: (work.records.rounds.first())
                .map(|round| time(work, round.at))
                .transpose()?,
            sent_back: tally.sent_back(),
        })
    }
}

impl Summary {
    /// The work in brief as the driver holds it, at no level: one that cannot be worked out is given with what is
    /// certain of it ([`Summary::broken`]).
    pub(crate) fn worked_out(kept: Kept<'_>, driver: &Driver, every: &EveryWork<'_>, now: Time) -> Summary {
        let number = kept.head.number;
        let incomplete = |broken, waits| {
            let now = Now::after_failed_read(driver, kept, broken);
            Summary::certain(kept, now, waits)
        };
        match viewed_at(driver, number, every.at_once) {
            Ok(view) => match Summary::at_no_level(kept, &view, driver, every, now) {
                Ok(summary) => summary,
                Err(broken) => {
                    let held = driver.held_at(number, every.at_once);
                    incomplete(broken, waits_of(driver, kept, &view, held, every.at_once))
                }
            },
            Err(broken) => incomplete(broken, Vec::new()),
        }
    }

    /// The summary with the levels its work's rounds run at, of what these levels say of its item and flow.
    pub(crate) fn at_levels(&mut self, levels: &Levels, item: &store::Item, flow: &flow::Compiled) {
        (self.level, self.cell_level, self.raise, self.held) =
            levels_of(levels, item.level.as_deref(), flow, &self.now);
    }

    /// The work in brief, from what the driver holds of it, the deciding code's view of it, what every work reads
    /// alike as the driver works it out, and what the driver says of the rest: what holds back the round it would
    /// begin next, where each round or call under way stands, as what carries it out says, and what it waits on the
    /// owner for; its rounds at these levels; at the time `when` by the loop's clock.
    pub(crate) fn of(
        kept: Kept<'_>,
        view: &View,
        driver: &Driver,
        every: &EveryWork<'_>,
        levels: &Levels,
        when: Time,
    ) -> Result<Summary, Broken> {
        let mut summary = Summary::at_no_level(kept, view, driver, every, when)?;
        summary.at_levels(levels, kept.item, kept.flow);
        Ok(summary)
    }

    /// [`Summary::of`], but the levels.
    fn at_no_level(
        kept: Kept<'_>,
        view: &View,
        driver: &Driver,
        every: &EveryWork<'_>,
        when: Time,
    ) -> Result<Summary, Broken> {
        let work = kept.work;
        let number = kept.head.number;
        let held = driver.held_at(number, every.at_once);
        // What covers the work's whole life is read from what the driver worked out as its records grew, not from
        // every run.
        let tally = (driver.tally(number))
            .ok_or_else(|| Broken(format!("the driver shows {number} and has no tally of it")))?;
        let whole = WholeLife::of(tally, work)?;
        let engine = |cell: &CellId| kept.cell(cell).is_some_and(|cell| !cell.agent);
        // A state that cannot be worked out is said as such, and the rest of the summary is worked out as it is.
        let now = Now::of_work(kept, view, held, driver, every);
        // The cell the work waits at for a tool's call the engine runs.
        let calling = match &now {
            Now::Waits { at, on } => (on.iter())
                .any(|waited| {
                    matches!(
                        waited,
                        Waited::Halt {
                            who: None,
                            what: Halt::Tool { .. },
                            ..
                        }
                    )
                })
                .then_some(at.as_str()),
            _ => None,
        };
        // A work that ended stands as its outline has its cells, as its page draws them: why a cell did not run is the
        // walk's reading on a whole flow, which a work on a version no longer installed is not read by.
        let ended = |id: &str| {
            let finished = tally.finished(&CellId::from(id));
            CellNow {
                cell: id.to_string(),
                state: match finished {
                    Some(_) => CellState::Done,
                    None => CellState::NotRun,
                },
                // default: a cell none of whose runs finished has finished none.
                finished: finished.map_or(0, |finished| finished.count),
                record: finished.map(|finished| finished.latest.0),
                open: None,
            }
        };
        let cells: Vec<CellNow> = match &view.decision {
            Decision::Ended(_) => {
                let came_from = |id: &CellId| kept.came_from(id).cloned();
                let outline = OutlineView::of(kept.on.outline(), &kept.flow.card, &work.records, &came_from);
                outline.cells.into_iter().map(|cell| ended(&cell.id)).collect()
            }
            _ => (view.cells.iter())
                .map(|cell| CellNow {
                    cell: cell.cell.to_string(),
                    state: match (&cell.open, cell.applies, cell.record) {
                        (Some(open), ..) if open.under_way && engine(&cell.cell) => CellState::Calling,
                        (Some(open), ..) if open.under_way => CellState::Running,
                        _ if calling == Some(cell.cell.as_str()) => CellState::Calling,
                        (Some(open), ..) if failed(work, tally, open.run) || driver.sends_back(number, open.run) => {
                            CellState::Failed
                        }
                        (Some(_), ..) => CellState::Resting,
                        (None, applies, record) => settled(applies, record.is_some(), !cell.needs.is_empty()),
                    },
                    // default: a cell none of whose runs finished has finished none.
                    finished: tally.finished(&cell.cell).map_or(0, |finished| finished.count),
                    record: cell.record.map(|run| run.0),
                    open: cell.open.as_ref().map(|open| open.run.0),
                })
                .collect(),
        };
        let pull = own_pull(work);
        let waits = waits_of(driver, kept, view, held, every.at_once);
        let ahead = QuestionPage::ahead(&QuestionPage::all(&kept)?, &waits);
        // What is new to the owner, read from what the driver keeps of the work's words and card.
        let words = (driver.words(number))
            .ok_or_else(|| Broken(format!("the driver shows {number} and keeps no words of it")))?;
        let card = (driver.card(number))
            .ok_or_else(|| Broken(format!("the driver shows {number} and keeps no card of it")))?;
        let news = driver::news::of_work(&kept, words, card);
        let (did_changed, did_new) = did_of(&kept, tally.detail());
        let state = State::of(&now, &waits, &cells);
        let end = match view.decision {
            Decision::Ended(end) => Some(end),
            _ => None,
        };
        let drawn = bar(kept, &every.held, tally, when, end);
        let bar_lots = match drawn.over {
            Some(over) => BarLot::all(
                work,
                tally,
                lot_now(work, &driver.own_lot(number, every.at_once)).as_ref(),
                over,
            )?,
            None => Vec::new(),
        };
        Ok(Summary {
            number: kept.head.number.0,
            item: kept.head.item.0,
            flow: kept.head.flow.clone(),
            delivers: delivers(kept),
            root: root(kept),
            added: kept.head.added.0,
            paused: decide::pause(&work.records).map(|pause| Pauser::of(pause.by)),
            paused_by: pause_actor(work),
            leads: driver.leads(number),
            mq: driver.mq_position(number),
            waits,
            ahead,
            followed: news.followed,
            news: (news.sections.iter().map(Region::section)).chain(did_new).collect(),
            unread_messages: (news.unread.iter())
                .map(|heard| Region::message(heard, &work.records))
                .collect::<Result<Vec<_>, _>>()?,
            seen: news.seen.0,
            talked: work::talk::latest(work),
            did_changed,
            now,
            state,
            cells,
            spent: whole.spent,
            pinged: whole.pinged,
            forked: whole.forked,
            last: work.moments.last().map(|moment| moment.at.0),
            from: whole.from,
            bar: drawn.cells,
            bar_span: drawn.span,
            bar_lots,
            sent_back: whole.sent_back,
            level: None,
            cell_level: None,
            raise: None,
            held: None,
            pull,
            // What git says of it is worked out off the loop, after this ([`Summary::saw`]).
            changed: None,
            look_failed: None,
            look_pending: false,
            unreadable: end.is_some() && tally.first_unreadable().is_some(),
            lately: driver.spent_lately(number, when).map(|lately| Lately::of(&lately)),
        })
    }

    /// The work as far as it is certain, where the records the rest of its summary is made from cannot be read, and
    /// why: what its head, its item, its pause, its moments and its pull request say, and the levels its rounds run
    /// at, and what waits on the owner. The current state carries the known fault or the reason the read failed.
    pub(crate) fn broken(kept: Kept<'_>, now: Now, levels: &Levels, waits: Vec<Wait>) -> Summary {
        let mut summary = Summary::certain(kept, now, waits);
        summary.at_levels(levels, kept.item, kept.flow);
        summary
    }

    /// [`Summary::broken`], but the levels.
    fn certain(kept: Kept<'_>, now: Now, waits: Vec<Wait>) -> Summary {
        let work = kept.work;
        let state = State::of(&now, &waits, &[]);
        Summary {
            number: kept.head.number.0,
            item: kept.head.item.0,
            flow: kept.head.flow.clone(),
            delivers: delivers(kept),
            root: root(kept),
            added: kept.head.added.0,
            paused: decide::pause(&work.records).map(|pause| Pauser::of(pause.by)),
            paused_by: pause_actor(work),
            leads: false,
            mq: None,
            now,
            state,
            unreadable: true,
            cells: Vec::new(),
            spent: Spent::default(),
            pinged: Spent::default(),
            forked: Spent::default(),
            last: work.moments.last().map(|moment| moment.at.0),
            from: None,
            bar: String::new(),
            bar_span: None,
            bar_lots: Vec::new(),
            sent_back: 0,
            waits,
            ahead: 0,
            followed: false,
            news: Vec::new(),
            unread_messages: Vec::new(),
            seen: 0,
            talked: work::talk::latest(work),
            did_changed: None,
            level: None,
            cell_level: None,
            raise: None,
            held: None,
            pull: own_pull(work),
            changed: None,
            look_failed: None,
            look_pending: false,
            lately: None,
        }
    }

    /// The summary with why the look at the repository of its work's project could not say what the work changed.
    pub fn look_failed(&mut self, why: String) {
        self.look_failed = Some(why);
    }

    /// The summary with what the repository of its work's project says of the work beside its records: what it
    /// changed, and, where the work keeps no pull request, the one its merge names.
    pub fn saw(&mut self, seen: service::Seen) {
        self.changed = seen.changed.map(|stat| Diffstat {
            files: stat.files,
            added: stat.added,
            removed: stat.removed,
        });
        if self.pull.is_none() {
            self.pull = seen.pull.map(|pull| Pull {
                number: pull.number,
                url: pull.url,
            });
        }
    }
}

/// The pull request the work made itself, the latest: none for a work whose item was ended as merged outside the
/// engine, whose own pull request the engine closed, and whose pull request is the one that merged it, read from the
/// host ([`Summary::saw`]).
pub(crate) fn own_pull(work: &Work) -> Option<Pull> {
    if work.records.merged_outside().is_some() {
        return None;
    }
    (work.pulls.last()).map(|pulled| Pull {
        number: pulled.number,
        url: pulled.url.clone(),
    })
}

/// The work of this summary as the carrier of its project's repository is asked of it for what the summary shows
/// beside the records ([`Summary::saw`]): with what its merge wrote, where it merged and keeps no pull request. None
/// where the driver has no such work.
pub fn asked(driver: &Driver, summary: &Summary) -> Option<service::OfWork> {
    Some(match Shown::number(driver, WorkNumber(summary.number))? {
        Shown::Whole(kept) => service::OfWork::of(&kept, names_pull(&kept, summary).map(read_or_why)),
        Shown::Ended(listed, ended) => ended.asked(&listed),
    })
}

/// What the run that merged the work wrote, where that is what names its pull request: of a work the engine merged that
/// keeps none.
pub(crate) fn names_pull<'k>(kept: &Kept<'k>, summary: &Summary) -> Option<&'k work::Text> {
    match (&summary.pull, &summary.now) {
        (None, Now::Merged { .. }) if kept.work.records.merged_outside().is_none() => merge_wrote(kept),
        _ => None,
    }
}

/// The text, or, where it cannot be read, that it cannot and why, as the entry that shows it says.
pub(crate) fn read_or_why(text: &work::Text) -> String {
    // default: of a text that cannot be read, why.
    text.read().map_or_else(|why| why.to_string(), |text| text.to_string())
}

/// What the run that merged the work wrote, of a work that merged: its latest finished run, the merge's finish being
/// the last of all, as the engine reads where a work merged (`engine::release`), whatever version the work is on; none
/// where it wrote nothing.
fn merge_wrote<'k>(kept: &Kept<'k>) -> Option<&'k work::Text> {
    let records = &kept.work.records;
    let merged = records.finished.iter().max_by_key(|f| f.at)?;
    let write = merged.writes.first()?;
    kept.work.contents.get(&(write.block.clone(), merged.at))
}

/// What the version of the block written at this place says; of one that cannot be read, that it cannot, and why, so
/// that the entry that shows it says so. None where the work has no such version.
pub(crate) fn said_at(work: &Work, block: &BlockId, at: Seq) -> Option<Arc<str>> {
    work.content(block, at)
        // default: of a version that cannot be read the entry that shows it says so and why.
        .unwrap_or_else(|why| Some(why.to_string().into()))
}

/// The level a work's rounds run at, the level of the cell it stands at, how far that cell really runs above its level
/// and what held it below what its line asks ([`Summary::level`], [`Summary::cell_level`], [`Summary::raise`],
/// [`Summary::held`]), by the one rule that gives a round its level: of an item at this level, its work on this flow
/// doing what `now` says.
fn levels_of(
    levels: &Levels,
    item: Option<&str>,
    flow: &flow::Compiled,
    now: &Now,
) -> (Option<String>, Option<String>, Option<u32>, Option<Held>) {
    // default: an item level that is not a level shows no level (not a made-up one), and the refusal in words is given
    // where a round is run.
    let level = levels.of_round(item, 0).ok().map(|round| round.level);
    let cell = now
        .cell()
        .and_then(|cell| (flow.cells.iter()).find(|spec| spec.id.as_str() == cell));
    let agent = cell.filter(|spec| spec.kind == Kind::Agent);
    // default: an item level that is not a level shows no level (not a made-up one), and the refusal in words is given
    // where a round is run.
    let round = agent.and_then(|spec| levels.of_round(item, spec.levels_above).ok());
    let held = (round.as_ref())
        .filter(|round| round.asks > round.raised)
        .map(|round| Held {
            asks: round.asks,
            by: levels.rounds_highest_key().map(str::to_string),
        });
    let raise = round.as_ref().map(|round| round.raised);
    (level, round.map(|round| round.level), raise, held)
}

/// What holds every work at once, lent as a bar reads it: the stretches the driver keeps as the works change, or those of
/// a copy of them ([`driver::HeldAll`]); and each work's stretches of the turn of its project, found by the times a reading
/// reaches.
pub(crate) struct Holding<'d> {
    pub(crate) retired: &'d [driver::Span],
    pub(crate) stops: &'d [driver::StopSpan],
    pub(crate) outside: Outside<'d>,
    turns: Turns<'d>,
}

/// The stretches a cause every work shares held a service's rounds, as a bar reads them: lent by the driver, which keeps
/// them as the works' rounds grow and catches them up as they are read, or, in a test, by a copy of them it made.
pub(crate) enum Outside<'d> {
    Kept(std::cell::Ref<'d, [driver::OutsideSpan]>),
    #[cfg(test)]
    Copied(&'d [driver::OutsideSpan]),
}

impl std::ops::Deref for Outside<'_> {
    type Target = [driver::OutsideSpan];

    fn deref(&self) -> &Self::Target {
        match self {
            Outside::Kept(kept) => kept,
            #[cfg(test)]
            Outside::Copied(copied) => copied,
        }
    }
}

/// Where a bar reads the stretches of the turn from: the driver, which keeps them by project and end, or, in a test, a
/// copy of every work's it made.
#[derive(Clone, Copy)]
enum Turns<'d> {
    Kept(&'d Driver),
    #[cfg(test)]
    Copied(&'d [(Option<String>, store::WorkNumber, Vec<work::TurnSpan>)]),
}

impl<'d> Holding<'d> {
    /// What a copy of what holds every work at once that a test made holds, lent as a bar reads it.
    #[cfg(test)]
    pub(crate) fn copied(all: &'d driver::HeldAll) -> Holding<'d> {
        Holding {
            retired: &all.retired,
            stops: &all.stops,
            outside: Outside::Copied(&all.outside),
            turns: Turns::Copied(&all.turns),
        }
    }

    /// What holds every work at once as the driver keeps it, lent: the outside stretches as the works' rounds took them
    /// in, caught up as this is read ([`Driver::outside_spans`]).
    pub(crate) fn of(driver: &'d Driver) -> Holding<'d> {
        Holding {
            retired: driver.retired_spans(),
            stops: driver.stop_spans(),
            outside: Outside::Kept(driver.outside_spans()),
            turns: Turns::Kept(driver),
        }
    }

    /// Each work of the work's project, its own among them, with each stretch it held or wanted the turn, of those whose
    /// stretches reach `since`, or the work's first moment where none is given: no other stood as to the turn in the
    /// times a reading from then on reads. Lent, as the driver or the copy holds them.
    pub(crate) fn turns_of_project(&self, kept: &Kept<'_>, since: Option<Time>) -> Vec<driver::Lent<'d>> {
        // default: a work with no moment has no time, and is read from the start of all.
        let first = kept.work.moments.first().map_or(Time(0), |moment| moment.at);
        // default: a reading of the work's whole time reads from its first moment.
        let since = since.unwrap_or(first);
        let project = kept.item.project.as_deref();
        match self.turns {
            Turns::Kept(driver) => driver.turns_reaching(project, since),
            #[cfg(test)]
            Turns::Copied(all) => (all.iter())
                .filter(|(of, _, spans)| {
                    of.as_deref() == project && spans.iter().any(|span| span.until.is_none_or(|until| until >= since))
                })
                .map(|(_, work, spans)| (*work, spans.as_slice(), &[][..]))
                .collect(),
        }
    }
}

/// What a work's bar is drawn from (decision `a-work-keeps-what-its-time-went-to`).
enum TimeOf<'a> {
    /// What it kept as it last ended, where it has not been reopened since.
    Kept(&'a [Stretch]),
    /// For a work the flow installed decides, what it waited for as that flow reads it now, looked at in the middle of
    /// each cell of the bar by the reading a work that ended keeps its stretches by ([`driver::time::Waits::wents`]), so
    /// that a work going on and the same work ended draw the same bar where no wait came and went between two looks.
    Decided(Box<driver::time::Waits<'a>>),
    /// Else what ran alone, read from its records, a round a model's where it had a try: what it waited for is not
    /// known. With when the work's time begins and where what ran last ended, as [`driver::time::Waits`] says them.
    Ran {
        stretches: Vec<Stretch>,
        from: Option<u64>,
        until: Option<u64>,
    },
}

impl<'a> TimeOf<'a> {
    /// What the work's time went to as of `now`, what ran and what held it read from `since` on where one is given,
    /// through what the driver keeps of the work as its records grow (`tally`), and else read whole.
    fn of(kept: Kept<'a>, all: &'a Holding<'_>, tally: &Tally, now: Time, since: Option<Time>) -> TimeOf<'a> {
        let work = kept.work;
        let kept_time = (work.kept_time.last()).filter(|k| !work.records.reopens.iter().any(|reopen| *reopen > k.at));
        if let Some(kept_time) = kept_time {
            return TimeOf::Kept(&kept_time.stretches);
        }
        if kept.on.installed() {
            let turns = all.turns_of_project(&kept, since);
            let waits = match since {
                Some(since) => {
                    driver::time::Waits::since(kept, tally, all.retired, all.stops, &all.outside, turns, now, since)
                }
                None => driver::time::Waits::new(kept, all.retired, all.stops, &all.outside, turns, now),
            };
            return TimeOf::Decided(Box::new(waits));
        }
        let tried = |run: RunId| tally.tried(run);
        // default: `Item::of` gives a work whose summary cannot be worked out as `Now::Broken` with the reason.
        let end = work.moments.last().map_or(now, |moment| moment.at);
        // A reading from a time on finds where it begins by halving the moments and the lists of what ran, and takes the
        // first round listed for the first that began: a work whose moments or lists are out of their order is read
        // whole.
        let since = since.filter(|_| driver::time::read_from_a_time(work, tally));
        let stretches = match since {
            Some(since) => driver::time::ran_since(work, tally, &tried, end, since),
            None => driver::time::ran(work, &tried, end),
        };
        let from = match since {
            // The work's time begins at its first round, which the rounds list first, its moments keeping their order.
            Some(_) => (work.records.rounds.iter()).find_map(|round| work.time_of(round.at)),
            // Read whole, it begins where the first of what ran began.
            None => stretches.iter().map(|s| s.from).min(),
        };
        // default: where nothing ran from `since` on, what ran last ended before it.
        let until = stretches
            .iter()
            .map(|s| s.until)
            .max()
            .or(since.filter(|_| from.is_some()));
        TimeOf::Ran {
            stretches,
            from: from.map(|from| from.0),
            until: until.map(|until| until.0),
        }
    }

    /// Each stretch that ran: a model's, or the tools'.
    fn ran(&self) -> Vec<&Stretch> {
        let ran = |s: &&Stretch| matches!(s.went, Went::Model | Went::Tools);
        match self {
            TimeOf::Kept(stretches) => stretches.iter().filter(ran).collect(),
            TimeOf::Decided(waits) => waits.ran.iter().collect(),
            TimeOf::Ran { stretches, .. } => stretches.iter().collect(),
        }
    }

    /// Carries what the work waited for on to `until`, where that is later than the last of what ran, for a work the
    /// flow installed decides, as [`driver::time::stretches_to`] carries it.
    fn carry_to(&mut self, until: u64) {
        if let TimeOf::Decided(waits) = self {
            waits.carry_to(Some(Time(until)));
        }
    }

    /// Where the last of what ran ended: of a reading from a time on, where nothing ran from then, that time, before
    /// which it ended; of a work the flow installed decides, where its waits were carried on to ([`TimeOf::carry_to`]).
    /// None where no round of the work began.
    fn until(&self) -> Option<u64> {
        match self {
            TimeOf::Kept(stretches) => stretches.iter().map(|s| s.until.0).max(),
            TimeOf::Decided(waits) => waits.until.map(|until| until.0),
            TimeOf::Ran { until, .. } => *until,
        }
    }

    /// When the work's time begins: where the owner first let it on, where that was before its first round, else its
    /// first round's begin.
    fn from(&self) -> Option<u64> {
        match self {
            TimeOf::Kept(stretches) => stretches.iter().map(|s| s.from.0).min(),
            TimeOf::Decided(waits) => waits.from.map(|from| from.0),
            TimeOf::Ran { from, .. } => *from,
        }
    }

    /// The character of what the work waited for at each of these times, in order: `.` where nothing says, and `?`
    /// where it is not known.
    fn waited_at(&mut self, times: &[Time]) -> Vec<char> {
        let wents: Vec<Option<Went>> = match self {
            TimeOf::Kept(stretches) => (times.iter())
                .map(|at| {
                    (stretches.iter())
                        .find(|s| !matches!(s.went, Went::Model | Went::Tools) && s.from <= *at && *at < s.until)
                        .map(|s| s.went)
                })
                .collect(),
            TimeOf::Decided(waits) => waits.wents(times),
            TimeOf::Ran { .. } => return vec!['?'; times.len()],
        };
        // default: `.` is what the bar says where nothing is waited for, and `?` says what is not known.
        wents.into_iter().map(|went| went.map_or('.', mark)).collect()
    }
}

/// The character of the bar for what a stretch of the work's time went to.
fn mark(went: Went) -> char {
    match went {
        Went::Model => 'm',
        Went::Tools => 't',
        Went::Owner => 'o',
        // A stop of the engine is drawn as a pause, with no mark of its own: what it is the records keep apart.
        Went::Paused | Went::Stopping => 'p',
        // A hold and the running scope each have a character of their own: each is ended by a different hand, an unhold
        // or an open, and the owner tells by the bar which kept the work.
        Went::OnHold => 'h',
        Went::OutOfScope => 'x',
        Went::Items => 'w',
        Went::Turn => 'q',
        // A wait for a slot has a character of its own, which the page draws as it draws the turn, saying on pointing at
        // it what it is.
        Went::Slot => 's',
        // A wait on the outside has a character for each cause, which the page draws as it draws the turn and says on
        // pointing at it which cause it is.
        Went::UsageLimit => 'l',
        Went::UnknownWait => '?',
        Went::Offline => 'n',
        Went::Unavailable => 'u',
        Went::HostLimit => 'g',
        Went::HostFault => 'f',
        Went::NoRunner => 'r',
        Went::Other => '.',
    }
}

/// A work's time bar ([`Summary::bar`]), and the span it lays out where that is only the latest days of a work whose
/// flow never ends ([`Summary::bar_span`]).
struct Bar {
    cells: String,
    span: Option<BarSpan>,
    /// The times the cells are laid out over, from the first cell's start to the last cell's end; none where no cell is.
    over: Option<(u64, u64)>,
}

/// The recent span of a work's time that ran from `from` to `ran_until`, as of `now`: the whole of it, or, of a work whose
/// flow never ends, its latest [`RECENT_MS`] to now, beginning there where the work began earlier. Gives where the span
/// begins where that is not `from`, and where it ends: what the bar and the usage both draw a work's time over.
pub(crate) fn recent_span(kept: Kept<'_>, from: u64, ran_until: u64, now: u64) -> (Option<u64>, u64) {
    let never = kept.flow.flow.never_ends();
    let until = if never { ran_until.max(now) } else { ran_until };
    let since = (never)
        .then(|| until.saturating_sub(RECENT_MS))
        .filter(|since| *since > from);
    (since, until)
}

/// The work's time bar ([`Summary::bar`]): its span from the owner's first letting it on, or its first round's begin
/// where that was first, to now or the work's kept end, cut into [`BAR_CELLS`] equal cells. A cell busy for at least
/// half its time shows what ran most of it. Other cells show what the work waited for at their middle, or at the
/// middle of their longest gap if the middle was busy. A flow that never ends is read over the latest [`RECENT_MS`].
fn bar(kept: Kept<'_>, all: &Holding<'_>, tally: &Tally, now: Time, end: Option<End>) -> Bar {
    let none = Bar {
        cells: String::new(),
        span: None,
        over: None,
    };
    let end = end.and_then(|end| {
        decide::ended_at(end, &kept.work.records)
            .and_then(|at| kept.work.time_of(at))
            .or_else(|| kept.work.moments.last().map(|moment| moment.at))
    });
    // A read of a long work starts no earlier than the seven days before the bar's cutoff.
    // default: a work that has not ended is drawn to the time of this read.
    let cutoff = end.unwrap_or(now);
    let since = kept
        .flow
        .flow
        .never_ends()
        .then(|| Time(cutoff.0.saturating_sub(RECENT_MS)));
    let mut went = TimeOf::of(kept, all, tally, cutoff, since);
    went.carry_to(cutoff.0);
    let (Some(from), Some(waited_until)) = (went.from(), went.until()) else {
        return none;
    };
    let cutoff = if matches!(went, TimeOf::Kept(_)) {
        waited_until
    } else {
        cutoff.0
    };
    let (since, until) = recent_span(kept, from, waited_until, cutoff);
    // default: a work that ends, or one whose time is shorter than the recent days, shows its whole time.
    let from = since.unwrap_or(from);
    let span = until.saturating_sub(from);
    if span == 0 {
        return none;
    }
    // Times are counted from `from` and multiplied by `BAR_CELLS`, so that cell i is the stretch from `span * i` up to
    // `span * (i + 1)` and every cell is `span` long, with no edge of a cell divided out for each stretch.
    let mut in_cell = vec![(0_u64, 0_u64); BAR_CELLS as usize];
    let mut busy = Vec::new();
    for stretch in went.ran() {
        let (start, stop) = (stretch.from.0.clamp(from, until), stretch.until.0.clamp(from, until));
        if stop <= start {
            continue;
        }
        let (s, e) = ((start - from) * BAR_CELLS, (stop - from) * BAR_CELLS);
        busy.push((s, e));
        let first = (s / span).min(BAR_CELLS - 1);
        let last = (e - 1) / span;
        for i in first..=last {
            let lo = span * i;
            let overlap = e.min(lo + span).saturating_sub(s.max(lo));
            let cell = &mut in_cell[i as usize];
            if stretch.went == Went::Model {
                cell.0 += overlap;
            } else {
                cell.1 += overlap;
            }
        }
    }
    busy.sort_unstable();
    let mut merged: Vec<(u64, u64)> = Vec::new();
    for (start, stop) in busy {
        match merged.last_mut() {
            Some(last) if start <= last.1 => last.1 = last.1.max(stop),
            _ => merged.push((start, stop)),
        }
    }
    let mut cells = vec!['.'; BAR_CELLS as usize];
    let mut waiting = Vec::new();
    let mut samples = Vec::new();
    let mut first = 0;
    for (i, (model, tool)) in in_cell.into_iter().enumerate() {
        let lo = i as u64 * span;
        let hi = lo + span;
        while first < merged.len() && merged[first].1 <= lo {
            first += 1;
        }
        let mut elapsed = 0;
        let mut cursor = lo;
        let mut best = (lo, lo);
        let middle = lo + span / 2;
        let at_middle = (middle / BAR_CELLS) * BAR_CELLS;
        let mut middle_busy = false;
        for &(start, stop) in merged[first..].iter().take_while(|(start, _)| *start < hi) {
            if at_middle >= start && at_middle < stop {
                middle_busy = true;
            }
            let (start, stop) = (start.max(lo), stop.min(hi));
            elapsed += stop - start;
            if start > cursor && start - cursor > best.1 - best.0 {
                best = (cursor, start);
            }
            cursor = stop;
        }
        if elapsed * 2 >= span {
            cells[i] = if model >= tool { 'm' } else { 't' };
            continue;
        }
        if hi - cursor > best.1 - best.0 {
            best = (cursor, hi);
        }
        let sample = if middle_busy {
            best.0 + (best.1 - best.0) / 2
        } else {
            middle
        };
        let sample = from + sample / BAR_CELLS;
        if sample < waited_until {
            waiting.push(i);
            samples.push(Time(sample));
        }
    }
    // Ask for all waiting cells together so the driver can read the ends of each run of waits.
    for (&i, mark) in waiting.iter().zip(went.waited_at(&samples)) {
        cells[i] = mark;
    }
    Bar {
        cells: cells.into_iter().collect(),
        span: since.map(|since| BarSpan { since, until }),
        over: Some((from, until)),
    }
}

/// What other works decide for a work, which holds it back or says what it waits for: the items its item depends on
/// that it waits for, the items its pause waits for, the works of the lot that has the project's turn to check and
/// merge, and its item's hold, which may be that of the items that depend on it. Whose the turn is, with since when the
/// work has wanted it, the work's decision says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Others {
    waited_for: Vec<ItemNumber>,
    lot: Vec<u64>,
    hold: Option<ItemHold>,
}

impl Others {
    /// What the driver says of them for this work, at once with every other work, its item's hold as the items stand
    /// among the others (`standings`).
    pub(crate) fn of(
        driver: &Driver,
        work: store::WorkNumber,
        item: ItemNumber,
        at_once: &driver::AtOnce,
        standings: &store::standing::Items<'_>,
    ) -> Others {
        Others {
            waited_for: driver.items_waited_for(work),
            lot: driver
                .lot_of(work, at_once)
                .into_iter()
                .map(|number| number.0)
                .collect(),
            hold: ItemHold::of(standings, item),
        }
    }
}

impl Now {
    /// The cell the work stands at, as what it does now names it; none where it names none, as a work that ended or
    /// whose records are at fault.
    pub(crate) fn cell(&self) -> Option<&str> {
        match self {
            Now::Round { cell, .. } | Now::Next { cell } => Some(cell.as_str()),
            Now::Paused { at, .. }
            | Now::OnHold { at, .. }
            | Now::OutOfScope { at, .. }
            | Now::Waits { at, .. }
            | Now::Stalled { at, .. } => Some(at.as_str()),
            Now::Fault { .. }
            | Now::Broken { .. }
            | Now::Merged { .. }
            | Now::Cancelled { .. }
            | Now::Completed { .. } => None,
        }
    }

    /// What the work does now where it could be worked out, else [`Now::Broken`] with what it could not be worked out
    /// by, so that one work whose state cannot be read does not keep the others from being shown.
    pub(crate) fn or_broken(worked: Result<Now, Broken>) -> Now {
        // default: a state that cannot be worked out is given as `Now::Broken` with the words.
        worked.unwrap_or_else(|Broken(words)| Now::Broken { words })
    }

    /// What the work does now by its view, what holds back its next round and what the driver says of the others
    /// ([`Now::of`]), or [`Now::Broken`]: the one reading of it, which a summary takes, and a line of what waits takes
    /// from the summary.
    pub(crate) fn of_work(
        kept: Kept<'_>,
        view: &View,
        held: Option<Holder>,
        driver: &Driver,
        every: &EveryWork<'_>,
    ) -> Now {
        Self::from_decision(
            kept,
            &view.decision,
            held,
            driver,
            (every.at_once, every.standings()),
            &every.outages,
        )
    }

    /// What the work does now by this decision ([`Now::of_work`]), what holds every work at once and the items as they
    /// stand among the others being given as `every`.
    pub(crate) fn from_decision(
        kept: Kept<'_>,
        decision: &Decision,
        held: Option<Holder>,
        driver: &Driver,
        every: (&driver::AtOnce, &store::standing::Items<'_>),
        outages: &Outages,
    ) -> Now {
        if let Some(fault) = Self::fault_hold(driver, kept) {
            return fault;
        }
        let number = kept.head.number;
        let (at_once, standings) = every;
        Now::or_broken(Now::of(
            kept,
            decision,
            held,
            outages,
            &driver.along_of(number),
            &Others::of(driver, number, kept.item.number, at_once, standings),
        ))
    }

    pub(crate) fn fault_hold(driver: &Driver, kept: Kept<'_>) -> Option<Now> {
        driver
            .fault_hold(kept.head.number)
            .map(|hold| Now::from_hold(kept, hold))
    }

    /// What is known of the work's state when some of its details could not be read.
    pub(crate) fn after_failed_read(driver: &Driver, kept: Kept<'_>, Broken(words): Broken) -> Now {
        match Self::fault_hold(driver, kept) {
            Some(fault) => fault,
            None => match kept.decision() {
                Decision::Ended(end) => {
                    let at = decide::ended_at(end, &kept.work.records);
                    let time = at.and_then(|at| kept.work.time_of(at)).map(|time| time.0);
                    Self::ended(end, time)
                }
                _ => Now::Broken { words },
            },
        }
    }

    fn ended(end: End, time: Option<u64>) -> Now {
        match end {
            End::Merged | End::MergedOutside => Now::Merged { time },
            End::Cancelled => Now::Cancelled { time },
            End::Completed => Now::Completed { time },
        }
    }

    fn from_hold(kept: Kept<'_>, hold: &FaultHold) -> Now {
        Now::Fault {
            words: driver::hold_words(&kept.flow.waits, hold),
        }
    }

    /// What the work does now. Of what holds it back, its own pause is said first, then the stop of the engine, then the
    /// wait every work shares, then the turn to check and merge, which the decision or what holds the work back says
    /// whose it is and since when the work has wanted it, then a slot. Its item's hold is said before whatever else it
    /// waits for, where the hold would keep its cell from the round it waits to begin (decision
    /// `a-works-state-says-its-items-hold-first`).
    pub(crate) fn of(
        kept: Kept<'_>,
        decision: &Decision,
        held: Option<Holder>,
        outages: &Outages,
        along: &[(Under, &Along)],
        others: &Others,
    ) -> Result<Now, Broken> {
        let work = kept.work;
        let waited_for = &others.waited_for[..];
        // The wait that holds the rounds of a cell now: the agents' for an agent's, the host's for an act's.
        let holding = |cell: &CellId| {
            let agent = kept.cell(cell).is_some_and(|cell| cell.agent);
            let outage = if agent {
                outages.agents_of(kept.item)
            } else {
                outages.host.as_ref()
            };
            outage.filter(|o| o.holds)
        };
        let usage_wait = |cell: &CellId| {
            let agent = kept.cell(cell).is_some_and(|cell| cell.agent);
            if !agent {
                return None;
            }
            let account = kept
                .item
                .account
                .as_ref()
                .map(|pin| pin.account.as_str())
                .or(outages.in_use.as_deref())?;
            if holding(cell).is_none()
                && let Some((since, limit)) = outages.reported_limits.get(account)
            {
                return Some(Waited::ProviderLimit {
                    account: account.to_string(),
                    since: since.0,
                    until: limit.resets.map(|at| at.0),
                    // default: an account the engine has read no refused window of has none to say.
                    windows: outages.refused.get(account).cloned().unwrap_or_default(),
                });
            }
            let hold = outages.ceilings.get(account)?;
            Some(Waited::UsageCeiling {
                account: account.to_string(),
                ceiling: hold.reason.clone(),
                since: hold.since.0,
                until: hold.until.0,
            })
        };
        let shared = |cell: &CellId| holding(cell).is_some() || usage_wait(cell).is_some();
        // Held by the stop of the engine, which holds every round while it stands.
        let stopped = |cell: &CellId| {
            (outages.stopping).map(|since| Now::Waits {
                at: cell.to_string(),
                on: vec![Waited::Stopping { since }],
            })
        };
        // The turn to check and merge, whose it is, and since when the work has wanted it, as the walk or what holds
        // the work back says it.
        let turned = |turn: &decide::TurnWait| Waited::Turn {
            holder: turn.holder,
            lot: if others.lot.contains(&turn.holder) {
                others.lot.clone()
            } else {
                vec![turn.holder]
            },
            since: turn.since,
        };
        let held_by_turn = match held {
            Some(Holder::Turn(turn)) => Some(turn),
            _ => None,
        };
        let waits_shared = |cell: &CellId| Now::Waits {
            at: cell.to_string(),
            on: holding(cell)
                .into_iter()
                .map(|outage| Waited::Agents { outage: outage.clone() })
                .chain(usage_wait(cell))
                .collect(),
        };
        Ok(match decision {
            Decision::Fault(fault) => Now::Fault {
                words: service::record_fault_words(fault),
            },
            Decision::Ended(end) => {
                let time = match decide::ended_at(*end, &work.records) {
                    Some(place) => Some(time(work, place)?),
                    None => None,
                };
                Self::ended(*end, time)
            }
            Decision::Busy { cell, run } => {
                let (round, _) = work.records.rounds_of(*run);
                let last = work
                    .records
                    .round_place(*run, round)
                    .ok_or_else(|| Broken(format!("run {} is busy with no round", run.0)))?;
                let since = time(work, last)?;
                let said = (along.iter())
                    .find(|(under, _)| *under == Under::Round { run: *run, round })
                    .map(|(_, said)| *said);
                let (at, queued_for) = runs_at(said);
                Now::Round {
                    cell: cell.to_string(),
                    run: run.0,
                    round,
                    since,
                    at,
                    queued_for,
                }
            }
            Decision::Paused { cell } => Now::paused(work, &kept.flow.flow, cell, others)?,
            // A run at rest that goes on holds its next round while something holds it back: the engine leaves a work
            // so only then, as when the run's last round failed and the work was paused.
            Decision::GoOn { cell, .. } if held == Some(Holder::Pause) => {
                Now::paused(work, &kept.flow.flow, cell, others)?
            }
            Decision::Stopped { cell, value } => Now::stopped(work, cell, value, others, Vec::new())?,
            Decision::GoOn { cell, run } if held == Some(Holder::Stopped) => {
                let value = decide::stopped_before(&kept.flow.flow, &work.records, *run, None)
                    .ok_or_else(|| Broken("no hold or scope holds the run back".to_string()))?;
                Now::stopped(work, cell, &value, others, Vec::new())?
            }
            // A cell that would run or go on, and does not, is held by the stop of the engine where one stands, else by
            // the wait every work shares, where it holds now and holds the cell's rounds: the engine leaves a work so
            // only then. Each is said before a slot.
            Decision::Run { cell, .. } | Decision::GoOn { cell, .. } if outages.stopping.is_some() => {
                stopped(cell).ok_or_else(|| Broken("no stop stands".to_string()))?
            }
            Decision::Wait { at, on }
                if matches!(on.as_slice(), [WaitedOf::Slot] | [WaitedOf::Turn(_)]) && outages.stopping.is_some() =>
            {
                stopped(at).ok_or_else(|| Broken("no stop stands".to_string()))?
            }
            Decision::Run { cell, .. } | Decision::GoOn { cell, .. } if shared(cell) => waits_shared(cell),
            Decision::Wait { at, on }
                if matches!(on.as_slice(), [WaitedOf::Slot] | [WaitedOf::Turn(_)]) && shared(at) =>
            {
                waits_shared(at)
            }
            Decision::GoOn { cell, .. } if held_by_turn.is_some() => Now::Waits {
                at: cell.to_string(),
                on: held_by_turn.iter().map(turned).collect(),
            },
            Decision::GoOn { cell, .. } if held == Some(Holder::Slot) => Now::Waits {
                at: cell.to_string(),
                on: vec![Waited::Slot {}],
            },
            // What the work waits for, said after its item's hold where the hold keeps the cell from its next round
            // once what it waits for has come.
            Decision::Wait { at, on } => {
                let on: Vec<Waited> = (on.iter())
                    .map(|waited| {
                        Ok(match waited {
                            WaitedOf::Halt { halt, on } => {
                                let held = held_call(work, *halt)?;
                                let said = (along.iter())
                                    .find(|(under, _)| *under == Under::Call(*halt))
                                    .map(|(_, said)| *said);
                                let (at, queued_for) = call_runs_at(held.as_ref(), said);
                                Waited::Halt {
                                    halt: halt.0,
                                    who: on.as_ref().map(Person::of),
                                    what: halt_of(work, *halt, || wait_obstacle(work, *halt))?,
                                    made: made(work, *halt)?,
                                    at,
                                    queued_for,
                                    machine: call_waits_for_machine(held.as_ref(), said),
                                    waiting_for_resume: matches!(said, Some(Along::WaitingForResume)),
                                    held,
                                }
                            }
                            // The work waits for those of the items its item depends on that have not ended.
                            waited if driver::attention::on_items(waited) => Waited::Items {
                                items: waited_for.iter().map(|on| on.0).collect(),
                            },
                            WaitedOf::Precondition { on, by } => {
                                let CellKey { test, words } = key_of(&kept, on)?;
                                Waited::Precondition {
                                    test,
                                    words,
                                    by: by.iter().map(Maker::of).collect(),
                                }
                            }
                            WaitedOf::New { block, by } => Waited::New {
                                block: block.to_string(),
                                by: by.iter().map(Maker::of).collect(),
                            },
                            WaitedOf::First { block, by } => Waited::First {
                                block: block.to_string(),
                                by: by.iter().map(Maker::of).collect(),
                            },
                            WaitedOf::Exchange { runs, wait } => Waited::Exchange {
                                runs: *runs,
                                sender: wait.pair.sender.clone(),
                                recipient: wait.pair.recipient.clone(),
                                version: wait.version.0,
                            },
                            WaitedOf::Limit { runs, by } => Waited::Limit {
                                runs: *runs,
                                by: by.to_string(),
                            },
                            WaitedOf::Calls { runs } => Waited::Calls { runs: *runs },
                            WaitedOf::Left { runs, blocks } => Waited::Left {
                                runs: *runs,
                                blocks: blocks.iter().map(|block| block.to_string()).collect(),
                            },
                            WaitedOf::Slot => Waited::Slot {},
                            WaitedOf::Turn(turn) => turned(turn),
                            WaitedOf::Answer { question } => Waited::Answer {
                                question: question.clone(),
                            },
                            WaitedOf::Outside { source, run, block } => outside(work, source, *run, block)?,
                            WaitedOf::Gathering { gathered, .. } => gathering(&kept, at, *gathered, decision)?,
                        })
                    })
                    .collect::<Result<_, Broken>>()?;
                // Where every call it waits for is made only once its item runs again, nothing is carried out for it now.
                let resumes = !on.is_empty() && on.iter().all(Waited::for_resume);
                match decide::stops_at(&kept.flow.flow, &work.records, at) {
                    Some(value) if value == driver::ON_HOLD => Now::stopped(work, at, &value, others, on)?,
                    Some(value) if resumes => Now::stopped(work, at, &value, others, on)?,
                    _ => Now::Waits { at: at.to_string(), on },
                }
            }
            Decision::Run { cell, .. }
            | Decision::GoOn { cell, .. }
            | Decision::Hurry { cell, .. }
            | Decision::Abandon { cell, .. } => Now::Next { cell: cell.to_string() },
            // A stalled work that its own pause holds is shown paused: it is the pauser's to let on. One its item's
            // hold or the running scope holds back is shown so, for it is started only once its item runs.
            Decision::Stalled { at, .. } if decide::paused(&work.records) => {
                Now::paused(work, &kept.flow.flow, at, others)?
            }
            Decision::Stalled { at, .. } if let Some(value) = decide::stop_value(&kept.flow.flow, &work.records) => {
                Now::stopped(work, at, &value, others, Vec::new())?
            }
            Decision::Stalled { at, on, by } => {
                let on: Vec<CellKey> = (on.iter())
                    .map(|key| key_of(&kept, key))
                    .collect::<Result<_, Broken>>()?;
                let by: Vec<Stalling> = (by.iter())
                    .map(|stalling| {
                        let why = match &stalling.why {
                            UnrunOf::Skipped { on } => Unrun::Skipped {
                                on: (on.iter())
                                    .map(|key| key_of(&kept, key))
                                    .collect::<Result<_, Broken>>()?,
                            },
                            UnrunOf::NothingNew => Unrun::NothingNew {},
                            UnrunOf::Held => Unrun::Held {},
                        };
                        Ok(Stalling {
                            cell: stalling.cell.to_string(),
                            why,
                        })
                    })
                    .collect::<Result<_, Broken>>()?;
                let why = stalled_words(&kept.flow.waits.stalled, &on, &by);
                Now::Stalled {
                    at: at.to_string(),
                    on,
                    by,
                    why,
                }
            }
        })
    }

    /// A work its item's hold or the running scope holds back at this cell, by the value of the datum that holds it
    /// back ([`driver::RUNNING`]): on hold, by the item's hold as the items say it, also waiting for `on`; or outside
    /// the running scope. Refused where the datum says the item is on hold and the items say it is on none.
    fn stopped(work: &Work, at: &CellId, value: &str, others: &Others, on: Vec<Waited>) -> Result<Now, Broken> {
        let (at, ran) = (at.to_string(), ran_a_round(work));
        Ok(match value {
            driver::ON_HOLD => Now::OnHold {
                at,
                ran,
                hold: (others.hold.clone()).ok_or_else(|| {
                    Broken("its item's hold holds the work back, and the items say it is on none".into())
                })?,
                on,
            },
            _ => Now::OutOfScope { at, ran },
        })
    }

    /// The work's pause at the cell it would go on at, with who paused it and why.
    fn paused(work: &Work, flow: &decide::Flow, at: &CellId, others: &Others) -> Result<Now, Broken> {
        let pause = decide::pause(&work.records).ok_or_else(|| Broken("the work has no pause".to_string()))?;
        Ok(Now::Paused {
            at: at.to_string(),
            by: Pauser::of(pause.by),
            ran: ran_a_round(work),
            why: pause.why.clone(),
            actor: person_actor(work, pause.by, pause.at),
            goes_despite_hold: others.hold.is_some() && !decide::hold_keeps(flow, &work.records, at),
            hold: others.hold.clone().map(Box::new),
        })
    }
}

/// Why a stalled work rests, in one sentence in these words: what the cell it stands at waits for, `on`, and which cells
/// could make it hold, or that nothing new runs it, the last cell; then why each of the cells, `by`, does not run. The
/// cell it stands at is said beside it by every reader, and the sentence does not name it.
fn stalled_words(words: &flow::agents::StalledWords, on: &[CellKey], by: &[Stalling]) -> String {
    use flow::agents::fill;
    let writers = match by.is_empty() {
        true => words.none.clone(),
        false => {
            let cells: Vec<String> = by.iter().map(|stalling| name_words(words, &stalling.cell)).collect();
            fill(&words.only, &[("cells", &cells.join(&words.or))])
        }
    };
    let waits = match on.is_empty() {
        false => fill(&words.waits, &[("keys", &keys_words(words, on)), ("writers", &writers)]),
        true => fill(&words.last, &[("writers", &writers)]),
    };
    let unrun = (by.iter()).map(|stalling| {
        let why = match &stalling.why {
            Unrun::Skipped { on } => skipped_why(words, on),
            Unrun::NothingNew {} => words.nothing_new.clone(),
            Unrun::Held {} => words.held.clone(),
        };
        unrun_words(words, &stalling.cell, &why)
    });
    let parts: Vec<String> = std::iter::once(waits).chain(unrun).collect();
    flow::agents::sentence(&parts.join(&words.then))
}

/// Why a cell does not run where its condition does not hold, in one sentence in the words of a stalled work: the cell,
/// and the keys of its `when` that keep it from running.
fn skipped_words(words: &flow::agents::StalledWords, cell: &str, on: &[CellKey]) -> String {
    flow::agents::sentence(&unrun_words(words, cell, &skipped_why(words, on)))
}

/// A cell that does not run, and because of what, in the words of a stalled work.
fn unrun_words(words: &flow::agents::StalledWords, cell: &str, because: &str) -> String {
    flow::agents::fill(
        &words.unrun,
        &[("cell", &name_words(words, cell)), ("because", because)],
    )
}

/// That a cell is skipped, its keys not holding, in the words of a stalled work.
fn skipped_why(words: &flow::agents::StalledWords, on: &[CellKey]) -> String {
    flow::agents::fill(&words.skipped, &[("keys", &keys_words(words, on))])
}

/// A key or a cell, in the words of a stalled work.
fn name_words(words: &flow::agents::StalledWords, name: &str) -> String {
    flow::agents::fill(&words.name, &[("name", name)])
}

/// Keys joined as a stalled work says them.
fn keys_words(words: &flow::agents::StalledWords, keys: &[CellKey]) -> String {
    (keys.iter())
        .map(|key| name_words(words, &key.words))
        .collect::<Vec<_>>()
        .join(&words.and)
}

/// A key of a cell's `when` or `requires` as the page shows it: a named test with its words, or a key on a block's value
/// as the cell's file writes it.
fn key_of(kept: &Kept<'_>, key: &Applies) -> Result<CellKey, Broken> {
    Ok(match key {
        Applies::Test(test) => CellKey {
            test: test.to_string(),
            words: (kept.flow.tests.get(test).cloned())
                .ok_or_else(|| Broken(format!("the flow has no test {test}")))?,
        },
        Applies::Is { block, value } => CellKey {
            test: format!("{block} = {value}"),
            words: format!("{block} = {value}"),
        },
    })
}

impl Pauser {
    pub(crate) fn of(by: PauserOf) -> Pauser {
        match by {
            // The wire's `Owner` means a person; who it was is said beside it, as `actor` or `paused_by`.
            PauserOf::Person => Pauser::Owner,
            PauserOf::Engine => Pauser::Engine,
        }
    }
}

impl Person {
    fn of(who: &Who) -> Person {
        match who {
            Who::Owner => Person::Owner,
        }
    }
}

impl Maker {
    fn of(maker: &MakerOf) -> Maker {
        match maker {
            MakerOf::Owner => Maker::Owner,
            MakerOf::Outside { source } => Maker::Outside { source: source.clone() },
            MakerOf::Cell { cell } => Maker::Cell { cell: cell.to_string() },
        }
    }
}

impl Spent {
    /// What a round, a keep-warm ping or a fork took as its record says it, counted as one round that was under way
    /// this long. A record that says it wrote more tokens to the cache than it sent and did not read from it is
    /// broken.
    pub(crate) fn of(spent: &work::Spent, working_ms: u64) -> Result<Spent, Broken> {
        let took = driver::history::TookInAll::of(&spent.took).map_err(Broken)?;
        Ok(Spent::in_all(&took, working_ms))
    }

    /// What calls took in all, as the driver counts them ([`driver::history::TookInAll`]), each counted as a round, the
    /// rounds under way this long in all.
    pub(crate) fn in_all(took: &driver::history::TookInAll, working_ms: u64) -> Spent {
        Spent {
            usd_micros: took.usd_micros,
            unpriced: took.unpriced,
            uncounted: took.uncounted,
            input_tokens: took.fresh_tokens,
            cache_written_tokens: took.cache_written_tokens,
            unsplit_tokens: took.unsplit_tokens,
            cached_tokens: took.cached_tokens,
            output_tokens: took.output_tokens,
            working_ms,
            rounds: took.calls,
        }
    }

    pub(crate) fn with(self, other: Spent) -> Spent {
        Spent {
            usd_micros: self.usd_micros + other.usd_micros,
            unpriced: self.unpriced + other.unpriced,
            uncounted: self.uncounted + other.uncounted,
            input_tokens: self.input_tokens + other.input_tokens,
            cache_written_tokens: self.cache_written_tokens + other.cache_written_tokens,
            unsplit_tokens: self.unsplit_tokens + other.unsplit_tokens,
            cached_tokens: self.cached_tokens + other.cached_tokens,
            output_tokens: self.output_tokens + other.output_tokens,
            working_ms: self.working_ms + other.working_ms,
            rounds: self.rounds + other.rounds,
        }
    }
}

impl Spent {
    /// What this took, counted in a spend beside rounds as no round of it: what keep-warm pings took, in what a work
    /// or a span spent.
    pub(crate) fn as_no_round(self) -> Spent {
        Spent {
            working_ms: 0,
            rounds: 0,
            ..self
        }
    }
}

/// What the work's calls beside its rounds that ended at a time `within` took, each counted as a round: its keep-warm
/// pings and its forks, apart.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Beside {
    pub pinged: Spent,
    pub forked: Spent,
}

impl Beside {
    /// What all of them took together.
    pub(crate) fn all(&self) -> Spent {
        self.pinged.with(self.forked)
    }

    /// These and one more call of this kind, which took this.
    pub(crate) fn with(self, kind: work::BesideKind, one: Spent) -> Beside {
        match kind {
            work::BesideKind::Ping => Beside {
                pinged: self.pinged.with(one),
                ..self
            },
            work::BesideKind::Fork => Beside {
                forked: self.forked.with(one),
                ..self
            },
        }
    }
}

/// What each call of the work beside its rounds that ended at a time `within` took, each counted as a round, with the
/// time of its place: the one reading of what a work spent beside its rounds that the pages share
/// ([`work::Work::spent_beside_rounds`]).
pub(crate) fn beside_rounds(
    work: &work::Work,
    within: &dyn Fn(u64) -> bool,
) -> Result<Vec<(u64, work::BesideKind, Spent)>, Broken> {
    count_whole_read();
    beside_of(work, work.spent_beside_rounds(), within)
}

/// What each call of the work beside its rounds after its first `pings` keep-warm pings, its first `forks` forks and its
/// first `paid` forks paid of other works took, as [`beside_rounds`] gives each: what a reading that read those reads of
/// what was added since.
pub(crate) fn beside_after(
    work: &work::Work,
    pings: usize,
    forks: usize,
    paid: usize,
) -> Result<Vec<(u64, work::BesideKind, Spent)>, Broken> {
    let added = work.spent_beside_after(pings, forks, paid);
    count_detail_read(added.len());
    beside_of(work, added, &|_| true)
}

/// What each of these calls beside the rounds that ended at a time `within` took, each counted as a round, with the time
/// of its place.
fn beside_of(
    work: &work::Work,
    calls: Vec<work::SpentBeside>,
    within: &dyn Fn(u64) -> bool,
) -> Result<Vec<(u64, work::BesideKind, Spent)>, Broken> {
    (calls.into_iter())
        .filter_map(|call| {
            let at = work.time_of(call.at).map(|at| at.0).filter(|at| within(*at))?;
            Some(Spent::of(&call.spent, 0).map(|one| (at, call.kind, one)))
        })
        .collect()
}

/// What the work's calls beside its rounds that ended at a time `within` took, the keep-warm pings and the forks apart:
/// the whole reading the tests hold what the driver keeps of them to.
#[cfg(test)]
pub(crate) fn spent_beside_rounds(work: &work::Work, within: &dyn Fn(u64) -> bool) -> Result<Beside, Broken> {
    Ok(beside_rounds(work, within)?
        .into_iter()
        .fold(Beside::default(), |sum, (_, kind, one)| sum.with(kind, one)))
}

impl WorkPage {
    /// The work of this number, as the driver holds it now, its rounds at these levels, with the latest part of its
    /// history ([`Cut::Latest`]), the part before each read by its own route ([`StepsPart`]); none where the driver has
    /// no such work.
    pub fn of(driver: &Driver, levels: &Levels, number: WorkNumber, now: Time) -> Result<Option<WorkPage>, Broken> {
        WorkPage::cut(driver, levels, number, now, Cut::Latest)
    }

    /// [`WorkPage::of`], with the part of its history the cut asks for. Of a part, the blocks hold the versions its steps
    /// name and those the page reads beside them ([`also_shown`]); of the whole, every version.
    pub fn cut(
        driver: &Driver,
        levels: &Levels,
        number: WorkNumber,
        now: Time,
        cut: Cut,
    ) -> Result<Option<WorkPage>, Broken> {
        Self::cut_with_summary(driver, levels, number, now, cut, None)
    }

    pub(crate) fn cut_with_summary(
        driver: &Driver,
        levels: &Levels,
        number: WorkNumber,
        now: Time,
        cut: Cut,
        summary: Option<Summary>,
    ) -> Result<Option<WorkPage>, Broken> {
        let Some(kept) = driver.work(number) else {
            return Ok(None);
        };
        Self::read(driver, levels, kept, (now, cut), summary, &driver.at_once())
            .map(Some)
            .map_err(|broken| match Now::fault_hold(driver, kept) {
                Some(Now::Fault { words }) => Broken(format!("the work cannot go on: {words}. {}", broken.0)),
                _ => broken,
            })
    }

    pub(crate) fn of_at(
        driver: &Driver,
        levels: &Levels,
        kept: Kept<'_>,
        now: Time,
        at_once: &driver::AtOnce,
    ) -> Result<WorkPage, Broken> {
        Self::read(driver, levels, kept, (now, Cut::Latest), None, at_once)
    }

    fn read(
        driver: &Driver,
        levels: &Levels,
        kept: Kept<'_>,
        (now, cut): (Time, Cut),
        summary: Option<Summary>,
        at_once: &driver::AtOnce,
    ) -> Result<WorkPage, Broken> {
        let number = kept.head.number;
        let view = viewed_at(driver, number, at_once)?;
        // The ending and its saved outline are known even if part of the history cannot be read.
        let ended = driver.fault_hold(number).is_none() && matches!(view.decision, Decision::Ended(_));
        let work = kept.work;
        let records = &work.records;
        let words = (driver.words(number))
            .ok_or_else(|| Broken(format!("the driver shows {number} and keeps no words of it")))?;
        let told = Told::of(&kept, words);
        let summary = match summary {
            Some(Summary {
                now: Now::Broken { words },
                ..
            }) => Err(Broken(words)),
            Some(summary) => Ok(summary),
            None => Summary::of(kept, &view, driver, &EveryWork::with(driver, at_once), levels, now),
        };
        let mut history_failed = None;
        let mut summary = match summary {
            Ok(summary) => summary,
            Err(error) if ended => {
                let now = Now::after_failed_read(driver, kept, error.clone());
                history_failed = Some(error.0);
                Summary::broken(kept, now, levels, Vec::new())
            }
            Err(error) => return Err(error),
        };
        let outline = OutlineView::of(kept.on.outline(), &kept.flow.card, records, &|id| {
            kept.came_from(id).cloned()
        });
        let cells = (view.cells.iter())
            .filter(|_| !ended)
            .map(|cell| {
                Ok(CellDetail {
                    cell: cell.cell.to_string(),
                    needs: (cell.needs.iter())
                        .map(|cause| Cause::of(cause, records))
                        .collect::<Result<_, Broken>>()?,
                    inputs: (cell.runs_on.iter())
                        .map(|input| {
                            let number = |at: Option<Seq>| at.map(|at| numbered(records, &input.block, at)).transpose();
                            Ok(Input {
                                block: input.block.to_string(),
                                current: number(input.current)?,
                                changed: !input.new_versions.is_empty(),
                            })
                        })
                        .collect::<Result<_, Broken>>()?,
                })
            })
            .collect::<Result<_, Broken>>()?;
        let judged = driver.judged(Some(number), now);
        let misses = |runs: &[(RunId, usize)]| driver.misses_of(number, runs);
        let tally = (driver.tally(number))
            .ok_or_else(|| Broken(format!("the driver shows {number} and has no tally of it")))?;
        let also = match cut {
            Cut::Whole => None,
            Cut::Latest | Cut::Before(_) => Some(also_shown(&view.blocks, &summary.news)),
        };
        let written = written_among(kept, &view.blocks);
        let versions = also.as_ref().map(|also| (&told, also));
        let history = history(kept, tally, &written, cut, &misses, &judged, versions).and_then(|mut part| {
            if matches!(cut, Cut::Whole) {
                part.blocks = (view.blocks.iter())
                    .map(|(block, versions)| {
                        let versions = (versions.iter())
                            .map(|version| version_of(kept, &told, block, versions, version))
                            .collect::<Result<Vec<Version>, Broken>>()?;
                        Ok(Block::of(block, versions))
                    })
                    .collect::<Result<_, Broken>>()?;
            }
            Ok(part)
        });
        let StepsPart {
            steps,
            mut blocks,
            earlier,
        } = match history {
            Ok(part) => part,
            Err(Broken(words)) if ended => {
                history_failed.get_or_insert(words);
                StepsPart {
                    steps: Vec::new(),
                    blocks: Vec::new(),
                    earlier: None,
                }
            }
            Err(error) => return Err(error),
        };
        // Of a block whose file bounds the lines of a version, how many lines its latest version that holds something
        // has: each block holds that version.
        for block in &mut blocks {
            let id = BlockId::from(block.name.as_str());
            let bounded = (kept.flow.blocks.get(&id)).is_some_and(|declared| declared.most_lines.is_some());
            // default: a version that cannot be read has no count of lines, and says why where it is opened.
            let content = |at: u64| work.content(&id, Seq(at)).ok().flatten();
            block.lines = lines_of(bounded, &block.versions, content);
        }
        let record = match crate::record::Record::of(kept, tally) {
            Ok(record) => Some(record.count() as u64),
            Err(Broken(words)) if ended => {
                history_failed.get_or_insert(words);
                None
            }
            Err(error) => return Err(error),
        };
        let questions = match QuestionPage::all(&kept) {
            Ok(questions) => questions,
            Err(Broken(words)) if ended => {
                history_failed.get_or_insert(words);
                Vec::new()
            }
            Err(error) => return Err(error),
        };
        summary.unreadable |= history_failed.is_some();
        let reported = (driver.along_of(number).into_iter()).find_map(|(under, along)| match (under, along) {
            (Under::Round { .. }, Along::Going(going)) if under.under_way(&kept.work.records) => {
                going.reported.as_ref().map(crate::system::Reported::of)
            }
            _ => None,
        });
        Ok(WorkPage {
            reported,
            summary,
            title: kept.item.title.clone(),
            level: kept.item.level.clone(),
            project: kept.item.project.clone(),
            tags: kept.item.tags.clone(),
            record,
            dependencies: Dependencies::of(kept.item, driver),
            outline,
            flow: (!ended).then(|| Flow::of(kept.flow)),
            cells,
            blocks,
            steps,
            history_failed,
            earlier,
            questions,
            speaking: if ended { Vec::new() } else { Speaking::all(&kept) },
        })
    }
}

/// The places of the versions the page of a part of a work's history reads beside those its steps name, of these
/// versions of every block: of each block, its latest version and its latest that holds something, which the card
/// shows and the owner rules on; and of each section new to the owner, the version the owner read (`news`), which it is
/// compared with. A cell's words are messages of the item's conversation, which the page reads a page at a time by its
/// own route.
fn also_shown(blocks: &Versions, news: &[Region]) -> Named {
    let mut also = Named::new();
    for (block, versions) in blocks {
        let places = also.entry(block.clone()).or_default();
        places.extend(versions.last().map(|version| version.at));
        places.extend(
            (versions.iter().rev())
                .find(|version| !version.empty)
                .map(|version| version.at),
        );
    }
    for region in news {
        if let Region::Section {
            block,
            read: Some(read),
        } = region
        {
            also.entry(BlockId::from(block.as_str()))
                .or_default()
                .insert(Seq(*read));
        }
    }
    also
}

/// How many versions holding something a page of a block's earlier versions holds: as many as every other list of the
/// item's window shows at a time.
pub const VERSIONS: usize = 10;

/// A page of a block's versions that hold something: the latest numbered below the number asked for, or the latest of
/// all, in the order they were written; and how many that hold something come before them.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VersionsPart {
    pub versions: Vec<Version>,
    pub earlier: u64,
}

impl VersionsPart {
    /// The page of the block of this name of the work of this number, at most `count` versions, as the driver holds it
    /// now; none where the driver has no such work, or the work has no such block: it has written none, and the flow it
    /// runs on does not name it. A block with no version has a page of none.
    pub fn of(
        driver: &Driver,
        number: WorkNumber,
        block: &str,
        before: Option<u64>,
        count: usize,
    ) -> Result<Option<VersionsPart>, Broken> {
        let Some(kept) = driver.work(number) else {
            return Ok(None);
        };
        let block = BlockId::from(block);
        // The page of the block's versions alone, as the walk of the work's flow reads them.
        let page = (driver.version_page_of(number, &block, before, count))
            .ok_or_else(|| Broken(format!("the driver shows {number} and has no versions of it")))?;
        if page.is_none() && !kept.flow.blocks.contains_key(&block) {
            return Ok(None);
        }
        let words = (driver.words(number))
            .ok_or_else(|| Broken(format!("the driver shows {number} and keeps no words of it")))?;
        VersionsPart::in_work(kept, words, page.as_ref(), &block).map(Some)
    }

    /// The page of the block of the work kept, as the records' index gives it ([`decide::version_page`]), what is said
    /// in its words blocks as `words` keeps it; none of a block with no version.
    fn in_work(
        kept: Kept<'_>,
        words: &driver::news::Words,
        page: Option<&decide::VersionPage>,
        block: &BlockId,
    ) -> Result<VersionsPart, Broken> {
        let Some(page) = page else {
            return Ok(VersionsPart {
                versions: Vec::new(),
                earlier: 0,
            });
        };
        let told = Told::of(&kept, words);
        let versions = (page.versions.iter())
            .map(|paged| {
                let version = &paged.version;
                if version.meaning.is_some() && paged.meaning.is_none() {
                    return Err(Broken(format!(
                        "the meaning of {block}'s version {} is no version",
                        paged.number
                    )));
                }
                version_numbered(kept, &told, block, version, paged.number, paged.meaning)
            })
            .collect::<Result<_, Broken>>()?;
        Ok(VersionsPart {
            versions,
            earlier: page.earlier,
        })
    }
}

/// The number of the block's version written at this place: the place of the first version there among the block's
/// versions as the walk reads them, in the order they were written, counted from one, found by halving.
fn number_among(versions: &[VersionView], block: &BlockId, at: Seq) -> Result<u64, Broken> {
    let i = versions.partition_point(|version| version.at < at);
    match versions.get(i) {
        Some(version) if version.at == at => Ok(i as u64 + 1),
        _ => Err(Broken(format!("the work has no version of {block} at {}", at.0))),
    }
}

impl StepsPart {
    /// The part of the history of the work of this number before this place, or its latest part where none is given, as
    /// the driver holds it now, with the versions its steps name; none where the driver has no such work.
    pub fn of(
        driver: &Driver,
        number: WorkNumber,
        before: Option<u64>,
        now: Time,
    ) -> Result<Option<StepsPart>, Broken> {
        let Some(kept) = driver.work(number) else {
            return Ok(None);
        };
        // The version each write of the part wrote, read through the records' index by its write, as the work's view
        // gives it, without walking its cells, which a part of its history does not show.
        let written = |i: usize| {
            (driver.written_version_of(number, i))
                .ok_or_else(|| Broken(format!("the write at {i} of {number}'s writes is no version")))
        };
        // default: a part asked for before no place is the latest part.
        let cut = before.map_or(Cut::Latest, Cut::Before);
        let judged = driver.judged(Some(number), now);
        let misses = |runs: &[(RunId, usize)]| driver.misses_of(number, runs);
        let tally = (driver.tally(number))
            .ok_or_else(|| Broken(format!("the driver shows {number} and has no tally of it")))?;
        let words = (driver.words(number))
            .ok_or_else(|| Broken(format!("the driver shows {number} and keeps no words of it")))?;
        let told = Told::of(&kept, words);
        history(
            kept,
            tally,
            &written,
            cut,
            &misses,
            &judged,
            Some((&told, &Named::new())),
        )
        .map(Some)
    }
}

/// One run of a work in full, as the Step tab draws it, read by itself whatever its age: the run with its rounds in
/// detail; each new session it began, in the order of their places; and each block it wrote, with the versions of it
/// the run wrote, in the order written.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RunPage {
    pub run: Run,
    /// Each a [`Step::Session`]: a session with an id of its own is the run's where the run's round is the first of its
    /// line in it; one begun again under its id, or compacted, where the run's round of its line began last before it
    /// was recorded. A session whose first round has not begun is no run's yet.
    pub sessions: Vec<Step>,
    pub blocks: Vec<RunBlock>,
}

/// A block a run wrote, with the versions of it the run wrote, in the order written.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RunBlock {
    pub name: String,
    pub versions: Vec<Version>,
}

impl RunPage {
    /// The run of this number of the work of this number, as the driver holds it now; none where the driver has no such
    /// work, or the work no such run.
    pub fn of(driver: &Driver, number: WorkNumber, run: u64, now: Time) -> Result<Option<RunPage>, Broken> {
        let Some(kept) = driver.work(number) else {
            return Ok(None);
        };
        let tally = (driver.tally(number))
            .ok_or_else(|| Broken(format!("the driver shows {number} and has no tally of it")))?;
        let versions = |run: RunId, answers: &[BlockId]| driver.run_versions_of(number, run, answers);
        let judged = driver.judged(Some(number), now);
        let misses = |runs: &[(RunId, usize)]| driver.misses_of(number, runs);
        let words = (driver.words(number))
            .ok_or_else(|| Broken(format!("the driver shows {number} and keeps no words of it")))?;
        RunPage::in_work(kept, tally, words, &versions, RunId(run), &misses, &judged)
    }

    /// The run of the work kept, its own versions as `versions` reads them, given the blocks whose versions answer a
    /// cell's run's questions ([`answer_blocks`]), with the misses of its rounds as `misses` gives them and its rounds and
    /// calls as judged; none where the work has no such run.
    #[allow(clippy::too_many_arguments)]
    fn in_work(
        kept: Kept<'_>,
        tally: &Tally,
        words: &driver::news::Words,
        versions: &RunVersionsOf<'_>,
        run: RunId,
        misses: &MissesOf<'_>,
        judged: &driver::judged::Judged,
    ) -> Result<Option<RunPage>, Broken> {
        let work = kept.work;
        let Some(&started) = tally.detail().started.get(&run) else {
            return Ok(None);
        };
        let number = kept.head.number;
        let blocks = (versions(run, &answer_blocks(kept)))
            .ok_or_else(|| Broken(format!("the driver shows {number} and has no versions of it")))?;
        let started = &work.records.started[started];
        let read = (of_runs(work, tally, &BTreeSet::from([run])).remove(&run))
            .ok_or_else(|| Broken(format!("the records of run {} were not read", run.0)))?;
        let mut detailed = run_of(kept, started, read)?;
        let missed = misses(&[(run, detailed.rounds.len())]);
        in_detail(kept, tally, std::iter::once(&mut detailed), &missed, judged)?;
        let sessions = begun_by(kept, tally, started)?;
        // What the owner is told of the versions it shows, from what the driver keeps of the work's words.
        let told = Told::of(&kept, words);
        let mut wrote = Vec::new();
        for (block, versions) in &blocks {
            let mut of_run = Vec::new();
            count_versions_read(versions.len());
            // Each version is numbered among the block's versions by halving them, as the first version at its place, as a
            // page of the block's versions numbers it.
            let number = |at: Seq| {
                (decide::first_version_number(&work.records, block, at))
                    .ok_or_else(|| Broken(format!("the work has no version of {block} at {}", at.0)))
            };
            for version in versions {
                // Its writer is the run, as the one rule of who wrote a version says.
                if matches!(writer_of(kept, block, version)?, Writer::Run { run: by, .. } if by == run.0) {
                    let meaning = version.meaning.map(number).transpose()?;
                    of_run.push(version_numbered(
                        kept,
                        &told,
                        block,
                        version,
                        number(version.at)?,
                        meaning,
                    )?);
                }
            }
            if !of_run.is_empty() {
                wrote.push(RunBlock {
                    name: block.to_string(),
                    versions: of_run,
                });
            }
        }
        Ok(Some(RunPage {
            run: detailed,
            sessions,
            blocks: wrote,
        }))
    }
}

/// The versions a run of a work wrote, by block, as the walk of its flow reads them, given the blocks whose versions
/// answer a cell's run's questions ([`Driver::run_versions_of`]); none where the driver does not hold the work.
type RunVersionsOf<'d> = dyn Fn(RunId, &[BlockId]) -> Option<Versions> + 'd;

/// The blocks whose versions answer the questions of a cell's run, as the version the work is on names their source:
/// the run that asked writes them, as the questions it asked.
fn answer_blocks(kept: Kept<'_>) -> Vec<BlockId> {
    (kept.on.outline().into_iter())
        .flat_map(|outline| outline.from.iter())
        .filter(|(_, source)| source.as_str() == flow::ANSWER)
        .map(|(block, _)| block.clone())
        .collect()
}

/// The new sessions the run began, in the order of their places, each as a [`Step::Session`]. Of the line its cell
/// runs in, a session with an id of its own is begun by the first round of the line after it, where that round runs in
/// it, no later session with an id of its own coming first; one begun again under its id, or compacted, by the round of
/// the line that began last before it, which was under way as it was recorded. Each round is placed where it began, as
/// a round's session is counted ([`work::sessions::of_round`]). The lines are those the run's rounds ran in, each as the
/// version the work was on as the round began puts it ([`Tally::line_of_round`]), which a version that moves the run's
/// cell to another line does not change for the rounds before it.
fn begun_by(kept: Kept<'_>, tally: &Tally, started: &decide::Started) -> Result<Vec<Step>, Broken> {
    let (began, _) = tally.rounds_of(started.run);
    let lines: BTreeSet<&str> = (1..=began.len())
        .filter_map(|number| tally.line_of_round(started.run, number))
        .collect();
    let mut found = Vec::new();
    for line in lines {
        found.extend(begun_on(kept.work, tally, started, line)?);
    }
    found.sort_by_key(|step| match step {
        Step::Session { at, .. } => *at,
        _ => 0,
    });
    Ok(found)
}

/// The new sessions the run began on this line ([`begun_by`]).
fn begun_on(work: &Work, tally: &Tally, started: &decide::Started, line: &str) -> Result<Vec<Step>, Broken> {
    let detail = tally.detail();
    // Where each round of the line began, and its run, and the line's new sessions, in the order of their places.
    // default: a line no round of which began has none, and one that began no new session has none.
    let rounds = detail.line_rounds.get(line).map_or(&[][..], Vec::as_slice);
    // default: a line that began no new session has none.
    let sessions = detail.line_sessions.get(line).map_or(&[][..], Vec::as_slice);
    let own = tally.own_of(line);
    // The sessions the run can have begun lie after the line's round before the run's first, and before the line's
    // round after its last.
    let (began, _) = tally.rounds_of(started.run);
    let (Some(first), Some(last)) = (began.first(), began.last()) else {
        return Ok(Vec::new());
    };
    let before = rounds
        .partition_point(|(at, _)| at < first)
        .checked_sub(1)
        .map(|i| rounds[i].0);
    let after = rounds
        .get(rounds.partition_point(|(at, _)| at <= last))
        .map(|(at, _)| *at);
    // default: with no round of the line before the run's first, its sessions are looked at from the line's first.
    let from = before.map_or(0, |before| sessions.partition_point(|(at, _)| *at <= before));
    // default: with no round of the line after the run's last, its sessions are looked at to the line's latest.
    let to = after.map_or(sessions.len(), |after| sessions.partition_point(|(at, _)| *at < after));
    count_detail_read(to.saturating_sub(from));
    let mut found = Vec::new();
    for &(at, position) in &sessions[from..to.max(from)] {
        let session = &work.sessions[position];
        let by = if session.why.own_id() {
            let next = own.get(own.partition_point(|own| *own <= at));
            let first = rounds.partition_point(|(began, _)| *began <= at);
            (rounds.get(first))
                .filter(|(began, _)| next.is_none_or(|next_own| began < next_own))
                .map(|(_, by)| *by)
        } else {
            let before = rounds.partition_point(|(began, _)| *began < at);
            before.checked_sub(1).map(|last| rounds[last].1)
        };
        if by == Some(started.run) {
            found.push(Step::Session {
                at: at.0,
                time: time(work, at)?,
                line: session.line.clone(),
                why: SessionWhy::of(&session.why),
                actor: None,
                reason: None,
            });
        }
    }
    Ok(found)
}

/// A step of a work's history before it is worked out: which record it is made from, by its place in its list of the
/// records, and, of a write, which version of its block it wrote, by its place among the block's versions.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Entry {
    Run(usize),
    /// A write, by its position in the list of writes.
    Wrote(usize),
    LetGo(usize),
    ReleaseExchange(usize),
    Pause(usize),
    OwnerWaitWithdrawal(usize),
    Cancel(usize),
    MergedOutside(usize),
    Reopen(usize),
    Session(usize),
}

/// The versions of each block of a work, in the order they were written, as the deciding code's view gives them.
pub(crate) type Versions = BTreeMap<BlockId, Vec<VersionView>>;

/// The version the write at a position of a work's list of writes wrote, as the deciding code reads it: what a step of
/// the work's history that is a write reads of its version.
type WrittenOf<'a> = dyn Fn(usize) -> Result<VersionView, Broken> + 'a;

/// The version the write at a position of the work's list of writes wrote, found among these versions of every block:
/// the first version of its block at its place, as a person's or the outside's write comes before a run's at one place.
fn written_among<'v>(kept: Kept<'v>, blocks: &'v Versions) -> impl Fn(usize) -> Result<VersionView, Broken> + 'v {
    move |i| {
        let written = &kept.work.records.written[i];
        let missing = || {
            Broken(format!(
                "the write of {} at {} is no version",
                written.block, written.at.0
            ))
        };
        let versions = blocks.get(&written.block).ok_or_else(missing)?;
        let first = versions.partition_point(|version| version.at < written.at);
        (versions.get(first))
            .filter(|version| version.at == written.at)
            .cloned()
            .ok_or_else(missing)
    }
}

#[cfg(test)]
thread_local! {
    /// How many times a read passed over the records of every run of a work ([`of_runs`]) or every call beside its
    /// rounds ([`beside_rounds`]) on this thread: what a test of a read that must not pass over the whole work counts.
    pub(crate) static WHOLE_READS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// Counts a pass over the records of every run of a work, or every call beside its rounds ([`WHOLE_READS`]).
#[cfg(test)]
fn count_whole_read() {
    WHOLE_READS.with(|reads| reads.set(reads.get() + 1));
}

/// Counts nothing outside the tests.
#[cfg(not(test))]
fn count_whole_read() {}

#[cfg(test)]
thread_local! {
    /// How many entries of a work's records a reading of a part of its history or of one run visited on this thread: the
    /// steps a part is read back over ([`part_back_from_the_cut`]) or every step placed ([`part_of_every_step`]), and
    /// what its runs read in detail ([`of_runs`], [`in_detail`], [`begun_by`]), and what the System view's part of a
    /// work reads of what changed since its part before (`crate::system`): what a test of a part, of one run, or of the
    /// System view's part counts.
    pub(crate) static DETAIL_READ: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    /// How many versions a reading of one run looked through on this thread to find those the run wrote ([`RunPage`]):
    /// those the records' index gives as the run's own ([`decide::run_versions`]), what the tests of a run's page count.
    static VERSIONS_READ: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// Counts versions a reading of one run looked through ([`VERSIONS_READ`]).
#[cfg(test)]
fn count_versions_read(versions: usize) {
    VERSIONS_READ.with(|read| read.set(read.get() + versions));
}

/// Counts nothing outside the tests.
#[cfg(not(test))]
fn count_versions_read(_: usize) {}

/// Counts entries a reading of some of a work's runs in detail visited ([`DETAIL_READ`]).
#[cfg(test)]
pub(crate) fn count_detail_read(entries: usize) {
    DETAIL_READ.with(|read| read.set(read.get() + entries));
}

/// Counts nothing outside the tests.
#[cfg(not(test))]
pub(crate) fn count_detail_read(_: usize) {}

/// The rounds that missed their session's prompt cache of these runs of a work, each given with how many rounds it has.
type MissesOf<'d> = dyn Fn(&[(RunId, usize)]) -> Vec<driver::cache::Miss> + 'd;

/// The part of the work's history the cut asks for: every step of the work, or, of those before a place or of all, the
/// latest [`RUNS`] runs and every other step from the oldest of them on, at most [`STEPS`] steps, so that a part may
/// begin between two runs, and, in the latest part, each run still open from before them, at its place; with what comes
/// before the part, where anything does. A write from outside the work is no step. Of records whose lists keep the
/// order of their places, as the engine writes them, a part is read back from the cut to where it begins and no further
/// ([`part_back_from_the_cut`]); else, and for the whole, every step is placed. Only the steps of the part are worked
/// out, its runs in detail, the misses of their rounds as `misses` gives them for each run and its number of rounds.
/// What comes before a part says what its rows read from before it ([`before_part`]). Where `versions` is given, the
/// part holds the versions its steps name ([`named_by`]) and those of `versions`' places, each told to the owner as
/// `versions`' telling says ([`blocks_named`]); else it holds none, as the page of a whole history gives every version.
fn history(
    kept: Kept<'_>,
    tally: &Tally,
    written: &WrittenOf<'_>,
    cut: Cut,
    misses: &MissesOf<'_>,
    judged: &driver::judged::Judged,
    versions: Option<(&Told<'_>, &Named)>,
) -> Result<StepsPart, Broken> {
    let work = kept.work;
    let records = &work.records;
    // Each write's version is read once, for whether the write is a step and for the step it is.
    let read: std::cell::RefCell<BTreeMap<usize, VersionView>> = std::cell::RefCell::new(BTreeMap::new());
    let once = |i: usize| -> Result<VersionView, Broken> {
        if let Some(version) = read.borrow().get(&i) {
            return Ok(version.clone());
        }
        let version = written(i)?;
        read.borrow_mut().insert(i, version.clone());
        Ok(version)
    };
    let written: &WrittenOf<'_> = &once;
    let (part, earlier) = match cut {
        Cut::Latest | Cut::Before(_) if records.orderly() => part_back_from_the_cut(kept, tally, written, cut)?,
        Cut::Whole | Cut::Latest | Cut::Before(_) => part_of_every_step(kept, written, cut)?,
    };
    let chosen: BTreeSet<RunId> = (part.iter())
        .filter_map(|(_, entry)| match entry {
            Entry::Run(i) => Some(records.started[*i].run),
            _ => None,
        })
        .collect();
    let mut of = of_runs(work, tally, &chosen);
    let mut named = match versions {
        Some(_) => named_by(kept, &part),
        None => Named::new(),
    };
    let mut steps = Vec::with_capacity(part.len());
    for (_, entry) in part {
        steps.push(step_of(kept, written, entry, &mut of)?);
    }
    let counted: Vec<(RunId, usize)> = (steps.iter())
        .filter_map(|step| match step {
            Step::Run(run) => Some((RunId(run.run), run.rounds.len())),
            _ => None,
        })
        .collect();
    let missed = misses(&counted);
    let runs = (steps.iter_mut()).filter_map(|step| match step {
        Step::Run(run) => Some(run),
        _ => None,
    });
    in_detail(kept, tally, runs, &missed, judged)?;
    let earlier = earlier
        .map(|earlier| before_part(kept, tally, &steps, earlier))
        .transpose()?;
    let blocks = match versions {
        Some((told, also)) => {
            for (block, places) in also {
                named.entry(block.clone()).or_default().extend(places);
            }
            blocks_named(kept, tally, told, &named)?
        }
        None => Vec::new(),
    };
    Ok(StepsPart { steps, blocks, earlier })
}

/// The places of versions of a work's blocks, by block, in the order of their places.
type Named = BTreeMap<BlockId, BTreeSet<Seq>>;

/// The places of the versions the steps of a part name, by block: of each run, the version of each block it started
/// from ([`decide::Started::basis`]); of each write, the version it wrote. What each version's meaning is from is read
/// with it ([`blocks_named`]).
fn named_by(kept: Kept<'_>, part: &[(Seq, Entry)]) -> Named {
    let records = &kept.work.records;
    let mut named = Named::new();
    for (_, entry) in part {
        match entry {
            Entry::Run(i) => {
                for (block, at) in &records.started[*i].basis {
                    if let Some(at) = at {
                        named.entry(block.clone()).or_default().insert(*at);
                    }
                }
            }
            Entry::Wrote(i) => {
                let written = &records.written[*i];
                named.entry(written.block.clone()).or_default().insert(written.at);
            }
            Entry::LetGo(_)
            | Entry::ReleaseExchange(_)
            | Entry::Pause(_)
            | Entry::OwnerWaitWithdrawal(_)
            | Entry::Cancel(_)
            | Entry::MergedOutside(_)
            | Entry::Reopen(_)
            | Entry::Session(_) => {}
        }
    }
    named
}

/// Of each block `named` names, the first version written at each of its places and the version that version's meaning
/// is from, each read through the records' index by its place as the walk of the work's flow reads it, in the order
/// they were written; with how many versions the block has and how many hold something, read through the index, and
/// the one cell that wrote those, as the driver keeps it ([`driver::history::Detail::writer`]). None of the block's
/// other versions is read.
fn blocks_named(kept: Kept<'_>, tally: &Tally, told: &Told<'_>, named: &Named) -> Result<Vec<Block>, Broken> {
    let records = &kept.work.records;
    // A work no flow decides now has ended: its versions are read from its records alone, as the driver reads them.
    let flow = kept.on.end().is_none().then_some(&kept.flow.flow);
    let mut blocks = Vec::with_capacity(named.len());
    for (block, places) in named {
        let mut versions: BTreeMap<u64, Version> = BTreeMap::new();
        let mut read = |at: Seq| -> Result<Option<Seq>, Broken> {
            let paged = (decide::version_at_place(flow, records, block, at))
                .ok_or_else(|| Broken(format!("the work has no version of {block} at {}", at.0)))?;
            let version = &paged.version;
            if version.meaning.is_some() && paged.meaning.is_none() {
                return Err(Broken(format!(
                    "the meaning of {block}'s version {} is no version",
                    paged.number
                )));
            }
            count_versions_read(1);
            if let std::collections::btree_map::Entry::Vacant(vacant) = versions.entry(paged.number) {
                vacant.insert(version_numbered(
                    kept,
                    told,
                    block,
                    version,
                    paged.number,
                    paged.meaning,
                )?);
            }
            Ok(version.meaning)
        };
        for &at in places {
            if let Some(meaning) = read(at)? {
                read(meaning)?;
            }
        }
        // The latest version that holds something, with how many come before it, and how many the block has.
        let page = (decide::version_page(flow, records, block, None, 1))
            .ok_or_else(|| Broken(format!("the work has no version of {block}")))?;
        blocks.push(Block {
            name: block.to_string(),
            count: page.count,
            held: page.earlier + page.versions.len() as u64,
            writer: tally.detail().writer(block).map(ToString::to_string),
            lines: None,
            versions: versions.into_values().collect(),
        });
    }
    Ok(blocks)
}

/// What comes before a part of a work's history, with what the rows of the part read from before it, as the whole
/// history gives it: of each cell with a run in the part, when the cell's latest run before its first run in the part
/// began, found among the cell's starts the driver keeps by halving ([`driver::history::Detail::cell_starts`]); and the
/// calls the results that started the part's runs came from that no run of the part made, each read with the run that
/// made it.
fn before_part(kept: Kept<'_>, tally: &Tally, steps: &[Step], earlier: Earlier) -> Result<Earlier, Broken> {
    let work = kept.work;
    let detail = tally.detail();
    // Of each cell, the place of its first run in the part; the calls the part's runs made; and those their results
    // came from.
    let mut first: BTreeMap<&str, u64> = BTreeMap::new();
    let mut made: BTreeSet<u64> = BTreeSet::new();
    let mut named: BTreeSet<u64> = BTreeSet::new();
    for step in steps {
        let Step::Run(run) = step else { continue };
        let at = first.entry(run.cell.as_str()).or_insert(run.at);
        *at = (*at).min(run.at);
        made.extend(run.halts.iter().map(|halt| halt.halt));
        for cause in &run.because {
            if let Cause::Results { halts } = cause {
                named.extend(halts);
            }
        }
    }
    let mut began = BTreeMap::new();
    for (cell, at) in first {
        let starts = detail.cell_starts.get(&CellId::from(cell));
        // default: a cell of which no start was read has no run before the part.
        let starts = starts.map_or(&[][..], Vec::as_slice);
        count_detail_read(1);
        if let Some(i) = starts.partition_point(|start| start.0 < at).checked_sub(1) {
            began.insert(cell.to_string(), time(work, starts[i])?);
        }
    }
    // The runs before the part that made those calls, each read once.
    let mut makers: BTreeMap<RunId, BTreeSet<HaltId>> = BTreeMap::new();
    for &halt in named.difference(&made) {
        // default: a call no run made has no row, as the whole history gives none.
        if let Some((run, _)) = tally.made(HaltId(halt)) {
            makers.entry(run).or_default().insert(HaltId(halt));
        }
    }
    let mut of = of_runs(work, tally, &makers.keys().copied().collect::<BTreeSet<RunId>>());
    let mut halts = Vec::new();
    for (run, wanted) in &makers {
        let read = (of.remove(run)).ok_or_else(|| Broken(format!("the records of run {} were not read", run.0)))?;
        for &called in read.halted.iter().filter(|(halted, ..)| wanted.contains(&halted.halt)) {
            halts.push(halt_row(work, *run, &read.ended, called)?);
        }
    }
    halts.sort_by_key(|halt| halt.halt);
    Ok(Earlier {
        began,
        halts,
        ..earlier
    })
}

/// The steps of a part of a work's history, each at its place, and what comes before the part, where anything does.
type Placed = (Vec<(Seq, Entry)>, Option<Earlier>);

/// The part of the work's history the cut asks for ([`history`]), every step of the work placed first.
fn part_of_every_step(kept: Kept<'_>, written: &WrittenOf<'_>, cut: Cut) -> Result<Placed, Broken> {
    let work = kept.work;
    let records = &work.records;
    let mut entries: Vec<(Seq, Entry)> = (records.started.iter().enumerate())
        .map(|(i, started)| (started.at, Entry::Run(i)))
        .collect();
    for (i, write) in records.written.iter().enumerate() {
        if let Some(entry) = written_step(kept, written, i)? {
            entries.push((write.at, entry));
        }
    }
    entries.extend((records.let_go.iter().enumerate()).map(|(i, let_go)| (let_go.at, Entry::LetGo(i))));
    entries.extend(
        (records.exchange_releases.iter().enumerate())
            .map(|(i, exchange_releases)| (exchange_releases.at, Entry::ReleaseExchange(i))),
    );
    entries.extend((records.pauses.iter().enumerate()).map(|(i, pause)| (pause.at, Entry::Pause(i))));
    entries.extend(
        records
            .owner_wait_withdrawals
            .iter()
            .enumerate()
            .map(|(i, e)| (e.at, Entry::OwnerWaitWithdrawal(i))),
    );
    entries.extend((records.cancels.iter().enumerate()).map(|(i, at)| (*at, Entry::Cancel(i))));
    entries.extend((records.outside_merges.iter().enumerate()).map(|(i, merge)| (merge.at, Entry::MergedOutside(i))));
    entries.extend((records.reopens.iter().enumerate()).map(|(i, at)| (*at, Entry::Reopen(i))));
    entries.extend((work.sessions.iter().enumerate()).map(|(i, session)| (session.at, Entry::Session(i))));
    entries.sort_by_key(|(at, _)| *at);
    count_detail_read(entries.len());
    let is_run = |entry: &(Seq, Entry)| matches!(entry.1, Entry::Run(_));
    let below = match cut {
        Cut::Whole | Cut::Latest => entries.len(),
        Cut::Before(place) => entries.partition_point(|(at, _)| at.0 < place),
    };
    // The part begins at the oldest of the latest runs it holds: what comes before that run is the part before it's.
    let from = match cut {
        Cut::Whole => 0,
        Cut::Latest | Cut::Before(_) => (entries[..below].iter().enumerate())
            .rev()
            .filter(|(_, entry)| is_run(entry))
            .nth(RUNS - 1)
            // default: with fewer runs than a part holds before the place, the runs reach back to the first step.
            .map_or(0, |(i, _)| i)
            .max(below.saturating_sub(STEPS)),
    };
    let ended: BTreeSet<RunId> = (records.finished.iter().map(|finished| finished.run))
        .chain(records.abandoned.iter().map(|abandoned| abandoned.run))
        .collect();
    let open = |entry: &&(Seq, Entry)| match entry.1 {
        Entry::Run(i) => !ended.contains(&records.started[i].run),
        Entry::Wrote(..)
        | Entry::LetGo(_)
        | Entry::ReleaseExchange(_)
        | Entry::Pause(_)
        | Entry::OwnerWaitWithdrawal(_)
        | Entry::Cancel(_)
        | Entry::MergedOutside(_)
        | Entry::Reopen(_)
        | Entry::Session(_) => false,
    };
    let held: Vec<(Seq, Entry)> = match cut {
        Cut::Latest => entries[..from].iter().filter(open).copied().collect(),
        Cut::Whole | Cut::Before(_) => Vec::new(),
    };
    let earlier = (from > 0).then(|| Earlier {
        before: entries[from].0.0,
        runs: entries[..from].iter().filter(|entry| is_run(entry)).count() as u64,
        sessions: (entries[..from].iter())
            .filter(|(_, entry)| matches!(entry, Entry::Session(_)))
            .count() as u64,
        began: BTreeMap::new(),
        halts: Vec::new(),
    });
    let part = held.into_iter().chain(entries[from..below].iter().copied()).collect();
    Ok((part, earlier))
}

/// The step a write of the work's records is, none where it was written from outside the work: such a write is a
/// version of its block and no step, as nothing reads it as one, and for a work that never ends it would be most of
/// the steps.
fn written_step(kept: Kept<'_>, written: &WrittenOf<'_>, i: usize) -> Result<Option<Entry>, Broken> {
    let block = &kept.work.records.written[i].block;
    let wrote = written(i)?;
    Ok((writer_of(kept, block, &wrote)? != Writer::Outside).then_some(Entry::Wrote(i)))
}

/// One list of a work's records whose entries are steps of its history, in the order of their places: how many entries
/// it holds, and the place of each and the step it is, none where it is no step.
struct Source<'a> {
    len: usize,
    at: Box<dyn Fn(usize) -> Seq + 'a>,
    step: StepOf<'a>,
}

/// The step the entry of a list at this position is, none where it is no step ([`Source`]).
type StepOf<'a> = Box<dyn Fn(usize) -> Result<Option<Entry>, Broken> + 'a>;

impl<'a> Source<'a> {
    fn of(
        len: usize,
        at: impl Fn(usize) -> Seq + 'a,
        step: impl Fn(usize) -> Result<Option<Entry>, Broken> + 'a,
    ) -> Source<'a> {
        Source {
            len,
            at: Box::new(at),
            step: Box::new(step),
        }
    }

    /// The writes at these places and positions in the list of writes, in the order of their places, each the step it
    /// is, none where it was written from outside the work and is no step.
    fn of_writes(kept: Kept<'a>, written: &'a WrittenOf<'a>, writes: &'a [(Seq, usize)]) -> Source<'a> {
        Source::of(
            writes.len(),
            move |i| writes[i].0,
            move |i| written_step(kept, written, writes[i].1),
        )
    }

    /// How many of its entries come before this place, found by halving.
    fn before(&self, place: Seq) -> usize {
        let (mut low, mut high) = (0, self.len);
        while low < high {
            let middle = low + (high - low) / 2;
            if (self.at)(middle) < place {
                low = middle + 1;
            } else {
                high = middle;
            }
        }
        count_detail_read(1);
        low
    }
}

/// The part of the work's history the cut asks for ([`history`]), of records whose lists keep the order of their places
/// ([`decide::Records::orderly`]): each list that holds steps is read back from the cut, the latest step of any of them
/// first, until the part holds [`RUNS`] runs or [`STEPS`] steps, so that a part reads the steps it holds and nothing
/// before; each run still open from before them is found among the runs the records' index keeps as open; and what
/// comes before the part is counted from where each list stopped. Of the writes, it reads where the driver keeps them
/// ([`driver::history::Detail`]) a person's and those from outside of the blocks the owner's words or the answers to
/// questions come from, and never the other writes from outside the work, which are no steps and most of the writes of
/// a work that never ends.
fn part_back_from_the_cut(kept: Kept<'_>, tally: &Tally, written: &WrittenOf<'_>, cut: Cut) -> Result<Placed, Broken> {
    let work = kept.work;
    let r = &work.records;
    let detail = tally.detail();
    let step = |entry: fn(usize) -> Entry| move |i: usize| -> Result<Option<Entry>, Broken> { Ok(Some(entry(i))) };
    // The lists in the order of the steps they hold at one place; the writes and the sessions of each line from where
    // the driver keeps them in the order of their places.
    let mut sources = vec![Source::of(r.started.len(), |i| r.started[i].at, step(Entry::Run))];
    sources.push(Source::of_writes(kept, written, &detail.people));
    for (block, writes) in &detail.outside {
        if matches!(kept.from(block), Some(flow::WORDS | flow::ANSWER)) {
            sources.push(Source::of_writes(kept, written, writes));
        }
    }
    sources.extend([
        Source::of(r.let_go.len(), |i| r.let_go[i].at, step(Entry::LetGo)),
        Source::of(
            r.exchange_releases.len(),
            |i| r.exchange_releases[i].at,
            step(Entry::ReleaseExchange),
        ),
        Source::of(r.pauses.len(), |i| r.pauses[i].at, step(Entry::Pause)),
        Source::of(
            r.owner_wait_withdrawals.len(),
            |i| r.owner_wait_withdrawals[i].at,
            step(Entry::OwnerWaitWithdrawal),
        ),
        Source::of(r.cancels.len(), |i| r.cancels[i], step(Entry::Cancel)),
        Source::of(
            r.outside_merges.len(),
            |i| r.outside_merges[i].at,
            step(Entry::MergedOutside),
        ),
        Source::of(r.reopens.len(), |i| r.reopens[i], step(Entry::Reopen)),
    ]);
    let (runs_source, sessions_from) = (0, sources.len());
    for sessions in detail.line_sessions.values() {
        sources.push(Source::of(
            sessions.len(),
            move |i| sessions[i].0,
            move |i| Ok(Some(Entry::Session(sessions[i].1))),
        ));
    }
    let mut left: Vec<usize> = (sources.iter())
        .map(|source| match cut {
            Cut::Before(place) => source.before(Seq(place)),
            Cut::Whole | Cut::Latest => source.len,
        })
        .collect();
    let mut part: Vec<(Seq, Entry)> = Vec::new();
    let mut runs = 0;
    while part.len() < STEPS && runs < RUNS {
        // The list whose entry before where it stopped comes latest; of two at one place, the list read later.
        let latest = (0..sources.len())
            .filter(|&k| left[k] > 0)
            .max_by_key(|&k| ((sources[k].at)(left[k] - 1), k));
        let Some(k) = latest else {
            break;
        };
        left[k] -= 1;
        count_detail_read(1);
        if let Some(entry) = (sources[k].step)(left[k])? {
            runs += usize::from(matches!(entry, Entry::Run(_)));
            part.push(((sources[k].at)(left[k]), entry));
        }
    }
    part.reverse();
    let Some(&(first, _)) = part.first() else {
        // default: with no step before the cut there is no part, and none before it.
        return Ok((part, None));
    };
    // Whether a step comes before the part: an entry left of a list that is a step, looked for back from where the list
    // stopped. Of every list but the writes of the answers to questions, the first entry looked at is one.
    let mut before = false;
    for (k, source) in sources.iter().enumerate() {
        let mut i = left[k];
        while !before && i > 0 {
            i -= 1;
            count_detail_read(1);
            before = (source.step)(i)?.is_some();
        }
    }
    let earlier = before.then(|| Earlier {
        before: first.0,
        runs: left[runs_source] as u64,
        sessions: left[sessions_from..].iter().sum::<usize>() as u64,
        began: BTreeMap::new(),
        halts: Vec::new(),
    });
    // Each run still open from before the part, which the latest part holds at its place.
    let held: Vec<(Seq, Entry)> = match cut {
        Cut::Latest => {
            let open = r.open_runs();
            count_detail_read(open.len());
            let mut held: Vec<(Seq, Entry)> = Vec::new();
            for run in open {
                let &i = (detail.started.get(&run))
                    .ok_or_else(|| Broken(format!("run {} is open, and its start was not read", run.0)))?;
                if r.started[i].at < first {
                    held.push((r.started[i].at, Entry::Run(i)));
                }
            }
            held.sort_by_key(|(at, _)| *at);
            held
        }
        Cut::Whole | Cut::Before(_) => Vec::new(),
    };
    Ok((held.into_iter().chain(part).collect(), earlier))
}

/// The step the entry of the work's history is, worked out from its record; of a run, from what `of` holds of it.
fn step_of(
    kept: Kept<'_>,
    written_of: &WrittenOf<'_>,
    entry: Entry,
    of: &mut BTreeMap<RunId, OfRun<'_>>,
) -> Result<Step, Broken> {
    let work = kept.work;
    let records = &work.records;
    Ok(match entry {
        Entry::Run(i) => {
            let started = &records.started[i];
            let run = of
                .remove(&started.run)
                .ok_or_else(|| Broken(format!("the records of run {} were not read", started.run.0)))?;
            Step::Run(run_of(kept, started, run)?)
        }
        Entry::Wrote(i) => {
            let written = &records.written[i];
            let version = &written_of(i)?;
            let (chars, unreadable) = chars(work, &written.block, written.at)?;
            Step::Wrote {
                at: written.at.0,
                time: time(work, written.at)?,
                block: written.block.to_string(),
                by: writer_of(kept, &written.block, version)?,
                changed: version.meaning == Some(version.at),
                value: written.value.clone(),
                chars,
                unreadable,
                // What the engine wrote in the moment of a person's act is the engine's.
                actor: actor_of(work, written.at).filter(|_| written.by == decide::Outsider::Person),
                why: (work
                    .acted_for(written.at)
                    .filter(|_| written.by == decide::Outsider::Person))
                .and_then(|acted| acted.why.clone()),
            }
        }
        Entry::ReleaseExchange(i) => {
            let release = &records.exchange_releases[i];
            Step::ReleaseExchange {
                at: release.at.0,
                time: time(work, release.at)?,
                sender: release.wait.pair.sender.clone(),
                recipient: release.wait.pair.recipient.clone(),
                version: release.wait.version.0,
                actor: actor_of(work, release.at),
                why: work.acted_for(release.at).and_then(|acted| acted.why.clone()),
            }
        }
        Entry::LetGo(i) => {
            let let_go = &records.let_go[i];
            Step::LetGo {
                at: let_go.at.0,
                time: time(work, let_go.at)?,
                cell: let_go.cell.to_string(),
                actor: actor_of(work, let_go.at),
                why: work.acted_for(let_go.at).and_then(|acted| acted.why.clone()),
            }
        }
        Entry::Pause(i) => {
            let pause = &records.pauses[i];
            let (at, time) = (pause.at.0, time(work, pause.at)?);
            if pause.paused {
                Step::Paused {
                    at,
                    time,
                    by: Pauser::of(pause.by),
                    why: pause.why.clone(),
                    actor: actor_of(work, pause.at).filter(|_| pause.by == decide::Pauser::Person),
                }
            } else {
                // A letting on has no reason among the records: one given is kept with who let the work on.
                let acted = work.acted_for(pause.at).filter(|_| pause.by == decide::Pauser::Person);
                Step::Resumed {
                    at,
                    time,
                    actor: acted.map(|acted| acted.by.clone()),
                    why: acted.and_then(|acted| acted.why.clone()),
                }
            }
        }
        Entry::OwnerWaitWithdrawal(i) => {
            let e = &records.owner_wait_withdrawals[i];
            Step::OwnerWaitWithdrawn {
                at: e.at.0,
                time: time(work, e.at)?,
                pause: e.pause.0,
                item_question: e.item_question,
                actor: actor_of(work, e.at),
            }
        }
        Entry::Cancel(i) => {
            let at = records.cancels[i];
            Step::Cancelled {
                at: at.0,
                time: time(work, at)?,
                why: work.why_cancelled.get(&at).cloned(),
                actor: actor_of(work, at),
            }
        }
        Entry::MergedOutside(i) => {
            let merge = &records.outside_merges[i];
            Step::MergedOutside {
                at: merge.at.0,
                time: time(work, merge.at)?,
                why: merge.why.clone(),
                actor: actor_of(work, merge.at),
            }
        }
        Entry::Reopen(i) => {
            let at = records.reopens[i];
            Step::Reopened {
                at: at.0,
                time: time(work, at)?,
                // default: a reopen always has its entry of why in `why_reopened`.
                why: work.why_reopened.get(&at).cloned().unwrap_or_default(),
                actor: actor_of(work, at),
            }
        }
        Entry::Session(i) => {
            let session = &work.sessions[i];
            Step::Session {
                at: session.at.0,
                time: time(work, session.at)?,
                line: session.line.clone(),
                why: SessionWhy::of(&session.why),
                actor: (session.why == Why::Architect)
                    .then(|| actor_of(work, session.at))
                    .flatten(),
                reason: (session.why == Why::Architect)
                    .then(|| work.acted_for(session.at).and_then(|acted| acted.why.clone()))
                    .flatten(),
            }
        }
    })
}

impl Step {
    /// The place of the entry the step stands at.
    pub fn at(&self) -> u64 {
        match self {
            Step::Run(run) => run.at,
            Step::Wrote { at, .. }
            | Step::LetGo { at, .. }
            | Step::ReleaseExchange { at, .. }
            | Step::Paused { at, .. }
            | Step::Resumed { at, .. }
            | Step::OwnerWaitWithdrawn { at, .. }
            | Step::Cancelled { at, .. }
            | Step::MergedOutside { at, .. }
            | Step::Reopened { at, .. }
            | Step::Session { at, .. } => *at,
        }
    }

    /// When the step was made: of a run, when it began.
    pub fn time(&self) -> u64 {
        match self {
            Step::Run(run) => run.time,
            Step::Wrote { time, .. }
            | Step::LetGo { time, .. }
            | Step::ReleaseExchange { time, .. }
            | Step::Paused { time, .. }
            | Step::Resumed { time, .. }
            | Step::OwnerWaitWithdrawn { time, .. }
            | Step::Cancelled { time, .. }
            | Step::MergedOutside { time, .. }
            | Step::Reopened { time, .. }
            | Step::Session { time, .. } => *time,
        }
    }
}

/// The step an entry of an item's record that its work holds is ([`ByAPerson`]), worked out from its record: of a
/// write, from the version of its block `blocks` holds, which holds the versions of the blocks the entries worked out
/// together write.
pub(crate) fn step_by_a_person(kept: Kept<'_>, blocks: &Versions, by: ByAPerson) -> Result<Step, Broken> {
    let entry = match by {
        ByAPerson::Wrote(i) => Entry::Wrote(i),
        ByAPerson::Pause(i) => Entry::Pause(i),
        ByAPerson::OwnerWaitWithdrawal(i) => Entry::OwnerWaitWithdrawal(i),
        ByAPerson::LetGo(i) => Entry::LetGo(i),
        ByAPerson::ReleaseExchange(i) => Entry::ReleaseExchange(i),
        ByAPerson::Cancel(i) => Entry::Cancel(i),
        ByAPerson::MergedOutside(i) => Entry::MergedOutside(i),
        ByAPerson::Reopen(i) => Entry::Reopen(i),
        ByAPerson::Session(i) => Entry::Session(i),
    };
    step_of(kept, &written_among(kept, blocks), entry, &mut BTreeMap::new())
}

impl Cause {
    fn of(cause: &CauseOf, records: &Records) -> Result<Cause, Broken> {
        Ok(match cause {
            CauseOf::NoRecord => Cause::NoRecord,
            // The version the cell last worked from, as the run began; a cause recorded before that was recorded has
            // the `was` it recorded, the one it consumed.
            CauseOf::Changed {
                block,
                was,
                worked,
                behind,
            } => Cause::Changed {
                block: block.to_string(),
                worked_from: worked.or(*was).map(|at| numbered(records, block, at)).transpose()?,
                behind: *behind,
            },
            CauseOf::Results { halts } => Cause::Results {
                halts: halts.iter().map(|halt| halt.0).collect(),
            },
        })
    }
}

impl VersionPage {
    /// The content of the block's version of this number; none where the work has no such version.
    pub fn of(driver: &Driver, work: WorkNumber, block: &str, number: u64) -> Option<VersionPage> {
        let work = driver.work(work)?.work;
        let block = BlockId::from(block);
        let at = work.records.place(&block, number)?;
        let content = said_at(work, &block, at)?;
        Some(VersionPage {
            block: block.to_string(),
            number,
            content: content.to_string(),
        })
    }
}

impl RoundPage {
    /// The round of this number of the run, in full; none where the work has no such round.
    pub fn of(driver: &Driver, work: WorkNumber, run: u64, number: usize) -> Result<Option<RoundPage>, Broken> {
        let Some(kept) = driver.work(work) else {
            return Ok(None);
        };
        let work = kept.work;
        let run = RunId(run);
        let Some(given) = work.given.get(&(run, number)) else {
            return Ok(None);
        };
        let results = match given {
            GivenOf::Results(halts) => (halts.iter())
                .map(|halt| HaltPage::made(work, *halt))
                .collect::<Result<_, Broken>>()?,
            GivenOf::Task | GivenOf::SentBack(_) => Vec::new(),
        };
        let handed = match work.back.get(&(run, number)).map(|back| &**back) {
            Some(BackOf::HandedIn(handed) | BackOf::Returned { handed, .. }) => (handed.iter())
                .map(|h| HandedContent {
                    block: h.block.to_string(),
                    // default: of a block that cannot be read the round says so and why.
                    content: (h.content.read()).map_or_else(|why| why.to_string(), |content| content.to_string()),
                })
                .collect(),
            Some(BackOf::Asked(_) | BackOf::Failed { .. }) | None => Vec::new(),
        };
        Ok(Some(RoundPage {
            run: run.0,
            number,
            results,
            handed,
        }))
    }
}

impl ToldPage {
    pub fn of(told: service::Told) -> ToldPage {
        let tries = (told.tries.into_iter())
            .map(|t| TryPage {
                message: t.message,
                cut: t.cut,
                back: match t.back {
                    service::Back::Nothing => TryBack::Nothing,
                    service::Back::Returned(r) => TryBack::Returned {
                        text: r.text,
                        structured: r.structured,
                        printed: r.printed,
                    },
                    service::Back::Failed(why) => TryBack::Failed { why },
                    service::Back::Unreadable(why) => TryBack::Unreadable { why },
                },
                ran: t.ran.map(|on| RanOn {
                    level: on.level,
                    model: on.model,
                    effort: on.effort,
                }),
            })
            .collect();
        ToldPage {
            tries,
            left_out: told.left_out,
        }
    }
}

impl HaltPage {
    /// The halt of this number with its result; none where the work has no such halt.
    pub fn of(driver: &Driver, work: WorkNumber, halt: u64) -> Result<Option<HaltPage>, Broken> {
        let Some(kept) = driver.work(work) else {
            return Ok(None);
        };
        if !kept.work.halts.contains_key(&HaltId(halt)) {
            return Ok(None);
        }
        HaltPage::made(kept.work, HaltId(halt)).map(Some)
    }

    fn made(work: &Work, halt: HaltId) -> Result<HaltPage, Broken> {
        Ok(HaltPage {
            halt: halt.0,
            what: halt_of(work, halt, || wait_obstacle(work, halt))?,
            result: match work.result_text(halt) {
                Ok(result) => result.map(|result| result.to_string()),
                Err(why) => Some(why.to_string()),
            },
        })
    }
}

impl Act {
    /// The act as the loop takes it.
    pub fn taken(self) -> service::Act {
        match self {
            Act::Write {
                block,
                content,
                value,
                why,
            } => service::Act::Write {
                block: BlockId(block),
                content,
                value,
                why,
            },
            Act::ReleaseExchange {
                sender,
                recipient,
                version,
            } => service::Act::ReleaseExchange {
                wait: decide::ExchangeWait {
                    pair: decide::Exchange { sender, recipient },
                    version: Seq(version),
                },
            },
            Act::LetGo { cell } => service::Act::LetGo { cell: CellId(cell) },
            Act::GoOn { halt } => service::Act::GoOn { halt: HaltId(halt) },
            Act::Resume { why } => service::Act::Resume { why },
            Act::Cancel { why } => service::Act::Cancel { why },
            Act::EndRound { why } => service::Act::EndRound { why },
            Act::CancelMeasure { call, name, place, why } => service::Act::CancelMeasure {
                call: HaltId(call),
                name,
                place,
                why,
            },
            Act::Answer {
                question,
                version,
                option,
                why,
            } => service::Act::Answer {
                question,
                version,
                option,
                why,
            },
            Act::AnswerItemQuestion {
                message,
                version,
                option,
                why,
            } => service::Act::AnswerItemQuestion {
                message,
                version,
                option,
                why,
            },
            Act::Say { to, words } => service::Act::Say { to: to.taken(), words },
            Act::Remark {
                question,
                version,
                text,
            } => service::Act::Remark {
                question,
                version,
                text,
            },
            Act::Follow { why } => service::Act::Follow { why },
            Act::Unfollow { why } => service::Act::Unfollow { why },
            Act::Clear { upto } => service::Act::Clear { upto },
            Act::Mark { of, read } => service::Act::Mark { of: of.taken(), read },
        }
    }
}

impl NewItem {
    /// The item as the driver adds it, at the level it asks for, or where it asks for none at the level of its flow's
    /// root or else the default of these levels, of the project it asks for among these; or why it cannot be, in
    /// words.
    pub fn taken(self, levels: &Levels, projects: &Projects) -> Result<driver::NewItem, String> {
        levels
            .title_fits(&self.title)
            .map_err(|why| format!("The item's title: {why}"))?;
        let level = (self.level.as_deref())
            .map(|asked| levels.of_item(Some(asked)))
            .transpose()
            .map_err(|why| format!("The item's level: {why}"))?;
        let project = projects
            .of_item(&self.project)
            .map_err(|why| format!("The item's project: {why}"))?;
        Ok(driver::NewItem {
            title: self.title,
            level,
            default_level: levels.default().to_string(),
            project,
            depends_on: self.depends_on.into_iter().map(ItemNumber).collect(),
            tags: self.tags,
            continues: self.continues.map(Continues::kept),
            flow: self.flow,
            writes: (self.writes.into_iter())
                .map(|write| driver::FirstWrite {
                    block: BlockId(write.block),
                    content: write.content,
                    value: write.value,
                })
                .collect(),
            follow: self.follow,
            under: self.under.into_iter().map(ItemNumber).collect(),
            root: self.root,
        })
    }
}

impl RunningScope {
    /// The running scope as the driver holds it.
    pub fn of(driver: &Driver) -> RunningScope {
        let open: Vec<u64> = driver.scope().iter().map(|item| item.0).collect();
        let roots = driver.roots();
        let whole = !roots.is_empty() && roots.iter().all(|root| driver.scope().contains(root));
        RunningScope { open, whole }
    }
}

impl Engine {
    /// The engine as the driver holds it.
    pub fn of(driver: &Driver) -> Engine {
        let launched = driver.launched();
        Engine {
            running: Some(Running {
                program: launched.program.clone(),
                since: launched.at.0,
            }),
            items_in_flight: Some(driver.items_in_flight()),
            slots: ProjectSlots::of(driver),
            scope: RunningScope::of(driver),
            keep_warm: driver.keeping_warm(),
            architect_answers: driver.architect_answers(),
            stopping: driver.stopping().map(|stop| Stopping {
                since: stop.since.0,
                at_once: stop.at_once,
                works: stop.works,
            }),
        }
    }
}

impl Changed {
    pub fn of(changed: &service::Changed) -> Changed {
        Changed {
            works: changed.works.iter().map(|work| work.0).collect(),
            items: changed.items,
            copies: changed.copies,
            accounts: changed.accounts,
            observations: changed.observations,
            going: changed.going,
            nightly: changed.nightly,
            main: changed.main,
        }
    }
}

/// The number of the block's version written at this place, by which the pages give and take it: its place among the
/// block's versions, counted from one ([`Records::number`]).
fn numbered(records: &Records, block: &BlockId, at: Seq) -> Result<u64, Broken> {
    (decide::version_number(records, block, at))
        .ok_or_else(|| Broken(format!("the work has no version of {block} at {}", at.0)))
}

/// The deciding code's view of the work, which the driver holds, in the room what holds every work at once leaves it.
pub(crate) fn viewed_at(driver: &Driver, number: WorkNumber, at_once: &driver::AtOnce) -> Result<View, Broken> {
    (driver.view_at(number, at_once)).ok_or_else(|| Broken(format!("the driver shows {number} and has no view of it")))
}

/// What a stuck work does now, where it is at fault or stalled: what both views of the project's items say it by,
/// whatever else its summary's state puts first, as a question waiting for the owner.
pub(crate) fn stuck_now(driver: &Driver, every: &EveryWork<'_>, kept: Kept<'_>) -> Option<Now> {
    let number = kept.head.number;
    let now = match viewed_at(driver, number, every.at_once) {
        Ok(view) => Now::from_decision(
            kept,
            &view.decision,
            driver.held_at(number, every.at_once),
            driver,
            (every.at_once, every.standings()),
            &every.outages,
        ),
        Err(broken) => Now::after_failed_read(driver, kept, broken),
    };
    matches!(now, Now::Fault { .. } | Now::Stalled { .. }).then_some(now)
}

/// Why the work is stuck, in the words its summary says it ([`stuck_now`]).
pub(crate) fn stuck_reason(driver: &Driver, every: &EveryWork<'_>, kept: Kept<'_>) -> Option<String> {
    match stuck_now(driver, every, kept)? {
        Now::Fault { words } => Some(words),
        Now::Stalled { why, .. } => Some(why),
        _ => None,
    }
}

/// The link of the CI run a round or a call runs as, where what carries it out says it does, and the runner the run, or
/// the jobs of it, wait for where it says they wait for one.
fn runs_at(said: Option<&Along>) -> (Option<String>, Option<String>) {
    match said {
        Some(Along::Runs { at, queued_for }) => (
            Some(at.clone()),
            queued_for.as_ref().map(|queued| queued.runner.clone()),
        ),
        _ => (None, None),
    }
}

/// The link and the runner of a call as [`runs_at`] says them, none where the call is held: it is carried out nowhere
/// until its wait is over, and the run it last said it ran as is no longer where it stands.
fn call_runs_at(held: Option<&HeldCall>, said: Option<&Along>) -> (Option<String>, Option<String>) {
    if held.is_some() { (None, None) } else { runs_at(said) }
}

/// The machine a call waits for its turn on, and since when, where what carries it out says it does; none where the
/// call is held, as [`call_runs_at`] says.
fn call_waits_for_machine(held: Option<&HeldCall>, said: Option<&Along>) -> Option<MachineWait> {
    match (held, said) {
        (None, Some(Along::WaitsForMachine { machine, since, behind })) => Some(MachineWait {
            machine: machine.clone(),
            since: *since,
            behind: behind.as_ref().map(|held| held.work.0),
            turn: behind.as_ref().map(HeldTurn::of),
        }),
        _ => None,
    }
}

/// When the halt was made.
fn made(work: &Work, call: HaltId) -> Result<u64, Broken> {
    let at = work
        .records
        .halted_of(call)
        .map(|c| c.at)
        .ok_or_else(|| Broken(format!("halt {} was not made", call.0)))?;
    time(work, at)
}

/// When the entry at this place was added. Every entry the engine's loop adds has its time.
pub(crate) fn time(work: &Work, at: Seq) -> Result<u64, Broken> {
    (work.time_of(at).map(|time| time.0)).ok_or_else(|| Broken(format!("the entry at {} has no time", at.0)))
}

/// Who added the item of the work: who made its first moment, the add's; none where it was not kept.
pub(crate) fn added_by(work: &Work) -> Option<work::Actor> {
    // default: a work with no moment has no add to say who made: one kept before moments were, whose maker was not
    // kept either.
    let first = work.moments.first()?;
    actor_of(work, first.from)
}

/// The pause the work's add wrote, which keeps the reason the add gave: its first pause, where that is of the add's
/// moment, the work's first. A work added since the running scope was added writes none.
pub(crate) fn add_pause(work: &Work) -> Option<&decide::Pause> {
    let first = work.records.pauses.first()?;
    (work.moments.partition_point(|moment| moment.from <= first.at) == 1).then_some(first)
}

/// Who did the thing a person's entry at this place belongs to: none where it was kept before who did it was kept.
pub(crate) fn actor_of(work: &Work, at: Seq) -> Option<work::Actor> {
    work.acted_for(at).map(|acted| acted.by.clone())
}

/// The person who paused the work, where a person did and it was kept: the owner, a session or the architect of a
/// project. None where the engine paused it, and where the person who paused it was not kept. The summary's `paused_by`
/// reads it from here; the state's `actor` and the attention line read the same pause with `person_actor`, so all of
/// them name the same person.
pub(crate) fn pause_actor(work: &Work) -> Option<work::Actor> {
    decide::pause(&work.records).and_then(|pause| person_actor(work, pause.by, pause.at))
}

/// The person who made a pause, where the pause was a person's and was kept. Given the pause, so that a caller that has it
/// already reads the records once for it.
pub(crate) fn person_actor(work: &Work, by: decide::Pauser, at: Seq) -> Option<work::Actor> {
    if by == decide::Pauser::Person {
        actor_of(work, at)
    } else {
        None
    }
}

/// How long what a text says is, in characters, for the row that shows it: of one that cannot be read, no count, and
/// why.
fn counted(read: Result<Arc<str>, work::Unreadable>) -> (Option<usize>, Option<String>) {
    match read {
        Ok(text) => (Some(text.chars().count()), None),
        Err(why) => (None, Some(why.to_string())),
    }
}

/// [`counted`] of the version of the block written at this place.
fn chars(work: &Work, block: &BlockId, at: Seq) -> Result<(Option<usize>, Option<String>), Broken> {
    (work.content(block, at).transpose())
        .map(counted)
        .ok_or_else(|| Broken(format!("the version of {block} at {} has no content", at.0)))
}

/// Who wrote the version of the block of the work, by the rule a round is told it by, each block written from outside
/// the work coming from where the version the work is on says.
fn writer_of(kept: Kept<'_>, block: &BlockId, version: &VersionView) -> Result<Writer, Broken> {
    let from = |block: &BlockId| kept.from(block).map(str::to_string);
    Ok(match context::author_from(&from, &kept.work.records, block, version) {
        Author::Person => match actor_of(kept.work, version.at) {
            Some(work::Actor::Line { run, .. }) => Writer::Run {
                run: run.0,
                cell: cell_of(kept.work, run)?,
            },
            Some(work::Actor::Owner) => Writer::Owner,
            Some(work::Actor::Architect { project, .. }) => Writer::Architect { project },
            Some(work::Actor::Session(name)) => Writer::Session { name },
            None => Writer::Unknown,
        },
        Author::Nobody => Writer::Outside,
        Author::Run(run) => Writer::Run {
            run: run.0,
            cell: cell_of(kept.work, run)?,
        },
    })
}

/// Whether the work's item is its project's root, as the version the work is on has it; a work on none kept is on a
/// flow kept before any flow said so, and its item stands at none.
fn root(kept: Kept<'_>) -> bool {
    kept.on.architect()
}

/// Whether the work's flow only delivers, no cell of it an agent's, as the version the work is on has it. Of a work on
/// none kept, whether its flow only delivers is not known, and it is taken as a work of its own, whose row is drawn:
/// taken for a deliverable, its row would be hidden.
fn delivers(kept: Kept<'_>) -> bool {
    (kept.on.outline()).is_some_and(|outline| !outline.cells.iter().any(|c| c.agent))
}

/// The cell the version of the block is said to, where it is said to one: as the write of a person or from outside the
/// work that made it says; a run's version is said to none. The engine keeps the writes in the order of their places,
/// so the write is found by halving, and only records that are not in that order are looked through.
fn said_to(work: &Work, block: &BlockId, version: &VersionView) -> Option<String> {
    if matches!(version.by, decide::Writer::Run(_)) {
        return None;
    }
    let (written, at) = (&work.records.written, version.at);
    // The writes at the place alone, found by halving at both ends, so that what is read of them does not grow with the
    // writes after it.
    let first = written.partition_point(|w| w.at < at);
    let end = written.partition_point(|w| w.at <= at).max(first);
    let halved = written[first..end].iter().find(|w| w.block == *block);
    let found = halved.or_else(|| (written.iter()).find(|w| w.at == at && w.block == *block));
    found.and_then(|w| w.said_to.as_ref().map(|c| c.0.clone()))
}

/// Whether a round of the work has begun: the same fact as the first of its rounds having a time ([`Summary::from`]).
fn ran_a_round(work: &Work) -> bool {
    !work.records.rounds.is_empty()
}

/// Whether the run's last round that ended failed, its rounds that came back counted as the driver keeps them.
fn failed(work: &Work, tally: &Tally, run: RunId) -> bool {
    matches!(
        work.back.get(&(run, tally.returned(run))).map(|back| &**back),
        Some(BackOf::Failed { .. })
    )
}

/// The cell the run is of, as its first start says.
fn cell_of(work: &Work, run: RunId) -> Result<String, Broken> {
    work.records
        .started_of(run)
        .map(|start| start.cell.to_string())
        .ok_or_else(|| Broken(format!("run {} never started", run.0)))
}

/// What a work waits for from a source outside it, as the run that said so gives it: its cell, and what it wrote in the
/// block that keeps the work, in its own words.
/// What the work waits for while the cell `at` gathers, so many of what it gathers being new, as the decision says:
/// when the engine will run it, and the count of new versions that runs it at once, as its flow says.
fn gathering(kept: &Kept<'_>, at: &CellId, gathered: u32, decision: &Decision) -> Result<Waited, Broken> {
    let flow = &kept.flow.flow;
    let gathers = (flow.place(at))
        .and_then(|place| flow.cells()[place].gathers.as_ref())
        .ok_or_else(|| Broken(format!("the cell {at} gathers nothing")))?;
    let until = engine::gathered_until_of(kept.flow, kept.work, decision).ok_or_else(|| {
        Broken(format!(
            "no time is known when the cell {at} will have gathered long enough"
        ))
    })?;
    Ok(Waited::Gathering {
        until: until.0,
        gathered,
        versions: gathers.versions.get(),
        data: gathers.blocks.iter().map(BlockId::to_string).collect(),
    })
}

fn outside(work: &Work, source: &str, run: RunId, block: &BlockId) -> Result<Waited, Broken> {
    let finished = work.records.finish_of(run);
    let finished = finished.ok_or_else(|| Broken(format!("run {} never finished", run.0)))?;
    let why = said_at(work, block, finished.at).ok_or_else(|| Broken(format!("run {} wrote no {block}", run.0)))?;
    Ok(Waited::Outside {
        source: source.to_string(),
        cell: cell_of(work, run)?,
        why: why.to_string(),
    })
}

/// The call as held, where the host could not carry it out for now and the engine's wait for asking again is not over:
/// the wait it was last held until, how many times it was held in a row, and why.
fn held_call(work: &Work, call: HaltId) -> Result<Option<HeldCall>, Broken> {
    let records = &work.records;
    let Some(held) = records.current_holding(call) else {
        return Ok(None);
    };
    let Some(HaltOf::Wait { until, .. }) = work.halts.get(&held.wait) else {
        return Err(Broken(format!(
            "the call {} is held until the wait {}, which the work does not keep as a wait",
            call.0, held.wait.0
        )));
    };
    Ok(Some(HeldCall {
        until: until.0,
        // default: the count of holds clamps at the largest u32, which only a count beyond four billion reaches.
        failed: u32::try_from(records.holds(call)).unwrap_or(u32::MAX),
        obstacle: Obstacle::of(held.obstacle),
    }))
}

/// What kept the host from running the act's round that the engine's wait is for, and why, read by the halt's run and place.
fn wait_obstacle(work: &Work, wait: HaltId) -> Option<(Obstacle, String)> {
    let called = work.records.halted_of(wait)?;
    let ended = work.records.returns_before(called.run, called.at);
    obstacle_after(work, called.run, ended)
}

/// What kept the host from running the act's round that a wait made after the run's round of this number came back is
/// for, where that round was one it only kept from running for now.
fn obstacle_after(work: &Work, run: RunId, ended: usize) -> Option<(Obstacle, String)> {
    match work.back.get(&(run, ended)).map(|back| &**back) {
        Some(BackOf::Failed {
            failure: FailureOf::Held,
            hindrance: Some(hindrance),
            why,
            ..
        }) => Some((Obstacle::of(hindrance.obstacle), why.clone())),
        _ => None,
    }
}

/// What the halt is; of a wait, with what kept the host from running the act's round it is for, as `obstacle` finds it.
fn halt_of(work: &Work, halt: HaltId, obstacle: impl FnOnce() -> Option<(Obstacle, String)>) -> Result<Halt, Broken> {
    Ok(match work.halts.get(&halt) {
        Some(HaltOf::Asked(ask)) => match Ask::of(ask) {
            Ask::Tool { name, input } => Halt::Tool { name, input },
            Ask::Question { who, question } => Halt::Question { who, question },
        },
        Some(HaltOf::AtLimit(limit)) => Halt::AtLimit {
            limit: match limit {
                LimitOf::Returns { sent_back } => Limit::Returns { sent_back: *sent_back },
                LimitOf::Calls { made } => Limit::Calls { made: *made },
            },
        },
        Some(HaltOf::Wait { until, failed }) => {
            let (obstacle, why) = obstacle().unzip();
            Halt::Wait {
                until: until.0,
                failed: *failed,
                obstacle,
                why,
            }
        }
        None => return Err(Broken(format!("halt {} is not held", halt.0))),
    })
}

impl Ask {
    fn of(ask: &AskOf) -> Ask {
        match ask {
            AskOf::Tool { name, input } => Ask::Tool {
                name: name.clone(),
                input: input.clone(),
            },
            AskOf::Person { who, question } => Ask::Question {
                who: Person::of(who),
                question: question.clone(),
            },
        }
    }
}

impl Unmet {
    fn of(unmet: &UnmetOf, records: &Records) -> Result<Unmet, Broken> {
        let mut values = Vec::new();
        for (name, recorded) in unmet.values() {
            let value = match recorded {
                Recorded::Text(text) => text,
                Recorded::Version { block, at } => numbered(records, &block, at)?.to_string(),
            };
            values.push(UnmetValue {
                name: name.to_string(),
                value,
            });
        }
        Ok(Unmet {
            key: unmet.key().to_string(),
            values,
        })
    }
}

/// Gives each round of the runs the session of its line it runs in, by the records' count, each try of it the records
/// hold, with what was filled into its session, how it missed its session's cache, of these misses, and how it went
/// against the lines of its history, as each call of a tool did, as judged: what a work's page shows of a round. Each is
/// found where the driver keeps it as the records grow ([`driver::history::Detail`]), the round's session counted among
/// the places of its line's sessions with an id of their own ([`Tally::number_at`]).
fn in_detail<'r>(
    kept: Kept<'_>,
    tally: &Tally,
    runs: impl IntoIterator<Item = &'r mut Run>,
    misses: &[driver::cache::Miss],
    judged: &driver::judged::Judged,
) -> Result<(), Broken> {
    let of_work = kept.head.number;
    let work = kept.work;
    let records = &work.records;
    let detail = tally.detail();
    for r in runs {
        let run = RunId(r.run);
        // Where each of its rounds began, which the round's session is counted from.
        let (began, _) = tally.rounds_of(run);
        for halt in &mut r.halts {
            let against = judged.calls.get(&(of_work, HaltId(halt.halt)));
            halt.time = against.and_then(|against| against.time.as_ref()).map(Against::of);
            halt.size = against.and_then(|against| against.size.as_ref()).map(Against::of);
        }
        let results: BTreeMap<u64, u64> = (r.halts.iter())
            // default: a result the work holds no length of is listed as not recorded.
            .filter_map(|halt| Some((halt.halt, u64::try_from(halt.chars?).ok()?)))
            .collect();
        for round in &mut r.rounds {
            let number = round.number;
            // default: a round or call with no judgment of its history is unjudged, and the line of a cell is none
            // where its version puts it on none.
            round.judged = (judged.rounds.get(&(of_work, run, number))).map_or_else(Judged::default, Judged::of);
            round.estimated =
                (tally.measured_of(run, number)).is_some_and(|measured| work.measured[measured].measures.priced);
            round.missed = (misses.iter())
                .find(|m| m.run == run && m.round == number)
                .map(|m| Missed {
                    read: m.read,
                    held: m.held,
                    differs: match &m.cause {
                        driver::cache::Cause::Differs(parts) => parts.clone(),
                        driver::cache::Cause::Unknown | driver::cache::Cause::Fault => Vec::new(),
                    },
                    unknown: m.cause == driver::cache::Cause::Unknown,
                });
            // A round runs in the session its line was in as it began, its line as the version the work was on as it began
            // puts its cell, counted as the records count it ([`work::sessions::of_round`]) from the places of the line's
            // sessions with an id of their own the driver keeps.
            round.session =
                (tally.line_of_round(run, number).zip(began.get(number - 1))).map(|(line, began)| RoundSession {
                    line: line.to_string(),
                    number: tally.number_at(line, *began),
                });
            // default: a round with no try recorded has none.
            let tries = detail.tries.get(&(run, number)).map_or(&[][..], Vec::as_slice);
            count_detail_read(tries.len());
            round.tries = (tries.iter())
                .map(|&position| {
                    let ran = &work.ran[position];
                    // default: a try nothing was filled into has no fill.
                    let fills = (detail.fills.get(&(run, number, ran.attempt))).map_or(&[][..], Vec::as_slice);
                    count_detail_read(fills.len());
                    Ok(RoundTry {
                        attempt: ran.attempt,
                        ran: RanOn {
                            level: ran.on.level.clone(),
                            model: ran.on.model.clone(),
                            effort: ran.on.effort.clone(),
                        },
                        filled: (fills.iter())
                            .map(|&position| {
                                (work.filled[position].fills.iter())
                                    .map(|fill| Fill::of(fill, records))
                                    .collect::<Result<Vec<_>, _>>()
                            })
                            .collect::<Result<_, Broken>>()?,
                    })
                })
                .collect::<Result<_, Broken>>()?;
            let too_long = matches!(
                &round.back,
                Some(Back::Failed {
                    failure: Failure::PromptTooLong,
                    ..
                })
            );
            if too_long && let Some(&position) = tries.last() {
                let attempt = work.ran[position].attempt;
                // default: a try with nothing filled has no fill.
                let fills = (detail.fills.get(&(run, number, attempt))).map_or(&[][..], Vec::as_slice);
                round.sent = Some(sent_of(work, (run, number), attempt, fills, &results)?);
            }
        }
    }
    Ok(())
}

/// Every run of the work, in the order they started, each with its rounds, its calls and how it ended; a round's
/// session and tries are left out, for [`in_detail`] to give where they are shown. Each run's entries are found where
/// the driver keeps them ([`of_runs`]).
pub(crate) fn runs(kept: Kept<'_>, tally: &Tally) -> Result<Vec<Run>, Broken> {
    count_whole_read();
    let records = &kept.work.records;
    let all: BTreeSet<RunId> = records.started.iter().map(|started| started.run).collect();
    let mut of = of_runs(kept.work, tally, &all);
    (records.started.iter())
        .map(|started| {
            let run = (of.remove(&started.run))
                .ok_or_else(|| Broken(format!("the records of run {} were not read", started.run.0)))?;
            run_of(kept, started, run)
        })
        .collect()
}

/// The runs of these names that started, each as [`runs`] gives it, in the order of their first starts: what a reading
/// of some of the work's runs reads, each run's entries found where the driver keeps them ([`of_runs`]), and no other
/// run's.
pub(crate) fn runs_in(kept: Kept<'_>, tally: &Tally, names: &BTreeSet<RunId>) -> Result<Vec<Run>, Broken> {
    let records = &kept.work.records;
    let detail = tally.detail();
    let mut started: Vec<(usize, RunId)> = (names.iter())
        .filter_map(|run| detail.started.get(run).map(|&start| (start, *run)))
        .collect();
    started.sort_unstable();
    let named: BTreeSet<RunId> = started.iter().map(|(_, run)| *run).collect();
    let mut of = of_runs(kept.work, tally, &named);
    (started.iter())
        .map(|&(start, run)| {
            let read =
                (of.remove(&run)).ok_or_else(|| Broken(format!("the records of run {} were not read", run.0)))?;
            run_of(kept, &records.started[start], read)
        })
        .collect()
}

/// What the records hold of a run, each list in the order of its places: where its rounds began and ended, its halts
/// each with what was done of it and the first try its result was filled into, where the work does not hold the result,
/// and how it finished or was abandoned, the first of each where the records hold more.
#[derive(Debug, Default)]
struct OfRun<'w> {
    began: Vec<Seq>,
    ended: Vec<Seq>,
    halted: Vec<(&'w decide::Halted, Option<&'w decide::Done>, Option<TryOf>)>,
    finished: Option<&'w decide::Finished>,
    abandoned: Option<&'w decide::Abandoned>,
}

/// What the records hold of each of these runs, each found where the driver keeps it as the records grow
/// ([`driver::history::Detail`]): the run's rounds' begins and returns, its calls by their positions with each one's
/// first result and the first try its result was filled into, and its first finish and abandonment. Only these runs'
/// entries are read.
fn of_runs<'w>(work: &'w Work, tally: &Tally, runs: &BTreeSet<RunId>) -> BTreeMap<RunId, OfRun<'w>> {
    let records = &work.records;
    let detail = tally.detail();
    let mut of = BTreeMap::new();
    for &run in runs {
        let (began, ended) = tally.rounds_of(run);
        // default: a run that made no call has none.
        let calls = detail.calls.get(&run).map_or(&[][..], Vec::as_slice);
        count_detail_read(began.len() + ended.len() + calls.len());
        let mut halted = Vec::new();
        for &position in calls {
            let called = &records.halted[position];
            let done = detail.done.get(&called.halt).map(|&done| &records.done[done]);
            // Where a halt whose result the work does not hold was sent is read only of a halt that was done.
            let sent = (done.and_then(|_| detail.sent.get(&called.halt)))
                .filter(|_| !work.results.contains_key(&called.halt))
                .map(|&(run, round, attempt)| TryOf {
                    run: run.0,
                    round,
                    attempt,
                });
            halted.push((called, done, sent));
        }
        let finished = detail.finished.get(&run).map(|&finished| &records.finished[finished]);
        let abandoned = detail
            .abandoned
            .get(&run)
            .map(|&abandoned| &records.abandoned[abandoned]);
        let read = OfRun {
            began,
            ended,
            halted,
            finished,
            abandoned,
        };
        of.insert(run, read);
    }
    of
}

/// A call of the run whose rounds came back at `ended`, as the run gives it ([`HaltRow`]), worked out from what the
/// records hold of it: what was done of it and the first try its result was filled into ([`OfRun::halted`]). How long
/// it took and how long its result is, against their lines, are worked out with the run's detail ([`in_detail`]).
fn halt_row(
    work: &Work,
    run: RunId,
    ended: &[Seq],
    (halted, done, sent): (&decide::Halted, Option<&decide::Done>, Option<TryOf>),
) -> Result<HaltRow, Broken> {
    // A wait follows the run's rounds that came back before it was made, found among the run's own returns.
    let obstacle = || obstacle_after(work, run, ended.iter().filter(|at| **at < halted.at).count());
    let what = halt_of(work, halted.halt, obstacle)?;
    let actor = match &what {
        Halt::Question { .. } | Halt::AtLimit { .. } => done.and_then(|done| actor_of(work, done.at)),
        _ => None,
    };
    let result = work.result_text(halted.halt);
    Ok(HaltRow {
        halt: halted.halt.0,
        what,
        actor,
        made: time(work, halted.at)?,
        done: done.map(|done| time(work, done.at)).transpose()?,
        // default: a result that cannot be read has no count, and the row says why instead.
        chars: (result.as_ref().ok().and_then(Option::as_ref)).map(|result| result.chars().count()),
        unreadable: result.err().map(|why| why.to_string()),
        sent_in: sent,
        time: None,
        size: None,
    })
}

/// The run that started so, worked out from what the records hold of it.
fn run_of(kept: Kept<'_>, started: &decide::Started, of: OfRun<'_>) -> Result<Run, Broken> {
    let work = kept.work;
    let records = &work.records;
    let run = started.run;
    let OfRun {
        began,
        ended,
        halted,
        finished,
        abandoned,
    } = of;
    let mut rounds = Vec::new();
    for (i, &at) in began.iter().enumerate() {
        let number = i + 1;
        let began = time(work, at)?;
        let ended = ended.get(i).map(|&at| time(work, at)).transpose()?;
        let given = match work.given.get(&(run, number)) {
            Some(GivenOf::Task) => Given::Task,
            Some(GivenOf::Results(halts)) => Given::Results {
                halts: halts.iter().map(|halt| halt.0).collect(),
            },
            Some(GivenOf::SentBack(unmet)) => Given::SentBack {
                unmet: (unmet.iter())
                    .map(|unmet| Unmet::of(unmet, records))
                    .collect::<Result<_, Broken>>()?,
            },
            None => return Err(Broken(format!("round {number} of run {} was given nothing", run.0))),
        };
        // A return asks for calls or does the cell's work, and is shown as one that asked or one that handed in.
        let back = work.back.get(&(run, number)).map(|back| match &**back {
            BackOf::Asked(asks) => Back::Asked {
                asks: asks.iter().map(Ask::of).collect(),
            },
            BackOf::Returned { asks, .. } if !asks.is_empty() => Back::Asked {
                asks: asks.iter().map(Ask::of).collect(),
            },
            BackOf::HandedIn(handed) | BackOf::Returned { handed, .. } => Back::HandedIn {
                blocks: (handed.iter())
                    .map(|h| {
                        let (chars, unreadable) = counted(h.content.read());
                        Handed {
                            block: h.block.to_string(),
                            matters: h.matters,
                            value: h.value.clone(),
                            chars,
                            unreadable,
                        }
                    })
                    .collect(),
            },
            BackOf::Failed {
                why, failure, resets, ..
            } => Back::Failed {
                why: why.clone(),
                failure: Failure::of(*failure),
                resets: resets.map(|at| at.0),
            },
        });
        let took = ended.map(|_| work.spent.get(&(run, number)));
        let spent = match ended {
            None => None,
            Some(ended) => {
                let spent = (work.spent.get(&(run, number)))
                    .ok_or_else(|| Broken(format!("round {number} of run {} ended and took nothing", run.0)))?;
                Some(Spent::of(spent, ended.saturating_sub(began))?)
            }
        };
        let took = took.flatten();
        let asked_to_end = work.end_asked_of(run, number).map(|asked| AskedToEnd {
            actor: actor_of(work, asked.at),
            // default: whoever asks to end a round gives a reason, so only a record that kept none says nothing of it.
            why: (work.acted_for(asked.at).and_then(|acted| acted.why.clone())).unwrap_or_default(),
            came_back_first: came_back(back.as_ref()),
        });
        rounds.push(Round {
            number,
            began,
            ended,
            given,
            back,
            spent,
            context: took.and_then(|t| t.context_tokens),
            // default: a round under way has no spend yet, so it has taken no compactions.
            compactions: took.map_or(0, |t| t.compactions),
            session: None,
            tries: Vec::new(),
            missed: None,
            asked_to_end,
            sent: None,
            estimated: false,
            judged: Judged::default(),
        });
    }
    let mut halts = Vec::new();
    for called in halted {
        halts.push(halt_row(work, run, &ended, called)?);
    }
    let end = match (finished, abandoned) {
        (Some(finished), _) => Some(RunEnd::Finished {
            at: finished.at.0,
            time: time(work, finished.at)?,
            writes: (finished.writes.iter())
                .map(|write| {
                    let (chars, unreadable) = chars(work, &write.block, finished.at)?;
                    Ok(Handed {
                        block: write.block.to_string(),
                        matters: !write.meaning_unchanged,
                        value: write.value.clone(),
                        chars,
                        unreadable,
                    })
                })
                .collect::<Result<_, Broken>>()?,
        }),
        (None, Some(abandoned)) => Some(RunEnd::Abandoned {
            at: abandoned.at.0,
            time: time(work, abandoned.at)?,
            why: abandoned
                .why
                .clone()
                .or_else(|| (abandoned.guarded).then(|| kept.flow.waits.abandoned.guarded.clone())),
        }),
        (None, None) => None,
    };
    Ok(Run {
        run: run.0,
        cell: started.cell.to_string(),
        at: started.at.0,
        time: time(work, started.at)?,
        because: (started.because.iter())
            .map(|cause| Cause::of(cause, records))
            .collect::<Result<_, Broken>>()?,
        basis: (started.basis.iter())
            .map(|(block, version)| {
                Ok(Basis {
                    block: block.to_string(),
                    version: version.map(|at| numbered(records, block, at)).transpose()?,
                })
            })
            .collect::<Result<_, Broken>>()?,
        spent: (rounds.iter())
            .filter_map(|round| round.spent)
            .fold(Spent::default(), Spent::with),
        rounds,
        halts,
        end,
    })
}

/// The waits every work shares, as they stand: the agents' service's, and the host's the acts reach.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Outages {
    pub agents: Option<Outage>,
    pub host: Option<Outage>,
    /// The wait of each account an item is pinned to, by its name, where one stands: the wait of its works' rounds,
    /// which the agents' wait above is not.
    pub pinned: BTreeMap<String, Outage>,
    pub ceilings: BTreeMap<String, driver::CeilingHold>,
    pub reported_limits: BTreeMap<String, (work::Time, driver::usage::Limited)>,
    /// The windows of each account's usage that its service refuses calls in, by the account's name.
    pub refused: BTreeMap<String, Vec<String>>,
    /// The account in use, whose wait the works of the items pinned to none or to it share.
    pub in_use: Option<String>,
    /// When the engine was asked to stop, where a stop stands; none where none does.
    pub stopping: Option<u64>,
}

impl Outages {
    /// The waits as the driver works them out, each saying whether it holds its rounds now.
    pub(crate) fn of(at_once: &driver::AtOnce) -> Outages {
        let host = at_once.gate().holds_acts();
        let of = |outage: &driver::Outage, holds: bool| Outage::of(outage, holds).with_windows(&at_once.refused);
        Outages {
            agents: at_once.agents.as_ref().map(|outage| of(outage, outage.holds_now())),
            host: at_once.host.as_ref().map(|outage| Outage::of(outage, host)),
            pinned: (at_once.pinned.iter())
                .map(|(account, outage)| (account.clone(), of(outage, outage.holds_now())))
                .collect(),
            ceilings: at_once.ceilings.clone(),
            reported_limits: at_once.reported_limits.clone(),
            refused: at_once.refused.clone(),
            in_use: at_once.in_use.clone(),
            stopping: at_once.stopping.map(|stop| stop.since.0),
        }
    }

    /// The wait that holds the agents' rounds of the work of this item, if one stands: its account's, where the item
    /// is pinned to an account that is not the one in use, else the one the works of the account in use share.
    fn agents_of(&self, item: &store::Item) -> Option<&Outage> {
        match &item.account {
            Some(pin) if self.in_use.as_deref() != Some(pin.account.as_str()) => self.pinned.get(&pin.account),
            _ => self.agents.as_ref(),
        }
    }
}

/// What every work's summary reads alike, worked out once for a read of many works or of one: what holds every work
/// at once as the driver gives it ([`driver::AtOnce`]), and as the pages show it and the bar reads it.
pub(crate) struct EveryWork<'d> {
    pub(crate) at_once: &'d driver::AtOnce,
    pub(crate) outages: Outages,
    held: Holding<'d>,
    driver: &'d Driver,
    /// The items as they stand among the others, read once for every item: an item's hold may come from the items
    /// that depend on it ([`EveryWork::standings`]).
    standings: std::cell::OnceCell<store::standing::Items<'d>>,
}

impl<'d> EveryWork<'d> {
    /// What every work reads alike, given what holds every work at once as it was just worked out: what holds every work
    /// lent as the driver keeps it, built of nothing.
    pub(crate) fn with(driver: &'d Driver, at_once: &'d driver::AtOnce) -> EveryWork<'d> {
        EveryWork {
            outages: Outages::of(at_once),
            held: Holding::of(driver),
            driver,
            standings: std::cell::OnceCell::new(),
            at_once,
        }
    }

    /// The items as they stand among the others.
    fn standings(&self) -> &store::standing::Items<'d> {
        self.standings.get_or_init(|| self.driver.standings())
    }
}

impl Outage {
    pub(crate) fn of(outage: &driver::Outage, holds: bool) -> Outage {
        Outage {
            service: match outage.service {
                driver::Service::Agents => Service::Agents,
                driver::Service::Host => Service::Host,
            },
            failure: Failure::of(outage.failure),
            why: outage.why.clone(),
            work: outage.work.0,
            run: outage.run.0,
            round: outage.round,
            since: outage.since.0,
            checked: (outage.checked.as_ref()).map(|checked| Checked {
                at: checked.at.0,
                taken: checked.taken,
                account: checked.account.clone(),
                found: match &checked.found {
                    driver::Found::Well => Found::Well,
                    driver::Found::Down { failure, why, .. } => Found::Down {
                        failure: Failure::of(*failure),
                        why: why.clone(),
                    },
                },
            }),
            until: match outage.until() {
                UntilOf::Checked { at } => Until::Checked { at: at.0 },
                UntilOf::Well { at } => Until::Well { at: at.0 },
                UntilOf::Looked { at } => Until::Looked { at: at.0 },
            },
            holds,
            first: outage
                .goes_first()
                .then_some(outage.trying)
                .flatten()
                .map(|work| work.0),
            may_move: outage.may_move,
            unchecked: outage.unchecked(),
            account: outage.account.clone(),
            own: outage.own,
            resets: outage.reset().map(|at| at.0),
            windows: Vec::new(),
        }
    }

    /// What is down: as the latest check of the outside found it while the wait holds, or else as the round that met
    /// it did. The kind of the cause and why. Every place that says the cause says this one.
    pub fn down(&self) -> (Failure, &str) {
        let (failure, why, _) = self.said();
        (failure, why)
    }

    /// The account the cause [`Outage::down`] gives was found under: the check's where that cause is the check's,
    /// the round's where it is the round's. None where the wait says none.
    pub fn down_account(&self) -> Option<&str> {
        self.said().2
    }

    /// The cause and why, with the account they were found under, chosen together.
    fn said(&self) -> (Failure, &str, Option<&str>) {
        match &self.checked {
            Some(Checked {
                found: Found::Down { failure, why },
                account,
                ..
            }) if self.holds => (*failure, why, account.as_deref()),
            _ => (self.failure, &self.why, self.account.as_deref()),
        }
    }

    /// The outage with the windows of usage that the service refuses calls in, of the account its cause was found
    /// under.
    pub(crate) fn with_windows(self, refused: &BTreeMap<String, Vec<String>>) -> Outage {
        let windows = self.down_account().and_then(|account| refused.get(account)).cloned();
        // default: an account the engine has read no refused window of has none to say.
        let windows = windows.unwrap_or_default();
        Outage { windows, ..self }
    }
}

impl Failure {
    fn of(failure: FailureOf) -> Failure {
        match failure {
            FailureOf::Passing => Failure::Passing,
            FailureOf::Held => Failure::Held,
            FailureOf::Unreadable => Failure::Unreadable,
            FailureOf::Flagged => Failure::Flagged,
            FailureOf::Guarded => Failure::Guarded,
            FailureOf::UsageLimit => Failure::UsageLimit,
            FailureOf::CannotRun => Failure::CannotRun,
            FailureOf::Offline => Failure::Offline,
            FailureOf::Unavailable => Failure::Unavailable,
            FailureOf::PromptTooLong => Failure::PromptTooLong,
            FailureOf::NoModel => Failure::NoModel,
            FailureOf::Ended => Failure::Ended,
            FailureOf::Other => Failure::Other,
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    //! A work's levels, the words of a stalled work, who each version is named by, a halt recorded as a question, and
    //! what a work is read by of the version of its flow it is on.

    use std::collections::BTreeMap;
    use std::sync::Arc;

    use decide::{Outsider, Written};
    use flow::{Has, Source, compile};

    use super::*;
    use driver::FaultCause;

    // Reference: `AskedToEnd::came_back_first`: a round asked to end that failed for another cause gave nothing to take.
    #[test]
    fn a_round_that_failed_did_not_come_back_with_anything_to_take() {
        let failed = Back::Failed {
            why: "The program ended.".to_string(),
            failure: Failure::UsageLimit,
            resets: None,
        };
        assert!(!came_back(Some(&failed)));
        assert!(!came_back(None));
        assert!(came_back(Some(&Back::HandedIn { blocks: Vec::new() })));
        assert!(came_back(Some(&Back::Asked { asks: Vec::new() })));
    }

    /// What the driver keeps of a work on no version kept as its records grow, caught up with them as they stand.
    fn tally_of_work(work: &Work) -> Tally {
        let mut tally = Tally::default();
        let by = (None, work.readings.len());
        tally.catch_up(
            by,
            work,
            (&|_| None, &|_, _| driver::versions::RoundLine::BeforeVersions),
            &|cell| Some(cell.clone()),
            &|_, model| model.to_string(),
        );
        tally
    }

    /// What the driver keeps of the work's words blocks, read whole as its tally is ([`tally_of`]).
    pub(crate) fn words_whole(kept: Kept<'_>) -> driver::news::Words {
        driver::news::Words::whole(&kept, (kept.on.version(), kept.work.readings.len())).expect("held texts")
    }

    /// What the driver keeps of the work as its records grow, caught up with them as they stand, each block's source as
    /// the version the work is on puts it, and a cell's line at a place as the version the work was on there puts it.
    pub(crate) fn tally_of(kept: Kept<'_>) -> Tally {
        let mut tally = Tally::default();
        tally_up(&mut tally, kept);
        tally
    }

    /// Catches the tally of the work kept up with its records, as [`tally_of`] reads them.
    pub(crate) fn tally_up(tally: &mut Tally, kept: Kept<'_>) {
        let by = (kept.on.version(), kept.work.readings.len());
        let from = |block: &BlockId| kept.from(block).map(str::to_string);
        // A cell's line at a place, as the version the work was on there has it, as the driver reads it.
        let was_on = kept.was_on();
        let line_was = |cell: &CellId, at: Seq| was_on.cell(cell, at);
        tally.catch_up(
            by,
            kept.work,
            (&from, &line_was),
            &|cell| Some(cell.clone()),
            &|_, model| model.to_string(),
        );
    }

    /// The work's bar ([`bar`]), with what the driver keeps of it caught up with its records.
    fn bar_of(kept: Kept<'_>, all: &driver::HeldAll, now: Time) -> Bar {
        bar(kept, &Holding::copied(all), &tally_of(kept), now, kept.on.end())
    }

    /// A work of the flow that never ends ([`endless`]) whose writer ran `rounds` rounds, each failing after a minute
    /// having taken a spend with its tokens split, the work let on again a minute later each time; with a keep-warm ping
    /// and a fork beside them.
    fn grown(rounds: u64) -> (flow::Compiled, Work) {
        use engine::{Effect, Event, Gate};

        let flow = endless();
        let mut work = Work::default();
        let round = |effects: &[Effect]| {
            effects.iter().find_map(|effect| match effect {
                Effect::Round { run, .. } => Some(*run),
                _ => None,
            })
        };
        let took = |usd_micros: u64| work::Spent {
            took: work::Took {
                usd_micros,
                uncached_tokens: 100,
                cache_written_tokens: Some(40),
                cached_tokens: 300,
                output_tokens: 10,
                ..work::Took::NOTHING
            },
            ..work::Spent::NOTHING
        };
        let failed = |run, n: u64| Event::Failed {
            run,
            why: "it broke".to_string(),
            failure: decide::run::Failure::Other,
            resets: None,
            hindrance: None,
            spent: took(1_000 + n),
            stopped_after_ms: None,
        };
        let wrote = Event::Wrote {
            block: "request".into(),
            by: Outsider::Person,
            content: "Keep the items.".to_string(),
            matters: true,
            value: None,
        };
        let minute = 60_000;
        let effects = engine::handle(&flow, &mut work, Time(0).into(), wrote).expect("the request is taken");
        let mut run = round(&effects).expect("the writer's round begins");
        let free = decide::Room::FREE;
        for n in 0..rounds {
            let at = (2 * n + 1) * minute;
            engine::handle(&flow, &mut work, Time(at).into(), failed(run, n)).expect("the round fails");
            if n + 1 == rounds {
                break;
            }
            let at = at + minute;
            engine::handle_held(&flow, &mut work, Time(at).into(), Event::Resumed, free, Gate::Agents)
                .expect("it is let on");
            let effects = engine::handle_held(&flow, &mut work, Time(at).into(), Event::Look, free, Gate::Open)
                .expect("it is looked at");
            run = round(&effects).expect("the round begins again");
        }
        let at = work.tick();
        work.moments.push(work::Moment {
            from: at,
            at: Time(2 * rounds * minute),
            launch: None,
            applied: None,
        });
        work.pinged.push(work::Pinged {
            at,
            line: "main".to_string(),
            session: 0,
            spent: took(500),
            failed: None,
            on: None,
        });
        work.forked.push(work::Forked {
            payer: None,
            reading: None,
            at: Seq(at.0 + 1),
            run,
            round: 1,
            took: took(300).took,
            on: None,
        });
        (flow, work)
    }

    /// What the work's page read of its whole life before the summary read the tally: every run, and every call
    /// beside the rounds.
    fn whole_life_read(kept: Kept<'_>) -> Result<WholeLife, Broken> {
        let runs = runs(kept, &tally_of(kept))?;
        let beside = spent_beside_rounds(kept.work, &|_| true)?;
        Ok(WholeLife {
            spent: (runs.iter().fold(Spent::default(), |sum, run| sum.with(run.spent)))
                .with(beside.all().as_no_round()),
            pinged: beside.pinged,
            forked: beside.forked,
            from: (runs.iter().flat_map(|run| &run.rounds)).map(|round| round.began).min(),
            sent_back: (runs.iter().flat_map(|run| &run.rounds))
                .filter(|round| matches!(round.given, Given::SentBack { .. }))
                .count(),
        })
    }

    // What a work's summary gives of its whole life, read from the tally, is what the page read from every run and every
    // call beside the rounds, with its tokens split between those sent fresh and those written to the cache, and the
    // tally's reading passes over no run and no call, which a count holds, whatever the work's length. Fails where a
    // total, the first round or the rounds sent back differ from the page's reading, or the summary reads the work whole
    // again.
    #[test]
    fn a_summarys_whole_life_from_the_tally_is_what_every_run_gives() {
        let (flow, work) = grown(4);
        let stored = Stored::new(&flow.name);
        let on = driver::On::installed_flow(&flow);
        let kept = stored.kept(&flow, &on, &work);
        let tally = tally_of(kept);
        let before = WHOLE_READS.with(std::cell::Cell::get);
        let whole = WholeLife::of(&tally, &work).expect("the work's whole life is read");
        assert_eq!(WHOLE_READS.with(std::cell::Cell::get), before);
        assert_eq!(Ok(&whole), whole_life_read(kept).as_ref());
        assert_eq!(whole.spent.rounds, 4);
        assert!(whole.spent.cache_written_tokens > 0 && whole.forked.rounds == 1);
    }

    // What a try was sent is measured by what the records keep: a part by the characters kept as it was filled, a
    // version of a block by its content, a result by its halt's, and the whole message by the try's measures.
    #[test]
    fn what_a_try_was_sent_is_measured_by_the_records() {
        let mut work = Work::default();
        work.records.push_written(Written {
            block: "test_runs".into(),
            by: Outsider::Person,
            matters: true,
            value: None,
            empty: false,
            said_to: None,
            exchange: None,
            at: Seq(1),
        });
        work.contents.insert(("test_runs".into(), Seq(1)), "0123456789".into());
        work.measured.push(work::Measured {
            at: Seq(3),
            run: RunId(1),
            round: 1,
            attempt: 1,
            measures: work::Measures {
                given: 900,
                ..work::Measures::default()
            },
        });
        work.filled.push(work::Filled {
            at: Seq(2),
            run: RunId(1),
            round: 1,
            attempt: 1,
            fills: vec![
                FillOf::part("task", "Write."),
                FillOf::Whole {
                    block: "test_runs".into(),
                    version: Seq(1),
                },
                FillOf::Results(vec![HaltId(7)]),
            ],
        });
        let results = BTreeMap::from([(7, 25)]);
        let sent = sent_of(&work, (RunId(1), 1), 1, &[0], &results).expect("the records are read");
        let part = |what: &str, chars| SentPart {
            what: what.to_string(),
            chars: Some(chars),
        };
        assert_eq!(
            sent,
            Sent {
                message: Some(900),
                parts: vec![
                    part("the task part of the message", 6),
                    part("test_runs version 1", 10),
                    part("the result of halt 7", 25),
                ],
            }
        );
    }

    // A run abandoned for the run guard, as records from before its removal hold, says why on its page, in the words of
    // the flow. A discarded act result shows its saved explanation. Other abandoned runs say nothing more.
    #[test]
    fn an_abandoned_run_says_why_where_the_records_do() {
        let (flow, grown) = grown(2);
        let abandoned = |guarded: bool, why: Option<&str>| {
            let mut work = grown.clone();
            let run = work.records.started.last().expect("a run").run;
            let at = work.tick();
            work.records.push_abandoned(decide::Abandoned {
                run,
                at,
                guarded,
                why: why.map(str::to_string),
            });
            (run, work)
        };
        let why = flow.waits.abandoned.guarded.clone();
        assert!(!why.is_empty(), "the flow's words say why");
        let saved = "An earlier flow recorded that main changed.";
        for (guarded, recorded) in [(true, None), (false, None), (false, Some(saved))] {
            let (run, work) = abandoned(guarded, recorded);
            let stored = Stored::new(&flow.name);
            let on = driver::On::installed_flow(&flow);
            let kept = stored.kept(&flow, &on, &work);
            let tally = tally_of(kept);
            let runs = runs(kept, &tally).expect("the runs are read");
            let shown = runs.iter().find(|shown| shown.run == run.0).expect("the run abandoned");
            let Some(RunEnd::Abandoned { why: said, .. }) = &shown.end else {
                panic!("the run is abandoned: {:?}", shown.end);
            };
            assert_eq!(said.as_deref(), recorded.or(guarded.then_some(why.as_str())));
        }
    }

    // A work whose records the page cannot read its runs by is refused its summary in the page's words: a round given
    // nothing, a round that came back and took nothing, a call not held, a run that finished writing a version with no
    // content, and a run that began from a version never written; and a work some of whose entries have no time is
    // refused by both, naming the same entry, the first the page reads. Fails where the summary of such a work is given
    // while its page says it cannot be read, or the two name different faults.
    #[test]
    fn a_work_whose_runs_the_page_cannot_read_is_refused_its_summary_in_the_pages_words() {
        // The work is grown once, and each case changes a copy of it.
        let (flow, base) = grown(3);
        let refused = |change: &dyn Fn(&mut Work)| {
            let mut work = base.clone();
            change(&mut work);
            let stored = Stored::new(&flow.name);
            let on = driver::On::installed_flow(&flow);
            let kept = stored.kept(&flow, &on, &work);
            let whole = WholeLife::of(&tally_of(kept), &work)
                .map(|_| ())
                .map_err(|broken| broken.0);
            let page = whole_life_read(kept).map(|_| ()).map_err(|broken| broken.0);
            (whole, page)
        };
        let given_nothing = refused(&|work| work.given.clear());
        assert_eq!(given_nothing.0, given_nothing.1);
        assert!(given_nothing.0.is_err());
        let took_nothing = refused(&|work| work.spent.clear());
        assert_eq!(took_nothing.0, took_nothing.1);
        assert!(took_nothing.0.is_err());
        let not_held = refused(&|work| {
            let at = work.tick();
            work.moments.push(work::Moment {
                from: at,
                at: Time(100 * 60_000),
                launch: None,
                applied: None,
            });
            work.records.push_halted(decide::Halted {
                halt: decide::HaltId(99),
                run: RunId(1),
                on: None,
                at,
            });
        });
        assert_eq!(
            not_held,
            (
                Err("halt 99 is not held".to_string()),
                Err("halt 99 is not held".to_string())
            )
        );
        let no_content = refused(&|work| {
            let at = work.tick();
            work.moments.push(work::Moment {
                from: at,
                at: Time(100 * 60_000),
                launch: None,
                applied: None,
            });
            work.records.push_finished(decide::Finished {
                run: RunId(1),
                at,
                writes: vec![decide::Write {
                    block: "text".into(),
                    meaning_unchanged: false,
                    value: None,
                    empty: false,
                }],
                dealt_with: None,
                waits_for: None,
                waits_for_questions: None,
            });
        });
        assert_eq!(no_content.0, no_content.1);
        assert!(no_content.0.is_err());
        let never_written = refused(&|work| {
            work.records
                .change_in_place(|r| r.started[0].basis.insert("request".into(), Some(Seq(999))));
        });
        let words = Err("the work has no version of request at 999".to_string());
        assert_eq!(never_written, (words.clone(), words));
        // Without its first moment the work's first start and first round have no time: the page reads the round first.
        let untimed = refused(&|work| {
            work.moments.remove(0);
        });
        let first = Err(format!("the entry at {} has no time", base.records.rounds[0].at.0));
        assert_eq!(untimed, (first.clone(), first));
    }

    /// A cell of a work that stands as `state`, for the tests of the work's state.
    fn cell_in(cell: &str, state: CellState) -> CellNow {
        CellNow {
            cell: cell.to_string(),
            state,
            finished: 0,
            record: None,
            open: Some(1),
        }
    }

    // Microseconds, nothing run: the page's wait says `unchecked` as the driver's wait does, which the driver tests hold
    // for the waits worked out from real records: where the limit is another account's than the one in use and no check
    // has spoken of the one in use, and not once a check has, nor where the limit is the account in use's own. Fails
    // where the page's wait never says it, or always does.
    #[test]
    fn a_wait_says_that_the_account_in_use_is_unchecked_as_long_as_the_driver_says_it() {
        let moved = driver::Outage {
            service: driver::Service::Agents,
            failure: decide::run::Failure::UsageLimit,
            why: "You've hit your limit".to_string(),
            work: store::WorkNumber(1),
            run: decide::RunId(1),
            round: 1,
            since: work::Time(1_000),
            began: work::Time(1_000),
            met: work::Time(2_000),
            resets: None,
            checked: None,
            reached: None,
            switched: Some(work::Time(3_000)),
            first: store::WorkNumber(1),
            trying: None,
            may_move: false,
            moved: true,
            account: Some("away".to_string()),
            own: false,
        };
        assert!(Outage::of(&moved, true).unchecked);
        let checked = driver::Outage {
            checked: Some(driver::Checked {
                taken: 1,
                account: None,
                at: work::Time(3_500),
                found: driver::Found::Well,
            }),
            ..moved.clone()
        };
        assert!(
            !Outage::of(&checked, false).unchecked,
            "a check has spoken of the account in use"
        );
        let own = driver::Outage { moved: false, ..moved };
        assert!(
            !Outage::of(&own, true).unchecked,
            "the limit is the account in use's own"
        );
    }

    /// A wait on the owner, whatever it is for.
    fn owner_wait() -> Wait {
        Wait {
            key: "pause".to_string(),
            why: "The engine paused the work.".to_string(),
            architect: None,
            ends: Ends::Resume { can_deliver: false },
        }
    }

    /// A call of a tool the engine carries out, which a work waits at its cell for.
    fn tool_call() -> Waited {
        Waited::Halt {
            halt: 2,
            who: None,
            what: Halt::Tool {
                name: "run_tests".to_string(),
                input: "{}".to_string(),
            },
            made: 0,
            at: None,
            queued_for: None,
            waiting_for_resume: false,
            machine: None,
            held: None,
        }
    }

    // Reference: the page's own cases of its state, which the engine now works out once (`words.test.ts`: an owner wait
    // beats everything, a round whose cell carries out a call waits for it, a pause that has begun no round is not
    // started, a fault and a stall are stuck, and what waits for items alone, or for something new at the last cell
    // alone, is told from what waits for another). Fails where a state is another, or the order of the cases is.
    #[test]
    fn a_works_state_is_worked_out_once_in_the_order_the_page_held() {
        let round = |cell: &str| Now::Round {
            cell: cell.to_string(),
            run: 3,
            round: 1,
            since: 5,
            at: None,
            queued_for: None,
        };
        let waits = |on: Vec<Waited>| Now::Waits {
            at: "merge".to_string(),
            on,
        };
        let paused = |ran: bool| Now::Paused {
            at: "plan".to_string(),
            by: Pauser::Owner,
            ran,
            why: None,
            actor: None,
            hold: None,
            goes_despite_hold: false,
        };
        let nothing: Vec<Wait> = Vec::new();
        let at = |now: &Now, cells: &[CellNow]| State::of(now, &nothing, cells);
        // What waits on the owner is that, whatever the work does besides.
        let asked = [owner_wait()];
        for now in [
            round("plan"),
            waits(vec![tool_call()]),
            paused(true),
            Now::Merged { time: None },
        ] {
            assert_eq!(State::of(&now, &asked, &[]), State::Owner, "{now:?}");
        }
        // A round under way runs; where its cell carries out a call, the work waits for the call.
        assert_eq!(
            at(&round("plan"), &[cell_in("plan", CellState::Running)]),
            State::Running
        );
        assert_eq!(
            at(&round("plan"), &[cell_in("merge", CellState::Calling)]),
            State::Running
        );
        assert_eq!(
            at(&round("merge"), &[cell_in("merge", CellState::Calling)]),
            State::Calling
        );
        assert_eq!(
            at(
                &Now::Next {
                    cell: "plan".to_string()
                },
                &[]
            ),
            State::Running
        );
        // A call of a tool the engine runs is waited for; one for a person, the items alone, and the rest are told apart.
        assert_eq!(at(&waits(vec![tool_call()]), &[]), State::Calling);
        let items = Waited::Items { items: vec![3] };
        assert_eq!(at(&waits(vec![items.clone()]), &[]), State::Items);
        assert_eq!(at(&waits(vec![items.clone(), Waited::Slot {}]), &[]), State::Waiting);
        assert_eq!(at(&waits(vec![Waited::Slot {}]), &[]), State::Waiting);
        assert_eq!(at(&waits(Vec::new()), &[]), State::Waiting);
        let person = Waited::Halt {
            halt: 2,
            who: Some(Person::Owner),
            what: Halt::Question {
                who: Person::Owner,
                question: "Which?".to_string(),
            },
            made: 0,
            at: None,
            queued_for: None,
            waiting_for_resume: false,
            machine: None,
            held: None,
        };
        assert_eq!(at(&waits(vec![person]), &[]), State::Waiting);
        // A work at its last cell that nothing new runs is idle: a new version of a block that runs the cell, which
        // the owner, a source outside the work or another cell may write, is all it waits for.
        let new = |block: &str, by: Maker| Waited::New {
            block: block.to_string(),
            by: vec![by],
        };
        let idle = vec![
            new(
                "talks",
                Maker::Outside {
                    source: "talks".to_string(),
                },
            ),
            new("policy", Maker::Cell { cell: "P2".to_string() }),
            new("words", Maker::Owner),
        ];
        assert_eq!(at(&waits(idle), &[]), State::Idle);
        // A work that has not begun waits for the first version of what runs its first cell: it waits, and is not idle.
        let first = Waited::First {
            block: "background".to_string(),
            by: vec![Maker::Owner],
        };
        assert_eq!(at(&waits(vec![first]), &[]), State::Waiting);
        // A pause that has begun no round is not started, whoever paused it; one that has begun a round is paused.
        assert_eq!(at(&paused(false), &[]), State::NotStarted);
        assert_eq!(at(&paused(true), &[]), State::Paused);
        // A fault and a stall are stuck; a state that cannot be worked out is broken; and the rest by name.
        assert_eq!(at(&Now::Fault { words: "x".to_string() }, &[]), State::Stuck);
        let stalled = Now::Stalled {
            at: "merge".to_string(),
            on: Vec::new(),
            by: Vec::new(),
            why: String::new(),
        };
        assert_eq!(at(&stalled, &[]), State::Stuck);
        assert_eq!(at(&Now::Broken { words: "x".to_string() }, &[]), State::Broken);
        assert_eq!(at(&Now::Merged { time: None }, &[]), State::Merged);
        assert_eq!(at(&Now::Cancelled { time: None }, &[]), State::Cancelled);
    }

    // The state is given with the summary under the names the page and the command line read.
    #[test]
    fn a_state_is_given_by_the_name_the_page_reads() {
        let said = |state: State| serde_json::to_value(state).expect("the state is given as JSON");
        // Each of the fourteen, as the page's `StateOf` names it.
        for (state, name) in [
            (State::Owner, "owner"),
            (State::Running, "running"),
            (State::Calling, "calling"),
            (State::Items, "items"),
            (State::Waiting, "waiting"),
            (State::Idle, "idle"),
            (State::Paused, "paused"),
            (State::NotStarted, "notStarted"),
            (State::OnHold, "onHold"),
            (State::OutOfScope, "outOfScope"),
            (State::Stuck, "stuck"),
            (State::Broken, "broken"),
            (State::Merged, "merged"),
            (State::Cancelled, "cancelled"),
        ] {
            assert_eq!(said(state), serde_json::json!(name));
        }
    }

    // A reply is given with its version's number among its block's versions beside the place of the entry that wrote
    // it, and where the records hold no such version the area is refused. Fails where the number is the place.
    #[test]
    fn a_reply_is_given_with_its_version_number_and_refused_where_the_records_hold_none() {
        let mut records = Records::default();
        for at in [3, 9] {
            records.push_written(Written {
                block: "r1_words".into(),
                by: Outsider::Person,
                matters: true,
                value: None,
                empty: false,
                said_to: None,
                exchange: None,
                at: Seq(at),
            });
        }
        let reply = |at| decide::Heard::Reply {
            block: BlockId::from("r1_words"),
            at: Seq(at),
        };
        assert_eq!(
            Region::message(&reply(9), &records),
            Ok(Region::Reply {
                block: "r1_words".to_string(),
                at: 9,
                version: 2
            })
        );
        assert!(Region::message(&reply(5), &records).is_err());
    }

    /// A section with a version read is given with the place of that version as `read`, and one with none with `read`
    /// null, so that the page knows what to compare it with.
    #[test]
    fn a_new_section_is_given_the_place_of_the_version_read() {
        let given = |read: Option<u64>| {
            let section = driver::news::Section {
                block: BlockId::from("plan"),
                read: read.map(Seq),
            };
            serde_json::to_value(Region::section(&section)).expect("the region is given as JSON")
        };
        assert_eq!(
            given(Some(5)),
            serde_json::json!({ "kind": "section", "block": "plan", "read": 5 })
        );
        assert_eq!(
            given(None),
            serde_json::json!({ "kind": "section", "block": "plan", "read": null })
        );
    }

    /// A remark is on the question's latest version where the two have one number: not one on an earlier version, not
    /// one on a version that has no number among the questions of the question's cell, and none of a question of no
    /// number.
    #[test]
    fn a_question_is_remarked_on_while_its_remark_is_on_its_latest_version() {
        let remarked = |latest: Option<u64>, on: Option<Option<u64>>| {
            QuestionPage {
                name: "scope".to_string(),
                cell: "plan".to_string(),
                version: latest,
                engine: false,
                waits: false,
                withdrawn: None,
                ask: Some("Which scope?".to_string()),
                options: Vec::new(),
                recommends: None,
                answer: None,
                reservation: None,
                awaits: None,
                remark: on.map(|version| RemarkPage {
                    version,
                    at: 1,
                    text: "Take 1.".to_string(),
                    actor: None,
                }),
                skipped: None,
            }
            .remarked()
        };
        assert!(remarked(Some(2), Some(Some(2))));
        assert!(!remarked(Some(2), None), "no remark at all");
        assert!(!remarked(Some(2), Some(Some(1))), "on the version before");
        assert!(
            !remarked(Some(2), Some(None)),
            "on a version of another cell's questions"
        );
        assert!(!remarked(None, Some(None)), "of no number to be on");
    }

    /// A question is one to answer ahead while it stands unanswered and no wait of the work names it: not once it is
    /// answered or withdrawn, and not while the work waits for it, where the waits alone count it.
    #[test]
    fn a_question_is_answered_ahead_while_it_stands_and_holds_nothing() {
        let question = |name: &str| QuestionPage {
            name: name.to_string(),
            cell: "merge".to_string(),
            version: Some(1),
            engine: false,
            waits: false,
            withdrawn: None,
            ask: Some("Let it merge?".to_string()),
            options: Vec::new(),
            recommends: None,
            answer: None,
            remark: None,
            reservation: None,
            awaits: None,
            skipped: None,
        };
        let answered = QuestionPage {
            answer: Some(AnswerPage {
                option: 1,
                at: 0,
                time: None,
                why: None,
                actor: None,
                wrote: None,
            }),
            ..question("answered")
        };
        let withdrawn = QuestionPage {
            withdrawn: Some("Not needed.".to_string()),
            ask: None,
            ..question("withdrawn")
        };
        let questions = [question("ahead"), question("held"), answered, withdrawn];
        let held = Wait {
            key: "answer-held".to_string(),
            why: "Let it merge?".to_string(),
            architect: None,
            ends: Ends::Answer {
                question: "held".to_string(),
                version: Some(1),
            },
        };
        assert_eq!(QuestionPage::ahead(&questions, &[held]), 1);
        assert_eq!(QuestionPage::ahead(&questions, &[]), 2);
    }

    /// A call the host could not carry out for now is said with the wait it is held until, how many times in a row it
    /// was held and why, until the wait has its result; a call never held is said with none.
    #[test]
    fn a_call_held_is_said_with_its_wait_until_the_wait_has_its_result() {
        use decide::{Done, Halted, Held, Obstacle as Why, Seq};
        let mut work = Work::default();
        let called = |call, at| Halted {
            halt: HaltId(call),
            run: decide::RunId(1),
            on: None,
            at: Seq(at),
        };
        work.records.extend_halted([called(2, 1), called(3, 3)]);
        work.halts.insert(
            HaltId(3),
            HaltOf::Wait {
                until: Time(9_000),
                failed: 1,
            },
        );
        assert_eq!(held_call(&work, HaltId(2)), Ok(None), "never held");
        work.records.extend_held([Held {
            halt: HaltId(2),
            wait: HaltId(3),
            at: Seq(4),
            obstacle: Why::Fault,
        }]);
        assert_eq!(
            held_call(&work, HaltId(2)),
            Ok(Some(HeldCall {
                until: 9_000,
                failed: 1,
                obstacle: Obstacle::Fault,
            }))
        );
        work.records.push_done(Done {
            halt: HaltId(3),
            at: Seq(5),
        });
        assert_eq!(held_call(&work, HaltId(2)), Ok(None), "its wait has its result");
        // A hold whose wait the work does not keep is a record that cannot be read, which is not a call that is not held.
        work.records.change_in_place(|r| r.done.pop());
        work.halts.remove(&HaltId(3));
        let broken = held_call(&work, HaltId(2)).expect_err("the wait of the hold is not kept");
        assert!(
            broken.0.contains("which the work does not keep as a wait"),
            "{}",
            broken.0
        );
    }

    /// A call recorded as a question for a person, which the engine no longer makes, is read as it was recorded.
    #[test]
    fn a_call_recorded_as_a_question_for_a_person_is_read_as_one() {
        let mut work = Work::default();
        work.halts.insert(
            HaltId(47),
            HaltOf::Asked(AskOf::Person {
                who: Who::Owner,
                question: "Which name?".to_string(),
            }),
        );
        let Ok(Halt::Question { who, question }) = halt_of(&work, HaltId(47), || None) else {
            panic!("the call is read as a question");
        };
        assert!(matches!(who, Person::Owner));
        assert_eq!(question, "Which name?");
        assert!(halt_of(&work, HaltId(48), || None).is_err());
    }

    /// A writer the owner's request runs, and the merge, with the repository's words beside it.
    pub(crate) fn flow() -> flow::Compiled {
        flow_with("")
    }

    /// The same, the writer's file holding these lines besides.
    pub(crate) fn flow_with(own: &str) -> flow::Compiled {
        flow_of(own, false)
    }

    /// The same, with the block of whether the item runs that every flow of the repository has, which holds back the
    /// work's rounds while the item does not run.
    pub(crate) fn scoped_flow() -> flow::Compiled {
        flow_of("", true)
    }

    /// The writer and the merge, the writer's file holding these lines besides, and with the block of whether the
    /// item runs where `scoped`.
    fn flow_of(own: &str, scoped: bool) -> flow::Compiled {
        flow_with_waits(own, scoped, include_str!("../../../flow/agents/waits.toml"))
    }

    fn flow_with_waits(own: &str, scoped: bool, waits: &str) -> flow::Compiled {
        let text = r#"
            name = "small"
            order = ["write", "merge"]
            [limits]
            runs = 3
            returns = 2
            calls = 3
            leaves = 3
        "#;
        let write = format!(
            "title = \"Write\"\nkind = \"agent\"\nline = \"main\"\ntask = \"Write.\"\n{own}\
             watches = [\"request\"]\noutputs = [\"text\"]\n[kinds]\nrequest = \"last_and_latest\"\n"
        );
        let merge =
            "title = \"Merge\"\nkind = \"engine\"\nact = \"merge\"\nwatches = [\"text\"]\noutputs = [\"merged\"]\n";
        let (waits_file, merge_act) = (flow::waits_file(), flow::act_file("merge"));
        let mut files = vec![
            (waits_file.as_str(), waits),
            (merge_act.as_str(), include_str!("../../../flow/agents/acts/merge.toml")),
            ("lines/main.toml", ""),
            ("blocks/request.toml", "from = \"owner\"\n"),
            ("blocks/text.toml", ""),
            ("blocks/merged.toml", "shown = true\n"),
        ];
        if scoped {
            files.push(("blocks/running.toml", RUNNING_BLOCK));
        }
        let source = Source {
            flow: text.to_string(),
            cells: [("write", write.as_str()), ("merge", merge)]
                .iter()
                .map(|(id, text)| (id.to_string(), text.to_string()))
                .collect(),
            files: test_support::texts(&files),
        };
        let has = Has {
            acts: ["merge".to_string()].into(),
            sources: scoped.then(|| driver::RUNNING.to_string()).into_iter().collect(),
            ..Has::default()
        };
        compile(&source, &has).expect("the definition compiles")
    }

    /// The block of whether the item runs, as the repository's file beside the flows declares it: its values, the one
    /// that lets the work run its default, written by the engine's source of it, and what the engine writes with each.
    const RUNNING_BLOCK: &str = "values = [\"running\", \"on_hold\", \"out\"]\ndefault = \"running\"\n\
        from = \"running\"\nholds_rounds = true\nwrites = { running = \"The item runs.\", \
        on_hold = \"On hold by {item}: {reason}\", out = \"The item is outside the running scope.\" }\n";

    /// The engine's write of the block of whether the item runs, with this value and its words.
    pub(crate) fn running_written(value: &str) -> engine::Event {
        let content = match value {
            driver::OUT => "The item is outside the running scope.",
            _ => "The item runs.",
        };
        engine::Event::Wrote {
            block: driver::RUNNING.into(),
            by: Outsider::Outside,
            content: content.to_string(),
            matters: true,
            value: Some(value.to_string()),
        }
    }

    /// The item of one work and the work's head, on the flow of this name, as the store keeps them, for a [`Kept`] to
    /// borrow.
    pub(crate) struct Stored {
        head: store::WorkHead,
        item: store::Item,
    }

    impl Stored {
        pub(crate) fn new(flow: &str) -> Stored {
            let first = store::First {
                title: "A work".to_string(),
                level: None,
                project: None,
                depends_on: Vec::new(),
                tags: Vec::new(),
                continues: None,
            };
            Stored {
                head: store::WorkHead {
                    number: WorkNumber(1),
                    item: ItemNumber(1),
                    flow: flow.to_string(),
                    added: Time(0),
                },
                item: store::Item::new(ItemNumber(1), Time(0), first, Vec::new()),
            }
        }

        /// The work with these records, on this version, the flow installed being this one.
        pub(crate) fn kept<'a>(&'a self, flow: &'a flow::Compiled, on: &'a driver::On, work: &'a Work) -> Kept<'a> {
            Kept {
                head: &self.head,
                item: &self.item,
                flow,
                on,
                accounts: None,
                passed: &[],
                work,
            }
        }
    }

    /// The outline of an earlier version of the flow, on which the work ended cancelled.
    pub(crate) fn earlier(outline: flow::Outline) -> driver::On {
        driver::On::Earlier {
            version: "earlier".to_string(),
            outline: Arc::new(outline),
            end: End::Cancelled,
            reading: Default::default(),
        }
    }

    // A work's level and its cell's are what the rule that gives a round its level says (the route's test shows a line
    // that raises it): where the rule refuses the item's level, neither is said, and only an agent's cell has a level,
    // a raise and nothing holding it.
    #[test]
    fn a_works_level_and_its_cells_are_the_rules_and_none_where_it_refuses_or_no_agent_runs() {
        let flow = flow();
        let level = |name: &str| service::Level {
            name: name.to_string(),
            desc: format!("Work of level {name}"),
        };
        let levels = Levels::new(["1", "2", "3"].map(level), "2", Some("2"), Some("3")).expect("the levels are made");
        let of = |item: Option<&str>, now: &Now| levels_of(&levels, item, &flow, now);
        let at = |cell: &str| Now::Next { cell: cell.to_string() };
        let given = |level: &str| Some(level.to_string());
        assert_eq!(of(Some("1"), &at("write")), (given("1"), given("1"), Some(0), None));
        assert_eq!(
            of(None, &at("write")),
            (given("2"), given("2"), Some(0), None),
            "an item of no level is at the default"
        );
        assert_eq!(
            of(Some("1"), &at("merge")),
            (given("1"), None, None, None),
            "an engine cell's act runs on no level"
        );
        assert_eq!(
            of(Some("1"), &Now::Merged { time: Some(9) }),
            (given("1"), None, None, None),
            "a work that ended stands at no cell"
        );
        assert_eq!(of(Some("9"), &at("write")), (None, None, None, None), "no level");
        assert_eq!(
            of(Some("3"), &at("write")),
            (None, None, None, None),
            "above the highest an item may be at"
        );
    }

    // A question of a cell that does not run says why in the words a stalled work says a cell does not run in, so that
    // the same thing reads the same wherever it is said.
    #[test]
    fn a_question_of_a_skipped_cell_says_why_in_the_words_of_a_stalled_work() {
        let flow = flow();
        let words = &flow.waits.stalled;
        let key = |words: &str| CellKey {
            test: words.to_string(),
            words: words.to_string(),
        };
        assert_eq!(
            skipped_words(words, "review", &[key("big = yes"), key("ready")]),
            "`review` does not run, because it is skipped, `big = yes` and `ready` not holding."
        );
    }

    #[test]
    fn a_stalled_work_is_said_in_one_sentence_in_the_words_beside_the_flows_its_names_marked() {
        let flow = flow();
        let words = &flow.waits.stalled;
        let key = |words: &str| CellKey {
            test: words.to_string(),
            words: words.to_string(),
        };
        let stalling = |cell: &str, why: Unrun| Stalling {
            cell: cell.to_string(),
            why,
        };
        assert_eq!(
            stalled_words(words, &[key("checked = yes")], &[stalling("M1", Unrun::NothingNew {})]),
            "It waits for `checked = yes`, which only `M1` can make hold, and `M1` does not run, because nothing new \
             runs it."
        );
        // The cell it stands at, which every reader says beside it, it does not name.
        assert_eq!(
            stalled_words(words, &[], &[]),
            "Nothing new runs this last cell, and no cell can write what runs it."
        );
        let by = [
            stalling(
                "review",
                Unrun::Skipped {
                    on: vec![key("big = yes")],
                },
            ),
            stalling("check", Unrun::Held {}),
        ];
        assert_eq!(
            stalled_words(words, &[key("ready"), key("done")], &by),
            "It waits for `ready` and `done`, which only `review` or `check` can make hold, and `review` does not run, \
             because it is skipped, `big = yes` not holding, and `check` does not run, because the cell where the work \
             stands holds it back."
        );
    }

    /// A writer who may ask the owner and be spoken to, and the merge, which waits for main from outside.
    fn asking() -> flow::Compiled {
        let text = r#"
            name = "asking"
            order = ["write", "merge"]
            [limits]
            runs = 3
            returns = 2
            calls = 3
            leaves = 3
        "#;
        let parts = [
            ("lines/main.toml", ""),
            ("blocks/request.toml", "from = \"owner\"\n"),
            ("blocks/main.toml", "from = \"main\"\n"),
            ("blocks/text.toml", ""),
            (
                "blocks/write_questions.toml",
                "from = \"answer\"\nrecords_entries = true\ninterrupts = true\n",
            ),
            (
                "blocks/write_words.toml",
                "from = \"words\"\nrecords_entries = true\ninterrupts = true\n",
            ),
            ("blocks/merged.toml", "shown = true\n"),
        ];
        let write = "title = \"Write\"\nkind = \"agent\"\nline = \"main\"\ntask = \"Write.\"\n\
                     watches = [\"request\", \"write_questions\", \"write_words\", \"main_owner_messages\"]\n\
                     outputs = [\"text\", \"write_questions\", \"write_words\"]\n[kinds]\n\
                     request = \"last_and_latest\"\nwrite_questions = \"all\"\nwrite_words = \"all\"\n\
                     main_owner_messages = { new_entries = 3 }\n";
        let merge = "title = \"Merge\"\nkind = \"engine\"\nact = \"merge\"\nwatches = [\"text\", \"main\"]\n\
                     outputs = [\"merged\"]\n";
        compiled(text, &parts, &[("write", write), ("merge", merge)])
    }

    /// The flow of this definition, its lines and blocks in these files and its cells in these, with the repository's
    /// words beside it and its owner's messages to a line, which a cell that may ask watches so that it can be spoken to.
    fn compiled(text: &str, parts: &[(&str, &str)], cells: &[(&str, &str)]) -> flow::Compiled {
        let mut files = test_support::texts(parts);
        files.insert(
            flow::waits_file(),
            include_str!("../../../flow/agents/waits.toml").to_string(),
        );
        files.insert(
            "../data/of_a_line/owner_messages.toml".to_string(),
            include_str!("../../../flow/data/of_a_line/owner_messages.toml").to_string(),
        );
        files.insert(
            flow::act_file("merge"),
            include_str!("../../../flow/agents/acts/merge.toml").to_string(),
        );
        let source = Source {
            flow: text.to_string(),
            cells: test_support::texts(cells),
            files,
        };
        let has = Has {
            sources: ["answer", "words", "main", "conversation"]
                .iter()
                .map(|s| s.to_string())
                .collect(),
            acts: ["merge".to_string()].into(),
            ..Has::default()
        };
        compile(&source, &has).expect("the definition compiles")
    }

    /// A design the owner's `deep` turns on, a writer, and the merge: each of the first two may ask the owner and be
    /// spoken to.
    fn skipping() -> flow::Compiled {
        let text = r#"
            name = "skipping"
            order = ["design", "write", "merge"]
            [limits]
            runs = 3
            returns = 2
            calls = 3
            leaves = 3
        "#;
        let parts = [
            ("lines/main.toml", ""),
            ("blocks/request.toml", "from = \"owner\"\n"),
            ("blocks/deep.toml", "values = [\"yes\", \"no\"]\nfrom = \"owner\"\n"),
            ("blocks/main.toml", "from = \"main\"\n"),
            ("blocks/design.toml", ""),
            ("blocks/text.toml", ""),
            (
                "blocks/design_questions.toml",
                "from = \"answer\"\nrecords_entries = true\ninterrupts = true\n",
            ),
            (
                "blocks/design_words.toml",
                "from = \"words\"\nrecords_entries = true\ninterrupts = true\n",
            ),
            (
                "blocks/write_questions.toml",
                "from = \"answer\"\nrecords_entries = true\ninterrupts = true\n",
            ),
            (
                "blocks/write_words.toml",
                "from = \"words\"\nrecords_entries = true\ninterrupts = true\n",
            ),
            ("blocks/merged.toml", "shown = true\n"),
        ];
        let asks = |title: &str, block: &str, own: &str| {
            format!(
                "title = \"{title}\"\nkind = \"agent\"\nline = \"main\"\ntask = \"Do it.\"\n\
                 watches = [\"request\", \"{own}_questions\", \"{own}_words\", \"main_owner_messages\"]\n\
                 outputs = [\"{block}\", \"{own}_questions\", \"{own}_words\"]\n{when}{reads}[kinds]\n\
                 request = \"last_and_latest\"\n{own}_questions = \"all\"\n{own}_words = \"all\"\n\
                 main_owner_messages = {{ new_entries = 3 }}\n{kind}",
                when = if own == "design" {
                    "when = { deep = \"yes\" }\n"
                } else {
                    ""
                },
                reads = if own == "write" { "reads = [\"design\"]\n" } else { "" },
                kind = if own == "write" { "design = \"latest\"\n" } else { "" }
            )
        };
        let (design, write) = (asks("Design", "design", "design"), asks("Write", "text", "write"));
        let merge = "title = \"Merge\"\nkind = \"engine\"\nact = \"merge\"\nwatches = [\"text\", \"main\"]\n\
                     outputs = [\"merged\"]\n";
        compiled(
            text,
            &parts,
            &[("design", &design), ("write", &write), ("merge", merge)],
        )
    }

    // A question of a cell whose condition does not hold says why its cell does not run, in the words a stalled work
    // says it in; one of a cell that runs says nothing, and the cell applying again takes what was said away.
    /// The work keeps the question this name, as the return of the first round of the run asked it.
    fn keeps_question(work: &mut Work, run: u64, name: &str) {
        work.back.insert(
            (RunId(run), 1),
            work::Back::Returned {
                dealt_with: Vec::new(),
                handed: Vec::new(),
                asks: Vec::new(),
                found: Vec::new(),
                said: Box::new(work::Said {
                    questions: vec![work::Question::Asked {
                        name: name.to_string(),
                        waits: true,
                        recommends: None,
                        ask: format!("Which of {name}?"),
                        options: Vec::new(),
                        about: None,
                        reasons: BTreeMap::new(),
                    }],
                    observations: Vec::new(),
                    waits_for_questions: None,
                }),
                engine: Vec::new(),
                waits_for: None,
                read: Vec::new(),
                seen: Vec::new(),
                expected: BTreeMap::new(),
                protected_reasons: Default::default(),
                branch_tree: None,
            }
            .into(),
        );
    }

    #[test]
    fn a_question_of_a_skipped_cell_is_drawn_with_why_and_one_of_a_cell_that_runs_with_none() {
        use decide::{Questioned, Started};

        let flow = skipping();
        let mut work = Work::default();
        let r = &mut work.records;
        let wrote = |block: &str, value: Option<&str>, at: u64| Written {
            block: block.into(),
            by: Outsider::Person,
            matters: true,
            value: value.map(str::to_string),
            empty: false,
            said_to: None,
            exchange: None,
            at: Seq(at),
        };
        r.push_written(wrote("request", None, 1));
        r.push_written(wrote("deep", Some("no"), 2));
        for (run, cell, at) in [(1, "design", 3), (2, "write", 4)] {
            r.push_started(Started {
                run: RunId(run),
                cell: cell.into(),
                at: Seq(at),
                because: Vec::new(),
                basis: BTreeMap::new(),
            });
        }
        let asked = |name: &str, cell: &str, run: u64, at: u64| Questioned {
            name: name.to_string(),
            cell: cell.into(),
            run: RunId(run),
            engine: false,
            waits: true,
            withdrawn: false,
            at: Seq(at),
        };
        // Each run's first round returned, asking its question, before the question is recorded.
        r.push_returned(decide::Returned {
            run: RunId(1),
            at: Seq(8),
            ended: decide::Ending::CameBack,
            calls_line: None,
            failed: None,
        });
        r.push_returned(decide::Returned {
            run: RunId(2),
            at: Seq(9),
            ended: decide::Ending::CameBack,
            calls_line: None,
            failed: None,
        });
        r.push_questions(asked("how", "design", 1, 10));
        r.push_questions(asked("which", "write", 2, 11));
        keeps_question(&mut work, 1, "how");
        keeps_question(&mut work, 2, "which");
        let said = |work: &Work| -> BTreeMap<String, Option<String>> {
            let stored = Stored::new("skipping");
            let on = driver::On::installed_flow(&flow);
            let kept = stored.kept(&flow, &on, work);
            let pages = QuestionPage::all(&kept).expect("the questions are drawn");
            pages.into_iter().map(|q| (q.name, q.skipped)).collect()
        };
        let skipped = said(&work);
        assert_eq!(
            skipped["how"].as_deref(),
            Some("`design` does not run, because it is skipped, `deep = yes` not holding.")
        );
        assert_eq!(skipped["which"], None);
        // Answered, its question says nothing of why its cell does not run.
        let mut answered = work.clone();
        answered.records.push_answers(decide::Answered {
            question: "how".to_string(),
            version: Seq(10),
            option: 1,
            why: None,
            at: Seq(12),
        });
        assert_eq!(said(&answered)["how"], None);
        // The owner turns the design on: its cell applies, and its question says nothing of why it does not run.
        work.records.push_written(wrote("deep", Some("yes"), 13));
        assert_eq!(said(&work)["how"], None);
    }

    /// The work keeps what the return of the first round of the run said of a question.
    fn keeps_said(work: &mut Work, run: u64, question: work::Question) {
        work.back.insert(
            (RunId(run), 1),
            work::Back::Returned {
                dealt_with: Vec::new(),
                handed: Vec::new(),
                asks: Vec::new(),
                found: Vec::new(),
                said: Box::new(work::Said {
                    questions: vec![question],
                    observations: Vec::new(),
                    waits_for_questions: None,
                }),
                engine: Vec::new(),
                waits_for: None,
                read: Vec::new(),
                seen: Vec::new(),
                protected_reasons: Default::default(),
                expected: BTreeMap::new(),
                branch_tree: None,
            }
            .into(),
        );
    }

    // Reference: the words of `QuestionPage` of a question withdrawn: what it last asked, with the answer to that asking,
    // and neither open to be answered. Fails where a withdrawn question is drawn with no ask, loses the answer to what it
    // last asked, or takes an answer to an earlier asking as that of the latest.
    #[test]
    fn a_withdrawn_question_is_drawn_with_what_it_last_asked_and_the_answer_to_that_asking() {
        use decide::{Answered, Questioned, Returned, Started};

        let flow = skipping();
        // One asking for each word given, each answered where its answer is given, then the question withdrawn.
        let drawn = |asks: &[(&str, Option<&str>)]| -> QuestionPage {
            let mut work = Work::default();
            let mut at = 0;
            let mut next = || {
                at += 1;
                Seq(at)
            };
            for (i, asked) in asks.iter().map(Some).chain([None]).enumerate() {
                let run = i as u64 + 1;
                work.records.push_started(Started {
                    run: RunId(run),
                    cell: "design".into(),
                    at: next(),
                    because: Vec::new(),
                    basis: BTreeMap::new(),
                });
                work.records.push_returned(Returned {
                    run: RunId(run),
                    at: next(),
                    ended: decide::Ending::CameBack,
                    calls_line: None,
                    failed: None,
                });
                let version = next();
                work.records.push_questions(Questioned {
                    name: "how".to_string(),
                    cell: "design".into(),
                    run: RunId(run),
                    engine: false,
                    waits: true,
                    withdrawn: asked.is_none(),
                    at: version,
                });
                let said = match asked {
                    Some((ask, _)) => work::Question::Asked {
                        name: "how".to_string(),
                        waits: true,
                        recommends: Some(1),
                        ask: ask.to_string(),
                        options: vec![work::Way {
                            does: "All".to_string(),
                            follows: "Slow.".to_string(),
                        }],
                        about: None,
                        reasons: BTreeMap::new(),
                    },
                    None => work::Question::Withdrawn {
                        name: "how".to_string(),
                        why: "Not needed.".to_string(),
                    },
                };
                keeps_said(&mut work, run, said);
                if let Some((_, Some(why))) = asked {
                    work.records.push_answers(Answered {
                        question: "how".to_string(),
                        version,
                        option: 1,
                        why: Some(why.to_string()),
                        at: next(),
                    });
                }
            }
            let stored = Stored::new("skipping");
            let on = driver::On::installed_flow(&flow);
            let kept = stored.kept(&flow, &on, &work);
            let mut pages = QuestionPage::all(&kept).expect("the question is drawn");
            assert_eq!(pages.len(), 1);
            pages.remove(0)
        };
        let why = |page: &QuestionPage| page.answer.as_ref().and_then(|answer| answer.why.clone());

        let answered = drawn(&[("Which?", Some("It is all."))]);
        assert_eq!(answered.withdrawn.as_deref(), Some("Not needed."));
        assert_eq!(answered.ask.as_deref(), Some("Which?"));
        assert_eq!(answered.options.len(), 1);
        assert_eq!(answered.recommends, Some(1));
        assert_eq!(why(&answered).as_deref(), Some("It is all."));
        assert!(!answered.open());

        let unanswered = drawn(&[("Which?", None)]);
        assert_eq!(unanswered.ask.as_deref(), Some("Which?"));
        assert!(unanswered.answer.is_none());
        assert!(!unanswered.open());

        let asked_again = drawn(&[("Which?", Some("It is all.")), ("Which now?", None)]);
        assert_eq!(asked_again.ask.as_deref(), Some("Which now?"));
        assert!(asked_again.answer.is_none());
    }

    // A question the work's records name and the work does not keep is no question with nothing to ask: the page of the
    // work cannot be worked out, and the refusal names the question and where the records put it. Fails where it is drawn
    // with no ask and no options.
    #[test]
    fn a_question_the_records_name_and_the_work_does_not_keep_is_refused_naming_it_and_not_drawn_with_no_ask() {
        use decide::{Questioned, Started};

        let flow = skipping();
        let mut work = Work::default();
        let r = &mut work.records;
        r.push_written(Written {
            block: "request".into(),
            by: Outsider::Person,
            matters: true,
            value: None,
            empty: false,
            said_to: None,
            exchange: None,
            at: Seq(1),
        });
        r.push_started(Started {
            run: RunId(1),
            cell: "design".into(),
            at: Seq(2),
            because: Vec::new(),
            basis: BTreeMap::new(),
        });
        r.push_returned(decide::Returned {
            run: RunId(1),
            at: Seq(3),
            ended: decide::Ending::CameBack,
            calls_line: None,
            failed: None,
        });
        r.push_questions(Questioned {
            name: "how".to_string(),
            cell: "design".into(),
            run: RunId(1),
            engine: false,
            waits: true,
            withdrawn: false,
            at: Seq(4),
        });
        let stored = Stored::new("skipping");
        let on = driver::On::installed_flow(&flow);
        let broken = |work: &Work| QuestionPage::all(&stored.kept(&flow, &on, work)).expect_err("the page is broken");
        let Broken(why) = broken(&work);
        assert!(
            why.contains("the work keeps no question how at place 4"),
            "the refusal names the question and its place: {why}"
        );
        // Kept, it is drawn: the refusal is for the question the work lacks, and no other.
        keeps_question(&mut work, 1, "how");
        let pages = QuestionPage::all(&stored.kept(&flow, &on, &work)).expect("the question is drawn");
        assert_eq!(pages.len(), 1);
        assert_eq!(pages[0].awaits, None);
        // What a remark says the version awaits is given with the question, in the words an act writes it.
        work.moments.push(work::Moment {
            from: Seq(0),
            at: Time(1000),
            launch: None,
            applied: None,
        });
        let remark = work::Remark {
            at: Seq(5),
            question: "how".to_string(),
            version: Seq(4),
            text: "I asked for the measurement.".to_string(),
            reservation: None,
            awaits: Some(work::remark::Awaits::Item(7)),
        };
        work::remark::keep(&mut work, remark);
        let pages = QuestionPage::all(&stored.kept(&flow, &on, &work)).expect("the question is drawn");
        assert_eq!(pages[0].awaits.as_deref(), Some("#7"));
    }

    // Each version is named by who wrote it as a round is told it, worked out from the records as the engine writes
    // them: what a person writes, the owner's words to a cell and the owner's answer by the owner; a question a cell's
    // run asks by that run, as what it hands in is; the engine's own question, and what the outside writes, put into a
    // round as main is taken in or not, by the outside.
    #[test]
    fn each_version_is_named_by_who_wrote_it_as_a_round_is_told_it() {
        use decide::{Answered, Finished, PutIn, Questioned, Round, Started, Write};

        let flow = asking();
        let mut work = Work::default();
        // The owner did all that a person did in it, as the driver keeps it.
        work.moments.push(work::Moment {
            from: Seq(0),
            at: Time(1000),
            launch: None,
            applied: None,
        });
        work.acted.insert(Seq(0), work::Acted::by(work::Actor::Owner));
        let r = &mut work.records;
        let wrote = |block: &str, by: Outsider, at: u64| Written {
            block: block.into(),
            by,
            matters: true,
            value: None,
            empty: false,
            said_to: None,
            exchange: None,
            at: Seq(at),
        };
        let run = RunId(1);
        r.push_written(wrote("request", Outsider::Person, 1));
        r.push_started(Started {
            run,
            cell: "write".into(),
            at: Seq(2),
            because: Vec::new(),
            basis: BTreeMap::new(),
        });
        r.push_rounds(Round { run, at: Seq(3) });
        // The owner speaks to the cell while its round is under way; as main is taken in, main is put into the round.
        r.push_written(wrote("write_words", Outsider::Outside, 4));
        r.push_written(wrote("main", Outsider::Outside, 5));
        r.push_put_in(PutIn {
            adopted_main: false,
            run,
            block: "main".into(),
            version: Seq(5),
            at: Seq(6),
        });
        r.push_finished(Finished {
            run,
            at: Seq(7),
            writes: vec![Write {
                block: "text".into(),
                meaning_unchanged: false,
                value: None,
                empty: false,
            }],
            dealt_with: None,
            waits_for: None,
            waits_for_questions: None,
        });
        // The run's return asks a question; the owner answers it; the engine asks one of its own at the round's end.
        let asked = |name: &str, engine: bool, at: u64| Questioned {
            name: name.to_string(),
            cell: "write".into(),
            run,
            engine,
            waits: true,
            withdrawn: false,
            at: Seq(at),
        };
        r.push_questions(asked("which", false, 8));
        r.push_written(wrote("write_questions", Outsider::Outside, 9));
        r.push_answers(Answered {
            question: "which".to_string(),
            version: Seq(8),
            option: 1,
            why: None,
            at: Seq(10),
        });
        r.push_written(wrote("write_questions", Outsider::Outside, 11));
        r.push_questions(asked("protected", true, 12));
        r.push_written(wrote("write_questions", Outsider::Outside, 13));
        let versions = decide::versions(&work.records);
        let stored = Stored::new("asking");
        let on = driver::On::installed_flow(&flow);
        let kept = stored.kept(&flow, &on, &work);
        let named = |block: &str, at: u64| {
            let version = (versions[&BlockId::from(block)].iter())
                .find(|v| v.at == Seq(at))
                .expect("the version is read");
            let writer = writer_of(kept, &BlockId::from(block), version).expect("its writer is named");
            serde_json::to_value(writer).expect("the writer is given as JSON")
        };
        let owner = serde_json::json!({ "kind": "owner" });
        let outside = serde_json::json!({ "kind": "outside" });
        let the_run = serde_json::json!({ "kind": "run", "run": 1, "cell": "write" });
        assert_eq!(named("request", 1), owner);
        assert_eq!(named("write_words", 4), owner);
        assert_eq!(named("main", 5), outside);
        assert_eq!(named("text", 7), the_run);
        assert_eq!(named("write_questions", 9), the_run);
        assert_eq!(named("write_questions", 11), owner);
        assert_eq!(named("write_questions", 13), outside);
    }

    /// A work of the flow `asking` whose request the owner wrote at place 1, whose run 1 of `write` began at place 2 and
    /// is still open, and then, `count` times, five places each: a write of `main` from outside the work, the owner's
    /// words to `write`, a run of `write` that began and finished, and, every tenth time, a new session of its line.
    fn long_work(count: u64) -> Work {
        use decide::{Finished, Started};

        let mut work = Work::default();
        work.moments.push(work::Moment {
            from: Seq(0),
            at: Time(1000),
            launch: None,
            applied: None,
        });
        // A person did what a person wrote in it, as the driver keeps it.
        work.acted.insert(Seq(0), work::Acted::by(work::Actor::Owner));
        let wrote = |block: &str, by: Outsider, at: u64| Written {
            block: block.into(),
            by,
            matters: true,
            value: None,
            empty: false,
            said_to: None,
            exchange: None,
            at: Seq(at),
        };
        let started = |run: u64, at: u64| Started {
            run: RunId(run),
            cell: "write".into(),
            at: Seq(at),
            because: Vec::new(),
            basis: BTreeMap::new(),
        };
        let mut written = vec![wrote("request", Outsider::Person, 1)];
        work.records.push_started(started(1, 2));
        for n in 0..count {
            let at = 3 + 5 * n;
            written.push(wrote("main", Outsider::Outside, at));
            written.push(wrote("write_words", Outsider::Outside, at + 1));
            work.records.push_started(started(n + 2, at + 2));
            work.records.push_finished(Finished {
                run: RunId(n + 2),
                at: Seq(at + 3),
                writes: Vec::new(),
                dealt_with: None,
                waits_for: None,
                waits_for_questions: None,
            });
            if n % 10 == 0 {
                work.sessions.push(work::Session {
                    at: Seq(at + 4),
                    line: "main".to_string(),
                    why: Why::Owner,
                });
            }
        }
        for write in &written {
            work.contents.insert((write.block.clone(), write.at), "Words.".into());
        }
        work.records.extend_written(written);
        work
    }

    /// A work of the flow `asking` ([`asking`]) built entry by entry, each entry at the next place, with a moment of its
    /// own, as the engine records them.
    #[derive(Default)]
    struct Grow {
        work: Work,
        place: u64,
    }

    impl Grow {
        /// The next place, with a moment of its own.
        fn next(&mut self) -> Seq {
            self.place += 1;
            self.work.moments.push(work::Moment {
                from: Seq(self.place),
                at: Time(1000 * self.place),
                launch: None,
                applied: None,
            });
            Seq(self.place)
        }

        /// The run of `write` starts.
        fn start(&mut self, run: u64) {
            let at = self.next();
            self.work.records.push_started(decide::Started {
                run: RunId(run),
                cell: "write".into(),
                at,
                because: Vec::new(),
                basis: BTreeMap::new(),
            });
        }

        /// The block is written by a person or from outside the work.
        fn wrote(&mut self, block: &str, by: Outsider) {
            let at = self.next();
            self.work.records.push_written(Written {
                block: block.into(),
                by,
                matters: true,
                value: None,
                empty: false,
                said_to: None,
                exchange: None,
                at,
            });
            self.work.contents.insert((block.into(), at), "Words.".into());
            self.work.acted.insert(at, work::Acted::by(work::Actor::Owner));
        }

        /// The run of `write` runs a round with a try, what was filled into its session, a call of a tool that has its
        /// result, and its return; the line `main` begins a new session for the owner between its start and its round,
        /// where `session` says.
        fn run(&mut self, run: u64, session: bool) {
            let run = RunId(run);
            if session {
                self.session("main");
            }
            let at = self.next();
            self.work.records.push_rounds(decide::Round { run, at });
            self.work.given.insert((run, 1), GivenOf::Task);
            let at = self.next();
            self.work.ran.push(work::Ran {
                at,
                run,
                round: 1,
                attempt: 1,
                on: work::RanOn {
                    program: "claude".to_string(),
                    level: "2".to_string(),
                    model: "claude-opus-5-5".to_string(),
                    effort: None,
                    directory: None,
                    account: None,
                },
            });
            let at = self.next();
            self.work.filled.push(work::Filled {
                at,
                run,
                round: 1,
                attempt: 1,
                fills: vec![FillOf::part("task", "Write.")],
            });
            let halt = HaltId(1_000_000 + run.0);
            let at = self.next();
            self.work.records.push_halted(decide::Halted {
                halt,
                run,
                on: None,
                at,
            });
            self.work.halts.insert(
                halt,
                HaltOf::Asked(AskOf::Tool {
                    name: "run_tests".to_string(),
                    input: String::new(),
                }),
            );
            let at = self.next();
            self.work.records.push_done(decide::Done { halt, at });
            let at = self.next();
            self.work.records.push_returned(decide::Returned {
                run,
                at,
                calls_line: None,
                ended: decide::Ending::CameBack,
                failed: None,
            });
            self.work.spent.insert((run, 1), work::Spent::NOTHING);
        }

        /// The run of `write` finishes.
        fn finish(&mut self, run: u64) {
            let at = self.next();
            self.work.records.push_finished(decide::Finished {
                run: RunId(run),
                at,
                writes: Vec::new(),
                dealt_with: None,
                waits_for: None,
                waits_for_questions: None,
            });
        }

        /// The line begins a new session for the owner.
        fn session(&mut self, line: &str) {
            let at = self.next();
            self.work.sessions.push(work::Session {
                at,
                line: line.to_string(),
                why: Why::Owner,
            });
        }

        /// A person pauses the work, or lets it on.
        fn pause(&mut self, paused: bool) {
            let at = self.next();
            self.work.records.push_pauses(decide::Pause {
                paused,
                at,
                by: decide::Pauser::Person,
                why: None,
                waits_for: Vec::new(),
                batch: None,
                waits_on_owner: false,
            });
        }

        /// The owner lets `write` go on.
        fn let_go(&mut self) {
            let at = self.next();
            self.work.records.push_let_go(decide::LetGo {
                cell: "write".into(),
                at,
            });
        }

        /// The run of `write`, or the engine as it ended, asks a question of `write`, whose version is written from
        /// outside the work in the same act.
        fn asked(&mut self, run: u64, engine: bool) {
            let at = self.next();
            self.work.records.push_questions(decide::Questioned {
                name: format!("q{}", at.0),
                cell: "write".into(),
                run: RunId(run),
                engine,
                waits: false,
                withdrawn: false,
                at,
            });
            self.wrote("write_questions", Outsider::Outside);
        }

        /// The owner answers the question of `write` asked at `asked`, whose version is written from outside the work
        /// in the same act.
        fn answered(&mut self, asked: Seq) {
            let at = self.next();
            self.work.records.push_answers(decide::Answered {
                question: format!("q{}", asked.0),
                version: asked,
                option: 1,
                why: None,
                at,
            });
            self.wrote("write_questions", Outsider::Outside);
        }
    }

    /// A work of the flow `asking` ([`asking`]): run 1 of `write` began first and is still open; then `runs` runs of
    /// `write`, each after a write of the owner's, by turns the owner's words to `write` and a person's request, and a
    /// write of `main` from outside the work, each a round with a try, what was filled into its session, a call of a
    /// tool that had its result, and its return, then its finish; every fifth run's round began a new session of the
    /// line `main` for the owner, and every tenth run was followed by the work paused and let on and `write` let go. Then
    /// the work was paused, and `events` writes of `main` from outside followed, as a work that never ends is written
    /// while it waits.
    fn rounds_work(runs: u64, events: u64) -> Work {
        let mut grow = Grow::default();
        grow.start(1);
        for n in 1..=runs {
            match n % 2 {
                0 => grow.wrote("request", Outsider::Person),
                _ => grow.wrote("write_words", Outsider::Outside),
            }
            grow.wrote("main", Outsider::Outside);
            grow.start(n + 1);
            grow.run(n + 1, n.is_multiple_of(5));
            grow.finish(n + 1);
            if n.is_multiple_of(10) {
                grow.pause(true);
                grow.pause(false);
                grow.let_go();
            }
        }
        grow.pause(true);
        for _ in 0..events {
            grow.wrote("main", Outsider::Outside);
        }
        grow.work
    }

    // A part of a work's history, the part before it and one run visit as many entries of a work of 200 runs whose last
    // pause 300 writes from outside followed as of a work of 110 runs: a part is read back from its end to where it
    // begins over the steps alone, never over the writes from outside the work, which are no steps; each run's rounds,
    // calls, tries and fills, and the sessions it began, are found where the driver keeps them, no other run's being read;
    // and what they give is what the whole reading gave, each round in the session the records count it in; and a run
    // looks through the versions of the blocks it can have written alone, here none. The work writes the owner's words,
    // a person's request and the outside's `main`, pauses, lets on and lets go, and holds a run open from its first
    // place. Fails where a part, the part before it or a run reads the work's other steps, its writes from outside or
    // the versions of blocks the run did not write, which grow with its age.
    #[test]
    fn a_part_of_the_history_and_one_run_read_as_much_of_a_long_work_as_of_a_short_one() {
        let flow = asking();
        let visited = |runs: u64, events: u64| {
            let work = rounds_work(runs, events);
            let stored = Stored::new(&flow.name);
            let on = driver::On::installed_flow(&flow);
            let kept = stored.kept(&flow, &on, &work);
            let tally = tally_of(kept);
            let view = decide::view(&flow.flow, &work.records);
            let judged = driver::judged::Judged::default();
            let read = |cut: Cut| {
                let before = DETAIL_READ.with(std::cell::Cell::get);
                let part = history(
                    kept,
                    &tally,
                    &written_among(kept, &view.blocks),
                    cut,
                    &|_| Vec::new(),
                    &judged,
                    None,
                )
                .expect("the history is read");
                (part, DETAIL_READ.with(std::cell::Cell::get) - before)
            };
            let (latest, read_latest) = read(Cut::Latest);
            let earlier = latest.earlier.as_ref().expect("a part comes before the latest").before;
            let (before, read_before) = read(Cut::Before(earlier));
            let runs_of = |part: &StepsPart| part.steps.iter().filter(|step| matches!(step, Step::Run(_))).count();
            assert_eq!(
                (runs_of(&latest), runs_of(&before)),
                (RUNS + 1, RUNS),
                "the open run is held"
            );
            let wrote = |part: &StepsPart| {
                part.steps
                    .iter()
                    .filter(|step| matches!(step, Step::Wrote { .. }))
                    .count()
            };
            assert_eq!(
                wrote(&latest),
                RUNS - 1,
                "the owner's write of each run but the first, none from outside"
            );
            let started = (
                DETAIL_READ.with(std::cell::Cell::get),
                VERSIONS_READ.with(std::cell::Cell::get),
            );
            let versions = |run: RunId, answers: &[BlockId]| {
                Some(decide::run_versions(Some(&flow.flow), &work.records, run, answers))
            };
            let one = RunPage::in_work(
                kept,
                &tally,
                &words_whole(kept),
                &versions,
                RunId(runs + 1),
                &|_| Vec::new(),
                &judged,
            )
            .expect("the run is read")
            .expect("the work has the run");
            let read_one = (
                DETAIL_READ.with(std::cell::Cell::get) - started.0,
                VERSIONS_READ.with(std::cell::Cell::get) - started.1,
            );
            // Each round is in the session the records count it in, as the whole reading counted it.
            for step in latest.steps.iter().chain(&before.steps) {
                let Step::Run(run) = step else { continue };
                if run.run == 1 {
                    assert!(run.end.is_none() && run.rounds.is_empty(), "the open run: {run:?}");
                    continue;
                }
                let at = work
                    .records
                    .rounds
                    .iter()
                    .find(|round| round.run.0 == run.run)
                    .expect("its round")
                    .at;
                let counted = work::sessions::number_at(&work, "main", at);
                assert_eq!(
                    run.rounds[0].session.as_ref().map(|s| s.number),
                    Some(counted),
                    "run {}",
                    run.run
                );
                assert_eq!((run.rounds[0].tries.len(), run.halts.len()), (1, 1));
            }
            assert_eq!(
                one.sessions.len(),
                usize::from(runs.is_multiple_of(5)),
                "{:?}",
                one.sessions
            );
            (read_latest, read_before, read_one)
        };
        assert_eq!(visited(110, 0), visited(200, 300));
    }

    /// A work of the flow `asking` of `runs` runs of `write`, run 1 still open from the first place, with every kind of
    /// step between them: by turns a person's request, the owner's words and no write of the owner's before each run,
    /// and a write of `main` from outside the work; every fifth run a new session of the line `main`; every seventh the
    /// work paused and let on; every eleventh `write` let go; every thirteenth a new session of the line `side`; every
    /// seventeenth the work cancelled and reopened; every nineteenth merged from outside; every twenty-third a question
    /// of the run's, which is a step, and every twenty-ninth one of the engine's, which is not.
    fn varied_work(runs: u64) -> Work {
        let mut grow = Grow::default();
        grow.start(1);
        for n in 1..=runs {
            match n % 3 {
                0 => grow.wrote("request", Outsider::Person),
                1 => grow.wrote("write_words", Outsider::Outside),
                _ => {}
            }
            grow.wrote("main", Outsider::Outside);
            grow.start(n + 1);
            grow.run(n + 1, n.is_multiple_of(5));
            if n.is_multiple_of(23) || n.is_multiple_of(29) {
                grow.asked(n + 1, n.is_multiple_of(29));
            }
            grow.finish(n + 1);
            if n.is_multiple_of(7) {
                grow.pause(true);
                grow.pause(false);
            }
            if n.is_multiple_of(11) {
                grow.let_go();
            }
            if n.is_multiple_of(13) {
                grow.session("side");
            }
            if n.is_multiple_of(17) {
                let at = grow.next();
                grow.work.records.push_cancels(at);
                let at = grow.next();
                grow.work.records.push_reopens(at);
            }
            if n.is_multiple_of(19) {
                let at = grow.next();
                grow.work
                    .records
                    .push_outside_merges(decide::OutsideMerge { at, pull: n, why: None });
            }
        }
        grow.work
    }

    impl Grow {
        /// The run of the cell starts for these causes from these versions, by their places.
        fn started(&mut self, run: u64, cell: &str, because: CauseOf, basis: &[(&str, Option<Seq>)]) {
            let at = self.next();
            self.work.records.push_started(decide::Started {
                run: RunId(run),
                cell: cell.into(),
                at,
                because: vec![because],
                basis: (basis.iter()).map(|(block, at)| (BlockId::from(*block), *at)).collect(),
            });
        }

        /// The run finishes, writing the block, handed in as changing nothing where `same` says and holding nothing
        /// where `empty` does; gives the place of its version.
        fn finished_writing(&mut self, run: u64, block: &str, same: bool, empty: bool) -> Seq {
            let at = self.next();
            self.work.records.push_finished(decide::Finished {
                run: RunId(run),
                at,
                writes: vec![decide::Write {
                    block: block.into(),
                    meaning_unchanged: same,
                    value: None,
                    empty,
                }],
                dealt_with: None,
                waits_for: None,
                waits_for_questions: None,
            });
            let content = if empty { "" } else { "Written." };
            self.work.contents.insert((block.into(), at), content.into());
            at
        }
    }

    /// A work of the flow `asking` of `runs` runs, the run of a cell `side` the flow has not first and still open; each
    /// run after the owner's request, and every fifth after a write of `main` from outside the work and the owner's words
    /// to `write`. By turns a run of `write`, which starts from the latest request and `text` and writes `text`, every
    /// third handed in as changing nothing and every fourth holding nothing, and starts for the results of the call of
    /// the run of `write` before it every third time, run 75 for those of run 1; and a run of `merge`, which starts from
    /// the latest `text` and `main` and writes `merged`. Each run calls a tool that has its result, as [`Grow::run`]
    /// does. The first and the third run of `write` each ask a question, which the owner answers after run 100; and a
    /// cell `rare` runs after runs 5 and 110 alone, its second run two parts after its first.
    fn named_work(runs: u64) -> Work {
        let mut grow = Grow::default();
        let changed = |block: &str| CauseOf::Changed {
            block: block.into(),
            was: None,
            worked: None,
            behind: false,
        };
        grow.started(runs + 1, "side", CauseOf::NoRecord, &[]);
        let (mut text, mut main, mut write) = (None, None, None);
        let mut asked = Vec::new();
        for n in 1..=runs {
            grow.wrote("request", Outsider::Person);
            let request = Some(Seq(grow.place));
            if n.is_multiple_of(5) {
                grow.wrote("main", Outsider::Outside);
                main = Some(Seq(grow.place));
            }
            if n.is_multiple_of(5) {
                grow.wrote("write_words", Outsider::Outside);
            }
            if n % 2 == 1 {
                // Run 75 starts for the results of the call of run 1, two parts before it in a work of 120 runs.
                let because = match write {
                    Some(before) if n.is_multiple_of(3) => CauseOf::Results {
                        halts: vec![HaltId(1_000_000 + if n == 75 { 1 } else { before })],
                    },
                    _ => changed("request"),
                };
                grow.started(n, "write", because, &[("request", request), ("text", text)]);
                grow.run(n, false);
                if n == 1 || n == 3 {
                    grow.asked(n, false);
                    asked.push(Seq(grow.place - 1));
                }
                let same = n.is_multiple_of(3) && text.is_some();
                text = Some(grow.finished_writing(n, "text", same, n % 4 == 1));
                write = Some(n);
            } else {
                grow.started(n, "merge", changed("text"), &[("text", text), ("main", main)]);
                grow.run(n, false);
                grow.finished_writing(n, "merged", false, false);
            }
            if n == 100 {
                for &question in &asked {
                    grow.answered(question);
                }
            }
            if n == 5 || n == 110 {
                grow.started(10_000 + n, "rare", changed("request"), &[("request", request)]);
                grow.run(10_000 + n, false);
                grow.finish(10_000 + n);
            }
        }
        grow.work
    }

    // Each part of a work's history holds what its rows read from before it, as the whole history gives it: the version
    // each of its runs started from and the version that version's meaning is from, and the version each of its writes
    // wrote, each block counted as the whole counts it; of each cell with a run in the part, when the cell's run before
    // its first run in the part began; and the calls made before the part whose results started a run of it. Walked
    // back over the parts of a work of 120 runs of two cells, a third that runs twice two parts apart and a fourth still
    // open from the first place, and of one of 60, whose questions are its runs' asks alone and of 120 the owner's
    // answer too. Fails where a part lacks a version, a start or a call its rows read, or gives one or a count, the one
    // writer of a block among them, otherwise than the whole does.
    #[test]
    fn a_part_holds_what_its_rows_read_from_before_it_as_the_whole_history_gives_it() {
        let flow = asking();
        // The parts walked back, the calls and the cells' runs before a part read, and whom the questions are.
        let walked = |runs: u64| {
            let work = named_work(runs);
            let stored = Stored::new(&flow.name);
            let on = driver::On::installed_flow(&flow);
            let kept = stored.kept(&flow, &on, &work);
            let tally = tally_of(kept);
            let words = words_whole(kept);
            let told = Told::of(&kept, &words);
            let view = decide::view(&flow.flow, &work.records);
            let written = written_among(kept, &view.blocks);
            let judged = driver::judged::Judged::default();
            let read = |cut: Cut, versions: Option<(&Told<'_>, &Named)>| {
                history(kept, &tally, &written, cut, &|_| Vec::new(), &judged, versions).expect("the history is read")
            };
            let whole = read(Cut::Whole, None);
            let whole_runs: Vec<&Run> = (whole.steps.iter())
                .filter_map(|step| match step {
                    Step::Run(run) => Some(run),
                    _ => None,
                })
                .collect();
            // Every version of every block, as the page of the whole history gives it.
            let every: BTreeMap<String, Block> = (view.blocks.iter())
                .map(|(block, versions)| {
                    let shown = (versions.iter())
                        .map(|version| version_of(kept, &told, block, versions, version))
                        .collect::<Result<Vec<Version>, Broken>>()
                        .expect("each version is shown");
                    (block.to_string(), Block::of(block, shown))
                })
                .collect();
            let none = Named::new();
            let (mut cut, mut parts, mut called_before, mut began_before) = (Cut::Latest, 0, 0, 0);
            loop {
                let part = read(cut, Some((&told, &none)));
                let blocks: BTreeMap<&str, &Block> =
                    part.blocks.iter().map(|block| (block.name.as_str(), block)).collect();
                for block in &part.blocks {
                    let all = &every[&block.name];
                    assert_eq!(
                        (block.count, block.held, &block.writer),
                        (all.count, all.held, &all.writer),
                        "the counts of {}, {cut:?}",
                        block.name
                    );
                    for version in &block.versions {
                        assert!(
                            all.versions.contains(version),
                            "{} v{}, {cut:?}",
                            block.name,
                            version.number
                        );
                    }
                }
                let version = |block: &str, number: u64| {
                    (blocks.get(block)).and_then(|held| held.versions.iter().find(|version| version.number == number))
                };
                let runs: Vec<&Run> = (part.steps.iter())
                    .filter_map(|step| match step {
                        Step::Run(run) => Some(run),
                        _ => None,
                    })
                    .collect();
                let made: BTreeSet<u64> = runs
                    .iter()
                    .flat_map(|run| run.halts.iter().map(|halt| halt.halt))
                    .collect();
                let mut first: BTreeMap<&str, u64> = BTreeMap::new();
                for run in &runs {
                    first.entry(run.cell.as_str()).or_insert(run.at);
                    for basis in &run.basis {
                        let Some(number) = basis.version else { continue };
                        let started = version(&basis.block, number).unwrap_or_else(|| {
                            panic!("run {} started from {} v{number}, {cut:?}", run.run, basis.block)
                        });
                        if let Some(meaning) = started.meaning {
                            assert!(
                                version(&basis.block, meaning).is_some(),
                                "the meaning of {} v{number}, {cut:?}",
                                basis.block
                            );
                        }
                    }
                    for cause in &run.because {
                        let Cause::Results { halts } = cause else { continue };
                        for halt in halts.iter().filter(|halt| !made.contains(halt)) {
                            let given = (part.earlier.as_ref())
                                .and_then(|earlier| earlier.halts.iter().find(|row| row.halt == *halt));
                            let row =
                                (whole_runs.iter()).find_map(|run| run.halts.iter().find(|row| row.halt == *halt));
                            let said = |row: &HaltRow| (row.what.clone(), row.made, row.done);
                            assert_eq!(given.map(said), row.map(said), "call {halt}, {cut:?}");
                            called_before += 1;
                        }
                    }
                }
                for step in &part.steps {
                    if let Step::Wrote { block, at, .. } = step {
                        assert!(
                            (blocks.get(block.as_str())).is_some_and(|held| held.versions.iter().any(|v| v.at == *at)),
                            "the write of {block} at {at}, {cut:?}"
                        );
                    }
                }
                for (cell, at) in first {
                    let before = (whole_runs.iter().rev())
                        .find(|run| run.cell == cell && run.at < at)
                        .map(|run| run.time);
                    let given = (part.earlier.as_ref())
                        .and_then(|earlier| earlier.began.get(cell))
                        .copied();
                    assert_eq!(given, before, "when {cell} ran before, {cut:?}");
                    began_before += usize::from(given.is_some());
                }
                parts += 1;
                match &part.earlier {
                    Some(earlier) => cut = Cut::Before(earlier.before),
                    None => break,
                }
            }
            (
                parts,
                called_before,
                began_before,
                every["write_questions"].writer.clone(),
            )
        };
        let (parts, called_before, began_before, questions) = walked(120);
        assert_eq!(parts, 3, "122 runs and the open one, 50 a part");
        assert!(
            called_before > 0,
            "a run started for the results of a call made before its part"
        );
        assert!(
            began_before > 1,
            "a cell ran before a part, and `rare` two parts before"
        );
        assert_eq!(questions, None, "the owner answered the questions of `write`");
        let (parts, .., questions) = walked(60);
        assert_eq!(parts, 2, "61 runs and the open one");
        assert_eq!(
            questions.as_deref(),
            Some("write"),
            "the questions of `write` are its runs' asks alone"
        );
    }

    // The page of a work's latest part holds, beside the versions its steps name, those it reads of every block: the
    // latest and the latest that holds something, and the version the owner read of a section new to them, each as the
    // whole gives it. Fails where one of them is left out.
    #[test]
    fn the_latest_part_holds_beside_its_own_versions_those_the_page_reads_of_every_block() {
        let flow = asking();
        let work = named_work(120);
        let stored = Stored::new(&flow.name);
        let on = driver::On::installed_flow(&flow);
        let kept = stored.kept(&flow, &on, &work);
        let tally = tally_of(kept);
        let words = words_whole(kept);
        let told = Told::of(&kept, &words);
        let view = decide::view(&flow.flow, &work.records);
        let read_text = view.blocks[&BlockId::from("text")][2].at;
        let news = [Region::Section {
            block: "text".to_string(),
            read: Some(read_text.0),
        }];
        let also = also_shown(&view.blocks, &news);
        let written = written_among(kept, &view.blocks);
        let judged = driver::judged::Judged::default();
        let part = history(
            kept,
            &tally,
            &written,
            Cut::Latest,
            &|_| Vec::new(),
            &judged,
            Some((&told, &also)),
        )
        .expect("the history is read");
        let held = |block: &str| {
            (part.blocks.iter())
                .find(|held| held.name == block)
                .unwrap_or_else(|| panic!("the part holds {block}"))
        };
        for (block, versions) in &view.blocks {
            let shown = |version: &VersionView| version_of(kept, &told, block, versions, version).expect("shown");
            let given = &held(block.as_str()).versions;
            let latest = versions.last().expect("a version");
            let holding = versions
                .iter()
                .rev()
                .find(|version| !version.empty)
                .expect("one holds something");
            assert!(
                given.contains(&shown(latest)) && given.contains(&shown(holding)),
                "{block}"
            );
        }
        let text = &held("text").versions;
        assert!(
            text.iter().any(|version| version.at == read_text.0),
            "the version the owner read"
        );
    }

    // The versions a part of a work's history reads are those its steps name and no other: the latest part of a work of
    // 420 runs reads as many versions, and as many entries of the records' index, as that of a work of 180, whose
    // latest parts are alike, each after the questions, the answer and the runs of `rare`. Fails where a part reads the
    // versions of the whole work, which grow with its age.
    #[test]
    fn a_part_reads_as_many_versions_of_a_long_work_as_of_a_short_one() {
        let flow = asking();
        let read = |runs: u64| {
            let work = named_work(runs);
            let stored = Stored::new(&flow.name);
            let on = driver::On::installed_flow(&flow);
            let kept = stored.kept(&flow, &on, &work);
            let tally = tally_of(kept);
            let words = words_whole(kept);
            let told = Told::of(&kept, &words);
            let judged = driver::judged::Judged::default();
            let by_write = |i: usize| {
                (decide::written_version(Some(&flow.flow), &work.records, i))
                    .ok_or_else(|| Broken(format!("the write at {i} is no version")))
            };
            let none = Named::new();
            assert!(work.records.orderly(), "the records' index is built");
            let before = (VERSIONS_READ.with(std::cell::Cell::get), decide::entries_read());
            let part = history(
                kept,
                &tally,
                &by_write,
                Cut::Latest,
                &|_| Vec::new(),
                &judged,
                Some((&told, &none)),
            )
            .expect("the history is read");
            assert!(part.blocks.iter().all(|block| !block.versions.is_empty()));
            (
                VERSIONS_READ.with(std::cell::Cell::get) - before.0,
                decide::entries_read() - before.1,
            )
        };
        assert_eq!(read(180), read(420));
    }

    // A part of a work's history read back from its cut over the lists that hold steps is the part placing every step
    // gives, the latest part and each part before it, back to the first, on a work of every kind of step: the owner's
    // writes, a run's question and the engine's, pauses and lettings on, lettings go, cancels, reopens, merges from
    // outside, sessions of two lines and a run open from the first place. Records whose cancels are out of the order of
    // their places are not read back so. Fails where the reading back loses, adds or misplaces a step, or counts what
    // comes before a part otherwise than placing every step does.
    #[test]
    fn a_part_read_back_from_its_cut_is_the_part_placing_every_step_gives() {
        let flow = asking();
        let work = varied_work(120);
        let stored = Stored::new(&flow.name);
        let on = driver::On::installed_flow(&flow);
        let kept = stored.kept(&flow, &on, &work);
        let tally = tally_of(kept);
        let view = decide::view(&flow.flow, &work.records);
        assert!(work.records.orderly());
        let mut cut = Cut::Latest;
        let mut parts = 0;
        loop {
            let written = written_among(kept, &view.blocks);
            let back = part_back_from_the_cut(kept, &tally, &written, cut).expect("the part is read back");
            let every = part_of_every_step(kept, &written, cut).expect("every step is placed");
            assert_eq!(back, every, "{cut:?}");
            let kinds: std::collections::HashSet<std::mem::Discriminant<Entry>> =
                back.0.iter().map(|(_, entry)| std::mem::discriminant(entry)).collect();
            if parts == 0 {
                assert_eq!(kinds.len(), 8, "every kind of step is in the latest part: {:?}", back.0);
            }
            parts += 1;
            match back.1 {
                Some(earlier) => cut = Cut::Before(earlier.before),
                None => break,
            }
        }
        assert_eq!(parts, 3, "120 runs and the open one, 50 a part");
        // Records not yet read, whose index is built anew from them.
        let mut unordered = varied_work(120);
        unordered.records.change_in_place(|r| r.cancels.swap(0, 1));
        assert!(!unordered.records.orderly(), "cancels out of order are not read back");
    }

    /// The part of the history of [`long_work`] of `count` the cut asks for.
    fn part_of(count: u64, cut: Cut) -> StepsPart {
        let flow = asking();
        let work = long_work(count);
        let stored = Stored::new("asking");
        let on = driver::On::installed_flow(&flow);
        let kept = stored.kept(&flow, &on, &work);
        let view = decide::view(&flow.flow, &work.records);
        history(
            kept,
            &tally_of(kept),
            &written_among(kept, &view.blocks),
            cut,
            &|_| Vec::new(),
            &driver::judged::Judged::default(),
            None,
        )
        .expect("the history is read")
    }

    // A version a person wrote is named by who the work kept for it: the owner, the architect, a session by its name
    // (the name `architect` included), and no one where the work kept none, as a round is told it. Fails where the page
    // names the architect's or a session's version the owner's, or one with no one kept the owner's.
    #[test]
    fn a_version_a_person_wrote_is_named_by_who_the_work_kept_for_it() {
        let flow = asking();
        let stored = Stored::new("asking");
        let on = driver::On::installed_flow(&flow);
        let architect = work::Actor::Architect {
            project: "one".to_string(),
            work: 7,
            run: RunId(3),
            call: HaltId(5),
        };
        let session = |name: &str| work::Actor::Session(name.to_string());
        let kept_for = [
            (Some(work::Actor::Owner), Writer::Owner),
            (
                Some(architect),
                Writer::Architect {
                    project: "one".to_string(),
                },
            ),
            (
                Some(session("architect")),
                Writer::Session {
                    name: "architect".to_string(),
                },
            ),
            (
                Some(session("assistant")),
                Writer::Session {
                    name: "assistant".to_string(),
                },
            ),
            (None, Writer::Unknown),
        ];
        for (actor, expected) in kept_for {
            let mut work = Work::default();
            work.moments.push(work::Moment {
                from: Seq(0),
                at: Time(1000),
                launch: None,
                applied: None,
            });
            work.records.push_written(Written {
                block: "request".into(),
                by: Outsider::Person,
                matters: true,
                value: None,
                empty: false,
                said_to: None,
                exchange: None,
                at: Seq(1),
            });
            work.contents.insert(("request".into(), Seq(1)), "Write.".into());
            if let Some(actor) = &actor {
                work.acted.insert(Seq(0), work::Acted::by(actor.clone()));
            }
            let kept = stored.kept(&flow, &on, &work);
            let request = BlockId::from("request");
            let versions = decide::ruled_versions_of_blocks(&flow.flow, &work.records, std::slice::from_ref(&request));
            let by = writer_of(kept, &request, &versions[&request][0]).expect("the writer is read");
            assert_eq!(by, expected, "kept for it: {actor:?}");
        }
    }

    // A cell let go on at its limit is a step of the history with who let it go on and the reason kept with it: one an
    // architect let go on for the batch's reason says both, and one the work kept no reason for says none. Fails where
    // the step leaves out the reason or the maker, or gives one thing's reason to another.
    #[test]
    fn a_cell_let_go_on_is_a_step_with_who_did_it_and_the_reason_kept() {
        let mut grow = Grow::default();
        grow.let_go();
        let architect = work::Actor::Architect {
            project: "one".to_string(),
            work: 7,
            run: RunId(3),
            call: HaltId(5),
        };
        let reason = "The last round made progress, and the rest is small.";
        grow.work.acted.insert(
            Seq(grow.place),
            work::Acted {
                by: architect.clone(),
                why: Some(reason.to_string()),
            },
        );
        grow.let_go();
        grow.work
            .acted
            .insert(Seq(grow.place), work::Acted::by(architect.clone()));
        let flow = asking();
        let stored = Stored::new("asking");
        let on = driver::On::installed_flow(&flow);
        let kept = stored.kept(&flow, &on, &grow.work);
        let view = decide::view(&flow.flow, &grow.work.records);
        let part = history(
            kept,
            &tally_of(kept),
            &written_among(kept, &view.blocks),
            Cut::Whole,
            &|_| Vec::new(),
            &driver::judged::Judged::default(),
            None,
        )
        .expect("the history is read");
        let lets: Vec<(&Option<work::Actor>, &Option<String>)> = (part.steps.iter())
            .filter_map(|step| match step {
                Step::LetGo { actor, why, .. } => Some((actor, why)),
                _ => None,
            })
            .collect();
        assert_eq!(
            lets,
            [
                (&Some(architect.clone()), &Some(reason.to_string())),
                (&Some(architect), &None)
            ]
        );
    }

    // A work's history is read a part at a time: the latest part holds the latest 50 runs and every other step from the
    // oldest of them on, and the run still open from before them, the place it is read back from being that oldest run's,
    // never the open run's; each part before holds the 50 runs before its place and the steps between; walked back, the
    // parts give every step of the whole once, but for the open run, read with the latest part and again with the part
    // that reaches back to it; what comes before each part counts its runs and sessions; and a part is as large for a work
    // of a thousand runs as for one of a hundred. A write from outside the work is no step; the owner's writes are. Fails
    // where a part grows with the work, where the open run moves the place read back from, where a step is lost or read
    // twice, or where what comes before a part is miscounted.
    #[test]
    fn a_works_history_is_read_a_part_at_a_time_from_the_latest_back() {
        let places = |part: &StepsPart| part.steps.iter().map(Step::at).collect::<Vec<u64>>();
        let runs = |part: &StepsPart| part.steps.iter().filter(|step| matches!(step, Step::Run(_))).count();
        let whole = part_of(100, Cut::Whole);
        assert_eq!(
            whole.steps.len(),
            212,
            "the request, the open run, and each owner's words, run and tenth session"
        );
        assert_eq!(whole.earlier, None);
        let writes: Vec<(&str, &Writer)> = (whole.steps.iter())
            .filter_map(|step| match step {
                Step::Wrote { block, by, .. } => Some((block.as_str(), by)),
                _ => None,
            })
            .collect();
        assert_eq!(writes.len(), 101);
        assert!(
            writes
                .iter()
                .all(|(block, by)| *block != "main" && **by == Writer::Owner),
            "{writes:?}"
        );
        let latest = part_of(100, Cut::Latest);
        assert_eq!(runs(&latest), RUNS + 1);
        assert!(matches!(&latest.steps[0], Step::Run(run) if run.run == 1 && run.end.is_none()));
        let counted = |part: &StepsPart| {
            part.earlier
                .as_ref()
                .map(|earlier| (earlier.before, earlier.runs, earlier.sessions))
        };
        assert_eq!(counted(&latest), Some((255, 51, 5)));
        let from_255: Vec<u64> = places(&whole).into_iter().filter(|at| *at >= 255).collect();
        assert_eq!(places(&latest)[1..], from_255[..]);
        let before = part_of(100, Cut::Before(255));
        assert_eq!(runs(&before), RUNS);
        assert_eq!(places(&before)[0], 5);
        assert_eq!(counted(&before), Some((5, 1, 0)));
        // Walked back from the latest, the parts give every step of the whole, the open run alone twice.
        let mut read = places(&latest);
        let mut at = latest.earlier.map(|earlier| earlier.before);
        while let Some(place) = at {
            let part = part_of(100, Cut::Before(place));
            read.extend(places(&part));
            at = part.earlier.map(|earlier| earlier.before);
        }
        read.sort_unstable();
        let twice: Vec<u64> = read
            .windows(2)
            .filter(|pair| pair[0] == pair[1])
            .map(|pair| pair[0])
            .collect();
        assert_eq!(twice, [2], "only the open run is read twice");
        read.dedup();
        assert_eq!(read, places(&whole));
        // A work ten times as long gives a latest part of as many steps.
        assert_eq!(part_of(1000, Cut::Latest).steps.len(), latest.steps.len());
    }

    /// A work of the plain writer ([`flow`]), whose writer's line is `main`: run 1 of `write` began at place 1, ran a
    /// round at 2 in the line's first session and finished at 3, writing `text`; the owner began a new session of the
    /// line at 4; run 2 began at 5 and ran rounds at 6 and 7 in that session; the line's session was compacted at 8, a
    /// new session begun for a flagged round at 9, whose first round has not begun, and the line's session lost and
    /// begun again under its id at 10.
    fn sessions_work() -> Work {
        use decide::{Finished, Round, Started, Write};

        let mut work = Work::default();
        work.moments.push(work::Moment {
            from: Seq(0),
            at: Time(1000),
            launch: None,
            applied: None,
        });
        // A person did what a person wrote in it, as the driver keeps it.
        work.acted.insert(Seq(0), work::Acted::by(work::Actor::Owner));
        let started = |run: u64, at: u64| Started {
            run: RunId(run),
            cell: "write".into(),
            at: Seq(at),
            because: Vec::new(),
            basis: BTreeMap::new(),
        };
        work.records.extend_started([started(1, 1), started(2, 5)]);
        work.records
            .extend_rounds([(1, 2), (2, 6), (2, 7)].into_iter().map(|(run, at)| Round {
                run: RunId(run),
                at: Seq(at),
            }));
        for round in [(1, 1), (2, 1), (2, 2)] {
            work.given.insert((RunId(round.0), round.1), GivenOf::Task);
        }
        work.records.push_finished(Finished {
            run: RunId(1),
            at: Seq(3),
            writes: vec![Write {
                block: "text".into(),
                meaning_unchanged: false,
                value: None,
                empty: false,
            }],
            dealt_with: None,
            waits_for: None,
            waits_for_questions: None,
        });
        work.contents.insert(("text".into(), Seq(3)), "Written.".into());
        for (at, why) in [(4, Why::Owner), (8, Why::Compacted), (9, Why::Flagged), (10, Why::Lost)] {
            work.sessions.push(work::Session {
                at: Seq(at),
                line: "main".to_string(),
                why,
            });
        }
        work
    }

    /// What a run's page gave of the versions the run wrote when it looked through every version of the blocks it can
    /// have written: those the one rule of who wrote a version gives it, each numbered among all of the block's.
    fn wrote_read_whole(kept: Kept<'_>, flow: &flow::Compiled, run: RunId) -> Vec<RunBlock> {
        let records = &kept.work.records;
        let finished = records.finished.iter().find(|finished| finished.run == run);
        let mut blocks: Vec<BlockId> = (finished.into_iter())
            .flat_map(|finished| finished.writes.iter().map(|write| write.block.clone()))
            .chain(answer_blocks(kept))
            .collect();
        blocks.sort();
        blocks.dedup();
        let words = words_whole(kept);
        let told = Told::of(&kept, &words);
        (decide::ruled_versions_of_blocks(&flow.flow, records, &blocks).iter())
            .filter_map(|(block, versions)| {
                let of_run: Vec<Version> = (versions.iter())
                    .filter(|v| matches!(writer_of(kept, block, v), Ok(Writer::Run { run: by, .. }) if by == run.0))
                    .map(|v| version_of(kept, &told, block, versions, v).expect("the version is read"))
                    .collect();
                (!of_run.is_empty()).then(|| RunBlock {
                    name: block.to_string(),
                    versions: of_run,
                })
            })
            .collect()
    }

    // A run's page gives what it gave when it looked through every version of the blocks it can have written: of each
    // run of a work whose runs answer the owner's words, and of a work whose runs begin sessions of their lines. Fails
    // where a version of the run's is left out, another's taken, or one numbered otherwise.
    #[test]
    fn a_runs_page_gives_what_looking_through_every_version_of_its_blocks_gave() {
        for (flow, work) in [(asking(), spoken_work(10)), (flow(), sessions_work())] {
            let stored = Stored::new(&flow.name);
            let on = driver::On::installed_flow(&flow);
            let kept = stored.kept(&flow, &on, &work);
            let tally = tally_of(kept);
            let versions = |run: RunId, answers: &[BlockId]| {
                Some(decide::run_versions(Some(&flow.flow), &work.records, run, answers))
            };
            let judged = driver::judged::Judged::default();
            let mut read = 0;
            for started in &work.records.started {
                let page = RunPage::in_work(
                    kept,
                    &tally,
                    &words_whole(kept),
                    &versions,
                    started.run,
                    &|_| Vec::new(),
                    &judged,
                )
                .expect("the run is read")
                .expect("the work has the run");
                assert_eq!(
                    page.blocks,
                    wrote_read_whole(kept, &flow, started.run),
                    "{:?}",
                    started.run
                );
                read += page.blocks.len();
            }
            assert!(read > 0, "some run wrote a version");
        }
    }

    // A run's page looks through its own versions alone, found through the records' index by their writes: the latest of
    // 10 runs that each answered the owner's words looks through its one answer, not the 20 versions of the words block
    // nor any of the request's, and gives it, as reading every version of the words block gave it. Fails where the page
    // looks through the versions of the blocks the run can have written, the owner's and other runs' among them.
    #[test]
    fn a_runs_page_looks_through_its_own_versions_alone() {
        let flow = asking();
        let work = spoken_work(10);
        let stored = Stored::new(&flow.name);
        let on = driver::On::installed_flow(&flow);
        let kept = stored.kept(&flow, &on, &work);
        let versions =
            |run: RunId, answers: &[BlockId]| Some(decide::run_versions(Some(&flow.flow), &work.records, run, answers));
        let judged = driver::judged::Judged::default();
        let before = VERSIONS_READ.with(std::cell::Cell::get);
        let page = RunPage::in_work(
            kept,
            &tally_of(kept),
            &words_whole(kept),
            &versions,
            RunId(10),
            &|_| Vec::new(),
            &judged,
        )
        .expect("the run is read")
        .expect("the work has run 10");
        let looked = VERSIONS_READ.with(std::cell::Cell::get) - before;
        let words = decide::versions(&work.records)[&BlockId::from("write_words")].len();
        assert_eq!((looked, words), (1, 20));
        let wrote: Vec<(&str, usize)> = (page.blocks.iter())
            .map(|block| (block.name.as_str(), block.versions.len()))
            .collect();
        assert_eq!(wrote, [("write_words", 1)]);
    }

    // A version written from outside the work is the run's where it is the question the run asked and the owner has
    // not answered: the run of the flow `asking` whose agent asked a question has its version among what it wrote,
    // though the engine wrote it, and its reading looks through the blocks of answers though its finish wrote none.
    // Fails where a run's writes are read from the versions its own runs wrote alone, or from the blocks its finish
    // wrote alone.
    #[test]
    fn a_question_a_run_asked_is_among_what_it_wrote() {
        use decide::{Questioned, Started};

        let flow = asking();
        let mut work = Work::default();
        work.moments.push(work::Moment {
            from: Seq(0),
            at: Time(1000),
            launch: None,
            applied: None,
        });
        work.records.push_started(Started {
            run: RunId(1),
            cell: "write".into(),
            at: Seq(1),
            because: Vec::new(),
            basis: BTreeMap::new(),
        });
        work.records.push_questions(Questioned {
            name: "name".to_string(),
            cell: "write".into(),
            run: RunId(1),
            engine: false,
            waits: true,
            withdrawn: false,
            at: Seq(2),
        });
        work.records.push_written(Written {
            block: "write_questions".into(),
            by: Outsider::Outside,
            matters: true,
            value: None,
            empty: false,
            said_to: None,
            exchange: None,
            at: Seq(3),
        });
        (work.contents).insert(("write_questions".into(), Seq(3)), "Which name?".into());
        let stored = Stored::new(&flow.name);
        let on = driver::On::installed_flow(&flow);
        let kept = stored.kept(&flow, &on, &work);
        let judged = driver::judged::Judged::default();
        let versions =
            |run: RunId, answers: &[BlockId]| Some(decide::run_versions(Some(&flow.flow), &work.records, run, answers));
        let read = RunPage::in_work(
            kept,
            &tally_of(kept),
            &words_whole(kept),
            &versions,
            RunId(1),
            &|_| Vec::new(),
            &judged,
        )
        .expect("the run is read")
        .expect("the work has run 1");
        let written: Vec<(&str, Vec<u64>)> = (read.blocks.iter())
            .map(|block| (block.name.as_str(), block.versions.iter().map(|v| v.number).collect()))
            .collect();
        assert_eq!(written, [("write_questions", vec![1])]);
    }

    // A run is read by itself, whatever its age: its rounds in detail, each in the session its line was in as it began;
    // the new sessions it began, a session with an id of its own given to the run whose round is the first of its line in
    // it, one compacted or lost to the run whose round was the last to begin before it, and one whose first round has not
    // begun to none; and the versions it wrote. A run the work has not is none. The cases are those the page numbered the sessions by. Fails
    // where a session is given to the wrong run or to none, or a version the run wrote is left out.
    #[test]
    fn a_run_is_read_by_itself_with_the_sessions_it_began_and_what_it_wrote() {
        let flow = flow();
        let work = sessions_work();
        let stored = Stored::new(&flow.name);
        let on = driver::On::installed_flow(&flow);
        let kept = stored.kept(&flow, &on, &work);
        let judged = driver::judged::Judged::default();
        let versions =
            |run: RunId, answers: &[BlockId]| Some(decide::run_versions(Some(&flow.flow), &work.records, run, answers));
        let read = |run: u64| {
            RunPage::in_work(
                kept,
                &tally_of(kept),
                &words_whole(kept),
                &versions,
                RunId(run),
                &|_| Vec::new(),
                &judged,
            )
            .expect("the run is read")
        };
        let whys = |page: &RunPage| -> Vec<SessionWhy> {
            (page.sessions.iter())
                .map(|step| match step {
                    Step::Session { why, .. } => why.clone(),
                    other => panic!("{other:?} is no session"),
                })
                .collect()
        };
        let first = read(1).expect("the work has run 1");
        assert!(whys(&first).is_empty());
        let written: Vec<(&str, Vec<u64>)> = (first.blocks.iter())
            .map(|block| (block.name.as_str(), block.versions.iter().map(|v| v.number).collect()))
            .collect();
        assert_eq!(written, [("text", vec![1])]);
        let second = read(2).expect("the work has run 2");
        assert_eq!(
            whys(&second),
            [SessionWhy::Owner, SessionWhy::Compacted, SessionWhy::Lost]
        );
        let numbers: Vec<Option<u32>> = (second.run.rounds.iter())
            .map(|round| round.session.as_ref().map(|session| session.number))
            .collect();
        assert_eq!(numbers, [Some(1), Some(1)]);
        assert!(second.blocks.is_empty());
        assert_eq!(read(3), None);
    }

    /// A work of the flow `asking` whose request the owner wrote at place 1, and then, `runs` times, `words` of the owner's
    /// words to `write` and a run of `write` that began and finished; with no run, `words` of the owner's words alone.
    fn wordy_work(runs: u64, words: u64) -> Work {
        use decide::{Finished, Started};

        let mut work = Work::default();
        work.moments.push(work::Moment {
            from: Seq(0),
            at: Time(1000),
            launch: None,
            applied: None,
        });
        // A person did what a person wrote in it, as the driver keeps it.
        work.acted.insert(Seq(0), work::Acted::by(work::Actor::Owner));
        let wrote = |block: &str, by: Outsider, at: u64| Written {
            block: block.into(),
            by,
            matters: true,
            value: None,
            empty: false,
            said_to: None,
            exchange: None,
            at: Seq(at),
        };
        let mut written = vec![wrote("request", Outsider::Person, 1)];
        let mut place = 1;
        for n in 0..runs.max(1) {
            for _ in 0..words {
                place += 1;
                written.push(wrote("write_words", Outsider::Outside, place));
            }
            if n < runs {
                work.records.push_started(Started {
                    run: RunId(n + 1),
                    cell: "write".into(),
                    at: Seq(place + 1),
                    because: Vec::new(),
                    basis: BTreeMap::new(),
                });
                work.records.push_finished(Finished {
                    run: RunId(n + 1),
                    at: Seq(place + 2),
                    writes: Vec::new(),
                    dealt_with: None,
                    waits_for: None,
                    waits_for_questions: None,
                });
                place += 2;
            }
        }
        for write in &written {
            work.contents.insert((write.block.clone(), write.at), "Words.".into());
        }
        work.records.extend_written(written);
        work
    }

    /// The part of the history of the work the cut asks for.
    fn part_in(work: &Work, cut: Cut) -> StepsPart {
        let flow = asking();
        let stored = Stored::new("asking");
        let on = driver::On::installed_flow(&flow);
        let kept = stored.kept(&flow, &on, work);
        let view = decide::view(&flow.flow, &work.records);
        history(
            kept,
            &tally_of(kept),
            &written_among(kept, &view.blocks),
            cut,
            &|_| Vec::new(),
            &driver::judged::Judged::default(),
            None,
        )
        .expect("the history is read")
    }

    // A part ends at its fifty runs or at two hundred steps, whichever comes first: a work with nine of the owner's words
    // before each of its hundred runs, or with five hundred words and no run, is read a part of two hundred steps at a
    // time, a part beginning between two runs where it must, and walked back the parts give every step once. Fails where a
    // part grows with the steps between its runs, or where a work with few runs or none is given whole.
    #[test]
    fn a_part_of_a_works_history_ends_at_its_steps_where_they_come_before_its_runs() {
        for (runs, words) in [(100, 9), (0, 500)] {
            let work = wordy_work(runs, words);
            let whole = part_in(&work, Cut::Whole);
            let mut read: Vec<u64> = Vec::new();
            let mut cut = Cut::Latest;
            loop {
                let part = part_in(&work, cut);
                assert!(
                    part.steps.len() <= STEPS,
                    "{runs} runs: a part of {} steps",
                    part.steps.len()
                );
                read.extend(part.steps.iter().map(Step::at));
                match part.earlier {
                    Some(earlier) => cut = Cut::Before(earlier.before),
                    None => break,
                }
            }
            assert_eq!(part_in(&work, Cut::Latest).steps.len(), STEPS, "{runs} runs");
            read.sort_unstable();
            assert_eq!(
                read,
                whole.steps.iter().map(Step::at).collect::<Vec<u64>>(),
                "{runs} runs"
            );
        }
        // The latest part of the wordy work begins at an owner's write, between two runs, and counts the runs before it.
        let latest = part_in(&wordy_work(100, 9), Cut::Latest);
        assert!(matches!(latest.steps[0], Step::Wrote { .. }), "{:?}", latest.steps[0]);
        assert_eq!(latest.earlier.map(|earlier| earlier.runs), Some(80));
        assert_eq!(
            part_in(&wordy_work(0, 500), Cut::Latest)
                .earlier
                .map(|earlier| earlier.runs),
            Some(0)
        );
    }

    // What a return was sent back for is given as the key its words have in `sent_back.toml` and the values recorded,
    // each under the name of the field that holds it: a recorded block stays `block` where the file's words name the
    // datum or group the cell watches, and a version is the number it has among its datum's versions.
    #[test]
    fn a_return_sent_back_is_given_by_its_key_and_the_values_recorded() {
        let mut records = Records::default();
        for at in [3, 5] {
            records.push_written(Written {
                block: "plan".into(),
                by: Outsider::Person,
                matters: true,
                value: None,
                empty: false,
                said_to: None,
                exchange: None,
                at: Seq(at),
            });
        }
        let given = |unmet: UnmetOf| serde_json::to_value(Unmet::of(&unmet, &records).expect("the reason is given"));
        let value = |name: &str, value: &str| serde_json::json!({ "name": name, "value": value });
        assert_eq!(
            given(UnmetOf::NotATest {
                path: "src/lib.rs".into(),
                from: None,
                agents: None,
            })
            .expect("JSON"),
            serde_json::json!({ "key": "not_a_test", "values": [value("path", "src/lib.rs")] }),
        );
        assert_eq!(
            given(UnmetOf::NotRunBy { block: "plan".into() }).expect("JSON"),
            serde_json::json!({ "key": "not_run_by", "values": [value("block", "plan")] }),
        );
        assert_eq!(
            given(UnmetOf::WrittenOver {
                block: "plan".into(),
                version: Seq(5)
            })
            .expect("JSON"),
            serde_json::json!({ "key": "written_over", "values": [value("block", "plan"), value("version", "2")] }),
        );
        assert_eq!(
            given(UnmetOf::DealtWithNothing).expect("JSON"),
            serde_json::json!({ "key": "dealt_with_nothing", "values": [] }),
        );
    }

    // Acceptance 13: a work on no version kept no stretches as it ended and is decided by no flow, so its bar is drawn
    // from its records alone: a round a model's where it had a try and the tools' where it had none, and what it waited
    // for between them not known (decision a-work-keeps-what-its-time-went-to).
    #[test]
    fn the_bar_of_a_work_on_no_version_is_its_rounds_from_its_records_and_its_waits_not_known() {
        use decide::{Returned, Round, Started};
        use work::Moment;
        use work::sessions::{Ran, RanOn};

        let flow = flow();
        let mut work = Work::default();
        let r = &mut work.records;
        for (run, cell, begun) in [(1, "write", 1), (2, "merge", 3)] {
            r.push_started(Started {
                run: RunId(run),
                cell: cell.into(),
                at: Seq(begun),
                because: Vec::new(),
                basis: BTreeMap::new(),
            });
            r.push_rounds(Round {
                run: RunId(run),
                at: Seq(begun),
            });
            r.push_returned(Returned {
                run: RunId(run),
                at: Seq(begun + 1),
                ended: decide::Ending::CameBack,
                calls_line: None,
                failed: None,
            });
        }
        // The first round ran from 0 to 1 s, the second from 2 s to 3 s, and nothing ran between.
        work.moments = (1..=4)
            .map(|place| Moment {
                from: Seq(place),
                at: Time((place - 1) * 1000),
                launch: None,
                applied: None,
            })
            .collect();
        work.ran.push(Ran {
            at: Seq(1),
            run: RunId(1),
            round: 1,
            attempt: 1,
            on: RanOn {
                program: "claude".to_string(),
                level: "2".to_string(),
                model: "a-model".to_string(),
                effort: None,
                directory: None,
                account: None,
            },
        });
        let stored = Stored::new(&flow.name);
        let on = driver::On::NotKept { end: End::Merged };
        let kept = stored.kept(&flow, &on, &work);
        let all = driver::HeldAll {
            retired: Vec::new(),
            stops: Vec::new(),
            outside: Vec::new(),
            turns: Vec::new(),
        };
        let third = (BAR_CELLS / 3) as usize;
        let drawn = bar_of(kept, &all, Time(10_000)).cells;
        let expected = "m".repeat(third) + &"?".repeat(third) + &"t".repeat(third);
        assert_eq!(drawn, expected);
    }

    // A work on an earlier version of its flow whose moments are out of the order of their times is read whole, though
    // a span is asked for: a reading from the span's start finds where it begins by halving the moments, which needs
    // them in order. Its first round ran from 0 to 2.5 s and its second from 2 s to 3 s, the moment of the second's
    // start coming before the first's end. Fails where such a work is read from the span's start.
    #[test]
    fn a_work_on_an_earlier_version_whose_moments_are_out_of_order_is_read_whole() {
        use decide::{Returned, Round, Started};
        use work::Moment;

        let flow = flow();
        let mut work = Work::default();
        let r = &mut work.records;
        for (run, cell, begun) in [(1, "write", 1), (2, "merge", 3)] {
            r.push_started(Started {
                run: RunId(run),
                cell: cell.into(),
                at: Seq(begun),
                because: Vec::new(),
                basis: BTreeMap::new(),
            });
            r.push_rounds(Round {
                run: RunId(run),
                at: Seq(begun),
            });
            r.push_returned(Returned {
                run: RunId(run),
                at: Seq(begun + 1),
                calls_line: None,
                ended: decide::Ending::CameBack,
                failed: None,
            });
        }
        work.moments = [0, 2500, 2000, 3000]
            .into_iter()
            .zip(1..)
            .map(|(at, place)| Moment {
                from: Seq(place),
                at: Time(at),
                launch: None,
                applied: None,
            })
            .collect();
        let stored = Stored::new(&flow.name);
        let on = earlier(flow::Outline::of(&flow));
        let kept = stored.kept(&flow, &on, &work);
        let tally = tally_of(kept);
        assert!(!tally.ordered());
        let all = driver::HeldAll {
            retired: Vec::new(),
            stops: Vec::new(),
            outside: Vec::new(),
            turns: Vec::new(),
        };
        let lent = Holding::copied(&all);
        let read = |since: Option<Time>| {
            let went = TimeOf::of(kept, &lent, &tally, Time(10_000), since);
            let ran: Vec<Stretch> = went.ran().into_iter().copied().collect();
            (ran, went.from(), went.until())
        };
        let whole = read(None);
        assert_eq!(whole.1, Some(0));
        assert_eq!(read(Some(Time(2200))), whole);
    }

    // A work on an earlier version of its flow whose records' lists are out of the order of their places, its moments in
    // order, is read whole, though a span is asked for: the round of run 1, at places 8 and 9, is listed before run 2's,
    // at 3 and 4, so the first round listed is not the first that began, and halving the lists would miss run 1's.
    // Fails where such a work is read from the span's start: its time would begin at 8 s, not 3 s.
    #[test]
    fn a_work_on_an_earlier_version_whose_lists_are_out_of_order_is_read_whole() {
        use decide::{Returned, Round, Started};
        use work::Moment;

        let flow = flow();
        let mut work = Work {
            moments: (1..=10)
                .map(|place| Moment {
                    from: Seq(place),
                    at: Time(1_000 * place),
                    launch: None,
                    applied: None,
                })
                .collect(),
            ..Work::default()
        };
        let r = &mut work.records;
        for (run, started) in [(1, 1), (2, 2)] {
            r.push_started(Started {
                run: RunId(run),
                cell: "write".into(),
                at: Seq(started),
                because: Vec::new(),
                basis: BTreeMap::new(),
            });
        }
        for (run, began, returned) in [(1, 8), (2, 3)].map(|(run, began)| (run, began, began + 1)) {
            r.push_rounds(Round {
                run: RunId(run),
                at: Seq(began),
            });
            r.push_returned(Returned {
                run: RunId(run),
                at: Seq(returned),
                calls_line: None,
                ended: decide::Ending::CameBack,
                failed: None,
            });
        }
        assert!(!work.records.orderly());
        let stored = Stored::new(&flow.name);
        let on = earlier(flow::Outline::of(&flow));
        let kept = stored.kept(&flow, &on, &work);
        let tally = tally_of(kept);
        let all = driver::HeldAll {
            retired: Vec::new(),
            stops: Vec::new(),
            outside: Vec::new(),
            turns: Vec::new(),
        };
        let lent = Holding::copied(&all);
        let read = |since: Option<Time>| {
            let went = TimeOf::of(kept, &lent, &tally, Time(20_000), since);
            let ran: Vec<Stretch> = went.ran().into_iter().copied().collect();
            (ran, went.from(), went.until())
        };
        let whole = read(None);
        assert_eq!(whole.1, Some(3_000));
        assert_eq!(read(Some(Time(5_000))), whole);
    }

    /// A flow none of whose cells ends a work, as none of a project's architect's does: a writer alone.
    pub(crate) fn endless() -> flow::Compiled {
        let text = r#"
            name = "endless"
            order = ["write"]
            [limits]
            runs = 3
            returns = 2
            calls = 3
            leaves = 3
        "#;
        let parts = [
            ("lines/main.toml", ""),
            ("blocks/request.toml", "from = \"owner\"\n"),
            // What it writes is read by no cell, as an architect's notes are: shown to the owner.
            ("blocks/text.toml", "shown = true\n"),
        ];
        let write = "title = \"Write\"\nkind = \"agent\"\nline = \"main\"\ntask = \"Write.\"\n\
                     watches = [\"request\"]\noutputs = [\"text\"]\n[kinds]\nrequest = \"last_and_latest\"\n";
        compiled(text, &parts, &[("write", write)])
    }

    // The bar of a work whose flow never ends lays out its latest seven days and says where they begin: of a work that
    // ran a round over its first day and one over its thirtieth, the first is not drawn and the last is, and what came
    // before the seven days is not looked at; the same work on a flow that ends lays out its whole thirty days, its first
    // round drawn, and says no beginning. A flow never ends where no cell of it ends a work. Fails where a work that
    // never ends lays its whole life into the bar's cells, or where one that ends loses the start of its time.
    #[test]
    fn the_bar_of_a_work_that_never_ends_lays_out_its_latest_days_and_says_where_they_begin() {
        use decide::{Returned, Round, Started};
        use work::Moment;
        use work::sessions::{Ran, RanOn};

        const DAY: u64 = 24 * 60 * 60 * 1000;
        let mut work = Work::default();
        for (run, begun) in [(1, 1), (2, 3)] {
            let r = &mut work.records;
            r.push_started(Started {
                run: RunId(run),
                cell: "write".into(),
                at: Seq(begun),
                because: Vec::new(),
                basis: BTreeMap::new(),
            });
            r.push_rounds(Round {
                run: RunId(run),
                at: Seq(begun),
            });
            r.push_returned(Returned {
                run: RunId(run),
                at: Seq(begun + 1),
                ended: decide::Ending::CameBack,
                calls_line: None,
                failed: None,
            });
            work.ran.push(Ran {
                at: Seq(begun),
                run: RunId(run),
                round: 1,
                attempt: 1,
                on: RanOn {
                    program: "claude".to_string(),
                    level: "2".to_string(),
                    model: "a-model".to_string(),
                    effort: None,
                    directory: None,
                    account: None,
                },
            });
        }
        // The first round ran over the first day, the second over the thirtieth.
        work.moments = [(1, 0), (2, DAY), (3, 29 * DAY), (4, 30 * DAY)]
            .map(|(place, at)| Moment {
                from: Seq(place),
                at: Time(at),
                launch: None,
                applied: None,
            })
            .to_vec()
            .into();
        let all = driver::HeldAll {
            retired: Vec::new(),
            stops: Vec::new(),
            outside: Vec::new(),
            turns: Vec::new(),
        };
        let on = driver::On::NotKept { end: End::Cancelled };
        let (never, ends) = (endless(), flow());
        assert!(never.flow.never_ends() && !ends.flow.never_ends());
        let stored = Stored::new(&never.name);
        let recent = bar_of(stored.kept(&never, &on, &work), &all, Time(30 * DAY));
        let span = |since: u64, until: u64| Some(BarSpan { since, until });
        assert_eq!(recent.span, span(23 * DAY, 30 * DAY));
        assert_eq!(recent.cells.chars().count(), BAR_CELLS as usize);
        // Of every seven cells about one is a day: the first six days ran nothing, and the last ran a model.
        let day = (BAR_CELLS / 7) as usize;
        assert!(
            recent.cells[..6 * day].chars().all(|cell| cell == '?'),
            "{}",
            recent.cells
        );
        assert!(recent.cells.ends_with(&"m".repeat(day)), "{}", recent.cells);
        let stored = Stored::new(&ends.name);
        let whole = bar_of(stored.kept(&ends, &on, &work), &all, Time(30 * DAY));
        assert_eq!(whole.span, None);
        assert!(whole.cells.starts_with("mmm"), "{}", whole.cells);

        let stored = Stored::new(&never.name);
        let later = bar_of(stored.kept(&never, &on, &work), &all, Time(40 * DAY));
        assert_eq!(later.span, recent.span);
        assert_eq!(later.cells, recent.cells);
    }

    #[test]
    fn an_ended_endless_works_bar_keeps_its_final_seven_days() {
        let day = RECENT_MS / 7;
        let flow = endless();
        let stored = Stored::new(&flow.name);
        let on = driver::On::installed_flow(&flow);
        let mut work = Work::default();
        work.kept_time.push(work::KeptTime {
            at: Seq(1),
            stretches: vec![
                Stretch {
                    from: Time(0),
                    until: Time(29 * day),
                    went: Went::Model,
                },
                Stretch {
                    from: Time(29 * day),
                    until: Time(30 * day),
                    went: Went::Paused,
                },
            ],
            turn: None,
            separated: true,
        });
        let all = driver::HeldAll {
            retired: Vec::new(),
            stops: Vec::new(),
            outside: Vec::new(),
            turns: Vec::new(),
        };
        let at_end = bar_of(stored.kept(&flow, &on, &work), &all, Time(30 * day));
        assert_eq!(
            at_end.span,
            Some(BarSpan {
                since: 23 * day,
                until: 30 * day
            })
        );
        assert!(
            at_end.cells.contains('m') && at_end.cells.contains('p'),
            "{}",
            at_end.cells
        );
        let later = bar_of(stored.kept(&flow, &on, &work), &all, Time(40 * day));
        assert_eq!(later.span, at_end.span);
        assert_eq!(later.cells, at_end.cells);
    }

    // The bar of a work that never ends going on, its waits decided on the flow installed as the page draws a live
    // architect's: its writer's round fails a day in, the owner lets it on twenty-two days in, and the round that begins
    // then runs across the edge of the latest seven days, fails, waits on the owner two days, and runs once more, failing
    // again. The span begins with the round across its edge and ends now, what the work waited on the owner for is drawn
    // between, the retired pause of everything that held it before the span is not, and the wait on the owner after the
    // last round, which it waits in now, is drawn up to now. Fails where a live architect's bar lays out more than its
    // latest days, draws a wait from before them, or hides what it waits for now after its last round.
    #[test]
    fn the_bar_of_a_work_that_never_ends_going_on_begins_with_a_round_across_its_edge() {
        use decide::run::Failure;
        use engine::{Effect, Event, Gate};

        const DAY: u64 = 24 * 60 * 60 * 1000;
        let flow = endless();
        let mut work = Work::default();
        let round = |effects: &[Effect]| {
            effects.iter().find_map(|effect| match effect {
                Effect::Round { run, .. } => Some(*run),
                _ => None,
            })
        };
        let failed = |run| Event::Failed {
            run,
            why: "it broke".to_string(),
            failure: Failure::Other,
            resets: None,
            hindrance: None,
            spent: work::Spent::NOTHING,
            stopped_after_ms: None,
        };
        let wrote = Event::Wrote {
            block: "request".into(),
            by: Outsider::Person,
            content: "Keep the items.".to_string(),
            matters: true,
            value: None,
        };
        let effects = engine::handle(&flow, &mut work, Time(0).into(), wrote).expect("the request is taken");
        let run = round(&effects).expect("the writer's round begins");
        engine::handle(&flow, &mut work, Time(DAY).into(), failed(run)).expect("the round fails");
        let free = decide::Room::FREE;
        let let_on = |work: &mut Work, at: u64| {
            engine::handle_held(&flow, work, Time(at).into(), Event::Resumed, free, Gate::Agents)
                .expect("it is let on");
            let effects = engine::handle_held(&flow, work, Time(at).into(), Event::Look, free, Gate::Open)
                .expect("it is looked at");
            round(&effects).expect("the round begins again")
        };
        let run = let_on(&mut work, 22 * DAY);
        engine::handle(&flow, &mut work, Time(24 * DAY).into(), failed(run)).expect("the round fails");
        let run = let_on(&mut work, 26 * DAY);
        engine::handle(&flow, &mut work, Time(27 * DAY).into(), failed(run)).expect("the round fails");
        let all = driver::HeldAll {
            retired: vec![driver::Span {
                from: Time(2 * DAY),
                until: Some(Time(20 * DAY)),
            }],
            stops: Vec::new(),
            outside: Vec::new(),
            turns: Vec::new(),
        };
        let stored = Stored::new(&flow.name);
        let on = driver::On::installed_flow(&flow);
        let drawn = bar_of(stored.kept(&flow, &on, &work), &all, Time(30 * DAY));
        assert_eq!(
            drawn.span,
            Some(BarSpan {
                since: 23 * DAY,
                until: 30 * DAY
            })
        );
        let day = (BAR_CELLS / 7) as usize;
        let cells = &drawn.cells;
        assert!(
            cells[..day].chars().all(|cell| cell == 'm'),
            "the round across the edge: {cells}"
        );
        assert!(
            cells[day + 2..3 * day].chars().all(|cell| cell == 'o'),
            "the wait on the owner: {cells}"
        );
        assert!(
            cells[3 * day + 2..4 * day].chars().all(|cell| cell == 'm'),
            "the last round: {cells}"
        );
        assert!(
            cells[4 * day + 3..].chars().all(|cell| cell == 'o'),
            "the wait on the owner now: {cells}"
        );
        assert!(!cells.contains('p'), "the pause before the span: {cells}");
    }

    /// A flow that never ends, whose writer a source outside the work runs, as the architect's is run by the talks and
    /// what happened: a writer alone, which runs on each new version of `main` and writes the text no cell reads.
    fn listening() -> flow::Compiled {
        let text = r#"
            name = "listening"
            order = ["write"]
            [limits]
            runs = 3
            returns = 2
            calls = 3
            leaves = 3
        "#;
        let parts = [
            ("lines/main.toml", ""),
            ("blocks/main.toml", "from = \"main\"\n"),
            ("blocks/text.toml", "shown = true\n"),
        ];
        let write = "title = \"Write\"\nkind = \"agent\"\nline = \"main\"\ntask = \"Write.\"\n\
                     watches = [\"main\"]\noutputs = [\"text\"]\n[kinds]\nmain = \"last_and_latest\"\n";
        compiled(text, &parts, &[("write", write)])
    }

    // The bar of a work that never ends going on, idle at its end: a source outside the work runs its writer, the round
    // hands in its text a day later, and nothing new runs it in the four days since. The bar lays out the work's five
    // days, to now: the round is the model's, and the idle stretch after it, in which the work waits for no one, is
    // nothing, as the page says such a work is Idle. Fails where an idle work is drawn as waiting on someone after its
    // last round.
    #[test]
    fn the_idle_end_of_a_work_that_never_ends_is_nothing() {
        use engine::{Came, Effect, Event};

        const DAY: u64 = 24 * 60 * 60 * 1000;
        let flow = listening();
        assert!(flow.flow.never_ends());
        let mut work = Work::default();
        let head = Event::Wrote {
            block: "main".into(),
            by: Outsider::Outside,
            content: "Main is at 1.".to_string(),
            matters: true,
            value: None,
        };
        let effects = engine::handle(&flow, &mut work, Time(30 * DAY).into(), head).expect("the head is taken");
        let run = (effects.iter())
            .find_map(|effect| match effect {
                Effect::Round { run, .. } => Some(*run),
                _ => None,
            })
            .expect("the writer's round begins");
        let text = work::Handed {
            block: "text".into(),
            content: "The items stand.".to_string(),
            matters: true,
            value: None,
        };
        let came = Event::Returned {
            run,
            came: Came::hands_in(vec![text]),
            spent: work::Spent::NOTHING,
        };
        engine::handle(&flow, &mut work, Time(31 * DAY).into(), came).expect("the round hands in its text");
        assert!(
            matches!(decide::decide(&flow.flow, &work.records), Decision::Wait { ref on, .. }
                if on.iter().all(|waited| matches!(waited, decide::Waited::New { .. }))),
            "the work is idle at its last cell"
        );
        let all = driver::HeldAll {
            retired: Vec::new(),
            stops: Vec::new(),
            outside: Vec::new(),
            turns: Vec::new(),
        };
        let stored = Stored::new(&flow.name);
        let on = driver::On::installed_flow(&flow);
        let drawn = bar_of(stored.kept(&flow, &on, &work), &all, Time(35 * DAY));
        // The work's time is shorter than the latest seven days: the bar lays it out whole, from its first round to now.
        assert_eq!(drawn.span, None);
        // Of every five cells about one is a day: 19.2 cells for the round.
        let day = (BAR_CELLS / 5) as usize;
        let cells = &drawn.cells;
        assert_eq!(cells.chars().count(), BAR_CELLS as usize);
        assert!(cells[..day].chars().all(|cell| cell == 'm'), "the round: {cells}");
        assert!(
            cells[day + 1..].chars().all(|cell| cell == '.'),
            "the idle end: {cells}"
        );
    }

    /// A work on an earlier version of the asking writer ([`asking`]) whose writer is on the line `writing`, the flow
    /// installed since being the plain writer ([`flow`]), which has no questions or words of the writer's and puts it
    /// on the line `main`: the writer's round, in which the owner speaks to it, and the question its return asks,
    /// written as the writer's questions.
    fn asked_on_an_earlier_version() -> (flow::Compiled, driver::On, Work) {
        use decide::{Questioned, Returned, Round, Started};
        use work::Moment;

        let mut outline = flow::Outline::of(&asking());
        let write = (outline.cells.iter_mut())
            .find(|c| c.id.as_str() == "write")
            .expect("the writer");
        write.line = Some("writing".to_string());
        let mut work = Work::default();
        let r = &mut work.records;
        let wrote = |block: &str, by: Outsider, at: u64| Written {
            block: block.into(),
            by,
            matters: true,
            value: None,
            empty: false,
            said_to: None,
            exchange: None,
            at: Seq(at),
        };
        let run = RunId(1);
        r.push_written(wrote("request", Outsider::Person, 1));
        r.push_started(Started {
            run,
            cell: "write".into(),
            at: Seq(2),
            because: Vec::new(),
            basis: BTreeMap::new(),
        });
        r.push_rounds(Round { run, at: Seq(3) });
        r.push_written(wrote("write_words", Outsider::Outside, 4));
        r.push_returned(Returned {
            run,
            at: Seq(5),
            ended: decide::Ending::CameBack,
            calls_line: None,
            failed: None,
        });
        r.push_questions(Questioned {
            name: "which".to_string(),
            cell: "write".into(),
            run,
            engine: false,
            waits: true,
            withdrawn: false,
            at: Seq(6),
        });
        r.push_written(wrote("write_questions", Outsider::Outside, 7));
        work.given.insert((run, 1), GivenOf::Task);
        keeps_question(&mut work, 1, "which");
        work.spent.insert((run, 1), work::Spent::NOTHING);
        work.moments.push(Moment {
            from: Seq(1),
            at: Time(0),
            launch: None,
            applied: None,
        });
        // The owner said the words, as the driver keeps it.
        work.acted.insert(Seq(1), work::Acted::by(work::Actor::Owner));
        (flow(), earlier(outline), work)
    }

    // The three tests below read a work on an earlier version as that version has it, not as the flow installed since,
    // which has none of what each reads, so that a page reading the flow installed fails each. Milliseconds, as each
    // test of this module: what each catches is one reading of the page, which no route test reaches.

    // The question the writer's return asked is numbered as the version names the writer's questions.
    #[test]
    fn a_work_on_an_earlier_version_numbers_its_questions_as_that_version_names_them() {
        let (installed, on, work) = asked_on_an_earlier_version();
        let stored = Stored::new("asking");
        let kept = stored.kept(&installed, &on, &work);
        let numbered: Vec<_> = (QuestionPage::all(&kept).expect("the questions are read").into_iter())
            .map(|q| (q.name, q.version))
            .collect();
        assert_eq!(numbered, [("which".to_string(), Some(1))]);
    }

    // The owner's words to the writer are named as the owner's, and its questions as the run's that asked them, as the
    // version says where each comes from.
    #[test]
    fn a_work_on_an_earlier_version_names_who_wrote_each_version_as_that_version_says_where_it_comes_from() {
        let (installed, on, work) = asked_on_an_earlier_version();
        let stored = Stored::new("asking");
        let kept = stored.kept(&installed, &on, &work);
        let versions = decide::versions(&work.records);
        let named = |block: &str, at: u64| {
            let version = (versions[&BlockId::from(block)].iter())
                .find(|v| v.at == Seq(at))
                .expect("the version is read");
            let writer = writer_of(kept, &BlockId::from(block), version).expect("its writer is named");
            serde_json::to_value(writer).expect("the writer is given as JSON")
        };
        assert_eq!(named("write_words", 4), serde_json::json!({ "kind": "owner" }));
        assert_eq!(
            named("write_questions", 7),
            serde_json::json!({ "kind": "run", "run": 1, "cell": "write" })
        );
    }

    // The writer's round runs in a session of the line the version puts the writer on.
    #[test]
    fn a_work_on_an_earlier_version_puts_its_rounds_on_the_lines_that_version_puts_their_cells_on() {
        let (installed, on, work) = asked_on_an_earlier_version();
        let stored = Stored::new("asking");
        let kept = stored.kept(&installed, &on, &work);
        let tally = tally_of(kept);
        let mut runs = runs(kept, &tally).expect("the runs are read");
        in_detail(kept, &tally, &mut runs, &[], &driver::judged::Judged::default())
            .expect("the rounds are read in detail");
        let lines: Vec<_> = (runs.iter().flat_map(|run| &run.rounds))
            .map(|round| round.session.as_ref().map(|s| s.line.as_str()))
            .collect();
        assert_eq!(lines, [Some("writing")]);
    }

    /// A work whose writer ran on the line `old` on the version the work was first on, and runs on `main` on the version it
    /// is on now, put on at place 5, with the version it was first on. The owner began a session of `old` at place 1 and
    /// one of `main` at place 3; run 1's first round, before the move, began at place 2, its second at 7, and run 2's
    /// first at 8.
    fn moved_writer() -> (flow::Compiled, Work, [Arc<flow::Outline>; 1]) {
        use decide::{Returned, Round, Started};
        use work::Moment;

        let flow = flow();
        let mut work = Work {
            flows: [(0, "first"), (5, "now")]
                .into_iter()
                .map(|(at, version)| work::OnFlow {
                    at: Seq(at),
                    version: Some(version.to_string()),
                })
                .collect(),
            ..Work::default()
        };
        let started = |run: u64, at: u64| Started {
            run: RunId(run),
            cell: "write".into(),
            at: Seq(at),
            because: Vec::new(),
            basis: BTreeMap::new(),
        };
        work.records.extend_started([started(1, 1), started(2, 6)]);
        work.records
            .extend_rounds([(1, 2), (1, 7), (2, 8)].into_iter().map(|(run, at)| Round {
                run: RunId(run),
                at: Seq(at),
            }));
        work.records.push_returned(Returned {
            run: RunId(1),
            at: Seq(4),
            ended: decide::Ending::CameBack,
            calls_line: None,
            failed: None,
        });
        work.spent.insert((RunId(1), 1), work::Spent::NOTHING);
        for (run, number, given) in [
            (1, 1, GivenOf::Task),
            (1, 2, GivenOf::SentBack(Vec::new())),
            (2, 1, GivenOf::Task),
        ] {
            work.given.insert((RunId(run), number), given);
        }
        work.moments.push(Moment {
            from: Seq(0),
            at: Time(0),
            launch: None,
            applied: None,
        });
        for (at, line) in [(1, "old"), (3, "main")] {
            work.sessions.push(work::Session {
                at: Seq(at),
                line: line.to_string(),
                why: Why::Owner,
            });
        }
        let mut earlier = flow::Outline::of(&flow);
        for cell in (earlier.cells.iter_mut()).filter(|cell| cell.id.as_str() == "write") {
            cell.line = Some("old".to_string());
        }
        (flow, work, [Arc::new(earlier)])
    }

    // A version that moves a cell to another line moves none of the rounds that ran before it: the first round of run 1,
    // before the move, is in `old`'s session the owner began at place 1; its second and the first of run 2 are in
    // `main`'s, begun at place 3. Fails where a round's session is read on the line the version the work is on now gives
    // the run's cell, which puts the first round on `main`.
    #[test]
    fn a_rounds_session_is_on_the_line_of_its_version_as_the_round_began() {
        let (flow, work, passed) = moved_writer();
        let stored = Stored::new(&flow.name);
        let on = driver::On::installed_flow(&flow);
        let kept = driver::Kept {
            passed: &passed,
            ..stored.kept(&flow, &on, &work)
        };
        let tally = tally_of(kept);
        let mut read = runs(kept, &tally).expect("the runs are read");
        in_detail(kept, &tally, &mut read, &[], &driver::judged::Judged::default())
            .expect("the rounds are read in detail");
        let sessions: Vec<_> = (read.iter().flat_map(|run| &run.rounds))
            .map(|round| round.session.as_ref().map(|s| (s.line.as_str(), s.number)))
            .collect();
        assert_eq!(sessions, [Some(("old", 1)), Some(("main", 1)), Some(("main", 1))]);
    }

    // The sessions a run began are those of every line its rounds ran in, as the version of each round puts them: run 1
    // began the `old` session at place 1, as its first round came after it, and the `main` session at place 3, by its
    // second round; run 2 began none. Fails where they are read on the line the version the work is on now gives the
    // run's cell, which loses the `old` session.
    #[test]
    fn the_sessions_a_run_began_are_those_of_the_lines_its_rounds_ran_in() {
        let (flow, work, passed) = moved_writer();
        let stored = Stored::new(&flow.name);
        let on = driver::On::installed_flow(&flow);
        let kept = driver::Kept {
            passed: &passed,
            ..stored.kept(&flow, &on, &work)
        };
        let tally = tally_of(kept);
        let began = |run: usize| -> Vec<(u64, String)> {
            let started = &work.records.started[run];
            (begun_by(kept, &tally, started)
                .expect("the sessions are read")
                .into_iter())
            .filter_map(|step| match step {
                Step::Session { at, line, .. } => Some((at, line)),
                _ => None,
            })
            .collect()
        };
        assert_eq!(began(0), [(1, "old".to_string()), (3, "main".to_string())]);
        assert_eq!(began(1), Vec::<(u64, String)>::new());
    }

    // Whether a work only delivers is as the version it is on has it, and a work on none kept is taken as one of its
    // own: the flow installed here only delivers, so that a reading of it fails both a work on an earlier version
    // with a writer and one on none kept. Milliseconds.
    #[test]
    fn a_work_delivers_as_the_version_it_is_on_has_it_and_one_on_none_kept_is_its_own() {
        let installed = repo_flows::deliver();
        let work = Work::default();
        let stored = Stored::new(&installed.name);
        let of = |on: &driver::On| delivers(stored.kept(&installed, on, &work));
        assert!(of(&driver::On::installed_flow(&installed)));
        assert!(!of(&earlier(flow::Outline::of(&flow()))));
        assert!(!of(&driver::On::NotKept { end: End::Merged }));
    }

    // Whether a work's flow says its items stand at a root is as the version it is on has it, and a work on none kept
    // stands at none, no flow having said so then: the flow installed here says so, so that a reading of it fails both
    // a work on an earlier version that does not say so and one on none kept. Fails where the page reads the root from
    // the flow installed, or from a flow having no agent's cell. Milliseconds.
    #[test]
    fn a_work_stands_at_a_root_as_the_version_it_is_on_says_and_one_on_none_kept_at_none() {
        let installed = repo_flows::home();
        let work = Work::default();
        let stored = Stored::new(&installed.name);
        let of = |on: &driver::On| root(stored.kept(&installed, on, &work));
        assert!(of(&driver::On::installed_flow(&installed)));
        assert!(!of(&earlier(flow::Outline::of(&repo_flows::deliver()))));
        assert!(!of(&driver::On::NotKept { end: End::Merged }));
    }

    // What a round, a ping or a fork took is told in the kinds its record tells. Tokens a record does not tell apart
    // are counted as neither sent fresh nor written to the cache; one that says it wrote more to the cache than it
    // sent and did not read from it is refused, and not shown as nothing.
    #[test]
    fn a_record_tells_the_cache_written_from_the_sent_fresh_only_where_it_says_and_a_wrong_one_is_refused() {
        let took = |uncached_tokens, cache_written_tokens| work::Spent {
            took: work::Took {
                usd_micros: 7,
                uncached_tokens,
                cache_written_tokens,
                cached_tokens: 100,
                output_tokens: 3,
                ..work::Took::NOTHING
            },
            ..work::Spent::NOTHING
        };
        let told = |spent: Spent| {
            (
                spent.input_tokens,
                spent.cache_written_tokens,
                spent.unsplit_tokens,
                spent.cached_tokens,
                spent.output_tokens,
            )
        };
        let apart = Spent::of(&took(5_100, Some(5_000)), 40).expect("the record is sound");
        assert_eq!(told(apart), (100, 5_000, 0, 100, 3));
        assert_eq!((apart.usd_micros, apart.working_ms, apart.rounds), (7, 40, 1));
        let not_apart = Spent::of(&took(5_100, None), 0).expect("the record is sound");
        assert_eq!(told(not_apart), (0, 0, 5_100, 100, 3), "in neither of the two");
        // Every token it sent and did not read from the cache was written to it.
        let all_written = Spent::of(&took(5_000, Some(5_000)), 0).expect("the record is sound");
        assert_eq!(told(all_written), (0, 5_000, 0, 100, 3));
        assert_eq!(
            Spent::of(&took(5_000, Some(5_001)), 0),
            Err(Broken(
                "a record says 5001 tokens were written to the cache of the 5000 sent and not read from it".to_string()
            ))
        );
    }

    // What a work spent beside its rounds is told by kind, each call counted as a round, and by when it ended: a ping and
    // a fork that ended at different times. Microseconds.
    #[test]
    fn what_a_work_spent_beside_its_rounds_is_told_by_kind_and_by_when_each_call_ended() {
        let mut work = Work::default();
        for (from, at) in [(1, 1_000), (10, 5_000)] {
            work.moments.push(work::Moment {
                from: decide::Seq(from),
                at: Time(at),
                launch: None,
                applied: None,
            });
        }
        work.pinged.push(work::Pinged {
            at: decide::Seq(2),
            line: "engineer".to_string(),
            session: 0,
            // Kept before the tokens written to the cache were kept apart: its 5 are sent fresh or written, not told.
            spent: work::Spent {
                took: work::Took {
                    usd_micros: 20_000,
                    uncached_tokens: 5,
                    cache_written_tokens: None,
                    cached_tokens: 100,
                    output_tokens: 1,
                    ..work::Took::NOTHING
                },
                ..work::Spent::NOTHING
            },
            failed: None,
            on: None,
        });
        work.forked.push(work::Forked {
            payer: None,
            reading: None,
            at: decide::Seq(11),
            run: decide::RunId(1),
            round: 1,
            took: work::Took {
                usd_micros: 300_000,
                unpriced: false,
                uncounted: false,
                uncached_tokens: 120,
                cache_written_tokens: Some(100),
                cache_written_long_tokens: None,
                cached_tokens: 18_100,
                output_tokens: 30,
            },
            on: None,
        });
        let each =
            |usd_micros, (input_tokens, cache_written_tokens, unsplit_tokens), cached_tokens, output_tokens| Spent {
                usd_micros,
                unpriced: 0,
                uncounted: 0,
                input_tokens,
                cache_written_tokens,
                unsplit_tokens,
                cached_tokens,
                output_tokens,
                working_ms: 0,
                rounds: 1,
            };
        let all = spent_beside_rounds(&work, &|_| true).expect("the records are sound");
        assert_eq!(
            all.pinged,
            each(20_000, (0, 0, 5), 100, 1),
            "a ping not told apart counts in neither"
        );
        assert_eq!(all.forked, each(300_000, (20, 100, 0), 18_100, 30));
        assert_eq!((all.all().usd_micros, all.all().rounds), (320_000, 2));
        assert_eq!(
            (
                all.all().input_tokens,
                all.all().cache_written_tokens,
                all.all().unsplit_tokens
            ),
            (20, 100, 5),
            "the tokens of the two are told apart as far as the records tell them"
        );
        let early = spent_beside_rounds(&work, &|at| at < 2_000).expect("the records are sound");
        assert_eq!(
            (early.pinged.rounds, early.forked.rounds),
            (1, 0),
            "only the ping had ended"
        );
        let kinds: Vec<work::BesideKind> = beside_rounds(&work, &|_| true)
            .expect("the records are sound")
            .into_iter()
            .map(|(_, kind, _)| kind)
            .collect();
        assert_eq!(kinds, [work::BesideKind::Ping, work::BesideKind::Fork]);
    }

    // The bar of a work going on is the one it keeps as it ends (decision a-work-keeps-what-its-time-went-to): drawn
    // live and from kept stretches, cells that mostly waited use the same sample times. Seven times the writer's round
    // fails, and the owner lets the work on while
    // the agents' wait holds its round back, and the retired pause of everything held it a while within that wait, each a
    // little longer than the last, so that the waits begin and end within cells. Milliseconds; the one test that the two drawings agree.
    #[test]
    fn the_bar_of_a_work_going_on_is_the_one_it_keeps_as_it_ends() {
        use decide::run::Failure;
        use engine::{Effect, Event, Gate};

        let flow = flow();
        let mut work = Work::default();
        let wrote = Event::Wrote {
            block: "request".into(),
            by: Outsider::Person,
            content: "Greet.".to_string(),
            matters: true,
            value: None,
        };
        let round = |effects: &[Effect]| {
            effects.iter().find_map(|effect| match effect {
                Effect::Round { run, .. } => Some(*run),
                _ => None,
            })
        };
        let effects = engine::handle(&flow, &mut work, Time(0).into(), wrote).expect("the request is taken");
        let mut run = round(&effects).expect("the writer's round begins");
        let mut retired = Vec::new();
        let mut t = 0;
        for i in 0..7_u64 {
            t += 700 + 130 * i;
            let failed = Event::Failed {
                run,
                why: "it broke".to_string(),
                failure: Failure::Other,
                resets: None,
                hindrance: None,
                spent: work::Spent::NOTHING,
                stopped_after_ms: None,
            };
            engine::handle(&flow, &mut work, Time(t).into(), failed).expect("the round fails");
            t += 400 + 90 * i;
            let free = decide::Room::FREE;
            engine::handle_held(&flow, &mut work, Time(t).into(), Event::Resumed, free, Gate::Agents)
                .expect("it is let on");
            retired.push(driver::Span {
                from: Time(t + 150),
                until: Some(Time(t + 350 + 50 * i)),
            });
            t += 600 + 70 * i;
            let effects = engine::handle_held(&flow, &mut work, Time(t).into(), Event::Look, free, Gate::Open)
                .expect("it is looked at");
            run = round(&effects).expect("the round begins again");
        }
        let now = Time(t + 500);
        let all = driver::HeldAll {
            retired,
            stops: Vec::new(),
            outside: Vec::new(),
            turns: Vec::new(),
        };
        let stored = Stored::new(&flow.name);
        let on = driver::On::installed_flow(&flow);
        let live = bar_of(stored.kept(&flow, &on, &work), &all, now).cells;
        let stretches = driver::time::stretches(
            &stored.kept(&flow, &on, &work),
            &all.retired,
            &all.stops,
            &[],
            Vec::new(),
            now,
        );
        let mut ended = work.clone();
        ended.kept_time.push(work::KeptTime {
            at: work.tick(),
            stretches,
            turn: Some(Vec::new()),
            separated: true,
        });
        assert_eq!(live, bar_of(stored.kept(&flow, &on, &ended), &all, now).cells);
        for went in ['m', 'o', 'p', 's'] {
            assert!(live.contains(went), "{live}");
        }
    }

    // The bar begins where the work first came to run, and draws each wait on the outside by its cause, live and as
    // kept alike (principle state-from-records): the work was added outside the running scope, a request was written at
    // 1000, the owner opened its item at 3000 while the agents' wait held its round back, and its round began at 9000
    // and ended at 12_000. A usage limit held the agents' rounds from 4000 to 6000 and no network from 7000 to 8000;
    // between, the work waited for a slot. Fails where the bar begins at the round, or the time the item stood outside
    // the scope is drawn, or a cause is drawn as another or as a slot, or the live bar and the kept differ.
    #[test]
    fn the_bar_begins_where_the_work_first_came_to_run_and_draws_each_wait_on_the_outside_by_its_cause() {
        use decide::run::Failure;
        use engine::{Effect, Event, Gate};

        let flow = scoped_flow();
        let mut work = Work::default();
        let free = decide::Room::FREE;
        let out = running_written(driver::OUT);
        engine::handle_held(&flow, &mut work, Time(0).into(), out, free, Gate::Open).expect("it is added out of scope");
        let wrote = Event::Wrote {
            block: "request".into(),
            by: Outsider::Person,
            content: "Greet.".to_string(),
            matters: true,
            value: None,
        };
        engine::handle_held(&flow, &mut work, Time(1000).into(), wrote, free, Gate::Open)
            .expect("the request is taken");
        let opened = running_written(driver::RUNNING_NOW);
        engine::handle_held(&flow, &mut work, Time(3000).into(), opened, free, Gate::Agents)
            .expect("its item is opened");
        let effects = engine::handle_held(&flow, &mut work, Time(9000).into(), Event::Look, free, Gate::Open)
            .expect("it is looked at");
        let run = effects
            .iter()
            .find_map(|effect| match effect {
                Effect::Round { run, .. } => Some(*run),
                _ => None,
            })
            .expect("the writer's round begins");
        let failed = Event::Failed {
            run,
            why: "it broke".to_string(),
            failure: Failure::Other,
            resets: None,
            hindrance: None,
            spent: work::Spent::NOTHING,
            stopped_after_ms: None,
        };
        engine::handle(&flow, &mut work, Time(12_000).into(), failed).expect("the round fails");
        let span = |from: u64, until: u64, failure, account: Option<&str>| driver::OutsideSpan {
            service: driver::Service::Agents,
            account: account.map(str::to_owned),
            from: Time(from),
            until: Some(Time(until)),
            failures: vec![driver::OutsideFailure {
                time: Time(from),
                failure,
                why: "why".to_string(),
                tried: Time(from),
            }],
        };
        let all = driver::HeldAll {
            retired: Vec::new(),
            stops: Vec::new(),
            outside: vec![
                span(7000, 8000, Failure::Offline, None),
                span(4000, 6000, Failure::UsageLimit, Some("first")),
            ],
            turns: Vec::new(),
        };
        let stored = Stored::new(&flow.name);
        let on = driver::On::installed_flow(&flow);
        let now = Time(12_000);
        let accounts = driver::Accounts::new(
            vec![store::AccountRecord {
                name: "first".into(),
                what: store::AccountAct::Taken,
                kind: None,
                program: None,
                at: Time(0),
                taker: store::AccountTaker::Owner,
                left_resets: None,
                left_ceiling: None,
            }],
            &["claude"],
        );
        let kept = Kept {
            accounts: Some(&accounts),
            ..stored.kept(&flow, &on, &work)
        };
        let live = bar_of(kept, &all, now).cells;
        let shape = |bar: &str| {
            let mut cells: Vec<char> = bar.chars().collect();
            cells.dedup();
            cells.into_iter().collect::<String>()
        };
        assert_eq!(live.chars().count(), 96, "{live}");
        assert_eq!(shape(&live), "slsnsm", "{live}");
        let stretches = driver::time::stretches(&kept, &[], &[], &all.outside, Vec::new(), now);
        let mut ended = work.clone();
        ended.kept_time.push(work::KeptTime {
            at: work.tick(),
            stretches,
            turn: Some(Vec::new()),
            separated: true,
        });
        assert_eq!(live, bar_of(stored.kept(&flow, &on, &ended), &all, now).cells);
    }

    // The first cell covers 100 ms. It tests an earlier wait on a tie, a longer late wait even with overlapping
    // activity, and exactly half busy time.
    #[test]
    fn a_short_round_in_the_middle_of_a_bar_cell_does_not_hide_the_wait() {
        let flow = flow();
        let mut work = Work::default();
        let stretch = |from, until, went| Stretch {
            from: Time(from),
            until: Time(until),
            went,
        };
        let on = driver::On::NotKept { end: End::Merged };
        let stored = Stored::new(&flow.name);
        for (mut stretches, first) in [
            (vec![stretch(40, 60, Went::Model)], 's'),
            (vec![stretch(30, 55, Went::Model), stretch(40, 65, Went::Tools)], 'n'),
            (vec![stretch(25, 75, Went::Model)], 'm'),
        ] {
            stretches.extend([
                stretch(0, stretches[0].from.0, Went::Slot),
                stretch(
                    stretches.last().expect("there is a busy stretch").until.0,
                    100,
                    Went::Offline,
                ),
                stretch(100, 9_600, Went::Model),
            ]);
            work.kept_time.clear();
            work.kept_time.push(work::KeptTime {
                at: Seq(1),
                stretches,
                turn: None,
                separated: true,
            });
            let bar = bar_of(stored.kept(&flow, &on, &work), &driver::HeldAll::default(), Time(9_600));
            assert_eq!(bar.cells, format!("{first}{}", "m".repeat(95)));
        }
    }

    // Each kind of what a stretch of a work's time went to has a character of its own in the bar, but a pause and a stop
    // of the engine, which the bar draws alike. Fails where two kinds share a character.
    #[test]
    fn each_wait_the_bar_tells_apart_has_a_character_of_its_own() {
        let drawn = [
            (Went::Model, 'm'),
            (Went::Tools, 't'),
            (Went::Owner, 'o'),
            (Went::Paused, 'p'),
            (Went::Stopping, 'p'),
            (Went::Items, 'w'),
            (Went::Turn, 'q'),
            (Went::Slot, 's'),
            (Went::UsageLimit, 'l'),
            (Went::Offline, 'n'),
            (Went::Unavailable, 'u'),
            (Went::HostLimit, 'g'),
            (Went::HostFault, 'f'),
            (Went::NoRunner, 'r'),
            (Went::Other, '.'),
        ];
        for (went, character) in drawn {
            assert_eq!(mark(went), character, "{went:?}");
        }
        let mut distinct: Vec<char> = drawn.iter().map(|(_, c)| *c).collect();
        distinct.sort();
        distinct.dedup();
        assert_eq!(distinct.len(), drawn.len() - 1, "only the pause and the stop share one");
    }

    // The engine's wait before a round the host only kept from running for now says what kept it, which the record of
    // the round holds beside its kind; the wait before a round that failed in passing says none; and the wait among its
    // run's calls, read from the run's own returns, says what the wait read by itself from every return says.
    #[test]
    fn the_wait_before_a_round_the_host_kept_from_running_says_what_kept_it_and_one_in_passing_says_none() {
        use decide::run::Failure;
        use decide::{Hindrance, Retry};
        use engine::{Effect, Event};

        let flow = flow_with("");
        let mut work = Work::default();
        let wrote = Event::Wrote {
            block: "request".into(),
            by: Outsider::Person,
            content: "Greet.".to_string(),
            matters: true,
            value: None,
        };
        let effects = engine::handle(&flow, &mut work, Time(0).into(), wrote).expect("the request is taken");
        let run = effects
            .iter()
            .find_map(|effect| match effect {
                Effect::Round { run, .. } => Some(*run),
                _ => None,
            })
            .expect("the writer's round begins");
        let limit = Hindrance {
            obstacle: decide::Obstacle::Limit,
            retry: Some(Retry::In(60)),
        };
        let mut first = None;
        for (n, (failure, hindrance, expected)) in [
            (Failure::Held, Some(limit), Some(Obstacle::Limit)),
            (Failure::Passing, None, None),
        ]
        .into_iter()
        .enumerate()
        {
            let failed = Event::Failed {
                run,
                why: "it broke".to_string(),
                failure,
                resets: None,
                hindrance,
                spent: work::Spent::NOTHING,
                stopped_after_ms: None,
            };
            let at = Time(1_000 * (n as u64 + 1));
            let effects = engine::handle(&flow, &mut work, at.into(), failed).expect("the round fails");
            let wait = effects
                .iter()
                .find_map(|effect| match effect {
                    Effect::Halt {
                        halt: call,
                        what: work::Halt::Wait { .. },
                        ..
                    } => Some(*call),
                    _ => None,
                })
                .expect("the engine waits before the round is tried again");
            if n == 0 {
                first = Some(wait);
            }
            assert!(work.records.halted_of(wait).is_some());
            let alone = halt_of(&work, wait, || {
                let read = decide::entries_read();
                let obstacle = wait_obstacle(&work, wait);
                // One halt, one return at the boundary and one round result.
                let read = decide::entries_read() - read;
                assert!(read <= 3, "the obstacle lookup read {read} entries on wait {}", n + 1);
                obstacle
            });
            match &alone {
                Ok(Halt::Wait { failed, obstacle, .. }) => assert_eq!((*failed, *obstacle), (1, expected)),
                other => panic!("not the engine's wait: {other:?}"),
            }
            let stored = Stored::new(&flow.name);
            let on = driver::On::installed_flow(&flow);
            let kept = stored.kept(&flow, &on, &work);
            let read = runs(kept, &tally_of(kept)).expect("the runs are read");
            let among = (read.iter().flat_map(|run| &run.halts))
                .find(|row| row.halt == wait.0)
                .expect("the wait is among its run's calls");
            assert_eq!(Ok(&among.what), alone.as_ref());
            let over = Event::Done {
                halt: wait,
                result: String::new(),
            };
            engine::handle(&flow, &mut work, Time(at.0 + 1_000_000).into(), over).expect("the wait is over");
        }
        work.records.change_in_place(|lists| lists.returned.reverse());
        assert_eq!(
            wait_obstacle(&work, first.expect("the first wait")).map(|(obstacle, _)| obstacle),
            Some(Obstacle::Limit)
        );
    }

    // The bar draws the wait for the turn to check and merge, `q`, where another work of the work's project held the
    // turn while the work would have begun a round of a cell that takes it, and draws it alike live and from what the
    // work kept as it ended; where none held it, the same time is `s`, the work waiting for a slot. The work is paused
    // from 1000 to 3000, let on then, and begins its round at 6000. Milliseconds.
    #[test]
    fn the_bar_draws_the_wait_for_the_turn_live_and_as_kept_and_nothing_where_none_held_it() {
        use decide::run::Failure;
        use engine::{Effect, Event, Gate};

        let flow = flow_with("takes_turn = true\n");
        let mut work = Work::default();
        let wrote = Event::Wrote {
            block: "request".into(),
            by: Outsider::Person,
            content: "Greet.".to_string(),
            matters: true,
            value: None,
        };
        let effects = engine::handle(&flow, &mut work, Time(0).into(), wrote).expect("the request is taken");
        let run = effects
            .iter()
            .find_map(|effect| match effect {
                Effect::Round { run, .. } => Some(*run),
                _ => None,
            })
            .expect("the writer's round begins");
        let failed = || Event::Failed {
            run,
            why: "it broke".to_string(),
            failure: Failure::Other,
            resets: None,
            hindrance: None,
            spent: work::Spent::NOTHING,
            stopped_after_ms: None,
        };
        engine::handle(&flow, &mut work, Time(1000).into(), failed()).expect("the round fails");
        let free = decide::Room::FREE;
        engine::handle_held(&flow, &mut work, Time(3000).into(), Event::Resumed, free, Gate::Agents)
            .expect("it is let on");
        engine::handle_held(&flow, &mut work, Time(6000).into(), Event::Look, free, Gate::Open)
            .expect("it is looked at");
        engine::handle(&flow, &mut work, Time(7000).into(), failed()).expect("the round fails again");
        let held = |turns| driver::HeldAll {
            retired: Vec::new(),
            stops: Vec::new(),
            outside: Vec::new(),
            turns,
        };
        // Another work of the same project (an item of no project), and one of another project.
        let span = work::TurnSpan {
            from: Time(2000),
            until: Some(Time(6000)),
            stand: work::Stand::Holds,
            first: false,
            leads_since: None,
        };
        // The work itself wants the turn from the time it was let on until its round began.
        let wants = work::TurnSpan {
            from: Time(3000),
            until: Some(Time(6000)),
            stand: work::Stand::Wants {
                since: Time(3000),
                passed_over: false,
            },
            first: false,
            leads_since: None,
        };
        let elsewhere = (Some("other".to_string()), WorkNumber(3), vec![span]);
        let own = (None, WorkNumber(1), vec![wants]);
        let all = held(vec![(None, WorkNumber(2), vec![span]), elsewhere.clone(), own.clone()]);
        let stored = Stored::new(&flow.name);
        let on = driver::On::installed_flow(&flow);
        let shape = |bar: String| {
            let mut cells: Vec<char> = bar.chars().collect();
            cells.dedup();
            cells.into_iter().collect::<String>()
        };
        let now = Time(7000);
        let live = bar_of(stored.kept(&flow, &on, &work), &all, now).cells;
        assert_eq!(shape(live.clone()), "moqm");
        // Held by no other work of its project, only by the work itself and one of another project: the turn was free,
        // and the round that did not begin is the slots'.
        let none = bar_of(stored.kept(&flow, &on, &work), &held(vec![elsewhere, own]), now).cells;
        assert_eq!(shape(none), "mosm");
        let kept = stored.kept(&flow, &on, &work);
        let stretches = driver::time::stretches(
            &kept,
            &[],
            &[],
            &[],
            Holding::copied(&all).turns_of_project(&kept, None),
            now,
        );
        let mut ended = work.clone();
        ended.kept_time.push(work::KeptTime {
            at: work.tick(),
            stretches,
            turn: Some(Vec::new()),
            separated: true,
        });
        assert_eq!(live, bar_of(stored.kept(&flow, &on, &ended), &all, now).cells);
    }

    // What the page says of a work that waits for its project's turn to check and merge: that it waits for it, whose it
    // is, the works of the lot that holds it with the holder, and since when the work has wanted it, as the walk or what
    // holds the run at rest back says them, said at a cell the walk waits at and at one whose run at rest the engine
    // holds. Where no lot names the holder, the holder is named alone. The stop of the engine, which holds every round,
    // is said in its place. Fails where the page says the wait as another, drops what the walk gave, leaves out a work
    // of the lot, or says it before the stop.
    #[test]
    fn a_work_that_waits_for_the_turn_is_said_to_wait_for_it_with_whose_it_is_and_since_when_and_the_stop_comes_first()
    {
        let flow = flow_with("takes_turn = true\n");
        let mut work = Work::default();
        work.records.push_written(Written {
            block: "request".into(),
            by: Outsider::Person,
            matters: true,
            value: None,
            empty: false,
            said_to: None,
            exchange: None,
            at: Seq(1),
        });
        let stored = Stored::new(&flow.name);
        let on = driver::On::installed_flow(&flow);
        // Another work of the project holds the turn: the walk of this one waits for it at the writer.
        let theirs = decide::TurnWait { holder: 7, since: 500 };
        let room = decide::Room {
            turn: Some(theirs),
            ..decide::Room::FREE
        };
        let waits = decide::decide_in(&flow.flow, &work.records, room);
        assert_eq!(
            waits,
            Decision::Wait {
                at: "write".into(),
                on: vec![WaitedOf::Turn(theirs)]
            }
        );
        let at_rest = Decision::GoOn {
            cell: "write".into(),
            run: RunId(1),
        };
        let now_of = |decision: &Decision, held: Option<Holder>, stopping: Option<u64>, lot: &[u64]| {
            let outages = Outages {
                agents: None,
                host: None,
                pinned: BTreeMap::new(),
                ceilings: BTreeMap::new(),
                reported_limits: BTreeMap::new(),
                refused: BTreeMap::new(),
                in_use: None,
                stopping,
            };
            let others = Others {
                waited_for: Vec::new(),
                lot: lot.to_vec(),
                hold: None,
            };
            Now::of(stored.kept(&flow, &on, &work), decision, held, &outages, &[], &others)
        };
        let now_in = |decision: &Decision, held: Option<Holder>, stopping: Option<u64>, lot: &[u64]| {
            now_of(decision, held, stopping, lot)
        };
        let now = |decision: &Decision, held: Option<Holder>, stopping: Option<u64>| {
            now_in(decision, held, stopping, &[7, 9])
        };
        let waits_for_it = Now::Waits {
            at: "write".to_string(),
            on: vec![Waited::Turn {
                holder: 7,
                lot: vec![7, 9],
                since: 500,
            }],
        };
        assert_eq!(now(&waits, None, None), Ok(waits_for_it.clone()));
        assert_eq!(now(&at_rest, Some(Holder::Turn(theirs)), None), Ok(waits_for_it));
        let alone = Now::Waits {
            at: "write".to_string(),
            on: vec![Waited::Turn {
                holder: 7,
                lot: vec![7],
                since: 500,
            }],
        };
        assert_eq!(now_in(&waits, None, None, &[]), Ok(alone));
        // The stop of the engine holds every round, and is said instead.
        let stopped = Now::Waits {
            at: "write".to_string(),
            on: vec![Waited::Stopping { since: 900 }],
        };
        assert_eq!(now(&waits, None, Some(900)), Ok(stopped.clone()));
        assert_eq!(now(&at_rest, Some(Holder::Turn(theirs)), Some(900)), Ok(stopped));
    }

    // What the page says of a work whose cell gathers (decision a-cell-may-gather-what-runs-it): that it waits there for
    // the engine, which runs it at the time of the earliest version gathered and as long after as its file says, or at
    // once when its count of versions is new, with how many are new now and of what; and that the work's state is
    // waiting. Fails where the page gives no time, or a time other than the engine's, or leaves out the count.
    #[test]
    fn a_gathering_cell_is_said_with_when_the_engine_runs_it_and_at_what_count() {
        let text =
            "name = \"gathering\"\norder = [\"write\"]\n[limits]\nruns = 3\nreturns = 2\ncalls = 3\nleaves = 3\n";
        let parts = [
            ("lines/main.toml", ""),
            ("blocks/main.toml", "from = \"main\"\n"),
            ("blocks/text.toml", "shown = true\n"),
        ];
        let write = "title = \"Write\"\nkind = \"agent\"\nline = \"main\"\ntask = \"Write.\"\n\
                     watches = [\"main\"]\noutputs = [\"text\"]\n[kinds]\nmain = \"last_and_latest\"\n\
                     [gathers]\ndata = [\"main\"]\nwait = \"10m\"\nversions = 20\n";
        let flow = compiled(text, &parts, &[("write", write)]);
        let mut work = Work::default();
        let head = engine::Event::Wrote {
            block: "main".into(),
            by: Outsider::Outside,
            content: "Main is at 1.".to_string(),
            matters: true,
            value: None,
        };
        let effects = engine::handle(&flow, &mut work, Time(1_000_000).into(), head).expect("the head is taken");
        assert!(effects.is_empty(), "the head began something: {effects:?}");
        let decision = decide::decide(&flow.flow, &work.records);
        let stored = Stored::new(&flow.name);
        let on = driver::On::installed_flow(&flow);
        let outages = Outages {
            agents: None,
            host: None,
            pinned: BTreeMap::new(),
            ceilings: BTreeMap::new(),
            reported_limits: BTreeMap::new(),
            refused: BTreeMap::new(),
            in_use: None,
            stopping: None,
        };
        let others = Others {
            waited_for: Vec::new(),
            lot: Vec::new(),
            hold: None,
        };
        let now = Now::of(stored.kept(&flow, &on, &work), &decision, None, &outages, &[], &others);
        let gathering = Now::Waits {
            at: "write".to_string(),
            on: vec![Waited::Gathering {
                until: 1_600_000,
                gathered: 1,
                versions: 20,
                data: vec!["main".to_string()],
            }],
        };
        assert_eq!(now, Ok(gathering.clone()));
        assert_eq!(State::of(&gathering, &[], &[]), State::Waiting);
    }

    // What the page says of a work whose cell is at its limit of send-backs: that it waits for the owner at that cell,
    // with the cell that sent it back and how many times in a row, as the walk gives them. Fails where the page leaves
    // the sender out, says another cell's, or gives the count of another.
    #[test]
    fn a_cell_at_its_limit_of_send_backs_is_said_with_the_cell_that_sent_it_back() {
        let flow = flow_with("");
        let work = Work::default();
        let stored = Stored::new(&flow.name);
        let on = driver::On::installed_flow(&flow);
        let outages = Outages {
            agents: None,
            host: None,
            pinned: BTreeMap::new(),
            ceilings: BTreeMap::new(),
            reported_limits: BTreeMap::new(),
            refused: BTreeMap::new(),
            in_use: None,
            stopping: None,
        };
        let others = Others {
            waited_for: Vec::new(),
            lot: Vec::new(),
            hold: None,
        };
        let limit = Decision::Wait {
            at: "write".into(),
            on: vec![WaitedOf::Limit {
                runs: 3,
                by: "merge".into(),
            }],
        };
        assert_eq!(
            Now::of(stored.kept(&flow, &on, &work), &limit, None, &outages, &[], &others),
            Ok(Now::Waits {
                at: "write".to_string(),
                on: vec![Waited::Limit {
                    runs: 3,
                    by: "merge".to_string()
                }],
            })
        );
    }

    // A cell the work holds for leaving the same versions undealt with is said with how many returns left them and
    // which blocks, in the order of the walk's wait. Fails where the count or the blocks are left out of the mapping.
    #[test]
    fn a_cell_held_for_leaving_the_same_versions_is_said_with_how_many_returns_and_which_blocks() {
        let flow = flow_with("");
        let work = Work::default();
        let stored = Stored::new(&flow.name);
        let on = driver::On::installed_flow(&flow);
        let outages = Outages {
            agents: None,
            host: None,
            pinned: BTreeMap::new(),
            ceilings: BTreeMap::new(),
            reported_limits: BTreeMap::new(),
            refused: BTreeMap::new(),
            in_use: None,
            stopping: None,
        };
        let others = Others {
            waited_for: Vec::new(),
            lot: Vec::new(),
            hold: None,
        };
        let limit = Decision::Wait {
            at: "write".into(),
            on: vec![WaitedOf::Left {
                runs: 3,
                blocks: vec!["opinions".into(), "request".into()],
            }],
        };
        assert_eq!(
            Now::of(stored.kept(&flow, &on, &work), &limit, None, &outages, &[], &others),
            Ok(Now::Waits {
                at: "write".to_string(),
                on: vec![Waited::Left {
                    runs: 3,
                    blocks: vec!["opinions".to_string(), "request".to_string()]
                }],
            })
        );
    }

    #[test]
    fn the_decision_bound_and_unknown_hold_use_the_compiled_flows_words() {
        let mut waits: toml::Table = toml::from_str(include_str!("../../../flow/agents/waits.toml")).unwrap();
        let fault: toml::Table = toml::from_str(
            r#"
            decision_bound = "this flow says the decision limit was reached"
            unknown = "this flow says the cause could not be determined"
        "#,
        )
        .unwrap();
        waits.insert("fault".to_string(), toml::Value::Table(fault));
        let flow = flow_with_waits("", false, &toml::to_string(&waits).unwrap());
        let stored = Stored::new(&flow.name);
        let on = driver::On::installed_flow(&flow);
        let work = Work::default();
        let kept = stored.kept(&flow, &on, &work);
        let bound = FaultHold {
            since: Time(2000),
            cause: Some(FaultCause::Refused(engine::Refused::WithoutEnd(Decision::Ended(
                End::Cancelled,
            )))),
        };
        let unknown = FaultHold {
            since: Time(2000),
            cause: None,
        };
        assert_eq!(
            [Now::from_hold(kept, &bound), Now::from_hold(kept, &unknown)],
            [
                Now::Fault {
                    words: "this flow says the decision limit was reached".to_string()
                },
                Now::Fault {
                    words: "this flow says the cause could not be determined".to_string()
                },
            ],
        );
    }

    // A state `Now::of` refuses, as a run busy with no round, is said to be broken with the words it refused by, and the
    // work in brief keeps every other part as worked out; a summary that cannot be read at all is given with only
    // what its head, item, moments and pull request say, set unreadable, so that it is not read as a work that did nothing.
    // Fails where either is given as the state of a work that ended, or as no work.
    #[test]
    fn a_state_that_cannot_be_worked_out_is_said_broken_and_a_summary_that_cannot_be_read_holds_only_what_is_certain() {
        let flow = flow_with("takes_turn = true\n");
        let mut work = Work::default();
        work.records.push_written(Written {
            block: "request".into(),
            by: Outsider::Person,
            matters: true,
            value: None,
            empty: false,
            said_to: None,
            exchange: None,
            at: Seq(1),
        });
        work.moments.push(work::Moment {
            from: Seq(1),
            at: Time(1500),
            launch: None,
            applied: None,
        });
        work.pulls.push(work::Pulled {
            at: Seq(1),
            number: 12,
            url: "https://example.test/pull/12".to_string(),
        });
        let stored = Stored::new(&flow.name);
        let on = driver::On::installed_flow(&flow);
        // The walk says a run is busy, and its records have no round of it.
        let busy = Decision::Busy {
            cell: "write".into(),
            run: RunId(1),
        };
        let outages = Outages {
            agents: None,
            host: None,
            pinned: BTreeMap::new(),
            ceilings: BTreeMap::new(),
            reported_limits: BTreeMap::new(),
            refused: BTreeMap::new(),
            in_use: None,
            stopping: None,
        };
        let others = Others {
            waited_for: Vec::new(),
            lot: Vec::new(),
            hold: None,
        };
        let kept = stored.kept(&flow, &on, &work);
        let worked = Now::of(kept, &busy, None, &outages, &[], &others);
        let Err(Broken(words)) = worked.clone() else {
            panic!("a run busy with no round was worked out: {worked:?}");
        };
        assert_eq!(Now::or_broken(worked), Now::Broken { words: words.clone() });
        assert_eq!(
            Now::or_broken(Ok(Now::Merged { time: Some(9) })),
            Now::Merged { time: Some(9) }
        );
        assert_eq!(Now::Broken { words: words.clone() }.cell(), None);
        let levels = Levels::new(
            [service::Level {
                name: "1".to_string(),
                desc: "Easy work".to_string(),
            }],
            "1",
            None,
            None,
        )
        .expect("the levels are made");
        let summary = Summary::broken(kept, Now::Broken { words: words.clone() }, &levels, Vec::new());
        assert_eq!(summary.now, Now::Broken { words: words.clone() });
        assert_eq!(summary.state, State::Broken);
        // What waits on the owner is what the state is, as it is for every summary.
        let waiting = Summary::broken(kept, Now::Broken { words: words.clone() }, &levels, vec![owner_wait()]);
        assert_eq!(waiting.state, State::Owner);
        let held = FaultHold {
            since: Time(2000),
            cause: None,
        };
        let fault = Summary::broken(kept, Now::from_hold(kept, &held), &levels, Vec::new());
        assert_eq!(
            fault.now,
            Now::Fault {
                words: "the cause is unknown".to_string()
            }
        );
        assert_eq!(fault.state, State::Stuck);
        assert!(fault.unreadable);
        assert!(summary.unreadable);
        assert_eq!((summary.number, summary.item, summary.flow.as_str()), (1, 1, "small"));
        assert_eq!(summary.last, Some(1500));
        assert_eq!(summary.pull.as_ref().map(|pull| pull.number), Some(12));
        assert!(summary.cells.is_empty() && summary.waits.is_empty() && summary.bar.is_empty());
        assert_eq!(summary.spent, Spent::default());
        // Said as it stands, it leaves `unreadable` out of every summary that was read.
        let json = serde_json::to_value(&summary).expect("it is JSON");
        assert_eq!(json["unreadable"], serde_json::json!(true));
        assert_eq!(json["now"]["kind"], serde_json::json!("broken"));
    }

    /// A driver over a store in memory holding a home and, under it, a work of the plain writer that turns its project
    /// ([`flow_with`]), added by the owner, which the running scope does not hold, so that its first round begins as it
    /// is added; with the work's number and the levels its rounds run at.
    fn held_work() -> (Driver, WorkNumber, Levels) {
        let flow = flow_with("takes_turn = true\n");
        let store = store::Store::in_memory().expect("the store is made");
        let (mut driver, _) = Driver::open(
            Box::new(store),
            vec![flow, repo_flows::home()],
            [("small".to_string(), 2)].into(),
            None,
            Time(1000),
            driver::Launch::new("test", &["claude"]),
        )
        .expect("the driver opens");
        let home = driver::NewItem {
            title: "Home".to_string(),
            level: Some("1".to_string()),
            default_level: "1".to_string(),
            project: "small".to_string(),
            flow: "home".to_string(),
            root: true,
            ..driver::NewItem::default()
        };
        let (home, _, _, _) = driver
            .add(Time(1000), home, &work::Actor::Owner)
            .expect("the home is added");
        let new = driver::NewItem {
            title: "A work".to_string(),
            level: Some("1".to_string()),
            default_level: "1".to_string(),
            project: "small".to_string(),
            depends_on: Vec::new(),
            tags: Vec::new(),
            continues: None,
            flow: "small".to_string(),
            writes: vec![driver::FirstWrite {
                block: BlockId("request".to_string()),
                content: "Please.".to_string(),
                value: None,
            }],
            follow: false,
            under: vec![home],
            root: false,
        };
        let (_, number, _, _) = driver
            .add(Time(1000), new, &work::Actor::Owner)
            .expect("the item is added");
        let levels = Levels::new(
            [service::Level {
                name: "1".to_string(),
                desc: "Easy work".to_string(),
            }],
            "1",
            None,
            None,
        )
        .expect("the levels are made");
        (driver, number, levels)
    }

    // A state with no maker leaves its `actor` out of the wire, as the engine's pause, the only pause that holds a
    // work, has none. Fails where a maker is left in the wire of a state with none.
    #[test]
    fn a_state_with_no_maker_leaves_its_actor_out_of_the_wire() {
        let bare = Now::Paused {
            at: "plan".to_string(),
            by: Pauser::Engine,
            ran: true,
            why: None,
            actor: None,
            hold: None,
            goes_despite_hold: false,
        };
        assert!(
            !serde_json::to_string(&bare)
                .expect("the state is given as JSON")
                .contains("actor"),
            "a state with no maker leaves its actor out"
        );
    }

    // A work's summary, read at each change of it, passes over neither the records of every run nor every call beside
    // its rounds: what covers its whole life is what the driver worked out as its records grew. Fails where the summary
    // reads the work whole again, which grows with the life of a work that never ends.
    #[test]
    fn a_summary_reads_no_run_and_no_call_beside_the_rounds_whole() {
        let (driver, number, levels) = held_work();
        let at_once = driver.at_once();
        let kept = driver.work(number).expect("the work is held");
        let view = driver.view_at(number, &at_once).expect("the work has a view");
        let every = EveryWork::with(&driver, &at_once);
        let before = WHOLE_READS.with(std::cell::Cell::get);
        let read = Summary::of(kept, &view, &driver, &every, &levels, Time(2000)).expect("the summary is read");
        assert_eq!(WHOLE_READS.with(std::cell::Cell::get), before);
        // Of a flow the running scope does not hold, the work came to run as it was added.
        assert_eq!(
            (read.spent, read.sent_back, read.from),
            (Spent::default(), 0, Some(1000))
        );
        // The page's whole reading still passes over them, which the test sees.
        runs(kept, driver.tally(number).expect("the work has a tally")).expect("the runs are read");
        assert_eq!(WHOLE_READS.with(std::cell::Cell::get), before + 1);
    }

    // Where the deciding code says a run is busy and its records have no round of it, the summary is still given: its
    // state is broken, with the words of what could not be worked out, and every other part of it is worked
    // out as it is for a work that can be, by `Now::of_work`, the one reading of it, which a line of what waits takes
    // from the summary. Fails where the error of the state is given as the error of the summary, or the rest is left
    // out.
    #[test]
    fn a_summary_whose_state_cannot_be_worked_out_is_given_with_every_other_part_as_worked_out() {
        let (driver, number, levels) = held_work();
        let at_once = driver.at_once();
        let kept = driver.work(number).expect("the work is held");
        let view = driver.view_at(number, &at_once).expect("the work has a view");
        let every = EveryWork::with(&driver, &at_once);
        let read = Summary::of(kept, &view, &driver, &every, &levels, Time(2000)).expect("the summary is read");
        assert!(!matches!(read.now, Now::Broken { .. }), "{:?}", read.now);
        // Of a flow the running scope does not hold, the work began its first round as it was added.
        assert!(matches!(read.now, Now::Round { round: 1, .. }), "{:?}", read.now);
        assert_eq!(read.state, State::Running);
        // The walk says a run is busy, and the records have no round of it, a run that never began: the state `Now::of`
        // refuses.
        let mut turned = view.clone();
        turned.decision = Decision::Busy {
            cell: "write".into(),
            run: RunId(2),
        };
        let broken = Summary::of(kept, &turned, &driver, &every, &levels, Time(2000))
            .expect("a state that cannot be worked out does not keep the summary from being given");
        let Now::Broken { words } = &broken.now else {
            panic!("the state is not said broken: {:?}", broken.now);
        };
        assert!(words.contains("busy with no round"), "{words}");
        // The state is the one reading of it.
        let held = driver.held_at(number, every.at_once);
        assert_eq!(Now::of_work(kept, &turned, held, &driver, &every), broken.now);
        // The state a summary gives is the one worked out of what the summary says, a state that cannot be worked out
        // being broken.
        assert_eq!(broken.state, State::Broken);
        assert!(!broken.unreadable);
        assert!(!broken.cells.is_empty());
        assert_eq!(
            (broken.number, broken.cells, broken.spent, broken.level),
            (read.number, read.cells, read.spent, read.level)
        );
    }

    // A new session begun because what a new one would begin with changed is given to the page with the tokens of
    // context of the session it left, and as null where none was told, never as nothing. Milliseconds; the one test of
    // how this reason reaches the page.
    #[test]
    fn a_session_begun_for_a_changed_prompt_or_form_gives_the_context_it_left_or_null() {
        let given = |context| serde_json::to_value(SessionWhy::of(&Why::Changed { context })).expect("it is JSON");
        assert_eq!(
            given(Some(86_953)),
            serde_json::json!({ "kind": "changed", "context": 86_953 })
        );
        assert_eq!(given(None), serde_json::json!({ "kind": "changed", "context": null }));
    }

    // A cell its condition passes over stands as its record does: done where it finished a run, as R2 does once it has
    // run, what it wrote still counting; skipped only where it never ran (decision conditions-and-preconditions). It
    // does not run again for a block it reads that changed, since the walk passes it.
    #[test]
    fn a_cell_passed_over_is_done_where_it_ran_and_skipped_where_it_never_did() {
        assert_eq!(settled(false, true, false), CellState::Done);
        assert_eq!(settled(false, true, true), CellState::Done);
        assert_eq!(settled(false, false, false), CellState::Skipped);
        assert_eq!(settled(true, false, false), CellState::NotYet);
        assert_eq!(settled(true, true, true), CellState::Again);
        assert_eq!(settled(true, true, false), CellState::Done);
    }

    // What a return was sent back for reaches the page as the key its words have and every value the reason records,
    // each under the name of its field and in the order the reason holds them: a list is one value for each of its
    // elements, and what a gate or a dialogue names, the changes a round left and, of a return kept before, the question
    // whose answer it left out of the tree are given as the page reads them (`Unmet` of `client/src/works-api.ts`).
    // Milliseconds.
    #[test]
    fn each_reason_a_return_was_sent_back_reaches_the_page_by_its_key_with_every_value_it_records() {
        let block = |name: &str| BlockId::from(name);
        type Case = (UnmetOf, &'static str, Vec<(&'static str, &'static str)>);
        let cases: Vec<Case> = vec![
            (
                UnmetOf::NothingBut {
                    block: block("tree_ok"),
                    value: "yes".to_string(),
                    besides: vec![block("code"), block("plan")],
                },
                "nothing_but",
                vec![
                    ("block", "tree_ok"),
                    ("value", "yes"),
                    ("besides", "code"),
                    ("besides", "plan"),
                ],
            ),
            (
                UnmetOf::WordOwed {
                    name: block("review"),
                    watched: vec![block("code")],
                },
                "word_owed",
                vec![("name", "review"), ("watched", "code")],
            ),
            (
                UnmetOf::WordOwedAlone { name: block("testing") },
                "word_owed_alone",
                vec![("name", "testing")],
            ),
            (
                UnmetOf::NoPoint {
                    block: block("verdict"),
                    value: "no".to_string(),
                    name: block("review"),
                },
                "no_point",
                vec![("block", "verdict"), ("value", "no"), ("name", "review")],
            ),
            (
                UnmetOf::NotWatched {
                    name: "opinions".to_string(),
                },
                "not_watched",
                vec![("name", "opinions")],
            ),
            (
                UnmetOf::Uncommitted {
                    changes: " M src/a.rs".to_string(),
                },
                "uncommitted",
                vec![("changes", " M src/a.rs")],
            ),
            (
                UnmetOf::Merging {
                    changes: "the merge is under way".to_string(),
                },
                "merging",
                vec![("changes", "the merge is under way")],
            ),
            (
                UnmetOf::NotByIdentity {
                    commit: "0be2cab".to_string(),
                    author: "Other <other@example.com>".to_string(),
                    committer: "Other <other@example.com>".to_string(),
                    identity: "The Owner <owner@example.com>".to_string(),
                },
                "not_by_identity",
                vec![
                    ("commit", "0be2cab"),
                    ("author", "Other <other@example.com>"),
                    ("committer", "Other <other@example.com>"),
                    ("identity", "The Owner <owner@example.com>"),
                ],
            ),
            (
                UnmetOf::TreeUnchanged {
                    name: "tree_question".to_string(),
                    blocks: vec![block("tree_answer")],
                },
                "tree_unchanged",
                vec![("name", "tree_question")],
            ),
            (
                UnmetOf::NotAnEntry {
                    block: Some(block("tree_entries")),
                    line: "an entry".to_string(),
                },
                "not_an_entry",
                vec![("line", "an entry")],
            ),
            (
                UnmetOf::Unanswered {
                    block: block("plan"),
                    runs: vec![block("head"), block("main")],
                },
                "unanswered",
                vec![("block", "plan"), ("runs", "head"), ("runs", "main")],
            ),
            (
                UnmetOf::WouldStall {
                    blocks: vec![block("plan_owner"), block("acceptance")],
                },
                "would_stall",
                vec![("blocks", "plan_owner"), ("blocks", "acceptance")],
            ),
            (
                UnmetOf::TooManyRequests {
                    name: "look".to_string(),
                    count: 2,
                    most: 1,
                },
                "too_many_requests",
                vec![("name", "look"), ("count", "2"), ("most", "1")],
            ),
            (
                UnmetOf::TooManyLines {
                    block: block("notes"),
                    lines: 23,
                    most: 20,
                },
                "too_many_lines",
                vec![("block", "notes"), ("lines", "23"), ("most", "20")],
            ),
        ];
        for (unmet, key, values) in cases {
            let Ok(page) = Unmet::of(&unmet, &Records::default()) else {
                panic!("{unmet:?} does not reach the page");
            };
            let given: Vec<(&str, &str)> = page
                .values
                .iter()
                .map(|v| (v.name.as_str(), v.value.as_str()))
                .collect();
            assert_eq!(page.key, key, "{unmet:?}");
            assert_eq!(given, values, "{unmet:?}");
        }
    }

    // A session begun for a reason the engine no longer gives (the owner's asking, another account), or for its size,
    // which the engine gives now only for a line that is not compacted, is still in the records of a work kept before,
    // and is given to the page as that reason, with what it says: the page words it as it did.
    #[test]
    fn a_session_begun_for_a_reason_the_engine_no_longer_gives_is_still_given_as_that_reason() {
        use serde_json::json;
        let given = |why: Why| serde_json::to_value(SessionWhy::of(&why)).expect("it is JSON");
        assert_eq!(given(Why::Owner), json!({"kind": "owner"}));
        assert_eq!(
            given(Why::Limit {
                context: 612_000,
                limit: 500_000
            }),
            json!({"kind": "limit", "context": 612_000, "limit": 500_000})
        );
        assert_eq!(
            given(Why::Account {
                was: Some("work".to_string())
            }),
            json!({"kind": "account"})
        );
        assert_eq!(given(Why::Account { was: None }), json!({"kind": "account"}));
        assert_eq!(
            given(Why::Model {
                was: "claude-opus-4-1".to_string()
            }),
            json!({"kind": "model", "was": "claude-opus-4-1"})
        );
    }

    // The page names, for why a cell ran, the version the cell last worked from as the run began, which is the one a
    // message to it names: the cell's own write or the owner's ruling that is later than the version it consumed. A
    // cause recorded before that was recorded has the version it consumed. Milliseconds; the one test of which number
    // of a cause the page takes.
    #[test]
    fn the_page_names_the_version_a_cell_last_worked_from_and_the_one_it_consumed_where_none_was_recorded() {
        let mut records = Records::default();
        for at in [1, 2, 4] {
            records.push_written(Written {
                block: "plan".into(),
                by: Outsider::Person,
                matters: true,
                value: None,
                empty: false,
                said_to: None,
                exchange: None,
                at: Seq(at),
            });
        }
        let plan = BlockId::from("plan");
        let cause = |was, worked| CauseOf::Changed {
            block: plan.clone(),
            was,
            worked,
            behind: false,
        };
        let named = |cause: CauseOf| match Cause::of(&cause, &records).expect("the versions are the work's") {
            Cause::Changed { worked_from, .. } => worked_from,
            other => panic!("{other:?}"),
        };
        // It consumed the first version, and last worked from the third, which the owner ruled on.
        assert_eq!(named(cause(Some(Seq(1)), Some(Seq(4)))), Some(3));
        // A cause kept without it names the version consumed, and one that consumed none and worked from none, none.
        assert_eq!(named(cause(Some(Seq(2)), None)), Some(2));
        assert_eq!(named(cause(None, None)), None);
    }

    /// A call, or a round of an act, whose CI run waits for a runner says which, as the page and the command line read
    /// it; one that does not says none.
    #[test]
    fn a_call_or_a_round_says_the_runner_its_run_waits_for() {
        let link = "https://ci.example/runs/7";
        let waits = Along::Runs {
            at: link.to_string(),
            queued_for: Some(driver::Queued {
                runner: "14900k".to_string(),
                since: None,
            }),
        };
        let runs = Along::Runs {
            at: link.to_string(),
            queued_for: None,
        };
        assert_eq!(
            runs_at(Some(&waits)),
            (Some(link.to_string()), Some("14900k".to_string()))
        );
        assert_eq!(runs_at(Some(&runs)), (Some(link.to_string()), None));
        assert_eq!(runs_at(None), (None, None));
        // A call held is carried out nowhere until its wait is over, whatever it last said.
        let held = HeldCall {
            until: 9_000,
            failed: 1,
            obstacle: Obstacle::NoRunner,
        };
        assert_eq!(call_runs_at(Some(&held), Some(&waits)), (None, None));
        assert_eq!(call_runs_at(None, Some(&waits)), runs_at(Some(&waits)));
        let call = |(at, queued_for)| Waited::Halt {
            halt: 4,
            who: None,
            what: Halt::Tool {
                name: "run_tests".to_string(),
                input: "the work's branch".to_string(),
            },
            made: 9,
            at,
            queued_for,
            waiting_for_resume: false,
            machine: None,
            held: None,
        };
        let said = serde_json::to_value(call(runs_at(Some(&waits)))).expect("it is JSON");
        assert_eq!(
            (said["at"].as_str(), said["queuedFor"].as_str()),
            (Some(link), Some("14900k"))
        );
        let said = serde_json::to_value(call(runs_at(Some(&runs)))).expect("it is JSON");
        assert!(said["queuedFor"].is_null(), "{said}");
        let round = |(at, queued_for)| Now::Round {
            cell: "merge".to_string(),
            run: 3,
            round: 1,
            since: 5,
            at,
            queued_for,
        };
        let said = serde_json::to_value(round(runs_at(Some(&waits)))).expect("it is JSON");
        assert_eq!(said["queuedFor"], "14900k", "{said}");
    }

    /// A call that waits for its turn on a machine says which, since when and behind which work, as the page reads it,
    /// and has no run's link yet; one held says none, as it is carried out nowhere; one that runs says none. Under a
    /// millisecond; the one test of what the page is given of a wait for a machine.
    #[test]
    fn a_call_that_waits_for_its_turn_on_a_machine_says_which_and_since_when() {
        let waits = Along::WaitsForMachine {
            machine: "14900k".to_string(),
            since: 1_700_000_000_000,
            behind: Some(driver::TurnHeld {
                work: WorkNumber(33),
                asking: "call/4".to_string(),
                measure: "rust-build".to_string(),
                began: Some(1_700_000_001_000),
                too_long_ms: 1_200_000,
            }),
        };
        let wait = call_waits_for_machine(None, Some(&waits)).expect("it waits for the machine");
        assert_eq!(runs_at(Some(&waits)), (None, None), "no run is asked for yet");
        let held = HeldCall {
            until: 9_000,
            failed: 1,
            obstacle: Obstacle::Limit,
        };
        assert_eq!(call_waits_for_machine(Some(&held), Some(&waits)), None);
        let runs = Along::Runs {
            at: "https://ci.example/runs/7".to_string(),
            queued_for: None,
        };
        assert_eq!(call_waits_for_machine(None, Some(&runs)), None);
        let call = Waited::Halt {
            halt: 4,
            who: None,
            what: Halt::Tool {
                name: "run_tests".to_string(),
                input: "{}".to_string(),
            },
            made: 9,
            at: None,
            queued_for: None,
            waiting_for_resume: false,
            machine: Some(wait),
            held: None,
        };
        let said = serde_json::to_value(call).expect("it is JSON");
        assert_eq!(
            said["machine"],
            serde_json::json!({
                "machine": "14900k",
                "since": 1_700_000_000_000u64,
                "behind": 33,
                "turn": {
                    "asking": "call/4",
                    "measure": "rust-build",
                    "began": 1_700_000_001_000u64,
                    "tooLongMs": 1_200_000,
                },
            }),
            "{said}"
        );
    }

    // A pause a build before `ran` was said wrote reads as one of a work that has run, so that no stored page says Not
    // started of a work it never said that of; one that says it reads as it says.
    #[test]
    fn a_pause_written_before_ran_was_said_reads_as_one_of_a_work_that_ran() {
        let read = |said: serde_json::Value| serde_json::from_value::<Now>(said).expect("a state");
        let ran = |now: Now| match now {
            Now::Paused { ran, .. } => ran,
            other => panic!("not a pause: {other:?}"),
        };
        assert!(ran(read(
            serde_json::json!({ "kind": "paused", "at": "plan", "by": "owner", "why": null })
        )));
        let said = serde_json::json!({ "kind": "paused", "at": "plan", "by": "owner", "ran": false, "why": null });
        assert!(!ran(read(said)));
    }

    // A call whose result the work does not hold, as one of a tool whose results are not kept once the engine read the
    // work from the store again, names the first try whose message gave the result, as what was filled into the
    // sessions says, so that the page shows the result as that message gave it; a call whose result the work holds, or
    // that no try was given yet, names none. Fails where the page is left with neither the result nor where it was
    // sent, or is sent to a message for a result it holds.
    #[test]
    fn a_call_whose_result_the_work_does_not_hold_names_the_try_whose_message_gave_it() {
        use decide::{Done, Halted, Started};

        let mut work = Work::default();
        work.moments.push(work::Moment {
            from: Seq(0),
            at: Time(1000),
            launch: None,
            applied: None,
        });
        work.records.push_started(Started {
            run: RunId(2),
            cell: "write".into(),
            at: Seq(1),
            because: Vec::new(),
            basis: BTreeMap::new(),
        });
        for (halt, at) in [(1, 2), (3, 3)] {
            let halt = HaltId(halt);
            work.records.push_halted(Halted {
                halt,
                run: RunId(2),
                on: None,
                at: Seq(at),
            });
            work.records.push_done(Done { halt, at: Seq(at + 2) });
        }
        for (at, attempt) in [(6, 1), (7, 2)] {
            work.filled.push(work::Filled {
                at: Seq(at),
                run: RunId(2),
                round: 1,
                attempt,
                fills: vec![FillOf::Results(vec![HaltId(1)])],
            });
        }
        let first = TryOf {
            run: 2,
            round: 1,
            attempt: 1,
        };
        let sent = |work: &Work| -> Vec<(HaltId, Option<TryOf>)> {
            let tally = tally_of_work(work);
            let of = of_runs(work, &tally, &BTreeSet::from([RunId(2)]));
            (of[&RunId(2)].halted.iter())
                .map(|(halted, _, sent)| (halted.halt, *sent))
                .collect()
        };
        assert_eq!(
            sent(&work),
            [(HaltId(1), Some(first)), (HaltId(3), None)],
            "no try was given 3"
        );
        work.results.insert(HaltId(1), "rows".into());
        assert_eq!(sent(&work), [(HaltId(1), None), (HaltId(3), None)], "the work holds it");
    }

    /// A work of the flow `asking` whose request the owner wrote at place 1, then, `runs` times, the owner's words to
    /// `write` and a run of `write` that answered them in its words, every fifth answer holding nothing.
    fn spoken_work(runs: u64) -> Work {
        use decide::{Finished, Started, Write};

        let mut work = Work::default();
        work.moments.push(work::Moment {
            from: Seq(0),
            at: Time(1000),
            launch: None,
            applied: None,
        });
        // A person did what a person wrote in it, as the driver keeps it.
        work.acted.insert(Seq(0), work::Acted::by(work::Actor::Owner));
        let wrote = |block: &str, by: Outsider, at: u64| Written {
            block: block.into(),
            by,
            matters: true,
            value: None,
            empty: false,
            said_to: None,
            exchange: None,
            at: Seq(at),
        };
        let mut written = vec![wrote("request", Outsider::Person, 1)];
        work.contents.insert(("request".into(), Seq(1)), "Write.".into());
        for n in 0..runs {
            let place = 2 + 3 * n;
            written.push(wrote("write_words", Outsider::Outside, place));
            work.contents
                .insert(("write_words".into(), Seq(place)), format!("Words {n}.").into());
            let empty = n % 5 == 4;
            work.records.push_started(Started {
                run: RunId(n + 1),
                cell: "write".into(),
                at: Seq(place + 1),
                because: Vec::new(),
                basis: BTreeMap::new(),
            });
            work.records.push_finished(Finished {
                run: RunId(n + 1),
                at: Seq(place + 2),
                writes: vec![Write {
                    block: "write_words".into(),
                    meaning_unchanged: false,
                    value: None,
                    empty,
                }],
                dealt_with: None,
                waits_for: None,
                waits_for_questions: None,
            });
            let answer = if empty { String::new() } else { format!("Answer {n}.") };
            work.contents
                .insert(("write_words".into(), Seq(place + 2)), answer.into());
        }
        work.records.extend_written(written);
        work
    }

    // A part of a work's history reads the version each of its writes wrote through the records' index, by the write,
    // once: the latest part reads as many entries of the index of a work of 240 versions of the owner's words and the
    // answers to them as of one of 120, and gives what reading every version gives. Fails where a write's version is
    // found among every version of its block, read twice, or another version is taken for it.
    #[test]
    fn a_part_of_the_history_reads_the_versions_of_its_writes_by_their_writes() {
        let flow = asking();
        let read = |runs: u64| -> u64 {
            let work = spoken_work(runs);
            let stored = Stored::new("asking");
            let on = driver::On::installed_flow(&flow);
            let kept = stored.kept(&flow, &on, &work);
            let tally = tally_of(kept);
            let judged = driver::judged::Judged::default();
            let asked = std::cell::RefCell::new(Vec::new());
            let by_write = |i: usize| {
                asked.borrow_mut().push(i);
                (decide::written_version(Some(&flow.flow), &work.records, i))
                    .ok_or_else(|| Broken(format!("the write at {i} is no version")))
            };
            assert!(work.records.orderly(), "the records' index is built");
            let before = decide::entries_read();
            let part = history(kept, &tally, &by_write, Cut::Latest, &|_| Vec::new(), &judged, None)
                .expect("the part is read");
            let read = decide::entries_read() - before;
            // Each write's version is read once.
            let mut once = asked.borrow().clone();
            once.sort_unstable();
            once.dedup();
            assert_eq!(once.len(), asked.borrow().len(), "a write's version read twice");
            assert!(part.earlier.is_some(), "a part before the latest");
            let view = decide::view(&flow.flow, &work.records);
            let every = written_among(kept, &view.blocks);
            let whole =
                history(kept, &tally, &every, Cut::Latest, &|_| Vec::new(), &judged, None).expect("the part is read");
            assert_eq!(part, whole);
            read
        };
        assert_eq!(read(60), read(120));
    }

    // A block's versions are read a page at a time, the latest ten that hold something first: walked back by the number
    // of the oldest each page gives, the pages give every version that holds something once, each page saying how many
    // come before it, and a page before the first version gives none. Fails where a page holds a version that holds
    // nothing, grows with the block, or where a version is lost, read twice or counted wrong.
    #[test]
    fn a_blocks_versions_are_read_a_page_at_a_time_back_to_the_first() {
        let flow = asking();
        let work = spoken_work(100);
        let stored = Stored::new("asking");
        let on = driver::On::installed_flow(&flow);
        let kept = stored.kept(&flow, &on, &work);
        let blocks = decide::view(&flow.flow, &work.records).blocks;
        let block = BlockId::from("write_words");
        let holding: Vec<u64> = (blocks[&block].iter().zip(1..))
            .filter(|(version, _)| !version.empty)
            .map(|(_, number)| number)
            .collect();
        assert_eq!(
            holding.len(),
            180,
            "the owner's hundred words and eighty answers that hold something"
        );
        let words = words_whole(kept);
        let mut read: Vec<u64> = Vec::new();
        let mut before = None;
        loop {
            let page = decide::version_page(Some(&flow.flow), &work.records, &block, before, VERSIONS);
            let part = VersionsPart::in_work(kept, &words, page.as_ref(), &block).expect("the page is read");
            assert_eq!(part.versions.len(), VERSIONS);
            // Each version as reading every version of the block gave it.
            let told = Told::of(&kept, &words);
            let all = &blocks[&block];
            for version in &part.versions {
                let whole = &all[version.number as usize - 1];
                assert_eq!(
                    *version,
                    version_of(kept, &told, &block, all, whole).expect("the version is read")
                );
            }
            assert!(part.versions.iter().all(|version| !version.empty));
            let numbers: Vec<u64> = part.versions.iter().map(|version| version.number).collect();
            let earlier = holding.iter().filter(|number| **number < numbers[0]).count();
            assert_eq!(part.earlier, earlier as u64);
            read.splice(0..0, numbers.iter().copied());
            if part.earlier == 0 {
                break;
            }
            before = numbers.first().copied();
        }
        assert_eq!(read, holding);
        // A page of one gives the one version before the number asked that holds something, as the window reads it to
        // light the oldest version it draws against.
        let page = decide::version_page(Some(&flow.flow), &work.records, &block, Some(holding[10]), 1);
        let one = VersionsPart::in_work(kept, &words, page.as_ref(), &block).expect("the page is read");
        let numbers: Vec<u64> = one.versions.iter().map(|version| version.number).collect();
        assert_eq!((numbers, one.earlier), (vec![holding[9]], 9));
        assert_eq!(
            VersionsPart::in_work(
                kept,
                &words,
                decide::version_page(Some(&flow.flow), &work.records, &block, Some(1), VERSIONS).as_ref(),
                &block
            )
            .expect("the page is read"),
            VersionsPart {
                versions: Vec::new(),
                earlier: 0,
            }
        );
    }

    // What a page is told of each version of a work, read from the words the driver keeps of it, is what the whole
    // reading of the work gives: which versions are a cell's replies, which are the owner's words its cell was told, a
    // run having started from them, and which replies the owner has not read, the item followed: the last reply, which
    // no words of the owner's came after, and the first, which the owner's words after it read and the owner then
    // marked unread. Fails where a page is told otherwise of any version.
    #[test]
    fn what_a_page_is_told_of_each_version_is_what_the_whole_reading_gives() {
        let flow = asking();
        // The ninth answer, the last, holds something and no words of the owner's come after it.
        let mut work = spoken_work(9);
        // Each run started from the owner's words before it, and the item is followed from the start.
        work.records.change_in_place(|lists| {
            for started in lists.started.iter_mut() {
                started.basis = BTreeMap::from([("write_words".into(), Some(Seq(started.at.0 - 1)))]);
            }
        });
        let at = work.tick();
        work.records.push_follows(decide::Follow {
            at,
            followed: true,
            cause: decide::FollowCause::Asked { why: None },
            baseline: Some(Seq(0)),
        });
        let at = work.tick();
        let marked = decide::Heard::Reply {
            block: "write_words".into(),
            at: Seq(4),
        };
        work.records.push_read_marks(decide::ReadMark {
            at,
            of: marked,
            read: false,
        });
        let stored = Stored::new("asking");
        let on = driver::On::installed_flow(&flow);
        let kept = stored.kept(&flow, &on, &work);
        let words = words_whole(kept);
        let told = Told::of(&kept, &words);
        let replies: BTreeSet<(BlockId, Seq)> = driver::news::replies_of(&kept)
            .expect("held texts")
            .into_iter()
            .collect();
        let taken: BTreeSet<(BlockId, Seq)> = driver::news::taken_of(&kept).into_iter().collect();
        let unread = driver::news::of_work_whole(&kept).expect("held texts").unread;
        assert!(
            !replies.is_empty() && !taken.is_empty(),
            "the work has replies and words taken"
        );
        let unread_at: Vec<Seq> = (unread.iter())
            .filter_map(|heard| match heard {
                decide::Heard::Reply { at, .. } => Some(*at),
                decide::Heard::Talk { .. } => None,
            })
            .collect();
        assert_eq!(
            unread_at,
            [Seq(4), Seq(28)],
            "the first reply, marked unread, and the last"
        );
        for (block, versions) in decide::versions(&work.records) {
            for version in &versions {
                let at = (block.clone(), version.at);
                assert_eq!(told.reply(&block, version.at), replies.contains(&at), "{at:?}");
                assert_eq!(told.taken(&block, version), taken.contains(&at), "{at:?}");
                let heard = decide::Heard::Reply {
                    block: block.clone(),
                    at: version.at,
                };
                if told.reply(&block, version.at) {
                    assert_eq!(told.unread_reply(&block, version.at), unread.contains(&heard), "{at:?}");
                }
            }
        }
    }

    // A call whose stored result cannot be read is given in the list with why and no count, not as a call without a
    // result. Fails where the failed read is dropped.
    #[test]
    fn a_call_whose_result_cannot_be_read_is_listed_saying_why() {
        struct Lost;
        impl work::TextSource for Lost {
            fn read(&self, _: &work::TextKey) -> Result<Arc<str>, String> {
                Err("the test lost it".to_string())
            }
        }
        let mut work = Work::default();
        work.moments.push(work::Moment {
            from: Seq(0),
            at: Time(1000),
            launch: None,
            applied: None,
        });
        let call = decide::HaltId(1);
        let ask = work::Ask::Tool {
            name: "shell".to_string(),
            input: "ls".to_string(),
        };
        work.halts.insert(call, work::Halt::Asked(ask));
        let key = work::TextKey::Result { work: 1, call };
        work.results.insert(call, work::Text::stored(key, 600, Arc::new(Lost)));
        let halted = decide::Halted {
            halt: call,
            run: decide::RunId(1),
            on: None,
            at: Seq(1),
        };
        let row = halt_row(&work, decide::RunId(1), &[], (&halted, None, None)).expect("the row is drawn");
        assert_eq!(row.chars, None);
        let why = row.unreadable.unwrap_or_default();
        assert!(why.contains("cannot be read: the test lost it"), "{why}");
    }

    // The lines of a block are those of its latest version that holds something, counted as `most_lines` counts them,
    // blank lines among them and the whitespace at the end cut; a block whose file bounds no lines, and one with no
    // version that holds something, give none. Fails where an empty latest version is counted, or a block with no
    // bound is.
    #[test]
    fn a_block_with_a_bound_of_lines_gives_the_lines_of_its_latest_version_that_holds_something() {
        let at = |at: u64, empty: bool| Version {
            at,
            number: at,
            time: at,
            by: Writer::Outside,
            meaning: Some(at),
            value: None,
            said_to: None,
            chars: Some(1),
            unreadable: None,
            empty,
            reply: false,
            read: true,
            taken: false,
            replies_to: None,
        };
        let versions = [at(3, false), at(5, true)];
        let content = |place: u64| (place == 3).then(|| Arc::from("one\n\nthree\n\n"));
        assert_eq!(lines_of(true, &versions, content), Some(3));
        assert_eq!(lines_of(false, &versions, content), None);
        assert_eq!(lines_of(true, &[at(5, true)], content), None);
    }

    // A block says how many of its versions hold something and the one cell that wrote them: the cell whose runs wrote
    // every version that holds something, where one did; none where the owner wrote one of them, two cells did, or none
    // holds anything. Fails where a version that holds nothing is counted, or a block of two writers is given one.
    #[test]
    fn a_block_says_how_many_versions_hold_something_and_the_one_cell_that_wrote_them() {
        let version = |at: u64, by: Writer, empty: bool| Version {
            at,
            number: at,
            time: at,
            by,
            meaning: Some(at),
            value: None,
            said_to: None,
            chars: Some(1),
            unreadable: None,
            empty,
            reply: false,
            read: true,
            taken: false,
            replies_to: None,
        };
        let run = |cell: &str| Writer::Run {
            run: 1,
            cell: cell.to_string(),
        };
        let block = BlockId::from("plan");
        let one = Block::of(
            &block,
            vec![
                version(1, run("plan"), false),
                version(2, Writer::Owner, true),
                version(3, run("plan"), false),
            ],
        );
        assert_eq!((one.count, one.held, one.writer.as_deref()), (3, 2, Some("plan")));
        let two = Block::of(
            &block,
            vec![version(1, run("plan"), false), version(2, run("review"), false)],
        );
        assert_eq!((two.held, two.writer), (2, None));
        let owner = Block::of(
            &block,
            vec![version(1, run("plan"), false), version(2, Writer::Owner, false)],
        );
        assert_eq!((owner.held, owner.writer), (2, None));
        let none = Block::of(&block, vec![version(1, run("plan"), true)]);
        assert_eq!((none.held, none.writer), (0, None));
    }

    /// A verdict on a lot of the works 5, 6 and 7 taken by the run `run`, at the place `at`.
    fn verdict(run: u64, at: u64, outcome: work::LotOutcome, steps: u32) -> work::LotChecked {
        work::LotChecked {
            at: Seq(at),
            check: work::LotCheck {
                run: RunId(run),
                works: vec![5, 6, 7],
                commit: "a".repeat(40),
                judged: "b".repeat(40),
                outcome,
                steps,
            },
        }
    }

    /// A work whose moments are at 1000, 2000, 3000 and 3500 from the places 0, 10, 20 and 30, whose run 1 began at place 5,
    /// and which a verdict was taken on at place 25.
    fn timed_work() -> Work {
        let mut work = Work::default();
        for (from, at) in [(0, 1000), (10, 2000), (20, 3000), (30, 3500)] {
            work.moments.push(work::Moment {
                from: Seq(from),
                at: Time(at),
                launch: None,
                applied: None,
            });
        }
        work.records.push_started(decide::Started {
            run: RunId(1),
            cell: "check".into(),
            at: Seq(5),
            because: Vec::new(),
            basis: BTreeMap::new(),
        });
        work.records
            .push_lot_checks(verdict(1, 25, work::LotOutcome::Failed { red: 6 }, 2));
        work
    }

    // The lots over the bar's cells: a verdict from the start of the check's run to its verdict, as the cells the times
    // fall in; the lot the work is in now, which has no verdict yet, from when its list was written to the bar's end; a
    // verdict taken before the cells begin is left out. Fails where a lot is placed from the verdict's time alone, the
    // lot under way is missing or has a verdict, or an earlier verdict is kept.
    #[test]
    fn the_bars_lots_lie_over_the_cells_from_the_runs_start_to_the_verdict() {
        let work = timed_work();
        let tally = tally_of_work(&work);
        let now = driver::OwnLot {
            works: vec![WorkNumber(5), WorkNumber(6), WorkNumber(8)],
            at: Seq(31),
        };
        let lots = BarLot::all(&work, &tally, Some(&now), (1000, 4000)).expect("the lots are read");
        assert_eq!(
            lots,
            vec![
                BarLot {
                    from: 0,
                    to: 64,
                    works: vec![5, 6, 7],
                    result: Some(LotResult::Failed { red: 6 }),
                    steps: Some(2),
                },
                BarLot {
                    from: 80,
                    to: 95,
                    works: vec![5, 6, 8],
                    result: None,
                    steps: None,
                },
            ]
        );
        // The cells begin after the verdict's time: no lot of the work lay in them but the one it is in now.
        let later = BarLot::all(&work, &tally, None, (4001, 5000)).expect("the lots are read");
        assert_eq!(later, Vec::<BarLot>::new());
        // Where the cells begin after the run did, the lot is placed from the first cell.
        let end = BarLot::all(&work, &tally, None, (2000, 4000)).expect("the lots are read");
        assert_eq!((end[0].from, end[0].to), (0, 48));
    }

    // What the bar reads does not grow with the verdicts and starts before its cells, even with an unrelated fault.
    #[test]
    fn the_bars_lots_read_no_verdict_taken_before_its_cells() {
        let flow = flow();
        let read = |old: u64, fault: bool| {
            let mut work = Work::default();
            work.moments.push(work::Moment {
                from: Seq(0),
                at: Time(1000),
                launch: None,
                applied: None,
            });
            // Each old verdict has the run that took it, so that reading one is no fault but is counted.
            for n in 1..=old {
                work.records.push_started(decide::Started {
                    run: RunId(n),
                    cell: "check".into(),
                    at: Seq(2 * n - 1),
                    because: Vec::new(),
                    basis: BTreeMap::new(),
                });
                work.records
                    .push_lot_checks(verdict(n, 2 * n, work::LotOutcome::Passed, 0));
            }
            work.moments.push(work::Moment {
                from: Seq(2000),
                at: Time(5000),
                launch: None,
                applied: None,
            });
            work.records.push_started(decide::Started {
                run: RunId(900),
                cell: "check".into(),
                at: Seq(2001),
                because: Vec::new(),
                basis: BTreeMap::new(),
            });
            work.records
                .push_lot_checks(verdict(900, 2002, work::LotOutcome::Passed, 0));
            if fault {
                work.records.push_rounds(decide::Round {
                    run: RunId(901),
                    at: Seq(2003),
                });
            }
            let decision = decide::decide(&flow.flow, &work.records);
            assert_eq!(
                matches!(decision, Decision::Fault(decide::RecordFault::UnknownRun(RunId(901)))),
                fault
            );
            let tally = tally_of_work(&work);
            let before = decide::entries_read();
            let lots = BarLot::all(&work, &tally, None, (4000, 6000)).expect("the lots are read");
            assert_eq!(lots.len(), 1, "only the verdict inside the cells");
            assert_eq!((lots[0].from, lots[0].to), (48, 48));
            decide::entries_read() - before
        };
        assert_eq!(read(20, false), read(400, false));
        assert_eq!(
            read(20, true),
            read(400, true),
            "an unrelated fault leaves the read bounded"
        );
    }

    // A verdict or a start of a run that the records give no time, or a verdict whose run never started, is a fault of the
    // records and is said, not taken as a work in no lot. Fails where it is left out of the lots as though it were none.
    #[test]
    fn a_verdict_the_records_give_no_time_or_whose_run_never_started_is_refused() {
        let mut untimed = Work::default();
        untimed
            .records
            .push_lot_checks(verdict(1, 4, work::LotOutcome::Passed, 0));
        let Broken(said) = BarLot::all(&untimed, &Tally::default(), None, (0, 2000)).expect_err("a verdict has a time");
        assert!(said.contains("has no time"), "{said}");
        let mut unstarted = Work::default();
        unstarted.moments.push(work::Moment {
            from: Seq(0),
            at: Time(1000),
            launch: None,
            applied: None,
        });
        unstarted
            .records
            .push_lot_checks(verdict(7, 4, work::LotOutcome::Passed, 0));
        let Broken(said) = BarLot::all(&unstarted, &Tally::default(), None, (0, 2000)).expect_err("a run has a start");
        assert!(said.contains("run 7 never started"), "{said}");
    }

    // The lot the work is in now is none where its latest verdict was taken after the list was written, which gives the
    // lot as a verdict; and the list while no verdict is later. Fails where the lot is given twice, as a verdict and as
    // the lot under way, or is lost before any verdict is taken.
    #[test]
    fn a_lot_with_a_verdict_is_not_also_the_lot_the_work_is_in_now() {
        let work = timed_work();
        let own = |at: u64| {
            Some(driver::OwnLot {
                works: vec![WorkNumber(5), WorkNumber(6), WorkNumber(7)],
                at: Seq(at),
            })
        };
        assert_eq!(
            lot_now(&work, &own(20)),
            None,
            "the verdict at 25 came after the list at 20"
        );
        assert_eq!(
            lot_now(&work, &own(26)).map(|lot| lot.works),
            Some(vec![WorkNumber(5), WorkNumber(6), WorkNumber(7)]),
            "the list written at 26 has no verdict yet"
        );
        assert_eq!(lot_now(&work, &None), None);
    }

    // A lot on the bar is given to the page in the form it reads: its keys in camel case, the result a kind with the red
    // work where it has one, and no result or steps for the lot the work is in now. Fails where the page and the engine
    // name a key differently, which no type check across them would find.
    #[test]
    fn a_lot_on_the_bar_is_given_to_the_page_in_the_form_it_reads() {
        let judged = BarLot {
            from: 1,
            to: 2,
            works: vec![5, 6, 7],
            result: Some(LotResult::Failed { red: 6 }),
            steps: Some(2),
        };
        assert_eq!(
            serde_json::to_value(&judged).expect("a lot on the bar is data"),
            serde_json::json!({
                "from": 1, "to": 2, "works": [5, 6, 7], "result": { "kind": "failed", "red": 6 }, "steps": 2,
            })
        );
        let now = BarLot {
            result: None,
            steps: None,
            ..judged
        };
        assert_eq!(
            serde_json::to_value(&now).expect("a lot on the bar is data"),
            serde_json::json!({ "from": 1, "to": 2, "works": [5, 6, 7], "result": null, "steps": null })
        );
    }

    // The CLI reads a paged reply. It can read the older diagnostic fields on their own, and keeps the first prompt
    // and the cache read as separate values when the reply gives both. The first page reads its share of the omitted
    // rounds in first-try order from the snapshot taken before another round was added.
    #[test]
    fn a_fork_page_reads_older_diagnostics_and_keeps_the_request_time_rounds() {
        let paged = serde_json::json!({
            "into": "found", "answer": null, "text": "", "usdMicros": 1, "read": 90, "held": 100, "expired": null,
            "round": [7, 1], "later": [], "kept": "/k/7-1.fork.1.answer", "account": "work", "instead": null,
            "remaining": 0,
        });
        let page: ForkPage = serde_json::from_value(paged).expect("the page with older diagnostics is read");
        assert_eq!(
            (page.read, page.first_context, page.compacted_first),
            (Some(90), None, false)
        );

        let mut outline = flow::Outline::of(&repo_flows::deliver());
        outline.cells[0].agent = true;
        outline.cells[0].line = Some("engineer".to_string());
        let run = decide::RunId(7);
        let another = decide::RunId(8);
        let mut work = work::Work::default();
        for (run, at) in [(run, 1), (another, 2)] {
            work.records.push_started(decide::Started {
                run,
                at: decide::Seq(at),
                cell: outline.cells[0].id.clone(),
                because: Vec::new(),
                basis: Default::default(),
            });
        }
        let add_round = |work: &mut work::Work, run, round, at| {
            work.records.push_rounds(decide::Round {
                run,
                at: decide::Seq(at),
            });
            work.records.push_returned(decide::Returned {
                run,
                at: decide::Seq(at + 3),
                ended: decide::Ending::CameBack,
                calls_line: None,
                failed: None,
            });
            for attempt in 1..=2 {
                work.ran.push(work::Ran {
                    run,
                    round,
                    attempt,
                    at: decide::Seq(at + attempt as u64),
                    on: work::RanOn {
                        program: "claude".to_string(),
                        level: "1".to_string(),
                        model: "model".to_string(),
                        effort: None,
                        directory: None,
                        account: None,
                    },
                });
            }
        };
        add_round(&mut work, run, 1, 4);
        add_round(&mut work, another, 1, 8);
        add_round(&mut work, run, 2, 12);
        for round in 3..=42 {
            add_round(&mut work, run, round, 4 * (round as u64 + 1));
        }
        let as_named = |_: &str, model: &str| model.to_string();
        work.records.push_rounds(decide::Round {
            run: another,
            at: Seq(176),
        });
        let mut tally = Tally::of_outline(&outline, &work, &as_named);
        let before_append = tally.id();
        let (_, later) = tally.fork_origin(&work, run, 1).expect("the origin");
        work.ran.push(work::Ran {
            at: Seq(177),
            run: another,
            round: 2,
            ..work.ran[0].clone()
        });
        tally.catch_up_outline(&outline, &work, &as_named);
        assert_eq!(tally.id(), before_append, "the fork index caught up without rebuilding");
        let (_, current) = tally.fork_origin(&work, run, 1).expect("the origin");
        assert_eq!(current.iter().last(), Some((another, 2)));
        let forked = service::Forked {
            into: "found".to_string(),
            answer: None,
            text: "The program's unstructured text.".to_string(),
            diagnostic: service::ForkDiagnostic::started(service::ForkProgress {
                end: service::ForkEnd::PlainText,
                question_calls: None,
                problem: None,
            }),
            took: work::Took::NOTHING,
            read: Some(9_000),
            first_context: Some(9_100),
            compacted_first: true,
            held: Some(10_000),
            expired: None,
            round: (decide::RunId(7), 1),
            kept: "/k/7-1.fork.1.answer".to_string(),
            account: "work".to_string(),
            instead: None,
            usage: Vec::new(),
            account_addition: None,
            left: 0,
            on: None,
        };
        let before = decide::entries_read();
        let page = ForkPage::of(
            forked,
            service::ForkLaterPage {
                round: (run, 1),
                page: later.first_page(),
                next: Some(service::ForkLaterMark {
                    work: WorkNumber(3),
                    round: (run, 1),
                    through: later.through().expect("the last first try"),
                    offset: 20,
                }),
            },
        );
        assert_eq!(
            decide::entries_read() - before,
            20,
            "the first page reads only its 20 omitted rounds"
        );
        let first_page: Vec<_> = std::iter::once((8, 1))
            .chain((2..=20).map(|round| (7, round)))
            .collect();
        assert_eq!(page.omitted.rounds, first_page);
        assert_eq!(page.omitted.remaining, 22);
        let mark = page.omitted.next.as_deref().expect("the next page");
        let mark = fork_later_mark(mark).expect("the mark");
        assert_eq!(mark.through, later.through().expect("the last first try"));
        let resumed = tally
            .fork_later_page(&work, mark.round, mark.through, mark.offset)
            .expect("the next page");
        assert_eq!(resumed.rounds, (21..=40).map(|round| (run, round)).collect::<Vec<_>>());
        assert_eq!(resumed.remaining, 2);
        assert_eq!(
            (page.read, page.first_context, page.compacted_first),
            (Some(9_000), Some(9_100), true)
        );
        let sent = serde_json::to_value(&page).expect("a page is data");
        assert!(sent["answer"].is_null());
        assert_eq!(sent["text"], "The program's unstructured text.");
        assert_eq!(sent["firstContext"], 9_100);
        assert_eq!(sent["compactedFirst"], true);
    }

    #[test]
    fn a_cli_that_can_read_fork_pages_sends_a_field_older_engines_refuse() {
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct OldForkAsked {
            round: Option<usize>,
            question: String,
            into: String,
        }

        let older = r#"{"round":1,"question":"Why?","into":"found"}"#;
        let old: OldForkAsked = serde_json::from_str(older).expect("the old request");
        assert_eq!(
            (old.round, old.question.as_str(), old.into.as_str()),
            (Some(1), "Why?", "found")
        );
        let mut asked: ForkAsked = serde_json::from_str(older).expect("the new engine reads the old request");
        assert!(!asked.paged_later_rounds);
        asked.paged_later_rounds = true;
        let body = serde_json::to_vec(&asked).expect("the new request");
        let why = serde_json::from_slice::<OldForkAsked>(&body)
            .err()
            .expect("the old engine refuses the new request");
        assert!(why.to_string().starts_with("unknown field `pagedLaterRounds`"));
    }

    #[test]
    fn both_fork_replies_refuse_incomplete_paging_metadata() {
        let cases = [
            (
                serde_json::json!({"round": [7, 1], "later": [[8, 1]]}),
                "missing field `remaining`",
            ),
            (
                serde_json::json!({"round": [7, 1], "later": [[8, 1]], "remaining": 1}),
                "The fork page reports more omitted rounds without a continuation mark.",
            ),
            (
                serde_json::json!({"round": [7, 1], "later": [[8, 1]], "remaining": 1, "next": ""}),
                "The fork page reports more omitted rounds without a continuation mark.",
            ),
        ];
        let mut actual = Vec::new();
        let mut expected = Vec::new();
        for (page, reason) in cases {
            let mut first = serde_json::json!({"into": "found", "text": "", "usdMicros": 1, "kept": "fork.output", "account": "work"});
            first
                .as_object_mut()
                .expect("the fork reply is an object")
                .extend(page.as_object().expect("the page is an object").clone());
            actual.push(
                serde_json::from_value::<ForkPage>(first)
                    .map(|_| ())
                    .map_err(|why| why.to_string()),
            );
            actual.push(
                serde_json::from_value::<ForkLaterPage>(page)
                    .map(|_| ())
                    .map_err(|why| why.to_string()),
            );
            expected.extend([Err(reason.to_string()), Err(reason.to_string())]);
        }
        assert_eq!(actual, expected);
    }

    // The page names the overseer among the givers of what a work waits for, in the client's `stateOf`, and `wait` gives
    // the overseer a line for the work: both read the same cases, kept in `waits-overseer.json`, where each says whether
    // the work waits for the overseer. Here the engine's state is checked, and the engine's reading, which the line is
    // given by. Fails where a case's state is another, or where the engine's reading of what the work waits for differs
    // from the case's `overseer`, the page's reading being held to the same file by `words.test.ts`.
    #[test]
    fn the_overseer_the_page_names_among_the_givers_is_the_overseer_the_engine_gives_the_step_to() {
        #[derive(Deserialize)]
        struct Case {
            name: String,
            state: State,
            #[serde(default)]
            waits: Vec<Wait>,
            now: Now,
            overseer: bool,
        }
        fn asked(waited: &Waited) -> decide::Waited {
            let precondition = |test: &str, by: Vec<decide::Maker>| decide::Waited::Precondition {
                on: decide::Condition::Is {
                    block: test.into(),
                    value: "x".to_string(),
                },
                by,
            };
            match waited {
                Waited::Precondition { test, by, .. } => precondition(
                    test,
                    by.iter()
                        .map(|maker| match maker {
                            Maker::Owner => decide::Maker::Owner,
                            Maker::Outside { source } => decide::Maker::Outside { source: source.clone() },
                            Maker::Cell { cell } => decide::Maker::Cell {
                                cell: cell.as_str().into(),
                            },
                        })
                        .collect(),
                ),
                Waited::Items { .. } => precondition(
                    "dependencies",
                    vec![decide::Maker::Outside {
                        source: driver::DEPENDENCIES.to_string(),
                    }],
                ),
                other => panic!("a case waits for what the cases do not say yet: {other:?}"),
            }
        }
        let cases: Vec<Case> =
            serde_json::from_str(include_str!("../tests/waits-overseer.json")).expect("the cases are read");
        assert!(cases.iter().any(|case| case.overseer) && cases.iter().any(|case| !case.overseer));
        for case in cases {
            assert_eq!(State::of(&case.now, &case.waits, &[]), case.state, "{}", case.name);
            let Now::Waits { on, .. } = &case.now else {
                panic!("{}: a case is a wait", case.name);
            };
            let on: Vec<decide::Waited> = on.iter().map(asked).collect();
            assert_eq!(
                driver::attention::waits_for_the_overseer(&on),
                case.overseer,
                "{}",
                case.name
            );
        }
    }

    // The windows said with a wait are those of the account its cause was found under: the checked one's where the
    // check says the cause, else the round's. Fails where the round's account's windows are said for another.
    // Microseconds.
    #[test]
    fn the_windows_said_with_a_wait_are_those_of_the_account_its_cause_was_found_under() {
        let refused = BTreeMap::from([
            ("first".to_string(), vec!["five_hour".to_string()]),
            ("second".to_string(), vec!["seven_day".to_string()]),
        ]);
        let wait = |holds| Outage {
            service: Service::Agents,
            failure: Failure::UsageLimit,
            why: "limit".to_string(),
            work: 1,
            run: 1,
            round: 1,
            since: 0,
            checked: Some(Checked {
                at: 1,
                taken: 1,
                found: Found::Down {
                    failure: Failure::UsageLimit,
                    why: "limit".to_string(),
                },
                account: Some("second".to_string()),
            }),
            until: Until::Checked { at: 2 },
            holds,
            first: None,
            may_move: false,
            unchecked: false,
            account: Some("first".to_string()),
            own: false,
            resets: None,
            windows: Vec::new(),
        };
        assert_eq!(wait(true).with_windows(&refused).windows, ["seven_day"]);
        assert_eq!(wait(false).with_windows(&refused).windows, ["five_hour"]);
    }
}
