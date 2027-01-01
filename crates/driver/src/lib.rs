//! The loop of the engine, for every work.
//!
//! The engine's own loop takes one thing that happened to one work and holds nothing (crate `engine`). The driver is
//! what takes the things that happen, in order, for all the works: it gives each to the
//! engine's loop for the work it happened to, keeps what the loop added in the store before anything is done about it,
//! and gives back what is to be done outside, as data. Whatever carries those out (the agents, the engine's own acts,
//! the tools) says what came of each by calling the driver again; the driver calls nothing outside but the store, and
//! reads no clock (principle `outside-behind-interfaces`).
//!
//! What happens to one work reaches another only as a write of a block of the other. The driver is itself what writes
//! one such block: the block of a flow whose source is [`DEPENDENCIES`] says whether the work still waits for the
//! items its item depends on: it waits for each until its work has ended, whether merged, completed without changes or
//! cancelled, a dependency on a cancelled item holding as one on a merged item does. The driver writes it as the item
//! is added, whenever one of those items ends or is reopened, and, on opening, wherever the block and what it stands
//! for have come apart; it writes no block of a work that has ended. A work whose flow has no such block waits for no
//! item.
//!
//! Whoever plans the work changes items after they were added, several at once all or none, each change saying why:
//! an item's title, level, tags and what it depends on, until its work ends; its cancel; and the reopening of a
//! cancelled item ([`Driver::change`], module [`changes`]). A change of an item is kept as a record of the item's own, a
//! cancel and a reopen as the work's; a change of what an item depends on writes the work's block of [`DEPENDENCIES`]
//! anew, as an add does, and a work that has started waits where it stands for the items it depends on that have not
//! ended. A project's architect makes its acts on the project's items in batches, each the call of a tool, all of a
//! batch or none, kept with the call's result ([`batch`]).
//!
//! The driver writes the block of a flow whose source is [`START`] as the work first comes to run, its item in the
//! running scope and not on hold, with nothing of it started, or, reopened, first comes to run since, so that the cell
//! it runs, the work's start, is entered and makes the place the work is done in again.
//!
//! As a line of a work begins a new session, the driver records it, and the line goes on in it; when a line begins one
//! is the installation's [`Policy`], worked out of the work's records, and of what the carriers say a new session of the
//! line would begin with, after each thing that happens and before the walk (module [`sessions`]). Where a cell of the
//! line is given the block of [`SESSION`], the driver writes it in the same step, saying why.
//!
//! What another source outside the works says of a project, such as the head of the project's main branch, the driver
//! is told ([`Driver::outside`]), and writes into the block of that source of each work of that project's items that
//! has not ended, where the block does not say it already. An item belongs to one project, and may depend on an item
//! of another: the block of [`DEPENDENCIES`] waits for it as for any other. What is told a project's architect, such as
//! the owner's words in the talk of one of its items, the driver adds as an entry of a record, beside those before it,
//! to the work of the project's root ([`entries`]).
//!
//! The driver is also the scheduler: it alone sees every work, and so it works out what holds back every work at once
//! and gives each work's loop that room ([`Room`]). What runs is the running scope the owner opens and closes, less the
//! items on hold, written into each work as its block of [`RUNNING`] ([`running`]): after a stop the scope is empty, so
//! that nothing begins a round until the owner opens it, unless the stop chose to leave it as it stood
//! ([`Driver::open`]). The engine pauses a work by its own pause after a fault, which a person lets on. Each project has
//! slots of its own, which bound how many of its started works run at once; no project's works wait for another's
//! slots. A work holds a slot from its first round of a cell that takes one until it ends, whatever it waits for
//! meanwhile, and gives it back only as its item comes to be on hold, outside the scope or waiting for items it depends
//! on. A slot that comes free goes first to the project's works that have begun and gave theirs back, then to those
//! that would begin a round that takes one, each in the project's order of its items, so that what was begun is
//! carried on before something new begins. A work of a project the slots do not name, or of no project, is bounded by
//! no slots: its round is begun, and its carrier refuses it, saying its project is none the installation carries out,
//! which pauses it with that reason rather than leaving it to wait for a slot that never comes. No work waits for a
//! slot while one of its project is free: each call gives away what came free before it returns. The driver opens with
//! each project's slots and is given a project's again whenever the owner changes them ([`Driver::set_slots`]): slots
//! added go at once to the project's works that wait for one, in the project's order; with fewer, no work that holds
//! one gives it back, and none of the project's begins until fewer are held than it has slots.
//!
//! The works of a project take turns to check and merge, a lot at a time ([`turn`], [`lot`]). Whose turn it is in a
//! project is worked out from the records of its works: the works that hold the turn, which each does from a round of a
//! cell that takes it while its walk stays at such cells or at the engine's own acts, with the works the list of their
//! lot names; else the works first in the queue for it ([`lot`]): those put first by hand, then those that have wanted
//! it longest, the lower number first where two began to want it at one time, as many as the project's declaration lets
//! be in a lot. A work whose turn it is not waits for it in its walk, as for a slot; the work whose turn it is, where
//! it has no round under way, is looked at each time something was kept, as the free slots are given, so that it begins
//! its round the moment the work before it lets go.
//!
//! What happens to one work also reaches every other where a round of an agent failed for a cause outside every work,
//! such as the account's usage limit: no agent's round of any work begins while that wait stands ([`outage`]). It is
//! worked out from the records of every work, and given to the engine's loop for each work as a [`Gate`] in its
//! [`Hold`]; once it changes, every work is looked at again. When the outside is to be checked, and the acts' host
//! looked at, is the driver's to say ([`Driver::wake`]) and its caller's, which reads the clock and reaches the
//! outside, to tell it with what the check or the look found ([`Driver::tick`]).
//!
//! The accounts the agents' program may run under are the engine's own state, kept in
//! the store as the owner adds, removes and takes them ([`accounts`]). Every round is handed out with the account in
//! use as it is handed out, none where none is, a keep-warm ping runs under it ([`warm`]), and a check of the outside
//! is taken under it; a usage limit is its account's own ([`outage`]), and taking another account drops what the checks
//! found and has the outside checked at once. Where the owner lets it, the engine takes another account itself at a usage
//! limit, once a check under that account found it well, and records that it did ([`outage::move_on`]). What the agents'
//! service last said of each account's usage is kept beside them in memory and holds the account while a refusal stands.
//!
//! What the driver holds of a work in memory is what the store holds of it: a work is saved each time it grows, and
//! what is to be done is given out only once the store holds the entries that say so. Stopped at any moment and
//! [opened](Driver::open) again, the driver gives again everything that was to be done and is not known as done
//! (principle `effects-known-as-done`). When the store fails the driver stops: it gives the fault to every later call
//! and shows nothing more of the works, which it may hold otherwise than the store does, and is to be opened again
//! (principle `nothing-passes-for-normal`).
//!
//! What needs whoever plans the work, read from the records of every work, each since when it stands, is [`attention`];
//! what a work waits on the owner for, defined once for everything that counts or shows it, is [`owner`].
//!
//! The driver alone sees every work, so it is also what judges by history (principle `judged-by-own-history`): it
//! gathers what the rounds of every work on a flow came to ([`history`]), and gives each round the lines it is judged
//! by as it runs. It gives the keep-warm pings of the sessions as their time comes, each by its own last call and none
//! while a round of its own line is under way, as many as the prices of the session's model make worth it, which the
//! work's own reports of what its calls cost tell ([`prices`]), the time being among what it asks to be told
//! ([`warm`]); it tells a
//! round that missed its session's prompt cache from the records ([`cache`]); and it tells how each round and each
//! call of a tool went against the lines of its history, which stops nothing ([`judged`]).
//!
//! It keeps, while a round or a call is under way, where it stands as what carries it out says as it goes ([`along`]).

#![cfg_attr(
    test,
    allow(clippy::disallowed_methods, reason = "the tests start programs of their own")
)]
#[cfg(test)]
#[macro_use]
extern crate test_support;

pub mod accounts;
/// The early run asked of the works next in line.
pub mod ahead;

/// The check asked of a waiting work before its turn.
pub mod precheck;

pub mod along;

pub mod attention;

pub mod batch;

pub mod budget;

pub mod cache;

pub mod changes;

pub mod entries;

#[doc(hidden)]
pub mod fork_reads;

pub mod held_all;

pub mod history;

mod texts_left;
pub use texts_left::TextsLeft;

pub mod judged;

pub mod load;

pub mod lot;
mod merge_first;
pub mod mq;

pub mod machine_fault;

pub mod main_line;

pub mod conversation;
pub mod news;

pub mod nightly;

pub mod owner;

pub mod prices;

pub mod red_main;

pub mod requests;

mod refused;
mod running;

pub mod sessions;

pub mod time;
/// What the times of the project's tests and jobs say, by the history of their own kind.
pub mod timed;

mod turn;

mod ceilings;
pub mod usage;

pub mod versions;

mod left;
pub mod warm;
mod works;
pub use left::{Page, PageOf};
mod readings;

pub mod watched;
pub use watched::{CheckedOwnerWait, OwnerWaitStatus, UncheckedWait};

use std::cell::{Cell, Ref, RefCell, RefMut};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, OnceLock};

pub mod outage;

pub use accounts::{Accounts, Instead, Live, Moved};
pub use along::{Along, Figure, Going, Queued, Reported, TurnHeld, Under};
use decide::run::Failure;
use decide::{
    BlockId, CellId, Decision, End, HaltId, Holder, Outsider, Pauser, Room, Seq, TurnWait, View, begun, decide,
};
use engine::{Effect, Event, Gate, Hold, Refused, handle_held, handle_then, held, sends_back};
use flow::Compiled;
use flow::agents::fill;
pub use outage::{
    Candidate, Check, Checked, Found, LatestLimit, Limit, Move, Outage, OutsideFailure, OutsideSpan, Service, Until,
};
pub use refused::{Lacks, Source, clause as refused_clause, hold_words, no_one_clause, record_fault_words};
pub use running::{Awaited, Layer, Layered, Opened, OpenedProject, Ordered};
use store::{
    AccountAct, AccountKind, AccountRecord, AccountTaker, Change, Continues, Dependents, First, Item, ItemChange,
    ItemNumber, Mains, NewObservation, OnRestart, StopAct, StopRecord, Storage, WorkHead, WorkNumber,
};
pub use turn::Lent;
use turn::{Turned, Turns};
use versions::Installed;
pub use versions::{Misread, On};
use work::timed::NamedTest;
use work::{Acted, Actor, Ask, Halt, KeptTime, LaunchId, Moment, Taken, Time, TurnSpan, Work};
use works::Works;

pub use budget::Budget;
pub use ceilings::CeilingHold;
pub use changes::{Asked, Children, Crowded, Node, NotMade, NotMain, Orphan, Planned, Unchangeable, parentless};
pub use engine::{BETWEEN, TEXT};
pub use held_all::{HeldAll, HeldChanged};
pub use history::HISTORY_SAMPLES;
pub use sessions::{Policy, SESSION, SESSION_WORDS, Warm};
pub use store::Detour;
pub use usage::{LOOK_AFTER_MS, Limited, ProgramRead, Said, Usage, Usages, Window};

/// The source of the blocks the driver writes: whether the items the work's item depends on have ended. Such a
/// block is a choice of [`WAITING`] and [`READY`], or, in a flow written before a work could complete without changes,
/// of [`WAITING`] and [`MERGED`].
pub const DEPENDENCIES: &str = "dependencies";
/// The value of a [`DEPENDENCIES`] block while an item the work's item depends on has not ended.
pub const WAITING: &str = "waiting";
/// The value of a [`DEPENDENCIES`] block, in a flow written before a work could complete without changes, once every
/// item the work's item depends on has ended, or it depends on none.
pub const MERGED: &str = "merged";
/// The dependency block's affirmative value when every dependency has ended.
pub const READY: &str = "ready";
/// The texts the engine fills for a block of [`DEPENDENCIES`], besides the text of the value it writes: the first line
/// where the item depends on none, a dependency's line with its title and without it, and a word for each way a
/// dependency stands: merged, completed without changes, cancelled, or not ended.
pub const DEPENDENCIES_WORDS: [&str; 8] = [
    WAITING,
    NONE,
    ITEM,
    ITEM_UNTITLED,
    STATE_MERGED,
    STATE_COMPLETED,
    STATE_CANCELLED,
    STATE_OPEN,
];
/// The first line of a [`DEPENDENCIES`] block of an item that depends on none.
const NONE: &str = "none";
/// The line of a [`DEPENDENCIES`] block for one dependency, with its title.
const ITEM: &str = "item";
/// The same, of a dependency whose title the driver does not hold.
const ITEM_UNTITLED: &str = "item_untitled";
const STATE_MERGED: &str = "state_merged";
const STATE_COMPLETED: &str = "state_completed";
const STATE_CANCELLED: &str = "state_cancelled";
const STATE_OPEN: &str = "state_open";

/// The source of the block the driver writes of whether the work's item runs: [`RUNNING_NOW`] while it is in the
/// running scope and not on hold, [`ON_HOLD`] while it is on hold, [`OUT`] while it is outside the scope
/// ([`store::standing`]). A value but the first holds back the work's rounds ([`decide::Decision::Stopped`]).
pub const RUNNING: &str = "running";
/// The value of a [`RUNNING`] block while the work's item is in the running scope and not on hold: its default.
pub const RUNNING_NOW: &str = "running";
/// The value of a [`RUNNING`] block while the work's item is on hold.
pub const ON_HOLD: &str = "on_hold";
/// The value of a [`RUNNING`] block while the work's item is outside the running scope and not on hold.
pub const OUT: &str = "out";

/// The file of a block of [`RUNNING`] that a flow of the tests declares, as every flow of the repository has one: its
/// values, the one that lets the work run its default, written by the engine's source of it, and holding back the
/// work's rounds while it says the item does not run.
#[cfg(test)]
pub(crate) const RUNNING_BLOCK_FILE: (&str, &str) = (
    "blocks/running.toml",
    "values = [\"running\", \"on_hold\", \"out\"]\ndefault = \"running\"\nfrom = \"running\"\nholds_rounds = true\n\
     writes = { running = \"The item runs.\", on_hold = \"On hold by the hold of {item}: {reason}\", \
     out = \"The item is outside the running scope.\" }\n",
);

/// Why each item an item is added under comes to depend on it, as the changes the add makes of them say.
pub const ADDED_UNDER: &str = "It was added under this item.";

/// The source of the block the engine writes where the work's head is read or a round hands one in: each file of the
/// project's expected values the work's branch changes, with the reason the work gave for it.
pub const EXPECTED_FILES: &str = "expected_files";

/// The words the datum [`EXPECTED_FILES`]' definition gives in its `writes`, each a text the engine fills.
pub const EXPECTED_WORDS: [&str; 2] = ["file", "none"];

/// The source of the block the engine writes of the protected files a work's branch changes, each with why the work
/// says the change is needed.
pub const PROTECTED_REASONS: &str = "protected_reasons";

/// The words the datum [`PROTECTED_REASONS`]' definition gives in its `writes`; `no_reason` stands for the reason of a
/// file the owner let merge with none.
pub const PROTECTED_WORDS: [&str; 3] = ["file", "none", "no_reason"];

/// The source of the block the driver writes as a work comes to run: its item runs, in the running scope and not on
/// hold, with nothing of the work started. The block has no content to speak of; its version is what runs the cell that
/// starts the work.
pub const START: &str = "start";

/// The source of the blocks the engine writes as the head of a project's main branch changes: each work of the
/// project's items that has not ended is told the head, and the check before its merge runs again on it.
pub const MAIN: &str = "main";

/// The head of main that the block of [`MAIN`] says in `content`, as the flow writes it; the whole text where the flow
/// gives that block no words.
fn main_head(flow: &Compiled, content: &str) -> Option<String> {
    let (_, declared) = (flow.blocks.iter()).find(|(_, b)| b.writers.outside.as_deref() == Some(MAIN))?;
    match declared.writes.get(TEXT) {
        Some(text) => flow::agents::filled_place(text, content, "head").map(str::to_string),
        None => Some(content.trim().to_string()),
    }
}

/// The source of the block the driver writes as the owner switches whether the architects answer the questions put to
/// the owner: each work whose flow has such a block, the work of a project's root, is told how the switch stands, in
/// the block's text `on` or `off`.
pub const ANSWERING: &str = "answering";

/// The texts the engine fills for a block of [`ANSWERING`]: what it says while the switch is on, and while it is off.
pub const ANSWERING_WORDS: [&str; 2] = ["on", "off"];

/// The values the driver writes of whether a work leads the queue (module `merge_first`), each with the text of its name.
const MERGE_FIRST_VALUES: [&str; 1] = [merge_first::LEADS];

/// The texts the engine fills for the blocks of each source it writes, which a block of that source gives in its
/// `writes` (what [`flow::Has::texts`] holds): the words of [`DEPENDENCIES_WORDS`], the three values
/// of [`RUNNING`], the `text` of [`START`], of [`MAIN`] and of [`engine::handed_in::HANDED_IN`], the `text` and
/// `between` of [`lot::LOT`] and of [`ahead::AHEAD`], the words of [`precheck::PRECHECK`], the `on` and `off` of [`ANSWERING`], the words of [`SESSION`], the two values and
/// `between` of [`engine::asked::ASKED`], the words of the datum of the tests' times and of the calls of `run_tests`
/// and of `fork`, and those of the datum of the changed files of the project's expected values; the `text` of an entry
/// of the owner's words in the talks of a project's items and of what other projects' architects said
/// ([`entries::TALKS`], [`entries::ARCHITECTS`]); and the words of an entry of what happened in a project
/// ([`entries::HAPPENED`], [`watched::HAPPENED_WORDS`]).
pub fn texts() -> BTreeMap<String, Vec<String>> {
    use engine::asked::{ANSWERED, ASKED, WAITING as UNANSWERED};
    use engine::handed_in::HANDED_IN;
    let keys = |keys: &[&str]| keys.iter().map(|key| key.to_string()).collect::<Vec<_>>();
    let sources: [(&str, Vec<String>); 22] = [
        (DEPENDENCIES, keys(&DEPENDENCIES_WORDS)),
        (RUNNING, keys(&[RUNNING_NOW, ON_HOLD, OUT])),
        (START, keys(&[TEXT])),
        (MAIN, keys(&[TEXT])),
        (lot::LOT, keys(&[TEXT, BETWEEN])),
        (ahead::AHEAD, keys(&[TEXT, BETWEEN])),
        (
            precheck::PRECHECK,
            keys(&[
                precheck::RUN,
                precheck::DELIVER,
                precheck::FOLLOW,
                precheck::ONE,
                precheck::ALONE,
                BETWEEN,
            ]),
        ),
        (ANSWERING, keys(&ANSWERING_WORDS)),
        (
            entries::OWNER_WAITS,
            keys(&[
                "entry",
                "woken",
                "overseer_wrote",
                "architect_wrote",
                "item_wrote",
                "item_ended",
            ]),
        ),
        (SESSION, keys(&SESSION_WORDS)),
        (ASKED, keys(&[ANSWERED, UNANSWERED, BETWEEN])),
        (HANDED_IN, keys(&[TEXT])),
        (timed::TEST_TIMES, keys(&timed::WORDS)),
        (timed::TEST_RUNS, keys(&timed::RUNS_WORDS)),
        (timed::FORK_RUNS, keys(&timed::FORK_RUNS_WORDS)),
        (EXPECTED_FILES, keys(&EXPECTED_WORDS)),
        (PROTECTED_REASONS, keys(&PROTECTED_WORDS)),
        (entries::TALKS, keys(&entries::TALKS_WORDS)),
        (flow::CONVERSATION, keys(&[TEXT, engine::spoken::HEADER])),
        (entries::ARCHITECTS, keys(&entries::ARCHITECTS_WORDS)),
        (entries::HAPPENED, keys(&watched::HAPPENED_WORDS)),
        (flow::MERGE_FIRST, keys(&MERGE_FIRST_VALUES)),
    ];
    sources
        .into_iter()
        .map(|(source, keys)| (source.to_string(), keys))
        .collect()
}

/// The values the engine writes into the blocks of each source it writes as choices, which a block of that source
/// offers (what [`flow::Has::values`] holds): the two of [`engine::asked::ASKED`], the yes of
/// [`engine::handed_in::HANDED_IN`], the only one the engine writes, and the three of [`RUNNING`]. The two of
/// [`DEPENDENCIES`] are held to as the driver opens ([`Driver::open`]), which holds the block to being written by the
/// driver alone as well.
pub fn values() -> BTreeMap<String, Vec<String>> {
    use engine::asked::{ANSWERED, ASKED, WAITING as UNANSWERED};
    use engine::handed_in::{HANDED_IN, YES};
    let values = |values: &[&str]| values.iter().map(|value| value.to_string()).collect::<Vec<_>>();
    BTreeMap::from([
        (ASKED.to_string(), values(&[ANSWERED, UNANSWERED])),
        (HANDED_IN.to_string(), values(&[YES])),
        (RUNNING.to_string(), values(&[RUNNING_NOW, ON_HOLD, OUT])),
        (flow::MERGE_FIRST.to_string(), values(&MERGE_FIRST_VALUES)),
    ])
}

/// The texts the engine fills for the blocks of a source outside a work only where a cell writes the block (what
/// [`flow::Has::cell_texts`] holds): each kind of version of a cell's questions.
pub fn cell_texts() -> BTreeMap<String, Vec<String>> {
    let questions: Vec<String> = engine::asked::Entry::ALL.iter().map(|e| e.key().to_string()).collect();
    BTreeMap::from([(flow::ANSWER.to_string(), questions)])
}

/// The texts the engine fills for the blocks of a source outside a work only where the block turns to the cells it
/// runs (what [`flow::Has::turning_texts`] holds): the headers of the owner's messages to a line while the work is
/// held back and once the line replied.
pub fn turning_texts() -> BTreeMap<String, Vec<String>> {
    let headers = [engine::spoken::HELD_BACK, engine::spoken::REPLIED].map(str::to_string);
    BTreeMap::from([(flow::CONVERSATION.to_string(), headers.to_vec())])
}

/// What is wrong with the flow for the words the engine says to the owner, each in words with the file that says them:
/// the words beside the flows ([`flow::waits_file`]) give every reason the engine says to the owner, every reason it
/// pauses a work with, every cause it gives for a work that refuses what happens to it, and every text of the
/// observation it adds for a work that had ended or is being stopped; and a block of [`START`] or of [`SESSION`] is no
/// choice, what begins a work or a session being written with no value. The texts it writes into the blocks of a flow
/// are checked as the flow is compiled ([`texts`], [`cell_texts`]). A flow with any of these is not run.
pub fn faults(flow: &Compiled) -> Vec<String> {
    let mut faults = Vec::new();
    // What begins a work, and what tells that a session begins, is written with no value, so that a block of it that is
    // a choice would refuse every start, or every step of a work as its line begins a new session.
    for (name, block) in &flow.blocks {
        if block.writers.outside.as_deref() == Some(START) && block.values.is_some() {
            faults.push(format!(
                "the flow {}, {}: the block {name} (from {START}) is a choice: what begins a work is written with no value",
                flow.name, block.file
            ));
        }
        if block.writers.outside.as_deref() == Some(SESSION) && block.values.is_some() {
            faults.push(format!(
                "the flow {}, {}: the block {name} (from {SESSION}) is a choice: what tells that a session begins is \
                 written with no value",
                flow.name, block.file
            ));
        }
    }
    // What the engine says to the owner of why a work waits on them, and why it paused one, is beside the flows: a flow
    // run without it would show every such reason empty (principle nothing-passes-for-normal).
    let waits = &flow.waits;
    let words = [
        ("paused.too_long", &waits.paused.too_long),
        ("paused.passing", &waits.paused.passing),
        ("paused.outside", &waits.paused.outside),
        ("paused.let_go", &waits.paused.let_go),
        ("paused.failed", &waits.paused.failed),
        ("paused.flagged", &waits.paused.flagged),
        ("paused.no_model", &waits.paused.no_model),
        ("paused.refused", &waits.paused.refused),
        ("paused.unsaved", &waits.paused.unsaved),
        ("paused.stray", &waits.paused.stray),
        ("refused_from.look", &waits.refused_from.look),
        ("refused_from.dependencies", &waits.refused_from.dependencies),
        ("refused_from.slot", &waits.refused_from.slot),
        ("refused_from.running", &waits.refused_from.running),
        ("refused_from.start", &waits.refused_from.start),
        ("refused_from.outside_write", &waits.refused_from.outside_write),
        ("refused_from.round", &waits.refused_from.round),
        ("refused_from.call", &waits.refused_from.call),
        ("refused_from.fork", &waits.refused_from.fork),
        ("refused_from.ping", &waits.refused_from.ping),
        ("refused_from.host", &waits.refused_from.host),
        ("refused_from.carrier", &waits.refused_from.carrier),
        ("refused_why.no_such_block", &waits.refused_why.no_such_block),
        ("refused_why.not_theirs_person", &waits.refused_why.not_theirs_person),
        ("refused_why.not_theirs_outside", &waits.refused_why.not_theirs_outside),
        ("refused_why.no_value", &waits.refused_why.no_value),
        ("refused_why.not_a_value", &waits.refused_why.not_a_value),
        ("refused_why.not_a_choice", &waits.refused_why.not_a_choice),
        ("refused_why.no_such_cell", &waits.refused_why.no_such_cell),
        ("refused_why.not_at_its_limit", &waits.refused_why.not_at_its_limit),
        ("refused_why.not_at_exchange", &waits.refused_why.not_at_exchange),
        (
            "refused_why.cannot_release_exchange",
            &waits.refused_why.cannot_release_exchange,
        ),
        ("refused_why.no_round_under_way", &waits.refused_why.no_round_under_way),
        ("refused_why.no_such_round", &waits.refused_why.no_such_round),
        ("refused_why.no_such_halt", &waits.refused_why.no_such_halt),
        ("refused_why.already_done", &waits.refused_why.already_done),
        ("refused_why.no_such_line", &waits.refused_why.no_such_line),
        ("refused_why.not_to_release", &waits.refused_why.not_to_release),
        ("refused_why.not_paused", &waits.refused_why.not_paused),
        (
            "refused_why.has_ended_cancelled",
            &waits.refused_why.has_ended_cancelled,
        ),
        ("refused_why.has_ended_merged", &waits.refused_why.has_ended_merged),
        (
            "refused_why.has_ended_completed",
            &waits.refused_why.has_ended_completed,
        ),
        ("refused_why.no_such_question", &waits.refused_why.no_such_question),
        ("refused_why.not_the_latest", &waits.refused_why.not_the_latest),
        (
            "refused_why.not_the_latest_withdrawn",
            &waits.refused_why.not_the_latest_withdrawn,
        ),
        ("refused_why.already_answered", &waits.refused_why.already_answered),
        ("refused_why.no_remark_ended", &waits.refused_why.no_remark_ended),
        ("refused_why.no_remark_empty", &waits.refused_why.no_remark_empty),
        (
            "refused_why.no_remark_not_reserved",
            &waits.refused_why.no_remark_not_reserved,
        ),
        (
            "refused_why.no_remark_withdrawn",
            &waits.refused_why.no_remark_withdrawn,
        ),
        (
            "refused_why.no_remark_not_the_latest",
            &waits.refused_why.no_remark_not_the_latest,
        ),
        (
            "refused_why.no_remark_no_latest",
            &waits.refused_why.no_remark_no_latest,
        ),
        ("refused_why.no_remark_answered", &waits.refused_why.no_remark_answered),
        ("refused_why.run_lacks", &waits.refused_why.run_lacks),
        ("refused_why.no_such_version", &waits.refused_why.no_such_version),
        ("refused_why.not_an_option", &waits.refused_why.not_an_option),
        ("refused_why.no_such_place", &waits.refused_why.no_such_place),
        ("refused_why.not_followed", &waits.refused_why.not_followed),
        ("refused_why.no_such_message", &waits.refused_why.no_such_message),
        ("refused_why.same_role", &waits.refused_why.same_role),
        ("refused_why.no_fyi", &waits.refused_why.no_fyi),
        ("refused_why.says_nothing", &waits.refused_why.says_nothing),
        ("refused_why.read_too_far", &waits.refused_why.read_too_far),
        ("refused_why.not_cancelled", &waits.refused_why.not_cancelled),
        ("refused_why.already_stopped", &waits.refused_why.already_stopped),
        ("refused_why.no_one_ended", &waits.refused_why.no_one_ended),
        ("refused_why.no_one_ending", &waits.refused_why.no_one_ending),
        (
            "refused_why.no_one_merge_in_doubt",
            &waits.refused_why.no_one_merge_in_doubt,
        ),
        ("refused_why.no_one_not_ready", &waits.refused_why.no_one_not_ready),
        (
            "refused_why.no_one_none_of_the_line",
            &waits.refused_why.no_one_none_of_the_line,
        ),
        (
            "refused_why.no_one_not_spoken_to",
            &waits.refused_why.no_one_not_spoken_to,
        ),
        ("refused_why.no_one_skipped", &waits.refused_why.no_one_skipped),
        ("refused_why.not_installed", &waits.refused_why.not_installed),
        ("refused_why.without_end", &waits.refused_why.without_end),
        ("stray_todo.a_round", &waits.stray_todo.a_round),
        ("stray_todo.a_halt", &waits.stray_todo.a_halt),
        ("stray_todo.a_withdrawing", &waits.stray_todo.a_withdrawing),
        ("stray_todo.a_telling", &waits.stray_todo.a_telling),
        ("stray_todo.a_stopping", &waits.stray_todo.a_stopping),
        ("stray_todo.a_letting_go", &waits.stray_todo.a_letting_go),
        ("stray_todo.a_ping", &waits.stray_todo.a_ping),
        ("stray_why.no_flow", &waits.stray_why.no_flow),
        ("stray_why.no_cell", &waits.stray_why.no_cell),
        ("stray_why.no_run", &waits.stray_why.no_run),
        ("stray_why.no_given", &waits.stray_why.no_given),
        ("stray_why.no_halt", &waits.stray_why.no_halt),
        ("observed.ended", &waits.observed.ended),
        ("observed.stopping", &waits.observed.stopping),
        ("observed.title", &waits.observed.title),
        ("observed.text", &waits.observed.text),
        ("observed.stray_title", &waits.observed.stray_title),
        ("observed.stray_text", &waits.observed.stray_text),
        ("observed.unsaved_title", &waits.observed.unsaved_title),
        ("observed.unsaved_text", &waits.observed.unsaved_text),
        ("observed.held_title", &waits.observed.held_title),
        ("observed.held_text", &waits.observed.held_text),
        ("observed.slower_title", &waits.observed.slower_title),
        ("observed.slower_text", &waits.observed.slower_text),
        ("observed.slower_text_unowned", &waits.observed.slower_text_unowned),
        ("observed.slower_again_title", &waits.observed.slower_again_title),
        ("observed.slower_again_text", &waits.observed.slower_again_text),
        (
            "observed.slower_again_text_unowned",
            &waits.observed.slower_again_text_unowned,
        ),
        ("observed.declaration_title", &waits.observed.declaration_title),
        ("observed.declaration_text", &waits.observed.declaration_text),
        ("observed.queue_title", &waits.observed.queue_title),
        ("observed.queue_text", &waits.observed.queue_text),
        ("observed.hold_title", &waits.observed.hold_title),
        ("observed.hold_text", &waits.observed.hold_text),
        ("observed.beside_title", &waits.observed.beside_title),
        ("observed.beside_text", &waits.observed.beside_text),
        ("observed.fault_title", &waits.observed.fault_title),
        ("observed.fault_text", &waits.observed.fault_text),
        ("observed.fault_failure", &waits.observed.fault_failure),
        ("observed.left_update_title", &waits.observed.left_update_title),
        ("observed.left_update_text", &waits.observed.left_update_text),
        ("observed.behind_title", &waits.observed.behind_title),
        ("observed.behind_text", &waits.observed.behind_text),
        ("observed.load_runners", &waits.observed.load_runners),
        ("observed.load_runners_unlisted", &waits.observed.load_runners_unlisted),
        ("observed.looped_title", &waits.observed.looped_title),
        ("observed.looped_text", &waits.observed.looped_text),
        ("observed.unknown_number", &waits.observed.unknown_number),
        ("observed.load_runners_unread", &waits.observed.load_runners_unreadable),
        (
            "observed.load_runners_uncounted",
            &waits.observed.load_runners_uncounted,
        ),
        ("observed.load_layer_repository", &waits.observed.load_layer_repository),
        (
            "observed.load_layer_organisation",
            &waits.observed.load_layer_organisation,
        ),
        ("observed.runners_title", &waits.observed.runners_title),
        ("observed.runners_text", &waits.observed.runners_text),
        (
            "observed.requests_request_title",
            &waits.observed.requests_request_title,
        ),
        ("observed.requests_hour_title", &waits.observed.requests_hour_title),
        ("observed.requests_request", &waits.observed.requests_request),
        ("observed.requests_named", &waits.observed.requests_named),
        (
            "observed.requests_named_no_check",
            &waits.observed.requests_named_no_check,
        ),
        ("observed.requests_unasked", &waits.observed.requests_unasked),
        ("observed.requests_job", &waits.observed.requests_job),
        ("observed.requests_hour", &waits.observed.requests_hour),
        ("observed.requests_kind_more", &waits.observed.requests_kind_more),
        ("observed.requests_kind_heavier", &waits.observed.requests_kind_heavier),
        ("observed.requests_kind_both", &waits.observed.requests_kind_both),
        ("observed.requests_kind_neither", &waits.observed.requests_kind_neither),
        (
            "observed.requests_kind_unjudged",
            &waits.observed.requests_kind_unjudged,
        ),
        ("observed.requests_jobs_title", &waits.observed.requests_jobs_title),
        ("observed.requests_hour_job", &waits.observed.requests_hour_job),
        ("observed.requests_jobs_more", &waits.observed.requests_jobs_more),
        ("observed.requests_again", &waits.observed.requests_again),
        ("observed.requests_again_bound", &waits.observed.requests_again_bound),
        ("observed.requests_again_more", &waits.observed.requests_again_more),
        (
            "observed.requests_again_heavier",
            &waits.observed.requests_again_heavier,
        ),
        ("observed.queue_cause", &waits.observed.queue_cause),
        ("observed.queue_cause_empty", &waits.observed.queue_cause_empty),
        ("observed.queue_cause_fast", &waits.observed.queue_cause_fast),
        ("observed.queue_cause_other", &waits.observed.queue_cause_other),
        ("observed.queue_what_full", &waits.observed.queue_what_full),
        ("observed.queue_what_held", &waits.observed.queue_what_held),
        ("observed.queue_state_past", &waits.observed.queue_state_past),
        ("observed.queue_state_within", &waits.observed.queue_state_within),
        ("observed.queue_state_young", &waits.observed.queue_state_young),
        ("paused.cache_miss_fault", &waits.paused.cache_miss_fault),
        ("paused.cache_miss_unknown", &waits.paused.cache_miss_unknown),
        ("owner.limit", &waits.owner.limit),
        ("owner.exchange", &waits.owner.exchange),
        ("owner.calls", &waits.owner.calls),
        ("owner.calls_own", &waits.owner.calls_own),
        ("owner.calls_flow", &waits.owner.calls_flow),
        ("owner.left", &waits.owner.left),
        ("owner.returns", &waits.owner.returns),
        ("owner.wait_due_answer", &waits.owner.wait_due_answer),
        ("owner.wait_due_explanation", &waits.owner.wait_due_explanation),
        ("owner.wait_due_unknown", &waits.owner.wait_due_unknown),
        ("owner.made", &waits.owner.made),
        ("owner.ruling", &waits.owner.ruling),
        ("owner.new_version", &waits.owner.new_version),
        ("owner.paused", &waits.owner.paused),
        ("owner.no_reason", &waits.owner.no_reason),
        ("owner.agents", &waits.owner.agents),
        ("owner.met_under", &waits.owner.met_under),
        ("owner.mend", &waits.owner.mend),
        ("stalled.waits", &waits.stalled.waits),
        ("stalled.last", &waits.stalled.last),
        ("stalled.only", &waits.stalled.only),
        ("stalled.none", &waits.stalled.none),
        ("stalled.unrun", &waits.stalled.unrun),
        ("stalled.skipped", &waits.stalled.skipped),
        ("stalled.nothing_new", &waits.stalled.nothing_new),
        ("stalled.held", &waits.stalled.held),
        ("stalled.name", &waits.stalled.name),
        ("stalled.and", &waits.stalled.and),
        ("stalled.or", &waits.stalled.or),
        ("stalled.then", &waits.stalled.then),
        ("abandoned.guarded", &waits.abandoned.guarded),
    ];
    let empty: Vec<&str> = (words.iter())
        .map(|&(key, text)| (key, text.as_str()))
        .filter(|(_, text)| text.trim().is_empty())
        .map(|(key, _)| key)
        .collect();
    if !empty.is_empty() {
        faults.push(format!(
            "the flow {}, {}: the words beside the flows must give {}",
            flow.name,
            flow::waits_file(),
            empty.join(", ")
        ));
    }
    faults
}

/// What the engine runs with as it launches: the program as it names itself, and the text of the installation's settings
/// as it read them. They are kept with the launch ([`Driver::open`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Launch {
    /// The program's version and the commit it was built from, as it says them.
    pub program: String,
    /// The settings' text; none for an engine that runs on a script, which reads none.
    pub settings: Option<String>,
    /// The agents' programs the engine can run, by the names the settings give them: those the settings give a table of
    /// that its binary registers. The engine moves among the accounts added for them.
    pub agents_programs: Vec<String>,
    /// The reach rules read on main before the first walk of this launch.
    reach: BTreeMap<String, String>,
}

fn reach_rule(text: &str) -> String {
    // default: an empty rule clears any earlier reach check when the project stops asking for it.
    flow::agents::Declaration::reach_of(text).unwrap_or_default()
}

impl Launch {
    /// A launch of this program, which can run these agents' programs, that read no settings. The driver names no
    /// agents' program: the caller says which ones the engine can run.
    pub fn new(program: &str, agents_programs: &[&str]) -> Launch {
        Launch {
            program: program.to_string(),
            settings: None,
            reach: BTreeMap::new(),
            agents_programs: agents_programs.iter().map(|name| name.to_string()).collect(),
        }
    }

    /// Only a usable declaration can replace a rule kept by a work.
    pub fn with_declarations(mut self, readings: &[store::DeclarationReading]) -> Self {
        for read in readings {
            if let (None, Some(text)) = (&read.unusable, &read.text) {
                self.reach.insert(read.project.clone(), reach_rule(text));
            }
        }
        self
    }

    /// The same launch, having read these settings.
    pub fn with_settings(mut self, text: &str) -> Launch {
        self.settings = Some(text.to_string());
        self
    }
}

/// What the driver holds of settings that are put in force while the engine runs ([`Driver::apply_settings`]).
pub struct Applied {
    /// The text of the settings.
    pub text: String,
    /// What the settings give the sessions and the keep-warm pings, as [`Driver::open`] is given it: none where the
    /// driver keeps no sessions. Its program is not read: it is that of the account in use.
    pub policy: Option<Policy>,
    /// How many rounds of agents of each project the settings name its works may have under way at once.
    pub slots: BTreeMap<String, usize>,
    /// How many open children an act may leave an item with ([`Driver::hold_children`]).
    pub children: Option<Children>,
    /// The level of an item on a flow whose items stand at a root ([`Driver::hold_root_level`]).
    pub root_level: Option<String>,
    /// What the address of a run of CI begins with, of each project whose host has a page for its runs
    /// ([`Driver::hold_run_pages`]).
    pub run_pages: BTreeMap<String, String>,
}

/// A work that has not ended, with what the settings give its item ([`Driver::unfinished`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WorkUse {
    pub work: WorkNumber,
    pub item: ItemNumber,
    /// The project of the item, which the settings name; none for an item of none.
    pub project: Option<String>,
    /// The level of the item among the levels the settings name.
    pub level: Option<String>,
    /// The account the item is pinned to, with the agents' program of the account.
    pub pin: Option<store::Pin>,
}

/// What a text as the settings is judged by, read from the driver as it stands: the account in use and the works that
/// have not ended ([`Driver::judging`]).
#[derive(Clone, Debug, Default)]
pub struct Judging {
    /// The account the agents run under, with the program it was added for; none where none is in use.
    pub in_use: Option<InUse>,
    /// The works that have not ended, each with what it uses of the settings.
    pub unfinished: Vec<WorkUse>,
}

/// The account the agents run under.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InUse {
    pub account: String,
    pub program: String,
}

/// A run of CI of the project, as a text names it: the project's address of runs with the run's number after, where
/// the project has one, else the number.
pub(crate) fn run_said(pages: &BTreeMap<String, String>, project: Option<&str>, run: &str) -> String {
    // What is no number of a run, such as what asked for a reading kept with no number, is left as it is.
    let numbered = !run.is_empty() && run.bytes().all(|byte| byte.is_ascii_digit());
    match project.and_then(|project| pages.get(project)).filter(|_| numbered) {
        Some(at) => format!("{at}{run}"),
        None => run.to_string(),
    }
}

/// The launch of the engine a driver runs on, as the store keeps it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Launched {
    pub id: LaunchId,
    pub at: Time,
    pub program: String,
}

#[derive(Debug)]
pub enum ForkTreeError {
    NoVersion,
    /// A version of the tree the round was given cannot be read, for this reason.
    Unreadable(String),
    NoAuthority,
    Store(store::Fault),
}

/// Drives the engine for every work the store holds.
pub struct Driver {
    /// The launch of the engine this driver runs on: what takes each thing that happens to a work names it.
    launched: Launched,
    /// The application of the settings in force, by its number in `settings_applied`, which takes each thing that
    /// happens to a work beside the launch ([`Driver::apply_settings`]); none while the settings are those the launch
    /// began with.
    applied: Option<u64>,
    store: Box<dyn Storage + Send>,
    /// The version installed of each flow, by its name.
    flows: BTreeMap<String, Installed>,
    works: Works,
    /// The outstanding forks reconstructed during this opening, handed to recovery once.
    fork_recovery: Vec<history::ForkRecovery>,
    /// The work of each item.
    of_item: BTreeMap<ItemNumber, WorkNumber>,
    /// Of each item some item stopped depending on, and the project of the item that stopped, the latest time an item
    /// of that project stopped depending on it, by the time of the change: what says since when an item stands at a
    /// root of its project's tree ([`Driver::released_since`]). Built as the driver holds its works, and kept with each
    /// change of an item ([`Driver::change_item`]). It grows by an entry for each item and project such a change named.
    released: BTreeMap<(ItemNumber, Option<String>), Time>,
    /// The main dependency of each item some item depends on, as the store keeps them, read again after each write
    /// that can change them: the store keeps the rule, the driver only reads it.
    mains: Mains,
    /// How many rounds of cells that take a slot the works of each project may have under way at once, by the project's
    /// name, as the driver opened with them or was last given them ([`Driver::set_slots`]).
    slots: BTreeMap<String, usize>,
    /// Every number the slots of a project were set to, as the store keeps them: each as the driver opened with it or
    /// was given it, those kept while every project shared one number among them. What the rounds under way took is
    /// read against it ([`Driver::slots_history`]); it decides no step.
    slots_set: Vec<store::SlotsRecord>,
    /// What the engine read of the nightly workflows of the projects on main, as the store keeps it, and the workflows
    /// each project declares now: what says whether main is red on one, or what the engine cannot say of it
    /// ([`nightly`]).
    nightly: nightly::Nightly,
    /// The steps nightly workflows measured at the commits of main, which no work asked for, as the store keeps them
    /// (each project's newest [`timed::STEP_HISTORY`] commits as the engine started, and what it kept since): each
    /// with the project it is of. A step is judged by the history of the same step in these and in the works' runs
    /// ([`timed::steps_slower`]).
    main_readings: Vec<store::OfProject>,
    /// Whether the sessions of works that wait are kept warm, as the store keeps it: the engine's own state, which the
    /// owner switches, and no setting, so that a switch takes effect at once ([`warm`]).
    keep_warm: bool,
    /// Whether the engine may move to another account at the usage limit of the one in use, as the store keeps it: the
    /// engine's own state, which the owner switches, and no setting, so that a switch takes effect at once
    /// ([`outage::move_on`]).
    moving_on: bool,
    /// Whether the architects answer the questions put to the owner, as the store keeps it: the engine's own state,
    /// which the owner switches, and no setting, so that a switch takes effect at once. The works of the projects'
    /// roots are told it in their block of [`ANSWERING`].
    architect_answers: bool,
    /// The accounts the agents' program may run under, as the store keeps them: the engine's own state, which the owner
    /// changes ([`accounts`]).
    accounts: Accounts,
    /// Every stretch the pause of everything, retired since Pause all became a batch of pauses, held, in order, as the
    /// store keeps them: the past a work's time bar draws, and nothing that decides a step.
    spans: Vec<Span>,
    /// Every stop of the engine asked for, and every start after one, in order, as the store keeps them.
    stops: Vec<StopRecord>,
    /// The items open in the running scope, as the store keeps them since the last record that closed every item
    /// ([`running`]).
    scope: BTreeSet<ItemNumber>,
    /// The works allowed to finish checking and merging during a normal stop.
    stop_queue: BTreeSet<WorkNumber>,
    /// Every stretch a stop of the engine stood, in order, the one that stands among them: kept as each stop and each
    /// start after one is kept ([`take_stop`]).
    stop_spans: Vec<StopSpan>,
    /// What holds every work at once that the works' records give, kept as the works change and caught up at the first
    /// read after a change ([`Driver::held_all`]): the stretches a cause every work shares held a service's rounds, and
    /// each project's stretches of the turn by their ends.
    every: RefCell<Every>,
    /// What stopped the driver, once something has.
    fault: Option<Fault>,
    /// When a line begins a new session; with none, only what others record of sessions is followed.
    policy: Option<Policy>,
    /// The checks of the outside taken while the agents' rounds wait for it, by the account each was taken under, none
    /// where none was in use, with when the wait they were taken in began ([`Outage::began`]): a check speaks only of
    /// its own account, and checks of a wait that ended are of no other. A check under an account that is not the one
    /// in use, taken to move to it, is of the wait at the in-use account's usage limit, and has that wait's `began`.
    checked: BTreeMap<Option<String>, (Time, Checked)>,
    move_checked: BTreeMap<Option<String>, (Time, Checked)>,
    move_origin: Option<MoveOrigin>,
    /// When the latest check under each account that found it well began, kept apart from `checked`, whose entry a
    /// later check that found it down replaces: a usage limit the account met before the check stays ended, whatever a
    /// later check finds and whichever account is in use. Only [`Driver::found_well`] writes it.
    well: decide::Map<Option<String>, Time>,
    /// The latest look at the acts' host, while the acts' rounds wait for it: when, and whether it was reached.
    looked_at_host: Option<(Time, bool)>,
    /// When the driver was last told the time it asked for: a wake at or before it has been acted on. Lost in a stop,
    /// when a wake whose time has come is acted on again.
    ticked: Option<Time>,
    /// The keep-warm pings given and not yet said to have ended, by work and line ([`warm`]): while one of a line is,
    /// no round of that line of the work begins. Lost in a stop, when a ping still due is given again.
    pinging: BTreeSet<(WorkNumber, String)>,
    /// Where each round or call under way stands, of a work, as what carries it out last said ([`along`]). What the
    /// outside says at a moment, kept only in memory: lost in a stop, it is said again as what is given again goes on.
    along: BTreeMap<(WorkNumber, Under), Along>,
    /// Since when each round or call under way has waited for a runner, with the runner: the time at which GitHub
    /// created the oldest job of its run that has not started, as what carries it out said it, so that it is the same
    /// kind of wait as the jobs' waits that a machine's history is made of. A round or call whose start is not said is
    /// not here. Kept only in memory with [`Driver::along`]: lost in a stop, it is said again.
    queued: BTreeMap<(WorkNumber, Under), (String, Time)>,
    /// What the waits say of the machines the projects' CI runs on, and the stretches measurements held them
    /// ([`load`]): the stretches as the store keeps them, and the rest what the outside says at a moment, kept only in
    /// memory and lost in a stop, said again as what is given again goes on.
    loads: load::Loads,
    /// Each project whose main's head its watch could not read at its latest look, with the time of the first look of
    /// the run of looks that could not, and why the latest could not: what the outside says at a moment, kept only in
    /// memory and read by nothing that decides. A head read ends it ([`Driver::outside`]); lost in a stop, it is said
    /// again at the next look.
    unreadable_main: BTreeMap<String, (Time, String)>,
    /// What the watch of each project's main last said of its first-parent commits ([`main_line`]): what the outside
    /// says at a moment, kept only in memory and read by nothing that decides a work's next step; lost in a stop, it is
    /// said again at the next look.
    main_lines: BTreeMap<String, main_line::Line>,
    /// The most works checked and merged together in one lot that each project's declaration last read usable says, by
    /// the project's name ([`flow::agents::Declaration::lot_most`]): one in a project with none read yet. What the
    /// outside says, kept in memory: a driver opened on the store is told it again by the reading of each project's
    /// declaration the engine makes as it starts, and a lot that holds the turn stands meanwhile whatever its size.
    lot_most: BTreeMap<String, usize>,
    /// Projects whose last usable declaration asks for batches.
    batches_declared: BTreeSet<String>,
    /// Projects whose works have recorded the switch to batches.
    batches_started: BTreeSet<String>,
    /// The last usable reach declaration of each project. Empty where it was withdrawn.
    reach: BTreeMap<String, String>,
    /// The lots, by their lists, that the driver found as it opened with a round of their check under way and a listed
    /// work merged or merging: they are not listed anew while a work of them may still be merging, so that the merges
    /// go on, and then are listed without the works that have merged ([`Driver::list_without_merged`]).
    merging_apart: BTreeSet<Vec<WorkNumber>>,
    /// The projects whose declaration last read usable names workflows to run ahead
    /// ([`flow::agents::Declaration::runs_ahead`]). What the outside says, kept in memory as `lot_most` is.
    runs_ahead: BTreeSet<String>,
    /// Of each project whose declaration names workflows to run on waiting works, how many are checked at once. What the
    /// outside says, kept in memory as `lot_most` is.
    precheck_most: BTreeMap<String, usize>,
    /// What this process last read of each project's main, where no work of the project has landed since
    /// ([`Driver::forget_main`]). The commits of a check before a turn are made on that head and leave out the landed
    /// works, so it is asked only where this is held; nothing is held at the start.
    main_read: BTreeMap<String, String>,
    /// The longest one test of each project may take before a merge that its declaration last read usable writes, in
    /// milliseconds, by the project's name ([`flow::agents::Declaration::test_limit_millis_of`]): none where it writes
    /// none. What the outside says, kept in memory as `lot_most` is: a red of main that is only a test's time is said
    /// with it.
    test_limit: BTreeMap<String, Option<u64>>,
    /// What the agents' service last said of each account's usage, and the looks under way ([`usage`]). What the
    /// outside says at a moment, kept only in memory and read by nothing that decides: lost in a stop, it is said again
    /// at the next call under each account, or the next look.
    usage: Usages,
    ceilings: ceilings::Ceilings,
    /// The merged checks of each project as they were last worked out from the works' records, by the project's name
    /// ([`Driver::checks`]): worked out again only once a work merged, or a merged work changed, since.
    checks: RefCell<BTreeMap<Option<String>, Checks>>,
    /// The history of each flow kept in order, by the flow's name, with how far it read the tally of each work on the
    /// flow ([`Driver::in_order`]): caught up with what the tallies added as a line of the flow is read.
    in_order: RefCell<BTreeMap<String, FlowInOrder>>,
    /// The fast requests of each project as they were last worked out from the works' records, by the project's name
    /// ([`Driver::fast_requests`]), with how many readings the project's works held then: worked out again only once a
    /// work of the project holds another.
    fast: RefCell<BTreeMap<Option<String>, WorkedOut<FastRequests>>>,
    /// What the readings of runs of every work come to, brought up to the works' changes as it is read
    /// ([`Driver::readings`]).
    readings: RefCell<readings::Readings>,
    /// The outline of each version of a flow the store keeps, which a settled work is loaded by ([`Driver::held`]).
    outlines: versions::Outlines,
    /// The works a read of the driver asked for whole whose records could not be read, with why
    /// ([`Driver::take_unread`]).
    unread: RefCell<BTreeMap<WorkNumber, Fault>>,
    /// What whoever shows the works keeps of a settled one, worked out as its records are let go ([`Driver::open`]).
    pages: Option<PageOf>,
    /// How long a run may wait for a runner of each machine before it is past the line of the machine's worst waits of
    /// earlier hours ([`Driver::queue_thresholds`]), with how many readings the works held then.
    queue_lines: RefCell<Option<WorkedOut<BTreeMap<String, u64>>>>,
    /// How each work stands for whoever plans the work, and since when, as the reads of it worked it out
    /// ([`Driver::attention`]): worked out again only of a work whose revision changed since.
    stood: RefCell<BTreeMap<WorkNumber, attention::Stood>>,
    /// How many things other than reads the loop has taken ([`Driver::took`]).
    taken: u64,
    /// The lines of the settled works and the items at a root, as last brought up to the works.
    settled_lines: RefCell<attention::Settled>,
    /// Which ended rounds of agents went past their lines, as last brought up to the works.
    judgments: RefCell<judged::kept::Judgments>,
    /// What the readings on main of each project say, as last brought up to date.
    red_book: RefCell<red_main::Book>,
    /// How many open children an act may leave an item with, as it was given ([`Driver::hold_children`]); none where
    /// it was given none, when no act is held to a number of them.
    children: Option<Children>,
    /// The level of an item on a flow whose items stand at a root, as it was given ([`Driver::hold_root_level`]); none
    /// where it was given none, when no such item is held to a level.
    root_level: Option<String>,
    /// What the address of a run of CI begins with, by project ([`Driver::hold_run_pages`]).
    run_pages: BTreeMap<String, String>,
    /// The works whose records the engine refused as it started, which it holds at fault, with what it refused: the
    /// observations that say it are added once the engine's own project is known ([`Driver::note_unreadable`]).
    unreadable: Vec<(WorkNumber, Refused)>,
    /// Of each work and line, the latest looped session noted in this process ([`Driver::note_looped`]): it and the
    /// sessions before it are not looked at again. A line's looped sessions are found in the order of their numbers.
    loops_said: BTreeMap<(WorkNumber, String), u32>,
    /// What the architect of each project watches, by the project's name, as it stood when the last call that kept
    /// something ended ([`watched`]): each such call works it out again and tells the architect of each difference.
    /// Worked out of the records as the driver opens, before the opening's own steps, and kept only in memory.
    watched: BTreeMap<String, watched::Watched>,
    /// What [`Driver::watched`] was last worked out of, of each work, by the work's number, with the work's revision
    /// then: worked out again only of a work whose revision changed since.
    of_works: BTreeMap<WorkNumber, watched::OfWork>,
    /// What is kept beside [`Driver::watched`] so as not to work it out again at each call, whether each project's
    /// main is red and what its nightly workflows say, and the observations the engine added since the driver opened,
    /// which no work's records hold ([`watched::Beside`]). Kept only in memory.
    beside_watched: watched::Beside,
    /// Who makes the call of the driver under way, where a person or an architect makes it ([`Driver::open_watch`]):
    /// a call the architect of a project makes tells that architect nothing of what it did itself.
    acting: Option<Actor>,
}

/// A project whose main's head could not be read: since when, and why ([`Driver::main_unreadable`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnreadableMain {
    pub project: String,
    pub since: Time,
    pub why: String,
}

/// A flow's history kept in order ([`history::InOrder`]), with how far it read the tally of each work on the flow.
#[derive(Default)]
struct FlowInOrder {
    /// The place in the works' changes up to which their tallies have been read.
    seen: u64,
    read: BTreeMap<WorkNumber, TallyRead>,
    values: history::InOrder,
}

/// How far a flow's history kept in order read a work's tally: which tally it was ([`history::TallyId`]), and how many
/// of its samples, act rounds and rows of runs.
#[derive(Clone, Copy, PartialEq, Eq)]
struct TallyRead {
    tally: history::TallyId,
    samples: usize,
    act_rounds: usize,
    streaks: usize,
}

impl TallyRead {
    /// All of the tally, as it stands.
    fn of(tally: &history::Tally) -> TallyRead {
        TallyRead {
            tally: tally.id(),
            samples: tally.samples().len(),
            act_rounds: tally.act_rounds().len(),
            streaks: tally.streaks().len(),
        }
    }

    /// Whether the tally goes on from what was read of it: the same tally, which only adds to what it read.
    fn goes_on(&self, tally: &history::Tally) -> bool {
        let now = TallyRead::of(tally);
        now.tally == self.tally
            && now.samples >= self.samples
            && now.act_rounds >= self.act_rounds
            && now.streaks >= self.streaks
    }
}

/// The merged checks of a project as they are kept ([`timed::History`]), with what they say once it was asked for.
#[derive(Default)]
struct Checks {
    /// The place in the works' changes up to which they have been taken in.
    seen: u64,
    /// Each work of the project that merged, with what its check was made from as it was then ([`check_read`]).
    of: BTreeMap<WorkNumber, (usize, usize)>,
    history: timed::History,
    // The last work in each landed batch, with the tip and the readings up to the landing.
    batches: BTreeMap<WorkNumber, (String, usize)>,
    reservation: Option<decide::Seq>,
    /// What they say ([`timed::History::tested`]).
    tested: Option<timed::Tested>,
    /// The suites of each machine that the check before a merge judges by ([`timed::History::suites`]).
    suites: Option<timed::Suites>,
    /// How long each workflow of those merged checks usually takes ([`timed::History::workflow_times`]).
    workflow_times: Option<Arc<BTreeMap<String, u64>>>,
}

/// What the check of a merged work is made from ([`timed::Merge::of`]): how many merges and how many readings of runs
/// its records hold. Both are only added to, so a check whose counts are the same is the same.
fn check_read(work: &Work) -> (usize, usize) {
    (work.merges.len(), work.timed.len())
}

/// What was worked out of the works' readings, and how many readings the works held then: it is worked out again only
/// once they hold more.
type WorkedOut<T> = (usize, Arc<T>);

/// The fast requests of a project as they were last worked out ([`Driver::fast_requests`]), with what they usually take.
struct FastRequests {
    requests: Arc<Vec<requests::Request>>,
    /// What the requests that named each set of checks usually take.
    usual: BTreeMap<BTreeSet<String>, Arc<requests::FastUsual>>,
    /// The median times of the project's tests ([`Driver::fast_medians`]), worked out when first asked.
    medians: std::sync::OnceLock<BTreeMap<String, f64>>,
}

#[cfg(test)]
thread_local! {
    /// How many times the fast requests of a project were worked out from the works' records on this thread
    /// ([`Driver::fast_requests`]).
    static FAST_WORKED_OUT: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    /// How many times the kept merged checks of a project were brought up to its works on this thread, by one check or
    /// by all of them ([`Driver::checks`]): what a test of what a read of the tests' times costs reads.
    static CHECKS_WORKED_OUT: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    /// How many times the suites of a project's merged checks were worked out on this thread ([`Driver::suites`]).
    static SUITES_WORKED_OUT: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// The next revision of a work as the driver holds it ([`Held::revision`]): one never given before in this process.
fn next_revision() -> u64 {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    NEXT.fetch_add(1, Ordering::Relaxed)
}

/// A stretch the pause of everything held, from when it was set to when it was lifted; none while it holds. The
/// installation kept such a pause before Pause all became a batch of pauses of the works, and kept none since: what
/// was is read from its rows, so that the time bar of a work that lived through it still draws it as a pause (principle
/// `the-past-as-it-ran`). It is read until no work that has not ended began before it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Span {
    pub from: Time,
    pub until: Option<Time>,
}

/// The stretches the retired pause of everything held, as the store keeps each set and lifted, in order: one set while
/// another holds ends it and holds from then; one lifted while none holds changes nothing.
fn spans_of(pauses: &[store::RetiredPause]) -> Vec<Span> {
    let mut spans: Vec<Span> = Vec::new();
    for pause in pauses {
        let open = spans.last_mut().filter(|span| span.until.is_none());
        match (pause.paused, open) {
            (false, Some(open)) => open.until = Some(pause.at),
            (false, None) | (true, Some(_)) => {}
            (true, None) => spans.push(Span {
                from: pause.at,
                until: None,
            }),
        }
    }
    spans
}

/// A stop of the engine that stands ([`Driver::ask_to_stop`]): since when, whether it was asked to stop at once,
/// cutting off what is under way, and what the owner chose for the works going on when the engine starts again.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Stopping {
    pub since: Time,
    pub at_once: bool,
    pub works: OnRestart,
}

/// A stretch a stop of the engine stood: from when it was asked for to when the engine started again; none while it
/// stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StopSpan {
    pub from: Time,
    pub until: Option<Time>,
}

/// The stretches the stops of the engine stood, as the store keeps each stop and each start after one, in order
/// ([`take_stop`]).
fn stop_spans(stops: &[StopRecord]) -> Vec<StopSpan> {
    let mut spans: Vec<StopSpan> = Vec::new();
    for stop in stops {
        take_stop(&mut spans, stop);
    }
    spans
}

/// Takes a stop or a start after one, kept after those the stretches are of, into the stretches the stops stood: a stop
/// asked for again while one stands goes on from the first, and a start after none changes nothing. Gives the time the
/// stretches changed at, where they did.
fn take_stop(spans: &mut Vec<StopSpan>, stop: &StopRecord) -> Option<Time> {
    let open = spans.last_mut().filter(|span| span.until.is_none());
    match (stop.what, open) {
        (StopAct::Over, Some(open)) => open.until = Some(stop.at),
        (StopAct::Over, None) | (StopAct::Asked | StopAct::Now, Some(_)) => return None,
        (StopAct::Asked | StopAct::Now, None) => spans.push(StopSpan {
            from: stop.at,
            until: None,
        }),
    }
    Some(stop.at)
}

/// When the driver is to be told the time again: where `check`, the outside of the agents' rounds is to be checked
/// then, and where `look_at_host`, the network to the acts' host looked at; what each found is told with the time.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Wake {
    pub at: Time,
    pub check: bool,
    /// The account and purpose of a named check. None for the ordinary checks of the account in use.
    pub candidate: Option<CandidateCheck>,
    pub look_at_host: bool,
}

/// Which account a check runs under and which wait asked for it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CandidateCheck {
    pub account: String,
    purpose: CheckPurpose,
}

/// The measured usage and provider result of a candidate check.
pub struct CandidateReading<'a> {
    pub found: Found,
    pub reports: &'a [(Time, Said)],
    pub not_read: Option<String>,
}

pub struct UsageChange {
    pub accounts: bool,
    pub dispatch: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum CheckPurpose {
    Move(MoveOrigin),
    Pinned(Time),
    Taken(Time),
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct MoveOrigin {
    account: String,
    began: Time,
    ceiling: bool,
}

struct MoveWait {
    origin: MoveOrigin,
    met: Time,
    reset: Option<Time>,
    ceiling: Option<store::CeilingReason>,
}

/// The slots of a project, as they stand.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Slots {
    /// How many of the project's works may hold a slot at once.
    pub slots: usize,
    /// How many of the project's works hold a slot ([`Driver::taking`]). More may hold one than there are slots, where
    /// the slots were made fewer while they held them, or were fewer when the engine started again.
    pub taken: usize,
}

/// What holds every work at once as the driver stands: the stop of the engine, the wait of each service the works
/// reach, and the works that hold a slot. The waits and the slots taken are worked out from the
/// records of every work, so a reader of many works works them out once ([`Driver::at_once`]) and hands them to its
/// reading of each ([`Driver::view_at`], [`Driver::held_at`], [`Driver::waits_on_owner_at`]); the forms that read one
/// work alone work them out for it.
#[derive(Clone, Debug)]
pub struct AtOnce {
    /// The stop of the engine, while it stands.
    pub stopping: Option<Stopping>,
    /// The wait of the agents' service, if one stands.
    pub agents: Option<Outage>,
    /// The wait of the acts' host, if one stands.
    pub host: Option<Outage>,
    /// The wait of each account an item is pinned to, by its name, where one stands.
    pub pinned: BTreeMap<String, Outage>,
    /// The accounts the owner's ceilings hold, independently of provider failures.
    pub ceilings: BTreeMap<String, CeilingHold>,
    /// Usage restrictions reported directly by the providers, with when they were reported.
    pub reported_limits: BTreeMap<String, (Time, usage::Limited)>,
    /// The windows each account's service refuses calls in, by the account's name, for the accounts that have one.
    pub refused: BTreeMap<String, Vec<String>>,
    /// The account in use, whose wait the works of the items pinned to none, and of those pinned to it, share.
    pub in_use: Option<String>,
    /// The works whose round under way takes a slot.
    taking: BTreeSet<WorkNumber>,
    /// The lot that has the turn to check and merge in each project that has a work that holds or wants it, in the
    /// order its commits are made, by the project's name: none where the items of no project, as items kept before
    /// projects.
    turn: BTreeMap<Option<String>, Vec<WorkNumber>>,
}

impl AtOnce {
    /// The lot that has the turn to check and merge in the project, in the order its commits are made, where a work of
    /// it holds or wants the turn.
    pub fn lot_of(&self, project: Option<&str>) -> Option<&[WorkNumber]> {
        self.turn.get(&project.map(str::to_string)).map(Vec::as_slice)
    }

    /// The agents' wait where it holds the rounds now and their command line cannot run: since when, what it said, and the account that was found under.
    pub fn cannot_run(&self) -> Option<(Time, &str, Option<&str>)> {
        let outage = self.agents.as_ref().filter(|outage| outage.holds())?;
        let (failure, why, account) = outage.said();
        (failure == Failure::CannotRun).then_some((outage.since, why, account))
    }

    /// Which rounds may begin now, as these waits say ([`Driver::gate`]).
    pub fn gate(&self) -> Gate {
        let gate = gate_of_waits(self.agents.as_ref(), self.host.as_ref());
        if self
            .in_use
            .as_ref()
            .is_some_and(|account| self.ceilings.contains_key(account) || self.reported_limits.contains_key(account))
        {
            gate.and(Gate::Agents)
        } else {
            gate
        }
    }

    /// What every work's waits on the owner read alike ([`owner::Shared`]).
    fn shared(&self) -> owner::Shared<'_> {
        let cannot_run = self.cannot_run();
        owner::Shared {
            cannot_run: cannot_run.map(|(_, why, _)| why),
            met_under: cannot_run.and_then(|(_, _, account)| account),
        }
    }
}

/// What holds every work at once that the works' records give, as the driver keeps it (its `every`), with the earliest
/// time each part of what holds every work changed since that was last taken ([`Driver::take_held_changed`]).
#[derive(Clone, Debug, Default)]
struct Every {
    outside: outage::Outside,
    turns: Turns,
    changed: HeldChanged,
}

/// Which rounds may begin, as the waits and the stop of the engine say: the gate the items pinned to none share, and, of
/// each account an item is pinned to that is not the one in use, the gate of that account's own wait. It is worked out
/// once for a look at many works ([`Driver::waits`]), so that a look works out each wait once, whatever the number of
/// works and of the items pinned to an account.
struct Holding {
    shared: Gate,
    pinned: BTreeMap<String, Gate>,
}

impl Holding {
    /// The gate of a work whose item is pinned to this account, or to none.
    fn of(&self, pin: Option<&str>) -> Gate {
        pin.and_then(|account| self.pinned.get(account))
            .copied()
            // default: an item pinned to none, or to the account in use, is held by the wait every work shares.
            .unwrap_or(self.shared)
    }
}

/// What the driver holds of every work whatever becomes of it: the work's head and item, the version of its flow it is
/// on and the flow installed of that name, and how it stands, with what is worked out with how it stands. It holds none
/// of the work's records: whatever goes over every work reads this ([`Works::every`]).
#[derive(Clone)]
struct Brief {
    head: WorkHead,
    item: Item,
    /// The flow installed of the work's flow's name: what decides the work where it is on that version, and what says
    /// the engine's words beside the flows whatever version it is on.
    flow: Arc<Compiled>,
    /// The version of its flow the work is on.
    on: On,
    /// The outline of each version kept that the work was on before the one it is on, in the order it was on them:
    /// what a cell of it taken out since is read by.
    passed: Vec<Arc<flow::Outline>>,
    /// How the work stands. Worked out again each time the work grows.
    standing: Standing,
    /// The place of the current ending, stable while the work stays ended.
    ended_at: Option<Seq>,
    /// Whether no cell of the work will write what it waits for, as the walk decides ([`Decision::Stalled`]): worked
    /// out with how it stands, and read by what the architect of its project watches ([`watched`]).
    stalled: bool,
    /// The cell at whose limit the work waits, where the walk says it waits at a limit that is the owner's to let it go
    /// on past ([`owner::limit_ends`]): worked out with how it stands, and read by what the architect of its project
    /// watches ([`watched`]). A wait for the owner's answer is no limit.
    limited: Option<CellId>,
    /// When the work's cell that gathers will have gathered long enough, as the walk decides the work
    /// ([`engine::gathered_until`]): worked out with how it stands, from its records, and read by the wake; none where
    /// the work waits for no such cell.
    gathered: Option<Time>,
    /// When main had kept it out for the time that makes it lead ([`merge_first::reached`]), where it leads and is
    /// going. Worked out again each time the work grows.
    leads_since: Option<Time>,
    /// Whether it has reached that count, is going and is not yet said to lead. Worked out again each time the work
    /// grows.
    leads_due: bool,
    /// How the work stands as to the turn of its project to check and merge. Worked out again each time the work grows.
    turned: Turned,
    /// The works its latest list of a lot names, where one was written into it ([`lot::list_of`]). Worked out again
    /// each time the work grows.
    lot: Option<Vec<WorkNumber>>,
    /// The place of the version of the lot's block that holds that list, set with it.
    lot_at: Option<Seq>,
    /// What its records say of the checks before its turn ([`precheck::stood`]). Worked out again as `ahead` is.
    precheck: precheck::Stood,
    /// What its latest version of the early run's block asks ([`ahead::asked`]). Worked out again each time the work
    /// grows.
    ahead: Option<ahead::Ahead>,
    /// Whether its check left the lot of that list and waits for a list of its own ([`decide::waits_anew`]). Worked out
    /// again each time the work grows.
    anew: bool,
    /// Whether this work in the queue can go on without a person or an agent.
    can_drain: bool,
    /// How it stands as to its lot's check, where a list was written into it ([`lot::checking`]). Worked out again each
    /// time the work grows.
    checking: Option<lot::Checking>,
    /// The stretches the work held or wanted the turn, as it kept them as it ended, in order, with the place of the time
    /// it kept: where it kept its time since it was last reopened ([`Held::turn_spans`]).
    turn_kept: Option<(Seq, Vec<TurnSpan>)>,
    /// The first of the work's stretches of the turn changed since what holds every work last took them
    /// ([`Driver::held_all`]); none where none did.
    turn_changed: Cell<Option<usize>>,
    /// Each line's session the work keeps warm as its records, its item and the policy say ([`warm::of_records`]), which
    /// a wake takes its next ping from. Worked out again each time the work grows or its item changes.
    warm: Vec<warm::Kept>,
    /// A number that changes each time anything the driver holds of the work changes, its records, its item or the
    /// version of its flow it is on, and is never given twice in the process: what a reader that keeps what it worked
    /// out of the work knows it by ([`Driver::revision`]).
    revision: u64,
}

/// A work held whole: its brief, with what the store holds of it, read through its moves, and what is worked out of all
/// of that. A work that is not settled is held so; a settled one is while its records are read ([`works`]).
#[derive(Clone)]
struct Held {
    brief: Brief,
    /// The names used in delivered owner waits, read through the work's moves once.
    wait_names: watched::WaitNames,
    work: Work,
    /// What the work's rounds come to, each worked out once as it comes back: its rounds that are history, which later
    /// rounds of every work on its flow are judged by; its rounds that came back, which the line a round of an engine
    /// act is stopped at is drawn from ([`history::act_line`]); its rows of runs that each asked for calls and dealt
    /// with nothing, which the limit of calls of every work on its flow is drawn from ([`history::calls_line`]); and
    /// what it spent and how long its rounds took in all, which the works of its flow are judged by. Caught up each time
    /// the work grows, and started over where its records are read again ([`history::Tally`]).
    tally: history::Tally,
    /// What is said in each words block of the work: its replies, its messages and what its cell was told
    /// ([`news::Words`]). Caught up with the tally, and started over with it.
    words: news::Words,
    /// The latest version of each block of the item's card that is new to the owner after the baseline
    /// ([`news::Card`]). Caught up with the tally, and started over with it.
    card: news::Card,
    /// The work's rounds as the waits every work shares read them, on the version it is on ([`outage::Rounds`]). Caught
    /// up with the entries the work adds each time it grows.
    rounds: outage::Rounds,
    /// What the work adds to the judgments of the rounds and calls of its flow ([`judged::Part`]): worked out from its
    /// records when the judgments are read, once for each time the work grows, so that no step of it reads them all.
    part: OnceLock<Arc<judged::Part>>,
    /// What the reports of the work's rounds and pings tell of its models' prices ([`prices::Learned`]), which its
    /// warm sessions read. Caught up with the tally, and started over with it.
    learned: prices::Learned,
    /// Who did each thing a person did to the work, each once, as the work keeps them ([`Work::acted`]), with the place
    /// of the latest thing read: what an act of one of them reaching the work's item is read by. Caught up each time the
    /// work grows, and started over as it is read again from the store.
    actors: (decide::SharedMap<work::Actor, ()>, Option<Seq>),
    /// The launch of the engine that takes what happens to the work: each moment it adds names it. None only in a
    /// work held by a test that runs no launch.
    launch: Option<LaunchId>,
    /// The application of settings that takes what happens to the work with the launch ([`Driver::applied`]).
    applied: Option<u64>,
    /// The application of settings each run's round under way was given under, as the loop gave it
    /// ([`Driver::round_given`]), which what its carrier reports of the round is taken under ([`Event::round_reported`]).
    /// A round given by an earlier launch is given again by this one, so none is held from one launch to the next.
    rounds_applied: BTreeMap<decide::RunId, Option<u64>>,
    /// The calls whose results the work held as it was last read from the store, which the store keeps the texts of
    /// whatever their tools' files say: none is dropped from memory ([`Held::drop_given`]).
    stored: BTreeSet<HaltId>,
    /// The results held in memory alone that are not dropped yet, and how far what tells them was read
    /// ([`Held::drop_given`]): set again each time `stored` is.
    alone: HeldAlone,
}

impl std::ops::Deref for Held {
    type Target = Brief;

    fn deref(&self) -> &Brief {
        &self.brief
    }
}

impl std::ops::DerefMut for Held {
    fn deref_mut(&mut self) -> &mut Brief {
        &mut self.brief
    }
}

/// The results of a work held in memory alone, which [`Held::drop_given`] drops once no round will be given them again,
/// kept from one save to the next so that a save reads only what the work added since the last one.
#[derive(Clone, Debug, Default)]
struct HeldAlone {
    /// Each result held alone not dropped yet, with the runs found so far to have been given it.
    pending: BTreeMap<HaltId, BTreeSet<decide::RunId>>,
    /// How many of the records' results (`done`), of the calls made again, of the rounds and of the starts were read.
    done: usize,
    made_again: usize,
    rounds: usize,
    started: usize,
}

impl HeldAlone {
    /// Of a work as it was read from the store: nothing held alone, every entry it has read.
    fn of(work: &Work) -> HeldAlone {
        let records = &work.records;
        HeldAlone {
            pending: BTreeMap::new(),
            done: records.done.len(),
            made_again: work.made_again.len(),
            rounds: records.rounds.len(),
            started: records.started.len(),
        }
    }
}

/// How a work stands, for the driver: whether it is still to be written to and looked at.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Standing {
    /// It has not ended.
    Going,
    /// It has ended, so.
    Ended(End),
    /// The walk found a fault in the records, or the driver stopped the work for the cause kept here.
    AtFault(Option<Arc<FaultHold>>),
}

/// When the driver stopped a work and the cause it found, where known.
#[derive(Debug, PartialEq, Eq)]
pub struct FaultHold {
    pub since: Time,
    pub cause: Option<FaultCause>,
}

/// What the driver could not take when it stopped the work.
#[derive(Debug, PartialEq, Eq)]
pub enum FaultCause {
    Refused(Refused),
    Unsaved(store::Fault),
}

/// How what a source outside the works says is written into the block of that source of a work
/// ([`Driver::write_outside`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Writing {
    /// As what the source says now, a change of the block's meaning: a block that says it already is written nothing.
    Now,
    /// As an entry of a record, beside those before it ([`Driver::append`]): it is written though the block says the
    /// same already, as two things that happened may be told in the same words, and only into a block that is a record
    /// of entries.
    Entry,
    /// An entry that must be kept with the action it describes. Refusing or failing to save it fails the action too.
    RequiredEntry,
}

/// Why a step of a work did not go through.
enum StepFailed {
    /// The engine's loop refused what happened or could not update the work after saving it. The work in memory is
    /// the work as the store keeps it.
    Refused(Refused),
    /// The store did not take the work as the engine held it, because it differs from the rows the store keeps or has
    /// a value that cannot be written, for this reason: nothing of it was saved, and the store is sound. The work in
    /// memory is the work as the store keeps it.
    Unsaved(store::Fault),
    /// The store failed, and the work is ahead of it in memory.
    Store(store::Fault),
}

/// What the engine did of a work that refused what happened to it, lacks what the engine handed out for it, or was not
/// taken by the store as the engine held it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Paused {
    /// What is to be done now.
    pub todos: Vec<Todo>,
    /// Whether the engine added an observation, which says it, the work having ended or being stopped: the observations
    /// changed.
    pub observed: bool,
}

/// Why the engine pauses a work, or adds an observation for one that ended or is being stopped.
enum Cause<'a> {
    /// What happened to it was refused, from where it came.
    Refused(&'a Source, &'a Refused),
    /// It lacks what the engine handed out for it.
    Stray(&'a Effect, &'a Lacks),
    /// The store did not take it as the engine held it, for this reason.
    Unsaved(&'a store::Fault),
}

/// A work as [`Driver::works`] lists it: what the driver holds of every work, with the work itself only where it is not
/// settled. Of a settled one its records are read by naming it ([`Driver::work`]).
#[derive(Clone, Copy)]
pub struct Listed<'a> {
    pub head: &'a WorkHead,
    pub item: &'a Item,
    pub flow: &'a Compiled,
    pub on: &'a On,
    /// The revision of the work ([`Driver::revision`]).
    pub revision: u64,
    /// How the work has ended, where it has.
    pub end: Option<End>,
    /// The work, where it is held whole by right.
    pub kept: Option<Kept<'a>>,
    /// What is kept of it for whoever shows it, where it is not ([`Driver::open_with`]).
    pub page: Option<&'a Page>,
}

/// Something to be done outside the engine, for this work.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Todo {
    pub work: WorkNumber,
    pub effect: Effect,
}

/// The lot a work is in now ([`Driver::own_lot`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OwnLot {
    /// Its works, in the order their commits are made.
    pub works: Vec<WorkNumber>,
    /// The place of the version of the lot's block that holds the list.
    pub at: Seq,
}

/// A work as the driver holds it, for whoever shows it.
#[derive(Clone, Copy, Debug)]
pub struct Kept<'a> {
    pub head: &'a WorkHead,
    /// The item the work is done for.
    pub item: &'a Item,
    /// The flow installed of the name the work runs on: what decides the work where it is on that version
    /// ([`On::installed`]), and the engine's words beside the flows whatever version it is on. A work that ended on
    /// another version is read from `on` and its records alone.
    pub flow: &'a Compiled,
    /// The version of its flow the work is on, with its outline.
    pub on: &'a On,
    /// The outline of each version kept that the work was on before, in the order it was on them.
    pub passed: &'a [Arc<flow::Outline>],
    pub work: &'a Work,
    /// The installation's account records, as historical reads use them to assign usage limits.
    pub accounts: Option<&'a Accounts>,
}

impl<'a> Kept<'a> {
    fn with_accounts(self, accounts: &'a Accounts) -> Self {
        Kept {
            accounts: Some(accounts),
            ..self
        }
    }

    /// The cell of this id as the version the work is on has it: what a cell of the work is, whichever version is
    /// installed. None where that version has no such cell, or where the work is on none kept.
    pub fn cell(&self, id: &CellId) -> Option<&flow::outline::OutlinedCell> {
        self.on.outline()?.cell(id)
    }

    /// Where the datum comes from, as the version the work is on says of a datum written from outside the work: the
    /// owner, or the source that writes it. None where that version writes it from no outside, or where the work is on
    /// none kept.
    pub fn from(&self, block: &BlockId) -> Option<&str> {
        self.on.outline()?.from.get(block).map(String::as_str)
    }

    /// The number of the version of the cell's questions written with this entry of the records, as the version the
    /// work is on names the cell's questions ([`engine::asked::number_in`]). None where none was written with it, or
    /// where the work is on none kept.
    pub fn question_version(&self, cell: &CellId, at: decide::Seq) -> Option<u64> {
        engine::asked::number_in(&self.work.records, self.cell(cell)?.questions.as_ref()?, at)
    }

    /// The cell a run of the work ran at that reads now as this id, a cell taken out since
    /// ([`flow::outline::taken_out`]), as the latest version kept that the work was on before and that had it has it.
    pub fn came_from(&self, id: &CellId) -> Option<&flow::outline::OutlinedCell> {
        let now = self.on.outline()?;
        (self.passed.iter().rev()).find_map(|was| {
            let reading = flow::reading(now, was.earlier_ids.len());
            (was.cells.iter()).find(|cell| reading.cell(&cell.id) == *id)
        })
    }

    /// The versions of its flow the work was on, for reading a cell of what ran at a place by the version it ran on
    /// ([`versions::WasOn`]).
    pub fn was_on(&self) -> versions::WasOn<'a> {
        versions::WasOn::of(self.work, self.on.outline(), self.passed)
    }

    /// The saved proof of the finish that completed this work, as its historical flow names it.
    pub fn completion_proof(&self) -> Option<(BlockId, Seq)> {
        let records = &self.work.records;
        let end = decide::ended_at(End::Completed, records)?;
        let finish = records.finished.last().filter(|finish| finish.at == end)?;
        let started = records.started_of(finish.run)?;
        let proof = self.was_on().completion_proof(&started.cell, finish.at)?;
        (finish.writes.iter().any(|write| write.block == proof)).then_some((proof, finish.at))
    }

    /// What the work does next as its version reads it: what the flow installed decides, for a work on it; how it ended,
    /// for one that ended on another version or on none kept.
    pub fn decision(&self) -> Decision {
        match self.on.end() {
            Some(end) => Decision::Ended(end),
            None => decide(&self.flow.flow, &self.work.records),
        }
    }
}

/// An item to be added, with what people write for it first.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct NewItem {
    pub title: String,
    /// The name of the level it is asked to be at, which whoever adds it has checked against the installation's
    /// levels; none where none was asked, when it is given the level of its flow's root, or else `default_level`.
    pub level: Option<String>,
    /// The level it is given where none is asked and its flow holds its items to none: the installation's default.
    pub default_level: String,
    /// The name of the project it belongs to, which whoever adds it has checked against the installation's projects.
    pub project: String,
    /// The items it depends on, of its own project or another.
    pub depends_on: Vec<ItemNumber>,
    /// The tags it carries.
    pub tags: Vec<String>,
    /// What it continues, where its work starts from an existing branch or pull request and not from the head of main.
    pub continues: Option<Continues>,
    /// The name of the flow its work runs on.
    pub flow: String,
    /// What people write for it as it is added, in order.
    pub writes: Vec<FirstWrite>,
    /// Whether the owner follows it from the start.
    pub follow: bool,
    /// The items it stands under: each comes to depend on it as it is added, in the same step. An item is added under
    /// at least one of its own project, or as a root.
    pub under: Vec<ItemNumber>,
    /// Whether it is added as a root. The project must have no root of the role the flow names.
    pub root: bool,
}

/// Why an item was to be added where it was not said to stand, or to stand where it may not.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Placing {
    /// It was said to stand under no item and not to be a root.
    Nowhere,
    /// It was said to stand under items and to be a root.
    UnderAndRoot,
    /// It was to be a root, and the flow of this name has no root role.
    NotARoot(String),
    /// The project already has a root of that role, whatever has become of its work.
    HasRoot { project: String, root: ItemNumber },
}

/// A block people write as an item is added.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FirstWrite {
    pub block: BlockId,
    pub content: String,
    /// The block's value, where it is a choice.
    pub value: Option<String>,
}

/// What stops the driver.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Fault {
    /// The store failed, or holds what the driver cannot go on from.
    Store(store::Fault),
    /// A work refused to keep an entry that had to be written with the action it describes.
    RequiredEntryRefused { work: WorkNumber, why: String },
    /// Two of the flows the driver was given have this name.
    FlowTwice(String),
    /// The block of the flow that names [`DEPENDENCIES`] as its source is not what the driver writes: a choice that
    /// has the values [`WAITING`] and [`READY`] or [`MERGED`], which no cell writes.
    NotDependencies { flow: String, block: BlockId },
    /// More than one block of the flow names [`DEPENDENCIES`] as its source: the driver writes one.
    DependenciesTwice { flow: String },
    /// The block of the flow that names [`lot::LOT`] as its source is not what the driver writes and reads back: no
    /// choice, written by no cell, whose `text` holds the place of the list once and whose `between` is not empty.
    NotLot { flow: String, block: BlockId },
    /// More than one block of the flow names [`lot::LOT`] as its source: the driver writes one.
    LotTwice { flow: String },
    /// The block of the flow that names [`ahead::AHEAD`] as its source is not what the driver writes and reads back.
    NotAhead { flow: String, block: BlockId },
    /// More than one block of the flow names [`ahead::AHEAD`] as its source: the driver writes one.
    AheadTwice { flow: String },
    /// The block of the flow that names [`precheck::PRECHECK`] as its source is not what the driver writes and reads
    /// back.
    NotPrecheck { flow: String, block: BlockId },
    /// More than one block of the flow names [`precheck::PRECHECK`] as its source: the driver writes one.
    PrecheckTwice { flow: String },
    /// A work of the store runs on a flow the driver was not given.
    NoSuchFlow { work: WorkNumber, flow: String },
    /// The account in use was added for an agents' program the engine cannot run, as the settings give it no table: no
    /// round would run under it.
    AccountInUseCannotRun { account: String, program: String },
    /// The store holds an item that has not exactly one work, or a work whose item it does not hold.
    NotOneWork(ItemNumber),
    /// The store holds the outline of this version of a flow as what does not read as one, for this reason.
    Outline { version: String, why: String },
    /// A work was put on a version of its flow the store does not keep.
    NoSuchVersion { work: WorkNumber, version: String },
    /// The table of earlier ids of the flow installed would misread this version of it, which these works are on, so
    /// the table is mended in the flow. What it misreads is boxed, so that the fault, which every refusal of the driver
    /// may carry, stays small.
    EarlierIds {
        flow: String,
        version: String,
        works: Vec<WorkNumber>,
        why: Box<Misread>,
    },
    /// The store gave an item a batch of acts added, and its work, these numbers, where the driver, which numbers them
    /// as the store does, one past the last it holds, had them as `asked`: the store holds items or works the driver
    /// does not. Nothing of the batch was kept.
    Numbered {
        asked: (ItemNumber, WorkNumber),
        kept: (ItemNumber, WorkNumber),
    },
}

/// Why the driver did not do what it was asked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Failed {
    /// The driver has no such item. Nothing was changed.
    NoSuchItem(ItemNumber),
    /// An item was to be added with a title of no words. Nothing was changed.
    BlankTitle,
    /// An item was to be added carrying a tag that is no name an item may carry. Nothing was changed.
    BadTag(String),
    /// An item was to be added continuing what is no branch name or pull request number an item may name. Nothing was
    /// changed.
    BadContinues(Continues),
    /// An item was to be added continuing something, on a flow that has no cell that starts a work, which would read
    /// it. Nothing was changed.
    NoStart(String),
    /// Changes asked together were refused, each of these for its reason. None of them was made.
    NotChanged {
        asked: usize,
        refused: Vec<NotMade>,
    },
    /// An item was to be added, or changes asked together were to be made, that would leave each of these items with
    /// more open children than it has, and more than the most ([`Children`]). Nothing was changed.
    Crowded(Vec<Crowded>),
    /// An item was to be added, or changes asked together were to be made, that would leave each of these main
    /// dependencies going round, which they did not before. Nothing was changed.
    Detour(Vec<Detour>),
    /// Changes asked together were to be made that ask for each of these main dependencies and leave another, or none,
    /// in its place: the store keeps none on an item that no longer depends on the item; of an item not cancelled,
    /// none on a cancelled item beside another that is not; and of a cancelled item, none on an item of another
    /// project beside one of its own. Nothing was changed.
    NotMain(Vec<NotMain>),
    /// An item was to be added, or changes asked together were to be made, that would leave each of these items with
    /// no parent of its own project, which they had before. Nothing was changed.
    Orphaned(Vec<Orphan>),
    /// An item was to be added without a place in the tree it may have. Nothing was changed.
    NoPlace(Placing),
    /// An item was to be added on a flow whose items stand at a root, at a level other than the root level the
    /// installation holds them to. Nothing was changed.
    WrongLevel {
        flow: String,
        asked: String,
        root_level: String,
    },
    /// An item was to be added, or changes asked together were to be made, that were refused for more than one of the
    /// reasons [`Failed::Crowded`], [`Failed::Detour`], [`Failed::NotMain`] and [`Failed::Orphaned`] give, each given
    /// here. Nothing was changed.
    Several(Vec<Failed>),
    /// The driver has no such work. Nothing was changed.
    NoSuchWork(WorkNumber),
    /// An item was to be opened or closed in the running scope by a project's architect, which orders items and puts
    /// them on hold: only the owner, or a session on their word, opens and closes them. Nothing was changed.
    ScopeIsTheOwners,
    /// The driver was given no flow of this name. Nothing was changed.
    NoSuchFlow(String),
    /// The work refused the change or the driver could not update its view after saving it. `said` gives the reason
    /// in the words beside the flow ([`refused_clause`]), as when pausing a work that refused what a carrier gave.
    /// If the refusal preceded the save, nothing was changed.
    Refused {
        refused: Refused,
        said: String,
    },
    /// The store did not take the work as the engine held it, for this reason, and nothing of what was asked was kept:
    /// the work is as the store keeps it.
    Unsaved(store::Fault),
    /// The architect could not be told of a choice. The answer was rolled back with its action and notice.
    AnswerNoticeRefused {
        work: WorkNumber,
        why: String,
    },
    /// The records of the work, which ended, cannot be read again from the store, for this reason. Nothing was changed,
    /// and everything else goes on.
    Unreadable {
        work: WorkNumber,
        fault: Fault,
    },
    /// The driver is stopped, by this fault. `kept` says whether what it was asked was kept before the fault: where
    /// it was, it has happened and is not to be given again once the driver is opened again, and what follows from
    /// it is given then; where it was not, it has not happened.
    Stopped {
        fault: Fault,
        kept: bool,
    },
    /// An account was to be added under a name that is no account's name, in these words. Nothing was changed.
    AccountName(String),
    /// An account was to be added under the name of one that is added and not removed, which was added for this agents'
    /// program (whichever program the new one is added for). Nothing was changed.
    NameInUse {
        name: String,
        program: String,
    },
    /// There is no account of this name added and not removed. Nothing was changed.
    NoSuchAccount(String),
    UsageCeiling(String),
    /// The architect of the project of this name was to be told something, and no work of the project keeps what its
    /// architect is told: nobody would be told. Nothing was changed.
    NoArchitect(String),
    /// The overseer's words were said as having read the project's messages with the overseer up to the one numbered
    /// `after`, past the latest, numbered `latest`, which the overseer cannot have read. Nothing was changed.
    NotRead {
        after: u64,
        latest: u64,
    },
    /// The account in use was to be removed: another is taken first. Nothing was changed.
    RemovingInUse(String),
    /// An account was to be removed that these items, whose works have not ended, are pinned to: their works would
    /// run under none. Nothing was changed.
    Pinned {
        name: String,
        items: Vec<ItemNumber>,
    },
    /// An account was to be taken as the one the agents run under that was added for an agents' program the engine
    /// cannot run, as the settings give it no table: no round would run under it. Nothing was changed.
    ProgramCannotRun {
        name: String,
        program: String,
    },
}

impl Failed {
    /// What happened cannot have happened to a work of this flow, for this reason, said in the flow's words.
    fn refused(flow: &Compiled, refused: Refused) -> Failed {
        let said = refused::clause(&flow.waits, &refused);
        Failed::Refused { refused, said }
    }
}

impl Driver {
    /// Opens the driver on a store, with the flows the works run on, the slots of each project, the policy of when a line
    /// begins a new session, and gives everything that is to be done: what was to be done before and is not known as done, and what follows from looking at every work now,
    /// the free slots given in the engine's order.
    ///
    /// The running scope the engine stopped with stays only where that stop chose that the works go on: else the driver
    /// closes every item before it looks at any work, and keeps that it did, so that no agent round begins until the
    /// owner opens an item. A pause of everything that stood as the installation kept one before the batches is turned
    /// off. What was to be done is given all the same, a round under way at the stop among it: the records count that
    /// round as begun, and holding it back in its carrier until an item is opened would be the path the decision
    /// slots-in-the-scheduler turned down.
    ///
    /// Where a project's architect watches it ([`watched`]), what the opening does is kept in one scope of the store
    /// with the entries of what happened that it causes, which tell each architect what the opening caused in its
    /// project: what it watches is worked out of the works as the store kept them, before the opening's own steps.
    pub fn open(
        store: Box<dyn Storage + Send>,
        flows: Vec<Compiled>,
        slots: BTreeMap<String, usize>,
        policy: Option<Policy>,
        now: Time,
        launch: Launch,
    ) -> Result<(Driver, Vec<Todo>), Fault> {
        Driver::open_with(store, flows, slots, policy, now, launch, None)
    }

    /// [`Driver::open`], keeping of each settled work what `pages` works out of it while it is held whole, for whoever
    /// shows the works ([`Driver::page`]).
    pub fn open_with(
        mut store: Box<dyn Storage + Send>,
        flows: Vec<Compiled>,
        slots: BTreeMap<String, usize>,
        policy: Option<Policy>,
        now: Time,
        launch: Launch,
        pages: Option<PageOf>,
    ) -> Result<(Driver, Vec<Todo>), Fault> {
        let mut given = BTreeMap::new();
        for flow in flows {
            let mut ours = (flow.blocks.iter()).filter(|(_, b)| b.writers.outside.as_deref() == Some(DEPENDENCIES));
            if let Some((block, declared)) = ours.next() {
                if ours.next().is_some() {
                    return Err(Fault::DependenciesTwice {
                        flow: flow.name.clone(),
                    });
                }
                // default: a missing dependencies value list is refused as NotDependencies, and a work with no version
                // kept has no table to check, so it is skipped.
                let values = declared.values.as_deref().unwrap_or_default();
                let both = values.iter().any(|v| v == WAITING)
                    && values
                        .iter()
                        .any(|v| (v == READY || v == MERGED) && declared.writes.get(v).is_some());
                if !both || !declared.writers.cells.is_empty() {
                    return Err(Fault::NotDependencies {
                        flow: flow.name.clone(),
                        block: block.clone(),
                    });
                }
            }
            let mut lots = (flow.blocks.iter()).filter(|(_, b)| b.writers.outside.as_deref() == Some(lot::LOT));
            if let Some((block, declared)) = lots.next() {
                if lots.next().is_some() {
                    return Err(Fault::LotTwice {
                        flow: flow.name.clone(),
                    });
                }
                if !lot::readable(declared) {
                    return Err(Fault::NotLot {
                        flow: flow.name.clone(),
                        block: block.clone(),
                    });
                }
            }
            let mut aheads = (flow.blocks.iter()).filter(|(_, b)| b.writers.outside.as_deref() == Some(ahead::AHEAD));
            if let Some((block, declared)) = aheads.next() {
                if aheads.next().is_some() {
                    return Err(Fault::AheadTwice {
                        flow: flow.name.clone(),
                    });
                }
                if !ahead::readable(declared) {
                    return Err(Fault::NotAhead {
                        flow: flow.name.clone(),
                        block: block.clone(),
                    });
                }
            }
            let mut prechecks =
                (flow.blocks.iter()).filter(|(_, b)| b.writers.outside.as_deref() == Some(precheck::PRECHECK));
            if let Some((block, declared)) = prechecks.next() {
                if prechecks.next().is_some() {
                    return Err(Fault::PrecheckTwice {
                        flow: flow.name.clone(),
                    });
                }
                if !precheck::readable(declared) {
                    return Err(Fault::NotPrecheck {
                        flow: flow.name.clone(),
                        block: block.clone(),
                    });
                }
            }
            let name = flow.name.clone();
            if given.insert(name.clone(), flow).is_some() {
                return Err(Fault::FlowTwice(name));
            }
        }
        // Each flow given is the version installed of it, kept as the driver opens with it.
        let mut by_name = BTreeMap::new();
        for (name, flow) in given {
            let installed = versions::keep(store.as_mut(), flow).map_err(Fault::Store)?;
            by_name.insert(name, installed);
        }
        let keep_warm = store.keeping_warm().map_err(Fault::Store)?;
        let moving_on = store.moving_on().map_err(Fault::Store)?;
        let architect_answers = store.architect_answers().map_err(Fault::Store)?;
        let accounts = Accounts::new(store.accounts().map_err(Fault::Store)?, &launch.agents_programs);
        let kept = store.account_ceilings().map_err(Fault::Store)?;
        let mut usage = Usages::default();
        for (_, ceiling) in &kept {
            // Provider restrictions in the saved reading expire at their own reset.
            if let Some(reading) = &ceiling.reading
                && reading.at <= now
            {
                usage.restore_window(&ceiling.account, &ceiling.window, reading);
            }
        }
        for retained in store.retained_provider_limits().map_err(Fault::Store)? {
            let (name, addition, saved) = (retained.name.clone(), retained.addition, retained.refusals.clone());
            usage.restore_retained(retained, now);
            // What ended while the engine was stopped is not kept for the next start to restore and drop again.
            let standing = usage.retained(&name).map(|state| &state.refusals);
            if standing != Some(&saved) {
                store
                    .keep_retained_provider_limits(addition, standing)
                    .map_err(Fault::Store)?;
            }
        }
        let ceilings = ceilings::Ceilings::opened(now, kept);
        if let (Some(account), Some(program)) = (accounts.in_use(), accounts.in_use_program())
            && !accounts.runs(program)
        {
            return Err(Fault::AccountInUseCannotRun {
                account: account.to_string(),
                program: program.to_string(),
            });
        }
        let retired = store.retired_pauses().map_err(Fault::Store)?;
        let spans = spans_of(&retired);
        // A stop that stood as the engine ended no longer stands once it starts again: that is kept before anything is
        // looked at, so that the stretch it stood ends here.
        let mut stops = store.stops().map_err(Fault::Store)?;
        // What the owner chose for the works going on, by the stop that stood as the engine ended: read before the end
        // of that stop is kept, since a start after the start that read it holds them again.
        let works_go_on =
            (stops.last()).is_some_and(|last| last.what != StopAct::Over && last.works == OnRestart::GoOn);
        // The running scope the engine stopped with stays only where that stop chose that the works go on: else every
        // item is closed, kept before anything is looked at, so that nothing runs until the owner opens it.
        let mut scope = store::open_items(&store.scope_since_cleared().map_err(Fault::Store)?);
        if !works_go_on && !scope.is_empty() {
            let cleared = store::ScopeRecord {
                item: None,
                open: false,
                at: now,
                by: None,
            };
            store.keep_scope(&cleared).map_err(Fault::Store)?;
            scope.clear();
        }
        if (stops.last()).is_some_and(|last| last.what != StopAct::Over) {
            let over = StopRecord {
                what: StopAct::Over,
                at: now,
                works: OnRestart::Held,
            };
            store.keep_stop(&over).map_err(Fault::Store)?;
            stops.push(over);
        }
        // The slots of each project this driver opens with are kept where they are not the latest kept of the project:
        // the engine started with them, or the owner changed them while it was stopped. A record kept while every
        // project shared one number is no project's, so a project's first slots are kept after it.
        let mut slots_set = store.slots_set().map_err(Fault::Store)?;
        for (project, &number) in &slots {
            let latest = (slots_set.iter().rev()).find(|record| record.project.as_deref() == Some(project.as_str()));
            if latest.is_none_or(|latest| latest.slots != number) {
                let record = store::SlotsRecord {
                    project: Some(project.clone()),
                    slots: number,
                    at: now,
                };
                store.keep_slots(&record).map_err(Fault::Store)?;
                slots_set.push(record);
            }
        }
        let nightly = nightly::Nightly::new(store.nightly_reads().map_err(Fault::Store)?);
        let main_readings = store.main_readings(timed::STEP_HISTORY).map_err(Fault::Store)?;
        let loads = load::Loads::new(store.machine_holds().map_err(Fault::Store)?);
        // The launch is kept as the last step that can fail before the driver is made, and before any moment of the
        // works is taken, so that every moment of this run names it and a launch kept is one the driver can end below.
        let record = store::LaunchRecord {
            at: now,
            program: launch.program.clone(),
            settings: launch.settings,
            flows: (by_name.iter())
                .map(|(name, installed)| (name.clone(), installed.version.clone()))
                .collect(),
        };
        let id = store.keep_launch(&record).map_err(Fault::Store)?;
        let launched = Launched {
            id,
            at: now,
            program: launch.program,
        };
        // The rounds of an item pinned to none run with the program of the account in use (decision
        // the-program-follows-the-account-in-use), whatever program the policy given names: the accounts are the one
        // source of it, which the driver goes on to follow as accounts are taken and removed.
        let mut policy = policy;
        if let Some(policy) = policy.as_mut() {
            policy.program = accounts.in_use_program().map(str::to_string);
        }
        let mut driver = Driver {
            launched,
            applied: None,
            store,
            flows: by_name,
            works: Works::default(),
            fork_recovery: Vec::new(),
            of_item: BTreeMap::new(),
            released: BTreeMap::new(),
            mains: Mains::new(),
            slots,
            slots_set,
            nightly,
            main_readings,
            keep_warm,
            moving_on,
            architect_answers,
            accounts,
            spans,
            scope,
            stop_queue: BTreeSet::new(),
            stop_spans: stop_spans(&stops),
            stops,
            every: RefCell::default(),
            fault: None,
            policy,
            checked: BTreeMap::new(),
            move_checked: BTreeMap::new(),
            move_origin: None,
            well: decide::Map::new(),
            looked_at_host: None,
            unreadable_main: BTreeMap::new(),
            main_lines: BTreeMap::new(),
            lot_most: BTreeMap::new(),
            batches_declared: BTreeSet::new(),
            batches_started: BTreeSet::new(),
            reach: launch.reach,
            merging_apart: BTreeSet::new(),
            runs_ahead: BTreeSet::new(),
            precheck_most: BTreeMap::new(),
            main_read: BTreeMap::new(),
            test_limit: BTreeMap::new(),
            ticked: None,
            pinging: BTreeSet::new(),
            along: BTreeMap::new(),
            queued: BTreeMap::new(),
            loads,
            usage,
            ceilings,
            checks: RefCell::default(),
            in_order: RefCell::default(),
            fast: RefCell::default(),
            readings: RefCell::default(),
            outlines: versions::Outlines::default(),
            unread: RefCell::default(),
            pages,
            queue_lines: RefCell::default(),
            stood: RefCell::default(),
            taken: 0,
            settled_lines: RefCell::default(),
            judgments: RefCell::default(),
            red_book: RefCell::default(),
            children: None,
            root_level: None,
            run_pages: BTreeMap::new(),
            unreadable: Vec::new(),
            loops_said: BTreeMap::new(),
            watched: BTreeMap::new(),
            of_works: BTreeMap::new(),
            beside_watched: watched::Beside::default(),
            acting: None,
        };
        for record in driver.accounts.every_record() {
            if record.what == AccountAct::Added {
                driver.works.limits.added(&record.name, record.at);
            }
        }
        // Whether what the opening does is kept in one scope of the store, which a failure then rolls back.
        let mut scoped = false;
        // What is done from here may fail, and the launch then ends where the store can still say so.
        let mut begin = || -> Result<Vec<Todo>, Fault> {
            let items = driver.store.items().map_err(Fault::Store)?;
            driver.mains = driver.store.mains().map_err(Fault::Store)?;
            driver.outlines = versions::outlines(driver.store.as_ref())?;
            let heads = driver.store.works().map_err(Fault::Store)?;
            for head in &heads {
                if !driver.flows.contains_key(&head.flow) {
                    return Err(Fault::NoSuchFlow {
                        work: head.number,
                        flow: head.flow.clone(),
                    });
                }
                if !items.iter().any(|item| item.number == head.item)
                    || driver.of_item.insert(head.item, head.number).is_some()
                {
                    return Err(Fault::NotOneWork(head.item));
                }
            }
            if let Some(item) = items.iter().find(|item| !driver.of_item.contains_key(&item.number)) {
                return Err(Fault::NotOneWork(item.number));
            }
            for item in &items {
                for change in item.changes() {
                    release(&mut driver.released, item, change);
                }
            }
            let mut items: BTreeMap<ItemNumber, Item> = items.into_iter().map(|item| (item.number, item)).collect();
            // Each work is read in turn, and nothing is written meanwhile. One that settled on the version it is on is
            // taken in, and its records let go before the next is read, so that the records of the works that ended are
            // never held together. The rest are kept as they were read until every version was checked.
            //
            // No version a work is on may be misread by the table installed, which every work is read through as it is
            // moved, judged and reopened; each is checked before any work is moved.
            let mut misread: BTreeMap<(String, String), (Misread, Vec<WorkNumber>)> = BTreeMap::new();
            let mut to_move = Vec::new();
            for head in heads {
                let installed = driver.flows[&head.flow].clone();
                let item = items.remove(&head.item).ok_or(Fault::NotOneWork(head.item))?;
                let mut work = driver.store.load(head.number).map_err(Fault::Store)?;
                driver.works.note_loaded();
                versions::read(&mut work, head.number, &driver.outlines)?;
                let on = match work.version().map(|on| on.version.clone()) {
                    None => None,
                    Some(None) => Some(On::NotKept {
                        end: versions::ended_unkept(&work.records),
                    }),
                    Some(Some(version)) if version == installed.version => Some(installed.on()),
                    Some(Some(version)) => {
                        let outline = versions::outline_of(&driver.outlines, head.number, &version)?;
                        if let Some(why) = versions::misread(&installed.outline, &outline) {
                            let key = (head.flow.clone(), version);
                            misread.entry(key).or_insert((why, Vec::new())).1.push(head.number);
                            continue;
                        }
                        versions::ended(&outline, &work.records).map(|end| {
                            let reading = flow::reading(&installed.outline, outline.earlier_ids.len());
                            On::Earlier {
                                version,
                                outline,
                                end,
                                reading,
                            }
                        })
                    }
                };
                match on {
                    Some(on) => {
                        driver.hold_opened(now, (head, item, installed.flow.clone(), on), work);
                        driver.rest_with(0);
                    }
                    None => to_move.push((head, item, installed, work)),
                }
            }
            if let Some(((flow, version), (why, works))) = misread.into_iter().next() {
                return Err(Fault::EarlierIds {
                    flow,
                    version,
                    works,
                    why: Box::new(why),
                });
            }
            // Where a project's architect watches it, what the opening does from here is kept in one scope of the store
            // with the entries of what happened that it causes ([`watched`]): a stop keeps none of it, and the next
            // opening does all of it again, as nothing is given to be done before the opening ends.
            if driver.watches_any() {
                driver.store.open_scope().map_err(Fault::Store)?;
                scoped = true;
            }
            // The works the opening moves onto the flow installed or finds the records of to be no work's: how each
            // stood before is not known to what the architect of its project watches.
            let mut anew: BTreeSet<WorkNumber> = driver.unreadable.iter().map(|(number, _)| *number).collect();
            let mut moved_items = BTreeSet::new();
            let mut handoff = BTreeSet::new();
            // Each work is held on its version. One that has not ended on an earlier version is put on the installed one,
            // and one kept before versions were is put on one; each such move is kept before anything is looked at.
            for (head, item, installed, mut work) in to_move {
                let on = match work.version().and_then(|on| on.version.clone()) {
                    // Kept before versions were, the work is read once by the flow installed: ended there, it ran on a
                    // version not kept; else it goes on, on the installed one.
                    None => match standing_of(&installed.flow, &work).0 {
                        Standing::Ended(end) => {
                            work.onto(driver.taken_at(now), None, decide::Reading::default());
                            On::NotKept { end }
                        }
                        Standing::Going | Standing::AtFault(_) => {
                            work.onto(
                                driver.taken_at(now),
                                Some(installed.version.clone()),
                                decide::Reading::default(),
                            );
                            installed.on()
                        }
                    },
                    Some(version) => {
                        let outline = versions::outline_of(&driver.outlines, head.number, &version)?;
                        if driver.architect_answers
                            && watched::watches_owner_waits(&installed.outline)
                            && !watched::watches_owner_waits(&outline)
                        {
                            handoff.insert(head.number);
                        }
                        versions::put_on(&mut work, driver.taken_at(now), Some(&*outline), &installed);
                        installed.on()
                    }
                };
                let passed = versions::passed(&work, &driver.outlines);
                conversation::carry_owner_messages(&mut work, &passed, &installed.outline, &installed.flow)
                    .map_err(Fault::Store)?;
                driver.store.save(head.number, &work).map_err(Fault::Store)?;
                let (number, item_number) = (head.number, head.item);
                let goes_on = on.installed();
                if driver.hold_opened(now, (head, item, installed.flow.clone(), on), work) {
                    anew.insert(number);
                }
                if goes_on {
                    moved_items.insert(item_number);
                    anew.insert(number);
                }
            }
            // In the order of the works, whichever was moved.
            driver.unreadable.sort_by_key(|(number, _)| *number);
            driver.fork_recovery.sort_by_key(|fork| fork.work);
            driver.held_all_changed();
            driver.keep_times(now)?;
            // What each project's architect watches is worked out of the works as the store kept them, before the
            // opening's own steps, so that what those cause is told once they are done.
            driver.watch_as_opened(now, &anew);
            // Install the rules before a lot or the opening look can give a work its first review.
            let mut stopped = Vec::new();
            driver.bring_reach(now, &mut stopped)?;
            // A round of a lot's check given again while another work of the lot is past its check would wait for what
            // no round under way gives again: the list is written anew into each work of such a lot first, which stops
            // the lot's rounds under way instead of giving them again (decision a-lot-is-a-datum-the-engine-writes).
            // The works before a failed lot's first failing one merge while the others are still in their check: such a
            // lot is listed anew only once no merge of it is under way, as a lot of its own would be given the turn
            // beside them, and a merge stopped part way may have landed.
            driver.merging_apart = (driver.turns().into_values())
                .filter(|lot| driver.merges_apart(lot))
                .collect();
            let apart: Vec<Vec<WorkNumber>> = (driver.turns().into_values())
                .filter(|lot| !driver.merging_apart.contains(lot) && driver.checked_apart(lot))
                .collect();
            for lot in apart {
                stopped.extend(driver.check_again(now, &lot, false)?);
            }
            // Where its merges are over already, a lot that merges apart is listed at once, before its rounds are given.
            stopped.extend(driver.list_without_merged(now)?);
            // What was to be done is worked out before the works are looked at: looking adds to it. The stops of the
            // lots checked again are among it.
            let mut todos = driver.pending();
            stopped.retain(|todo| !todos.contains(todo));
            todos.extend(stopped);
            // What each work's blocks of what its item depends on and of whether it runs are to say is worked out of the
            // works as the store gave them, before any is written to; then each work that has not ended has each block
            // written where it says otherwise, and is looked at, given no slot, so that the free slots go to the works in
            // the engine's order once all have been looked at.
            let wanted: Vec<(WorkNumber, Vec<(Source, Event)>)> = {
                let items = driver.standings();
                (driver.works.unsettled_numbered())
                    .map(|(number, held)| {
                        let writes = (driver.wanted(held).map(|event| (Source::Dependencies, event)))
                            .into_iter()
                            .chain(
                                driver
                                    .running_wanted(&items, held)
                                    .map(|event| (Source::Running, event)),
                            );
                        (*number, writes.collect())
                    })
                    .collect()
            };
            for (number, writes) in wanted {
                if handoff.contains(&number) {
                    // The handoff is taken before the first walk on the new flow.
                    continue;
                }
                let events = writes.into_iter().chain([(Source::Look, Event::Look)]);
                for (from, event) in events {
                    let (room, gate) = (driver.room(Some(number), false, now), driver.gate_of(number));
                    let Driver {
                        store, works, policy, ..
                    } = &mut driver;
                    let Some(change) = works
                        .get_mut(&number)
                        .filter(|change| change.held.standing == Standing::Going)
                    else {
                        continue;
                    };
                    let held = &mut *change.held;
                    let leave = (room, gate.clone());
                    let paused = match step(store.as_mut(), held, policy.as_ref(), now, event, (room, gate), None) {
                        Ok((effects, _)) => {
                            todos.extend(effects.into_iter().map(|effect| held.todo(effect)));
                            continue;
                        }
                        Err(StepFailed::Store(fault)) => return Err(Fault::Store(fault)),
                        // What the work refuses pauses it, and nothing else: the others are looked at as they were.
                        Err(StepFailed::Refused(refused)) => {
                            pause_refused_in(store.as_mut(), held, policy.as_ref(), now, &from, &refused, leave)
                        }
                        Err(StepFailed::Unsaved(fault)) => {
                            pause_unsaved_in(store.as_mut(), held, policy.as_ref(), now, &fault, leave)
                        }
                    };
                    todos.extend(paused.map_err(Fault::Store)?);
                }
            }
            // This also takes any dependencies written with the first handoff before the recipient is walked.
            if !handoff.is_empty() || (driver.architect_answers && !moved_items.is_empty()) {
                driver.notice_with(
                    now,
                    watched::Handoff::Installed {
                        watchers: &handoff,
                        moved: &moved_items,
                    },
                    &mut todos,
                )?;
            }
            let todos = driver.finish_todos(now, todos)?;
            if scoped {
                driver.store.commit_scope().map_err(Fault::Store)?;
            }
            driver.rest_with(0);
            Ok(todos)
        };
        match begin() {
            Ok(todos) => Ok((driver, todos)),
            Err(fault) => {
                if scoped {
                    // default: what the opening wrote in its scope is rolled back where the store can still do it; a
                    // store that cannot has failed, and the fault given below is what is left to say.
                    let _ = driver.store.roll_back_scope();
                }
                // default: a failure of the store is what stopped the engine and may stop this too, and the fault given
                // below is what is left to say.
                let _ = driver.end_launch(
                    now,
                    store::EndHow::Fault,
                    format!("the driver could not open: {fault:?}"),
                );
                Err(fault)
            }
        }
    }

    /// Holds the work as the store gave it as the driver opens, on this version. A work that has not ended and whose
    /// history the engine cannot read is held at fault. Gives whether the engine could not read it.
    fn hold_opened(
        &mut self,
        now: Time,
        (head, item, flow, on): (WorkHead, Item, Arc<Compiled>, On),
        work: Work,
    ) -> bool {
        let number = head.number;
        let passed = versions::passed(&work, &self.outlines);
        let mut forks = history::ForkRecovery::of_work(number, &work);
        let (held, refused) = Held::opened(
            head,
            item,
            flow,
            on,
            passed,
            work,
            (self.policy.as_ref(), self.taken_at(now), &mut forks),
        );
        // What holds every work at once has taken nothing of the work yet.
        held.turn_changed.set(Some(0));
        self.fork_recovery.extend(forks);
        let unread = refused.is_some();
        self.unreadable.extend(refused.map(|refused| (number, refused)));
        self.works.insert(number, held);
        unread
    }

    /// The time as a thing taken by the launch this driver runs on.
    fn taken_at(&self, now: Time) -> Taken {
        Taken {
            at: now,
            launch: Some(self.launched.id),
            applied: self.applied,
            round: None,
        }
    }

    /// The round of this run of the work is given, at this step of the loop, to the carrier of agents' rounds, which
    /// takes the settings in force as it is given and keeps them to the round's end: what the carrier reports of the
    /// round is taken under the application in force now, whatever application comes before it ends. A round given
    /// again, as the next round of its run is, is noted again.
    pub fn round_given(&mut self, work: WorkNumber, run: decide::RunId) {
        let applied = self.applied;
        // Nothing a reader reads of the work changes by it, so the work is not noted as changed.
        if let Some(held) = self.works.get_mut_unread(&work) {
            held.rounds_applied.insert(run, applied);
        }
    }

    /// The launch of the engine this driver runs on.
    pub fn launched(&self) -> &Launched {
        &self.launched
    }

    /// Keeps how the launch this driver runs on ended, at this time. The first end kept for a launch is the one it has.
    pub fn end_launch(&mut self, now: Time, how: store::EndHow, why: String) -> Result<(), store::Fault> {
        self.store.keep_launch_end(&store::LaunchEnd {
            launch: self.launched.id,
            at: now,
            how,
            why,
        })
    }

    /// Adds an item together with its one work and with what people write for it first, all of it or none, and gives
    /// their numbers with what is to be done, and each item it leaves with more open children than the warning
    /// ([`Driver::hold_children`]). The work is added paused, so that it begins no round until the owner lets it on.
    /// What is kept of it from its start is, in this order, its pause, what the driver says of the item's dependencies,
    /// what people wrote, and what follows from looking at it then. An item that would leave an item with more open
    /// children than the most is refused ([`Failed::Crowded`]). So is one that would leave a main dependency going
    /// round ([`Failed::Detour`]), and one that is added with no place in the tree: it stands under
    /// the items `under` names, each of which comes to depend on it in the same transaction, or it is a root of the
    /// tree, on a flow that says its items stand at a root ([`Failed::NoPlace`]). Where it stands under items, each is
    /// judged as a change of it to depend on the new item is ([`changes::judge`]), and where it would leave an item
    /// with no parent of its own project that had one it is refused ([`Failed::Orphaned`]); each reason it is refused
    /// for is given ([`Failed::Several`]).
    ///
    /// The driver keeps no key of the caller's for an add: a caller that was stopped before it had the numbers finds
    /// the item among those the driver shows, or adds it again as another item.
    ///
    /// An item added with `follow` set is followed from its first entry, after its pause.
    pub fn add(
        &mut self,
        now: Time,
        new: NewItem,
        by: &Actor,
    ) -> Result<(ItemNumber, WorkNumber, Vec<Todo>, Vec<Crowded>), Failed> {
        let scoped = self.open_watch_by(Some(by))?;
        let done = self.add_in_scope(now, new, by);
        self.close_watch(scoped, done)
    }

    /// [`Driver::add`], within the scope of the store its call opened ([`Driver::open_watch`]).
    fn add_in_scope(
        &mut self,
        now: Time,
        new: NewItem,
        by: &Actor,
    ) -> Result<(ItemNumber, WorkNumber, Vec<Todo>, Vec<Crowded>), Failed> {
        self.going()?;
        if new.title.trim().is_empty() {
            return Err(Failed::BlankTitle);
        }
        if let Some(on) = (new.depends_on.iter().chain(&new.under)).find(|on| !self.of_item.contains_key(*on)) {
            return Err(Failed::NoSuchItem(*on));
        }
        // Each item it stands under is changed with its work.
        for parent in &new.under {
            self.make_whole(self.of_item[parent])?;
        }
        if let Some(tag) = new.tags.iter().find(|tag| changes::tag_fault(tag).is_some()) {
            return Err(Failed::BadTag(tag.clone()));
        }
        let Some(installed) = self.flows.get(&new.flow).cloned() else {
            return Err(Failed::NoSuchFlow(new.flow));
        };
        let flow = installed.flow.clone();
        if let Some(continues) = &new.continues {
            if changes::continues_fault(continues).is_some() {
                return Err(Failed::BadContinues(continues.clone()));
            }
            if !changes::starts(&flow) {
                return Err(Failed::NoStart(new.flow));
            }
        }
        let at_root = flow.root == Some(flow::Root::Architect);
        match (new.root, new.under.is_empty()) {
            (true, false) => return Err(Failed::NoPlace(Placing::UnderAndRoot)),
            (false, true) => return Err(Failed::NoPlace(Placing::Nowhere)),
            (true, true) if !at_root => return Err(Failed::NoPlace(Placing::NotARoot(new.flow))),
            _ => {}
        }
        if let Some(role) = flow.root
            && let Some(root) = self.root_for(&new.project, role)
        {
            return Err(Failed::NoPlace(Placing::HasRoot {
                project: new.project,
                root,
            }));
        }
        if at_root && !new.root {
            return Err(Failed::NoPlace(Placing::UnderAndRoot));
        }
        let level = changes::added_at(&flow, self.root_level.as_deref(), new.level, new.default_level).map_err(
            |(asked, root_level)| Failed::WrongLevel {
                flow: new.flow.clone(),
                asked,
                root_level,
            },
        )?;
        let mut depends_on = new.depends_on;
        depends_on.sort();
        depends_on.dedup();
        let mut under = new.under;
        under.sort();
        under.dedup();
        let mut tags = new.tags;
        tags.sort();
        tags.dedup();
        // The version the work is added on is its first entry (decision `a-move-is-read-through-the-renumberings`).
        let mut work = Work::default();
        work.added_on(installed.version.clone());
        // Each thing the person does is kept with who did it; the blocks of what the item waits for and of whether it
        // runs are the engine's. It runs as the items it stands under leave it: on hold where each is, in the running
        // scope where one is. Whether it runs is written first, as a write taken in the room below may begin an act of
        // the engine's, which takes no slot.
        let standing = self.standing_under(Some(&new.project), &under);
        let mut first: Vec<_> = (running::block_running(&flow, &standing, &work).into_iter())
            .map(|event| (event, false))
            .collect();
        if new.follow {
            first.push((Event::Followed { added: true, why: None }, true));
        }
        first.extend(
            self.block(&flow, &depends_on, &work)
                .into_iter()
                .map(|event| (event, false)),
        );
        first.extend(new.writes.into_iter().map(|write| {
            let wrote = Event::Wrote {
                block: write.block,
                by: Outsider::Person,
                content: write.content,
                matters: true,
                value: write.value,
            };
            (wrote, true)
        }));
        let acted = Acted::by(by.clone());
        // What is written as the item is added is taken in a room that begins nothing, so that no run starts before the
        // last of it is in. The work is then looked at in the room the engine leaves it, a slot free being one no work
        // waits for.
        let mut effects = Vec::new();
        let taking = Room {
            slot: false,
            ..Room::FREE
        };
        // The item is new and pinned to none: the rounds the waits every work shares hold.
        let gate = self.holding().shared;
        for (event, by_person) in first {
            let before = work.tick();
            effects.extend(
                handle_held(&flow, &mut work, self.taken_at(now), event, taking, gate)
                    .map_err(|refused| Failed::refused(&flow, refused))?,
            );
            if by_person {
                stamp(&mut work, before, Some(&acted));
            }
        }
        stamp_added(&mut work, &acted);
        // A work whose item runs as it is added has come to run: what starts it is written with the rest.
        if let Some(event) = start(&flow, &work) {
            effects.extend(
                handle_held(&flow, &mut work, self.taken_at(now), event, taking, gate)
                    .map_err(|refused| Failed::refused(&flow, refused))?,
            );
        }
        // A slot of the item's project is free for it where fewer of its works take one than it has.
        let room = Room {
            slot: self.slot_free(&self.taking(), Some(new.project.as_str()), None),
            turn: None,
            check: None,
        };
        effects.extend(
            handle_held(&flow, &mut work, self.taken_at(now), Event::Look, room, gate)
                .map_err(|refused| Failed::refused(&flow, refused))?,
        );
        let first = First {
            title: new.title,
            level: Some(level),
            project: Some(new.project),
            depends_on,
            tags,
            continues: new.continues,
        };
        // The item to be added has no number yet: one past every item's stands for it, as the store gives the next.
        // default: the first item is numbered 1 when none exists, and an unknown flow is refused as NoSuchFlow.
        let adding = ItemNumber(self.of_item.keys().next_back().map_or(1, |last| last.0 + 1));
        // Each item it stands under comes to depend on it, as a change of that item to would be judged.
        let depends = ItemChange::DependsOn(adding);
        if !under.is_empty() {
            let mut planned = self.planned();
            planned.insert(
                adding,
                Planned {
                    item: Item::new(adding, now, first.clone(), Vec::new()),
                    merging: false,
                    reserved: false,
                    merge_may_have_landed: false,
                    merge_under_way: false,
                    ended: None,
                    letting_go: false,
                    placed: false,
                    starts: changes::starts(&flow),
                    root_level: changes::root_level(&flow, self.root_level.as_deref()),
                    main_dependent: None,
                },
            );
            let asked: Vec<(ItemNumber, Asked)> = (under.iter())
                .map(|parent| (*parent, Asked::Item(depends.clone())))
                .collect();
            changes::judge(&planned, &asked).map_err(|refused| Failed::NotChanged {
                asked: asked.len(),
                refused,
            })?;
        }
        let crowded = self.held_to_what_it_leaves((Some(adding), at_root), |items, ended, _| {
            items.push(Item::new(adding, now, first.clone(), Vec::new()));
            ended.insert(adding, None);
            for item in items.iter_mut().filter(|item| under.contains(&item.number)) {
                item.changed(Change {
                    at: now,
                    what: depends.clone(),
                    why: Some(ADDED_UNDER.to_string()),
                    by: Some(by.clone()),
                });
            }
        })?;
        let (item, number) = (self.store)
            .add(
                &first,
                &new.flow,
                now,
                &work,
                Dependents {
                    items: &under,
                    why: Some(ADDED_UNDER),
                    by: Some(by),
                },
            )
            .map_err(|fault| self.stop(Fault::Store(fault), false))?;
        let crowded = (crowded.into_iter())
            .map(|crowded| Crowded {
                item: crowded.item.or(Some(item)),
                ..crowded
            })
            .collect();
        match self.store.mains() {
            Ok(mains) => self.set_mains(mains),
            Err(fault) => return Err(self.stop(Fault::Store(fault), true)),
        }
        let head = WorkHead {
            number,
            item,
            flow: new.flow,
            added: now,
        };
        let mut held = Held::new(
            head,
            Item::new(item, now, first, Vec::new()),
            flow,
            installed.on(),
            Vec::new(),
            work,
            (self.policy.as_ref(), Some(self.launched.id)),
        )
        .map_err(|refused| Failed::refused(&installed.flow, refused))?;
        held.applied = self.applied;
        let mut todos: Vec<Todo> = effects.into_iter().map(|effect| held.todo(effect)).collect();
        self.works.insert(number, held);
        self.of_item.insert(item, number);
        self.item_added(item);
        if under.is_empty() {
            if let Err(fault) = self.bring_reach(now, &mut todos) {
                return Err(self.stop(fault, true));
            }
            // What the architect of the item's project watches is worked out with the item in it, which gives away no
            // slot unless it tells the architect something.
            // A root on a flow that has the block of [`ANSWERING`] is told how the switch stands at once.
            if let Err(fault) = self.notice(now, &mut todos) {
                return Err(self.stop(fault, true));
            }
            return Ok((item, number, self.coalesce_reissued_calls(todos), crowded));
        }
        // The items it stands under depend on it, as the store keeps them, and say what they wait for now.
        let mut dependencies = BTreeSet::new();
        for parent in &under {
            let work = self.of_item[parent];
            dependencies.insert(work);
            self.change_item(
                work,
                Change {
                    at: now,
                    what: ItemChange::DependsOn(item),
                    why: Some(ADDED_UNDER.to_string()),
                    by: Some(by.clone()),
                },
            );
        }
        let todos = self.followed_dependencies(now, (&dependencies, &BTreeSet::new()), todos)?;
        Ok((item, number, todos, crowded))
    }

    /// Makes this change, which the store has kept, to the item of the work of this number, where the driver holds the
    /// work: every change of an item the driver holds is made here, and none of the copies an act is judged on, so that
    /// what items stopped depending on is kept with the changes ([`Driver::released_since`]). Whether the driver holds
    /// the work.
    fn change_item(&mut self, work: WorkNumber, change: Change) -> bool {
        let Some(change_work) = self.works.get_mut(&work) else {
            return false;
        };
        let held = &mut *change_work.held;
        release(&mut self.released, &held.item, &change);
        held.item.changed(change);
        held.revision = next_revision();
        true
    }

    /// The latest time an item of this project, or of none, stopped depending on this item, as the changes of the items
    /// say it; none where none did. One entry of what the driver keeps of it is read, however many items and changes
    /// there are.
    pub fn released_since(&self, item: ItemNumber, project: Option<&str>) -> Option<Time> {
        self.released.get(&(item, project.map(str::to_string))).copied()
    }

    /// Every item as changes of it are judged: how its work stands and how far it has gone ([`Planned`]). Whether the
    /// work has ended is asked here, not whether the item's cancel stands ([`Driver::cancelled_unended`]).
    fn planned(&self) -> BTreeMap<ItemNumber, Planned> {
        (self.works.every_seen())
            .map(|seen| {
                let (held, gone) = (seen.brief(), seen.gone());
                let planned = Planned {
                    item: held.item.clone(),
                    merging: gone.merging,
                    reserved: gone.reserved,
                    merge_under_way: gone.merge_under_way,
                    merge_may_have_landed: gone.merge_may_have_landed,
                    ended: match held.standing {
                        Standing::Ended(end) => Some(end),
                        _ => None,
                    },
                    letting_go: gone.letting_go,
                    placed: gone.placed,
                    starts: changes::starts(&held.flow),
                    root_level: changes::root_level(&held.flow, self.root_level.as_deref()),
                    main_dependent: self.mains.get(&held.item.number).copied(),
                };
                (held.item.number, planned)
            })
            .collect()
    }

    /// Sets how many open children an act may leave an item with ([`changes::crowding`]): from now on, an item added
    /// or changes asked together that leave an item with more than it had, and more than the most, are refused, and
    /// past the warning they are done and said to have left it so.
    pub fn hold_children(&mut self, children: Children) {
        self.children = Some(children);
    }

    /// Sets the level of an item on a flow whose items stand at a root ([`changes::root_level`]): from now on, such an
    /// item is added at it where it is asked for none and is refused at another, and is changed to no other level.
    pub fn hold_root_level(&mut self, level: String) {
        self.root_level = Some(level);
    }

    /// Takes what the address of a run of CI begins with, of each project whose host has a page for its runs.
    pub fn hold_run_pages(&mut self, pages: BTreeMap<String, String>) {
        self.run_pages = pages;
    }

    /// A run of the project's CI, as a text the architect reads names it: its address where the project's host has a
    /// page for it, else its number.
    pub fn run_said(&self, project: Option<&str>, run: &str) -> String {
        run_said(&self.run_pages, project, run)
    }

    /// The works that have not ended, each with what the settings give the rounds of its item: its project, its level and
    /// the program of the account it is pinned to. What a change of the settings is judged against, so that none takes
    /// away what a work still under way runs on ([`Driver::apply_settings`]).
    pub fn unfinished(&self) -> Vec<WorkUse> {
        let mut found: Vec<WorkUse> = (self.works.unsettled())
            .filter(|held| !matches!(held.standing, Standing::Ended(_)))
            .map(|held| WorkUse {
                work: held.head.number,
                item: held.item.number,
                project: held.item.project.clone(),
                level: held.item.level.clone(),
                pin: held.item.account.clone(),
            })
            .collect();
        found.sort_by_key(|used| used.work);
        found
    }

    /// What a text as the settings is judged by: the account in use with its program, and the works that have not
    /// ended. The page judges a text by it before it writes the file, and the loop judges it again, with what the loop
    /// holds at that moment, before it puts the settings in force.
    pub fn judging(&self) -> Judging {
        let accounts = self.accounts();
        Judging {
            in_use: (accounts.in_use().zip(accounts.in_use_program())).map(|(account, program)| InUse {
                account: account.to_string(),
                program: program.to_string(),
            }),
            unfinished: self.unfinished(),
        }
    }

    /// Puts settings in force at the time the caller's clock gives, as the engine runs: what the policy, the slots of
    /// each project, the open children and the root level give the driver are replaced, the sessions each work keeps
    /// warm are worked out again, and what a thing the engine takes from now names as the settings it ran with is this
    /// application, which the store keeps with their text. Of the policy, the program the rounds of items pinned to
    /// none run with stays that of the account in use. The slots of a project the settings no longer name are taken
    /// out, which bounds its works' rounds no more (they are refused, saying the installation carries the project no
    /// longer); those of a project that changed are set as [`Driver::set_slots`] sets them. Every work is looked at again
    /// under the new policy. Gives what is to be done: the slots a project gained go to its works that wait for one.
    pub fn apply_settings(&mut self, now: Time, applied: Applied) -> Result<Vec<Todo>, Failed> {
        let scoped = self.open_watch_by(None)?;
        let done = self.apply_settings_in_scope(now, applied);
        self.close_watch(scoped, done)
    }

    /// [`Driver::apply_settings`], within the scope of the store its call opened ([`Driver::open_watch`]).
    fn apply_settings_in_scope(&mut self, now: Time, applied: Applied) -> Result<Vec<Todo>, Failed> {
        self.going()?;
        let record = store::AppliedRecord {
            launch: self.launched.id,
            at: now,
            settings: applied.text,
        };
        let n = match self.store.keep_settings_applied(&record) {
            Ok(n) => n,
            Err(fault) => return Err(self.stop(Fault::Store(fault), false)),
        };
        self.applied = Some(n);
        // A settled work names the application in force as it is loaded, and keeps no session warm.
        self.works.let_go(0);
        let numbers = self.held_whole();
        for number in &numbers {
            if let Some(held) = self.works.get_mut_unread(number) {
                held.applied = Some(n);
            }
        }
        if let (Some(policy), Some(mut applied)) = (self.policy.as_ref(), applied.policy) {
            applied.program = policy.program.clone();
            self.policy = Some(applied);
            for number in &numbers {
                if let Some(change) = self.works.get_mut(number) {
                    change.held.warm_again(self.policy.as_ref());
                }
            }
        }
        self.children = applied.children;
        self.root_level = applied.root_level;
        self.run_pages = applied.run_pages;
        let gone: Vec<String> = (self.slots.keys())
            .filter(|project| !applied.slots.contains_key(*project))
            .cloned()
            .collect();
        for project in gone {
            self.slots.remove(&project);
        }
        // Each work is looked at as the policy now says, so that a line whose session ran on another model begins a new
        // one at its next round, as an engine that opens with the policy does.
        let mut todos = match self.look(now) {
            Ok(todos) => todos,
            Err(fault) => return Err(self.stop(fault, true)),
        };
        for (project, slots) in &applied.slots {
            todos.extend(self.set_slots_in_scope(now, project, *slots)?);
        }
        self.filled_after(now, todos)
    }

    /// How each item's work has ended, none for one that has not, as they stand. It answers whether the work has ended,
    /// which is not whether the item's cancel stands ([`Driver::cancelled_unended`]): an item cancelled while a round of
    /// its work is under way has none, as the owner's page reads it too.
    fn ends(&self) -> BTreeMap<ItemNumber, Option<End>> {
        (self.works.every())
            .map(|held| {
                let end = match held.standing {
                    Standing::Ended(end) => Some(end),
                    _ => None,
                };
                (held.item.number, end)
            })
            .collect()
    }

    /// The items whose cancel stands, a cancel with no reopen after it, while their work has not ended: a round of it is
    /// still under way. The store reads an item as cancelled from its cancel alone, so these are cancelled for the main
    /// dependency though [`Driver::ends`] gives them none ([`changes::cancelled`]). No act changes one: a reopen is
    /// judged by how the work stands ([`Driver::planned`]), which is not ended for them.
    fn cancelled_unended(&self) -> BTreeSet<ItemNumber> {
        (self.works.unsettled())
            .filter(|held| !matches!(held.standing, Standing::Ended(_)) && held.work.records.cancelled().is_some())
            .map(|held| held.item.number)
            .collect()
    }

    /// The items on a flow whose items stand at a root, as the version each one's work is on says
    /// ([`flow::Outline::root`]): each stands there rightly, and needs no item over it.
    fn rooted(&self) -> BTreeSet<ItemNumber> {
        (self.works.every())
            .filter(|held| held.on.architect())
            .map(|held| held.item.number)
            .collect()
    }

    /// The project's architect, whatever has become of its work.
    pub fn root_of(&self, project: &str) -> Option<ItemNumber> {
        self.root_for(project, flow::Root::Architect)
    }

    /// The project's item of this role. The architect keeps it whatever has become of its work; a cancelled batch item
    /// leaves it to the next one added.
    pub fn root_for(&self, project: &str, role: flow::Root) -> Option<ItemNumber> {
        (self.works.every())
            .filter(|held| held.item.project.as_deref() == Some(project))
            .filter(|held| held.on.root_role() == Some(role))
            .filter(|held| role == flow::Root::Architect || held.standing != Standing::Ended(End::Cancelled))
            .map(|held| held.item.number)
            .min()
    }

    /// What an act does to the items, held to what it may leave: `act` makes, on copies of every item and of how each
    /// one's work has ended (none for one that has not), what the act leaves them as, and gives the main dependencies
    /// the act chooses, each by the item it is on, in the order chosen; the main dependencies are worked out from them
    /// as the store will once the act is kept ([`store::settled`]). Each of these the act leaves wrong is found, and
    /// the act is refused with all of them (decision `an-item-needs-a-parent`): each main dependency going round that
    /// the act leaves ([`store::detours`]), which only one it chose can be, as the store moves any other, and which
    /// goes round by way of items not cancelled alone; each main dependency it asks for and does not leave
    /// ([`changes::not_main`]); each item it leaves with no parent of its own project, that had one before
    /// ([`changes::new_orphans`]), each item on a flow whose items stand at a root standing there rightly, the item the
    /// act adds among them where `rooted` says its flow is such a flow; and, where the driver holds the act to how many
    /// open children it may leave an item with, each item left past the most ([`changes::crowding`]). Refused with the
    /// one of them there is, or with [`Failed::Several`] where there are more. Else each item the act leaves past the
    /// warning, `added` the item the act adds, said as none.
    #[allow(clippy::type_complexity)]
    fn held_to_what_it_leaves(
        &self,
        (added, rooted): (Option<ItemNumber>, bool),
        act: impl FnOnce(&mut Vec<Item>, &mut BTreeMap<ItemNumber, Option<End>>, &mut Vec<(ItemNumber, ItemNumber)>),
    ) -> Result<Vec<Crowded>, Failed> {
        let standing = self.ends();
        let before: Vec<Item> = self.works.every().map(|held| held.item.clone()).collect();
        let mut items = before.clone();
        let (mut ended, mut chosen) = (standing.clone(), Vec::new());
        act(&mut items, &mut ended, &mut chosen);
        let cancelled = changes::cancelled(&ended, &self.cancelled_unended());
        let mut wanted = self.mains.clone();
        wanted.extend(chosen.iter().copied());
        let mains = store::settled(&items, &cancelled, &wanted, &chosen);
        let mut refused = Vec::new();
        let detours = store::detours(&items, &cancelled, &mains);
        if !detours.is_empty() {
            refused.push(Failed::Detour(detours));
        }
        let not_main = changes::not_main(&chosen, &mains);
        if !not_main.is_empty() {
            refused.push(Failed::NotMain(not_main));
        }
        let mut at_root = self.rooted();
        at_root.extend(added.filter(|_| rooted));
        let orphans = changes::new_orphans((&before, &standing), (&items, &ended), &at_root, added);
        if !orphans.is_empty() {
            refused.push(Failed::Orphaned(orphans));
        }
        let mut warned = Vec::new();
        if let Some(limits) = self.children {
            let before = changes::open_children(&self.mains, |item| standing.get(&item).is_some_and(Option::is_none));
            let after = changes::open_children(&mains, |item| ended.get(&item).is_some_and(Option::is_none));
            match changes::crowding(&before, &after, limits, added) {
                Ok(past) => warned = past,
                Err(crowded) => refused.push(Failed::Crowded(crowded)),
            }
        }
        match refused.len() {
            0 => Ok(warned),
            1 => Err(refused.remove(0)),
            _ => Err(Failed::Several(refused)),
        }
    }

    /// Makes changes of items asked together, for one reason, as whoever plans the work asks, all of them or none, and
    /// says whether each changed its item, with what is to be done: a change that leaves its item as it is keeps
    /// nothing. The changes are refused where [`changes::judge`] refuses any, and a level is one whoever asks has
    /// checked against the installation's levels. They are refused too where they would leave an item with more open
    /// children than it has and than the most, and give each they leave so past the warning
    /// ([`Driver::hold_children`]), where they would leave a main dependency going round ([`Failed::Detour`]), and where
    /// they ask for a main dependency that they do not leave ([`Failed::NotMain`]), both judged by what all the changes
    /// leave. Everything the changes keep is kept in one transaction before anything follows from it: the changes of the
    /// items, as their own records, and each cancel, each end as merged outside the engine and each reopen, as the
    /// records of the item's work, the work cancelled or merged outside the engine ending and abandoning what it had
    /// under way, the work reopened being paused by the owner, as a work added is. Then each work whose item came to
    /// depend on another or no longer does, or that was reopened, and each that waits for an item that was cancelled or
    /// reopened, has its block of [`DEPENDENCIES`] written to say what it now waits for, and is looked at; a level, a
    /// title or a tag decides nothing now: the work's rounds handed out from now on run on the new level, and where it
    /// gives a line another model, the line begins a new session as the next thing that happens to the work is taken.
    #[allow(clippy::type_complexity)]
    pub fn change(
        &mut self,
        now: Time,
        why: Option<&str>,
        by: &Actor,
        asked: Vec<(ItemNumber, Asked)>,
    ) -> Result<(Vec<bool>, Vec<Todo>, Vec<Crowded>), Failed> {
        let scoped = self.open_watch_by(Some(by))?;
        let done = self.change_in_scope(now, why, by, asked);
        self.close_watch(scoped, done)
    }

    /// Puts the layer of an item, the items it depends on that have not ended, in this order, for this reason, as
    /// [`Driver::change`] makes the moves of an item that [`changes::order_layer`] gives, all of them or none, worked
    /// out from the items as they stand as the change is made. Refused, naming the items it leaves out or names wrongly,
    /// where the order is not the layer's. A layer in that order already makes no move, and keeps nothing.
    #[allow(clippy::type_complexity)]
    pub fn order_layer(
        &mut self,
        now: Time,
        why: Option<&str>,
        by: &Actor,
        parent: ItemNumber,
        wanted: &[ItemNumber],
    ) -> Result<(Vec<bool>, Vec<Todo>, Vec<Crowded>), Failed> {
        self.going()?;
        let moves = changes::order_layer(&self.planned(), parent, wanted).map_err(|why| Failed::NotChanged {
            asked: 1,
            refused: vec![NotMade {
                at: 0,
                item: parent,
                why,
            }],
        })?;
        if moves.is_empty() {
            return Ok((Vec::new(), Vec::new(), Vec::new()));
        }
        let asked = moves.into_iter().map(|change| (parent, Asked::Item(change))).collect();
        self.change(now, why, by, asked)
    }

    fn account_pin(&self, name: &str) -> Result<store::Pin, Failed> {
        let program = self
            .accounts
            .holder(name)
            .ok_or_else(|| Failed::NoSuchAccount(name.to_string()))?;
        Ok(store::Pin {
            account: name.to_string(),
            program: program.to_string(),
        })
    }

    /// [`Driver::change`], within the scope of the store its call opened ([`Driver::open_watch`]).
    #[allow(clippy::type_complexity)]
    fn change_in_scope(
        &mut self,
        now: Time,
        why: Option<&str>,
        by: &Actor,
        mut asked: Vec<(ItemNumber, Asked)>,
    ) -> Result<(Vec<bool>, Vec<Todo>, Vec<Crowded>), Failed> {
        self.going()?;
        for (item, _) in &asked {
            if let Some(work) = self.of_item.get(item) {
                self.make_whole(*work)?;
            }
        }
        // An item is pinned only to an account that is added and not removed, of whichever program: a pin to none would
        // leave its work's rounds with no credential. The program the account was added for is kept with the pin.
        for (_, asked) in &mut asked {
            if let Asked::Item(ItemChange::Account(Some(pin))) = asked {
                *pin = self.account_pin(&pin.account)?;
            }
        }
        let planned = self.planned();
        let changed = (changes::judge(&planned, &asked)).map_err(|refused| Failed::NotChanged {
            asked: asked.len(),
            refused,
        })?;
        // How many open children the changes leave each item with, each that changes its item made as the store keeps
        // it: a change of an item at this time, a cancel, an end as merged outside the engine and a reopen in how the
        // item's work has ended.
        let crowded = self.held_to_what_it_leaves((None, false), |items, ended, chosen| {
            let at: BTreeMap<ItemNumber, usize> =
                (items.iter().enumerate()).map(|(at, item)| (item.number, at)).collect();
            for ((item, asked), _) in asked.iter().zip(&changed).filter(|(_, changes)| **changes) {
                match asked {
                    Asked::Item(change) => {
                        if let ItemChange::Main(on) = change {
                            chosen.push((*on, *item));
                        }
                        if let Some(at) = at.get(item) {
                            items[*at].changed(Change {
                                at: now,
                                what: change.clone(),
                                why: why.map(str::to_string),
                                by: Some(by.clone()),
                            });
                        }
                    }
                    Asked::Cancel => {
                        ended.insert(*item, Some(End::Cancelled));
                    }
                    Asked::MergedOutside(_) => {
                        ended.insert(*item, Some(End::MergedOutside));
                    }
                    Asked::Reopen => {
                        ended.insert(*item, None);
                    }
                }
            }
        })?;
        // What the changes make, worked out on copies of what is held before anything is kept: the changes of the
        // items, and each work as its cancels and reopens leave it, with what is to be done for it.
        let mut items: Vec<(ItemNumber, ItemChange)> = Vec::new();
        let mut works: BTreeMap<WorkNumber, Held> = BTreeMap::new();
        let mut effects: Vec<Todo> = Vec::new();
        let mut marks = watched::BatchWaits::default();
        // The works to look at again once the changes are kept, as nothing else that follows them steps them.
        let mut looked: BTreeSet<WorkNumber> = BTreeSet::new();
        for ((item, asked), changes) in asked.into_iter().zip(&changed) {
            if !changes {
                continue;
            }
            let work = self.of_item[&item];
            let event = match asked {
                Asked::Item(change) => {
                    items.push((item, change));
                    continue;
                }
                Asked::Cancel => Event::Cancelled {
                    why: why.map(str::to_string),
                },
                Asked::MergedOutside(pull) => Event::MergedOutside {
                    pull,
                    why: why.map(str::to_string),
                },
                Asked::Reopen => Event::Reopened {
                    // default: a reopen with no reason is kept with an empty reason text, and the skips are of works
                    // already judged or with nothing to write.
                    why: why.unwrap_or_default().to_string(),
                },
            };
            // A work reopened begins nothing as it reopens, an act of the engine's no more than an agent's round: its
            // block of whether it runs still says how its item stood as it ended, which the driver brings up to date
            // once the changes are kept, and it is looked at again then ([`Driver::after_item_changes`]).
            let (room, gate) = match event {
                Event::Reopened { .. } => {
                    looked.insert(work);
                    (
                        Room {
                            slot: false,
                            ..Room::FREE
                        },
                        Hold::from(Gate::Every),
                    )
                }
                _ => (self.room(Some(work), true, now), self.gate_of(work)),
            };
            let held = works.entry(work).or_insert_with(|| self.works[&work].clone());
            let was_ended = matches!(held.standing, Standing::Ended(_));
            self.move_for_reopen(held, &event, now)?;
            let brief = &held.brief;
            let (number, work_item, policy) = (work, &brief.item, self.policy.as_ref());
            let (tally, on, passed) = (&mut held.tally, &brief.on, &brief.passed);
            let mut then = |flow: &Compiled, work: &Work| {
                follows(flow, work, (&mut *tally, on, passed), number, work_item, policy, None)
            };
            let before = held.work.tick();
            let done = handle_then(
                &brief.flow,
                &mut held.work,
                Taken {
                    at: now,
                    launch: held.launch,
                    applied: held.applied,
                    round: None,
                },
                event,
                room,
                gate,
                &mut then,
            )
            .map_err(|refused| Failed::refused(&held.flow, refused))?;
            stamp(&mut held.work, before, Some(&Acted::by(by.clone())));
            held.update(policy)
                .map_err(|refused| Failed::refused(&held.flow, refused))?;
            effects.extend(done.into_iter().map(|effect| held.todo(effect)));
            if was_ended && held.standing == Standing::Going {
                marks.reopened(held.item.number, &held.work);
            }
            if !was_ended && let Some(at) = held.ended_at {
                effects.extend(self.remember_awaited_end(now, item, at, &marks, &mut works)?);
            }
        }
        if items.is_empty() && works.is_empty() {
            return Ok((changed, Vec::new(), crowded));
        }
        let saved: Vec<(WorkNumber, &Work)> = works.iter().map(|(number, held)| (*number, &held.work)).collect();
        if let Err(fault) = self.store.change(now, why, &items, &saved, Some(by)) {
            return Err(self.stop(Fault::Store(fault), false));
        }
        // Kept: what is held is made what was kept.
        let mut touched: BTreeSet<ItemNumber> = BTreeSet::new();
        let mut dependencies: BTreeSet<WorkNumber> = BTreeSet::new();
        for (number, held) in works {
            touched.insert(held.item.number);
            dependencies.insert(number);
            self.works.insert(number, held);
        }
        if let Err(fault) = self.keep_times(now) {
            return Err(self.stop(fault, true));
        }
        for (item, change) in items {
            let work = self.of_item[&item];
            if matches!(change, ItemChange::DependsOn(_) | ItemChange::NoLongerDependsOn(_)) {
                dependencies.insert(work);
            }
            // A pin puts the work's rounds under another account's wait, which may hold them no longer.
            if matches!(change, ItemChange::Account(_)) {
                looked.insert(work);
            }
            let change = Change {
                at: now,
                what: change,
                why: why.map(str::to_string),
                by: Some(by.clone()),
            };
            // A level can give the line's rounds another model, which its session is not kept warm for.
            if self.change_item(work, change)
                && let Some(change) = self.works.get_mut(&work)
            {
                change.held.warm_again(self.policy.as_ref());
            }
        }
        // The main dependencies as the store keeps them after the changes, which may have moved some.
        match self.store.mains() {
            Ok(mains) => self.set_mains(mains),
            Err(fault) => return Err(self.stop(Fault::Store(fault), true)),
        }
        self.after_item_changes(now, (&dependencies, &touched), &looked, effects)
            .map(|todos| (changed, todos, crowded))
    }

    /// A work that reopens moves from the version it ended on to the installed version. A batch item whose place another
    /// has taken since is refused.
    fn move_for_reopen(&self, held: &mut Held, event: &Event, now: Time) -> Result<(), Failed> {
        // One came in its place while it was cancelled.
        if matches!(event, Event::Reopened { .. })
            && let (Some(flow::Root::Batch), Some(project)) = (held.on.root_role(), &held.item.project)
            && let Some(root) = self.root_for(project, flow::Root::Batch)
        {
            return Err(Failed::NoPlace(Placing::HasRoot {
                project: project.clone(),
                root,
            }));
        }
        if matches!(event, Event::Reopened { .. })
            && !held.on.installed()
            && let Some(installed) = self.flows.get(&held.head.flow)
        {
            let from = match &held.on {
                On::Earlier { outline, .. } => Some(outline.clone()),
                On::Installed { .. } | On::NotKept { .. } => None,
            };
            versions::put_on(
                &mut held.work,
                Taken {
                    at: now,
                    launch: held.launch,
                    applied: held.applied,
                    round: None,
                },
                from.as_deref(),
                installed,
            );
            held.passed.extend(from);
            conversation::carry_owner_messages(&mut held.work, &held.brief.passed, &installed.outline, &installed.flow)
                .map_err(Failed::Unsaved)?;
            held.on = installed.on();
            held.wait_names = watched::WaitNames::of(&held.on, &held.passed, &held.work);
        }
        Ok(())
    }

    /// What follows, the changes being kept by now whatever becomes of it: each work whose item depends on an item
    /// cancelled or reopened (`touched`), and each whose own dependencies changed or that was reopened
    /// (`dependencies`), has its block written where it says otherwise, and the free slots are given away.
    fn followed_dependencies(
        &mut self,
        now: Time,
        changed: (&BTreeSet<WorkNumber>, &BTreeSet<ItemNumber>),
        todos: Vec<Todo>,
    ) -> Result<Vec<Todo>, Failed> {
        self.after_item_changes(now, changed, &BTreeSet::new(), todos)
    }

    /// Take the next step from the committed items and records, with slot admission left to the scheduler.
    fn after_item_changes(
        &mut self,
        now: Time,
        (dependencies, touched): (&BTreeSet<WorkNumber>, &BTreeSet<ItemNumber>),
        affected: &BTreeSet<WorkNumber>,
        mut todos: Vec<Todo>,
    ) -> Result<Vec<Todo>, Failed> {
        // A change can put an item on hold, or take it off, or move what reaches it in the running scope: each work's
        // block of whether it runs says so before any work is looked at, so that none begins a round it may not.
        if let Err(fault) = self
            .bring_running(now, &mut todos)
            .and_then(|()| self.bring_reach(now, &mut todos))
        {
            return Err(self.stop(fault, true));
        }
        // A settled work waits for no item, whatever its own depends on.
        let waiting: Vec<WorkNumber> = (self.works.unsettled_numbered())
            .filter(|(number, held)| {
                dependencies.contains(number) || held.item.depends_on.iter().any(|on| touched.contains(on))
            })
            .map(|(number, _)| *number)
            .collect();
        let agenda: BTreeMap<_, _> = waiting
            .into_iter()
            .filter_map(|number| {
                self.wanted(&self.works[&number])
                    .map(|event| (number, (Source::Dependencies, event)))
            })
            .chain(
                affected
                    .iter()
                    .copied()
                    .map(|number| (number, (Source::Look, Event::Look))),
            )
            .fold(BTreeMap::new(), |mut agenda, (number, event)| {
                agenda.entry(number).or_insert(event);
                agenda
            });
        if !agenda.is_empty() {
            let holding = self.holding();
            for (number, (source, event)) in agenda {
                if let Err(fault) = self.step_with(
                    now,
                    number,
                    (source, event, Vec::new(), None),
                    false,
                    &holding,
                    &mut todos,
                ) {
                    return Err(self.stop(fault, true));
                }
            }
        }
        self.filled_after(now, todos)
    }

    /// The merged checks of the project, brought up to the works as they stand: a work that merged since the last ask
    /// adds its own check, one that changed since replaces its own, and one that is merged no more takes its own out;
    /// no other work's records are read, but of a check whose times are read again as another was taken out or the
    /// number of values judged by grew, which are loaded one at a time.
    fn checks(&self, project: Option<&str>) -> RefMut<'_, Checks> {
        let samples = self.samples();
        RefMut::map(self.checks.borrow_mut(), |checks| {
            let kept = checks.entry(project.map(str::to_string)).or_default();
            let (changed, seen) = self.works.changed_since(kept.seen);
            let changed: Vec<WorkNumber> = changed.collect();
            kept.seen = seen;
            let merged = self.works.merged_of(project);
            let mut anew = false;
            if kept.history.samples() != samples {
                kept.history.judge_by(samples);
                anew = true;
            }
            let batch_root = project
                .and_then(|p| self.root_for(p, flow::Root::Batch))
                .and_then(|item| self.of_item.get(&item))
                .and_then(|n| self.works.whole(n));
            if let Some(root) = batch_root
                && let Some(id) = mq::source(&root.flow, "reservation")
            {
                let last = kept.reservation;
                for w in root
                    .work
                    .records
                    .written
                    .iter()
                    .rev()
                    .take_while(|w| Some(w.at) > last)
                    .filter(|w| w.block == id)
                {
                    kept.reservation = kept.reservation.max(Some(w.at));
                    if w.value.as_deref() != Some("landed") {
                        continue;
                    }
                    if let Some((tail, tip)) = mq::checked_batch(&root.flow, &root.work, w.at) {
                        let count = root.work.timed.iter().take_while(|r| r.at < w.at).count();
                        if let Some(check) = timed::Merge::on_tip(tail, &root.work, count, Some(&tip)) {
                            kept.batches.insert(tail, (tip, count));
                            kept.history.add(check);
                            anew = true;
                        }
                    }
                }
            }
            for number in changed {
                // A work whose records were let go was taken in as it is.
                let Some(held) = self.works.whole(&number) else {
                    continue;
                };
                let work = &held.work;
                if batch_root.is_some() && mq::batches(&held.flow, work) {
                    continue;
                }
                let was = kept.of.get(&number).copied();
                let now = merged.contains(&number).then(|| check_read(work));
                if was == now {
                    continue;
                }
                anew = true;
                if let Some(read) = was {
                    kept.of.remove(&number);
                    if let Some(merge) = timed::Merge::as_of(number, work, read) {
                        kept.history.take_out(&merge);
                    }
                }
                if let Some(read) = now {
                    kept.of.insert(number, read);
                    if let Some(merge) = timed::Merge::of(number, work) {
                        kept.history.add(merge);
                    }
                }
            }
            for number in kept.history.lacking().to_vec() {
                anew = true;
                let merge = if let Some((tip, count)) = kept.batches.get(&number) {
                    batch_root.and_then(|root| timed::Merge::on_tip(number, &root.work, *count, Some(tip)))
                } else {
                    match self.works.whole(&number) {
                        Some(held) => timed::Merge::of(number, &held.work),
                        None => self
                            .load_noted(number)
                            .and_then(|held| timed::Merge::of(number, &held.work)),
                    }
                };
                if let Some(merge) = merge {
                    kept.history.give(merge);
                }
            }
            if anew {
                #[cfg(test)]
                CHECKS_WORKED_OUT.with(|worked_out| worked_out.set(worked_out.get() + 1));
                kept.tested = None;
                kept.suites = None;
                kept.workflow_times = None;
            }
            kept
        })
    }

    /// The revision of the work as the driver holds it ([`Held::revision`]): it changes each time anything held of the
    /// work changes, so a reader that keeps what it worked out of the work needs to work it out again only where its
    /// revision changed since. None where the driver shows no such work.
    pub fn revision(&self, number: WorkNumber) -> Option<u64> {
        (self.works.get(&number))
            .filter(|_| self.fault.is_none())
            .map(|held| held.revision)
    }

    /// What the readings of runs of every work come to, brought up to the works as they stand: only the works that
    /// changed since are looked at, and of each only the readings it added.
    fn readings(&self) -> RefMut<'_, readings::Readings> {
        let mut kept = self.readings.borrow_mut();
        let (changed, seen) = self.works.changed_since(kept.seen);
        kept.seen = seen;
        // A work whose records were let go was taken in as it is.
        for held in changed.filter_map(|number| self.works.whole(&number)) {
            kept.take(held.head.number, held.item.project.as_deref(), &held.work);
        }
        kept
    }

    /// The fast requests of the project, and what they usually take, worked out from the records of its works again only
    /// where its works hold more readings than they did when it was last worked out: every call of `run_tests` asks.
    fn fast_requests(&self, project: Option<&str>) -> Arc<FastRequests> {
        let readings = self.works.readings_of(project);
        let key = project.map(str::to_string);
        let mut kept = self.fast.borrow_mut();
        if let Some((held, requests)) = kept.get(&key)
            && *held == readings
        {
            return requests.clone();
        }
        #[cfg(test)]
        FAST_WORKED_OUT.with(|worked_out| worked_out.set(worked_out.get() + 1));
        // default: works of the project that hold no reading made no request.
        let requests = (self.readings().of(project).map(|of| of.requests.clone())).unwrap_or_default();
        let worked = Arc::new(FastRequests {
            usual: (requests::usual_by_checks(&requests).into_iter())
                .map(|(checks, usual)| (checks, Arc::new(usual)))
                .collect(),
            requests,
            medians: std::sync::OnceLock::new(),
        });
        kept.insert(key, (readings, worked.clone()));
        worked
    }

    /// What the earlier fast requests of the work's project that named the same checks as `input`, the call's request of
    /// `run_tests`, usually take, which the call is given so that its result says where the request stands; none of them
    /// where the work is not held.
    pub fn fast_usual(&self, work: WorkNumber, input: &str) -> Arc<requests::FastUsual> {
        let Some(held) = self.works.get(&work) else {
            return Arc::default();
        };
        let requests = self.fast_requests(held.item.project.as_deref());
        let checks = work::timed::asked_checks(input);
        // default: no earlier request named these checks, so nothing is usual for them.
        requests.usual.get(&checks).cloned().unwrap_or_default()
    }

    /// For each machine the jobs of any work ran on, how long a wait for a runner may be, in milliseconds, before it is
    /// past the line of the machine's worst waits of earlier hours ([`load::queue_threshold`]): the line a queue's
    /// observation judges a run's wait by, which a call of `run_tests` is given so that its result judges a request's
    /// wait by the same. A machine whose history is too young has none. Worked out again only where the works hold more
    /// readings than they did.
    pub fn queue_thresholds(&self) -> Arc<BTreeMap<String, u64>> {
        let readings = self.works.readings();
        let mut kept = self.queue_lines.borrow_mut();
        if let Some((held, thresholds)) = &*kept
            && *held == readings
        {
            return thresholds.clone();
        }
        let taken = self.readings();
        let thresholds: BTreeMap<String, u64> = (taken.machines())
            .filter_map(|machine| {
                let history = taken.worst_waits(machine);
                Some((machine.to_string(), load::queue_threshold(&history)?))
            })
            .collect();
        drop(taken);
        let thresholds = Arc::new(thresholds);
        *kept = Some((readings, thresholds.clone()));
        thresholds
    }

    /// How many values a history is judged from at least, as the installation says; none where it says nothing.
    fn samples(&self) -> usize {
        // default: with no policy no number of values is asked for, which the docs give as none where the installation
        // says nothing.
        self.policy.as_ref().map_or(0, |policy| policy.samples)
    }

    /// What the merged checks of each project say of the tests' and jobs' times, judged by the history of their own
    /// kind where the installation says how many values it takes, for whoever shows how the system ran.
    pub fn tested(&self) -> Vec<timed::Tested> {
        let projects = self.works.projects_merged();
        (projects.into_iter())
            .map(|project| {
                let mut checks = self.checks(project.as_deref());
                match &checks.tested {
                    Some(tested) => tested.clone(),
                    None => {
                        let tested = checks.history.tested(project);
                        checks.tested = Some(tested.clone());
                        tested
                    }
                }
            })
            .filter(|tested| tested.checks > 0)
            .collect()
    }

    /// Writes the work's datum of [`timed::TEST_TIMES`] as the facts of its runs and of the project's history now put it,
    /// where the flow has one and that is not what it says already.
    fn write_test_times(&mut self, now: Time, number: WorkNumber, todos: &mut Vec<Todo>) -> Result<(), Fault> {
        let Some(held) = (self.works.going(&number)).filter(|held| held.standing == Standing::Going) else {
            return Ok(());
        };
        let ours = (held.flow.blocks.iter()).find(|(_, b)| b.writers.outside.as_deref() == Some(timed::TEST_TIMES));
        let Some((block, declared)) = ours else {
            return Ok(());
        };
        let facts = timed::facts(&held.work, &self.checks(held.item.project.as_deref()).history);
        let content = timed::render(&facts, &declared.writes);
        let block = block.clone();
        let current = decide::latest_version(&held.work.records, &block, None);
        if version_says(&held.work, &block, current, &content) {
            return Ok(());
        }
        let from = Source::OutsideWrite { block: block.clone() };
        let event = Event::Wrote {
            block,
            by: Outsider::Outside,
            content,
            matters: true,
            value: None,
        };
        self.step_one(now, number, (from, event), false, todos)
    }

    /// Keeps what the time of each work that ended on the installed version went to, and each stretch it held or wanted
    /// the turn of its project, where it has kept none since it last ended, at the time the caller's clock gives (decision
    /// `a-work-keeps-what-its-time-went-to`): as the work ends, while that version, which alone can read what it waited
    /// for, is installed.
    fn keep_times(&mut self, now: Time) -> Result<(), Fault> {
        let numbers: Vec<WorkNumber> = (self.works.unsettled_numbered())
            .filter(|(_, held)| held.keeps_time())
            .map(|(number, _)| *number)
            .collect();
        if numbers.is_empty() {
            return Ok(());
        }
        let outside = self.outside_spans().to_vec();
        let stops = self.stop_spans.clone();
        for number in numbers {
            let Some(held) = self.works.going(&number) else {
                continue;
            };
            // The work's time is read to a time not before its latest moment, as every step of it is taken.
            let taken = held.work.not_before_last(Taken {
                at: now,
                launch: held.launch,
                applied: held.applied,
                round: None,
            });
            let turns = self.turns_of_project(number);
            let end = match held.standing {
                Standing::Ended(end) => decide::ended_at(end, &held.work.records).and_then(|at| held.work.time_of(at)),
                _ => None,
            };
            let stretches = time::stretches_to(
                &held.kept().with_accounts(&self.accounts),
                &self.spans,
                &stops,
                &outside,
                turns,
                // default: a work with no recorded end is read to the time of this step.
                end.unwrap_or(taken.at),
                end,
                &mut Default::default(),
            );
            let turn = held.turned.spans.clone();
            let Some(change) = self.works.get_mut(&number) else {
                continue;
            };
            let held = &mut *change.held;
            let at = held.work.tick();
            held.work.kept_time.push(KeptTime {
                at,
                stretches,
                turn: Some(turn),
                separated: true,
            });
            held.work.moments.push(Moment::of(at, taken));
            held.revision = next_revision();
            self.store.save(number, &held.work).map_err(Fault::Store)?;
        }
        Ok(())
    }

    /// Takes one thing that happened to a work, at the time the caller's clock gives, and gives what is to be done:
    /// for that work, and, where the work ended with it, for the works whose items depend on its item; and gives the
    /// slots that came free to the works that wait for one.
    pub fn happened(&mut self, now: Time, work: WorkNumber, event: Event) -> Result<Vec<Todo>, Failed> {
        self.happened_by(now, work, None, event)
    }

    /// Takes one thing that happened to a work as [`Driver::happened`] does, where a person did it, as `acted` says: the
    /// work keeps who did it, and the reason given for a text they wrote, with the thing.
    pub fn happened_by(
        &mut self,
        now: Time,
        work: WorkNumber,
        acted: Option<&Acted>,
        event: Event,
    ) -> Result<Vec<Todo>, Failed> {
        let scoped = self.open_watch_by(acted.map(|acted| &acted.by))?;
        let done = match self.fork_paid(work, &event) {
            Some((payer, paid)) => self.happened_paid(now, work, acted, event, (payer, paid)),
            None => self.happened_by_in_scope(now, work, acted, event),
        };
        self.close_watch(scoped, done)
    }

    /// What the work that asked for a fork of a round of this work pays, where the event ends such a fork.
    fn fork_paid(&self, work: WorkNumber, event: &Event) -> Option<(WorkNumber, Event)> {
        let (Event::Forked {
            run,
            round,
            took,
            payer,
            on,
        }
        | Event::ForkRead {
            run,
            round,
            took,
            payer,
            on,
            ..
        }) = event
        else {
            return None;
        };
        let payer = WorkNumber((*payer)?);
        self.works.contains_key(&payer).then_some(())?;
        let paid = Event::ForkPaid {
            of: work.0,
            run: *run,
            round: *round,
            took: *took,
            on: on.clone(),
        };
        Some((payer, paid))
    }

    /// Keeps the end of a fork with the work whose round was forked and what it cost with the work that pays it, in one
    /// scope of the store, so that a stop keeps both or neither.
    fn happened_paid(
        &mut self,
        now: Time,
        work: WorkNumber,
        acted: Option<&Acted>,
        event: Event,
        (payer, paid): (WorkNumber, Event),
    ) -> Result<Vec<Todo>, Failed> {
        self.make_whole(work)?;
        self.make_whole(payer)?;
        let before: Vec<(WorkNumber, Held)> = [work, payer]
            .into_iter()
            .filter_map(|number| Some((number, self.works.whole(&number)?.clone())))
            .collect();
        if let Err(fault) = self.store.open_scope() {
            return Err(self.stop(Fault::Store(fault), false));
        }
        let done = self
            .happened_by_in_scope(now, work, acted, event)
            .and_then(|mut todos| {
                todos.extend(self.happened_by_in_scope(now, payer, None, paid)?);
                Ok(todos)
            });
        match done {
            Ok(todos) => match self.store.commit_scope() {
                Ok(()) => Ok(todos),
                Err(fault) => Err(self.stop(Fault::Store(fault), false)),
            },
            Err(failed) => {
                let failed = self.unscoped(true, failed);
                if !matches!(failed, Failed::Stopped { .. }) {
                    self.restore_talk_answer(before);
                }
                Err(failed)
            }
        }
    }

    /// [`Driver::happened_by`], within the scope of the store its call opened ([`Driver::open_watch`]).
    fn happened_by_in_scope(
        &mut self,
        now: Time,
        work: WorkNumber,
        acted: Option<&Acted>,
        event: Event,
    ) -> Result<Vec<Todo>, Failed> {
        self.with_following(now, work, acted, event, Vec::new())
    }

    // A send and the receipt of its issuing call must precede the same walk and save.
    fn with_following(
        &mut self,
        now: Time,
        work: WorkNumber,
        acted: Option<&Acted>,
        event: Event,
        following: Vec<Event>,
    ) -> Result<Vec<Todo>, Failed> {
        self.going()?;
        if !self.works.contains_key(&work) {
            return Err(Failed::NoSuchWork(work));
        }
        self.make_whole(work)?;
        if matches!(event, Event::ReleaseExchange { .. }) && !acted.is_some_and(|a| a.by.is_owner_or_overseer()) {
            return Err(Failed::refused(&self.works[&work].flow, Refused::CannotReleaseExchange));
        }
        let mut event = event;
        if let Event::Returned { run, came, .. } = &mut event
            && let Some(held) = self.works.going(&work)
            && held.on.root_role() == Some(flow::Root::Batch)
        {
            mq::judge_return(held, *run, came);
        }
        let event = self.with_calls_line(work, event);
        let event = self.with_standing_waits(now, work, event);
        // A work whose round ends keeps the slot it held for the round it begins next.
        let room = self.room(Some(work), true, now);
        // A round that fails for a cause every work shares begins the wait as it is taken: its own work's next round
        // is held by it as every other's.
        let begins_a_wait = match &event {
            Event::Failed { run, failure, .. } if failure.shared() => {
                let held = &self.works[&work];
                // The run's start and what became of it, as the index kept of the records finds them.
                let r = &held.work.records;
                let open = r.run_open(*run);
                let cell = r.started_of(*run).map(|s| &s.cell);
                let act = cell.is_some_and(|cell| {
                    (held.flow.cells.iter()).any(|spec| spec.id == *cell && spec.kind == flow::Kind::Engine)
                });
                open.then_some(if act { Gate::Acts } else { Gate::Agents })
            }
            _ => None,
        };
        // A round that fails for a model the service does not have stops every round on that model: what its try ran
        // on, as the try recorded it, with why.
        let no_model = match &event {
            Event::Failed {
                run,
                why,
                failure: Failure::NoModel,
                ..
            } => (self.works[&work].work.ran.back())
                .find(|ran| ran.run == *run)
                .map(|ran| (ran.on.clone(), why.clone())),
            _ => None,
        };
        let outages = self.outages();
        // A cancel or a reopen may move a main dependency, which the store keeps as it saves the work.
        let (item_action, item) = match &event {
            Event::AnsweredInTalk {
                message,
                version,
                option,
            } => {
                let held = &self.works[&work];
                (
                    work::talk::action_of_answer(&held.work, *message, *version, *option),
                    Some(held.item.number),
                )
            }
            _ => (None, None),
        };
        let cancels_item = item_action == Some(work::talk::ChoiceAction::Cancel);
        if cancels_item && let Some(item) = item {
            changes::judge(&self.planned(), &[(item, Asked::Cancel)])
                .map_err(|refused| Failed::NotChanged { asked: 1, refused })?;
        }
        let moves_mains = cancels_item || matches!(&event, Event::Cancelled { .. } | Event::Reopened { .. });
        // A work let on while every work was paused may be the first to need the account a check found well: the move is
        // looked at once it goes on, as it is where every work is let on.
        let resumes = matches!(&event, Event::Resumed);
        let first_to_go_on = resumes && self.no_work_goes_on();
        // An answer that lifts the item's hold lifts it once the answer is kept, for the option's words, by whoever
        // chose it: where the item is no longer on a hold of its own, the answer is kept and lifts nothing.
        let unholds = (item_action == Some(work::talk::ChoiceAction::Unhold))
            .then(|| {
                let held = &self.works[&work];
                let Event::AnsweredInTalk { message, option, .. } = &event else {
                    return None;
                };
                let chosen = work::talk::question(&held.work, *message)?.option(*option)?;
                held.item.hold.is_some().then(|| chosen.way.does.clone())
            })
            .flatten();
        if let Event::Pinged { line, .. } = &event {
            self.pinging.remove(&(work, line.clone()));
        }
        // A reading the datum of the tests' times is worked out from: that of a fast run, or of a host's command, which
        // gives no time. The datum is written once the reading is kept, so before the call's result, which the host says
        // after it, begins the run that goes on with it.
        let tested = matches!(&event, Event::Timed { reading }
            if matches!(reading.source, work::Source::Fast | work::Source::Command));
        let gate = match begins_a_wait {
            Some(held) => self.gate_of(work).and(held),
            None => self.gate_of(work),
        };
        // The owner's message in an item's talk is told to the architect of the item's project as an entry, written in
        // one scope of the store with the message, so that a stop keeps both or neither ([`entries`]).
        let talked = self.talked(work, &event, acted.map(|acted| &acted.by));
        let scoped = talked.is_some();
        let before_answer = match &talked {
            Some(talk) if item_action.is_some() => self.copies_for_talk_answer(work, talk),
            _ => Vec::new(),
        };
        if scoped && let Err(fault) = self.store.open_scope() {
            return Err(self.stop(Fault::Store(fault), false));
        }
        let Some(change) = self.works.get_mut(&work) else {
            return Err(self.unscoped(scoped, Failed::NoSuchWork(work)));
        };
        let held = &mut *change.held;
        let was_going = held.standing == Standing::Going;
        let item = held.head.item;
        let mut todos = Vec::new();
        match step_following(
            self.store.as_mut(),
            held,
            self.policy.as_ref(),
            now,
            (event, following),
            (room, gate),
            acted,
        ) {
            Ok((effects, _)) => todos.extend(effects.into_iter().map(|effect| held.todo(effect))),
            Err(StepFailed::Refused(refused)) => {
                let refused = Failed::refused(&held.flow, refused);
                drop(change);
                let failed = self.unscoped(scoped, refused);
                if !matches!(failed, Failed::Stopped { .. }) {
                    self.restore_talk_answer(before_answer);
                }
                return Err(failed);
            }
            // The store did not take the work as the engine held it, and nothing of what happened was kept: the work
            // is as the store keeps it, and what was asked is refused. Whoever asked pauses the work
            // ([`Driver::pause_unsaved`]), as it does for a refusal.
            Err(StepFailed::Unsaved(fault)) => {
                drop(change);
                let failed = self.unscoped(scoped, Failed::Unsaved(fault));
                if !matches!(failed, Failed::Stopped { .. }) {
                    self.restore_talk_answer(before_answer);
                }
                return Err(failed);
            }
            Err(StepFailed::Store(fault)) => {
                drop(change);
                let stopped = self.stop(Fault::Store(fault), false);
                return Err(self.unscoped(scoped, stopped));
            }
        }
        drop(change);
        if let Some(talk) = &talked
            && let Err(fault) = self.talks_entry(now, talk, &mut todos)
        {
            return Err(match fault {
                Fault::RequiredEntryRefused { work, why } => {
                    self.restore_talk_answer(before_answer);
                    Failed::AnswerNoticeRefused { work, why }
                }
                fault => self.stop(fault, false),
            });
        }
        if moves_mains {
            match self.store.mains() {
                Ok(mains) => self.set_mains(mains),
                Err(fault) => return Err(self.stop(Fault::Store(fault), true)),
            }
        }
        if let Some(why) = unholds {
            // default: an answer is kept by whoever gave it; one with no one kept is the owner's, who answers the
            // talk's questions.
            let by = acted.map_or(Actor::Owner, |acted| acted.by.clone());
            let lifted = vec![(item, Asked::Item(ItemChange::Hold(None)))];
            match self.change_in_scope(now, Some(&why), &by, lifted) {
                Ok((_, more, _)) => todos.extend(more),
                Err(Failed::Stopped { fault, .. }) => return Err(Failed::Stopped { fault, kept: true }),
                // default: the answer is kept whatever the change says; the item had a hold of its own, and a hold of
                // a root is never asked about, which is all the change refuses of an item whose work still goes on.
                Err(_) => {}
            }
        }
        if first_to_go_on
            && !self.no_work_goes_on()
            && let Err(fault) = self.move_if_due(now)
        {
            return Err(self.stop(fault, true));
        }
        // A wait every work shares began, ended or moved with it: every work is looked at again. What happened is
        // kept by now, whatever becomes of what follows from it.
        if self.outages() != outages {
            match self.look(now) {
                Ok(more) => todos.extend(more),
                Err(fault) => return Err(self.stop(fault, true)),
            }
        } else if begins_a_wait.is_some() {
            // The wait it would have begun did not begin, or stood already as it was: the work is looked at again as
            // things stand, so that nothing of it is left held for nothing.
            if let Err(fault) = self.step_one(now, work, (Source::Look, Event::Look), true, &mut todos) {
                return Err(self.stop(fault, true));
            }
        }
        if tested && let Err(fault) = self.write_test_times(now, work, &mut todos) {
            return Err(self.stop(fault, true));
        }
        // The round's own work is paused by its failure; every other that runs a round on the model is paused with it.
        if let Some((on, why)) = no_model {
            let (number, cause) = (work.to_string(), flow::agents::sentence(&why));
            let found = [
                ("model", on.model.as_str()),
                ("level", on.level.as_str()),
                ("work", number.as_str()),
                ("why", cause.as_str()),
            ];
            let why = flow::agents::fill(&self.works[&work].flow.waits.paused.no_model, &found);
            let numbers: Vec<WorkNumber> = (self.works.unsettled_numbered())
                .filter(|(number, held)| **number != work && runs_on(held, self.policy.as_ref(), &on.model))
                .map(|(number, _)| *number)
                .collect();
            for number in numbers {
                let paused = Event::Paused {
                    by: Pauser::Engine,
                    why: Some(why.clone()),
                    waits_for: Vec::new(),
                    batch: None,
                };
                if let Err(fault) = self.step_one(now, number, (Source::Carrier, paused), false, &mut todos) {
                    return Err(self.stop(fault, true));
                }
            }
        }
        if let Err(fault) = self.keep_times(now) {
            return Err(self.stop(fault, true));
        }
        let held = &self.works[&work];
        if !was_going || !matches!(held.standing, Standing::Ended(_)) {
            return self.filled_after(now, todos);
        }
        // The item has ended: that is written to each work whose item depends on it. What happened
        // is kept by now, whatever becomes of what follows from it.
        let wanted: BTreeMap<WorkNumber, Event> = (self.works.unsettled_numbered())
            .filter(|(_, held)| held.standing == Standing::Going && held.item.depends_on.contains(&item))
            .filter_map(|(number, held)| self.wanted(held).map(|event| (*number, event)))
            .collect();
        for (number, event) in wanted {
            if let Err(fault) = self.step_one(now, number, (Source::Dependencies, event), false, &mut todos) {
                return Err(self.stop(fault, true));
            }
        }
        self.filled_after(now, todos)
    }

    /// How many works are going on: not ended, going on as works whose items run ([`running::goes_on_as_running`]),
    /// and not paused by the engine.
    pub fn works_going_on(&self) -> usize {
        (self.works.unsettled()).filter(|held| goes_on(held)).count()
    }

    /// Whether no work goes on by itself: every work that has not ended is paused by the engine, or does not go on as a
    /// work whose item runs. Where none does, no round begins, so nothing is held for another account, and the engine
    /// leaves the account it is on as it was before the owner looked.
    fn no_work_goes_on(&self) -> bool {
        !(self.works.unsettled()).any(goes_on)
    }

    /// The engine is asked to stop, at the time the caller's clock gives: once what is under way has ended, or, where
    /// `at_once`, at once, cutting it off. A normal stop also lets the engine drain the existing merge queue.
    /// No new agent round begins. Calls still get results, keep-warm pings go on, and a round under way ends, its end
    /// kept as any is. It is kept in the store, and stands until the driver is opened again. `works` is what the owner
    /// chose for the works going on when the engine starts again: the latest request's choice is the one that holds.
    /// Asked again while a stop stands changes nothing, but a stop at once while one waits for what is under way stands
    /// from then, and a request never makes a stop that stands weaker: what the stop does is the stronger of the two.
    pub fn ask_to_stop(&mut self, now: Time, at_once: bool, works: OnRestart) -> Result<Vec<Todo>, Failed> {
        self.going()?;
        let standing = self.stopping();
        let at_once = at_once || standing.is_some_and(|stop| stop.at_once);
        if standing.is_some_and(|stop| stop.at_once == at_once && stop.works == works) {
            return Ok(Vec::new());
        }
        let record = StopRecord {
            what: if at_once { StopAct::Now } else { StopAct::Asked },
            at: now,
            works,
        };
        if let Err(fault) = self.store.keep_stop(&record) {
            return Err(self.stop(Fault::Store(fault), false));
        }
        if at_once {
            self.stop_queue.clear();
        } else if standing.is_none() && !self.gate().holds_acts() {
            self.stop_queue = self
                .works
                .unsettled_numbered()
                .filter_map(|(number, held)| held.can_drain.then_some(*number))
                .collect();
        }
        let changed = take_stop(&mut self.stop_spans, &record);
        self.every.get_mut().changed.every_at(changed);
        self.stops.push(record);
        // The previous holder may be waiting for a retry. Give the turn to a ready work now,
        // before the service decides whether there is anything left to wait for.
        if !self.stop_queue.is_empty() && standing.is_none() {
            return self.filled_after(now, Vec::new());
        }
        Ok(Vec::new())
    }

    /// The stop of the engine, while one stands: since it was first asked for, and whether at once.
    pub fn stopping(&self) -> Option<Stopping> {
        let latest = self.stops.last().filter(|latest| latest.what != StopAct::Over)?;
        // default: the stop's own time stands in only if no span was found, which cannot happen while a stop that is
        // not over is kept.
        let since = self.stop_spans.last().map_or(latest.at, |span| span.from);
        Some(Stopping {
            since,
            at_once: latest.what == StopAct::Now,
            works: latest.works,
        })
    }

    /// Every stretch a stop of the engine stood, in order, the one that stands among them, as the driver keeps them.
    pub fn stop_spans(&self) -> &[StopSpan] {
        &self.stop_spans
    }

    /// Whether the engine may end as the stop that stands asks: it was asked to stop at once, or nothing is under way,
    /// no round of any work, an act's among them, and no keep-warm ping. False where no stop stands.
    pub fn may_end(&self) -> bool {
        match self.stopping() {
            Some(stop) => stop.at_once || !self.under_way(),
            None => false,
        }
    }

    /// Whether a round of any work is under way, a round being stopped among them until it has ended, or a keep-warm
    /// ping.
    fn under_way(&self) -> bool {
        !self.pinging.is_empty() || self.works.unsettled().any(Held::round_under_way)
    }

    /// The items whose work an exit would interrupt. Read this with the scope and slot limits in one snapshot.
    /// A normal stop can finish the existing merge queue. Calls and cleanup can outlive a round and its slot.
    pub fn items_in_flight(&self) -> usize {
        let stopping = self.stopping().is_some();
        let drain = !self.gate().holds_acts();
        let mut items = BTreeSet::new();
        for (number, held) in self.works.unsettled_numbered() {
            let queued = held.can_drain && drain && (!stopping || self.stop_queue.contains(number));
            if held.round_under_way() || queued || held.has_call_in_flight(&self.along) {
                items.insert(held.item.number);
            }
        }
        for (work, _) in &self.pinging {
            if let Some(held) = self.works.get(work) {
                items.insert(held.item.number);
            }
        }
        items.len()
    }

    /// Whether the sessions of works that wait are kept warm, as the owner last switched it ([`warm`]).
    pub fn keeping_warm(&self) -> bool {
        self.keep_warm
    }

    /// Keeps the sessions of works that wait warm from the time the caller's clock gives, or stops keeping them. It is
    /// kept in the store and holds when the driver is opened again, and switching it as it stands changes nothing. No
    /// ping is given here: one due is given as the driver is told the time next, which it asks for at once
    /// ([`Driver::wake`]); a ping under way runs to its end whatever the switch says.
    pub fn keep_warm(&mut self, now: Time, warm: bool) -> Result<(), Failed> {
        self.going()?;
        if warm == self.keep_warm {
            return Ok(());
        }
        if let Err(fault) = self.store.keep_warm(warm, now) {
            return Err(self.stop(Fault::Store(fault), false));
        }
        self.keep_warm = warm;
        Ok(())
    }

    /// Whether the engine may move to another account at the usage limit of the one in use, as the owner last switched
    /// it; it may not until he switches it on.
    pub fn moving_on(&self) -> bool {
        self.moving_on
    }

    /// The latest switchings of that, the newest first, at most `limit`; a store that cannot be read says why.
    pub fn moving_on_changes(&self, limit: usize) -> Result<Vec<store::SwitchChange>, store::Fault> {
        self.store.moving_on_changes(limit)
    }

    /// Lets the engine move to another account at a usage limit from the time the caller's clock gives, or does not,
    /// and gives what is to be done. It is kept in the store and holds when the driver is opened again, and switching
    /// it as it stands changes nothing. No check is taken here: one that is due is asked for at the wake the driver
    /// gives ([`Driver::wake`]); but where an account was found well in the wait before the switch was off, it is taken
    /// now.
    pub fn set_moving_on(&mut self, now: Time, moving: bool) -> Result<Vec<Todo>, Failed> {
        let scoped = self.open_watch_by(None)?;
        let done = self.set_moving_on_in_scope(now, moving);
        self.close_watch(scoped, done)
    }

    /// [`Driver::set_moving_on`], within the scope of the store its call opened ([`Driver::open_watch`]).
    fn set_moving_on_in_scope(&mut self, now: Time, moving: bool) -> Result<Vec<Todo>, Failed> {
        self.going()?;
        if moving == self.moving_on {
            return Ok(Vec::new());
        }
        if let Err(fault) = self.store.set_moving_on(moving, now) {
            return Err(self.stop(Fault::Store(fault), false));
        }
        self.moving_on = moving;
        match self.move_if_due(now) {
            Ok(false) => Ok(Vec::new()),
            Ok(true) => match self.look(now) {
                Ok(todos) => self.filled_after(now, todos),
                Err(fault) => Err(self.stop(fault, true)),
            },
            Err(fault) => Err(self.stop(fault, false)),
        }
    }

    /// Whether the architects answer the questions put to the owner, as the owner last switched it; they do not until
    /// he switches it on.
    pub fn architect_answers(&self) -> bool {
        self.architect_answers
    }

    /// Lets the architects answer the questions put to the owner from the time the caller's clock gives, or does not,
    /// and gives what is to be done. It is kept in the store and holds when the driver is opened again, and switching
    /// it as it stands changes nothing. Each project's architect is told by the block of [`ANSWERING`] of its work,
    /// which runs the cell that watches it.
    pub fn set_architect_answers(&mut self, now: Time, answering: bool) -> Result<Vec<Todo>, Failed> {
        let scoped = self.open_watch_by(None)?;
        let done = self.set_architect_answers_in_scope(now, answering);
        self.close_watch(scoped, done)
    }

    /// [`Driver::set_architect_answers`], within the scope of the store its call opened ([`Driver::open_watch`]).
    fn set_architect_answers_in_scope(&mut self, now: Time, answering: bool) -> Result<Vec<Todo>, Failed> {
        self.going()?;
        if answering == self.architect_answers {
            return Ok(Vec::new());
        }
        if let Err(fault) = self.store.set_architect_answers(answering, now) {
            return Err(self.stop(Fault::Store(fault), false));
        }
        self.architect_answers = answering;
        let mut todos = Vec::new();
        let handoff = if answering {
            watched::Handoff::Enabled
        } else {
            watched::Handoff::None
        };
        if let Err(fault) = self.notice_with(now, handoff, &mut todos) {
            return Err(self.stop(fault, true));
        }
        self.filled_after(now, todos)
    }

    /// The switch's next version, where the work has a datum for it and it would change.
    fn answering_change(&self, held: &Held) -> Option<(decide::BlockId, String)> {
        let (block, declared) =
            (held.flow.blocks.iter()).find(|(_, b)| b.writers.outside.as_deref() == Some(ANSWERING))?;
        let wanted = if self.architect_answers {
            ANSWERING_WORDS[0]
        } else {
            ANSWERING_WORDS[1]
        };
        let text = declared.writes.must(wanted);
        let current = decide::latest_version(&held.work.records, block, None);
        match current {
            Some(current) if !version_says(&held.work, block, Some(current), text) => {
                Some((block.clone(), text.to_string()))
            }
            None if self.architect_answers => Some((block.clone(), text.to_string())),
            _ => None,
        }
    }

    /// Sets how many rounds of cells that take a slot the works of the project may have under way at once, at the time
    /// the caller's clock gives, and gives what is to be done: with more, the project's slots free now go to its works
    /// that wait for one, in the engine's order; with fewer, no round under way is stopped, and none of the project's
    /// begins until fewer are under way than it has slots. The slots of every other project stay as they are. The store
    /// keeps each number a project's slots are set to, with when, which no step reads: whoever sets them keeps them, so
    /// that the driver is opened with them again. Setting them as they stand changes nothing.
    pub fn set_slots(&mut self, now: Time, project: &str, slots: usize) -> Result<Vec<Todo>, Failed> {
        let scoped = self.open_watch_by(None)?;
        let done = self.set_slots_in_scope(now, project, slots);
        self.close_watch(scoped, done)
    }

    /// [`Driver::set_slots`], within the scope of the store its call opened ([`Driver::open_watch`]).
    fn set_slots_in_scope(&mut self, now: Time, project: &str, slots: usize) -> Result<Vec<Todo>, Failed> {
        self.going()?;
        if self.slots.get(project) == Some(&slots) {
            return Ok(Vec::new());
        }
        let record = store::SlotsRecord {
            project: Some(project.to_string()),
            slots,
            at: now,
        };
        if let Err(fault) = self.store.keep_slots(&record) {
            return Err(self.stop(Fault::Store(fault), false));
        }
        self.slots_set.push(record);
        self.slots.insert(project.to_string(), slots);
        self.filled_after(now, Vec::new())
    }

    /// Every number the slots of a project were set to, in order, with when, those kept while every project shared one
    /// number among them: what the slots in use at a time were, where the engine kept them then. None before the first,
    /// which the engine that kept them made as it started.
    pub fn slots_history(&self) -> &[store::SlotsRecord] {
        &self.slots_set
    }

    /// Takes what the engine read of a nightly workflow of a project: kept in the store where it says more than the
    /// reading kept before it of the same workflow (what differs only in when it was read is kept nowhere twice), and
    /// held with the rest. Gives whether it was kept.
    pub fn keep_nightly(&mut self, read: store::NightlyRead) -> Result<bool, Fault> {
        if let Some(fault) = &self.fault {
            return Err(fault.clone());
        }
        let before = self.nightly.latest(&read.project, &read.workflow);
        if before.is_some_and(|before| read.same_as(before)) {
            return Ok(false);
        }
        if let Err(fault) = self.store.keep_nightly(&read) {
            let fault = Fault::Store(fault);
            self.stop(fault.clone(), false);
            return Err(fault);
        }
        self.nightly.add(read);
        Ok(true)
    }

    /// Keeps what the engine measured of its own load over a stretch, which nothing the driver decides reads: the store
    /// keeps it for the owner's page and the monitors. A store that cannot keep it stops the driver, as one that cannot
    /// keep a reading does.
    pub fn keep_sample(&mut self, sample: &store::Sample) -> Result<(), Fault> {
        if let Some(fault) = &self.fault {
            return Err(fault.clone());
        }
        if let Err(fault) = self.store.keep_sample(sample) {
            let fault = Fault::Store(fault);
            self.stop(fault.clone(), false);
            return Err(fault);
        }
        Ok(())
    }

    /// Takes the nightly workflows a project declares now, which the engine says as it starts: only a workflow a project
    /// declares has what the engine read of it said. None names none, as a project that declares none.
    pub fn declare_nightly(&mut self, project: &str, workflows: &[String]) {
        self.nightly.declare(project, workflows);
        self.nightly_declared();
    }

    /// Each nightly workflow whose latest run that judged anything failed on main, by its project's name ([`nightly`]).
    pub fn nightly_failed(&self) -> Vec<(String, nightly::Failure)> {
        self.nightly.failed()
    }

    /// Each nightly workflow the engine cannot say as it is ([`nightly`]), in the order of the projects' names and the
    /// workflows'.
    pub fn nightly_unknown(&self) -> Vec<nightly::Unknown> {
        self.nightly.unknown()
    }

    /// Each nightly workflow the project declares now, in the order of their names, with the latest reading the engine
    /// kept of it: none where it kept none ([`nightly::Nightly::of_project`]).
    pub fn nightly_of(&self, project: &str) -> Vec<(&str, Option<&store::NightlyRead>)> {
        self.nightly.of_project(project)
    }

    /// The accounts the agents' program may run under, as the owner added, removed and took them.
    pub fn accounts(&self) -> &Accounts {
        &self.accounts
    }

    /// Adds an account under this name for this agents' program, at the time the caller's clock gives, whose token the
    /// caller has kept: it is refused where the name is no account's name or is one's that is added and not removed,
    /// whichever program that one was added for. The program is the one the owner names; the caller has checked the token
    /// with it. An account added is not taken: the agents run under it, with its program, once the owner takes it, where
    /// the engine can run that program. An account added under a removed name has none of the removed one's usage
    /// limit, so every work is looked at again, and what is to be done is given.
    pub fn add_account(&mut self, now: Time, name: &str, program: &str) -> Result<Vec<Todo>, Failed> {
        self.add_account_of(now, name, program, AccountKind::Token)
    }

    /// Adds an account under this name for this agents' program whose credential is a login directory of the program, as
    /// [`Driver::add_account`] adds one whose credential is a token.
    pub fn add_login_account(&mut self, now: Time, name: &str, program: &str) -> Result<Vec<Todo>, Failed> {
        self.add_account_of(now, name, program, AccountKind::Login)
    }

    /// Adds an account of this kind of credential under this name for this program.
    fn add_account_of(&mut self, now: Time, name: &str, program: &str, kind: AccountKind) -> Result<Vec<Todo>, Failed> {
        let scoped = self.open_watch_by(None)?;
        let done = self.add_account_in_scope(now, name, program, kind);
        self.close_watch(scoped, done)
    }

    /// [`Driver::add_account_of`], within the scope of the store its call opened ([`Driver::open_watch`]).
    fn add_account_in_scope(
        &mut self,
        now: Time,
        name: &str,
        program: &str,
        kind: AccountKind,
    ) -> Result<Vec<Todo>, Failed> {
        self.going()?;
        if let Some(why) = accounts::name_fault(name) {
            return Err(Failed::AccountName(why));
        }
        if let Some(held) = self.accounts.holder(name) {
            return Err(Failed::NameInUse {
                name: name.to_string(),
                program: held.to_string(),
            });
        }
        self.keep_account(now, name, AccountAct::Added, Some(kind), Some(program))?;
        match self.look(now) {
            Ok(todos) => self.filled_after(now, todos),
            Err(fault) => Err(self.stop(fault, true)),
        }
    }

    /// The items whose works have not ended and that are pinned to the account of this name, in the order of their
    /// numbers.
    pub fn pinned_to(&self, name: &str) -> Vec<ItemNumber> {
        let mut items: Vec<ItemNumber> = (self.works.unsettled())
            .filter(|held| {
                !matches!(held.standing, Standing::Ended(_))
                    && held.item.account.as_ref().is_some_and(|pin| pin.account == name)
            })
            .map(|held| held.item.number)
            .collect();
        items.sort();
        items
    }

    /// Removes the account of this name, of whichever program, at the time the caller's clock gives, which is then the
    /// caller's to let go of the token of: refused where there is no such account, or it is the one in use.
    pub fn remove_account(&mut self, now: Time, name: &str) -> Result<(), Failed> {
        self.going()?;
        if !self.accounts.is_held(name) {
            return Err(Failed::NoSuchAccount(name.to_string()));
        }
        if self.accounts.in_use() == Some(name) {
            return Err(Failed::RemovingInUse(name.to_string()));
        }
        let pinned = self.pinned_to(name);
        if !pinned.is_empty() {
            return Err(Failed::Pinned {
                name: name.to_string(),
                items: pinned,
            });
        }
        self.keep_account(now, name, AccountAct::Removed, None, None)?;
        // What was checked under the removed account is no check of one added under its name.
        self.checked.remove(&Some(name.to_string()));
        self.move_checked.remove(&Some(name.to_string()));
        self.usage.keep_only(&self.accounts);
        self.ceilings.forget(name);
        Ok(())
    }

    /// Takes the account of this name as the one the agents run under, at the time the caller's clock gives, and gives
    /// what is to be done: every round handed out from now on runs under it, a round handed out before under the
    /// account it was handed out with. The prior checks of the account do not confirm a standing provider limit after
    /// the take. Where such a limit holds dispatch, a short request checks the account at once, before the engine
    /// considers moving for the limit. Every work is looked at again. Taking the account in use keeps no record of a
    /// take and always checks it at once: the owner knows it may run again, and the wait that stands would not ask
    /// before the reset it was told.
    pub fn take_account(&mut self, now: Time, name: &str) -> Result<Vec<Todo>, Failed> {
        let scoped = self.open_watch_by(None)?;
        let done = self.take_account_in_scope(now, name);
        self.close_watch(scoped, done)
    }

    /// [`Driver::take_account`], within the scope of the store its call opened ([`Driver::open_watch`]).
    fn take_account_in_scope(&mut self, now: Time, name: &str) -> Result<Vec<Todo>, Failed> {
        self.going()?;
        let Some(program) = self.accounts.holder(name) else {
            return Err(Failed::NoSuchAccount(name.to_string()));
        };
        if !self.accounts.runs(program) {
            return Err(Failed::ProgramCannotRun {
                name: name.to_string(),
                program: program.to_string(),
            });
        }
        if self.accounts.in_use() == Some(name) {
            self.usage.set_recheck(name, Some(now));
        } else {
            let previous = self.accounts.in_use().map(str::to_string);
            self.keep_account(now, name, AccountAct::Taken, None, None)?;
            if let Some(previous) = previous {
                self.usage.set_recheck(&previous, None);
            }
            // Check the newly taken account at once if a reported provider limit holds its dispatch.
            let recheck = self.provider_hold(name, now).map(|_| now);
            self.usage.set_recheck(name, recheck);
            // A check after the take confirms whether the account can run now.
            self.checked.remove(&Some(name.to_string()));
            self.well.remove(&Some(name.to_string()));
        }
        // Let a round wait that needs an immediate check wake again, even if the clock was just told this time.
        self.ticked = self.ticked.filter(|at| *at < now);
        match self.look(now) {
            Ok(todos) => self.filled_after(now, todos),
            Err(fault) => Err(self.stop(fault, true)),
        }
    }

    /// Marks the account of this name open to moves, which is that the engine may take it at a usage limit, or closed to
    /// them, at the time the caller's clock gives, and gives what is to be done. The account is kept as marked in the
    /// store and holds when the driver is opened again; marking it as it stands changes nothing, and there being no such
    /// account, it is refused. A closed account is no candidate to move to ([`outage::candidates`]), though the owner may
    /// take it, and rounds of items pinned to it run under it. Where an account is opened that a check found well in the
    /// wait that stands, and the engine may move, it is taken now.
    pub fn set_open_to_moves(&mut self, now: Time, name: &str, open: bool) -> Result<Vec<Todo>, Failed> {
        let scoped = self.open_watch_by(None)?;
        let done = self.set_open_to_moves_in_scope(now, name, open);
        self.close_watch(scoped, done)
    }

    /// [`Driver::set_open_to_moves`], within the scope of the store its call opened ([`Driver::open_watch`]).
    fn set_open_to_moves_in_scope(&mut self, now: Time, name: &str, open: bool) -> Result<Vec<Todo>, Failed> {
        self.going()?;
        match self.accounts.open_to_moves(name) {
            None => return Err(Failed::NoSuchAccount(name.to_string())),
            Some(is) if is == open => return Ok(Vec::new()),
            Some(_) => {}
        }
        let what = if open {
            AccountAct::OpenedToMoves
        } else {
            AccountAct::ClosedToMoves
        };
        self.keep_account(now, name, what, None, None)?;
        if !open {
            return Ok(Vec::new());
        }
        match self.move_if_due(now) {
            Ok(false) => Ok(Vec::new()),
            Ok(true) => match self.look(now) {
                Ok(todos) => self.filled_after(now, todos),
                Err(fault) => Err(self.stop(fault, true)),
            },
            Err(fault) => Err(self.stop(fault, false)),
        }
    }

    /// Keeps what the owner did to the account, in the store and then here.
    fn keep_account(
        &mut self,
        now: Time,
        name: &str,
        what: AccountAct,
        kind: Option<AccountKind>,
        program: Option<&str>,
    ) -> Result<(), Failed> {
        let record = AccountRecord {
            name: name.to_string(),
            what,
            kind,
            program: program.map(str::to_string),
            at: now,
            taker: AccountTaker::Owner,
            left_resets: None,
            left_ceiling: None,
        };
        self.record_account(record).map_err(|fault| self.stop(fault, false))
    }

    /// Keeps a record of what was done to an account, in the store and then here.
    fn record_account(&mut self, record: AccountRecord) -> Result<(), Fault> {
        self.store.keep_account(&record).map_err(Fault::Store)?;
        if matches!(record.what, AccountAct::Taken | AccountAct::Added) {
            self.every.get_mut().changed.every_at(Some(record.at));
        }
        if record.what == AccountAct::Added {
            self.works.limits.added(&record.name, record.at);
        }
        self.accounts.push(record);
        self.follow_program();
        Ok(())
    }

    /// Makes the program the rounds of items pinned to none run with the program of the account in use, as the accounts
    /// stand now. Where it changed, the sessions each work keeps warm are worked out again for it, and a line whose
    /// session another program made begins a new one at its next round ([`sessions::due`]).
    fn follow_program(&mut self) {
        let program = self.accounts.in_use_program().map(str::to_string);
        let Some(policy) = self.policy.as_mut() else {
            return;
        };
        if policy.program == program {
            return;
        }
        policy.program = program;
        // A settled work begins no round whose program or session this could change.
        let numbers = self.held_whole();
        for number in numbers {
            if let Some(change) = self.works.get_mut(&number) {
                change.held.warm_again(self.policy.as_ref());
            }
        }
    }

    /// Takes the account that moving on says to take, where the owner has let the engine move, some work goes on and a
    /// check under another account found it well in the wait at the in-use account's usage limit: the engine takes it
    /// as the owner does, and the outside is checked at once under it where the wait that stands is another's. Gives
    /// whether an account was taken.
    fn move_if_due(&mut self, now: Time) -> Result<bool, Fault> {
        if !self.moving_on || self.no_work_goes_on() {
            return Ok(false);
        }
        let Some(wait) = self.move_wait(self.agents_wait().as_ref()) else {
            return Ok(false);
        };
        let moved = self.move_choice(&wait, now);
        let Move::Take { name, left_resets } = moved else {
            return Ok(false);
        };
        // A reset that is not after the move is no reason for it: the limit of the account left is said to end at a
        // time that has passed, which says nothing of when it may be used again.
        let left_resets = left_resets.filter(|resets| *resets > now);
        self.record_account(AccountRecord {
            name,
            what: AccountAct::Taken,
            kind: None,
            program: None,
            at: now,
            taker: AccountTaker::Engine,
            left_resets,
            left_ceiling: wait.ceiling,
        })?;
        self.ticked = self.ticked.filter(|at| *at < now);
        Ok(true)
    }

    fn move_wait(&self, outage: Option<&Outage>) -> Option<MoveWait> {
        let account = self.accounts.in_use()?.to_string();
        if self
            .usage
            .of(&account)
            .is_some_and(|usage| usage.recheck_after_take.is_some())
        {
            return None;
        }
        if let Some(outage) = outage.filter(|outage| outage.holds()) {
            if outage.down().0 != Failure::UsageLimit || outage.unchecked() {
                return None;
            }
            return Some(MoveWait {
                origin: MoveOrigin {
                    account,
                    began: outage.began,
                    ceiling: false,
                },
                met: outage.met,
                reset: outage.reset(),
                ceiling: None,
            });
        }
        if let Some((began, limited)) = self.provider_hold(&account, self.ceilings.time()) {
            return Some(MoveWait {
                origin: MoveOrigin {
                    account,
                    began,
                    ceiling: false,
                },
                met: began,
                reset: limited.resets,
                ceiling: None,
            });
        }
        let hold = self.ceilings.hold(&account)?;
        Some(MoveWait {
            origin: MoveOrigin {
                account,
                began: hold.since,
                ceiling: true,
            },
            met: hold.since,
            reset: Some(hold.until),
            ceiling: Some(hold.reason),
        })
    }

    fn move_candidates(&self, wait: &MoveWait, now: Time) -> Vec<(String, outage::Candidate)> {
        let empty = BTreeMap::new();
        let checks = if self.move_origin.as_ref() == Some(&wait.origin) {
            &self.move_checked
        } else {
            &empty
        };
        outage::candidates_for(
            wait.origin.began,
            &self.accounts,
            |name| self.limit_reset(name),
            checks,
            |account| {
                self.ceilings
                    .hold(account)
                    .filter(|hold| hold.until > now)
                    .map(|hold| Some(hold.until))
                    .or_else(|| self.provider_hold(account, now).map(|(_, limit)| limit.resets))
            },
            now,
        )
    }

    fn move_choice(&self, wait: &MoveWait, now: Time) -> Move {
        outage::choose_move(&self.move_candidates(wait, now), wait.met, wait.reset, |name| {
            self.usage.resets_of(name, now)
        })
    }

    /// The accounts taken at this time or after, newest first, each with the account it left and who took it: read
    /// from the newest back, only as far as the time ([`Accounts::moves_since`]).
    pub fn moves_since(&self, from: Time) -> impl Iterator<Item = Moved> + '_ {
        self.accounts.moves_since(from)
    }

    /// What the agents' service last said of each account's usage, and the looks under way ([`usage`]).
    pub fn usage(&self) -> &Usages {
        &self.usage
    }

    /// The provider restriction that holds dispatch. Settings reads the provider's reports for all accounts.
    pub fn reported_limit(&self, account: &str) -> Option<usage::Limited> {
        self.provider_hold(account, self.ceilings.time())
            .map(|(_, limit)| limit)
    }

    fn provider_hold(&self, account: &str, now: Time) -> Option<(Time, usage::Limited)> {
        self.usage
            .of(account)?
            .dispatch_limit(now, self.has_usage_ceiling(account))
    }

    fn has_usage_ceiling(&self, account: &str) -> bool {
        self.ceilings.addition(account).is_some()
    }

    pub fn provider_result(&self, account: &str, found: Found) -> Found {
        match (found, self.reported_limit(account)) {
            (Found::Well, Some(limit)) => Found::Down {
                failure: Failure::UsageLimit,
                why: "The service reported that the account is at its usage limit.".to_string(),
                resets: limit.resets,
            },
            (found, _) => found,
        }
    }

    pub fn account_ceilings(&self, name: &str) -> impl Iterator<Item = (&str, f64, Option<&store::CeilingReading>)> {
        self.ceilings.configured(name)
    }

    pub fn ceiling_hold(&self, name: &str) -> Option<CeilingHold> {
        self.ceilings.hold(name)
    }

    pub fn set_usage_ceiling(
        &mut self,
        now: Time,
        account: &str,
        window: &str,
        percent: Option<f64>,
    ) -> Result<Vec<Todo>, Failed> {
        self.going()?;
        if !self.accounts.is_held(account) {
            return Err(Failed::NoSuchAccount(account.to_string()));
        }
        if percent.is_some_and(|value| !(0.0..=100.0).contains(&value)) {
            return Err(Failed::UsageCeiling(
                "The ceiling must be between 0% and 100%.".to_string(),
            ));
        }
        let reported = self.usage.of(account).is_some_and(|usage| usage.names_window(window));
        if !reported && !self.ceilings.contains(account, window) {
            return Err(Failed::UsageCeiling(format!(
                "This account has no usage window named {window}."
            )));
        }
        self.keep_usage_change(account, true, |driver| {
            driver.set_usage_ceiling_in_scope(now, account, window, percent)
        })
        .map_err(|fault| self.stop(fault, false))
    }

    /// Keeps a usage change and any account move or work it causes in the same transaction. A change that only records
    /// readings does not revise account moves or work records.
    fn keep_usage_change<T>(
        &mut self,
        account: &str,
        dispatches: bool,
        change: impl FnOnce(&mut Self) -> Result<T, Fault>,
    ) -> Result<T, Fault> {
        let scoped = self.open_watch(None)?;
        if !scoped && let Err(fault) = self.store.open_scope() {
            let fault = Fault::Store(fault);
            self.stop(fault.clone(), false);
            return Err(fault);
        }
        let previous = self.ceilings.saved_account(account);
        let usage = self.usage.of(account).cloned();
        let before_dispatch = dispatches.then(|| {
            // Nothing of what it causes reaches a settled work.
            let before: Vec<_> = (self.works.unsettled_numbered())
                .map(|(&number, held)| (number, held.work.tick()))
                .collect();
            (self.accounts.every_record().len(), before)
        });
        let done = change(self);
        let done = self.close_watch_of_fault(true, done);
        if done.is_err() {
            self.ceilings.restore_account(account, previous);
            self.usage.restore(account, usage);
            if let Some((accounts, before)) = before_dispatch {
                self.accounts.rewind(accounts);
                self.follow_program();
                for (number, tick) in before {
                    if self.works[&number].work.tick() != tick {
                        let reloaded = {
                            let held = self.works.get_mut(&number).expect("the usage change keeps the work");
                            reload(self.store.as_mut(), held.held, self.policy.as_ref())
                        };
                        if let Err(failed) = reloaded {
                            let fault = match failed {
                                StepFailed::Store(fault) | StepFailed::Unsaved(fault) => fault,
                                StepFailed::Refused(refused) => store::Fault::Value {
                                    table: "works",
                                    message: format!(
                                        "work {number} could not be read after the usage change: {refused:?}"
                                    ),
                                },
                            };
                            let fault = Fault::Store(fault);
                            self.stop(fault.clone(), false);
                            return Err(fault);
                        }
                    }
                }
            }
        }
        done.inspect_err(|fault| {
            self.stop(fault.clone(), false);
        })
    }

    fn set_usage_ceiling_in_scope(
        &mut self,
        now: Time,
        account: &str,
        window: &str,
        percent: Option<f64>,
    ) -> Result<Vec<Todo>, Fault> {
        let expired = self.advance_usage(now);
        let addition = self.ceilings.addition(account);
        let changed = self
            .ceilings
            .set(self.store.as_mut(), account, window, percent)
            .map_err(Fault::Store)?;
        if let Some(addition) = addition
            && !self.has_usage_ceiling(account)
        {
            let previous = self.usage.retained(account).cloned();
            self.usage.retain_limits(account, addition, now);
            self.keep_retained_change(account, previous.as_ref())?;
        }
        if !changed && !expired {
            return Ok(Vec::new());
        }
        self.every.get_mut().changed.every_at(Some(now));
        self.move_if_due(now)?;
        let todos = self.look(now)?;
        self.filled(now, todos)
    }

    /// Takes observations in source order and reports changes to Settings or dispatch.
    pub fn observe_usage(
        &mut self,
        now: Time,
        account: &str,
        observations: &[(Time, Said)],
    ) -> Result<UsageChange, Fault> {
        if self.usage.retained(account).is_some() {
            return self.keep_usage_change(account, false, |driver| {
                driver.take_usage(now, account, observations, None)
            });
        }
        self.take_usage(now, account, observations, None)
    }

    /// Keeps the check's measurements and its request result together, with their own observation times.
    /// A successful request clears only refusals known before the check.
    pub fn observe_check(
        &mut self,
        now: Time,
        began: Time,
        account: &str,
        found: &Found,
        observations: &[(Time, Said)],
    ) -> Result<UsageChange, Fault> {
        let check = Some((began, found));
        if !self.has_usage_ceiling(account) && self.usage.retained(account).is_none() {
            return self.take_usage(now, account, observations, check);
        }
        self.keep_usage_change(account, false, |driver| {
            driver.take_usage(now, account, observations, check)
        })
    }

    fn take_usage(
        &mut self,
        now: Time,
        account: &str,
        observations: &[(Time, Said)],
        check: Option<(Time, &Found)>,
    ) -> Result<UsageChange, Fault> {
        let expired = self.advance_usage(now);
        if !self.accounts.is_held(account) {
            return Ok(UsageChange {
                accounts: expired,
                dispatch: expired,
            });
        }
        let before = (self.ceilings.hold(account), self.reported_limit(account));
        let retained = self.usage.retained(account).cloned();
        let mut accounts =
            check.is_some_and(|(began, found)| *found == Found::Well && self.usage.served(account, began));
        self.usage.refresh_retained(account, now);
        // Associate a short request's standalone refusal with the readings taken alongside it.
        let request_windows = if matches!(
            check,
            Some((
                _,
                Found::Down {
                    failure: Failure::UsageLimit,
                    ..
                }
            ))
        ) {
            let names: BTreeSet<_> = observations
                .iter()
                .flat_map(|(at, said)| said.windows().iter().map(move |window| (*at, window)))
                .filter(|(at, window)| {
                    *at <= now
                        && self.ceilings.measurement(*at, window).is_some()
                        && self.ceilings.in_cycle(account, window)
                })
                .map(|(_, window)| window.name.clone())
                .collect();
            names.into_iter().collect()
        } else {
            Vec::new()
        };
        for (at, said) in observations {
            if *at > now {
                continue;
            }
            accounts |= self.usage.provider_report(
                account,
                now,
                *at,
                said,
                |window| self.ceilings.in_cycle(account, window),
                &request_windows,
            );
            self.usage.refresh_retained(account, now);
            self.keep_readings(*at, account, said)?;
            accounts |= self.usage.heard(&self.accounts, *at, account, said.clone());
            let usage = self.usage.of(account).expect("the account's usage was observed");
            self.ceilings
                .observe(self.store.as_mut(), account, *at, said.windows(), usage)
                .map_err(Fault::Store)?;
        }
        if let Some(usage) = self.usage.of(account) {
            self.ceilings
                .remember_access(self.store.as_mut(), account, usage)
                .map_err(Fault::Store)?;
        }
        self.keep_retained_change(account, retained.as_ref())?;
        let dispatch = expired || before != (self.ceilings.hold(account), self.reported_limit(account));
        if dispatch {
            self.every.get_mut().changed.every_at(Some(now));
        }
        Ok(UsageChange {
            accounts: accounts || dispatch,
            dispatch,
        })
    }

    fn keep_retained_change(&mut self, account: &str, before: Option<&usage::Retained>) -> Result<(), Fault> {
        let retained = self.usage.retained(account);
        if retained != before
            && let Some(either) = retained.or(before)
        {
            self.store
                .keep_retained_provider_limits(either.addition, retained.map(|state| &state.refusals))
                .map_err(Fault::Store)?;
        }
        Ok(())
    }

    pub fn advance_usage(&mut self, now: Time) -> bool {
        let provider_expired = self
            .usage
            .next_expiry(self.ceilings.time(), |account| self.has_usage_ceiling(account))
            .is_some_and(|at| at <= now);
        let expired = self.ceilings.advance(now) || provider_expired;
        if expired {
            self.every.get_mut().changed.every_at(Some(now));
        }
        expired
    }

    pub fn usage_expiry(&self) -> Option<Time> {
        [
            self.ceilings.next_expiry(),
            self.usage
                .next_expiry(self.ceilings.time(), |account| self.has_usage_ceiling(account)),
        ]
        .into_iter()
        .flatten()
        .min()
    }

    /// Usage expires independently of the checks of the outside that may already be under way.
    pub fn expire_usage(&mut self, now: Time) -> Result<Vec<Todo>, Fault> {
        let scoped = self.open_watch(None)?;
        let done = self.expire_usage_in_scope(now);
        self.close_watch_of_fault(scoped, done)
    }

    fn expire_usage_in_scope(&mut self, now: Time) -> Result<Vec<Todo>, Fault> {
        if !self.advance_usage(now) {
            return Ok(Vec::new());
        }
        self.move_if_due(now).inspect_err(|fault| {
            self.stop(fault.clone(), false);
        })?;
        self.dispatch_after_usage(now)
    }

    /// Takes what the agents' service said of the usage of the account of this name, at the time the caller's clock
    /// gives: the account a call was handed out with, whichever is in use now. Gives whether the pages are to be told: what
    /// it says changed, or they were last told a reading long enough ago ([`usage::Usages::heard`]).
    pub fn heard_usage(&mut self, now: Time, account: &str, said: Said) -> bool {
        if self.usage.retained(account).is_some() {
            // The transactional observation path reports any fault before the account's state can change.
            return self
                .observe_usage(now, account, &[(now, said)])
                .is_ok_and(|change| change.accounts);
        }
        if self.accounts.is_held(account) {
            self.usage.provider_report(
                account,
                now,
                now,
                &said,
                |window| self.ceilings.in_cycle(account, window),
                &[],
            );
        }
        self.readings_kept(now, account, &said);
        self.usage.heard(&self.accounts, now, account, said)
    }

    /// Keeps what the account's windows stood at, where one changed, so that their cycles can be told after they end.
    fn keep_readings(&mut self, at: Time, account: &str, said: &Said) -> Result<(), Fault> {
        let readings: Vec<store::AccountReading> = (said.windows().iter())
            .map(|window| store::AccountReading {
                account: account.to_string(),
                window: window.name.clone(),
                time: at,
                utilization: window.utilization,
                resets: window.resets,
                length: window.length,
                refused: window.refused,
            })
            .collect();
        if readings.is_empty() {
            return Ok(());
        }
        self.store.keep_account_readings(&readings).map_err(Fault::Store)
    }

    /// [`Driver::keep_readings`] where no fault can be handed back: a store that cannot keep them stops the engine, as
    /// any record it cannot keep does.
    fn readings_kept(&mut self, at: Time, account: &str, said: &Said) {
        if let Err(fault) = self.keep_readings(at, account, said) {
            self.stop(fault, false);
        }
    }

    /// The readings of windows of accounts kept from this time on.
    pub fn account_readings(&self, from: Time) -> Result<Vec<store::AccountReading>, Fault> {
        self.store.account_readings(from).map_err(Fault::Store)
    }

    /// The accounts a look is to be taken under, as the owner opens them, at the time the caller's clock gives, each
    /// marked as being looked at ([`usage`]).
    pub fn looks(&mut self, now: Time) -> Vec<String> {
        self.usage.looks(&self.accounts, now)
    }

    /// Takes what a look under the account of this name found, at the time the caller's clock gives, with what the
    /// service said of its usage, where it said anything; gives whether what is known changed. It takes only what is
    /// said of the usage: a check that a wait asked for is taken whole by [`Driver::tick`] or
    /// [`Driver::tick_candidate`].
    pub fn looked(&mut self, now: Time, account: &str, found: &Found, said: Option<Said>) -> bool {
        let heard = said.is_some_and(|said| self.heard_usage(now, account, said));
        self.usage.looked(&self.accounts, now, account, found, None) || heard
    }

    /// Whether a read of the usage of this account by the program's own start is due at the time the caller's clock
    /// gives ([`usage::Usages::read_due`]); the account is then marked as being looked at.
    pub fn read_due(&mut self, now: Time, account: &str) -> bool {
        self.usage.read_due(&self.accounts, now, account)
    }

    /// Takes what a read of the usage of this account by the program's own start found, at the time the caller's clock
    /// gives; gives whether what the pages show changed ([`usage::Usages::read`]).
    pub fn usage_read(&mut self, now: Time, account: &str, read: ProgramRead) -> bool {
        // default: a read that was not made or failed has no usage to keep; `usage.read` takes its failure.
        if let Some(Ok(said)) = &read {
            self.readings_kept(now, account, said);
        }
        self.usage.read(&self.accounts, now, account, read)
    }

    /// Takes why the program's own read of the usage of the account of this name failed in the look that ended, at the
    /// time the caller's clock gives, none where the look made no read or it was read; gives whether what is known
    /// changed.
    pub fn usage_not_read(&mut self, account: &str, why: Option<String>) -> bool {
        self.usage.not_read(&self.accounts, account, why)
    }

    /// Takes what a look the owner's opening of the accounts asked for found, as [`Driver::looked`] does, the look
    /// having begun at `began`; a look that found the account well is a check that did, so it ends the usage limit the
    /// account met before it began, for every work, and the rounds that limit held begin at once. Gives whether what is
    /// known of the usage changed, and what is to be done.
    pub fn look_found(
        &mut self,
        now: Time,
        began: Time,
        account: &str,
        found: &Found,
        said: Option<Said>,
    ) -> Result<(bool, Vec<Todo>), Fault> {
        let scoped = self.open_watch(None)?;
        let done = self.look_found_in_scope(now, began, account, found, said);
        self.close_watch_of_fault(scoped, done)
    }

    /// [`Driver::look_found`], within the scope of the store its call opened ([`Driver::open_watch`]).
    fn look_found_in_scope(
        &mut self,
        now: Time,
        began: Time,
        account: &str,
        found: &Found,
        said: Option<Said>,
    ) -> Result<(bool, Vec<Todo>), Fault> {
        if let Some(fault) = &self.fault {
            return Err(fault.clone());
        }
        let changed = self.looked(now, account, found, said);
        if *found != Found::Well || !self.accounts.is_held(account) || self.reported_limit(account).is_some() {
            return Ok((changed, Vec::new()));
        }
        let held = (self.limits(), self.outages());
        if !self.found_well(Some(account.to_string()), began) || held == (self.limits(), self.outages()) {
            return Ok((changed, Vec::new()));
        }
        match self.look(now) {
            Ok(todos) => Ok((changed, self.filled(now, todos)?)),
            Err(fault) => {
                self.stop(fault.clone(), true);
                Err(fault)
            }
        }
    }

    /// Takes it that a check of the outside under this account (none where none was in use) that began at `began` found
    /// it well: a usage limit that a round under the account met before then stands no more. A check that began before
    /// the account was taken last is of the outside before, and is no check of the account taken. Gives whether what is
    /// kept moved. The one place that writes `well`.
    fn found_well(&mut self, under: Option<String>, began: Time) -> bool {
        if let Some(name) = &under
            && self.accounts.taken_at_of(name).is_some_and(|at| began < at)
        {
            return false;
        }
        if self.well.get(&under).is_some_and(|at| *at >= began) {
            return false;
        }
        self.well.insert(under, began);
        true
    }

    /// The usage limit of each account that stands, by the account's name, whether or not it is in use ([`outage`]).
    pub fn limits(&self) -> BTreeMap<String, Limit> {
        self.works
            .limits
            .names()
            .filter_map(|name| self.limit_of(name).map(|limit| (name.to_string(), limit)))
            .collect()
    }

    /// The limit of a named account, as the work records and the latest successful check say.
    pub fn limit_of(&self, name: &str) -> Option<Limit> {
        self.works.limits.get(name, self.limit_check(name))
    }

    /// The latest failure of a named account's standing limit.
    pub fn latest_limit(&self, name: &str) -> Option<LatestLimit> {
        self.works.limits.latest(name, self.limit_check(name))
    }

    fn limit_reset(&self, name: &str) -> Option<Time> {
        self.latest_limit(name)?.resets
    }

    fn limit_check(&self, name: &str) -> Option<Time> {
        #[cfg(test)]
        outage::LIMIT_LOOKUPS.with(|lookups| lookups.set(lookups.get() + 1));
        let well = self.well.get(&Some(name.to_string())).copied();
        let checked = usize::from(well.is_some());
        fork_reads::record(|reads| {
            reads.searches += 1;
            reads.checks += checked;
            reads.limits += 1;
        });
        // A limit a removed account of the name met ends no later than the name was added again.
        well.max(self.works.limits.added_at(name))
    }

    /// The accounts a fork can use as the records stand now.
    pub fn fork_accounts(&self, program: &str, original: Option<&str>, pin: Option<&str>) -> accounts::SessionAccounts {
        self.accounts
            .for_session(program, original, pin, |name| self.limit_reset(name))
    }

    /// The `given.toml` and `results.toml` the version of the flow the round began on holds; none where the work, the
    /// round's version or either file is not kept.
    pub fn round_words(
        &self,
        work: WorkNumber,
        run: decide::RunId,
        round: usize,
    ) -> Result<Option<(String, String)>, store::Fault> {
        use flow::agents::AGENTS_DIR;
        let Some(version) = self.round_version(work, run, round) else {
            return Ok(None);
        };
        let file = |name: &str| {
            self.store
                .flow_file(version, &format!("../{AGENTS_DIR}/message/{name}"))
        };
        Ok(file("given.toml")?.zip(file("results.toml")?))
    }

    /// The file that declares the block in the version of the flow the round began on; none where the work or the
    /// round's version is not kept, or the version has no file by the block's name.
    pub fn round_block(
        &self,
        work: WorkNumber,
        run: decide::RunId,
        round: usize,
        block: &str,
    ) -> Result<Option<String>, store::Fault> {
        match self.round_version(work, run, round) {
            Some(version) => self.store.flow_block(version, block),
            None => Ok(None),
        }
    }

    /// The version of the flow the round began on.
    fn round_version(&self, work: WorkNumber, run: decide::RunId, round: usize) -> Option<&str> {
        let (kept, tally) = (self.work(work)).zip(self.tally(work))?;
        let began = tally.began_at(run, round)?;
        let flows = &kept.work.flows;
        let index = flows.partition_point(|on| on.at < began);
        flows.get(index.checked_sub(1)?)?.version.as_deref()
    }

    /// The recorded attempts and entry directories for a historical design-tree trial.
    pub fn fork_tree(
        &self,
        work: WorkNumber,
        run: decide::RunId,
        round: usize,
    ) -> Result<(Vec<history::ForkTry>, Vec<String>), ForkTreeError> {
        use flow::agents::{AGENTS_DIR, ALLOWED_FILE, Ability, Allowed, TREE_FILE, Tree};
        let kept = self.work(work).ok_or(ForkTreeError::NoVersion)?;
        let tally = self.tally(work).ok_or(ForkTreeError::NoVersion)?;
        let began = tally.began_at(run, round).ok_or(ForkTreeError::NoVersion)?;
        let flows = &kept.work.flows;
        let index = flows.partition_point(|on| on.at < began);
        let on = flows
            .get(index.checked_sub(1).ok_or(ForkTreeError::NoVersion)?)
            .ok_or(ForkTreeError::NoVersion)?;
        let version = on.version.as_deref().ok_or(ForkTreeError::NoVersion)?;
        let outline = if index == flows.len() {
            kept.on.outline()
        } else {
            if kept.passed.len() + 1 != flows.len() {
                return Err(ForkTreeError::NoVersion);
            }
            kept.passed.get(index - 1).map(Arc::as_ref)
        }
        .ok_or(ForkTreeError::NoVersion)?;
        let mut sources = outline.from.iter().filter(|(_, source)| source.as_str() == flow::TREE);
        let (tree, _) = sources.next().ok_or(ForkTreeError::NoVersion)?;
        if sources.next().is_some() {
            return Err(ForkTreeError::NoVersion);
        }
        let tries = tally
            .fork_tries(kept.work, (run, round), tree)
            .ok_or(ForkTreeError::NoVersion)?
            .map_err(|unreadable| ForkTreeError::Unreadable(unreadable.to_string()))?;
        if !tries.iter().any(|trial| trial.tree.is_some()) {
            return Err(ForkTreeError::NoVersion);
        }
        let file = |name| {
            self.store
                .flow_file(version, &format!("../{AGENTS_DIR}/{name}"))
                .map_err(ForkTreeError::Store)?
                .ok_or(ForkTreeError::NoAuthority)
        };
        let allowed: Allowed = flow::strict::text(&file(ALLOWED_FILE)?)
            .whole(ALLOWED_FILE)
            .map_err(|_| ForkTreeError::NoAuthority)?;
        if !allowed.may.contains(&Ability::Files) {
            return Err(ForkTreeError::NoAuthority);
        }
        let rules: Tree = flow::strict::text(&file(TREE_FILE)?)
            .whole(TREE_FILE)
            .map_err(|_| ForkTreeError::NoAuthority)?;
        Ok((tries, rules.format.kinds.into_iter().map(|kind| kind.dir).collect()))
    }

    /// What is said in each words block of the work of this number, as the driver keeps it ([`news::Words`]); none for
    /// a work the driver does not hold.
    pub fn words(&self, work: WorkNumber) -> Option<&news::Words> {
        self.whole(work).map(|held| &held.words)
    }

    /// What is new on the card of the item of the work of this number, as the driver keeps it ([`news::Card`]); none
    /// for a work the driver does not hold.
    pub fn card(&self, work: WorkNumber) -> Option<&news::Card> {
        self.whole(work).map(|held| &held.card)
    }

    /// What the driver has worked out of the work's rounds as its records grew ([`history::Tally`]): what a reader gives
    /// of the work's whole life without reading every round. None for a work the driver does not hold.
    pub fn tally(&self, work: WorkNumber) -> Option<&history::Tally> {
        self.whole(work).map(|held| &held.tally)
    }

    /// Takes the unfinished forks and their price views prepared at opening.
    pub fn take_fork_recovery(&mut self) -> Vec<history::ForkRecovery> {
        std::mem::take(&mut self.fork_recovery)
    }

    /// The price reports available when a fork of this round begins.
    pub fn fork_prices(&self, work: WorkNumber, run: decide::RunId, round: usize) -> prices::ForkPrices {
        self.whole(work)
            .and_then(|held| {
                let tried = held.tally.last_try(&held.work, run, round)?;
                Some(held.tally.fork_prices(&tried.on.program))
            })
            // default: a round without a recorded program has no reports to use.
            .unwrap_or_default()
    }

    /// What a work whose flow never ends spent over the 24 hours to `now`, against what it usually spends in 24 hours
    /// ([`history::Tally::lately`]): none for a work whose flow has a cell that ends it, which its budget holds instead
    /// (decision a-work-that-never-ends-is-held-to-no-budget), and for a work the driver does not hold. What it usually
    /// spends is judged from as many past days as the policy judges a line by; with no policy, it is not judged.
    pub fn spent_lately(&self, work: WorkNumber, now: Time) -> Option<history::Lately> {
        let brief = self.works.get(&work)?;
        if !brief.flow.flow.never_ends() {
            return None;
        }
        let least = self.policy.as_ref().map(|policy| policy.samples);
        let spends = match self.works.left(&work) {
            Some((_, left)) => &left.spends,
            None => self.works.whole(&work)?.tally.spends(),
        };
        Some(history::lately(spends, now, brief.head.added, least))
    }

    /// The history of the rounds of every work on the flow of this name ([`history`]), each round copied: for whoever
    /// reads it whole, as the tests do. The lines a round is judged by read the history kept in order
    /// ([`Driver::in_order`]).
    pub fn history(&self, flow: &str) -> Vec<history::Sample> {
        (self.works.every_numbered())
            .filter(|(_, held)| held.head.flow == flow)
            .filter_map(|(number, _)| self.whole(*number))
            .flat_map(|held| held.tally.samples().iter().cloned())
            .collect()
    }

    /// The rounds of these runs of the work, each given with how many rounds it has, that missed their session's prompt
    /// cache ([`cache::misses_of`]); none for a work the driver does not hold, or where the program its item runs with
    /// keeps no cache.
    pub fn misses_of(&self, work: WorkNumber, runs: &[(decide::RunId, usize)]) -> Vec<cache::Miss> {
        let Some(held) = self.whole(work) else {
            return Vec::new();
        };
        match (self.policy.as_ref()).and_then(|policy| policy.warm_of(&held.item)) {
            Some(warm) => cache::misses_of(&held.work, &held.tally, warm.life_ms, runs),
            None => Vec::new(),
        }
    }

    /// The rounds of the work that missed their session's prompt cache ([`cache`]); none for a work the driver does not
    /// hold, or where the program its item runs with keeps no cache.
    pub fn misses(&self, work: WorkNumber) -> Vec<cache::Miss> {
        let Some(held) = self.whole(work) else {
            return Vec::new();
        };
        match (self.policy.as_ref()).and_then(|policy| policy.warm_of(&held.item)) {
            Some(warm) => cache::misses(&held.work, &held.tally, warm.life_ms),
            None => Vec::new(),
        }
    }

    /// How the rounds and the calls of tools of the work, or of every work where none is named, went against the lines
    /// of their history, what is under way as of `now` ([`judged`]): nothing without a policy, which says how many
    /// values a line is worked out from, as no round is judged while it runs without one.
    pub fn judged(&self, work: Option<WorkNumber>, now: Time) -> judged::Judged {
        let Some(policy) = &self.policy else {
            return judged::Judged::default();
        };
        // The works of the flow of the work named, or of every flow where none is: the part of a work on another flow
        // is no history of it, and is not worked out.
        let flow = work
            .and_then(|work| self.works.get(&work))
            .map(|held| held.head.flow.as_str());
        let works = self.judged_of(|name| flow.is_none_or(|flow| name == flow), model_of(Some(policy)));
        judged::judged(&works, |number| work.is_none_or(|w| w == number), policy.samples, now)
    }

    /// What each work of the flows `flow` says yes to adds to the judgments of its flow; none once the driver is
    /// stopped.
    pub(crate) fn judged_of(&self, flow: impl Fn(&str) -> bool, model_of: prices::ModelOf<'_>) -> Vec<judged::Of<'_>> {
        (self.works.every_seen())
            .filter(|_| self.fault.is_none())
            .filter(|seen| flow(&seen.brief().head.flow))
            .map(|seen| judged::Of::seen(seen, model_of))
            .collect()
    }

    /// How many runs in a row of the cell, in the work's flow, may each ask for calls and deal with nothing, by the
    /// history of such rows of every work on the flow ([`history::calls_line`]): none without a policy, or where too
    /// few rows are history, and the flow's own limit of calls stands.
    pub fn calls_line(&self, work: WorkNumber, cell: &CellId) -> Option<decide::CallsLine> {
        let (policy, held) = (self.policy.as_ref()?, self.works.get(&work)?);
        self.in_order(&held.head.flow).calls_line(cell, policy.samples)
    }

    /// The history of the flow of this name kept in order ([`history::InOrder`]), caught up with the tallies of the
    /// works on it: what each tally added since it was last read is put in its place. What a work gave is taken back,
    /// and no other work's tally read, only where the work left the flow, or its tally started over
    /// ([`history::TallyId`]); a work new to the flow adds all it has. So a read after one more round reads that round's
    /// values alone, and a work whose records were let go is not read, as it was read before they were.
    fn in_order(&self, flow: &str) -> RefMut<'_, history::InOrder> {
        RefMut::map(self.in_order.borrow_mut(), |kept| {
            let kept = kept.entry(flow.to_string()).or_default();
            let (changed, seen) = self.works.changed_since(kept.seen);
            // In the order of the works' numbers, as the values join the history.
            let changed: BTreeSet<WorkNumber> = changed.collect();
            kept.seen = seen;
            let FlowInOrder { read, values, .. } = kept;
            for number in changed {
                let on_it = self.works.get(&number).is_some_and(|brief| brief.head.flow == flow);
                let held = self.works.whole(&number).filter(|_| on_it);
                let goes_on = match (&held, read.get(&number)) {
                    (_, None) => true,
                    (Some(held), Some(read)) => read.goes_on(&held.tally),
                    // On the flow with its records let go, the work is as it was read.
                    (None, Some(_)) => on_it,
                };
                if !goes_on {
                    values.take_back(number);
                    read.remove(&number);
                }
                let Some(held) = held else {
                    continue;
                };
                let tally = &held.tally;
                let was = read.get(&number).copied();
                // default: a work new to the flow's history has had nothing of its tally read.
                let (samples, act_rounds, streaks) = was.map_or((0, 0, 0), |r| (r.samples, r.act_rounds, r.streaks));
                values.add_samples(number, &tally.samples()[samples..]);
                values.add_act_rounds(number, &tally.act_rounds()[act_rounds..]);
                values.add_streaks(number, &tally.streaks()[streaks..]);
                read.insert(number, TallyRead::of(tally));
            }
            values
        })
    }

    /// The event with the line of calls of the cell its run is of, if it is the end of a round that came back: the
    /// engine keeps it with the round's end, where the walk reads it. A work that has ended takes none, as no flow
    /// decides it.
    fn with_calls_line(&self, work: WorkNumber, event: Event) -> Event {
        let Event::Returned { run, mut came, spent } = event else {
            return event;
        };
        if let Some(held) = self.whole(work).filter(|held| held.on.installed())
            && let Some(started) = held.work.records.started_of(run)
        {
            came.calls_line = self.calls_line(work, &started.cell);
        }
        Event::Returned { run, came, spent }
    }

    /// The event with, among what was found wrong with a return that does the cell's work, each wait of the block of
    /// waits it names as dealt with that was given to its run and still stands with no verified disposition among the
    /// calls made since the cell last dealt with the block ([`Driver::standing_waits`]): the engine's look at the waits as the round ends, which only the
    /// driver, holding every work, can make. The return is sent back for each, as for any other thing found.
    fn with_standing_waits(&self, now: Time, work: WorkNumber, event: Event) -> Event {
        let Event::Returned { run, mut came, spent } = event else {
            return event;
        };
        let standing = self.standing_waits(now, work, run, came.dealt_with.as_deref());
        came.found.extend(standing);
        came.found
            .extend(self.unanswered_owner_messages(work, run, came.dealt_with.as_deref(), !came.asks.is_empty()));
        Event::Returned { run, came, spent }
    }

    /// The lines a round of the cell of the work is judged by while it runs: from the history of the rounds of every
    /// work on its flow, its cost among those on the model it runs on now ([`history::Lines`]). None are given without
    /// a policy, as for rounds carried out in no session.
    pub fn lines(&self, work: WorkNumber, cell: &flow::CellSpec) -> history::Lines {
        let (Some(policy), Some(held)) = (&self.policy, self.works.get(&work)) else {
            return history::Lines::default();
        };
        // A cell whose level has no model has no round to judge: the round's start is refused for it
        // (`paused.no_model`), so that none of its rounds is under way and no line is given.
        let Some(model) = (policy.model_for(&held.item, cell).zip(policy.program_of(&held.item)))
            .map(|(model, program)| (policy.model_of)(program, &model))
        else {
            return history::Lines::default();
        };
        let mut lines = self.in_order(&held.head.flow).lines(&cell.id, &model, policy.samples);
        // The engine's own rounds run the project's tests, which a test past its own history's line is stopped in.
        if cell.kind == flow::Kind::Engine {
            lines.act_time = self.act_time(work, &cell.id);
            lines.test_time = self.test_time(work);
            lines.suites = self.suites(work);
            lines.workflow_times = self.workflow_times(work);
            lines.on_main = self.known_on_main(work);
            lines.built_on = self.built_on(work);
        }
        lines
    }

    /// How long a round of the cell's engine act may run before it is stopped, in milliseconds, by the history of the
    /// cell's own rounds on every work of the work's flow ([`history::act_line`]): none without a policy, or where fewer
    /// of the cell's rounds than the policy asks for are history.
    pub fn act_time(&self, work: WorkNumber, cell: &CellId) -> Option<f64> {
        let (policy, held) = (self.policy.as_ref()?, self.works.get(&work)?);
        self.in_order(&held.head.flow).act_line(cell, policy.samples)
    }

    /// How long one test of the work's project may run in the project's CI before it is stopped, in milliseconds, as
    /// the history of the project's merged checks says it ([`timed::History::test_time`]); none where the installation says no
    /// number of values to judge by or the history is too short.
    pub fn test_time(&self, work: WorkNumber) -> Option<f64> {
        let held = self.works.get(&work)?;
        self.checks(held.item.project.as_deref()).history.test_time()
    }

    /// The tests the merged checks of the work's project have, by their unit and their name ([`timed::History::names`]):
    /// those the check before the work's merge does not take for new. Empty where the work is not held, and where the
    /// project has no merged check, which takes every test for new.
    pub fn merged_tests(&self, work: WorkNumber) -> Arc<BTreeSet<NamedTest>> {
        let Some(held) = self.works.get(&work) else {
            return Arc::default();
        };
        self.checks(held.item.project.as_deref()).history.names().clone()
    }

    /// The merged checks of the work's project by machine, which the check before a merge judges what the tests took by
    /// ([`timed::History::suites`]); none where the installation says no number of values to judge by, or the work is not held.
    /// Worked out again only where the merged checks or the number of values changed since: every engine round asks.
    pub fn suites(&self, work: WorkNumber) -> timed::Suites {
        let Some(held) = self.works.get(&work) else {
            return timed::Suites::default();
        };
        let mut checks = self.checks(held.item.project.as_deref());
        match &checks.suites {
            Some(suites) => suites.clone(),
            None => {
                #[cfg(test)]
                SUITES_WORKED_OUT.with(|worked_out| worked_out.set(worked_out.get() + 1));
                let suites = checks.history.suites();
                checks.suites = Some(suites.clone());
                suites
            }
        }
    }

    /// How long each workflow usually takes by the merged checks of the work's project
    /// ([`timed::History::workflow_times`]); none where the work is not held. Worked out again only where the suites are.
    pub fn workflow_times(&self, work: WorkNumber) -> Arc<BTreeMap<String, u64>> {
        let Some(held) = self.works.get(&work) else {
            return Arc::default();
        };
        let mut checks = self.checks(held.item.project.as_deref());
        match &checks.workflow_times {
            Some(times) => times.clone(),
            None => {
                let times = Arc::new(checks.history.workflow_times());
                checks.workflow_times = Some(times.clone());
                times
            }
        }
    }

    /// The median of each test's times in the earlier fast runs of the work's project, every work of it counted, by the
    /// name a request of `run_tests` asks for it by ([`timed::fast_medians`]); empty where the work is not held.
    pub fn fast_medians(&self, work: WorkNumber) -> BTreeMap<String, f64> {
        let Some(held) = self.works.get(&work) else {
            return BTreeMap::new();
        };
        let project = held.item.project.as_deref();
        let worked = self.fast_requests(project);
        let medians = worked.medians.get_or_init(|| {
            let readings = self.readings();
            (readings.of(project))
                .map(|of| timed::medians_of(&of.times))
                // default: a project whose works hold no reading timed no test.
                .unwrap_or_default()
        });
        medians.clone()
    }

    /// The machine the work's latest run of the fast or the full workflows was placed on, where the work's checkout and
    /// build are kept if the machine is the owner's; none where the work has had no such run placed. A run a step of a
    /// lot's search or a look at main's head asked for builds in the same checkout, and counts. GitHub's own machines
    /// keep no build between runs, so the host that places the work's next run by this takes a work last run there for
    /// one with no build machine.
    pub fn built_on(&self, work: WorkNumber) -> Option<String> {
        let held = self.whole(work)?;
        (held.work.timed.iter().rev())
            .filter(|timed| {
                timed.reading.source.of_fast_workflow()
                    || matches!(
                        timed.reading.source,
                        work::timed::Source::Full
                            | work::timed::Source::Search
                            | work::timed::Source::MainFull
                            | work::timed::Source::Precheck
                    )
            })
            .find_map(|timed| timed.reading.picked.as_ref().map(|picked| picked.machine.clone()))
    }

    /// The machine of the work's build as a call of this tool is given it: for `run_tests`, which places its runs by it,
    /// [`Driver::built_on`]; none for any other tool.
    pub fn built_on_for_call(&self, work: WorkNumber, tool: &str) -> Option<String> {
        (tool == timed::RUN_TESTS).then(|| self.built_on(work)).flatten()
    }

    /// The wait every work shares for the agents' service, if one stands: worked out from the records of every work
    /// and the rounds the service answered while under way ([`outage`]), with the checks of the outside taken in it.
    pub fn outage(&self) -> Option<Outage> {
        let mut outage = self.agents_wait()?;
        outage.may_move = self.moving_on
            && self.move_wait(Some(&outage)).is_some_and(|wait| {
                self.move_candidates(&wait, self.ceilings.time())
                    .iter()
                    .any(|(_, candidate)| candidate.left())
            });
        Some(outage)
    }

    /// The wait every work shares for the agents' service, before the driver considers whether it can move to another
    /// account.
    fn agents_wait(&self) -> Option<Outage> {
        self.outage_of(Service::Agents)
    }

    /// The wait every work shares for the acts' host, if one stands: worked out from the records of every work, with
    /// when a look at the host last reached it.
    pub fn host_outage(&self) -> Option<Outage> {
        self.outage_of(Service::Host)
    }

    /// The wait of the service every work shares, if one stands, with what the outside said of it since it began.
    fn outage_of(&self, service: Service) -> Option<Outage> {
        let in_use = self.accounts.in_use();
        let added = |name: &str| self.works.limits.added_at(name);
        let (works, waits) = (self.works.waiting_rounds(), &self.works.waits);
        let under = (in_use, in_use.and_then(|name| self.accounts.owner_took_at(name)));
        let mut outage = outage::outage_kept(service, works, waits, &self.works.answered, under, &self.well, &added)?;
        match service {
            Service::Agents => {
                outage.checked = (self.checked.get(&in_use.map(str::to_string)))
                    .filter(|(of, _)| *of == outage.began)
                    .map(|(_, checked)| checked.clone());
                outage.switched = self.accounts.taken_at().filter(|at| *at >= outage.met);
                // A limit older than the take of the account in use, even of the same account, is no basis for what its
                // record says of its reset: the account is checked at once ([`Outage::moved`]).
                outage.moved = outage.moved || (outage.failure == Failure::UsageLimit && outage.switched.is_some());
            }
            Service::Host => {
                outage.reached = (self.looked_at_host)
                    .filter(|(at, reached)| *reached && *at >= outage.met)
                    .map(|(at, _)| at);
            }
        }
        Some(outage)
    }

    /// Each work's rounds as the waits every work shares read them ([`outage::Rounds`]): what a wait is worked out
    /// from, each round served as the version its work is on has its cell, so that a work that met a wait and ended
    /// since, on whatever version, still says it. A work on none kept has none: which of its cells an agent ran its
    /// version does not say, and it ended before versions were kept. It reads every work whole, for the tests of what
    /// is kept of the rounds.
    fn rounds(&self) -> impl Iterator<Item = &outage::Rounds> + Clone {
        (self.works.every_numbered())
            .filter_map(|(number, _)| self.whole(*number))
            .map(|held| &held.rounds)
    }

    /// The waits of every service, as they stand, and the wait of each account an item is pinned to.
    fn outages(&self) -> (Option<Outage>, Option<Outage>, BTreeMap<String, Outage>) {
        (self.agents_wait(), self.host_outage(), self.pinned_waits())
    }

    /// The accounts the items of the works that have not ended are pinned to, but for the one in use, whose wait the
    /// items pinned to none share: each has a wait of its own ([`Driver::pinned_wait`]).
    fn pinned_accounts(&self) -> BTreeSet<&str> {
        let in_use = self.accounts.in_use();
        (self.works.unsettled())
            .filter(|held| held.standing == Standing::Going)
            .filter_map(|held| held.pin())
            .filter(|account| Some(*account) != in_use)
            .collect()
    }

    /// The wait the rounds of the items pinned to this account share, if one stands: its usage limit holds them, and
    /// no other work's rounds, and the engine moves none of them to another account ([`outage::outage_under`]).
    fn pinned_wait(&self, account: &str) -> Option<Outage> {
        let added = |name: &str| self.works.limits.added_at(name);
        let (works, waits) = (self.works.waiting_rounds(), &self.works.waits);
        let mut outage = outage::outage_under_kept(works, waits, &self.works.answered, account, &self.well, &added)?;
        outage.checked = (self.checked.get(&Some(account.to_string())))
            .filter(|(of, _)| *of == outage.began)
            .map(|(_, checked)| checked.clone());
        Some(outage)
    }

    /// The wait of each account an item is pinned to, by the account's name, where one stands.
    pub fn pinned_waits(&self) -> BTreeMap<String, Outage> {
        (self.pinned_accounts().into_iter())
            .filter_map(|account| self.pinned_wait(account).map(|outage| (account.to_string(), outage)))
            .collect()
    }

    /// What carries out a round or a call of the work says where it stands now, or, with none, that it no longer says
    /// so; taken while it is under way, and dropped otherwise. Gives whether what is kept changed. What it kept of the
    /// work's rounds and calls no longer under way is let go. Where it says it waits for a runner and since when its
    /// jobs have, as GitHub stamps them, that is the wait ([`Driver::queued_of`]); where it says no time, none is kept:
    /// the time it was first said is no start of a wait.
    pub fn along(&mut self, work: WorkNumber, under: Under, along: Option<Along>) -> bool {
        if !self.works.contains_key(&work) {
            return false;
        }
        // Nothing of a settled work is under way.
        let held = self.works.going(&work);
        let under_way = |under: &Under| held.is_some_and(|held| under.under_way(&held.work.records));
        self.along.retain(|(of, under), _| *of != work || under_way(under));
        self.queued.retain(|(of, under), _| *of != work || under_way(under));
        let key = (work, under);
        let was = self.along.get(&key).cloned();
        match along {
            Some(along) if under_way(&under) => {
                match &along {
                    Along::Runs {
                        queued_for:
                            Some(Queued {
                                runner,
                                since: Some(since),
                            }),
                        ..
                    } => {
                        self.queued.insert(key, (runner.clone(), Time(*since)));
                    }
                    _ => {
                        self.queued.remove(&key);
                    }
                }
                self.along.insert(key, along);
            }
            _ => {
                self.along.remove(&key);
                self.queued.remove(&key);
            }
        }
        self.along.get(&key) != was.as_ref()
    }

    /// Each round or call of the work under way that waits for a runner, with the runner and since when its oldest job
    /// that has not started was created, as what carries it out has said since the engine started; one whose start it
    /// did not say is not here.
    pub fn queued_of(&self, work: WorkNumber) -> Vec<(Under, &str, Time)> {
        let Some(held) = self.works.going(&work) else {
            return Vec::new();
        };
        (self.queued.iter())
            .filter(|((of, under), _)| *of == work && under.under_way(&held.work.records))
            .map(|((_, under), (runner, since))| (*under, runner.as_str(), *since))
            .collect()
    }

    /// What the agents' rounds under way have come to so far, as what carries them out last said, each with its work,
    /// run and round: a round that has made no call has told nothing and is not there.
    pub fn rounds_come_to(&self) -> Vec<(WorkNumber, decide::RunId, usize, Going)> {
        (self.along.iter())
            .filter_map(|((work, under), along)| {
                let (Along::Going(going), Under::Round { run, round }) = (along, under) else {
                    return None;
                };
                let held = self.works.going(work)?;
                under
                    .under_way(&held.work.records)
                    .then_some((*work, *run, *round, going.clone()))
            })
            .collect()
    }

    /// Where each round or call of the work under way stands, as what carries it out last said.
    pub fn along_of(&self, work: WorkNumber) -> Vec<(Under, &Along)> {
        let Some(held) = self.works.going(&work) else {
            return Vec::new();
        };
        (self.along.range(
            (
                work,
                Under::Round {
                    run: decide::RunId(0),
                    round: 0,
                },
            )..,
        ))
        .take_while(|((of, _), _)| *of == work)
        .filter(|((_, under), _)| under.under_way(&held.work.records))
        .map(|((_, under), along)| (*under, along))
        .collect()
    }

    /// Takes, at the time the caller's clock gives, that the service the round under way of the run reaches answered
    /// it: the agents' service an agent's round, the host an act. Where the round began after the latest that failed
    /// for a cause outside every work, that service's wait is over, and every work is looked at again; what is to be
    /// done is given. A round no longer under way is passed over.
    pub fn answered(&mut self, now: Time, work: WorkNumber, run: decide::RunId) -> Result<Vec<Todo>, Fault> {
        let scoped = self.open_watch(None)?;
        let done = self.answered_in_scope(now, work, run);
        self.close_watch_of_fault(scoped, done)
    }

    /// [`Driver::answered`], within the scope of the store its call opened ([`Driver::open_watch`]).
    fn answered_in_scope(&mut self, now: Time, work: WorkNumber, run: decide::RunId) -> Result<Vec<Todo>, Fault> {
        if let Some(fault) = &self.fault {
            return Err(fault.clone());
        }
        let Some(held) = self.works.going(&work) else {
            return Ok(Vec::new());
        };
        let records = &held.work.records;
        if !records.run_unended(run) {
            return Ok(Vec::new());
        }
        let (began, _) = records.rounds_of(run);
        let waits = self.outages();
        self.works.answer(work, run, began);
        if self.outages() == waits {
            return Ok(Vec::new());
        }
        match self.look(now) {
            Ok(todos) => self.filled(now, todos),
            Err(fault) => {
                self.stop(fault.clone(), true);
                Err(fault)
            }
        }
    }

    /// When the driver is to be told the time again, where the outside of the agents' rounds is to be checked, the
    /// acts' host looked at, a session kept warm, a work's cell has gathered long enough ([`Held::gathered`]), or a
    /// review of a project's items on hold begins while one is on hold ([`watched::Review`]); none where nothing waits
    /// for a time. Clock wakes are given until the driver is told their time. A named check or
    /// host probe remains due until its result is taken, even if another wake told the driver a later time.
    pub fn wake(&self) -> Option<Wake> {
        let (agents, host) = (self.agents_wait(), self.host_outage());
        let other = self.next_wake(agents.as_ref(), host.as_ref());
        // A check to move to an account is asked for by what has been checked, never by the time it was last told: a
        // check that is taken is kept, and is not asked for again. It goes before another wake no later than it.
        let checks = [
            self.next_taken_check(),
            self.next_move_check(agents.as_ref()),
            self.next_pinned_check(),
        ];
        match (checks.into_iter().flatten().min_by_key(|(at, _)| *at), other) {
            (Some((at, candidate)), other) if other.as_ref().is_none_or(|wake| at <= wake.at) => Some(Wake {
                at,
                check: true,
                candidate: Some(candidate),
                look_at_host: false,
            }),
            (_, other) => other,
        }
    }

    fn next_taken_check(&self) -> Option<(Time, CandidateCheck)> {
        let account = self.accounts.in_use()?;
        let at = self.usage.of(account)?.recheck_after_take?;
        Some((
            at,
            CandidateCheck {
                account: account.to_string(),
                purpose: CheckPurpose::Taken(at),
            },
        ))
    }

    /// The check of the outside under an account an item is pinned to that is due first, and when: the account whose
    /// usage limit holds the rounds of its items, which no other account's check ends.
    fn next_pinned_check(&self) -> Option<(Time, CandidateCheck)> {
        (self.pinned_accounts().into_iter())
            .filter_map(|account| {
                let wait = self.pinned_wait(account).filter(|outage| outage.holds());
                let (at, since) = wait
                    .as_ref()
                    .and_then(|outage| {
                        wake_of(outage, None)
                            .filter(|(_, look)| !look)
                            .map(|(at, _)| (at, outage.began))
                    })
                    .or_else(|| self.usage.retry_without_reset(account, self.has_usage_ceiling(account)))?;
                Some((
                    at,
                    CandidateCheck {
                        account: account.to_string(),
                        purpose: CheckPurpose::Pinned(since),
                    },
                ))
            })
            .min_by_key(|(at, _)| *at)
    }

    /// The check to move to an account that is due first, and when, where the owner has let the engine move, some work
    /// goes on and the agents' wait is at the in-use account's usage limit ([`outage::move_on`]).
    fn next_move_check(&self, agents: Option<&Outage>) -> Option<(Time, CandidateCheck)> {
        if !self.moving_on || self.no_work_goes_on() {
            return None;
        }
        let wait = self.move_wait(agents)?;
        match self.move_choice(&wait, self.ceilings.time()) {
            Move::Check { name, at } => Some((
                at,
                CandidateCheck {
                    account: name,
                    purpose: CheckPurpose::Move(wait.origin),
                },
            )),
            Move::Take { .. } | Move::Stay => None,
        }
    }

    /// When the driver is to be told the time next, whether or not it has come: the earliest of the waits every work
    /// shares, of the next keep-warm ping, of the soonest time a work's cell has gathered long enough and of the next
    /// review of a project's items on hold, with each check and look that is due then.
    fn next_wake(&self, agents: Option<&Outage>, host: Option<&Outage>) -> Option<Wake> {
        let pending = |at: &Time| self.ticked.is_none_or(|ticked| *at > ticked);
        let standing = agents.is_some();
        let agents = agents
            .and_then(|outage| wake_of(outage, None).map(|(at, _)| at))
            .or_else(|| {
                let account = self.accounts.in_use().filter(|_| !self.no_work_goes_on())?;
                self.usage
                    .retry_without_reset(account, self.has_usage_ceiling(account))
                    .map(|(at, _)| at)
            })
            .filter(pending);
        // The probe is due until the host has been looked at, even after another wake advances the driver's time.
        let host = host.and_then(|outage| wake_of(outage, self.looked_at_host).map(|(at, _)| at));
        // A keep-warm ping waits as the agents' rounds do: while their wait stands, its own wakes serve.
        let ping = if standing { None } else { self.next_ping() };
        let review = (self.watched.values())
            .filter(|set| set.on_hold)
            .filter_map(|set| set.review.map(|review| review.next()))
            .min();
        let at = [
            agents,
            host,
            ping.filter(pending),
            self.next_gathered().filter(pending),
            review.filter(pending),
        ]
        .into_iter()
        .flatten()
        .min()?;
        Some(Wake {
            at,
            check: agents == Some(at),
            candidate: None,
            look_at_host: host == Some(at),
        })
    }

    /// Takes the time, at which the driver asked to be told it ([`Driver::wake`]), and, where it asked for a check of
    /// the outside of the agents' rounds, the account the check was taken under, none where none was in use, and
    /// what it found, and for a look at the acts' host, whether the look reached it: every work is looked at again, and
    /// what is to be done is given. A check speaks only of the account it was taken under, whichever is in use as it is
    /// told; one taken while no wait of that account's rounds stands is of none, and is passed over, and so is one that
    /// began before the latest round of the wait failed: it is of the outside before. The time of the check passed over
    /// is not taken as the time the driver was told, since the wait still waits for a check, which is asked for again.
    /// A check kept of the account in use may let the engine take at once an account found well in the wait, which no
    /// check of its own is left to ask for ([`Driver::move_if_due`]).
    pub fn tick(&mut self, now: Time, check: Option<Check>, host_reached: Option<bool>) -> Result<Vec<Todo>, Fault> {
        let scoped = self.open_watch(None)?;
        let done = self.tick_in_scope(now, check, host_reached);
        self.close_watch_of_fault(scoped, done)
    }

    /// [`Driver::tick`], within the scope of the store its call opened ([`Driver::open_watch`]).
    fn tick_in_scope(
        &mut self,
        now: Time,
        check: Option<Check>,
        host_reached: Option<bool>,
    ) -> Result<Vec<Todo>, Fault> {
        if let Some(fault) = &self.fault {
            return Err(fault.clone());
        }
        self.advance_usage(now);
        let mut passed_over = false;
        let mut kept = false;
        if let Some(Check { under, began, found }) = check
            && let Some(outage) = outage::outage_kept(
                Service::Agents,
                self.works.waiting_rounds(),
                &self.works.waits,
                &self.works.answered,
                (
                    under.as_deref(),
                    under.as_deref().and_then(|name| self.accounts.owner_took_at(name)),
                ),
                &decide::Map::new(),
                &|name| self.works.limits.added_at(name),
            )
        {
            if began >= outage.met {
                let before = (self.checked.get(&under)).filter(|(of, _)| *of == outage.began);
                // default: the first check under an account counts as one.
                let taken = before.map_or(0, |(_, checked)| checked.taken) + 1;
                if found == Found::Well {
                    self.found_well(under.clone(), began);
                }
                self.checked.insert(
                    under.clone(),
                    (
                        outage.began,
                        Checked {
                            taken,
                            at: now,
                            found,
                            account: under,
                        },
                    ),
                );
                kept = true;
            } else {
                passed_over = true;
            }
        }
        if let Some(reached) = host_reached {
            self.looked_at_host = Some((now, reached));
        }
        if !passed_over {
            // default: the driver's clock only moves forward, and before any time is told it is the time just told.
            self.ticked = Some(self.ticked.map_or(now, |at| at.max(now)));
        }
        // The account in use found at its usage limit leaves the engine to take an account found well in this wait
        // before the in-use account was checked: nothing else asks for that.
        if (kept
            || self
                .accounts
                .in_use()
                .is_some_and(|account| self.ceilings.hold(account).is_some() || self.reported_limit(account).is_some()))
            && let Err(fault) = self.move_if_due(now)
        {
            self.stop(fault.clone(), false);
            return Err(fault);
        }
        match self.look(now) {
            Ok(mut todos) => {
                todos.extend(self.pings(now));
                self.filled(now, todos)
            }
            Err(fault) => {
                self.stop(fault.clone(), true);
                Err(fault)
            }
        }
    }

    /// Takes a check for the wait that requested it. A check for pinned work can end only that wait.
    pub fn tick_candidate(
        &mut self,
        now: Time,
        began: Time,
        check: &CandidateCheck,
        found: Found,
    ) -> Result<Vec<Todo>, Fault> {
        let scoped = self.open_watch(None)?;
        let done = self.tick_candidate_in_scope(now, began, check, found, false);
        self.close_watch_of_fault(scoped, done)
    }

    /// Keeps a named check's reading together with the decision it caused and reconsiders dispatch after a release.
    pub fn candidate_read(
        &mut self,
        now: Time,
        began: Time,
        check: &CandidateCheck,
        reading: CandidateReading<'_>,
    ) -> Result<(bool, Vec<Todo>), Fault> {
        let name = &check.account;
        self.keep_usage_change(name, true, |driver| {
            let usage = driver.take_usage(now, name, reading.reports, Some((began, &reading.found)))?;
            let mut changed = usage.accounts;
            changed |= driver.looked(now, name, &reading.found, None);
            changed |= driver.usage_not_read(name, reading.not_read);
            let found = driver.provider_result(name, reading.found);
            let todos = driver.tick_candidate_in_scope(now, began, check, found, usage.dispatch)?;
            Ok((changed, todos))
        })
    }

    fn tick_candidate_in_scope(
        &mut self,
        now: Time,
        began: Time,
        check: &CandidateCheck,
        found: Found,
        state_changed: bool,
    ) -> Result<Vec<Todo>, Fault> {
        if let Some(fault) = &self.fault {
            return Err(fault.clone());
        }
        let expired = self.advance_usage(now);
        let account = check.account.as_str();
        if let CheckPurpose::Taken(taken) = &check.purpose
            && self.accounts.in_use() == Some(account)
            && self
                .usage
                .of(account)
                .is_some_and(|usage| usage.recheck_after_take == Some(*taken))
            && began >= *taken
        {
            // A round that failed after this check began leaves it passed over ([`Driver::tick`]), so it is asked for
            // again, as of now: the runtime takes a check to have begun at the time it was asked for.
            let passed_over = self.agents_wait().is_some_and(|outage| began < outage.met);
            self.usage.set_recheck(account, passed_over.then_some(now));
            let result = Check {
                under: Some(account.to_string()),
                began,
                found,
            };
            return self.tick_in_scope(now, Some(result), None);
        }
        if self.accounts.in_use() == Some(account) || !self.accounts.is_held(account) {
            return if state_changed || expired {
                self.dispatch_after_usage(now)
            } else {
                Ok(Vec::new())
            };
        }
        let key = Some(account.to_string());
        let changed = match &check.purpose {
            CheckPurpose::Taken(_) => false,
            CheckPurpose::Pinned(since) => {
                if self
                    .pinned_wait(account)
                    .is_some_and(|outage| began >= outage.met && outage.began == *since)
                {
                    let before = self.checked.get(&key).filter(|(of, _)| *of == *since);
                    // default: the first check under a pinned account counts as one.
                    let taken = before.map_or(1, |(_, checked)| checked.taken + 1);
                    if found == Found::Well {
                        self.found_well(key.clone(), began);
                    }
                    let account = key.clone();
                    self.checked.insert(
                        key,
                        (
                            *since,
                            Checked {
                                taken,
                                at: now,
                                found,
                                account,
                            },
                        ),
                    );
                    true
                } else {
                    false
                }
            }
            CheckPurpose::Move(origin) => {
                if !self
                    .move_wait(self.agents_wait().as_ref())
                    .is_some_and(|wait| &wait.origin == origin)
                    || began < origin.began
                {
                    false
                } else {
                    if self.move_origin.as_ref() != Some(origin) {
                        self.move_checked.clear();
                        self.move_origin = Some(origin.clone());
                    }
                    // default: the first check under this candidate in the move counts as one.
                    let taken = self.move_checked.get(&key).map_or(1, |(_, checked)| checked.taken + 1);
                    let pinned_wait = self.pinned_wait(account).is_some_and(|wait| began >= wait.met);
                    let well = found == Found::Well && self.found_well(key.clone(), began);
                    self.move_checked.insert(
                        key.clone(),
                        (
                            origin.began,
                            Checked {
                                taken,
                                at: now,
                                found,
                                account: key,
                            },
                        ),
                    );
                    match self.move_if_due(now) {
                        Ok(moved) => moved || (well && pinned_wait),
                        Err(fault) => {
                            self.stop(fault.clone(), false);
                            return Err(fault);
                        }
                    }
                }
            }
        };
        if !changed && !expired && !state_changed {
            return Ok(Vec::new());
        }
        self.dispatch_after_usage(now)
    }

    fn dispatch_after_usage(&mut self, now: Time) -> Result<Vec<Todo>, Fault> {
        let todos = self.look(now).inspect_err(|fault| {
            self.stop(fault.clone(), true);
        })?;
        self.filled(now, todos)
    }

    /// The keep-warm pings due at `now` and not under way, each given once: of every work that has not ended, whoever
    /// holds it, and none while the wait every work shares holds the agents' rounds, whose pings would fail as their
    /// rounds do ([`warm`]). They are taken from the sessions each work keeps warm ([`Held::warm`]), which are as the
    /// work stands: the look at every work just before ([`Driver::tick`]) records each new session a line is to begin.
    fn pings(&mut self, now: Time) -> Vec<Todo> {
        if self.policy.is_none() {
            return Vec::new();
        }
        // The stop of the engine holds no ping: the waits hold it as they hold a round.
        let waits = self.waits();
        let mut todos = Vec::new();
        for (number, held) in self.works.unsettled_numbered() {
            if held.standing != Standing::Going || waits.of(held.pin()).holds_agents() {
                continue;
            }
            for kept in warm::as_of(
                &held.warm,
                self.keep_warm,
                &self.accounts,
                held.item.account.as_ref().map(|pin| pin.account.as_str()),
                now,
            )
            .filter(|kept| kept.at <= now)
            {
                if self.pinging.contains(&(*number, kept.due.line.clone())) {
                    continue;
                }
                todos.push(held.todo(Effect::Ping {
                    line: kept.due.line.clone(),
                    session: kept.due.session,
                }));
            }
        }
        for todo in &todos {
            if let Effect::Ping { line, .. } = &todo.effect {
                self.pinging.insert((todo.work, line.clone()));
            }
        }
        todos
    }

    /// When the soonest gathering of a work going on will be long enough ([`Held::gathered`]), after the time the driver
    /// was last told: the driver is woken then, looks at every work, and the engine records the finding of that work and
    /// runs its cell. One at or before that time was looked at then, and is taken at the work's next step; it is passed
    /// over here, so that it neither holds back the other wakes nor wakes the driver again and again.
    fn next_gathered(&self) -> Option<Time> {
        (self.works.unsettled())
            .filter(|held| held.standing == Standing::Going)
            .filter_map(|held| held.gathered)
            .filter(|at| self.ticked.is_none_or(|ticked| *at > ticked))
            .min()
    }

    /// When the next keep-warm ping not under way is due, of every work that has not ended, as of the time the driver
    /// was last told: a ping due then and not given waits for no later time than the next moment, and one whose
    /// session's cache will have let it go by then is due at no time, so that the driver is never woken for a ping it
    /// will not give. It is taken from the sessions each work keeps warm as its records say ([`Held::warm`]), and goes
    /// through no work's sessions again.
    fn next_ping(&self) -> Option<Time> {
        self.policy.as_ref()?;
        // default: with no time told yet, Time(0) only makes the wake ask for a time already past, so the driver is
        // told the real time at once.
        let now = self.ticked.unwrap_or(Time(0));
        let soonest = Time(now.0.saturating_add(1));
        (self.works.unsettled_numbered())
            .filter(|(_, held)| {
                held.standing == Standing::Going
                    && self
                        .accounts
                        .of_item(held.pin())
                        .is_none_or(|account| self.ceilings.hold(account).is_none())
            })
            .flat_map(|(number, held)| {
                (warm::as_of(
                    &held.warm,
                    self.keep_warm,
                    &self.accounts,
                    held.item.account.as_ref().map(|pin| pin.account.as_str()),
                    now,
                ))
                .filter(|kept| !self.pinging.contains(&(*number, kept.due.line.clone())))
                .map(|kept| (kept.at.max(soonest), kept.life))
                .filter(|(at, life)| at < life)
                .map(|(at, _)| at)
            })
            .min()
    }

    /// The rounds a work is stepped with held back: those the wait every work shares holds, and, for each line of the
    /// work whose session a keep-warm ping is under way for, those of its cells, so that the line's next round begins
    /// once the ping has ended, after whatever the ping did to the session, and is filled as it then stands. The
    /// rounds of the work's other lines begin as they would without the ping.
    pub fn gate_of(&self, work: WorkNumber) -> Hold {
        self.hold_with(work, &self.holding())
    }

    /// The rounds a work is stepped with held back ([`Driver::gate_of`]), the waits and the stop of the engine holding
    /// what `holding` says.
    fn hold_with(&self, work: WorkNumber, holding: &Holding) -> Hold {
        Hold {
            gate: if self.stop_queue.contains(&work) {
                self.gate().and(Gate::Agents)
            } else {
                holding.of(self.works.get(&work).and_then(Brief::pin))
            },
            lines: (self.pinging.iter())
                .filter(|(w, _)| *w == work)
                .map(|(_, line)| line.clone())
                .collect(),
        }
    }

    /// Which rounds the waits hold as they stand: the wait every work shares, and, for each account an item is pinned
    /// to that is not the one in use, the wait of that account, each worked out once, whatever the number of the items
    /// pinned to it.
    fn waits(&self) -> Holding {
        let host = self.host_outage();
        Holding {
            shared: self.gate(),
            pinned: (self.pinned_accounts().into_iter())
                .map(|account| {
                    let wait = self.pinned_wait(account);
                    let gate = gate_of_waits(wait.as_ref(), host.as_ref());
                    (account.to_string(), self.gate_at_usage_limit(gate, Some(account)))
                })
                .collect(),
        }
    }

    /// Which rounds may begin now, as the waits and the stop of the engine say: while a stop stands, none.
    fn holding(&self) -> Holding {
        match self.stopping() {
            Some(_) => Holding {
                shared: Gate::Every,
                pinned: BTreeMap::new(),
            },
            None => self.waits(),
        }
    }

    /// Whether a wait every work shares holds rounds now.
    pub fn holds(&self) -> bool {
        self.gate() != Gate::Open
    }

    /// Which rounds may begin now, as the waits every work shares say: the agents' wait holds the agents' rounds until
    /// a check of the outside finds it well, and the acts' wait the acts' until a look at their host reaches it.
    pub fn gate(&self) -> Gate {
        let gate = gate_of_waits(self.agents_wait().as_ref(), self.host_outage().as_ref());
        self.gate_at_usage_limit(gate, self.accounts.in_use())
    }

    fn gate_at_usage_limit(&self, gate: Gate, account: Option<&str>) -> Gate {
        if account
            .is_some_and(|account| self.ceilings.hold(account).is_some() || self.reported_limit(account).is_some())
        {
            gate.and(Gate::Agents)
        } else {
            gate
        }
    }

    /// Looks at every work that has not ended, in the order of their numbers, each with the gate as it is then and
    /// given no slot, so that the free slots go to the works in the engine's order once all have been looked at. Where
    /// a wait every work shares lets one round go first, the work whose round met it first is looked at first.
    ///
    /// The gate is worked out once, and again after each work that changed as it was looked at: the waits every work
    /// shares are worked out from the rounds of every work, which a look changes only in the work it changes, and from
    /// nothing else a look changes. So a look at many works that change nothing works them out once, not once a work.
    fn look(&mut self, now: Time) -> Result<Vec<Todo>, Fault> {
        self.advance_usage(now);
        let mut todos = Vec::new();
        let first = first_turns(self.agents_wait().as_ref(), self.host_outage().as_ref());
        let mut numbers: Vec<WorkNumber> = (self.works.unsettled_numbered())
            .filter(|(_, held)| held.standing == Standing::Going)
            .map(|(number, _)| *number)
            .collect();
        numbers.sort_by_key(|number| (!first.contains(number), *number));
        let mut holding = self.holding();
        for number in numbers {
            if self.step_with(
                now,
                number,
                (Source::Look, Event::Look, Vec::new(), None),
                false,
                &holding,
                &mut todos,
            )? {
                holding = self.holding();
            }
        }
        Ok(todos)
    }

    /// Gives one thing that happened to a work that has not ended to the engine's loop, with the gate as it is now, in
    /// the room the engine leaves it: where `slot` says a slot may be given at all, the work keeps the one it holds.
    fn step_one(
        &mut self,
        now: Time,
        number: WorkNumber,
        (from, event): (Source, Event),
        slot: bool,
        todos: &mut Vec<Todo>,
    ) -> Result<(), Fault> {
        self.step_one_by(now, number, (from, event), slot, None, todos)
    }

    /// Gives one thing that happened to a work to the engine's loop as [`Driver::step_one`] does, which a person did
    /// where `acted` says so: the work keeps who did it with the thing.
    fn step_one_by(
        &mut self,
        now: Time,
        number: WorkNumber,
        (from, event): (Source, Event),
        slot: bool,
        acted: Option<&Acted>,
        todos: &mut Vec<Todo>,
    ) -> Result<(), Fault> {
        let holding = self.holding();
        self.step_with(now, number, (from, event, Vec::new(), acted), slot, &holding, todos)
            .map(|_| ())
    }

    /// Gives one thing that happened to a work that has not ended to the engine's loop, as [`Driver::step_one`] does,
    /// the waits every work shares and the stop of the engine holding those `holding` says; `acted` says who did it
    /// where a person did. Gives whether the work changed as the driver holds it.
    fn step_with(
        &mut self,
        now: Time,
        number: WorkNumber,
        (from, event, following, acted): (Source, Event, Vec<Event>, Option<&Acted>),
        slot: bool,
        holding: &Holding,
        todos: &mut Vec<Todo>,
    ) -> Result<bool, Fault> {
        // A settled work takes nothing here.
        if !self.works.is_unsettled(&number) {
            return Ok(false);
        }
        let (room, gate) = (self.room(Some(number), slot, now), self.hold_with(number, holding));
        let Some(change) = self
            .works
            .get_mut(&number)
            .filter(|change| change.held.standing == Standing::Going)
        else {
            return Ok(false);
        };
        let held = &mut *change.held;
        let leave = (room, gate.clone());
        let paused = match step_following(
            self.store.as_mut(),
            held,
            self.policy.as_ref(),
            now,
            (event, following),
            (room, gate),
            acted,
        ) {
            Ok((effects, changed)) => {
                todos.extend(effects.into_iter().map(|effect| held.todo(effect)));
                return Ok(changed);
            }
            Err(StepFailed::Store(fault)) => return Err(Fault::Store(fault)),
            // What the work refuses pauses it, and nothing else: every other work goes on.
            Err(StepFailed::Refused(refused)) => pause_refused_in(
                self.store.as_mut(),
                held,
                self.policy.as_ref(),
                now,
                &from,
                &refused,
                leave,
            ),
            Err(StepFailed::Unsaved(fault)) => {
                pause_unsaved_in(self.store.as_mut(), held, self.policy.as_ref(), now, &fault, leave)
            }
        };
        todos.extend(paused.map_err(Fault::Store)?);
        Ok(true)
    }

    /// Takes that the watch of the main branch of the project of this name could not read its head, for this reason,
    /// at the time the caller's clock gives. It holds back no work and writes nothing: the block of main keeps the
    /// last head that was read. The time it has not been read since is that of the first look of the run of looks that
    /// could not, and the reason is the latest's.
    pub fn main_unreadable(&mut self, now: Time, project: &str, why: &str) {
        // default: an unreadable head of main keeps the time of its first look, and the first look is now.
        let since = self.unreadable_main.get(project).map_or(now, |(since, _)| *since);
        self.unreadable_main
            .insert(project.to_string(), (since, why.to_string()));
    }

    /// Each project whose main's head its watch could not read at its latest look, in the order of their names.
    pub fn unreadable_main(&self) -> Vec<UnreadableMain> {
        let mut unreadable: Vec<UnreadableMain> = (self.unreadable_main.iter())
            .map(|(project, (since, why))| UnreadableMain {
                project: project.clone(),
                since: *since,
                why: why.clone(),
            })
            .collect();
        // A head the watch read, whose words in a work cannot be read back, is as unknown to whoever asks.
        for lost in self.lost_heads() {
            if unreadable.iter().all(|said| said.project != lost.project) {
                unreadable.push(lost);
            }
        }
        unreadable.sort_by(|one, other| one.project.cmp(&other.project));
        unreadable
    }

    /// Takes what the watch of the main branch of the project of this name read of its first-parent commits at the
    /// time the caller's clock gives, or why it could not ([`main_line::Line::after`]): it holds back no work and
    /// writes nothing.
    pub fn main_line(&mut self, now: Time, project: &str, read: Result<Option<main_line::Read>, String>) {
        let line = main_line::Line::after(self.main_lines.get(project), now, read);
        self.main_lines.insert(project.to_string(), line);
    }

    /// What the watch of each project's main last said of its first-parent commits, by the project's name.
    pub fn main_lines(&self) -> &BTreeMap<String, main_line::Line> {
        &self.main_lines
    }

    /// Takes what a source outside the works says now of the project of this name, such as the head of its main branch,
    /// at the time the caller's clock gives: it is written into the block of that source of each work of an item of
    /// that project that has not ended, where the block does not say it already, as a change of its meaning; and gives
    /// what is to be done. A work of another project's item, or of an item of none, is written nothing, nor is a work
    /// whose flow has no block of the source; [`DEPENDENCIES`], [`RUNNING`], [`START`], [`lot::LOT`], [`flow::MERGE_FIRST`], [`SESSION`] and
    /// [`ANSWERING`] and [`entries::OWNER_WAITS`] are written by the driver alone. Fails only where the driver is
    /// stopped, or stops on it.
    pub fn outside(&mut self, now: Time, project: &str, source: &str, content: &str) -> Result<Vec<Todo>, Fault> {
        let scoped = self.open_watch(None)?;
        let done = self.outside_in_scope(now, project, source, content);
        self.close_watch_of_fault(scoped, done)
    }

    /// [`Driver::outside`], within the scope of the store its call opened ([`Driver::open_watch`]).
    fn outside_in_scope(&mut self, now: Time, project: &str, source: &str, content: &str) -> Result<Vec<Todo>, Fault> {
        if let Some(fault) = &self.fault {
            return Err(fault.clone());
        }
        if source == DEPENDENCIES
            || source == "reach_declaration"
            || source == RUNNING
            || source == START
            || matches!(
                source,
                "queue" | "withdrawn" | "reservation" | "whole" | "departures" | "merge_mode"
            )
            || source == lot::LOT
            || source == ahead::AHEAD
            || source == precheck::PRECHECK
            || source == flow::MERGE_FIRST
            || source == SESSION
            || source == ANSWERING
            || source == entries::OWNER_WAITS
        {
            return Ok(Vec::new());
        }
        // A head said is a head read: what it could not be is over.
        let was_unreadable = source == MAIN && self.unreadable_main.remove(project).is_some();
        let newly_read = source == MAIN && self.read_main(project, content);
        let mut todos = Vec::new();
        let said = |_: &flow::Block| content.to_string();
        let grown = self.works.growth();
        match self.write_outside(now, (project, source), Writing::Now, &said, BTreeMap::new(), &mut todos) {
            // The head of main is read again and again. One that says what is held, after it could be read, changes
            // nothing, so no work is asked whether it can begin a round.
            Ok(_)
                if source == MAIN
                    && !was_unreadable
                    && !newly_read
                    && todos.is_empty()
                    && self.works.growth() == grown =>
            {
                Ok(todos)
            }
            Ok(_) => self.filled(now, todos),
            // What was written before the fault is kept; being said again, it is written nowhere twice.
            Err((fault, written)) => {
                self.stop(fault.clone(), written);
                Err(fault)
            }
        }
    }

    /// Keeps what was read of the project's main; gives whether a check before a turn waited for it: none was held, as
    /// at the start and after a work of the project landed, or the head is another.
    fn read_main(&mut self, project: &str, content: &str) -> bool {
        self.forget_main();
        let before = self.main_read.insert(project.to_string(), content.to_string());
        before.as_deref() != Some(content)
    }

    /// Lets go of what was read of the main of each project a work of which landed since.
    fn forget_main(&mut self) {
        for project in std::mem::take(&mut self.works.landed) {
            self.main_read.remove(&project);
        }
    }

    /// Writes what a source outside the works says of the project of this name into the block of that source of each
    /// work of an item of that project that has not ended and whose flow has one, as `said` says, at the time the
    /// caller's clock gives: each block is written what `content` makes of its definition. Adds what is to be done to
    /// `todos`. A refused or unsaved write pauses that work. A required entry must be kept by every work whose flow
    /// records the source, or the caller rolls back the scope. Gives whether a work was written before any fault.
    fn write_outside(
        &mut self,
        now: Time,
        (project, source): (&str, &str),
        writing: Writing,
        content: &dyn Fn(&flow::Block) -> String,
        mut following: BTreeMap<WorkNumber, Vec<Event>>,
        todos: &mut Vec<Todo>,
    ) -> Result<bool, (Fault, bool)> {
        let mut written = false;
        // Which rounds may begin is worked out as it stood before the first write, and only where something is written.
        let mut holding = None;
        // A head is written into works that have not ended. An entry that must be kept is refused by a receiver that
        // has ended, so every work that keeps a record of entries is gone over for one.
        let numbers: Vec<WorkNumber> = match writing {
            Writing::RequiredEntry => self.works.receivers().collect(),
            Writing::Now | Writing::Entry => self.works.unsettled_numbered().map(|(number, _)| *number).collect(),
        };
        for number in &numbers {
            let Some(held) = self.works.get(number) else {
                continue;
            };
            // default: works of other projects or sources are skipped as documented.
            if held.item.project.as_deref() != Some(project)
                || (held.standing != Standing::Going && writing != Writing::RequiredEntry)
            {
                continue;
            }
            if source == "main" && self.works.going(number).is_some_and(mq::quiet_main) {
                continue;
            }
            let ours = (held.flow.blocks.iter()).find(|(_, b)| b.writers.outside.as_deref() == Some(source));
            let Some((block, declared)) = ours else {
                continue;
            };
            let block = block.clone();
            // An entry is written only into a record of entries.
            if writing != Writing::Now && !held.flow.flow.adds_entries(&block) {
                continue;
            }
            if held.standing != Standing::Going {
                let why = "the receiving work has ended or is held at fault".to_string();
                return Err((Fault::RequiredEntryRefused { work: *number, why }, written));
            }
            let text = content(declared);
            let Some(held) = self.works.going(number) else {
                continue;
            };
            if writing == Writing::Now {
                let current = decide::latest_version(&held.work.records, &block, None);
                if version_says(&held.work, &block, current, &text) {
                    continue;
                }
            }
            // The turn is the work's as the works written before it left it, so that where several are due to check at
            // once, one begins and the others wait.
            let room = self.room(Some(*number), false, now);
            let holding = holding.get_or_insert_with(|| self.holding());
            let gate = self.hold_with(*number, holding);
            let Some(change) = self.works.get_mut(number) else {
                continue;
            };
            let held = &mut *change.held;
            let from = Source::OutsideWrite { block: block.clone() };
            let required = (writing == Writing::RequiredEntry).then(|| (block.clone(), held.work.tick()));
            let event = Event::Wrote {
                block,
                by: Outsider::Outside,
                content: text,
                matters: true,
                value: None,
            };
            let leave = (room, gate.clone());
            // default: most works written take nothing with the write.
            let following = following.remove(number).unwrap_or_default();
            let paused = match step_following(
                self.store.as_mut(),
                held,
                self.policy.as_ref(),
                now,
                (event, following),
                (room, gate),
                None,
            ) {
                Ok((effects, _)) => {
                    // A step can hold a work at fault in memory and give no effects without saving the write.
                    if required.is_some_and(|entry| !held.work.contents.contains_key(&entry)) {
                        let why = "the step kept no entry".to_string();
                        return Err((Fault::RequiredEntryRefused { work: *number, why }, written));
                    }
                    written = true;
                    todos.extend(effects.into_iter().map(|effect| held.todo(effect)));
                    continue;
                }
                Err(StepFailed::Unsaved(fault)) if writing == Writing::RequiredEntry => {
                    let why = format!("the store did not take the entry: {fault}");
                    return Err((Fault::RequiredEntryRefused { work: *number, why }, written));
                }
                Err(StepFailed::Refused(refused)) if writing == Writing::RequiredEntry => {
                    let why = refused::clause(&held.flow.waits, &refused);
                    return Err((Fault::RequiredEntryRefused { work: *number, why }, written));
                }
                Err(StepFailed::Store(fault)) => Err(fault),
                Err(StepFailed::Refused(refused)) => pause_refused_in(
                    self.store.as_mut(),
                    held,
                    self.policy.as_ref(),
                    now,
                    &from,
                    &refused,
                    leave,
                ),
                Err(StepFailed::Unsaved(fault)) => {
                    pause_unsaved_in(self.store.as_mut(), held, self.policy.as_ref(), now, &fault, leave)
                }
            };
            match paused {
                Ok(more) => {
                    written = true;
                    todos.extend(more);
                }
                Err(fault) => return Err((Fault::Store(fault), written)),
            }
        }
        Ok(written)
    }

    /// Pauses the work that refused what a carrier gave of what it carried out, as the engine, saying from where it
    /// came and why it was refused, in the words beside the flow, and gives what is to be done. Where the work has
    /// ended, or a round of it is being stopped, there is no pause to say it, and the engine adds an observation of its
    /// own project instead, which says it: of the project `engine_project` names, reported by the work's project. A
    /// work already paused, or held at fault, is left as it is. Fails only where the driver is stopped, or stops on it,
    /// as the store fails.
    pub fn pause_refused(
        &mut self,
        now: Time,
        work: WorkNumber,
        from: &Source,
        refused: &Refused,
        engine_project: &str,
    ) -> Result<Paused, Fault> {
        self.pausing(now, work, engine_project, Cause::Refused(from, refused))
    }

    /// Pauses the work that lacks what the engine handed out for it, as [`Driver::pause_refused`] does, saying what and
    /// why.
    pub fn pause_stray(
        &mut self,
        now: Time,
        work: WorkNumber,
        todo: &Effect,
        lacks: &Lacks,
        engine_project: &str,
    ) -> Result<Paused, Fault> {
        self.pausing(now, work, engine_project, Cause::Stray(todo, lacks))
    }

    /// Pauses the work whose save the store did not take as the engine held it, with the reason the store gave, as
    /// [`Driver::pause_refused`] does: where the work has ended, the engine adds an observation instead, which says it.
    /// What was asked of the work was not kept, and the work is as the store keeps it.
    pub fn pause_unsaved(
        &mut self,
        now: Time,
        work: WorkNumber,
        fault: &store::Fault,
        engine_project: &str,
    ) -> Result<Paused, Fault> {
        self.pausing(now, work, engine_project, Cause::Unsaved(fault))
    }

    /// Pauses the work, or adds the observation that says it, for this cause ([`Driver::pause_refused`]), within a
    /// scope of the store of its own ([`Driver::open_watch`]).
    fn pausing(
        &mut self,
        now: Time,
        work: WorkNumber,
        engine_project: &str,
        cause: Cause<'_>,
    ) -> Result<Paused, Fault> {
        let scoped = self.open_watch(None)?;
        let done = self.pausing_in_scope(now, work, engine_project, cause);
        self.close_watch_of_fault(scoped, done)
    }

    /// [`Driver::pausing`], within the scope of the store its call opened.
    fn pausing_in_scope(
        &mut self,
        now: Time,
        work: WorkNumber,
        engine_project: &str,
        cause: Cause<'_>,
    ) -> Result<Paused, Fault> {
        if let Some(fault) = &self.fault {
            return Err(fault.clone());
        }
        let (room, gate) = (self.room(Some(work), false, now), self.gate_of(work));
        // Only the records of a work that ended can fail to be read. Nothing is written of it, and the observation needs
        // none of them.
        if self.whole(work).is_none() {
            let Some(brief) = self.works.get(&work) else {
                return Ok(Paused::default());
            };
            let said = said_of_ended(&brief.flow.waits, work, false, cause);
            let project = brief.item.project.clone();
            return self.pause_said(now, work, project, said, engine_project);
        }
        let Some(change) = self.works.get_mut(&work) else {
            return Ok(Paused::default());
        };
        let held = &mut *change.held;
        let waits = &held.flow.waits;
        // A work whose round is being stopped is going on as the walk reads it, and takes no pause, as one that has
        // ended takes none ([`decide::stopping`]): what is not taken of it is said by an observation.
        let stopping = decide::stopping(&held.work.records).is_some();
        match held.standing {
            Standing::Going if !stopping => {
                let why = match cause {
                    Cause::Refused(from, refused) => refused::refused_reason(waits, from, refused),
                    Cause::Stray(todo, lacks) => Some(refused::stray_reason(waits, todo, lacks)),
                    Cause::Unsaved(fault) => Some(refused::unsaved_reason(waits, &fault.to_string())),
                };
                let Some(why) = why else {
                    return Ok(Paused::default());
                };
                let todos = match pause_in(self.store.as_mut(), held, self.policy.as_ref(), now, why, (room, gate)) {
                    Ok(todos) => todos,
                    Err(fault) => {
                        drop(change);
                        let fault = Fault::Store(fault);
                        self.stop(fault.clone(), true);
                        return Err(fault);
                    }
                };
                drop(change);
                let todos = self.filled(now, todos)?;
                Ok(Paused { todos, observed: false })
            }
            Standing::Going | Standing::Ended(_) => {
                let said = said_of_ended(waits, work, stopping, cause);
                let project = held.item.project.clone();
                drop(change);
                self.pause_said(now, work, project, said, engine_project)
            }
            Standing::AtFault(_) => Ok(Paused::default()),
        }
    }

    /// The answer to a cause of a pause of a work that takes none: the observation that says it, where there is one.
    fn pause_said(
        &mut self,
        now: Time,
        work: WorkNumber,
        project: Option<String>,
        said: Option<(String, String)>,
        engine_project: &str,
    ) -> Result<Paused, Fault> {
        let Some(said) = said else {
            return Ok(Paused::default());
        };
        self.add_observed(now, work, project, said, engine_project)?;
        Ok(Paused {
            todos: Vec::new(),
            observed: true,
        })
    }

    /// Reports an engine observation of an act that can finish despite the reported problem.
    pub fn note_work_observation(
        &mut self,
        now: Time,
        work: WorkNumber,
        words: (String, String),
        engine_project: &str,
        once: bool,
    ) -> Result<(), Fault> {
        // The loop is the sole writer of work observations. A sender can stop before it hears the answer.
        if once && self.store.has_work_observation(work, &words.1).map_err(Fault::Store)? {
            return Ok(());
        }
        let item_project = self.works.get(&work).and_then(|held| held.item.project.clone());
        self.add_observed(now, work, item_project, words, engine_project)
    }

    /// Adds the observation of the engine's own project for this work, with this title and text, reported by the
    /// project of the work's item. Where the store fails, the driver stops.
    fn add_observed(
        &mut self,
        now: Time,
        work: WorkNumber,
        item_project: Option<String>,
        (title, text): (String, String),
        engine_project: &str,
    ) -> Result<(), Fault> {
        // An item kept before items had projects names none.
        // default: no other project is known to have reported it, and the engine's own, which it is of, says no more
        // than is known.
        let reported_by = item_project.unwrap_or_else(|| engine_project.to_string());
        let new = NewObservation {
            text,
            title: Some(title),
            tags: Vec::new(),
            project: engine_project.to_string(),
            reported_by,
            engine_work: Some(work),
        };
        match self.store.add_observation(&new, now) {
            Ok(number) => {
                self.engine_observed(&new, number);
                Ok(())
            }
            Err(fault) => {
                let fault = Fault::Store(fault);
                self.stop(fault.clone(), true);
                Err(fault)
            }
        }
    }

    /// Adds an observation of the engine's own project for each work whose history it could not read as it started.
    /// Gives whether it added any. Each is added once: the engine reads the records again only as it starts.
    pub fn note_unreadable(&mut self, now: Time, engine_project: &str) -> Result<bool, Fault> {
        let unreadable = std::mem::take(&mut self.unreadable);
        let mut noted = false;
        for (work, refused) in unreadable {
            let Some(held) = self.works.get(&work) else {
                continue;
            };
            let waits = &held.flow.waits;
            let said = if matches!(held.standing, Standing::Ended(_)) {
                let Some(said) =
                    refused::observed(waits, work, refused::state_said(waits, false), &Source::Start, &refused)
                else {
                    continue;
                };
                said
            } else {
                refused::held_observed(waits, work, &Source::Start, &refused)
            };
            let project = held.item.project.clone();
            self.add_observed(now, work, project, said, engine_project)?;
            noted = true;
        }
        Ok(noted)
    }

    /// Takes what a wait of the work says of a machine now ([`load::Seen`]), and then takes the machines as they stand
    /// ([`Driver::note_machines`]). Gives how many observations it added.
    pub fn machine_seen(
        &mut self,
        now: Time,
        engine_project: &str,
        work: WorkNumber,
        machine: &str,
        seen: load::Seen,
    ) -> Result<usize, Fault> {
        // A turn that ended is kept with the work and the machine it was asked for, before it is a part of the history the
        // machine's load is judged by; a turn taken is kept as it is taken, so that a stop does not lose it.
        let kept = match &seen {
            load::Seen::Held(hold) => self.store.keep_machine_hold(hold),
            load::Seen::Taken(turn) => self.store.keep_turn_taken(turn),
            _ => Ok(()),
        };
        if let Err(fault) = kept {
            let fault = Fault::Store(fault);
            self.stop(fault.clone(), true);
            return Err(fault);
        }
        self.loads.seen(now, machine, work, seen);
        self.note_machines(now, engine_project)
    }

    /// Takes the stretches in which measurements hold a machine or wait for its turn as they stand, and says, in one
    /// observation of the engine's own project for each machine and kind, a machine whose load is past the line of its
    /// own history ([`load`]): runs that wait for a runner longer than the machine's worst waits of earlier hours, and measurements
    /// that hold it longer than its earlier stretches; and a job a measurement saw beside it on a machine only the
    /// engine dispatches to. A machine is judged once in half a minute, a job beside a measurement is said when it is
    /// seen, and no observation is added of a machine and kind whose latest is not handled. A machine whose runners a
    /// listing could not read in full is said too ([`Driver::say_unread_runners`]). Gives how many it added.
    pub fn note_machines(&mut self, now: Time, engine_project: &str) -> Result<usize, Fault> {
        if let Some(fault) = &self.fault {
            return Err(fault.clone());
        }
        // Who waits for the turn on each machine, since when, among the waits that are under way.
        let mut waiting: BTreeMap<String, Vec<(Time, WorkNumber)>> = BTreeMap::new();
        for ((work, under), along) in &self.along {
            let Along::WaitsForMachine { machine, since, .. } = along else {
                continue;
            };
            if (self.works.going(work)).is_some_and(|held| under.under_way(&held.work.records)) {
                waiting.entry(machine.clone()).or_default().push((Time(*since), *work));
            }
        }
        let machines: BTreeSet<String> = waiting.keys().cloned().collect();
        self.loads.stretches(now, &machines);
        let mut added = 0;
        // Each machine a run under way waits for a runner of, with how long each has waited, the longest first.
        let mut queues: BTreeMap<String, Vec<(WorkNumber, u64)>> = BTreeMap::new();
        for ((work, under), (machine, since)) in &self.queued {
            if (self.works.going(work)).is_some_and(|held| under.under_way(&held.work.records)) {
                queues
                    .entry(machine.clone())
                    .or_default()
                    .push((*work, now.0.saturating_sub(since.0)));
            }
        }
        for (machine, mut waits) in queues {
            waits.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
            // A machine is in `queues` for a run that waits for it, so there is a longest wait; none is no queue.
            let Some(&(_, longest)) = waits.first() else {
                continue;
            };
            if !self.loads.due(now, &format!("queue/{machine}")) {
                continue;
            }
            let history = self.readings().worst_waits(&machine);
            // Too young a history says nothing of the wait, and a wait within the line says none: neither is said.
            let load::Judgment::Past(line) = load::queue_past(longest, &history) else {
                continue;
            };
            let Some(words) = self.observed_words(None) else {
                continue;
            };
            let queue = load::Queue {
                machine: machine.clone(),
                waiting: waits,
                line: line as u64,
                cause: self.queue_cause(&words, now, &machine),
            };
            let Some(said) = load::say_queue(&words, now, self.loads.runners_of(&machine), &queue) else {
                continue;
            };
            added += self.say_load(now, engine_project, &machine, "queue", said)?;
        }
        let stretching: Vec<(String, Time)> = (machines.iter().cloned())
            .chain(self.loads.holders_machines())
            .collect::<BTreeSet<String>>()
            .into_iter()
            .filter_map(|machine| self.loads.stretch_of(&machine).map(|began| (machine, began)))
            .collect();
        for (machine, began) in stretching {
            if !self.loads.due(now, &format!("hold/{machine}")) {
                continue;
            }
            let history = self.loads.hold_history(&machine);
            let load::Judgment::Past(line) = load::over_line(now.0.saturating_sub(began.0), &history) else {
                continue;
            };
            let holding: Vec<(WorkNumber, Time, String)> = (self.loads.holders_of(&machine).into_iter())
                .map(|(work, since, name)| (work, since, name.to_string()))
                .collect();
            // default: a machine no measurement waits for the turn on has no one waiting for it, which is none to list.
            let mut behind: Vec<(Time, WorkNumber)> = (waiting.get(&machine).cloned().unwrap_or_default())
                .into_iter()
                .filter(|(_, work)| !holding.iter().any(|(holder, _, _)| holder == work))
                .collect();
            behind.sort();
            let hold = load::Hold {
                machine: machine.clone(),
                began,
                holding,
                waiting: behind.into_iter().map(|(_, work)| work).collect(),
                behind: self.loads.behind_of(&machine),
                line: line as u64,
            };
            let Some(words) = self.observed_words(None) else {
                continue;
            };
            let said = load::say_hold(&words, now, self.loads.runners_of(&machine), &hold);
            added += self.say_load(now, engine_project, &machine, "hold", said)?;
        }
        // What measurements saw beside them is said when it is seen, not judged by a history: the engine dispatches
        // every job on such a machine and holds it for the measurement alone, so a busy runner that is none of the
        // measurement's has no cause the engine knows.
        let mut said_beside: BTreeSet<String> = BTreeSet::new();
        for (machine, at, runners, listed) in self.loads.take_beside() {
            if !said_beside.insert(machine.clone()) {
                continue;
            }
            let holding: Vec<(WorkNumber, Time, String)> = (self.loads.holders_of(&machine).into_iter())
                .map(|(work, since, name)| (work, since, name.to_string()))
                .collect();
            let Some(words) = self.observed_words(None) else {
                continue;
            };
            let beside = load::Beside {
                machine: machine.clone(),
                holding,
                runners,
            };
            let said = load::say_beside(&words, now, (at, listed), &beside);
            added += self.say_load(now, engine_project, &machine, "beside", said)?;
        }
        // A machine whose runners a listing could not read in full is said whether or not a run waits for it, since a run
        // that goes to another machine for it waits for none. The store tells what is new to say of it.
        for machine in self.loads.unreadable_machines() {
            if !self.loads.due(now, &format!("runners/{machine}")) {
                continue;
            }
            let unreadable = self.loads.unreadable_of(&machine);
            let Some(words) = self.observed_words(None) else {
                continue;
            };
            let said = load::say_runners(&words, &machine, &unreadable);
            added += self.say_unreadable_runners(now, engine_project, &machine, &unreadable, said)?;
        }
        Ok(added)
    }

    /// Adds the observation, of the engine's own project, that lists of a machine's runners could not be read, unless the
    /// latest of the machine is not handled yet or names every list that could not be read. Gives how many it added.
    /// Where the store fails, the driver stops.
    fn say_unreadable_runners(
        &mut self,
        now: Time,
        engine_project: &str,
        machine: &str,
        unreadable: &[load::UnreadableLayer],
        (title, text): (String, String),
    ) -> Result<usize, Fault> {
        let new = NewObservation {
            text,
            title: Some(title),
            tags: Vec::new(),
            project: engine_project.to_string(),
            reported_by: engine_project.to_string(),
            engine_work: None,
        };
        let layers: Vec<store::RunnerLayer> = unreadable.iter().map(|unreadable| unreadable.layer.clone()).collect();
        match self
            .store
            .add_unreadable_runners_observation(&new, now, machine, &layers)
        {
            Ok(added) => Ok(usize::from(added.is_some())),
            Err(fault) => {
                let fault = Fault::Store(fault);
                self.stop(fault.clone(), true);
                Err(fault)
            }
        }
    }

    /// Adds the observation, of the engine's own project, that a machine's load is past its line, of this kind, unless the
    /// latest of the machine and kind is not handled yet. Gives how many it added. Where the store fails, the driver
    /// stops.
    fn say_load(
        &mut self,
        now: Time,
        engine_project: &str,
        machine: &str,
        kind: &str,
        (title, text): (String, String),
    ) -> Result<usize, Fault> {
        let new = NewObservation {
            text,
            title: Some(title),
            tags: Vec::new(),
            project: engine_project.to_string(),
            reported_by: engine_project.to_string(),
            engine_work: None,
        };
        match self.store.add_load_observation(&new, now, machine, kind) {
            Ok(added) => {
                if let Some(number) = added {
                    self.engine_observed(&new, number);
                }
                Ok(usize::from(added.is_some()))
            }
            Err(fault) => {
                let fault = Fault::Store(fault);
                self.stop(fault.clone(), true);
                Err(fault)
            }
        }
    }

    /// The looped sessions of the work's lines ([`sessions::looped`]) not yet said in this process.
    pub fn looped(&self, work: WorkNumber) -> Vec<sessions::Looped> {
        let Some(held) = self.whole(work) else {
            return Vec::new();
        };
        let mut found = sessions::looped(&held.flow, &held.work, &held.tally);
        found.retain(|looped| {
            (self.loops_said.get(&(work, looped.line.clone()))).is_none_or(|&said| said < looped.session)
        });
        found
    }

    /// Says the looped session in an observation of the engine's own project reported by the project of the work's
    /// item, with the system prompt the looped session began with in bytes (`system`), where the carrier kept it: once
    /// for each looped session, and not while the latest said of the work and line is not handled. Once noted, said or
    /// not, it is not looked at again in this process, and the store keeps that it was said where the engine starts
    /// again. Gives how many it said. Where the store fails, the driver stops.
    pub fn note_looped(
        &mut self,
        now: Time,
        engine_project: &str,
        work: WorkNumber,
        looped: &sessions::Looped,
        system: Option<usize>,
    ) -> Result<usize, Fault> {
        self.loops_said.insert((work, looped.line.clone()), looped.session);
        let Some(held) = self.works.get(&work) else {
            return Ok(0);
        };
        let words = &held.flow.waits.observed;
        // default: a number not known is said not to be known, in the words for it.
        let known = |n: Option<u64>| n.map_or_else(|| words.unknown_number.clone(), |n| n.to_string());
        let (work_said, session, turns, loaded, limit, system) = (
            work.to_string(),
            looped.session.to_string(),
            looped.turns.to_string(),
            known(looped.loaded),
            looped.limit.to_string(),
            // default: a size past what a `u64` holds is no system prompt's, and is said not to be known.
            known(system.and_then(|bytes| u64::try_from(bytes).ok())),
        );
        let slots = [
            ("work", work_said.as_str()),
            ("line", looped.line.as_str()),
            ("session", session.as_str()),
            ("turns", turns.as_str()),
            ("loaded", loaded.as_str()),
            ("limit", limit.as_str()),
            ("system", system.as_str()),
        ];
        let (title, text) = (
            flow::agents::fill(&words.looped_title, &slots),
            flow::agents::fill(&words.looped_text, &slots),
        );
        // An item kept before items had projects names none.
        // default: no other project is known to have reported it, and the engine's own, which it is of, says no more
        // than is known.
        let reported_by = (held.item.project.clone()).unwrap_or_else(|| engine_project.to_string());
        let new = NewObservation {
            text,
            title: Some(title),
            tags: Vec::new(),
            project: engine_project.to_string(),
            reported_by,
            engine_work: Some(work),
        };
        match (self.store).add_loop_observation(&new, now, work, &looped.line, looped.session) {
            Ok(added) => {
                if let Some(number) = added {
                    self.engine_observed(&new, number);
                }
                Ok(usize::from(added.is_some()))
            }
            Err(fault) => {
                let fault = Fault::Store(fault);
                self.stop(fault.clone(), true);
                Err(fault)
            }
        }
    }

    /// What a machine held in its latest hour, as the words of a queue's observation say it ([`requests::cause`]): the
    /// fast jobs of each project, the jobs of the check's own runs (the full workflows, the run of the checks a project
    /// runs first beside them, the runs of a lot's search and of main's head) and the measurements' turns, worked out
    /// from the works' records and the turns kept now.
    fn queue_cause(&self, words: &flow::agents::ObservedWords, now: Time, machine: &str) -> String {
        let projects = self.works.projects();
        let kept: Vec<(String, Arc<FastRequests>)> = (projects.into_iter())
            .map(|project| {
                let requests = self.fast_requests(project.as_deref());
                // default: a work of no project is named by no project in the words.
                (project.unwrap_or_default(), requests)
            })
            .collect();
        let fast: Vec<(String, Vec<&requests::Request>)> = (kept.iter())
            .map(|(project, kept)| {
                let here = (kept.requests.iter()).filter(|request| request.machine.as_deref() == Some(machine));
                (project.clone(), here.collect())
            })
            .collect();
        let full = self.readings().of_checks(machine);
        requests::cause(words, now, &fast, &full, &self.loads.held_by_hour(machine))
    }

    /// Says, in an observation of the project of the work, that the work's last fast request ran past the line of the
    /// project's earlier requests, and in another that the project's fast jobs took more of the machine it ran on, in the
    /// hour it began in, than the line of its earlier hours there ([`requests`]): each unless what was said of the same
    /// matter before still stands and covers it ([`requests::due`]). A work of no project is said under the engine's own.
    /// Gives how many it said. Where the store fails, the driver stops.
    pub fn note_fast_load(&mut self, now: Time, engine_project: &str, work: WorkNumber) -> Result<usize, Fault> {
        if let Some(fault) = &self.fault {
            return Err(fault.clone());
        }
        let Some(held) = self.whole(work) else {
            return Ok(0);
        };
        let Some(last) = held.work.timed.last() else {
            return Ok(0);
        };
        let reading = &last.reading;
        if !requests::is_request(reading) {
            return Ok(0);
        }
        let asked = requests::asked_of(&held.work, &reading.asking);
        let called = asked.is_some();
        let Some(request) = requests::Request::of(work, reading, asked) else {
            return Ok(0);
        };
        // A request whose jobs name no machine is of none, so it can be said of none.
        let Some(machine) = request.machine.clone() else {
            return Ok(0);
        };
        let project = held.item.project.clone();
        let words = held.flow.waits.observed.clone();
        let kept = self.fast_requests(project.as_deref());
        let judged = requests::judge_arrival(&kept.requests, &request, &machine);
        if judged.line.is_none() && judged.hour.is_none() {
            return Ok(0);
        }
        // default: a work of no project is named by no project in the words.
        let named = project.as_deref().unwrap_or_default();
        // default: no other project is known to have asked for it, and the engine's own takes it in.
        let of = project.as_deref().unwrap_or(engine_project);
        let current = request.created / load::HOUR;
        let key = |judged: store::FastValue, checks: String, job: &str| store::FastRequestKey {
            project: of.to_string(),
            machine: machine.clone(),
            judged,
            checks,
            job: job.to_string(),
        };
        let mut said = Vec::new();
        // A request is past its line only where its run time is known and there is an earlier one.
        if let (Some(line), Some(usual), Some(ran), Some((longest, _))) =
            (judged.line, judged.median, request.ran, request.jobs.first())
        {
            let job = requests::counted(longest);
            let checks: Vec<&str> = request.checks.iter().map(String::as_str).collect();
            let key = key(store::FastValue::Request, checks.join(","), job);
            let before = self.fast_said(&key)?;
            let value = store::FastRequestKept {
                millis: ran,
                line: line as u64,
                usual: usual as u64,
                more: false,
                heavier: false,
            };
            let ended = before
                .as_ref()
                .is_some_and(|before| requests::request_ended(before, &judged.here, &request.checks, job, current));
            let due = requests::due(before.as_ref(), &value, ended);
            if due != requests::Due::Stands {
                let again = match &due {
                    requests::Due::Further(again) => Some(again),
                    requests::Due::First | requests::Due::Stands => None,
                };
                let long = requests::LongRequest {
                    project: named,
                    machine: &machine,
                    request: &request,
                    called,
                    ran,
                    line,
                    usual,
                    again,
                };
                let value = requests::left_standing(before.as_ref(), &due, value);
                said.push((key, value, requests::say_request(&words, &long)));
            }
        }
        if let Some(states) = &judged.hour
            && let requests::State::Past(line) = states.took
            && let Some(usual) = states.usual
        {
            let jobs = requests::by_job(&judged.in_hour);
            // An hour has a request, and a request a job.
            if let Some(first) = jobs.first() {
                let key = key(store::FastValue::Hour, String::new(), &first.name);
                let before = self.fast_said(&key)?;
                let value = store::FastRequestKept {
                    millis: states.hour.took,
                    line: line as u64,
                    usual: usual as u64,
                    more: matches!(states.requests, requests::State::Past(_)),
                    heavier: matches!(states.median, requests::State::Past(_)),
                };
                let ended = before
                    .as_ref()
                    .is_some_and(|before| requests::hour_ended(before, &judged.here, &first.name, current));
                let due = requests::due(before.as_ref(), &value, ended);
                if due != requests::Due::Stands {
                    let again = match &due {
                        requests::Due::Further(again) => Some(again),
                        requests::Due::First | requests::Due::Stands => None,
                    };
                    let works: BTreeSet<WorkNumber> = judged.in_hour.iter().map(|request| request.work).collect();
                    let busy = requests::BusyHour {
                        project: named,
                        machine: &machine,
                        now,
                        states,
                        jobs: &jobs,
                        works: works.len(),
                        again,
                    };
                    let value = requests::left_standing(before.as_ref(), &due, value);
                    said.push((key, value, requests::say_hour(&words, &busy)));
                }
            }
        }
        let mut added = 0;
        for (key, value, (title, text)) in said {
            let new = NewObservation {
                text,
                title: Some(title),
                tags: Vec::new(),
                project: of.to_string(),
                reported_by: of.to_string(),
                engine_work: None,
            };
            match self.store.add_fast_request_observation(&new, now, &key, &value) {
                Ok(number) => {
                    self.engine_observed(&new, number);
                    added += 1;
                }
                Err(fault) => return Err(self.store_failed(fault)),
            }
        }
        Ok(added)
    }

    /// What was said last of fast requests under the key. Where the store fails, the driver stops.
    fn fast_said(&mut self, key: &store::FastRequestKey) -> Result<Option<store::FastRequestSaid>, Fault> {
        match self.store.fast_request_said(key) {
            Ok(said) => Ok(said),
            Err(fault) => Err(self.store_failed(fault)),
        }
    }

    /// Stops the driver for a fault of the store, and gives the fault.
    fn store_failed(&mut self, fault: store::Fault) -> Fault {
        let fault = Fault::Store(fault);
        self.stop(fault.clone(), true);
        fault
    }

    /// Says, in one observation of the project whose runs were slower for each, every step of the work's last fast run
    /// that became slower and was not said before ([`timed::steps_slower`]), and gives how many it said: what a run adds
    /// to the history can change what is said of its own steps alone. See [`Driver::say_slower`] for what is said.
    pub fn note_slow_steps(&mut self, now: Time, engine_project: &str, work: WorkNumber) -> Result<usize, Fault> {
        let said = self.slow_steps_said()?;
        let Some(held) = self.whole(work) else {
            return Ok(0);
        };
        let Some(last) = held.work.timed.last() else {
            return Ok(0);
        };
        let only = (held.item.project.as_deref(), &last.reading);
        let slower = self.slower_steps(Some(only), &said);
        self.say_slower(now, engine_project, slower, &said)
    }

    /// Says, in one observation of the engine's own project, that an update of a checkout of `project` was left
    /// unfinished, and gives how many it said: once for each checkout and commit, though the observation was handled
    /// ([`store::Storage::add_unfinished_update_observation`]). None where the engine holds no work of the project,
    /// whose flow gives the words. Where the store fails, the driver stops.
    pub fn note_unfinished_update(
        &mut self,
        now: Time,
        engine_project: &str,
        project: &str,
        update: &store::UnfinishedUpdate,
    ) -> Result<usize, Fault> {
        if let Some(fault) = &self.fault {
            return Err(fault.clone());
        }
        let Some(words) = self.observed_words(Some(Some(project))) else {
            return Ok(0);
        };
        let slots = [
            ("project", project),
            ("checkout", update.checkout.as_str()),
            ("why", update.why.as_str()),
        ];
        let new = NewObservation {
            text: fill(&words.left_update_text, &slots),
            title: Some(fill(&words.left_update_title, &slots)),
            tags: Vec::new(),
            project: engine_project.to_string(),
            reported_by: project.to_string(),
            engine_work: None,
        };
        match self.store.add_unfinished_update_observation(&new, now, update) {
            Ok(Some(number)) => {
                self.engine_observed(&new, number);
                Ok(1)
            }
            Ok(None) => Ok(0),
            Err(fault) => {
                let fault = Fault::Store(fault);
                self.stop(fault.clone(), true);
                Err(fault)
            }
        }
    }

    /// Says, in one observation of the engine's own project, that the local main of a checkout of `project` stays behind,
    /// and gives how many it said: once for each checkout and head, though the observation was handled
    /// ([`store::Storage::add_behind_checkout_observation`]). None where the engine holds no work of the project, whose
    /// flow gives the words. Where the store fails, the driver stops.
    pub fn note_behind_checkout(
        &mut self,
        now: Time,
        engine_project: &str,
        project: &str,
        behind: &store::BehindCheckout,
    ) -> Result<usize, Fault> {
        if let Some(fault) = &self.fault {
            return Err(fault.clone());
        }
        let Some(words) = self.observed_words(Some(Some(project))) else {
            return Ok(0);
        };
        // default: a count that could not be made is said as unknown, and never as none.
        let count = behind.behind.map_or_else(|| "?".to_string(), |count| count.to_string());
        let slots = [
            ("project", project),
            ("checkout", behind.checkout.as_str()),
            ("main", behind.main.as_str()),
            ("behind", count.as_str()),
            ("why", behind.why.as_str()),
        ];
        let new = NewObservation {
            text: fill(&words.behind_text, &slots),
            title: Some(fill(&words.behind_title, &slots)),
            tags: Vec::new(),
            project: engine_project.to_string(),
            reported_by: project.to_string(),
            engine_work: None,
        };
        match self.store.add_behind_checkout_observation(&new, now, behind) {
            Ok(Some(number)) => {
                self.engine_observed(&new, number);
                Ok(1)
            }
            Ok(None) => Ok(0),
            Err(fault) => {
                let fault = Fault::Store(fault);
                self.stop(fault.clone(), true);
                Err(fault)
            }
        }
    }

    /// Says each machine fault that stands in the work's project's readings of measurements and was not said, in one
    /// observation of that project for each ([`machine_fault::judge`]), and gives how many it said: what a
    /// slice of a measurement adds to the readings can make a step fail for a second work. A fault is said once while its
    /// observation is not handled, and again only for a failure after it was (the store keeps that, in one transaction
    /// with the observation). Where the store fails, the driver stops.
    pub fn note_machine_faults(&mut self, now: Time, engine_project: &str, work: WorkNumber) -> Result<usize, Fault> {
        if let Some(fault) = &self.fault {
            return Err(fault.clone());
        }
        let Some(held) = self.works.get(&work) else {
            return Ok(0);
        };
        let project = held.item.project.clone();
        let words = held.flow.waits.observed.clone();
        let handled = self.handled_machine_faults()?;
        // default: works of no project have no project to say it by, so the engine's project holds it.
        let said_by = project.clone().unwrap_or_else(|| engine_project.to_string());
        let faults = self.machine_faults_of(&said_by, project.as_deref(), &handled);
        let mut added = 0;
        for fault in faults {
            let (title, text) = machine_fault::say(&words, &fault, &|run| {
                self.run_said(project.as_deref(), &run.to_string())
            });
            let new = NewObservation {
                text,
                title: Some(title),
                tags: Vec::new(),
                project: said_by.clone(),
                reported_by: said_by.clone(),
                engine_work: None,
            };
            match self
                .store
                .add_machine_fault_observation(&new, now, &fault.key, fault.newest())
            {
                Ok(said) => added += usize::from(said.is_some()),
                Err(fault) => {
                    let fault = Fault::Store(fault);
                    self.stop(fault.clone(), true);
                    return Err(fault);
                }
            }
        }
        Ok(added)
    }

    /// When each place's machine fault was last handled, as the store keeps it. Where the store fails, the driver stops.
    fn handled_machine_faults(&mut self) -> Result<Vec<(store::MachineFaultKey, u64)>, Fault> {
        self.store.handled_machine_faults().map_err(|fault| {
            let fault = Fault::Store(fault);
            self.stop(fault.clone(), true);
            fault
        })
    }

    /// What a request of `run_tests` of the work is refused to place on a machine for: each measurement under a machine
    /// fault of the work's project whose observation is not handled, as the readings and the store say it now. Where
    /// the store fails, the driver stops.
    pub fn machine_faults(
        &mut self,
        engine_project: &str,
        work: WorkNumber,
    ) -> Result<Vec<machine_fault::NotPlaced>, Fault> {
        if let Some(fault) = &self.fault {
            return Err(fault.clone());
        }
        let Some(held) = self.works.get(&work) else {
            return Ok(Vec::new());
        };
        let project = held.item.project.clone();
        let handled = self.handled_machine_faults()?;
        // default: as above, works of no project are the engine's project's.
        let said_by = project.as_deref().unwrap_or(engine_project);
        let faults = self.machine_faults_of(said_by, project.as_deref(), &handled);
        if faults.is_empty() {
            return Ok(Vec::new());
        }
        let unhandled = match self.store.unhandled_machine_faults() {
            Ok(unhandled) => unhandled,
            Err(fault) => {
                let fault = Fault::Store(fault);
                self.stop(fault.clone(), true);
                return Err(fault);
            }
        };
        Ok(machine_fault::not_placed(&faults, &unhandled))
    }

    /// Every measurement a machine fault whose observation is not handled keeps from a machine, with the project whose
    /// works it keeps it from, as the readings and the store say it now: what [`Driver::machine_faults`] refuses of each
    /// work, for every project at once.
    pub fn blocked_measurements(
        &self,
        engine_project: &str,
    ) -> Result<Vec<(String, machine_fault::NotPlaced)>, store::Fault> {
        let handled = self.store.handled_machine_faults()?;
        let projects: BTreeSet<Option<&str>> = (self.works.every_numbered())
            .map(|(_, held)| held.item.project.as_deref())
            .collect();
        let unhandled = self.store.unhandled_machine_faults()?;
        let mut blocked = Vec::new();
        for project in projects {
            // default: as for a work, works of no project are the engine's project's.
            let said_by = project.unwrap_or(engine_project);
            let faults = self.machine_faults_of(said_by, project, &handled);
            for refused in machine_fault::not_placed(&faults, &unhandled) {
                let refused = (said_by.to_string(), refused);
                if !blocked.contains(&refused) {
                    blocked.push(refused);
                }
            }
        }
        Ok(blocked)
    }

    /// The waits and turns already kept for a call, when the call is handed out again.
    pub fn measurement_turns(&mut self, work: WorkNumber, call: HaltId) -> Result<store::MeasurementTurns, Fault> {
        if let Some(fault) = &self.fault {
            return Err(fault.clone());
        }
        let asking = work::timed::Asked::Call(call).asking();
        let turns = || -> Result<store::MeasurementTurns, store::Fault> {
            Ok(store::MeasurementTurns {
                ended: self.store.machine_holds_for(work, &asking)?,
                unfinished: self.store.turns_without_end(work, &asking)?,
            })
        };
        match turns() {
            Ok(turns) => Ok(turns),
            Err(fault) => {
                let fault = Fault::Store(fault);
                self.stop(fault.clone(), true);
                Err(fault)
            }
        }
    }

    /// Recovery work kept apart from the calls that may have dispatched measurements.
    pub fn measurement_recoveries(&self) -> Result<Vec<store::Recovery>, Fault> {
        self.store.measurement_recoveries().map_err(Fault::Store)
    }

    /// Keeps the evidence still needed, or records which checks cleared.
    pub fn keep_measurement_recoveries(&mut self, recoveries: &[store::Recovery], cleared: bool) -> Result<(), Fault> {
        if recoveries.is_empty() {
            return Ok(());
        }
        self.store
            .keep_measurement_recoveries(recoveries, cleared)
            .map_err(Fault::Store)
    }

    /// Reports a startup check that could not establish the machine's occupancy.
    pub fn note_measurement_recovery_fault(
        &mut self,
        now: Time,
        engine_project: &str,
        recovery: &store::Recovery,
        text: String,
    ) -> Result<(), Fault> {
        let title = format!("Measurement recovery stopped on {}", recovery.target.machine);
        self.add_observed(
            now,
            recovery.work,
            Some(recovery.target.project.clone()),
            (title, text),
            engine_project,
        )
    }

    /// The machine faults that stand in the readings of measurements of the works of the project, or of none, said by
    /// `said_by` ([`machine_fault::judge`]).
    fn machine_faults_of(
        &self,
        said_by: &str,
        project: Option<&str>,
        handled: &[(store::MachineFaultKey, u64)],
    ) -> Vec<machine_fault::MachineFault> {
        let taken = self.readings();
        let measured = taken.of(project).into_iter().flat_map(|of| &of.measured);
        machine_fault::judge(said_by, measured.map(|(work, reading)| (*work, reading)), handled)
    }

    /// Takes the readings of main a run of a nightly workflow made: kept in the store where it does not hold them
    /// already, and held with the rest; then says, as [`Driver::note_slow_steps`] does for a fast run, each step they
    /// made slower, and gives how many it said. The readings the store held already are neither held again nor judged
    /// again. Where the store fails, the driver stops.
    pub fn keep_main_readings(
        &mut self,
        now: Time,
        engine_project: &str,
        run: store::MainReadings,
    ) -> Result<usize, Fault> {
        if let Some(fault) = &self.fault {
            return Err(fault.clone());
        }
        let kept = match self.store.keep_main_readings(&run) {
            Ok(kept) => kept,
            Err(fault) => {
                let fault = Fault::Store(fault);
                self.stop(fault.clone(), false);
                return Err(fault);
            }
        };
        if kept.is_empty() {
            return Ok(0);
        }
        // What the steps of all the readings kept ask of the history is asked at once, as of one reading that holds
        // them all.
        let mut only = kept[0].clone();
        only.steps = kept.iter().flat_map(|reading| reading.steps.iter().cloned()).collect();
        self.main_readings
            .extend(kept.into_iter().map(|reading| (run.project.clone(), reading)));
        let said = self.slow_steps_said()?;
        let slower = self.slower_steps(Some((Some(run.project.as_str()), &only)), &said);
        self.say_slower(now, engine_project, slower, &said)
    }

    /// Keeps the list of the tests a whole run of a nightly workflow ran, unless it is kept already. Where the store
    /// fails, the driver stops.
    pub fn keep_nightly_list(&mut self, list: store::NightlyList) -> Result<(), Fault> {
        if let Some(fault) = &self.fault {
            return Err(fault.clone());
        }
        match self.store.keep_nightly_list(&list) {
            Ok(_) => Ok(()),
            Err(fault) => {
                let fault = Fault::Store(fault);
                self.stop(fault.clone(), false);
                Err(fault)
            }
        }
    }

    /// Keeps a reading of a project's declaration, which the engine made as it started or after main moved, for the
    /// launch this driver runs on, and takes from a usable one the most works of a lot of the project; where the reading
    /// is the first of an unusable declaration after the start, says
    /// it in an observation of the engine's own project, in the words beside the flows: those of the flow of a work of
    /// the project, or else of any work, or else of an installed flow. Gives whether an observation was added. Where the
    /// store fails, the driver stops.
    pub fn keep_declaration(
        &mut self,
        now: Time,
        engine_project: &str,
        read: &store::DeclarationReading,
    ) -> Result<bool, Fault> {
        if let Some(fault) = &self.fault {
            return Err(fault.clone());
        }
        // A reading that can be used says how many works the project's lot may hold.
        if let (None, Some(text)) = (&read.unusable, &read.text) {
            if flow::strict::text::<flow::agents::Declaration>(text)
                .value
                .and_then(|d| d.pull_request)
                .is_some_and(|p| p.batches)
            {
                self.batches_declared.insert(read.project.clone());
            } else {
                self.batches_declared.remove(&read.project);
            }
            self.reach.insert(read.project.clone(), reach_rule(text));
            (self.lot_most).insert(read.project.clone(), flow::agents::Declaration::lot_most_of(text));
            match flow::agents::Declaration::runs_ahead(text) {
                true => self.runs_ahead.insert(read.project.clone()),
                false => self.runs_ahead.remove(&read.project),
            };
            match flow::agents::Declaration::precheck_most(text) {
                Some(most) => self.precheck_most.insert(read.project.clone(), most),
                None => self.precheck_most.remove(&read.project),
            };
            (self.test_limit).insert(
                read.project.clone(),
                flow::agents::Declaration::test_limit_millis_of(text),
            );
        }
        // What a reading that cannot be used is said in; a reading that can be used says nothing.
        let new = match read.unusable.as_deref() {
            None => None,
            Some(why) => {
                let project = Some(read.project.as_str());
                let held = (self.works.every())
                    .find(|held| held.item.project.as_deref() == project)
                    .or_else(|| self.works.every().next());
                let installed = || self.flows.values().next().map(|installed| &installed.flow);
                let Some(words) = held
                    .map(|held| &held.flow)
                    .or_else(installed)
                    .map(|flow| flow.waits.observed.clone())
                else {
                    return Ok(false);
                };
                let slots = [
                    ("project", read.project.as_str()),
                    ("commit", read.commit.as_str()),
                    ("why", why),
                ];
                Some(store::NewObservation {
                    text: fill(&words.declaration_text, &slots),
                    title: Some(fill(&words.declaration_title, &slots)),
                    tags: Vec::new(),
                    project: engine_project.to_string(),
                    reported_by: read.project.clone(),
                    engine_work: None,
                })
            }
        };
        match self
            .store
            .keep_declaration_reading(read, self.launched.id, now, new.as_ref())
        {
            Ok(said) => Ok(said.is_some()),
            Err(fault) => {
                let fault = Fault::Store(fault);
                self.stop(fault.clone(), true);
                Err(fault)
            }
        }
    }

    /// The steps that became slower ([`timed::steps_slower`]), of the runs of the works and the readings of main.
    fn slower_steps(
        &self,
        only: Option<(Option<&str>, &work::timed::Reading)>,
        said: &BTreeMap<store::SlowStep, store::SlowStepSaid>,
    ) -> Vec<timed::StepSlower> {
        let taken = self.readings();
        let mut names = timed::StepNames::default();
        let mains: Vec<(Option<&str>, timed::StepsOf)> = (self.main_readings.iter())
            .filter_map(|(project, reading)| Some((Some(project.as_str()), timed::StepsOf::of(reading, &mut names)?)))
            .collect();
        timed::slower_of(
            (taken.steps()).chain(mains.iter().map(|(project, run)| (*project, run))),
            only,
            said,
        )
    }

    /// Every step the engine said became slower. Where the store fails, the driver stops.
    fn slow_steps_said(&mut self) -> Result<BTreeMap<store::SlowStep, store::SlowStepSaid>, Fault> {
        self.store.slow_steps_said().map_err(|fault| {
            let fault = Fault::Store(fault);
            self.stop(fault.clone(), true);
            fault
        })
    }

    /// The words of the observations the engine adds, as the flow of a work of the project gives them, where the
    /// engine holds one; where no project is named, those of the flow of the first work it holds.
    fn observed_words(&self, project: Option<Option<&str>>) -> Option<flow::agents::ObservedWords> {
        (self.works.every())
            .find(|held| project.is_none_or(|project| held.item.project.as_deref() == project))
            .map(|held| held.flow.waits.observed.clone())
    }

    /// Says each step in `slower` that was not said before, in one observation of the project whose runs were slower for
    /// each, of the engine's own project where they are of none, and gives how many it said. The observation is of the
    /// work whose merge made the commit the step became slower from, where the commit names one the engine has; else it is shaped as an architect's, with no work, and the engine's
    /// own `wait` lists it all the same. What it said is kept with it, in the same transaction, so that it is not said
    /// again. Where the store fails, the driver stops.
    fn say_slower(
        &mut self,
        now: Time,
        engine_project: &str,
        slower: Vec<timed::StepSlower>,
        said: &BTreeMap<store::SlowStep, store::SlowStepSaid>,
    ) -> Result<usize, Fault> {
        // The number of each step's observation, for a further rise past one said in the same judgment.
        let mut numbers = vec![None; slower.len()];
        let mut added = 0;
        for (place, mut slower) in slower.into_iter().enumerate() {
            let key = store::SlowStep {
                base: slower.base.clone(),
                command: slower.command.clone(),
                step: slower.step.clone(),
                unit: slower.unit.clone(),
                machine: slower.machine.clone(),
            };
            if said.contains_key(&key) {
                continue;
            }
            // A work the engine has not, as one whose records it does not hold, cannot be the work an observation is of.
            let engine_work = slower.work.map(WorkNumber).filter(|work| self.works.contains_key(work));
            // The words are the flow's, of a work of the project whose runs were slower.
            let Some(words) = self.observed_words(Some(slower.project.as_deref())) else {
                continue;
            };
            if let Some(again) = &mut slower.again
                && let timed::SaidOf::Earlier(earlier) = again.of
            {
                // The earlier one of the same project was left unsaid only for want of words, which leaves this one too.
                let Some(number) = numbers[earlier] else {
                    continue;
                };
                again.of = timed::SaidOf::Observation(number);
            }
            let project = slower.project.clone();
            for run in slower.used.iter_mut().chain(&mut slower.left_out) {
                run.run = self.run_said(project.as_deref(), &run.run);
            }
            let (title, text) = timed::say_slower(&words, &slower, engine_work);
            // default: runs of a work of no project are compared with the runs of works of no project, which have no
            // project to say it by, so the engine's project takes the observation and reports it.
            let of = slower.project.clone().unwrap_or_else(|| engine_project.to_string());
            let new = NewObservation {
                text,
                title: Some(title),
                tags: Vec::new(),
                project: of.clone(),
                reported_by: of,
                engine_work,
            };
            match self.store.add_slow_step_observation(&new, now, &key) {
                Ok(number) => {
                    numbers[place] = Some(number);
                    self.engine_observed(&new, number);
                }
                Err(fault) => {
                    let fault = Fault::Store(fault);
                    self.stop(fault.clone(), true);
                    return Err(fault);
                }
            }
            added += 1;
        }
        Ok(added)
    }

    /// What was to be done for the works and is not yet known as done, in the order of the works.
    pub fn pending(&self) -> Vec<Todo> {
        // Nothing of a settled work is to be done.
        (self.works.unsettled())
            .filter(|_| self.fault.is_none())
            .flat_map(|held| (held.pending().into_iter()).map(|effect| held.todo(effect)))
            .collect()
    }

    /// The main dependency of each item some item depends on, as the store keeps them: by that item, the item whose
    /// dependency on it is the main one, under which the owner's page draws it whole.
    pub fn mains(&self) -> &Mains {
        &self.mains
    }

    /// Takes the main dependencies as the store keeps them now, noting the work of each item whose main dependent
    /// they move as changed.
    fn set_mains(&mut self, mains: Mains) {
        let was = std::mem::replace(&mut self.mains, mains);
        let moved: Vec<ItemNumber> = (was.iter())
            .chain(&self.mains)
            .filter(|(item, _)| was.get(item) != self.mains.get(item))
            .map(|(item, _)| *item)
            .collect();
        for item in moved {
            if let Some(&work) = self.of_item.get(&item) {
                self.works.touch(work);
            }
        }
    }

    /// The item whose dependency on this one is its main one, as the store keeps them; none where no item depends on
    /// it.
    pub fn main_dependent(&self, item: ItemNumber) -> Option<ItemNumber> {
        self.mains.get(&item).copied()
    }

    /// How far the store's observations have come ([`Storage::observations_place`]): a view kept from them is stale
    /// where this moved, as the observations are also written beside the loop, which takes nothing then.
    pub fn observations_place(&self) -> Result<(u64, u64), Fault> {
        self.store.observations_place().map_err(Fault::Store)
    }

    /// The observations this selection gives, as the store keeps them now, read on the store's own connection: nothing
    /// the driver decides reads them, and only a view an agent asks for, worked out on the loop, reads them here.
    pub fn project_notice(&self, project: &str) -> Result<Option<store::ProjectNotice>, store::Fault> {
        self.store.project_notice(project)
    }

    pub fn observations(&self, selection: &store::Selection) -> Result<store::Listing, store::Fault> {
        self.store.observations(selection)
    }

    /// The number and the text of each message of the item's talk, as the store keeps them now: what a search reads of
    /// the talk of a work whose records are not held.
    pub fn talk_texts(&self, item: ItemNumber) -> Result<Vec<(u64, String)>, store::Fault> {
        self.store.talk_texts(item)
    }

    /// A bounded read of recorded message addresses for the calling project's own items.
    pub fn message_page(
        &self,
        project: &str,
        start: store::MessageCursor,
        filter: &store::MessageFilter,
    ) -> Result<store::MessagePage, store::Fault> {
        self.store.message_page(project, start, filter)
    }

    /// The works whose summaries a reader that last looked after the place `after` of the changes of works may find
    /// otherwise, and the place of the latest change: those not settled, those changed since, and the works of the
    /// items that depend on a changed work's item, as what they say they wait for may have changed. What a settled
    /// work depends on is not read again: all it says of those over it is which of them it stands under, and a work
    /// whose main dependent moves is noted as changed. A settled work that none of these reach says what it said.
    pub fn works_to_look_at(&self, after: u64) -> (BTreeSet<WorkNumber>, u64) {
        let (changed, seen) = self.works.changed_since(after);
        let changed: Vec<WorkNumber> = changed.collect();
        let mut numbers: BTreeSet<WorkNumber> = self.works.unsettled_numbered().map(|(number, _)| *number).collect();
        for number in changed {
            numbers.insert(number);
            let Some(held) = self.works.get(&number) else {
                continue;
            };
            let over = self.works.items.dependents(held.item.number);
            numbers.extend(over.iter().filter_map(|item| self.of_item.get(item)));
        }
        (numbers, seen)
    }

    /// The place of the latest time something more happened to a work ([`Driver::grown_since`]).
    pub fn growth(&self) -> u64 {
        self.works.growth()
    }

    /// The works something more happened to after the place `after`, as [`Driver::growth`] gave it, in the order of
    /// their numbers; none where the driver stopped, as it then gives no work.
    pub fn grown_since(&self, after: u64) -> Vec<WorkNumber> {
        match self.fault {
            Some(_) => Vec::new(),
            None => self.works.grown_since(after).into_iter().collect(),
        }
    }

    /// How many times a value joined or left the lists of the histories the rounds past their lines are judged by, which
    /// the tests of what judging costs read.
    pub fn history_values_read(&self) -> usize {
        self.judgments.borrow().read
    }

    /// Whether the index of the items kept a change at a time is the one built from every item, which the tests read.
    pub fn item_index_is_afresh(&self) -> bool {
        let mut afresh = store::standing::Index::default();
        for held in self.works.every() {
            afresh.keep(&held.item, matches!(held.standing, Standing::Ended(_)));
        }
        afresh == self.works.items
    }

    /// Whether each wait every work shares, read from the works whose failures may stand, is what reading every work's
    /// rounds gives, which the tests read.
    pub fn outages_are_afresh(&self) -> bool {
        let in_use = self.accounts.in_use();
        let added = |name: &str| self.works.limits.added_at(name);
        let (waits, answered) = (&self.works.waits, &self.works.answered);
        let under = (in_use, in_use.and_then(|name| self.accounts.owner_took_at(name)));
        let shared = [Service::Agents, Service::Host].into_iter().all(|service| {
            let kept = self.works.waiting_rounds();
            outage::outage(service, self.rounds(), answered, under, &self.well, &added)
                == outage::outage_kept(service, kept, waits, answered, under, &self.well, &added)
        });
        shared
            && self.pinned_accounts().into_iter().all(|account| {
                let kept = self.works.waiting_rounds();
                outage::outage_under(self.rounds(), answered, account, &self.well, &added)
                    == outage::outage_under_kept(kept, waits, answered, account, &self.well, &added)
            })
    }

    /// How many works the driver has gone over since it opened, which the tests of what a step costs read.
    pub fn works_visited(&self) -> u64 {
        self.works.visited()
    }

    /// Every work with its item, in the order of the works' numbers, as far as the driver holds each: whole where it is
    /// not settled ([`Listed::kept`]), and else what is kept of it ([`Listed::page`]).
    pub fn works(&self) -> impl Iterator<Item = Listed<'_>> {
        (self.works.every_seen())
            .filter(|_| self.fault.is_none())
            .map(|seen| self.listed(seen))
    }

    /// The works that are not settled, each whole, in the order of their numbers.
    pub fn unsettled(&self) -> impl Iterator<Item = Kept<'_>> {
        (self.works.unsettled())
            .filter(|_| self.fault.is_none())
            .map(|held| held.kept().with_accounts(&self.accounts))
    }

    /// The work of this number as [`Driver::works`] gives it.
    pub fn work_listed(&self, number: WorkNumber) -> Option<Listed<'_>> {
        let seen = (self.works.seen(&number)).filter(|_| self.fault.is_none())?;
        Some(self.listed(seen))
    }

    fn listed<'a>(&'a self, seen: works::Seen<'a>) -> Listed<'a> {
        let (kept, page) = match seen {
            works::Seen::Whole(held) => (Some(held.kept().with_accounts(&self.accounts)), None),
            works::Seen::Left(_, left) => (None, left.page.as_ref()),
        };
        let brief = seen.brief();
        Listed {
            head: &brief.head,
            item: &brief.item,
            flow: &brief.flow,
            on: &brief.on,
            revision: brief.revision,
            end: match brief.standing {
                Standing::Ended(end) => Some(end),
                _ => None,
            },
            kept,
            page,
        }
    }

    /// The project the item of this number belongs to, as the installation's settings name it: none where there is no
    /// such item, and inside, none where the item belongs to no project.
    pub fn project_of_item(&self, item: ItemNumber) -> Option<Option<String>> {
        let held = self.works.get(self.of_item.get(&item)?)?;
        Some(held.item.project.clone())
    }

    /// The number of the item's work.
    pub fn work_of_item(&self, item: ItemNumber) -> Option<WorkNumber> {
        self.of_item.get(&item).copied()
    }

    /// Counts a thing the loop took that is no read, after which what was read may stand otherwise.
    pub fn took(&mut self) {
        self.taken += 1;
    }

    /// How many things other than reads the loop has taken.
    pub fn taken(&self) -> u64 {
        self.taken
    }

    /// The work of this number. A settled one whose records were let go is loaded for it, and none is given where they
    /// cannot be read, which [`Driver::take_unread`] then tells.
    pub fn work(&self, number: WorkNumber) -> Option<Kept<'_>> {
        if self.fault.is_some() {
            return None;
        }
        (self.whole(number)).map(|held| held.kept().with_accounts(&self.accounts))
    }

    /// The flows the driver was given, in the order of their names.
    pub fn flows(&self) -> impl Iterator<Item = &Compiled> {
        self.flows.values().map(|installed| &*installed.flow)
    }

    /// The view the work's records give in the room the engine leaves it. A driver stop is read from [`Self::fault_hold`].
    /// This is the form for a reader of one work: what holds every work at once is worked out for it.
    pub fn view(&self, number: WorkNumber) -> Option<View> {
        self.view_at(number, &self.at_once())
    }

    /// The versions of each block of the work of this number, as its view gives them ([`Driver::view_at`]), read without
    /// walking its cells: what a part of its history is drawn with. None for a work the driver does not hold.
    pub fn versions_of(&self, number: WorkNumber) -> Option<BTreeMap<decide::BlockId, Vec<decide::VersionView>>> {
        let kept = self.work(number)?;
        Some(match kept.on.end() {
            // A work no flow decides now has ended: its blocks' versions are read from its records alone, as its view's.
            Some(_) => decide::versions(&kept.work.records),
            None => decide::ruled_versions(&kept.flow.flow, &kept.work.records),
        })
    }

    /// The versions of these blocks of the work of this number, as [`Driver::versions_of`] gives them of every block,
    /// read from these blocks alone: what a page that shows some of a work's blocks reads. None for a work the driver
    /// does not hold.
    pub fn versions_of_blocks(
        &self,
        number: WorkNumber,
        blocks: &[decide::BlockId],
    ) -> Option<BTreeMap<decide::BlockId, Vec<decide::VersionView>>> {
        let kept = self.work(number)?;
        Some(match kept.on.end() {
            // A work no flow decides now has ended: its blocks' versions are read from its records alone.
            Some(_) => decide::versions_of_blocks(&kept.work.records, blocks),
            None => decide::ruled_versions_of_blocks(&kept.flow.flow, &kept.work.records, blocks),
        })
    }

    /// The versions the run of the work of this number wrote, as [`Driver::versions_of_blocks`] gives the versions of a
    /// block: those its finish wrote, and of `answers`, the blocks whose versions answer a cell's run's questions, those
    /// written from outside in the window of a question its own agent asked ([`decide::run_versions`]). None for a work
    /// the driver does not hold.
    pub fn run_versions_of(
        &self,
        number: WorkNumber,
        run: decide::RunId,
        answers: &[decide::BlockId],
    ) -> Option<BTreeMap<decide::BlockId, Vec<decide::VersionView>>> {
        let kept = self.work(number)?;
        // A work no flow decides now has ended: its blocks' versions are read from its records alone.
        let flow = kept.on.end().is_none().then_some(&kept.flow.flow);
        Some(decide::run_versions(flow, &kept.work.records, run, answers))
    }

    /// A page of the versions that hold something of the block of the work of this number, as
    /// [`Driver::versions_of_blocks`] gives a block's versions ([`decide::version_page`]): the latest `count` numbered
    /// below `below`, or of all. None for a work the driver does not hold; a page of none where the block has no
    /// version.
    pub fn version_page_of(
        &self,
        number: WorkNumber,
        block: &decide::BlockId,
        below: Option<u64>,
        count: usize,
    ) -> Option<Option<decide::VersionPage>> {
        let kept = self.work(number)?;
        // A work no flow decides now has ended: its blocks' versions are read from its records alone.
        let flow = kept.on.end().is_none().then_some(&kept.flow.flow);
        Some(decide::version_page(flow, &kept.work.records, block, below, count))
    }

    /// The version the write at this position of the work's list of writes wrote, as [`Driver::versions_of_blocks`]
    /// gives a block's versions ([`decide::written_version`]). None for a work the driver does not hold, or no such
    /// write.
    pub fn written_version_of(&self, number: WorkNumber, i: usize) -> Option<decide::VersionView> {
        let kept = self.work(number)?;
        // A work no flow decides now has ended: its blocks' versions are read from its records alone.
        let flow = kept.on.end().is_none().then_some(&kept.flow.flow);
        decide::written_version(flow, &kept.work.records, i)
    }

    /// The work as it is now ([`Driver::view`]), in the room what holds every work at once leaves it.
    pub fn view_at(&self, number: WorkNumber, at_once: &AtOnce) -> Option<View> {
        let kept = self.work(number)?;
        // A work no flow decides now has ended, and its cells are no flow's to walk: its blocks' versions are read
        // from its records alone.
        if let Some(end) = kept.on.end() {
            return Some(View {
                decision: Decision::Ended(end),
                cells: Vec::new(),
                blocks: decide::versions(&kept.work.records),
            });
        }
        Some(decide::view_in(
            &kept.flow.flow,
            &kept.work.records,
            self.room_at(number, at_once),
        ))
    }

    /// The live hold the driver put on the work. Faults the walk finds are in its view.
    pub fn fault_hold(&self, number: WorkNumber) -> Option<&FaultHold> {
        self.works.get(&number).filter(|_| self.fault.is_none())?.fault_hold()
    }

    /// What holds back the round the work would begin next: its own pause, the turn or a slot;
    /// none where nothing does, the work would begin no round, or there is no such work.
    /// This is the form for a reader of one work: what holds every work at once is worked out for it.
    pub fn held(&self, number: WorkNumber) -> Option<Holder> {
        self.held_at(number, &self.at_once())
    }

    /// What holds back the round the work would begin next ([`Driver::held`]), in the room what holds every work at
    /// once leaves it.
    pub fn held_at(&self, number: WorkNumber, at_once: &AtOnce) -> Option<Holder> {
        let kept = self.work(number)?;
        if !kept.on.installed() || self.fault_hold(number).is_some() {
            return None;
        }
        held(kept.flow, kept.work, self.room_at(number, at_once))
    }

    /// Whether the run of the work, at rest between two rounds, is one the engine would send back what it last returned
    /// of, whatever holds its next round back now. False where there is no such work or run, or the flow the work ran on
    /// is no longer installed, for what the flow requires cannot then be read.
    pub fn sends_back(&self, number: WorkNumber, run: decide::RunId) -> bool {
        let Some(kept) = self.work(number) else {
            return false;
        };
        kept.on.installed() && sends_back(kept.flow, kept.work, run)
    }

    /// What the item waits on the owner for now, as the one definition of it says ([`owner::waits_now`]), of its view and
    /// what holds back its next round as the reader has them, with what holds every work at once: the agents' wait where
    /// their command line cannot run. None where there is no such work.
    pub fn waits_on_owner_at(
        &self,
        number: WorkNumber,
        view: &View,
        held: Option<Holder>,
        at_once: &AtOnce,
    ) -> Vec<owner::Waiting> {
        if self.fault_hold(number).is_some() {
            return Vec::new();
        }
        let Some(kept) = self.work(number) else {
            return Vec::new();
        };
        let mut waits = owner::waits_now(&kept, &view.decision, held, at_once.shared());
        for wait in &mut waits {
            if let Some(detail) = self.wait_limit_detail(number, &view.decision, at_once, &wait.ends) {
                wait.why.push_str(&detail);
            }
        }
        waits
    }

    /// Limit messages that depend on waits in other works, for the item's summary cache.
    pub fn wait_limit_messages_at(&self, number: WorkNumber, at_once: &AtOnce) -> Vec<String> {
        if !self.architect_answers {
            return Vec::new();
        }
        let limited = |held: &&Brief| held.on.architect() && held.limited.is_some();
        // A wait still open keeps its work from settling.
        let Some(held) = (self.works.get(&number).filter(limited)).and_then(|_| self.works.going(&number)) else {
            return Vec::new();
        };
        let work = &held.work;
        let decision = decide::decide_in(&held.flow.flow, &work.records, self.room_at(number, at_once));
        owner::limit_ends(work, &decision)
            .into_iter()
            .filter_map(|ends| self.wait_limit_detail(number, &decision, at_once, &ends))
            .collect()
    }

    /// What holds every work at once as it stands ([`AtOnce`]), worked out from every work's records.
    pub fn at_once(&self) -> AtOnce {
        AtOnce {
            stopping: self.stopping(),
            agents: self.outage(),
            host: self.host_outage(),
            pinned: self.pinned_waits(),
            ceilings: self
                .accounts
                .live()
                .into_iter()
                .filter_map(|account| {
                    let hold = self.ceilings.hold(&account.name)?;
                    Some((account.name, hold))
                })
                .collect(),
            reported_limits: self
                .usage
                .each()
                .filter_map(|(name, _)| Some((name.to_string(), self.provider_hold(name, self.ceilings.time())?)))
                .collect(),
            refused: self
                .usage
                .each()
                .filter_map(|(name, usage)| {
                    let windows = usage.refused_windows(self.ceilings.time());
                    (!windows.is_empty()).then(|| (name.to_string(), windows))
                })
                .collect(),
            in_use: self.accounts.in_use().map(str::to_string),
            taking: self.taking(),
            turn: self.turns(),
        }
    }

    /// The slots of each project the driver has slots of, by the project's name, as they stand.
    pub fn slots(&self) -> BTreeMap<String, Slots> {
        let taking = self.taking();
        (self.slots.iter())
            .map(|(project, &slots)| {
                let taken = self.taken_of(&taking, Some(project.as_str()), None);
                (project.clone(), Slots { slots, taken })
            })
            .collect()
    }

    /// Every stretch the retired pause of everything held, in order ([`Span`]).
    pub fn retired_spans(&self) -> &[Span] {
        &self.spans
    }

    /// Each stretch in which a cause every work shares held the rounds of a service, those that are over and the one of
    /// each service that stands now, as a bar reads them: the agents' and then the acts', as the driver keeps them as
    /// the works' rounds grow ([`outage::Outside`]), the same that [`outage::outside_spans`] works out of the rounds of
    /// every work at once, and from nothing the engine keeps in memory beside the records.
    pub fn outside_spans(&self) -> Ref<'_, [OutsideSpan]> {
        Ref::map(self.held_all(), |every| every.outside.spans())
    }

    /// Each work of the project with a stretch that held or wanted the turn to check and merge that ends at or after
    /// `since`, or is still open, with each of its stretches: found by halving the project's stretches by their ends
    /// ([`Turns::reaching`]). A work none of whose stretches reaches `since` stands as to the turn at no time from it on,
    /// so a reading from `since` on reads the same without it.
    pub fn turns_reaching(&self, project: Option<&str>, since: Time) -> Vec<Lent<'_>> {
        let works = self.held_all().turns.reaching(project, since);
        (works.into_iter())
            .filter_map(|number| {
                let held = self.works.get(&number)?;
                Some((number, held.turn_spans(), held.item.queue_marks()))
            })
            .collect()
    }

    /// The works of the project of the work of this number whose stretches of the turn reach its first moment, with
    /// each of their stretches ([`Driver::turns_reaching`]): what the work waited for is read by those, as no other work
    /// stood as to the turn in the work's time.
    fn turns_of_project(&self, work: WorkNumber) -> Vec<Lent<'_>> {
        let Some(held) = self.whole(work) else {
            return Vec::new();
        };
        // default: a work with no moment has no time, and is read from the start of all.
        let first = held.work.moments.first().map_or(Time(0), |moment| moment.at);
        self.turns_reaching(held.item.project.as_deref(), first)
    }

    /// The stretches each work held or wanted the turn of its project, with the project's name: a copy of every one,
    /// for the tests that read them whole.
    pub fn turn_spans(&self) -> Vec<(Option<String>, WorkNumber, Vec<TurnSpan>)> {
        (self.works.every())
            .map(|held| (held.item.project.clone(), held.head.number, held.turn_spans().to_vec()))
            .collect()
    }

    /// What holds every work at once that the works' records give, caught up with each work changed since it was last
    /// read: what each one's rounds took in since ([`outage::Outside::take`]), what a work no longer held gave taken
    /// back, and each one's stretches of the turn from the first changed; the earliest time each part then differs is
    /// kept for [`Driver::take_held_changed`]. A work whose records were let go was taken in before they were. What is
    /// read while nothing changes is read as it is.
    fn held_all(&self) -> Ref<'_, Every> {
        let works = std::mem::take(&mut *self.works.changed.borrow_mut());
        if !works.is_empty() {
            let mut every = self.every.borrow_mut();
            let Every {
                outside,
                turns,
                changed,
            } = &mut *every;
            for number in works {
                let Some(brief) = self.works.get(&number) else {
                    outside.drop_work(number, changed);
                    turns.drop_work(number, changed);
                    continue;
                };
                if let Some(held) = self.works.whole(&number) {
                    outside.take(number, &held.rounds, changed);
                    let project = held.item.project.as_deref();
                    turns.take(number, project, held.turn_spans(), held.turn_changed.take(), changed);
                    // The brief of a settled work read again says no more of its stretches than was taken.
                    brief.turn_changed.set(None);
                }
            }
        }
        self.every.borrow()
    }

    /// What changed of what holds every work at once since this was last asked: of each part, the earliest time it
    /// changed ([`HeldChanged`]), taken as what holds every work is caught up with the works ([`Driver::held_all`]);
    /// asked, nothing has changed since. A driver that opens says everything changed, from the start of all. A part of a
    /// work's waits read with what held every work before is read again from that time on. It has one reader only, the
    /// System view as it brings its parts up to date (`Parts::bring_up`, crate `web`): a second reader would take what
    /// that one is owed, and would need a time kept for it apart.
    pub fn take_held_changed(&self) -> HeldChanged {
        drop(self.held_all());
        std::mem::take(&mut self.every.borrow_mut().changed)
    }

    /// Says that everything that holds every work at once changed, from the start of all, as what a reader held before
    /// is not known.
    fn held_all_changed(&mut self) {
        drop(self.held_all());
        self.every.get_mut().changed = HeldChanged {
            every: Some(Time(0)),
            ..HeldChanged::default()
        };
    }

    /// The items the work's item depends on that its work waits for, those whose works have not
    /// ended, in the order the item names them, as the block of [`DEPENDENCIES`] says they are waited for; none
    /// where there is no such work.
    pub fn items_waited_for(&self, number: WorkNumber) -> Vec<ItemNumber> {
        let Some(held) = self.works.get(&number) else {
            return Vec::new();
        };
        self.waited_for(&held.item.depends_on)
    }

    /// Of these items, each whose work has not ended ([`Driver::dependencies`]), the same reading that writes a block of
    /// [`DEPENDENCIES`]: the items a work waits for. An item with no work yet is waited for.
    fn waited_for(&self, depends_on: &[ItemNumber]) -> Vec<ItemNumber> {
        open_items(&self.dependencies(depends_on))
    }

    /// Each of these items as the driver holds it, in the given order: its title and how its work has ended, none
    /// while it has not, where it has one (a work at a fault has not ended, and an item with no work yet has no title
    /// here). The one reading of how the items a work depends on stand, which the work's block of [`DEPENDENCIES`]
    /// is written from and [`Driver::waited_for`] takes the items it waits for from.
    fn dependencies(&self, depends_on: &[ItemNumber]) -> Vec<Dependency<'_>> {
        depends_on
            .iter()
            .map(|&item| {
                let held = self.of_item.get(&item).and_then(|number| self.works.get(number));
                Dependency {
                    item,
                    title: held.map(|held| held.item.title.as_str()),
                    ended: held.and_then(|held| match held.standing {
                        Standing::Ended(end) => Some(end),
                        Standing::Going | Standing::AtFault(_) => None,
                    }),
                }
            })
            .collect()
    }

    /// What stopped the driver, once something has.
    pub fn fault(&self) -> Option<&Fault> {
        self.fault.as_ref()
    }

    /// Refuses once the driver is stopped: nothing more is kept.
    fn going(&self) -> Result<(), Failed> {
        match &self.fault {
            Some(fault) => Err(Failed::Stopped {
                fault: fault.clone(),
                kept: false,
            }),
            None => Ok(()),
        }
    }

    /// Of the works in `taking`, which hold a slot ([`Driver::taking`]), how many are of the project, but this one.
    fn taken_of(&self, taking: &BTreeSet<WorkNumber>, project: Option<&str>, but: Option<WorkNumber>) -> usize {
        (taking.iter())
            .filter(|work| Some(**work) != but)
            .filter(|work| (self.works.get(work)).is_some_and(|held| held.item.project.as_deref() == project))
            .count()
    }

    /// Whether a slot of the project is free for a work, `but` this work, the works in `taking` holding one: fewer of
    /// them are of the project than the project has slots. A project the
    /// slots do not name, and an item of no project, are bounded by no slots: such a work's round is begun, and its
    /// carrier refuses it, saying its project is none the installation carries out, which pauses the work with that
    /// reason, where a wait for a slot that never comes would say nothing.
    fn slot_free(&self, taking: &BTreeSet<WorkNumber>, project: Option<&str>, but: Option<WorkNumber>) -> bool {
        match project.and_then(|project| self.slots.get(project)) {
            Some(&slots) => self.taken_of(taking, project, but) < slots,
            None => true,
        }
    }

    /// The works that hold a slot ([`running::holds_slot`]). A work at fault holds none: nothing more is decided of it,
    /// so a slot it held would be held for good; nor does one no flow decides now, which has ended.
    fn taking(&self) -> BTreeSet<WorkNumber> {
        (self.works.unsettled())
            .filter(|held| !matches!(held.standing, Standing::AtFault(_)))
            .filter(|held| running::holds_slot(held))
            .map(|held| held.head.number)
            .collect()
    }

    /// The room the engine leaves a work: a slot where it holds one ([`running::holds_slot`]), and else, where `slot`
    /// says a slot may be given at all, whether a slot of the work's project is free for it ([`Driver::slot_free`]).
    /// And what keeps the work from the turn to check and merge, which no work given is not asking for. What the
    /// work is given is decided on records that may be a thing ahead of how the work stands as the driver holds it,
    /// the thing being taken at `now`: a work that stands neither holding nor wanting the turn is then one that this
    /// thing brings to a cell that takes it, and wants it from `now`.
    fn room(&self, work: Option<WorkNumber>, slot: bool, now: Time) -> Room {
        self.room_listing(work, slot, now, None)
    }

    /// The room the engine leaves a work ([`Driver::room`]), where `listing` is the list of a lot about to be written
    /// into it, which it is read as holding.
    fn room_listing(&self, work: Option<WorkNumber>, slot: bool, now: Time, listing: Option<&[WorkNumber]>) -> Room {
        let held = work.and_then(|work| self.works.get(&work));
        let project = held.and_then(|held| held.item.project.as_deref());
        let lot = self.lot_in(project);
        Room {
            slot: (work.and_then(|work| self.works.going(&work))).is_some_and(running::holds_slot)
                || (slot && self.slot_free(&self.taking(), project, work)),
            turn: held.and_then(|held| self.kept_from_turn(held, lot.as_deref(), Some(now), listing)),
            check: held.and_then(|held| self.kept_from_check(held, lot.as_deref(), Some(now), listing)),
        }
    }

    /// What keeps the work from the turn where `lot` has it in the work's project ([`turn::standing_of`]), the works of
    /// the lot that have ended left out, so that the work named holds or wants the turn still. A work whose flow has a
    /// block of the lot takes the turn only in the lot, holding its list (`listing`, where one is being written), so
    /// that its check begins on the list it is checked in: else it waits for the turn too, the lot's first work that
    /// has not ended named, or itself where it is the first or no lot has the turn, until the driver writes it the
    /// list. `coming` is as for [`turn::standing_of`].
    fn kept_from_turn(
        &self,
        held: &Brief,
        lot: Option<&[WorkNumber]>,
        coming: Option<Time>,
        listing: Option<&[WorkNumber]>,
    ) -> Option<TurnWait> {
        let going: Option<Vec<WorkNumber>> = lot.map(|lot| {
            (lot.iter().copied())
                .filter(|number| (self.works.get(number)).is_some_and(|held| held.standing == Standing::Going))
                .collect()
        });
        let (number, stood) = (held.head.number, held.turned.now());
        if let Some(wait) = turn::standing_of(going.as_deref(), number, stood, coming) {
            return Some(wait);
        }
        let listed = listing.or(held.lot.as_deref());
        let holds_its_list = lot.is_some_and(|lot| lot.contains(&number) && listed == Some(lot));
        if lot::block_of(&held.flow).is_none() || holds_its_list {
            return None;
        }
        let since = match stood {
            Some(turn::Stood::Wants { since, .. }) => since,
            Some(turn::Stood::Holds { from }) => from,
            None => coming?,
        };
        let holder = (going.as_deref())
            .and_then(<[WorkNumber]>::first)
            .copied()
            // default: a work that no lot of others is before waits for the list it is first in.
            .unwrap_or(number);
        Some(TurnWait {
            holder: holder.0,
            since: since.0,
        })
    }

    /// What keeps the work, which holds the list of `lot`, the lot that has the turn in its project (`listing`, where
    /// it is being written), from beginning a round of its lot's check ([`Driver::keeping_check`]): the first of the
    /// works that keep it, which the walk names as whose the turn is, since the work has held or wanted it. None where
    /// nothing does, or the work does not hold the lot's list. `coming` is as for [`turn::standing_of`].
    fn kept_from_check(
        &self,
        held: &Brief,
        lot: Option<&[WorkNumber]>,
        coming: Option<Time>,
        listing: Option<&[WorkNumber]>,
    ) -> Option<TurnWait> {
        let lot = lot.filter(|lot| lot.contains(&held.head.number))?;
        if listing.or(held.lot.as_deref()) != Some(lot) {
            return None;
        }
        let keeper = *self.keeping_check(held, lot).first()?;
        let since = match held.turned.now() {
            Some(turn::Stood::Holds { from }) => from,
            Some(turn::Stood::Wants { since, .. }) => since,
            None => coming?,
        };
        Some(TurnWait {
            holder: keeper.0,
            since: since.0,
        })
    }

    /// The other works of the lot of this list, which hold it as their latest list and have not ended, in the list's
    /// order.
    fn others_in_lot<'a>(&'a self, held: &'a Brief, list: &'a [WorkNumber]) -> impl Iterator<Item = &'a Brief> + 'a {
        (list.iter())
            .filter(move |number| **number != held.head.number)
            .filter_map(move |number| self.works.get(number))
            .filter(move |other| other.standing == Standing::Going && other.lot.as_deref() == Some(list))
    }

    /// The other works of the lot of this list, which hold it as their latest list and have not ended, that keep the
    /// work from beginning a round of the lot's check, in the list's order (decision a-lot-is-a-datum-the-engine-writes):
    /// the rounds of a lot's check share what they come to, so they are under way together, and the check runs once on
    /// each version of the list. A work whose round of the check before is being stopped keeps it until that round has
    /// ended; one past its check until the driver writes the list anew ([`Driver::give_turns`]), which checks every work
    /// of the lot again ([`lot::Checking::keeps`]). Where none does so and the work's run would begin on a version of
    /// the list that a run of its check ended on ([`lot::Checking::again`]), every other work keeps it, until the list is
    /// written anew: whatever they stand at, that version's check is over for the work.
    fn keeping_check(&self, held: &Brief, list: &[WorkNumber]) -> Vec<WorkNumber> {
        let keeping: Vec<WorkNumber> = (self.others_in_lot(held, list))
            .filter(|other| other.checking.is_some_and(|checking| checking.keeps()))
            .map(|other| other.head.number)
            .collect();
        if !keeping.is_empty() || !held.checking.is_some_and(|checking| checking.again) {
            return keeping;
        }
        (self.others_in_lot(held, list))
            .map(|other| other.head.number)
            .collect()
    }

    /// Whether the driver is to write the list of this lot anew into each of its works, before it gives a round of the
    /// lot's check to one of them, as a work's check would begin now were the turn its, and either its run would begin on
    /// a version of the list that a run of its check ended on, or a work that keeps it is past its check
    /// ([`Driver::keeping_check`]). A work that keeps it only as its round of the check before is being stopped is waited
    /// for.
    fn checks_again(&self, lot: &[WorkNumber]) -> bool {
        (lot.iter()).filter_map(|number| self.works.get(number)).any(|held| {
            let Some(checking) = held.checking else {
                return false;
            };
            let begins = matches!(checking.check, lot::Check::ToRun { begins: true });
            if !begins || held.standing != Standing::Going || held.lot.as_deref() != Some(lot) {
                return false;
            }
            let keeping = self.keeping_check(held, lot);
            (checking.again && !keeping.is_empty())
                || (keeping.iter()).any(|number| {
                    (self.works.get(number).and_then(|other| other.checking))
                        .is_some_and(|other| other.check == lot::Check::Past)
                })
        })
    }

    /// Whether a running check fixed its base before main moved. A lot with a merge in flight is settled by its merge.
    fn checks_old_main(&self, project: Option<&str>, lot: &[WorkNumber]) -> bool {
        let Some(current) = project.and_then(|project| self.main_read.get(project)) else {
            return false;
        };
        let members = || lot.iter().filter_map(|number| self.works.whole(number));
        if members()
            .any(|held| held.work.merge_may_have_landed() || held.work.records.ending_round(held.flow.flow.ending()))
        {
            return false;
        }
        members().any(|held| {
            if !held
                .checking
                .is_some_and(|checking| checking.check == lot::Check::UnderWay)
                || held.lot.as_deref() != Some(lot)
            {
                return false;
            }
            let records = &held.work.records;
            records.unended_runs().into_iter().any(|run| {
                if !records.run_open(run)
                    || !records
                        .started_of(run)
                        .is_some_and(|started| decide::checks_a_lot(&held.flow.flow, &started.cell))
                {
                    return false;
                }
                let (round, _) = records.rounds_of(run);
                lot::adopted_main(&held.flow, &held.work, run, round)
                    .zip(main_head(&held.flow, current))
                    .is_some_and(|(adopted, current)| adopted != current)
            })
        })
    }

    /// Whether a work of this lot, holding its list, has a round of the lot's check under way while another, holding it
    /// too, is past its check: as the driver opens, the round under way is to be given again, and no round of the other
    /// is, which the rounds of the lot's check would wait for ([`Driver::check_again`]).
    fn checked_apart(&self, lot: &[WorkNumber]) -> bool {
        let stands = |is: fn(lot::Check) -> bool| {
            (lot.iter()).filter_map(|number| self.works.get(number)).any(|held| {
                held.standing == Standing::Going
                    && held.lot.as_deref() == Some(lot)
                    && held.checking.is_some_and(|checking| is(checking.check))
            })
        };
        stands(|check| check == lot::Check::UnderWay) && stands(|check| check == lot::Check::Past)
    }

    /// Whether a work of this lot, holding its list, has a round of the lot's check under way while a work the list
    /// names has merged or may be merging: as the driver opens, the round under way would wait for the entry of a work
    /// whose round of the check is not given again.
    fn merges_apart(&self, lot: &[WorkNumber]) -> bool {
        let checking = (lot.iter()).filter_map(|number| self.works.get(number)).any(|held| {
            held.standing == Standing::Going
                && held.lot.as_deref() == Some(lot)
                && (held.checking).is_some_and(|checking| checking.check == lot::Check::UnderWay)
        });
        checking
            && (lot.iter())
                .filter_map(|number| self.works.seen(number))
                .any(|seen| seen.brief().standing == Standing::Ended(End::Merged) || seen.gone().merge_may_have_landed)
    }

    /// Writes into each work still going of a lot [`Driver::merges_apart`] found the list without the works that have
    /// merged, once no work of it holds the turn with a merge request that may be on main, and gives what is to be done.
    fn list_without_merged(&mut self, now: Time) -> Result<Vec<Todo>, Fault> {
        let mut todos = Vec::new();
        for lot in self.merging_apart.clone() {
            let going =
                |number: &WorkNumber| (self.works.going(number)).filter(|held| held.standing == Standing::Going);
            let merging = (lot.iter()).filter_map(going).any(|held| {
                matches!(held.turned.now(), Some(turn::Stood::Holds { .. })) && held.work.merge_may_have_landed()
            });
            if merging {
                continue;
            }
            let left: Vec<WorkNumber> = (lot.iter())
                .filter(|number| going(number).is_some_and(|held| !held.work.merge_may_have_landed()))
                .copied()
                .collect();
            todos.extend(self.write_list_anew(now, &lot, &left, true)?);
        }
        Ok(todos)
    }

    /// The lot that has the turn to check and merge in the project, in the order its commits are made ([`lot::choose`]),
    /// as the works of the project stand and as many as its declaration lets be in one lot: none where no work of it
    /// holds or wants the turn.
    fn lot_in(&self, project: Option<&str>) -> Option<Vec<WorkNumber>> {
        let most = project
            .and_then(|project| self.lot_most.get(project))
            .copied()
            // default: a project whose declaration was not read usable yet, or items of no project, check one work at
            // a time, as where none is declared.
            .unwrap_or(1);
        // A work that merged and settled is read where a list of the lot still names it, for it stands there as landed.
        let settled: BTreeSet<WorkNumber> = (self.works.unsettled())
            .filter(|held| held.item.project.as_deref() == project)
            .flat_map(|held| held.lot.iter().flatten().copied())
            .filter(|number| !self.works.is_unsettled(number))
            .collect();
        let stopping = self.stopping().is_some();
        let landed = (settled.iter())
            .filter_map(|number| self.works.seen(number))
            .filter(|seen| {
                let brief = seen.brief();
                brief.item.project.as_deref() == project
                    && (!stopping
                        || self.stop_queue.contains(&brief.head.number)
                        || brief.standing == Standing::Ended(End::Merged))
            })
            .map(|seen| seen.brief().stands(seen.gone().merge_may_have_landed));
        let works: Vec<lot::Stands> = (self.works.unsettled())
            .filter(|held| held.item.project.as_deref() == project)
            // Keep a round already under way and the commits that landed. A work awaiting help
            // or arriving after the stop must not hold a lot that the engine can still finish.
            .filter(|held| {
                !stopping
                    || self.stop_queue.contains(&held.head.number)
                    || held.standing == Standing::Ended(End::Merged)
                    || held.work.records.any_round_unended()
            })
            // A work about to be sent back on what its check before the turn found is in no new lot.
            .filter(|held| matches!(held.turned.now(), Some(turn::Stood::Holds { .. })) || !self.sent_back(held))
            .map(|held| held.stands(held.work.merge_may_have_landed()))
            .chain(landed)
            .collect();
        if project.is_some_and(|p| {
            self.batches_started.contains(p)
                || (self.batches_declared.contains(p) && self.root_for(p, flow::Root::Batch).is_some())
        }) {
            let draining: Vec<_> = works
                .into_iter()
                .filter(|w| {
                    matches!(w.stood, Some(turn::Stood::Holds { .. }))
                        || w.landed
                        || self
                            .works
                            .going(&w.number)
                            .is_some_and(|h| h.work.merge_may_have_landed() && !mq::batches(&h.flow, &h.work))
                })
                .collect();
            return lot::choose(&draining, most);
        }
        lot::choose(&works, most)
    }

    /// The lot that would follow `turn`, the lot that has the turn of the project ([`lot::following`]).
    fn lot_after(&self, project: Option<&str>, turn: &[WorkNumber]) -> Vec<WorkNumber> {
        let most = project
            .and_then(|project| self.lot_most.get(project))
            .copied()
            // default: as the lot that has the turn is chosen ([`Driver::lot_in`]).
            .unwrap_or(1);
        let works: Vec<lot::Stands> = (self.works.unsettled())
            .filter(|held| held.item.project.as_deref() == project)
            // As in the lot that has the turn ([`Driver::lot_in`]).
            .filter(|held| !self.sent_back(held))
            .map(|held| held.stands(held.work.merge_may_have_landed()))
            .collect();
        lot::following(&works, turn, most)
    }

    /// Asks the early run of the lot after `turn`, a lot just given the turn of a project whose declaration names
    /// workflows to run ahead: written into the first work of that lot whose check before its turn is not running, where
    /// its check is still to run or no list was ever written into it. A work that comes to want the turn afterwards asks nothing.
    fn run_ahead(&mut self, now: Time, turn: &[WorkNumber]) -> Result<Vec<Todo>, Fault> {
        let project = (turn.first()).and_then(|number| self.works.get(number)?.item.project.clone());
        if self.stopping().is_some()
            || !project
                .as_ref()
                .is_some_and(|project| self.runs_ahead.contains(project))
        {
            return Ok(Vec::new());
        }
        let next = self.lot_after(project.as_deref(), turn);
        // A write into a work whose check before its turn is running would stop that check: the next one asks.
        let asks = next
            .iter()
            .find(|n| self.works.get(n).is_some_and(|held| !held.precheck.running()));
        let Some((&first, held)) = asks.and_then(|first| Some((first, self.works.get(first)?))) else {
            return Ok(Vec::new());
        };
        let past = held
            .checking
            .is_some_and(|checking| !matches!(checking.check, lot::Check::ToRun { .. }));
        let asked = ahead::Ahead {
            turn: turn.to_vec(),
            next,
        };
        match ahead::write(&held.flow, Some(&asked)) {
            Some(event) if !past => self.step_listing(now, first, event, turn, true),
            _ => Ok(Vec::new()),
        }
    }

    /// Withdraws each early run asked for that is no longer of what is checked next: it stays while the lot that has
    /// the turn begins with the works it runs, or is still the one it was asked beside and every work it runs still
    /// waits for the turn.
    fn withdraw_ahead(&mut self, now: Time) -> Result<Vec<Todo>, Fault> {
        let turns = self.turns();
        let stale: Vec<(WorkNumber, Event)> = (self.works.unsettled())
            // A withdrawal that would stop a check before the turn waits for it to end.
            .filter(|held| held.standing == Standing::Going && !held.precheck.running())
            .filter_map(|held| {
                let asked = held.ahead.as_ref()?;
                let turn = turns.get(&held.item.project);
                let waits = |number: &WorkNumber| {
                    (self.works.get(number)).is_some_and(|held| {
                        held.standing == Standing::Going
                            && matches!(held.turned.now(), Some(turn::Stood::Wants { passed_over: false, .. }))
                    })
                };
                let kept = turn.is_some_and(|turn| {
                    turn.starts_with(&asked.next) || (*turn == asked.turn && asked.next.iter().all(waits))
                });
                let event = ahead::write(&held.flow, None).filter(|_| !kept)?;
                Some((held.head.number, event))
            })
            .collect();
        let mut todos = Vec::new();
        for (number, event) in stale {
            let lot = (self.works.get(&number))
                .and_then(|held| turns.get(&held.item.project).cloned())
                // default: a project where no work holds or wants the turn has no lot that keeps any from it.
                .unwrap_or_default();
            todos.extend(self.step_listing(now, number, event, &lot, true)?);
        }
        Ok(todos)
    }

    /// The works the early run or the check before its turn that the work asks for names, its own among them, each with its item and its records as kept:
    /// what the engine's act that starts the runs reads of them. None where it asks for none. A work beneath may have
    /// landed and settled by then, so its records are read again where they were let go.
    pub fn ahead_works(&self, work: WorkNumber) -> BTreeMap<WorkNumber, (ItemNumber, Arc<Work>)> {
        let Some(held) = self.works.get(&work) else {
            return BTreeMap::new();
        };
        if held.on.root_role() == Some(flow::Root::Batch) {
            let Some(root) = self.whole(work) else {
                return BTreeMap::new();
            };
            let members = mq::open(&root.flow, &root.work)
                // default: Gather itself refuses a broken snapshot.
                .ok()
                .flatten()
                .map(|b| b.works)
                .or_else(|| {
                    // default: an unreadable queue is refused by Gather itself.
                    mq::source(&root.flow, "queue").and_then(|block| mq::read(&root.work, &block).ok().flatten())
                })
                // default: there is nothing to lend before a queue or batch exists.
                .unwrap_or_default();
            return members
                .into_iter()
                .take(12)
                .filter_map(|m| {
                    let n = WorkNumber(m.work);
                    let held = self.whole(n)?;
                    Some((n, (held.item.number, Arc::new(held.work.clone()))))
                })
                .collect();
        }
        let early = (held.ahead.iter()).flat_map(|asked| asked.turn.iter().chain(&asked.next));
        // The check before the turn reads the works beneath and its own.
        let before = (held.precheck.open.iter())
            .flat_map(|ask| ask.base.iter().map(|(number, _)| number).chain([&held.head.number]));
        early
            .chain(before)
            .filter_map(|number| {
                let held = self.whole(*number)?;
                Some((*number, (held.item.number, Arc::new(held.work.clone()))))
            })
            .collect()
    }

    /// Whether the work has landed on main with this head: one that landed with another head left what a commit of
    /// this one held off main.
    fn has_landed(&self, (number, head): &(WorkNumber, String)) -> bool {
        (self.works.get(number)).is_some_and(|held| {
            held.standing == Standing::Ended(End::Merged) && held.precheck.head.as_ref() == Some(head)
        })
    }

    /// Whether the work is to be sent back on what a check before its turn found, or is being: its check failed on top
    /// of works that have all landed since.
    fn sent_back(&self, held: &Held) -> bool {
        (held.precheck.open.as_ref()).is_some_and(|ask| ask.kind == precheck::Kind::Deliver)
            || (held.precheck.open.is_none()
                && (held.precheck.red.as_ref())
                    .is_some_and(|red| !red.base.is_empty() && red.base.iter().all(|beneath| self.has_landed(beneath))))
    }

    /// Asks each work whose check before its turn failed on works that have landed to be sent back.
    fn send_back_prechecked(&mut self, now: Time) -> Result<Vec<Todo>, Fault> {
        let stopping = self.stopping().is_some();
        let asks: Vec<(WorkNumber, Event)> = (self.works.unsettled())
            .filter(|held| held.standing == Standing::Going && held.precheck.open.is_none() && self.sent_back(held))
            // A stop waits for the works in line when it was asked, and one in no lot would never leave the line.
            .filter(|held| !stopping || self.stop_queue.contains(&held.head.number))
            .filter_map(|held| {
                let red = held.precheck.red.clone()?;
                let ask = precheck::Ask {
                    kind: precheck::Kind::Deliver,
                    main: String::new(),
                    ..red
                };
                Some((held.head.number, precheck::write(&held.flow, Some(&ask))?))
            })
            .collect();
        self.write_prechecks(now, asks)
    }

    /// Stops the check before its turn that is running of each of these works, a lot that has the turn. Where every
    /// work beneath has landed with the head checked, or there is none, and a run of the act has begun on the ask, the
    /// work's check is asked to follow that run (decision
    /// a-waiting-work-is-checked-on-top-of-the-lot-being-checked); otherwise the run is withdrawn.
    fn withdraw_prechecks(&mut self, now: Time, works: &[WorkNumber]) -> Result<Vec<Todo>, Fault> {
        let mut asks = Vec::new();
        for held in works.iter().filter_map(|number| self.works.whole(number)) {
            let Some(open) = (held.precheck.open.as_ref()).filter(|_| held.standing == Standing::Going) else {
                continue;
            };
            if open.kind != precheck::Kind::Run {
                continue;
            }
            let follow = match open.base.iter().all(|beneath| self.has_landed(beneath)) {
                // default: records that cannot be read name no run to follow, and the run is withdrawn.
                true => precheck::follow_of(&held.flow, &held.work).ok().flatten(),
                false => None,
            };
            if let Some(event) = precheck::write(&held.flow, follow.as_ref()) {
                asks.push((held.head.number, event));
            }
        }
        self.write_prechecks(now, asks)
    }

    /// Withdraws each run followed of a work that has left the lot that has the turn, or whose head has moved: nothing
    /// reads what it finds. The check's round told to stop cancels the runs; where none is, they run to their end.
    fn withdraw_follows(&mut self, now: Time) -> Result<Vec<Todo>, Fault> {
        let turns = self.turns();
        let asks: Vec<(WorkNumber, Event)> = (self.works.unsettled())
            .filter(|held| held.standing == Standing::Going)
            .filter(|held| {
                let Some(open) =
                    (held.precheck.open.as_ref()).filter(|open| matches!(open.kind, precheck::Kind::Follow { .. }))
                else {
                    return false;
                };
                let turn = turns.get(&held.item.project);
                held.precheck.head.as_ref() != Some(&open.head)
                    || !turn.is_some_and(|turn| turn.contains(&held.head.number))
            })
            .filter_map(|held| Some((held.head.number, precheck::write(&held.flow, None)?)))
            .collect();
        self.write_prechecks(now, asks)
    }

    /// Writes each work its ask, in the room the project's lot leaves it.
    fn write_prechecks(&mut self, now: Time, asks: Vec<(WorkNumber, Event)>) -> Result<Vec<Todo>, Fault> {
        let mut todos = Vec::new();
        for (number, event) in asks {
            let lot = (self.works.get(&number))
                .and_then(|held| self.lot_in(held.item.project.as_deref()))
                // default: a project where no work holds or wants the turn has no lot that keeps any from it.
                .unwrap_or_default();
            todos.extend(self.step_listing(now, number, event, &lot, true)?);
        }
        Ok(todos)
    }

    /// Asks, of each project that has waiting works checked before their turn, the check of the works next in line that
    /// have none of their head on what has the turn, as many at once as the project declares.
    fn ask_prechecks(&mut self, now: Time) -> Result<Vec<Todo>, Fault> {
        if self.stopping().is_some() || self.precheck_most.is_empty() {
            return Ok(Vec::new());
        }
        self.forget_main();
        let mut asks = Vec::new();
        for (project, most) in &self.precheck_most {
            let Some(turn) = self.lot_in(Some(project)) else {
                continue;
            };
            let base: Option<Vec<(WorkNumber, String)>> = (turn.iter())
                .filter(|number| {
                    (self.works.get(number)).is_none_or(|held| held.standing != Standing::Ended(End::Merged))
                })
                .map(|number| Some((*number, self.works.get(number)?.precheck.head.clone()?)))
                .collect();
            let Some(base) = base.filter(|base| !base.is_empty()) else {
                continue;
            };
            // The commits of a run leave out each landed work, so main has to have been read since the last landed.
            let main = self.main_read.get(project);
            let of_project = || (self.works.unsettled()).filter(|held| held.item.project.as_ref() == Some(project));
            let stands: Vec<lot::Stands> = of_project()
                .map(|held| held.stands(held.work.merge_may_have_landed()))
                .collect();
            let items = self.standings();
            let goes_on = |held: &Held| {
                !decide::paused(&held.work.records)
                    && matches!(items.standing(held.item.number), store::standing::ItemStanding::Running)
            };
            // An ask of a work that cannot go on, with no round under way, runs nothing and would keep its place among
            // those checked at once: it is withdrawn, and asked again once the work goes on.
            let mut running = 0;
            for held in of_project().filter(|held| held.standing == Standing::Going && held.precheck.running()) {
                let followed = (held.precheck.open.as_ref())
                    .is_some_and(|open| matches!(open.kind, precheck::Kind::Follow { .. }));
                if followed || goes_on(held) || held.work.records.any_round_unended() {
                    running += 1;
                } else if let Some(event) = precheck::write(&held.flow, None) {
                    asks.push((held.head.number, event));
                }
            }
            let can_land = |beneath @ (number, head): &(WorkNumber, String)| {
                self.has_landed(beneath)
                    || (turn.contains(number)
                        && (self.works.get(number)).is_some_and(|held| held.precheck.head.as_ref() == Some(head)))
            };
            let Some(main) = main else {
                continue;
            };
            for number in lot::following(&stands, &turn, usize::MAX) {
                let Some(held) = self.works.going(&number) else {
                    continue;
                };
                let waits = held.standing == Standing::Going
                    && goes_on(held)
                    && matches!(held.turned.now(), Some(turn::Stood::Wants { passed_over: false, .. }));
                let (true, Some(head)) = (waits, held.precheck.head.clone()) else {
                    continue;
                };
                let stood = &held.precheck;
                let replaces = match &stood.open {
                    Some(open) if open.kind != precheck::Kind::Run || open.base.iter().all(can_land) => continue,
                    Some(_) => true,
                    None => false,
                };
                // A failure on works that may yet land waits for them; on works that will not, the work is checked on
                // main alone, which says whether the failure is its own.
                let on = match &stood.red {
                    Some(red) if red.base.iter().all(can_land) => continue,
                    Some(_) => Vec::new(),
                    None => base.clone(),
                };
                let Some(main) = main_head(&held.flow, main) else {
                    continue;
                };
                let ask = precheck::Ask {
                    kind: precheck::Kind::Run,
                    head,
                    base: on,
                    main,
                };
                if stood.asked.iter().any(|asked| asked.same_commits(&ask)) || (!replaces && running >= *most) {
                    continue;
                }
                if let Some(event) = precheck::write(&held.flow, Some(&ask)) {
                    running += usize::from(!replaces);
                    asks.push((number, event));
                }
            }
        }
        self.write_prechecks(now, asks)
    }

    /// Writes into each work main has kept out often enough, and whose records do not yet say it, that it leads (module
    /// `merge_first`), and gives what is to be done.
    fn merge_first(&mut self, now: Time) -> Result<Vec<Todo>, Fault> {
        let due: Vec<(WorkNumber, engine::Event)> = (self.works.unsettled())
            .filter(|held| held.leads_due)
            .filter_map(|held| {
                let number = held.head.number;
                Some((number, merge_first::write(&held.flow, merge_first::LEADS)?))
            })
            .collect();
        let mut todos = Vec::new();
        for (number, event) in due {
            let from = match &event {
                engine::Event::Wrote { block, .. } => Source::OutsideWrite { block: block.clone() },
                _ => Source::Slot,
            };
            self.step_one(now, number, (from, event), false, &mut todos)?;
        }
        Ok(todos)
    }

    /// The lot the work is in now: the list the driver wrote into it, in the order its commits are made, where that list
    /// is the lot that has the turn to check and merge in the work's project as `at_once` has it, with the place of the
    /// list's version. None where the work has no list, or waits outside the lot that has the turn, whose list
    /// [`Driver::lot_of`] names for it: so does a work whose check left its lot, for the lot made anew has not the work.
    pub fn own_lot(&self, work: WorkNumber, at_once: &AtOnce) -> Option<OwnLot> {
        let held = self.works.get(&work)?;
        let (own, at) = held.lot.as_ref().zip(held.lot_at)?;
        (at_once.lot_of(held.item.project.as_deref()) == Some(own.as_slice()))
            .then(|| OwnLot { works: own.clone(), at })
    }

    /// The works of the lot that has the turn to check and merge in the work's project and have not ended, in the order
    /// their commits are made: whom the page names as holding the turn, using the lot already read in `at_once`.
    pub fn lot_of(&self, work: WorkNumber, at_once: &AtOnce) -> Vec<WorkNumber> {
        let Some(held) = self.works.get(&work) else {
            return Vec::new();
        };
        let Some(lot) = at_once.lot_of(held.item.project.as_deref()) else {
            return Vec::new();
        };
        // A work of the lot that other works of it keep from beginning a round waits for those. One whose round of the
        // check is under way waits for none: what keeps it keeps only the run that would begin as that round hands in.
        let under_way = (held.checking)
            .is_some_and(|checking| matches!(checking.check, lot::Check::UnderWay | lot::Check::Stopping));
        if !under_way && self.kept_from_check(held, Some(lot), None, None).is_some() {
            return self.keeping_check(held, lot);
        }
        (lot.iter().copied())
            .filter(|number| (self.works.get(number)).is_some_and(|held| held.standing == Standing::Going))
            .collect()
    }

    /// Each project that has a work, with the lot that has the turn to check and merge in it where a work of it holds or
    /// wants the turn.
    fn turns(&self) -> BTreeMap<Option<String>, Vec<WorkNumber>> {
        let projects: BTreeSet<Option<String>> = self.works.unsettled().map(|held| held.item.project.clone()).collect();
        (projects.into_iter())
            .filter_map(|project| self.lot_in(project.as_deref()).map(|lot| (project, lot)))
            .collect()
    }

    /// The room the engine leaves a work ([`Driver::room`], a slot given where one of its project is free), as what
    /// holds every work at once says.
    pub fn room_at(&self, work: WorkNumber, at_once: &AtOnce) -> Room {
        let held = self.works.get(&work);
        let project = held.and_then(|held| held.item.project.as_deref());
        let lot = at_once.lot_of(project);
        Room {
            slot: self.slot_free(&at_once.taking, project, Some(work)),
            turn: held.and_then(|held| self.kept_from_turn(held, lot, None, None)),
            check: held.and_then(|held| self.kept_from_check(held, lot, None, None)),
        }
    }

    /// Gives the turn and the free slots away ([`Driver::give_away`]) after something that was kept, and tells the
    /// architect of each project what happened in it since the last call that kept something ([`Driver::notice`]),
    /// adding what is to be done to these todos; where that fails, the driver stops, what was asked having been kept,
    /// and the fault is given.
    fn filled(&mut self, now: Time, todos: Vec<Todo>) -> Result<Vec<Todo>, Fault> {
        match self.finish_todos(now, todos) {
            Ok(todos) => Ok(todos),
            Err(fault) => {
                self.stop(fault.clone(), true);
                Err(fault)
            }
        }
    }

    /// Add the scheduler's and architects' todos before giving the batch.
    fn finish_todos(&mut self, now: Time, mut todos: Vec<Todo>) -> Result<Vec<Todo>, Fault> {
        todos.extend(self.give_away(now)?);
        // A withdrawal during Gather can cancel the very round its return just
        // requested. Nobody received it, so acknowledge the stop here.
        let starts: BTreeSet<_> = todos
            .iter()
            .filter_map(|t| match t.effect {
                Effect::Round { run, .. } => Some((t.work, run)),
                _ => None,
            })
            .collect();
        let cancelled: BTreeSet<_> = todos
            .iter()
            .filter_map(|t| match t.effect {
                Effect::Stop { run } if starts.contains(&(t.work, run)) => Some((t.work, run)),
                _ => None,
            })
            .collect();
        if !cancelled.is_empty() {
            todos.retain(|t| match t.effect {
                Effect::Round { run, .. } | Effect::Stop { run } => !cancelled.contains(&(t.work, run)),
                _ => true,
            });
            for (number, run) in cancelled {
                let returned = Event::Returned {
                    run,
                    came: engine::Came::default(),
                    spent: engine::Spent::NOTHING,
                };
                self.step_one(now, number, (Source::Carrier, returned), false, &mut todos)?;
            }
        }
        self.notice(now, &mut todos)?;
        Ok(self.coalesce_reissued_calls(todos))
    }

    /// A call whose result was lost can be requested by more than one step of a batch.
    /// Give the first request and reconsider the call in the next batch.
    fn coalesce_reissued_calls(&self, mut todos: Vec<Todo>) -> Vec<Todo> {
        let mut seen = BTreeSet::new();
        todos.retain(|todo| {
            let Effect::Halt { halt, .. } = &todo.effect else {
                return true;
            };
            let done = (self.works.whole(&todo.work)).is_some_and(|held| held.work.records.done_at(*halt).is_some());
            !done || seen.insert((todo.work, *halt))
        });
        todos
    }

    /// The free slots given away after what happened was kept ([`Driver::filled`]), as the driver's calls that take
    /// something that happened answer.
    fn filled_after(&mut self, now: Time, todos: Vec<Todo>) -> Result<Vec<Todo>, Failed> {
        self.filled(now, todos)
            .map_err(|fault| Failed::Stopped { fault, kept: true })
    }

    /// A change on main and a work joining the project both bring the rule into the work's records.
    /// A project that never asked for the check writes nothing.
    pub fn bring_reach(&mut self, now: Time, todos: &mut Vec<Todo>) -> Result<(), Fault> {
        if self.reach.is_empty() {
            return Ok(());
        }
        let writes: Vec<_> = self
            .works
            .unsettled_numbered()
            .filter(|(_, held)| held.standing == Standing::Going)
            .filter_map(|(number, held)| {
                let rule = self.reach.get(held.item.project.as_ref()?)?;
                let (block, _) = held
                    .flow
                    .blocks
                    .iter()
                    .find(|(_, b)| b.writers.outside.as_deref() == Some("reach_declaration"))?;
                let at = decide::latest_version(&held.work.records, block, None);
                if (at.is_none() && rule.is_empty()) || version_says(&held.work, block, at, rule) {
                    return None;
                }
                Some((*number, block.clone(), rule.clone()))
            })
            .collect();
        for (number, block, content) in writes {
            let source = Source::OutsideWrite { block: block.clone() };
            let event = Event::Wrote {
                block,
                by: Outsider::Outside,
                content,
                matters: true,
                value: None,
            };
            self.step_one(now, number, (source, event), false, todos)?;
        }
        Ok(())
    }

    /// Gives each project's turn to check and merge to the works of the lot that has it, each where it wants it and does
    /// not hold it yet, and then the free slots ([`Driver::fill`]), and gives what is to be done. The turn is given first,
    /// for a work that is given it may begin a round that takes a slot.
    fn give_away(&mut self, now: Time) -> Result<Vec<Todo>, Fault> {
        let mut todos = Vec::new();
        self.sync_queues(now, &mut todos)?;
        todos.extend(self.merge_first(now)?);
        todos.extend(self.give_turns(now)?);
        todos.extend(self.fill(now)?);
        Ok(todos)
    }

    /// Gives each project's turn to check and merge to the lot whose turn it is ([`Driver::lot_in`]). Each work of the
    /// lot that has not ended is written the list, where its latest list of a lot names other works or none
    /// ([`lot::written`]), which begins its check on the list and stops one under way on another; one that is written
    /// nothing and has no round under way is looked at. Either is in the room the engine leaves it, which begins its
    /// round if nothing else holds it back. Each is written or looked at once, so that one that begins no round does not
    /// keep another from being looked at; the lot is chosen again after each, as the work then stands. Before any of
    /// that, where a work of a lot would begin a round of the lot's check while another of it is past its own, or on a
    /// version of the list that a run of its check ended on ([`Driver::checks_again`]), the list is written anew into
    /// each work of the lot ([`Driver::check_again`]), once in a call.
    fn give_turns(&mut self, now: Time) -> Result<Vec<Todo>, Fault> {
        let mut todos = Vec::new();
        let mut looked = BTreeSet::new();
        let mut checked_again: BTreeSet<Vec<WorkNumber>> = BTreeSet::new();
        // Before any list of a new lot is written, so that a work of it cancels its runs before its check begins.
        todos.extend(self.withdraw_ahead(now)?);
        todos.extend(self.send_back_prechecked(now)?);
        todos.extend(self.list_without_merged(now)?);
        loop {
            // A lot's check waits for no check before a turn: those of its works are stopped before any of them goes on,
            // whether its list is written now or was written before.
            for lot in self.turns().into_values() {
                todos.extend(self.withdraw_prechecks(now, &lot)?);
            }
            todos.extend(self.withdraw_follows(now)?);
            let again = self.turns().into_iter().find(|(project, lot)| {
                !checked_again.contains(lot)
                    && (self.checks_old_main(project.as_deref(), lot) || self.checks_again(lot))
            });
            if let Some((_, lot)) = again {
                todos.extend(self.check_again(now, &lot, true)?);
                checked_again.insert(lot);
                continue;
            }
            let next = (self.turns().into_values()).find_map(|lot| {
                // While all members are paused there is no new list to check. In particular,
                // acknowledgements of stopped rounds can come one at a time on restart.
                if !lot.iter().any(|n| {
                    self.works
                        .going(n)
                        .is_some_and(|held| held.standing == Standing::Going && !decide::paused(&held.work.records))
                }) {
                    return None;
                }
                lot.iter().find_map(|number| {
                    let held = (self.works.going(number))
                        .filter(|held| held.standing == Standing::Going && !looked.contains(number))?;
                    let event = match lot::written(&held.flow, &held.work, &lot) {
                        Some(written) => written,
                        None if !held.work.records.any_round_unended() => Event::Look,
                        None => return None,
                    };
                    Some((*number, event, lot.clone()))
                })
            });
            let Some((number, event, lot)) = next else {
                break;
            };
            looked.insert(number);
            // A lot no work of which holds its list yet is given the turn now.
            let new = !matches!(event, Event::Look)
                && (lot.iter()).all(|n| self.works.get(n).is_none_or(|held| held.lot.as_ref() != Some(&lot)));
            todos.extend(self.step_listing(now, number, event, &lot, true)?);
            if new {
                todos.extend(self.run_ahead(now, &lot)?);
            }
        }
        // After the early run is asked, whose write would stop a check already begun.
        todos.extend(self.ask_prechecks(now)?);
        Ok(todos)
    }

    /// Writes the list of this lot anew, the same works in the same order, into each of its works that has not ended
    /// and holds it, and gives what is to be done: a version new to the lot's check, which stops the acts under way for
    /// the list before and checks every work of the lot again, their rounds under way together (decision
    /// a-lot-is-a-datum-the-engine-writes). The works whose round of the check is under way are written first, each in
    /// the list's order: the write stops that round, which then keeps every other work's check from beginning until it
    /// has ended ([`Driver::keeping_check`]), so that no round of the new check begins beside a round of the check
    /// before that is not stopped yet. Each is written in the room the engine leaves it, in which a work of the lot not
    /// written yet and past its check keeps its check from beginning too: the rounds begin as the works are looked at
    /// once all are written. Where `slot`, a slot may be given.
    fn check_again(&mut self, now: Time, lot: &[WorkNumber], slot: bool) -> Result<Vec<Todo>, Fault> {
        self.write_list_anew(now, lot, lot, slot)
    }

    /// [`Driver::check_again`], writing `list` into each work of `lot` that has not ended and holds it.
    fn write_list_anew(
        &mut self,
        now: Time,
        lot: &[WorkNumber],
        list: &[WorkNumber],
        slot: bool,
    ) -> Result<Vec<Todo>, Fault> {
        // Listed anew for whatever reason, the lot no longer waits to be listed without its merged works.
        self.merging_apart.remove(lot);
        let mut todos = Vec::new();
        let (first, rest): (Vec<WorkNumber>, Vec<WorkNumber>) = lot.iter().partition(|number| {
            (self.works.get(number).and_then(|held| held.checking))
                .is_some_and(|checking| checking.check == lot::Check::UnderWay)
        });
        for number in first.iter().chain(&rest) {
            let Some(event) = (self.works.get(number))
                .filter(|held| held.standing == Standing::Going && held.lot.as_deref() == Some(lot))
                .and_then(|held| lot::write(&held.flow, list))
            else {
                continue;
            };
            todos.extend(self.step_listing(now, *number, event, list, slot)?);
        }
        Ok(todos)
    }

    /// Takes the event of the work, a write of the list of `lot` or a look, in the room the engine leaves it as that
    /// list is written ([`Driver::room_listing`]), and gives what is to be done; what the work refuses pauses it.
    fn step_listing(
        &mut self,
        now: Time,
        number: WorkNumber,
        event: Event,
        lot: &[WorkNumber],
        slot: bool,
    ) -> Result<Vec<Todo>, Fault> {
        let from = match &event {
            Event::Wrote { block, .. } => Source::OutsideWrite { block: block.clone() },
            _ => Source::Slot,
        };
        let room = self.room_listing(Some(number), slot, now, Some(lot));
        let gate = self.gate_of(number);
        let Some(change) = self.works.get_mut(&number) else {
            return Ok(Vec::new());
        };
        let held = &mut *change.held;
        let leave = (room, gate.clone());
        let paused = match step(
            self.store.as_mut(),
            held,
            self.policy.as_ref(),
            now,
            event,
            (room, gate),
            None,
        ) {
            Ok((effects, _)) => return Ok(effects.into_iter().map(|effect| held.todo(effect)).collect()),
            Err(StepFailed::Store(fault)) => return Err(Fault::Store(fault)),
            // What the work refuses pauses it, and nothing else: the others are given their turn and slots.
            Err(StepFailed::Refused(refused)) => pause_refused_in(
                self.store.as_mut(),
                held,
                self.policy.as_ref(),
                now,
                &from,
                &refused,
                leave,
            ),
            Err(StepFailed::Unsaved(fault)) => {
                pause_unsaved_in(self.store.as_mut(), held, self.policy.as_ref(), now, &fault, leave)
            }
        };
        paused.map_err(Fault::Store)
    }

    /// Gives each free slot of a project to the first of the project's works in the engine's order that may take one,
    /// and gives what is to be done. First each work's block of whether it runs is brought up to date
    /// ([`Driver::bring_running`]) and each work's slot kept as what it holds says ([`Driver::settle_slots`]). Then a
    /// slot goes to a work that has begun a round that takes one, runs and waits for no items, whatever it does next,
    /// before one the walk would begin a round that takes one of; the work whose round met the agents' wait first
    /// before the others of its pass, where the wait lets one round go first; and then each in the order of the items of
    /// its project ([`Driver::places`]). A work whose project has no slot free is passed over, whatever another project
    /// has free. A work given a slot is stepped on the give, and keeps it; each is given one once in a call, so that one
    /// that turns out to begin no round does not take the turn of the others.
    fn fill(&mut self, now: Time) -> Result<Vec<Todo>, Fault> {
        let mut todos = Vec::new();
        self.bring_running(now, &mut todos)?;
        self.settle_slots(now, &mut todos)?;
        let mut looked = BTreeSet::new();
        let first = first_turns(self.agents_wait().as_ref(), None);
        let places = self.places(&self.standings());
        loop {
            let waiting = self.room(None, false, now);
            let taking = self.taking();
            let next = (self.works.unsettled())
                .filter(|held| held.standing == Standing::Going && held.on.installed())
                .filter(|held| !looked.contains(&held.head.number) && !taking.contains(&held.head.number))
                .filter(|held| self.slot_free(&taking, held.item.project.as_deref(), None))
                .filter_map(|held| {
                    let goes_on = goes_on_begun(held);
                    let waits = || engine::held(&held.flow, &held.work, waiting) == Some(Holder::Slot);
                    (goes_on || waits()).then_some((held, goes_on))
                })
                .min_by_key(|(held, goes_on)| {
                    let number = held.head.number;
                    // default: a work of no project's order comes after every work of one.
                    let place = places.get(&number).copied().unwrap_or(usize::MAX);
                    (!goes_on, !first.contains(&number), place, number)
                })
                .map(|(held, _)| held.head.number);
            let Some(number) = next else {
                break;
            };
            looked.insert(number);
            let (room, gate) = (self.room(Some(number), true, now), self.gate_of(number));
            let Some(change) = self.works.get_mut(&number) else {
                break;
            };
            let held = &mut *change.held;
            let leave = (room, gate.clone());
            let given = Event::SlotHeld { holds: true };
            let paused = match step(
                self.store.as_mut(),
                held,
                self.policy.as_ref(),
                now,
                given,
                (room, gate),
                None,
            ) {
                Ok((effects, _)) => {
                    todos.extend(effects.into_iter().map(|effect| held.todo(effect)));
                    continue;
                }
                Err(StepFailed::Store(fault)) => return Err(Fault::Store(fault)),
                // What the work refuses pauses it, and nothing else: the others are given their turn and slots.
                Err(StepFailed::Refused(refused)) => pause_refused_in(
                    self.store.as_mut(),
                    held,
                    self.policy.as_ref(),
                    now,
                    &Source::Slot,
                    &refused,
                    leave,
                ),
                Err(StepFailed::Unsaved(fault)) => {
                    pause_unsaved_in(self.store.as_mut(), held, self.policy.as_ref(), now, &fault, leave)
                }
            };
            todos.extend(paused.map_err(Fault::Store)?);
        }
        Ok(todos)
    }

    /// Stops the driver.
    fn stop(&mut self, fault: Fault, kept: bool) -> Failed {
        self.fault = Some(fault.clone());
        Failed::Stopped { fault, kept }
    }

    /// The write that brings the work's [`DEPENDENCIES`] block to say what it is to say, where it says otherwise.
    fn wanted(&self, held: &Held) -> Option<Event> {
        self.block(&held.flow, &held.item.depends_on, &held.work)
    }

    /// The write of the flow's [`DEPENDENCIES`] block, for a work whose item depends on these items, that makes it
    /// say whether they have all ended and how each stands, in the words its definition gives (`writes`); none where
    /// the flow has no such block, or the block says so already.
    fn block(&self, flow: &Compiled, depends_on: &[ItemNumber], work: &Work) -> Option<Event> {
        block_waiting_for(flow, &self.dependencies(depends_on), work)
    }
}

/// An item the work's item depends on, as the work's block of [`DEPENDENCIES`] says it: its number, its title where the
/// driver holds the item (the title as it stands as the block is written), and how its work ended, none while it has
/// not. Built by [`Driver::dependencies`], and for a batch's plan by the same reading of the items the plan holds.
pub(crate) struct Dependency<'a> {
    pub(crate) item: ItemNumber,
    pub(crate) title: Option<&'a str>,
    pub(crate) ended: Option<End>,
}

impl Dependency<'_> {
    /// Whether its work has not ended: the work that depends on it waits for it.
    pub(crate) fn is_open(&self) -> bool {
        self.ended.is_none()
    }
}

/// The items among these whose works have not ended, in their order: the items a work waits for.
pub(crate) fn open_items(dependencies: &[Dependency<'_>]) -> Vec<ItemNumber> {
    (dependencies.iter())
        .filter(|dependency| dependency.is_open())
        .map(|dependency| dependency.item)
        .collect()
}

/// Whether the work goes on by itself: it has not ended, it goes on as a work whose item runs
/// ([`running::goes_on_as_running`]) and the engine's pause does not hold it.
fn goes_on(held: &Held) -> bool {
    held.standing == Standing::Going && running::goes_on_as_running(held) && !decide::paused(&held.work.records)
}

/// Whether the work has begun a round that takes a slot, goes on as a work whose item runs
/// ([`running::goes_on_as_running`]), waits for no items and the engine's pause does not hold it: a work that goes on
/// with what it began, which a free slot goes to whatever it does next ([`Driver::fill`]).
fn goes_on_begun(held: &Held) -> bool {
    !mq::waits(held)
        && begun(&held.flow.flow, &held.work.records)
        && !decide::paused(&held.work.records)
        && running::goes_on_as_running(held)
        && !running::waits_for_items(&held.flow, &held.work)
}

/// Whether the version of the block at this place says `content`; none where there is no such version. A version whose
/// text cannot be read does not say it: whoever asks writes the version anew, which states what the block is to say and
/// is held until the store has it.
pub(crate) fn version_says(work: &Work, block: &BlockId, at: Option<Seq>, content: &str) -> bool {
    let text = at.and_then(|at| work.contents.get(&(block.clone(), at)));
    text.is_some_and(|text| text.len() == content.len() && text.read().is_ok_and(|text| &*text == content))
}

fn completion_hold_input(flow: &Compiled, work: &Work, item: &Item) -> Option<Event> {
    let (block, _) = flow
        .blocks
        .iter()
        .find(|(_, declared)| declared.writers.outside.as_deref() == Some(flow::COMPLETION_HOLD))?;
    let change = item
        .changes()
        .iter()
        .rposition(|change| matches!(change.what, ItemChange::HoldsBeforeMerge(_)))?;
    let content = change.to_string();
    let latest = decide::latest_version(&work.records, block, None);
    if version_says(work, block, latest, &content) {
        return None;
    }
    Some(Event::Wrote {
        block: block.clone(),
        by: Outsider::Outside,
        content,
        matters: true,
        value: None,
    })
}

/// The write of the flow's [`DEPENDENCIES`] block, for a work whose item depends on these items, that makes it say
/// whether any is still open and, in one line each, how every one stands ([`Driver::block`]), in the words its
/// definition gives; none where the flow has no such block, or the block says so already. Its first line is the text of
/// the value: `waiting` while one is open, otherwise `ready`, or `none` where the item depends on none.
fn block_waiting_for(flow: &Compiled, dependencies: &[Dependency<'_>], work: &Work) -> Option<Event> {
    let (block, declared) = (flow.blocks.iter()).find(|(_, b)| b.writers.outside.as_deref() == Some(DEPENDENCIES))?;
    let says = |name: &str| declared.writes.must(name);
    let open = dependencies.iter().any(Dependency::is_open);
    let (value, first) = if open {
        (WAITING, WAITING)
    } else {
        // default: a flow whose block offers no `ready` is one written before a work could complete without changes.
        let value = if declared.writes.get(READY).is_some() {
            READY
        } else {
            MERGED
        };
        (value, if dependencies.is_empty() { NONE } else { value })
    };
    let mut content = says(first).to_string();
    for dependency in dependencies {
        let state = match dependency.ended {
            None => STATE_OPEN,
            Some(End::Merged | End::MergedOutside) => STATE_MERGED,
            Some(End::Completed) => STATE_COMPLETED,
            Some(End::Cancelled) => STATE_CANCELLED,
        };
        let item = dependency.item.to_string();
        let line = match dependency.title {
            Some(title) => fill(says(ITEM), &[("item", &item), ("title", title), ("state", says(state))]),
            None => fill(says(ITEM_UNTITLED), &[("item", &item), ("state", says(state))]),
        };
        content.push('\n');
        content.push_str(&line);
    }
    let current = decide::latest_version(&work.records, block, None)
        .and_then(|at| decide::version_view(&work.records, block, at));
    let said = current.as_ref().is_some_and(|version| {
        version.value.as_deref() == Some(value) && version_says(work, block, Some(version.at), &content)
    });
    if said {
        return None;
    }
    Some(Event::Wrote {
        block: block.clone(),
        by: Outsider::Outside,
        content,
        matters: true,
        value: Some(value.to_string()),
    })
}

impl Brief {
    /// How the work stands as the choice of its project's lot reads it ([`lot::choose`]), a merge request of it that may be on
    /// main being said by `may_have_landed`.
    fn stands(&self, may_have_landed: bool) -> lot::Stands {
        lot::Stands {
            number: self.head.number,
            stood: self.turned.now(),
            list: self.lot.clone(),
            anew: self.anew,
            landed: self.standing == Standing::Ended(End::Merged),
            // A work with a merge request that may be on main takes the turn alone, or with the works of its own
            // push, which all landed or none did: a work beside it could be checked on a main that already holds it.
            listable: lot::block_of(&self.flow).is_some() && !may_have_landed,
            waits: self.checking.is_some_and(|checking| checking.waits),
            put_first: self.item.queue_first,
            leads_since: self.leads_since,
        }
    }

    fn fault_hold(&self) -> Option<&FaultHold> {
        match &self.standing {
            Standing::AtFault(hold) => hold.as_deref(),
            Standing::Going | Standing::Ended(_) => None,
        }
    }

    /// Whether the work's flow keeps a record of entries that a source outside the works writes.
    fn records_entries(&self) -> bool {
        (self.flow.blocks.iter())
            .any(|(block, declared)| declared.writers.outside.is_some() && self.flow.flow.adds_entries(block))
    }

    /// The account the work's item is pinned to, by its name.
    fn pin(&self) -> Option<&str> {
        self.item.account.as_ref().map(|pin| pin.account.as_str())
    }

    /// Each stretch the work held or wanted the turn of its project, in order: as it kept them as it ended, where it has
    /// kept its time since it was last reopened, none where it kept none, so that a work that ended before they were kept
    /// is read as one that never held it; else as they are worked out.
    fn turn_spans(&self) -> &[TurnSpan] {
        match &self.turn_kept {
            Some((_, kept)) => kept,
            None => &self.turned.spans,
        }
    }

    /// The flow that decides the work: the installed one, where the work is on it.
    fn deciding(&self) -> Option<&Compiled> {
        self.on.installed().then_some(&*self.flow)
    }

    /// Something to be done for this work.
    fn todo(&self, effect: Effect) -> Todo {
        Todo {
            work: self.head.number,
            effect,
        }
    }
}

impl Held {
    /// The work held on this version, with how it stands and its rounds that are history worked out.
    fn new(
        head: WorkHead,
        item: Item,
        flow: Arc<Compiled>,
        on: On,
        passed: Vec<Arc<flow::Outline>>,
        work: Work,
        (policy, launch): (Option<&Policy>, Option<LaunchId>),
    ) -> Result<Held, Refused> {
        let mut held = Held::bare(head, item, flow, on, passed, work, launch);
        held.update(policy)?;
        Ok(held)
    }

    /// The work held as the engine starts, with any refusal to read its history. An ended work keeps its ending.
    fn opened(
        head: WorkHead,
        item: Item,
        flow: Arc<Compiled>,
        on: On,
        passed: Vec<Arc<flow::Outline>>,
        work: Work,
        (policy, taken, forks): (Option<&Policy>, Taken, &mut [history::ForkRecovery]),
    ) -> (Held, Option<Refused>) {
        let mut held = Held::bare(head, item, flow, on, passed, work, taken.launch);
        match held.update_with_fork_starts(policy, forks) {
            Ok(()) => (held, None),
            Err(refused) => {
                if matches!(held.standing, Standing::Ended(_)) {
                    held.actors_up();
                    held.revision = next_revision();
                } else {
                    held.finish_holding_at_fault(taken.at, Some(FaultCause::Refused(refused.clone())));
                }
                (held, Some(refused))
            }
        }
    }

    /// The work as it is kept, with nothing worked out of it yet.
    fn bare(
        head: WorkHead,
        item: Item,
        flow: Arc<Compiled>,
        on: On,
        passed: Vec<Arc<flow::Outline>>,
        work: Work,
        launch: Option<LaunchId>,
    ) -> Held {
        let stored = work.results.keys().copied().collect();
        let alone = HeldAlone::of(&work);
        let wait_names = watched::WaitNames::of(&on, &passed, &work);
        Held {
            brief: Brief {
                head,
                item,
                flow,
                on,
                passed,
                standing: Standing::Going,
                ended_at: None,
                stalled: false,
                limited: None,
                gathered: None,
                leads_since: None,
                leads_due: false,
                turned: Turned::default(),
                lot: None,
                lot_at: None,
                ahead: None,
                precheck: Default::default(),
                anew: false,
                can_drain: false,
                checking: None,
                turn_kept: None,
                turn_changed: Cell::new(None),
                warm: Vec::new(),
                revision: 0,
            },
            wait_names,
            work,
            tally: history::Tally::default(),
            words: news::Words::default(),
            card: news::Card::default(),
            rounds: outage::Rounds::default(),
            part: OnceLock::new(),
            learned: prices::Learned::default(),
            actors: (decide::SharedMap::new(), None),
            launch,
            applied: None,
            rounds_applied: BTreeMap::new(),
            stored,
            alone,
        }
    }

    /// The time as a thing taken by the launch, under the application in force; where the event is what a round's
    /// carrier reports of the round, its own entries are taken under the application the round was given under, if the
    /// loop gave it in this launch ([`Event::round_reported`]).
    fn taken_for(&self, now: Time, event: &Event) -> Taken {
        Taken {
            at: now,
            launch: self.launch,
            applied: self.applied,
            round: event
                .round_reported()
                .and_then(|run| self.rounds_applied.get(&run).copied()),
        }
    }

    /// The work as the store keeps it, held at fault by the driver: nothing more is decided of it, so it no longer holds
    /// the turn of its project and wants none, and the works that wait for the turn go on. It keeps the cause where
    /// known and uses the rounds the store can give. Holding it fails never.
    fn hold_at_fault(&mut self, kept: Work, policy: Option<&Policy>, since: Time, cause: Option<FaultCause>) {
        self.stored = kept.results.keys().copied().collect();
        self.alone = HeldAlone::of(&kept);
        self.work = kept;
        self.tally = history::Tally::default();
        self.words = news::Words::default();
        self.card = news::Card::default();
        // default: the work is held at fault, with its cause, whether or not its words can be read; where they cannot,
        // none are kept, and whoever reads them for it says so of the read that fails then.
        if self.tally_up(policy, &mut []).is_err() {
            self.words = news::Words::default();
        }
        self.finish_holding_at_fault(since, cause);
    }

    fn finish_holding_at_fault(&mut self, since: Time, cause: Option<FaultCause>) {
        self.standing = Standing::AtFault(Some(Arc::new(FaultHold { since, cause })));
        self.stalled = false;
        self.limited = None;
        self.gathered = None;
        self.leads_since = None;
        self.leads_due = false;
        self.turned.clear();
        let rounds = outage::Rounds::of(self.head.number, self.on.outline(), &self.work, Some(&self.item));
        // default: the hold already has its cause. If the records give no readable rounds, the driver has no rounds
        // it can wait on.
        self.rounds = rounds.unwrap_or_default();
        self.rounds.read_anew();
        self.turn_up();
        self.warm.clear();
        self.learned = prices::Learned::default();
        self.actors = (decide::SharedMap::new(), None);
        self.actors_up();
        self.part = OnceLock::new();
        self.revision = next_revision();
    }

    /// Catches the actors of the work up with who did the things it kept since the latest read ([`Held::actors`]).
    fn actors_up(&mut self) {
        let (actors, read) = &mut self.actors;
        let from = match read {
            Some(last) => std::ops::Bound::Excluded(*last),
            None => std::ops::Bound::Unbounded,
        };
        for (at, acted) in self.work.acted.range((from, std::ops::Bound::Unbounded)) {
            *read = Some(*at);
            if !actors.contains_key(&acted.by) {
                actors.insert(acted.by.clone(), ());
            }
        }
    }

    /// Drops from memory the text of each result of the work that the store keeps none of and that no round will be
    /// given again ([`work::Work::given_for_good`]): a result of a call of a tool `not_kept` names, which brought in
    /// nothing the records hold nowhere else, and which the work did not hold as it was last read from the store. The
    /// store keeps such a text nowhere, so the work as the store keeps it does not change; held, it would stay for as
    /// long as the process runs, in a work that never ends for good. A page that shows the call reads the result from
    /// the message of the round it was given in.
    ///
    /// It reads only what the work added since it last ran ([`HeldAlone`]): a result comes with its call's `done`
    /// entry, or, made again for an open run that lacked it, with a `made_again` entry and no new `done`. A result that
    /// came with its `done` is given only to a round that begins after it, which is read as the round's entry comes,
    /// with what it was given, written in the same step. A result made again is given at once to the round of each open
    /// run that lacked it, already under way ([`engine`]'s `given_again`), so it starts with the open runs given it. A
    /// result is dropped where a run given it finished and none given it is open, as `given_for_good` says, each run
    /// read through the index kept of the records.
    fn drop_given(&mut self, not_kept: &BTreeSet<String>) {
        let work = &self.work;
        let records = &work.records;
        let stored = &self.stored;
        let alone = |call: &HaltId| {
            work.results.contains_key(call)
                && !stored.contains(call)
                && !work.brought.contains_key(call)
                && matches!(work.halts.get(call), Some(Halt::Asked(Ask::Tool { name, .. })) if not_kept.contains(name))
        };
        let mut kept = std::mem::take(&mut self.alone);
        for done in records.done.after(kept.done) {
            if alone(&done.halt) {
                kept.pending.entry(done.halt).or_default();
            }
        }
        for made in work.made_again.after(kept.made_again) {
            if alone(&made.halt) {
                let runs = kept.pending.entry(made.halt).or_default();
                for run in records.open_runs() {
                    if work.given_results(run).contains(&made.halt) {
                        runs.insert(run);
                    }
                }
            }
        }
        // The runs given each result held alone, by the rounds and the starts added since.
        let mut given = |run: decide::RunId, halts: &[HaltId]| {
            for halt in halts {
                if let Some(runs) = kept.pending.get_mut(halt) {
                    runs.insert(run);
                }
            }
        };
        for round in records.rounds.after(kept.rounds) {
            let number = records.round_number(round.run, round.at);
            if let Some(work::Given::Results(halts)) = number.and_then(|number| work.given.get(&(round.run, number))) {
                given(round.run, halts);
            }
        }
        for started in records.started.after(kept.started) {
            for cause in &started.because {
                if let decide::Cause::Results { halts } = cause {
                    given(started.run, halts);
                }
            }
        }
        let dropped: Vec<HaltId> = (kept.pending.iter())
            .filter(|(_, runs)| {
                runs.iter().any(|run| records.run_finished(*run)) && !runs.iter().any(|run| records.run_open(*run))
            })
            .map(|(call, _)| *call)
            .collect();
        kept.done = records.done.len();
        kept.made_again = work.made_again.len();
        kept.rounds = records.rounds.len();
        kept.started = records.started.len();
        for call in dropped {
            kept.pending.remove(&call);
            self.work.results.remove(&call);
        }
        self.alone = kept;
    }

    /// What the work adds to the judgments of its flow ([`Held::part`]), worked out where it was not since the work last
    /// grew.
    fn part(&self, model_of: prices::ModelOf<'_>) -> &Arc<judged::Part> {
        self.part.get_or_init(|| Arc::new(self.part_of(model_of)))
    }

    /// What the work adds to the judgments of its flow, as it is held now ([`judged::Part::of`]).
    fn part_of(&self, model_of: prices::ModelOf<'_>) -> judged::Part {
        let compiled = (!matches!(self.on, On::NotKept { .. })).then_some(&*self.flow);
        judged::Part::of(
            self.head.number,
            compiled,
            self.on.reading(),
            &self.work,
            self.tally.samples(),
            model_of,
        )
    }

    /// Catches up the work's tally with its records ([`history::Tally`]). The flow version at the start of each round
    /// gives its session line. To report a cell on the installed version, [`cell_now`] maps its ID through renumberings
    /// since the work's current version. The policy set when the driver opens supplies the model names. This also
    /// catches up the work's words and card news ([`news::Words`], [`news::Card`]).
    fn tally_up(
        &mut self,
        policy: Option<&Policy>,
        forks: &mut [history::ForkRecovery],
    ) -> Result<(), work::Unreadable> {
        let brief = &self.brief;
        tally_up(
            &mut self.tally,
            &brief.flow,
            (&brief.on, &brief.passed),
            &self.work,
            (policy, forks),
        );
        let kept = Kept {
            head: &brief.head,
            item: &brief.item,
            flow: &brief.flow,
            on: &brief.on,
            accounts: None,
            passed: &brief.passed,
            work: &self.work,
        };
        let by = (brief.on.version(), self.work.readings.len());
        self.card.catch_up(&kept, by);
        self.words.catch_up(&kept, by)
    }

    /// Works out again how the work stands, the sessions it keeps warm and what it adds to the judgments of its flow,
    /// and catches up the tally of its rounds and its rounds as the waits every work shares read them, as it grew, and
    /// gives it a new revision: how it stands by its end alone where no flow decides it now.
    fn update(&mut self, policy: Option<&Policy>) -> Result<(), Refused> {
        self.update_with_fork_starts(policy, &mut [])
    }

    fn update_with_fork_starts(
        &mut self,
        policy: Option<&Policy>,
        forks: &mut [history::ForkRecovery],
    ) -> Result<(), Refused> {
        // The walk of the records with nothing held back, which says how the work stands and how it stands as to its
        // lot's check: none of a work that no flow decides now.
        let decision = self
            .on
            .end()
            .is_none()
            .then(|| decide(&self.flow.flow, &self.work.records));
        let stood = self.standing.clone();
        (self.standing, self.stalled, self.limited, self.gathered) = match (self.on.end(), &decision) {
            (Some(end), _) => (Standing::Ended(end), false, None, None),
            (None, Some(decision)) => standing_by(&self.flow, &self.work, decision),
            // default: a work that has not ended is decided above.
            (None, None) => (Standing::Going, false, None, None),
        };
        self.ended_at = match self.standing {
            Standing::Ended(_) if stood == self.standing && self.ended_at.is_some() => self.ended_at,
            Standing::Ended(end) => decide::ended_at(end, &self.work.records),
            _ => None,
        };
        self.tally_up(policy, forks)?;
        // A round whose cell the version the work was on as it began cannot place is no history the engine can read: the
        // work is refused, and held at fault where the engine opens with it.
        if let Some((run, ..)) = self.tally.first_unreadable() {
            return Err(Refused::RunLacks {
                run,
                what: "a kept version of its flow that has the cell one of its rounds began on",
            });
        }
        let brief = &self.brief;
        let (number, version, outline) = (brief.head.number, brief.on.version(), brief.on.outline());
        (self.rounds).catch_up(number, version, outline, &self.work, Some(&brief.item))?;
        let reached = self
            .on
            .installed()
            .then(|| merge_first::reached(&self.flow, &self.work))
            .flatten();
        if self.on.installed() {
            let brief = &mut self.brief;
            let merge =
                merge_first::block_of(&brief.flow).map(|(block, _)| merge_first::MergeReading { block, reached });
            let going = brief.standing == Standing::Going;
            (brief.turned).update(&brief.flow.flow, &self.work, merge.as_ref(), going);
        } else {
            self.turned.clear();
        }
        let going = self.standing == Standing::Going && self.on.installed();
        let leads = going && merge_first::leads(&self.flow, &self.work);
        self.leads_since = reached.filter(|_| leads);
        self.leads_due = going && !leads && reached.is_some();
        (self.lot, self.lot_at) = match lot::listed(&self.flow, &self.work)? {
            Some((list, at)) => (Some(list), Some(at)),
            None => (None, None),
        };
        self.ahead = ahead::asked(&self.flow, &self.work)?;
        self.precheck = precheck::stood(&self.flow, &self.work)?;
        self.checking = (decision.as_ref())
            .filter(|_| self.standing == Standing::Going && self.on.installed())
            .and_then(|decision| lot::checking(&self.flow, &self.work, decision));
        // Only a work that wants the turn can wait for a list of its own, so the walk is asked only of one.
        self.anew = matches!(self.turned.now(), Some(turn::Stood::Wants { .. }))
            && decide::waits_anew(&self.flow.flow, &self.work.records);
        self.can_drain = self.turned.now().is_some()
            && self.standing == Standing::Going
            && self.on.installed()
            && !decide::paused(&self.work.records)
            && decide::stopping(&self.work.records).is_none()
            && decision.as_ref().is_some_and(|decision| match decision {
                Decision::Busy { .. } => true,
                Decision::Run { cell, .. } | Decision::GoOn { cell, .. } => self
                    .flow
                    .cells
                    .iter()
                    .any(|spec| spec.id == *cell && spec.kind == flow::Kind::Engine),
                Decision::Wait { .. } => self.anew,
                _ => false,
            });
        self.turn_up();
        self.warm_again(policy);
        self.actors_up();
        self.part = OnceLock::new();
        self.revision = next_revision();
        Ok(())
    }

    /// Works out again the sessions the work keeps warm as its records, its item and the policy say: none of a work
    /// that is not going, or where no policy keeps sessions warm.
    fn warm_again(&mut self, policy: Option<&Policy>) {
        self.warm = match policy {
            Some(policy) if self.standing == Standing::Going => {
                let spent = self.tally.totals().0;
                if policy.warm_of(&self.item).is_some() {
                    let shape_of = |program: &str| policy.warm.get(program).map(|warm| warm.shape);
                    (self.learned).catch_up(&self.work, &self.tally, &*policy.model_of, &shape_of);
                }
                let work = (&self.work, &self.tally, &self.learned);
                warm::of_records(&self.flow, self.head.number, work, &self.item, policy, spent)
            }
            _ => Vec::new(),
        };
    }

    /// Includes a round asked to stop until its return is kept.
    fn round_under_way(&self) -> bool {
        self.work.records.any_round_unended()
    }

    /// A call waiting to be retried or for the next measurement slice to be allowed has nothing running.
    /// Forks can be asked of ended works too. Ignore results kept before the first recorded start.
    fn has_call_in_flight(&self, along: &BTreeMap<(WorkNumber, Under), Along>) -> bool {
        let work = &self.work;
        if work.fork_began.first().is_some_and(|first| {
            work.fork_began.len() > work.forked.len() - work.forked.partition_point(|end| end.at < first.at)
        }) {
            return true;
        }
        if let Standing::Ended(end) = self.standing {
            return engine::letting_go_after(Some(end), work);
        }
        let records = &work.records;
        records.open_halts().into_iter().any(|call| {
            matches!(work.halts.get(&call.halt), Some(Halt::Asked(Ask::Tool { .. })))
                && !records.is_held(call.halt)
                && !matches!(
                    along.get(&(self.head.number, Under::Call(call.halt))),
                    Some(Along::WaitingForResume)
                )
        })
    }

    /// Whether what the work holds outside is being let go ([`engine::letting_go`]).
    fn letting_go(&self) -> bool {
        match self.on.end() {
            Some(end) => engine::letting_go_after(Some(end), &self.work),
            None => engine::letting_go(&self.flow, &self.work),
        }
    }

    /// What was to be done for the work and is not yet known as done ([`engine::pending`]).
    fn pending(&self) -> Vec<Effect> {
        match self.on.end() {
            Some(end) => engine::pending_after(Some(end), &self.work),
            None => engine::pending(&self.flow, &self.work),
        }
    }

    /// Whether what the work's time went to is to be kept now: it ended on the installed version, nothing of it is
    /// under way any longer, as when what it holds outside is let go ([`engine::at_rest`]), so that a round of a run
    /// abandoned as it was cancelled is kept as it came back, and it has kept none since it was last reopened.
    fn keeps_time(&self) -> bool {
        let r = &self.work.records;
        self.on.installed()
            && matches!(self.standing, Standing::Ended(_))
            && engine::at_rest(&self.work)
            && (self.work.kept_time.last()).is_none_or(|kept| r.reopens.iter().any(|reopen| *reopen > kept.at))
    }

    /// Takes in how the work's stretches of the turn changed as it grew: those it kept as it ended put in order once,
    /// where it kept its time anew, and the first of them changed since what holds every work last took them.
    fn turn_up(&mut self) {
        let mut changed = self.turned.take_changed();
        let work = &self.work;
        let kept = (work.kept_time.last()).filter(|kept| !work.records.reopens.iter().any(|reopen| *reopen > kept.at));
        if self.brief.turn_kept.as_ref().map(|(at, _)| *at) != kept.map(|kept| kept.at) {
            // default: a work whose kept time holds no turn stretches is read as never having held the turn, documented
            // for records kept before they were kept.
            self.brief.turn_kept = kept.map(|kept| (kept.at, turn::in_order(kept.turn.clone().unwrap_or_default())));
            changed = Some(0);
        }
        if let Some(from) = changed {
            let was = self.turn_changed.get();
            // default: where none changed before, the first changed is this one.
            self.turn_changed.set(Some(was.map_or(from, |was| was.min(from))));
        }
    }

    fn kept(&self) -> Kept<'_> {
        Kept {
            head: &self.head,
            item: &self.item,
            flow: &self.flow,
            on: &self.on,
            passed: &self.passed,
            work: &self.work,
            accounts: None,
        }
    }
}

/// Gives one thing that happened to the engine's loop for the work, in the room the engine leaves it and with the gate
/// of the wait every work shares, with what follows from it for the sessions of its lines, and keeps what the loop
/// added before giving back what is to be done, with whether the work changed as the driver holds it: it grew, or is
/// held at fault.
///
/// Where the loop refuses what happened, or the store does not take the work as it is held, the work in memory is the
/// work as the store keeps it: whatever was done to it for this, a first event taken before a later one that was
/// refused among them, is let go. A refusal that left the work as it was reads nothing of the store.
fn step(
    store: &mut dyn Storage,
    held: &mut Held,
    policy: Option<&Policy>,
    now: Time,
    event: Event,
    (room, gate): (Room, Hold),
    acted: Option<&Acted>,
) -> Result<(Vec<Effect>, bool), StepFailed> {
    step_following(store, held, policy, now, (event, Vec::new()), (room, gate), acted)
}

fn step_following(
    store: &mut dyn Storage,
    held: &mut Held,
    policy: Option<&Policy>,
    now: Time,
    (event, mut following): (Event, Vec<Event>),
    (room, gate): (Room, Hold),
    acted: Option<&Acted>,
) -> Result<(Vec<Effect>, bool), StepFailed> {
    let before = held.work.tick();
    // A work that ended on a version not installed, or on none kept, takes what no flow decides, by its end alone.
    if let Some(end) = held.on.end() {
        let let_go = &held.brief.flow.waits.paused.let_go;
        let taken = held.taken_for(now, &event);
        let reported = event.round_reported();
        let effects = match engine::handle_ended(end, let_go, &mut held.work, taken, event) {
            Ok(effects) => {
                if let Some(run) = reported {
                    held.rounds_applied.remove(&run);
                }
                effects
            }
            Err(refused) => {
                if held.work.tick() != before {
                    reload(store, held, policy)?;
                }
                return Err(StepFailed::Refused(refused));
            }
        };
        let grew = held.work.tick() != before;
        if grew {
            stamp(&mut held.work, before, acted);
            keep(store, held, policy)?;
        }
        return Ok((effects, grew));
    }
    let (number, item, on) = (held.brief.head.number, &held.brief.item, &held.brief.on);
    let chose_in_talk = matches!(&event, Event::AnsweredInTalk { .. });
    // The run whose round this event ends, whether it came back or failed.
    let ended = match &event {
        Event::Returned { run, .. } | Event::Failed { run, .. } => Some(*run),
        _ => None,
    };
    let taken = held.taken_for(now, &event);
    let (tally, passed) = (&mut held.tally, &held.brief.passed);
    let mut then = |flow: &Compiled, work: &Work| {
        let mut events = std::mem::take(&mut following);
        events.extend(follows(
            flow,
            work,
            (&mut *tally, on, passed),
            number,
            item,
            policy,
            ended,
        ));
        events
    };
    let inputs = completion_hold_input(&held.brief.flow, &held.work, item)
        .into_iter()
        .collect();
    let effects = match engine::handle_with_inputs(
        &held.brief.flow,
        &mut held.work,
        taken,
        (inputs, event),
        room,
        gate,
        &mut then,
    ) {
        Ok(effects) => effects,
        // The deciding code goes round without end on the work's records: what was done to the work for this is let
        // go, the work is held at fault as the store keeps it, nothing more is decided of it, and the rest go on.
        Err(refused @ Refused::WithoutEnd(_)) => {
            let mut kept = store.load(held.head.number).map_err(StepFailed::Store)?;
            kept.read_through(&held.work.readings);
            held.hold_at_fault(kept, policy, now, Some(FaultCause::Refused(refused.clone())));
            // The driver may send the answer's notice only once the selected option and its action were kept.
            if chose_in_talk {
                return Err(StepFailed::Refused(refused));
            }
            return Ok((Vec::new(), true));
        }
        Err(refused) => {
            if held.work.tick() != before {
                reload(store, held, policy)?;
            }
            return Err(StepFailed::Refused(refused));
        }
    };
    // The round ended, so its application is no longer asked for.
    if let Some(run) = ended {
        held.rounds_applied.remove(&run);
    }
    let grew = held.work.tick() != before;
    if grew {
        // A line answers in its return. Its accepted run is the author of the message
        // in that moment, just as the issuing run and call identify a separate send.
        let reply = ended.and_then(|run| {
            let message = held.work.talked.last().filter(|m| m.at >= before)?;
            let work::talk::Who::Line(line) = &message.who else {
                return None;
            };
            Some(Acted::by(Actor::Line {
                work: number.0,
                line: line.clone(),
                run,
                call: None,
            }))
        });
        stamp(&mut held.work, before, acted.or(reply.as_ref()));
        keep(store, held, policy)?;
    }
    Ok((effects, grew))
}

/// Keeps who did the thing the work took, which began its latest moment at or after `before`: a person's act, with the
/// reason it carries. What the engine did has none.
fn stamp(work: &mut Work, before: Seq, acted: Option<&Acted>) {
    let Some(acted) = acted else {
        return;
    };
    // The step's first moment, where it added one: the thing taken, which a round's report with another application
    // than the one in force follows with a moment of the walk's. Read from the latest back, as moments are ordered.
    if let Some(moment) = work.moments.back().take_while(|moment| moment.from >= before).last() {
        work.acted.insert(moment.from, acted.clone());
    }
}

/// Keeps who added the item with the work's first moment, the add's: the add is the person's act, whoever's block its
/// first entry writes, and who added the item is read from that moment.
fn stamp_added(work: &mut Work, acted: &Acted) {
    if let Some(moment) = work.moments.first() {
        work.acted.entry(moment.from).or_insert_with(|| acted.clone());
    }
}

/// Brings the work in memory to the work as the store keeps it, what was done to it since being let go.
fn reload(store: &mut dyn Storage, held: &mut Held, policy: Option<&Policy>) -> Result<(), StepFailed> {
    let mut kept = store.load(held.head.number).map_err(StepFailed::Store)?;
    kept.read_through(&held.work.readings);
    held.stored = kept.results.keys().copied().collect();
    held.alone = HeldAlone::of(&kept);
    held.work = kept;
    held.tally = history::Tally::default();
    held.learned = prices::Learned::default();
    held.actors = (decide::SharedMap::new(), None);
    held.words = news::Words::default();
    held.card = news::Card::default();
    // Read whole again, so that what the rounds keep of a failed round is the work's as read again, not a second copy;
    // what holds every work then takes its rounds anew.
    held.rounds = outage::Rounds::default();
    held.rounds.read_anew();
    held.update(policy).map_err(StepFailed::Refused)?;
    Ok(())
}

/// Keeps the work as the driver holds it, which has grown, and drops from memory the texts of the results the store
/// keeps none of that no round will be given again ([`Held::drop_given`]). Where the store does not take it, because
/// it differs from the rows the store keeps or has a value that cannot be written, nothing of it was saved and the
/// store is sound: the work in memory is brought to the work as the store keeps it. Any other failure of the store
/// leaves the work ahead of it.
fn keep(store: &mut dyn Storage, held: &mut Held, policy: Option<&Policy>) -> Result<(), StepFailed> {
    match store.save(held.head.number, &held.work) {
        Ok(()) => {
            held.drop_given(store.results_not_kept());
            held.update(policy).map_err(StepFailed::Refused)?;
            Ok(())
        }
        Err(fault @ (store::Fault::Diverged { .. } | store::Fault::Value { .. })) => {
            reload(store, held, policy)?;
            Err(StepFailed::Unsaved(fault))
        }
        Err(fault) => Err(StepFailed::Store(fault)),
    }
}

/// Keeps the works as the driver holds them, each of which has grown, in one scope of the store: all of them, or none
/// ([`store::in_scope`]). Where the store does not take one of them, because it differs from the rows the store keeps or
/// has a value that cannot be written, nothing of any of them was saved and the store is sound: each work in memory is
/// brought to the work as the store keeps it, as [`keep`] brings the one it keeps. Any other failure of the store leaves
/// the works ahead of it.
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "only the tests keep several works at once so far; the first other caller fulfils this no more"
    )
)]
fn keep_all(store: &mut dyn Storage, held: &mut [&mut Held], policy: Option<&Policy>) -> Result<(), StepFailed> {
    let saved = store::in_scope(store, |store| {
        for one in held.iter() {
            store.save(one.head.number, &one.work)?;
        }
        Ok(())
    });
    match saved {
        Ok(()) => {
            // Each is worked out again, though one before it is refused, as the store keeps every one of them now: the
            // first refusal is given.
            let mut first = Ok(());
            for one in held.iter_mut() {
                one.drop_given(store.results_not_kept());
                let updated = one.update(policy).map_err(StepFailed::Refused);
                if first.is_ok() {
                    first = updated;
                }
            }
            first
        }
        Err(fault @ (store::Fault::Diverged { .. } | store::Fault::Value { .. })) => {
            for one in held.iter_mut() {
                reload(store, one, policy)?;
            }
            Err(StepFailed::Unsaved(fault))
        }
        Err(fault) => Err(StepFailed::Store(fault)),
    }
}

/// Pauses the work as the engine, for this reason, where it is going and no pause holds it: the pause is kept as any
/// event is, and gives what is to be done. Where the pause itself is refused or not taken, the work is held at fault as
/// the store keeps it, so that nothing more is decided of it and the others go on. Fails only where the store fails.
fn pause_in(
    store: &mut dyn Storage,
    held: &mut Held,
    policy: Option<&Policy>,
    now: Time,
    why: String,
    (room, gate): (Room, Hold),
) -> Result<Vec<Todo>, store::Fault> {
    if held.standing != Standing::Going || decide::paused(&held.work.records) {
        return Ok(Vec::new());
    }
    let paused = Event::Paused {
        by: Pauser::Engine,
        why: Some(why),
        waits_for: Vec::new(),
        batch: None,
    };
    let cause = match step(store, held, policy, now, paused, (room, gate), None) {
        Ok((effects, _)) => return Ok(effects.into_iter().map(|effect| held.todo(effect)).collect()),
        Err(StepFailed::Refused(refused)) => FaultCause::Refused(refused),
        Err(StepFailed::Unsaved(fault)) => FaultCause::Unsaved(fault),
        Err(StepFailed::Store(fault)) => return Err(fault),
    };
    let mut kept = store.load(held.head.number)?;
    kept.read_through(&held.work.readings);
    held.hold_at_fault(kept, policy, now, Some(cause));
    Ok(Vec::new())
}

/// The title and the text of the observation that says this cause of a work that takes no pause: it ended or,
/// `stopping`, a round of it is being stopped. None for a refusal that is none.
fn said_of_ended(
    waits: &flow::agents::Waits,
    work: WorkNumber,
    stopping: bool,
    cause: Cause<'_>,
) -> Option<(String, String)> {
    let state = refused::state_said(waits, stopping);
    match cause {
        Cause::Refused(from, refused) => refused::observed(waits, work, state, from, refused),
        Cause::Stray(todo, lacks) => Some(refused::stray_observed(waits, work, state, todo, lacks)),
        Cause::Unsaved(fault) => Some(refused::unsaved_observed(waits, work, state, &fault.to_string())),
    }
}

/// Pauses the work that refused what happened to it, from where it came ([`Source`]) and why it was refused, as
/// [`pause_in`] does. A refusal that is none, a decision that goes round without end, was held at fault by the step.
fn pause_refused_in(
    store: &mut dyn Storage,
    held: &mut Held,
    policy: Option<&Policy>,
    now: Time,
    from: &Source,
    refused: &Refused,
    leave: (Room, Hold),
) -> Result<Vec<Todo>, store::Fault> {
    match refused::refused_reason(&held.flow.waits, from, refused) {
        Some(why) => pause_in(store, held, policy, now, why, leave),
        None => Ok(Vec::new()),
    }
}

/// Pauses the work whose save the store did not take, with the reason the store gave, as [`pause_in`] does.
fn pause_unsaved_in(
    store: &mut dyn Storage,
    held: &mut Held,
    policy: Option<&Policy>,
    now: Time,
    fault: &store::Fault,
    leave: (Room, Hold),
) -> Result<Vec<Todo>, store::Fault> {
    let why = refused::unsaved_reason(&held.flow.waits, &fault.to_string());
    pause_in(store, held, policy, now, why, leave)
}

/// The engine's pause of the work as the round of this run that has just ended is found to have missed its session's
/// prompt cache for a cause the agents' program does not make by design: a fault of wf-agents, or of a cause the
/// records do not say ([`cache::unexplained`]). It says how many tokens the round's first call read of how many its
/// session held, in the words beside the flows. Where the engine paused the work already as the round ended, as for
/// its spend or for its failure, that reason comes first and this is joined to it, so that neither hides the other.
/// Judged as the round ends alone: no other thing that happens to the work pauses it for a miss in its records. None
/// where the agents' program keeps no prompt cache, which has no miss.
fn paused_by_a_miss(
    flow: &Compiled,
    work: &Work,
    tally: &history::Tally,
    item: &Item,
    policy: Option<&Policy>,
    run: decide::RunId,
) -> Option<Event> {
    let life = policy?.warm_of(item)?.life_ms;
    let miss = cache::unexplained(work, tally, life, run)?;
    let words = &flow.waits.paused;
    let text = if miss.fault() {
        &words.cache_miss_fault
    } else {
        &words.cache_miss_unknown
    };
    let said = fill(
        text,
        &[("read", &miss.read.to_string()), ("held", &miss.held.to_string())],
    );
    let began = tally.last_began(run)?;
    let earlier = decide::pause(&work.records)
        .filter(|pause| pause.by == Pauser::Engine && pause.batch.is_none() && pause.at > began)
        .and_then(|pause| pause.why.as_deref());
    let why = match earlier {
        Some(earlier) => format!("{earlier}{}{said}", words.between),
        None => said,
    };
    Some(Event::Paused {
        by: Pauser::Engine,
        why: Some(why),
        waits_for: Vec::new(),
        batch: None,
    })
}

/// Whether the work, going and not paused, has an agent's cell whose round runs on the model, as the policy says.
fn runs_on(held: &Held, policy: Option<&Policy>, model: &str) -> bool {
    let Some(policy) = policy else {
        return false;
    };
    held.standing == Standing::Going
        && !decide::paused(&held.work.records)
        && (held.flow.cells.iter())
            .filter(|cell| cell.kind != flow::Kind::Engine)
            .any(|cell| policy.model_for(&held.item, cell).is_some_and(|on| on == model))
}

/// The write of the work's block of [`START`], where its flow has one and the work has just come to run: its item runs
/// ([`running::runs`]), as its block of whether it runs says since it was last reopened ([`running::stale`]), and it
/// holds no place to be done in: it has started no run and has no version of the block, or it was reopened since the
/// block's latest version, its cancel having let go of that place. What it writes is the block's `text`, as the flow
/// says it ([`faults`]). The block's versions are read through the index kept of the records.
fn start(flow: &Compiled, work: &Work) -> Option<Event> {
    let (block, declared) = (flow.blocks.iter()).find(|(_, b)| b.writers.outside.as_deref() == Some(START))?;
    let r = &work.records;
    let started = running::runs(flow, work) && !running::stale(flow, work);
    let last = decide::latest_written(r, block);
    let fresh = match last {
        None => r.started.is_empty(),
        Some(last) => r.reopens.iter().any(|at| *at > last),
    };
    (started && fresh).then(|| Event::Wrote {
        block: block.clone(),
        by: Outsider::Outside,
        content: declared.writes.must(engine::TEXT).to_string(),
        matters: true,
        value: None,
    })
}

/// Which rounds may begin, as the agents' wait and the acts' wait say: each holds its own rounds while it holds.
fn gate_of_waits(agents: Option<&Outage>, host: Option<&Outage>) -> Gate {
    let agents = match agents {
        Some(outage) if outage.holds_now() => Gate::Agents,
        _ => Gate::Open,
    };
    let acts = match host {
        Some(outage) if outage.holds_now() => Gate::Acts,
        _ => Gate::Open,
    };
    agents.and(acts)
}

/// The works given the first turn to go first, each where its wait lets one round go and none has yet: the work whose
/// round met the failure first in the wait of the acts' host, then in the agents' wait.
fn first_turns(agents: Option<&Outage>, host: Option<&Outage>) -> Vec<WorkNumber> {
    [host, agents]
        .into_iter()
        .flatten()
        .filter(|outage| !outage.holds_now())
        .map(|outage| outage.first)
        .collect()
}

/// When the driver is to be told the time for a wait, as its kind says, with whether a look at the acts' host is then
/// due: the next check of the outside of the agents' rounds, none once one found it well; the next look at the acts'
/// host, half a minute after the last since the latest act that failed so.
fn wake_of(outage: &Outage, looked: Option<(Time, bool)>) -> Option<(Time, bool)> {
    match outage.until() {
        Until::Checked { at } => Some((at, false)),
        Until::Well { .. } => None,
        Until::Looked { at } => match looked {
            Some((looked, _)) if looked >= outage.met => Some((Time(looked.0.saturating_add(outage::PROBE)), true)),
            _ => Some((at, true)),
        },
    }
}

/// The model a try ran on, by the name its program gives the model, as the policy says ([`Policy::model_of`]); without
/// a policy, by the name the try recorded.
fn model_of(policy: Option<&Policy>) -> prices::ModelOf<'_> {
    match policy {
        Some(policy) => &*policy.model_of,
        None => &as_recorded,
    }
}

/// The name of a model as a try recorded it, whatever its program.
fn as_recorded(_: &str, model: &str) -> String {
    model.to_string()
}

/// Keeps, where the change makes the item stop depending on another, its time as the latest an item of the item's
/// project stopped depending on that other, unless a later one is kept: what [`Driver::released_since`] reads.
fn release(released: &mut BTreeMap<(ItemNumber, Option<String>), Time>, item: &Item, change: &Change) {
    if let ItemChange::NoLongerDependsOn(on) = &change.what {
        let latest = released.entry((*on, item.project.clone())).or_insert(change.at);
        *latest = (*latest).max(change.at);
    }
}

/// Catches the tally of a work's rounds up with its records ([`history::Tally`]), the work being on `on` and its flow
/// `flow`: each round's line, as the version the work was on as the round began tells it, the source each block is
/// written from outside by, as the version the work is on tells it, its cell as it is on the flow installed, through
/// the renumberings since for a work on an earlier version, and none for a work on no version kept, whose rounds are
/// history of the flow's alone; its model by the name the policy gives it. The policy is set only as the driver opens, so the names it gives do not change under a tally. Called as a
/// step reads the work, before the walk, and after it.
fn tally_up(
    tally: &mut history::Tally,
    flow: &Compiled,
    (on, passed): (&On, &[Arc<flow::Outline>]),
    work: &Work,
    (policy, forks): (Option<&Policy>, &mut [history::ForkRecovery]),
) {
    let version = match on {
        On::Installed { version, .. } | On::Earlier { version, .. } => Some(version.as_str()),
        On::NotKept { .. } => None,
    };
    let by = (version, work.readings.len());
    let now = |cell: &CellId| cell_now(flow, on, cell);
    // The source each block is written from outside by, as the version the work is on has it ([`Kept::from`]).
    let from = |block: &BlockId| on.outline().and_then(|outline| outline.from.get(block).cloned());
    // A cell's line at a place, as the version the work was on there has it (principle the-past-as-it-ran): what each
    // round's line and the usage's sessions are read by.
    let was_on = versions::WasOn::of(work, on.outline(), passed);
    let line_was = |cell: &CellId, at: Seq| was_on.cell(cell, at);
    tally.catch_up_with_fork_starts(
        by,
        work,
        (&from, &line_was),
        (on.outline().is_some(), forks),
        &now,
        model_of(policy),
    );
}

/// What follows from outside a work on the installed version as a step reads it, before the walk ([`engine::handle_then`]):
/// the work's tally caught up with the work as the step grew it; then each new session its lines begin and the writes
/// they call for ([`sessions::follow`]), the write of its block of [`START`] where it has just come to run
/// ([`start`]), and, where the step ended a round of the run `ended`, the pause for a miss of its session's cache
/// ([`paused_by_a_miss`]). The sessions, the rounds and their misses are read through the tally, the rest of the
/// records through the index kept of them, and the next place from the last entry of each list ([`Work::tick`]), so
/// that what a step reads does not grow with the work's history.
pub(crate) fn follows(
    flow: &Compiled,
    work: &Work,
    (tally, on, passed): (&mut history::Tally, &On, &[Arc<flow::Outline>]),
    number: WorkNumber,
    item: &Item,
    policy: Option<&Policy>,
    ended: Option<decide::RunId>,
) -> Vec<Event> {
    tally_up(tally, flow, (on, passed), work, (policy, &mut []));
    let mut events = sessions::follow(flow, number, work, tally, item, policy);
    events.extend(start(flow, work));
    events.extend(ended.and_then(|run| paused_by_a_miss(flow, work, tally, item, policy, run)));
    events
}

/// The cell as the flow installed names it, of a cell as the version the work is on names it: through the renumberings
/// since, for a work on an earlier version; none where the flow installed has no such cell, and for a work on no
/// version kept.
fn cell_now(flow: &Compiled, on: &On, cell: &CellId) -> Option<CellId> {
    match on {
        On::Installed { .. } => Some(cell.clone()),
        On::Earlier { reading, .. } => {
            let now = reading.cell(cell);
            flow.flow.place(&now).map(|_| now)
        }
        On::NotKept { .. } => None,
    }
}

/// How the work stands, whether no cell of it will write what it waits for ([`Decision::Stalled`]), the cell at whose
/// limit it waits where the owner lets it go on past that ([`owner::limit_ends`]), and when its cell that gathers will
/// have gathered long enough, where it waits for one ([`engine::gathered_until`]): all of one decision of the walk.
fn standing_of(flow: &Compiled, work: &Work) -> (Standing, bool, Option<CellId>, Option<Time>) {
    standing_by(flow, work, &decide(&flow.flow, &work.records))
}

/// How a work stands where the walk of its records decides so ([`standing_of`]).
fn standing_by(flow: &Compiled, work: &Work, decision: &Decision) -> (Standing, bool, Option<CellId>, Option<Time>) {
    let gathered = engine::gathered_until_of(flow, work, decision);
    match decision {
        Decision::Ended(end) => (Standing::Ended(*end), false, None, None),
        Decision::Fault(_) => (Standing::AtFault(None), false, None, None),
        Decision::Stalled { .. } => (Standing::Going, true, None, None),
        Decision::Wait { at, .. } => {
            let limited = (!owner::limit_ends(work, decision).is_empty()).then(|| at.clone());
            (Standing::Going, false, limited, gathered)
        }
        _ => (Standing::Going, false, None, gathered),
    }
}

#[cfg(test)]
mod tests {
    //! What a tick of the driver, and a read of what it keeps of every work, costs as the works grow in number.

    use flow::{Has, Source, compile};
    use store::Store;

    use super::*;

    /// A home for the works of a test to stand under: an item of its own under the root of the project, which is added
    /// first where the project has none, since a project has one root and the works of a test depend on one another,
    /// which no one home stands over.
    fn home(driver: &mut Driver, now: &mut Time) -> ItemNumber {
        let root = match driver.root_of("small") {
            Some(root) => root,
            None => {
                now.0 += 1_000;
                let new = NewItem {
                    title: "Root".to_string(),
                    level: Some("1".to_string()),
                    default_level: "1".to_string(),
                    project: "small".to_string(),
                    flow: "home".to_string(),
                    root: true,
                    ..NewItem::default()
                };
                driver.add(*now, new, &work::Actor::Owner).expect("the root is added").0
            }
        };
        now.0 += 1_000;
        let new = NewItem {
            title: "Home".to_string(),
            level: Some("1".to_string()),
            default_level: "1".to_string(),
            project: "small".to_string(),
            flow: "deliver".to_string(),
            under: vec![root],
            ..NewItem::default()
        };
        driver.add(*now, new, &work::Actor::Owner).expect("the home is added").0
    }

    /// A writer that the owner's start runs, and the merge.
    fn flow() -> Compiled {
        small(false)
    }

    /// The flow of [`flow`], whose writer also reads the datum of the tests' times where `times` says so.
    fn small(times: bool) -> Compiled {
        let text = r#"
            name = "small"
            order = ["write", "merge"]
            [limits]
            runs = 2
            returns = 2
            calls = 3
            leaves = 3
        "#;
        let write = "title = \"Write\"\nkind = \"agent\"\nline = \"main\"\ntask = \"Write.\"\n\
                     watches = [\"start\"]\noutputs = [\"text\"]\n[kinds]\nstart = \"last_and_latest\"\n";
        let write = match times {
            true => format!("reads = [\"times\"]\n{write}times = \"latest\"\n"),
            false => write.to_string(),
        };
        let merge =
            "title = \"Merge\"\nkind = \"engine\"\nact = \"merge\"\nwatches = [\"text\"]\noutputs = [\"merged\"]\n";
        let words: String = (timed::WORDS.iter())
            .map(|word| format!("{word} = \"{word}\"\n"))
            .collect();
        let block = format!("from = \"{}\"\n\n[writes]\n{words}", timed::TEST_TIMES);
        let mut source = Source {
            flow: text.to_string(),
            cells: [("write", write.as_str()), ("merge", merge)]
                .iter()
                .map(|(id, text)| (id.to_string(), text.to_string()))
                .collect(),
            files: test_support::texts(&[
                (&flow::waits_file(), include_str!("../../../flow/agents/waits.toml")),
                (
                    &flow::act_file("merge"),
                    include_str!("../../../flow/agents/acts/merge.toml"),
                ),
                ("lines/main.toml", ""),
                ("blocks/text.toml", ""),
                ("blocks/merged.toml", "shown = true\n"),
                (
                    "blocks/start.toml",
                    "from = \"start\"\nwrites = { text = \"The owner started the work.\" }\n",
                ),
            ]),
        };
        if times {
            source
                .files
                .extend(test_support::texts(&[("blocks/times.toml", block.as_str())]));
        }
        let has = Has {
            sources: [START.to_string(), timed::TEST_TIMES.to_string()].into(),
            acts: ["merge".to_string()].into(),
            ..Has::default()
        };
        compile(&source, &has).expect("the definition compiles")
    }

    /// How many times a tick works out a wait, with this many works going on, all but the first waiting for the one
    /// slot, as a tick before it left them, of which this many are items pinned to an account that is not the one in
    /// use.
    fn worked_out_in_a_tick(works: usize, pinned: usize) -> usize {
        let dir = tempfile::tempdir().expect("a directory for the store");
        let store = Store::open(dir.path().join("store.db")).expect("the store opens");
        let mut now = Time(1_800_000_000_000);
        let (mut driver, _) = Driver::open(
            Box::new(store),
            vec![flow(), repo_flows::home(), repo_flows::deliver()],
            [("small".to_string(), 1)].into(),
            None,
            now,
            Launch::new("test", &["claude"]),
        )
        .expect("the driver opens");
        for account in ["in-use", "pinned-to"] {
            driver
                .add_account(now, account, "claude")
                .expect("the account is added");
        }
        driver.take_account(now, "in-use").expect("the account is taken");
        let home = home(&mut driver, &mut now);
        for i in 0..works {
            now.0 += 1_000;
            let new = NewItem {
                title: format!("Work {i}"),
                level: Some("1".to_string()),
                default_level: "1".to_string(),
                project: "small".to_string(),
                depends_on: Vec::new(),
                tags: Vec::new(),
                continues: None,
                flow: "small".to_string(),
                writes: Vec::new(),
                follow: false,
                under: vec![home],
                root: false,
            };
            let (item, _, _, _) = driver.add(now, new, &work::Actor::Owner).expect("the item is added");
            if i < pinned {
                let pin = store::Pin {
                    account: "pinned-to".to_string(),
                    program: String::new(),
                };
                let asked = vec![(item, Asked::Item(ItemChange::Account(Some(pin))))];
                (driver.change(now, None, &work::Actor::Owner, asked)).expect("the item is pinned");
            }
        }
        now.0 += 1_000;
        driver.tick(now, None, None).expect("the tick is taken");
        now.0 += 1_000;
        outage::WORKED_OUT.with(|worked_out| worked_out.set(0));
        driver.tick(now, None, None).expect("the tick is taken");
        outage::WORKED_OUT.with(|worked_out| worked_out.get())
    }

    // The store's writes for thirty-three works, nothing run: a tick looks at every work, and works out the waits every
    // work shares as often with thirty works as with three. Fails where the step of each work works them out again.
    #[test]
    fn a_tick_works_out_the_shared_waits_as_often_for_many_works_as_for_few() {
        assert_eq!(worked_out_in_a_tick(30, 0), worked_out_in_a_tick(3, 0));
    }

    // Items pinned to an account add the wait of that account to what a tick works out, however many are pinned to it:
    // five of six items pinned to one account work out as many waits as one of six, and more than none pinned. Fails
    // where the step of each pinned work works out its account's wait again.
    #[test]
    fn a_tick_works_out_the_wait_of_an_account_items_are_pinned_to_once_however_many_are() {
        let one = worked_out_in_a_tick(6, 1);
        assert_eq!(worked_out_in_a_tick(6, 5), one);
        assert!(one > worked_out_in_a_tick(6, 0), "the account's wait is worked out");
    }

    /// The round of the work given to be done.
    fn round_of(driver: &Driver, work: WorkNumber) -> decide::RunId {
        (driver.pending().into_iter())
            .find_map(|todo| match todo.effect {
                Effect::Round { run, .. } if todo.work == work => Some(run),
                _ => None,
            })
            .expect("a round of the work is given")
    }

    /// The round of the work under way hands in the block, a second after the last thing happened: the writer's, whose
    /// try ran on a model, or the merge's, an act's.
    fn hands_in(driver: &mut Driver, now: &mut Time, work: WorkNumber, block: &str) {
        now.0 += 1_000;
        let run = round_of(driver, work);
        if block == "text" {
            let on = engine::RanOn {
                program: "claude".to_string(),
                level: "1".to_string(),
                model: "opus".to_string(),
                effort: None,
                directory: None,
                account: None,
            };
            let ran = Event::Ran { run, attempt: 1, on };
            (driver.happened(*now, work, ran)).expect("the try is taken");
        }
        let handed = engine::Handed {
            block: BlockId::from(block),
            content: format!("The {block}."),
            matters: true,
            value: None,
        };
        let returned = Event::Returned {
            run,
            came: engine::Came::hands_in(vec![handed]),
            spent: engine::Spent::NOTHING,
        };
        (driver.happened(*now, work, returned)).expect("the return is taken");
    }

    /// What the work's CI read of its one test in a run of this source, asked for so.
    fn reading(work: WorkNumber, asking: &str, source: work::Source) -> Event {
        let reading = work::timed::Reading {
            asking: asking.to_string(),
            source,
            commit: "c0ffee".to_string(),
            workflow: "ci.yml".to_string(),
            again: 0,
            slice: 0,
            measure: String::new(),
            base: None,
            steps: Vec::new(),
            run: None,
            picked: None,
            jobs: Vec::new(),
            tests: vec![work::timed::Test {
                test: NamedTest::of("unit", "a"),
                passed: true,
                millis: Some(100 + work.0),
                over_line: false,
                machine: Some(work::timed::MachineName::of("m")),
            }],
            measured_slice: None,
        };
        Event::Timed { reading }
    }

    /// A work added, its writer's round given to be done: its flow has no block of whether its item runs, which holds
    /// back no work, and the driver writes it its start as it comes to run.
    fn added(driver: &mut Driver, now: &mut Time) -> WorkNumber {
        let home = home(driver, now);
        now.0 += 1_000;
        let new = NewItem {
            title: "Work".to_string(),
            level: Some("1".to_string()),
            default_level: "1".to_string(),
            project: "small".to_string(),
            depends_on: Vec::new(),
            tags: Vec::new(),
            continues: None,
            flow: "small".to_string(),
            writes: Vec::new(),
            follow: false,
            under: vec![home],
            root: false,
        };
        let (_, work, _, _) = driver.add(*now, new, &work::Actor::Owner).expect("the item is added");
        work
    }

    /// A work added and let on whose writer hands in its text, the CI's full run on it having read its one test.
    fn written(driver: &mut Driver, now: &mut Time) -> WorkNumber {
        let work = added(driver, now);
        hands_in(driver, now, work, "text");
        let full = reading(work, &format!("run/{}", work.0), work::Source::Full);
        (driver.happened(*now, work, full)).expect("the reading is taken");
        work
    }

    /// How many times what a work adds to the judgments, and the merged checks of a project, were worked out since this
    /// was last asked.
    fn worked_out() -> (usize, usize) {
        let parts = judged::WORKED_OUT.with(|worked_out| worked_out.replace(0));
        let checks = CHECKS_WORKED_OUT.with(|worked_out| worked_out.replace(0));
        (parts, checks)
    }

    // A read of the judgments of every work, or of the tests' times of the merged checks, reads what the driver keeps of
    // each work and works out nothing of it again where nothing changed: what a work adds to the judgments is worked
    // out at the first read after it grew, that work's alone, and never by a step of it; and a project's merged checks
    // once a work of it merged or a merged work changed. Fails where a read works out each work's part again, or the
    // checks of a project none of whose works changed, as each read of the System view did with every work in the
    // store; or where a step works out a part, which reads every round and call of the work.
    #[test]
    fn a_read_of_the_judgments_and_the_tests_times_works_out_nothing_again_where_nothing_changed() {
        let dir = tempfile::tempdir().expect("a directory for the store");
        let store = Store::open(dir.path().join("store.db")).expect("the store opens");
        let mut now = Time(1_800_000_000_000);
        let policy = Policy {
            samples: 2,
            program: Some("claude".to_string()),
            model_of: Box::new(|_, model| model.to_string()),
            new_session_at: Box::new(|_, _, _| None),
            model: Box::new(|_, _, _| Some("opus".to_string())),
            changed: None,
            warm: Default::default(),
        };
        let (mut driver, _) = Driver::open(
            Box::new(crate::accounts::with_account_in_use(store, "claude")),
            vec![flow(), repo_flows::home(), repo_flows::deliver()],
            [("small".to_string(), 10)].into(),
            Some(policy),
            now,
            Launch::new("test", &["claude"]),
        )
        .expect("the driver opens");
        let works: Vec<WorkNumber> = (0..3).map(|_| written(&mut driver, &mut now)).collect();
        for work in &works {
            hands_in(&mut driver, &mut now, *work, "merged");
        }
        let going = written(&mut driver, &mut now);
        assert_eq!(worked_out().0, 0, "no step works out a work's part");
        let (judged, tested) = (driver.judged(None, now), driver.tested());
        assert!(worked_out().0 > 0, "the first read works out the works' parts");
        assert_eq!(tested.len(), 1);
        assert_eq!(tested[0].checks, 3, "the three merged checks: {tested:?}");
        assert_eq!((driver.judged(None, now), driver.tested()), (judged, tested.clone()));
        assert_eq!(worked_out(), (0, 0), "a read again works out nothing");
        // The going work grows: its part alone is worked out as it does, and the checks of its project, none of whose
        // merged works changed, are not worked out again.
        now.0 += 1_000;
        let revisions = |driver: &Driver| works.iter().map(|work| driver.revision(*work)).collect::<Vec<_>>();
        let (merged, was) = (revisions(&driver), driver.revision(going));
        let fast = reading(going, "call/1", work::Source::Fast);
        (driver.happened(now, going, fast)).expect("the reading is taken");
        assert_eq!(worked_out().0, 0, "the step of the work that grew works out no part");
        assert_ne!(driver.revision(going), was, "the work that grew has a new revision");
        assert_eq!(
            revisions(&driver),
            merged,
            "the works that did not grow are held as they were"
        );
        driver.judged(None, now);
        assert_eq!(driver.tested(), tested);
        assert_eq!(
            worked_out(),
            (1, 0),
            "a read after one work grew works out its part alone, and nothing of the others"
        );
        // It merges: the next read of the tests' times brings its project's checks up once, with its own.
        hands_in(&mut driver, &mut now, going, "merged");
        worked_out();
        assert_eq!(driver.tested()[0].checks, 4);
        driver.tested();
        assert_eq!(
            worked_out(),
            (0, 1),
            "the project's checks are brought up once after a work of it merged"
        );
    }

    /// A driver on the flow that reads the tests' times, judging by two values.
    fn timing_driver(dir: &std::path::Path, now: Time) -> Driver {
        let store = Store::open(dir.join("store.db")).expect("the store opens");
        let policy = Policy {
            samples: 2,
            program: Some("claude".to_string()),
            model_of: Box::new(|_, model| model.to_string()),
            new_session_at: Box::new(|_, _, _| None),
            model: Box::new(|_, _, _| Some("opus".to_string())),
            changed: None,
            warm: Default::default(),
        };
        let (driver, _) = Driver::open(
            Box::new(crate::accounts::with_account_in_use(store, "claude")),
            vec![small(true), repo_flows::home(), repo_flows::deliver()],
            [("small".to_string(), 10)].into(),
            Some(policy),
            now,
            Launch::new("test", &["claude"]),
        )
        .expect("the driver opens");
        driver
    }

    /// How many merged checks were made from records, and read for the names of their tests, since this was last asked.
    fn made_and_read() -> (usize, usize) {
        let made = timed::MERGES_MADE.with(|made| made.replace(0));
        let read = timed::NAMES_READ.with(|read| read.replace(0));
        (made, read)
    }

    // Whatever the number of works merged before, one more merge makes its own check alone, a call of `run_tests`
    // that ends writes the tests' times without making or reading any, and a merged work whose records grew by neither
    // a merge nor a reading makes none again. Fails where a check is made again, or read for its names, for every
    // merged work.
    #[test]
    fn a_merge_makes_its_own_check_alone_and_an_ended_call_of_the_tests_reads_none() {
        for before in [1, 3] {
            let dir = tempfile::tempdir().expect("a directory for the store");
            let mut now = Time(1_800_000_000_000);
            let mut driver = timing_driver(dir.path(), now);
            let merged: Vec<WorkNumber> = (0..before).map(|_| written(&mut driver, &mut now)).collect();
            for work in &merged {
                hands_in(&mut driver, &mut now, *work, "merged");
            }
            driver.tested();
            let going = written(&mut driver, &mut now);
            let fast = reading(going, "call/1", work::Source::Fast);
            (driver.happened(now, going, fast)).expect("the reading is taken");
            let next = written(&mut driver, &mut now);
            made_and_read();
            hands_in(&mut driver, &mut now, next, "merged");
            assert_eq!(driver.tested()[0].checks, before + 1);
            assert_eq!(made_and_read(), (1, 1), "after {before} merges, one more");

            let mut todos = Vec::new();
            driver
                .write_test_times(now, going, &mut todos)
                .expect("the times are written");
            assert_eq!(made_and_read(), (0, 0), "after {before} merges, a call ends");
            let block = BlockId::from("times");
            let held = &driver.works[&going].work;
            assert!(
                decide::latest_version(&held.records, &block, None).is_some(),
                "the datum of the times is written"
            );

            driver.works.get_mut(&merged[0]).expect("the work").held.revision = next_revision();
            driver.tested();
            assert_eq!(
                made_and_read(),
                (0, 0),
                "after {before} merges, a record that is neither"
            );
        }
    }

    /// Each merged work's check with the time of each of its tests, read plainly from all the records, in the order of
    /// their times.
    fn plain_checks(driver: &Driver) -> Vec<(WorkNumber, BTreeMap<NamedTest, u64>)> {
        let mut checks = Vec::new();
        for number in driver.works.every().map(|brief| brief.head.number) {
            let held = driver.whole(number).expect("the work is read");
            if held.standing != Standing::Ended(End::Merged) {
                continue;
            }
            // A work's check is the runs its latest asking asked for.
            let latest = held.work.timed.last().expect("a reading");
            let tests: BTreeMap<NamedTest, u64> = (held.work.timed.iter())
                .filter(|t| t.reading.asking == latest.reading.asking)
                .flat_map(|t| &t.reading.tests)
                .filter_map(|t| t.millis.map(|millis| (t.test, millis)))
                .collect();
            checks.push((held.work.time_of(latest.at), number, tests));
        }
        checks.sort_by_key(|(time, work, _)| (*time, *work));
        (checks.into_iter()).map(|(_, work, tests)| (work, tests)).collect()
    }

    /// Where the latest of these checks stands, all of them of one machine, against the three before it, as the
    /// project's two samples have it judged.
    fn plain_standing(checks: &[(WorkNumber, BTreeMap<NamedTest, u64>)]) -> timed::LatestStanding {
        let ((work, last), earlier) = checks.split_last().expect("a check");
        if earlier.len() < 2 {
            return timed::LatestStanding::TooFew;
        }
        let suite = &earlier[earlier.len().saturating_sub(3)..];
        let common: Vec<&NamedTest> = (last.keys())
            .filter(|key| suite.iter().all(|(_, tests)| tests.contains_key(*key)))
            .collect();
        if common.is_empty() {
            return timed::LatestStanding::Unshared;
        }
        let mut sums: Vec<u64> = (suite.iter())
            .map(|(_, tests)| common.iter().map(|key| tests[*key]).sum())
            .collect();
        sums.sort_unstable();
        let median = (sums[(sums.len() - 1) / 2] + sums[sums.len() / 2]) as f64 / 2.0;
        let sum: u64 = common.iter().map(|key| last[*key]).sum();
        timed::LatestStanding::Judged(timed::Latest {
            work: *work,
            sum,
            median: median.round() as u64,
            line: (median * timed::SLOWER_BY).round() as u64,
            tests: common.len(),
            slower: sum as f64 > median * timed::SLOWER_BY,
        })
    }

    // A merged work that a new reading of a run is kept on, and one that is merged no more, as a reopened work, have
    // the checks made again from the records; a work merged after one that merged later than it is taken in its place
    // by time. What the driver then gives is what all the records say, read plainly here. Fails where a check keeps
    // what its records no longer say.
    #[test]
    fn the_checks_kept_follow_the_records_of_merged_works_that_change() {
        let dir = tempfile::tempdir().expect("a directory for the store");
        let mut now = Time(1_800_000_000_000);
        let mut driver = timing_driver(dir.path(), now);
        let works: Vec<WorkNumber> = (0..3).map(|_| written(&mut driver, &mut now)).collect();
        let going = written(&mut driver, &mut now);
        let agrees = |driver: &Driver, when: &str| {
            let checks = plain_checks(driver);
            let mut plain: BTreeMap<NamedTest, Vec<u64>> = BTreeMap::new();
            for (key, millis) in checks.iter().flat_map(|(_, tests)| tests) {
                plain.entry(*key).or_default().push(*millis);
            }
            let tested = driver.tested();
            assert_eq!(tested[0].checks, checks.len(), "{when}: checks");
            assert_eq!(
                tested[0].machines,
                [timed::MachineTimes {
                    machine: "m".to_string(),
                    checks: checks.len(),
                    standing: plain_standing(&checks),
                }],
                "{when}: where the latest check stands"
            );
            let series: Vec<(WorkNumber, u64)> = (tested[0].series.iter())
                .map(|row| (row.work, row.tests_millis))
                .collect();
            let sums: Vec<(WorkNumber, u64)> = (checks.iter())
                .map(|(work, tests)| (*work, tests.values().sum()))
                .collect();
            assert_eq!(series, sums, "{when}: the series");
            let slowest: Vec<f64> = (checks.iter().rev())
                .take(2)
                .filter_map(|(_, tests)| tests.values().max().map(|millis| *millis as f64))
                .collect();
            assert_eq!(
                driver.test_time(going),
                (slowest.len() == 2).then(|| crate::history::line(&slowest)).flatten(),
                "{when}: the longest one test may take"
            );
            let names: Vec<&NamedTest> = plain.keys().collect();
            assert_eq!(
                driver.merged_tests(going).iter().collect::<Vec<_>>(),
                names,
                "{when}: names"
            );
            let suites = driver.suites(going);
            let given: BTreeMap<NamedTest, Vec<u64>> =
                (suites.of.iter()).flat_map(|suite| suite.tests.clone()).collect();
            assert_eq!(given, plain, "{when}: the tests' times by machine");
        };
        // The works merge in another order than their readings were taken.
        hands_in(&mut driver, &mut now, works[2], "merged");
        hands_in(&mut driver, &mut now, works[0], "merged");
        agrees(&driver, "two merged");
        hands_in(&mut driver, &mut now, works[1], "merged");
        agrees(&driver, "one read before the latest merges");

        let mut again = reading(works[1], "run/again", work::Source::Full);
        if let Event::Timed { reading } = &mut again {
            reading.tests[0].test = NamedTest::of("unit", "b");
        }
        let changed = driver.works.get_mut(&works[1]).expect("the work");
        let held = &mut *changed.held;
        let Event::Timed { reading: again } = again else {
            unreachable!("a reading");
        };
        let at = held.work.timed.last().expect("a reading").at;
        held.work.timed.push(work::Timed { at, reading: again });
        drop(changed);
        agrees(&driver, "a new reading on a merged work");

        driver.works.get_mut(&works[1]).expect("the work").held.standing = Standing::Going;
        agrees(&driver, "a work merged no more");
        assert_eq!(driver.tested()[0].checks, 2);
    }

    // The check before a merge takes a test for new that no merged check of the work's project has: what the driver
    // gives is the tests of the merged checks alone, none before a work of the project merged, and none for a work it
    // does not hold.
    #[test]
    fn the_tests_a_work_is_judged_new_by_are_those_of_its_projects_merged_checks_alone() {
        let dir = tempfile::tempdir().expect("a directory for the store");
        let store = Store::open(dir.path().join("store.db")).expect("the store opens");
        let mut now = Time(1_800_000_000_000);
        let (mut driver, _) = Driver::open(
            Box::new(store),
            vec![flow(), repo_flows::home(), repo_flows::deliver()],
            [("small".to_string(), 10)].into(),
            None,
            now,
            Launch::new("test", &["claude"]),
        )
        .expect("the driver opens");
        let first = written(&mut driver, &mut now);
        let going = written(&mut driver, &mut now);
        assert!(
            driver.merged_tests(going).is_empty(),
            "a check that has not merged is no merged check"
        );
        hands_in(&mut driver, &mut now, first, "merged");
        let known: Vec<NamedTest> = driver.merged_tests(going).iter().copied().collect();
        assert_eq!(known, [NamedTest::of("unit", "a")]);
        assert!(driver.merged_tests(WorkNumber(999)).is_empty(), "no such work");
    }

    /// A writer that waits for the items its item depends on, and a merge, which run while the item runs.
    fn waiting() -> Compiled {
        let text = r#"
            name = "waiting"
            order = ["write", "merge"]
            [limits]
            runs = 2
            returns = 2
            calls = 3
            leaves = 3
        "#;
        let write = "title = \"Write\"\nkind = \"agent\"\nline = \"main\"\ntask = \"Write.\"\n\
                     requires = { deps = \"merged\" }\nwatches = [\"request\"]\noutputs = [\"text\"]\n\
                     [kinds]\nrequest = \"last_and_latest\"\n";
        let merge =
            "title = \"Merge\"\nkind = \"engine\"\nact = \"merge\"\nwatches = [\"text\"]\noutputs = [\"merged\"]\n";
        let source = Source {
            flow: text.to_string(),
            cells: [("write", write), ("merge", merge)]
                .iter()
                .map(|(id, text)| (id.to_string(), text.to_string()))
                .collect(),
            files: test_support::texts(&[
                (&flow::waits_file(), include_str!("../../../flow/agents/waits.toml")),
                (
                    &flow::act_file("merge"),
                    include_str!("../../../flow/agents/acts/merge.toml"),
                ),
                ("lines/main.toml", ""),
                ("blocks/request.toml", "from = \"owner\"\n"),
                (
                    "blocks/deps.toml",
                    "values = [\"waiting\", \"merged\"]\nfrom = \"dependencies\"\n\
                     writes = { merged = \"They merged.\", waiting = \"Waits for the open ones.\", none = \"None.\", \
                     item = '{item} \"{title}\": {state}', item_untitled = '{item}: {state}', \
                     state_merged = \"merged\", state_completed = \"completed\", state_cancelled = \"cancelled\", \
                     state_open = \"open\" }\n",
                ),
                ("blocks/text.toml", ""),
                ("blocks/merged.toml", "shown = true\n"),
                RUNNING_BLOCK_FILE,
            ]),
        };
        let has = Has {
            sources: [DEPENDENCIES.to_string(), RUNNING.to_string()].into(),
            acts: ["merge".to_string()].into(),
            ..Has::default()
        };
        compile(&source, &has).expect("the definition compiles")
    }

    // A read of what needs the planner decides how a work stands only where the work changed since the read before it,
    // and at a moment only once, and works out since when each work has stood so once, however many ways lead to it from
    // the works that wait for it. Here works wait for one the owner put on hold and that has stood still through many
    // moments: two on each rung of a ladder, each for both of the rung below, so that every rung doubles the ways
    // down from the top. Fails where a read decides again a work nothing happened to, or all the moments of one
    // something did, or reads a work once for each way to it.
    #[test]
    fn a_read_of_what_needs_the_planner_decides_only_what_changed_and_each_work_once() {
        const RUNGS: usize = 8;
        let dir = tempfile::tempdir().expect("a directory for the store");
        let store = Store::open(dir.path().join("store.db")).expect("the store opens");
        let mut now = Time(1_800_000_000_000);
        let (mut driver, _) = Driver::open(
            Box::new(store),
            vec![waiting(), repo_flows::home(), repo_flows::deliver()],
            [("small".to_string(), 10)].into(),
            None,
            now,
            Launch::new("test", &["claude"]),
        )
        .expect("the driver opens");
        // Each work stands under a home of its own: the works depend on one another, which no one home stands over.
        let add = |driver: &mut Driver, now: &mut Time, depends_on: Vec<ItemNumber>| -> (ItemNumber, WorkNumber) {
            let home = home(driver, now);
            now.0 += 1_000;
            let new = NewItem {
                title: "Work".to_string(),
                level: Some("1".to_string()),
                default_level: "1".to_string(),
                project: "small".to_string(),
                depends_on,
                tags: Vec::new(),
                continues: None,
                flow: "waiting".to_string(),
                writes: Vec::new(),
                follow: false,
                under: vec![home],
                root: false,
            };
            let (item, work, _, _) = driver.add(*now, new, &work::Actor::Owner).expect("the item is added");
            (item, work)
        };
        let asks = |driver: &mut Driver, now: &mut Time, work: WorkNumber| {
            now.0 += 1_000;
            let wrote = Event::Wrote {
                block: "request".into(),
                by: Outsider::Person,
                content: format!("Asked at {}.", now.0),
                matters: true,
                value: None,
            };
            driver.happened(*now, work, wrote).expect("the write is taken");
        };
        let (foot, held) = add(&mut driver, &mut now, Vec::new());
        for _ in 0..20 {
            asks(&mut driver, &mut now, held);
        }
        let mut below = vec![foot];
        let mut rungs = Vec::new();
        for _ in 0..RUNGS {
            let pair: Vec<(ItemNumber, WorkNumber)> =
                (0..2).map(|_| add(&mut driver, &mut now, below.clone())).collect();
            below = pair.iter().map(|(item, _)| *item).collect();
            rungs.extend(pair.into_iter().map(|(_, work)| work));
        }
        // The foot is put on hold, and every item is opened: the ladder goes on, and the foot does not.
        now.0 += 1_000;
        let hold = vec![(foot, Asked::Item(ItemChange::Hold(Some("Not yet.".to_string()))))];
        (driver.change(now, None, &work::Actor::Owner, hold)).expect("the foot is put on hold");
        now.0 += 1_000;
        driver.open_all(now, &work::Actor::Owner).expect("every item is opened");
        let decided = || attention::DECIDED.with(|decided| decided.replace(0));
        let since = || attention::SINCE.with(|since| since.replace(0));
        // A read, with how many standings it decided and for how many works it worked out since when they stood so.
        let read = |driver: &Driver| {
            decided();
            since();
            let lines = driver.attention().expect("the driver answers");
            let cost = (decided(), since());
            assert_eq!(lines, driver.attention_afresh().expect("the driver answers"));
            (lines, cost)
        };
        // The works of the ladder, the foot, the home each stands under, and the root of the project over the homes.
        let works = driver.works().count();
        assert_eq!(works, 2 * (2 * RUNGS + 1) + 1);
        let moments: usize = driver.unsettled().map(|kept| kept.work.moments.len()).sum();
        let (first, (decisions, read_since)) = read(&driver);
        assert_eq!(
            first.len(),
            works - 1,
            "every work but the foot, which is on hold, waits for items not going on: {first:?}"
        );
        assert!(
            decisions <= works + moments,
            "{decisions} standings decided for {works} works of {moments} moments"
        );
        assert_eq!(read_since, works, "each work was read once");
        let (again, (decisions, _)) = read(&driver);
        assert_eq!(again, first);
        assert_eq!(decisions, 0, "nothing happened since the first read");
        // The work at the foot is written to three times and stands as it did: it is decided as it stands, and at the
        // two moments that came between the reads, and no other work is.
        for _ in 0..3 {
            asks(&mut driver, &mut now, held);
        }
        let (written, (decisions, _)) = read(&driver);
        assert_eq!(written, first);
        assert_eq!(decisions, 3, "the one work that changed, and only what came since");
        // The owner takes it off hold, and it goes on: no work waits for items none of which is going on.
        now.0 += 1_000;
        let unhold = vec![(foot, Asked::Item(ItemChange::Hold(None)))];
        (driver.change(now, None, &work::Actor::Owner, unhold)).expect("the foot is taken off hold");
        let (let_on, (decisions, _)) = read(&driver);
        assert_eq!(let_on, Vec::new());
        assert_eq!(decisions, 1, "the one work that changed");
    }

    // The merged checks of a project are those of the works the engine merged: a work whose item was ended as merged
    // outside the engine adds none, though the CI read its test before. Fails where such a work is counted among them.
    #[test]
    fn a_work_merged_outside_the_engine_adds_nothing_to_the_merged_checks_of_its_project() {
        let dir = tempfile::tempdir().expect("a directory for the store");
        let store = Store::open(dir.path().join("store.db")).expect("the store opens");
        let mut now = Time(1_800_000_000_000);
        let policy = Policy {
            samples: 2,
            program: Some("claude".to_string()),
            model_of: Box::new(|_, model| model.to_string()),
            new_session_at: Box::new(|_, _, _| None),
            model: Box::new(|_, _, _| Some("opus".to_string())),
            changed: None,
            warm: Default::default(),
        };
        let (mut driver, _) = Driver::open(
            Box::new(crate::accounts::with_account_in_use(store, "claude")),
            vec![flow(), repo_flows::home(), repo_flows::deliver()],
            [("small".to_string(), 10)].into(),
            Some(policy),
            now,
            Launch::new("test", &["claude"]),
        )
        .expect("the driver opens");
        let work = added(&mut driver, &mut now);
        let full = reading(work, &format!("run/{}", work.0), work::Source::Full);
        (driver.happened(now, work, full)).expect("the reading is taken");
        let run = round_of(&driver, work);
        let item = driver.work(work).expect("the work is kept").item.number;
        now.0 += 1_000;
        let ended = vec![(item, Asked::MergedOutside(559))];
        (driver.change(now, Some("Done in a session."), &work::Actor::Owner, ended)).expect("the item is ended");
        let returned = Event::Returned {
            run,
            came: engine::Came::default(),
            spent: engine::Spent::NOTHING,
        };
        (driver.happened(now, work, returned)).expect("the return is taken");
        assert_eq!(
            driver.works[&work].standing,
            Standing::Ended(End::MergedOutside),
            "the work has ended as merged outside the engine"
        );
        assert_eq!(driver.tested(), Vec::new(), "no merged check of the project");
    }

    // The driver gives the engine's rounds how long each workflow usually takes by the project's merged checks: the
    // median of its spans in the latest samples checks, worked out again once another work merges. Fails where the
    // round is given none, older checks count, or a new merge changes nothing.
    #[test]
    fn an_engine_round_is_given_how_long_each_workflow_of_the_merged_checks_usually_takes() {
        let dir = tempfile::tempdir().expect("a directory for the store");
        let store = Store::open(dir.path().join("store.db")).expect("the store opens");
        let mut now = Time(1_800_000_000_000);
        let policy = Policy {
            samples: 1,
            program: Some("claude".to_string()),
            model_of: Box::new(|_, model| model.to_string()),
            new_session_at: Box::new(|_, _, _| None),
            model: Box::new(|_, _, _| Some("opus".to_string())),
            changed: None,
            warm: Default::default(),
        };
        let (mut driver, _) = Driver::open(
            Box::new(crate::accounts::with_account_in_use(store, "claude")),
            vec![flow(), repo_flows::home(), repo_flows::deliver()],
            [("small".to_string(), 10)].into(),
            Some(policy),
            now,
            Launch::new("test", &["claude"]),
        )
        .expect("the driver opens");
        let merges = |driver: &mut Driver, now: &mut Time, millis: u64| {
            let work = written(driver, now);
            let Event::Timed { mut reading } = reading(work, &format!("run/{}", work.0), work::Source::Full) else {
                unreachable!("a reading is of a run")
            };
            reading.workflow = "gate.yml".to_string();
            reading.jobs = vec![work::timed::Job {
                name: "walk".to_string(),
                millis: Some(millis),
                queued_millis: Some(5),
                passed: Some(true),
                named_check: false,
                machine: None,
                runner: None,
                created_at: Some(1_000),
                failed_step: None,
                cut_off: false,
                stopped_step: None,
            }];
            (driver.happened(*now, work, Event::Timed { reading })).expect("the reading is taken");
            hands_in(driver, now, work, "merged");
        };
        merges(&mut driver, &mut now, 100);
        let going = written(&mut driver, &mut now);
        assert_eq!(driver.workflow_times(going).get("gate.yml"), Some(&105));
        merges(&mut driver, &mut now, 200);
        assert_eq!(driver.workflow_times(going).get("gate.yml"), Some(&205));
        let delivers = repo_flows::deliver();
        let cell = (delivers.cells.iter())
            .find(|cell| cell.kind == flow::Kind::Engine)
            .expect("an engine cell");
        assert_eq!(driver.lines(going, cell).workflow_times, driver.workflow_times(going));
    }

    // The driver gives the check before a merge the merged checks of the work's project by machine: each machine's
    // latest samples + 1 checks with each test's times in them. Fails where a machine is left out, or a test's times
    // are not those of those checks, the earliest first.
    #[test]
    fn the_merged_checks_of_a_project_are_given_by_machine_with_each_tests_times_in_them() {
        let dir = tempfile::tempdir().expect("a directory for the store");
        let store = Store::open(dir.path().join("store.db")).expect("the store opens");
        let mut now = Time(1_800_000_000_000);
        let policy = Policy {
            samples: 2,
            program: Some("claude".to_string()),
            model_of: Box::new(|_, model| model.to_string()),
            new_session_at: Box::new(|_, _, _| None),
            model: Box::new(|_, _, _| Some("opus".to_string())),
            changed: None,
            warm: Default::default(),
        };
        let (mut driver, _) = Driver::open(
            Box::new(crate::accounts::with_account_in_use(store, "claude")),
            vec![flow(), repo_flows::home(), repo_flows::deliver()],
            [("small".to_string(), 10)].into(),
            Some(policy),
            now,
            Launch::new("test", &["claude"]),
        )
        .expect("the driver opens");
        let works: Vec<WorkNumber> = (0..4).map(|_| written(&mut driver, &mut now)).collect();
        for work in &works {
            hands_in(&mut driver, &mut now, *work, "merged");
        }
        let going = written(&mut driver, &mut now);
        let given = driver.suites(going);
        assert_eq!(given.samples, 2);
        assert_eq!(given.of.len(), 1, "the one machine the readings name: {given:?}");
        let suite = &given.of[0];
        assert_eq!(
            (suite.machine.as_str(), suite.checks),
            ("m", 3),
            "the latest samples + 1 = 3 checks"
        );
        let key = NamedTest::of("unit", "a");
        let wanted: Vec<u64> = works.iter().skip(1).map(|work| 100 + work.0).collect();
        assert_eq!(
            suite.tests[&key], wanted,
            "the times of its latest three checks, the earliest first"
        );
        assert_eq!(driver.suites(WorkNumber(999)), timed::Suites::default(), "no such work");

        // Every engine round asks: they are worked out once for these merges, and again once another work merged.
        let worked_out = || SUITES_WORKED_OUT.with(|worked_out| worked_out.replace(0));
        worked_out();
        assert_eq!(driver.suites(going), given);
        assert_eq!(driver.suites(going), given);
        assert_eq!(
            worked_out(),
            0,
            "the same merged checks give the same suites, worked out before"
        );
        hands_in(&mut driver, &mut now, going, "merged");
        let next = written(&mut driver, &mut now);
        assert_ne!(driver.suites(next), given, "the merge of another work is in them");
        assert_eq!(driver.suites(next), driver.suites(next));
        assert_eq!(worked_out(), 1, "worked out once for the new merge, not for each ask");
    }

    /// The flow of [`flow`] whose writer the owner's request runs, on a line whose session is begun anew at the
    /// installation's number, and whose merge ends no work: a flow that never ends, as a project's architect's, whose
    /// items stand at a root.
    fn endless() -> Compiled {
        let text = r#"
            name = "endless"
            root = true
            order = ["write", "merge"]
            [limits]
            runs = 2
            returns = 2
            calls = 3
            leaves = 3
        "#;
        let write = "title = \"Write\"\nkind = \"agent\"\nline = \"main\"\ntask = \"Write.\"\n\
                     watches = [\"request\"]\noutputs = [\"text\"]\n[kinds]\nrequest = \"last_and_latest\"\n";
        let merge =
            "title = \"Merge\"\nkind = \"engine\"\nact = \"merge\"\nwatches = [\"text\"]\noutputs = [\"merged\"]\n";
        let act =
            include_str!("../../../flow/agents/acts/merge.toml").replacen("ends_work = true", "ends_work = false", 1);
        let source = Source {
            flow: text.to_string(),
            cells: [("write", write), ("merge", merge)]
                .iter()
                .map(|(id, text)| (id.to_string(), text.to_string()))
                .collect(),
            files: test_support::texts(&[
                (&flow::waits_file(), include_str!("../../../flow/agents/waits.toml")),
                (&flow::act_file("merge"), act.as_str()),
                ("lines/main.toml", "anew_at_limit = true\n"),
                ("blocks/text.toml", ""),
                ("blocks/merged.toml", "shown = true\n"),
                ("blocks/request.toml", "from = \"owner\"\n"),
            ]),
        };
        let has = Has {
            acts: ["merge".to_string()].into(),
            ..Has::default()
        };
        let endless = compile(&source, &has).expect("the definition compiles");
        assert!(endless.flow.ending().is_empty(), "no cell of it ends a work");
        endless
    }

    /// A driver on a store kept in memory, with a work of [`endless`] added at a root, whose sessions are
    /// kept warm, so that a round that ends is looked at for a miss of its session's cache, and whose line's session is
    /// begun anew at a number far above what it holds, so that the context it last held is read at each step.
    fn endless_work(now: &mut Time) -> (Driver, WorkNumber) {
        let store = Store::in_memory().expect("the store opens");
        let policy = Policy {
            samples: 1,
            program: Some("claude".to_string()),
            model_of: Box::new(|_, model| model.to_string()),
            new_session_at: Box::new(|_, _, _| Some(1_000_000)),
            model: Box::new(|_, _, _| Some("opus".to_string())),
            changed: None,
            warm: [(
                "claude".to_string(),
                Warm {
                    life_ms: 3_600_000,
                    after_ms: 3_300_000,
                    unmeasured_pings: 2,
                    shape: prices::Shape {
                        written: 2.0,
                        output: Some(5.0),
                        read_most: 0.1,
                    },
                    budget: None,
                },
            )]
            .into(),
        };
        let (mut driver, _) = Driver::open(
            Box::new(crate::accounts::with_account_in_use(store, "claude")),
            vec![endless()],
            [("small".to_string(), 1), ("other".to_string(), 1)].into(),
            Some(policy),
            *now,
            Launch::new("test", &["claude"]),
        )
        .expect("the driver opens");
        now.0 += 1_000;
        let new = NewItem {
            title: "Endless".to_string(),
            level: Some("1".to_string()),
            default_level: "1".to_string(),
            project: "small".to_string(),
            flow: "endless".to_string(),
            root: true,
            ..NewItem::default()
        };
        let (_, work, _, _) = driver.add(*now, new, &work::Actor::Owner).expect("the item is added");
        (driver, work)
    }

    /// What a round of the writer took: a context of 50,000 tokens at its end.
    fn writers_spend() -> engine::Spent {
        engine::Spent {
            took: work::Took {
                usd_micros: 1_000,
                uncached_tokens: 100,
                cached_tokens: 10,
                output_tokens: 10,
                ..work::Took::NOTHING
            },
            context_tokens: Some(50_000),
            ..engine::Spent::NOTHING
        }
    }

    /// The entries the work's tally read, and those of its records and of the work read through the index kept of the
    /// records or the counted lists and maps, so far on this thread.
    fn read_so_far() -> u64 {
        history::TALLY_READ.with(std::cell::Cell::get) as u64 + decide::entries_read()
    }

    /// How many entries each thing a step took read, by what it was, in the order the steps took them.
    type Reads = Vec<(&'static str, u64)>;

    /// Takes the thing that happened to the work in a whole step, a second after the last, keeping under this name how
    /// many entries the step read ([`read_so_far`]).
    fn taken(
        driver: &mut Driver,
        now: &mut Time,
        work: WorkNumber,
        (reads, name): (&mut Reads, &'static str),
        event: Event,
    ) {
        now.0 += 1_000;
        let read = read_so_far();
        (driver.happened(*now, work, event)).unwrap_or_else(|failed| panic!("{name} is not taken: {failed:?}"));
        reads.push((name, read_so_far() - read));
    }

    /// The run of the round of the work given to be done, read as a test reads it, counting nothing.
    fn given_round(driver: &Driver, work: WorkNumber) -> decide::RunId {
        decide::uncounted(|| round_of(driver, work))
    }

    /// One more request of the owner's to the work of [`endless`], each thing it brings taken in a whole step, which
    /// reads the work before the walk, keeps it and works it out after: the writer's run, whose first round reads under
    /// half of what its session held and fails as one the run guard stopped, which begins a new session of its line,
    /// and, the work paused for the miss of the session's cache and let on, whose second round hands in its text; then
    /// the merge's round. With how many entries each step read. The first such request finds no session gone on in, and
    /// so no miss and no pause.
    fn one_more(driver: &mut Driver, now: &mut Time, work: WorkNumber) -> Reads {
        let mut reads = Reads::new();
        let request = Event::Wrote {
            block: BlockId::from("request"),
            by: decide::Outsider::Person,
            content: "Write it.".to_string(),
            matters: true,
            value: None,
        };
        taken(driver, now, work, (&mut reads, "the request"), request);
        let run = given_round(driver, work);
        let on = engine::RanOn {
            program: "claude".to_string(),
            level: "1".to_string(),
            model: "opus".to_string(),
            effort: None,
            directory: None,
            account: None,
        };
        let ran = Event::Ran {
            run,
            attempt: 1,
            on: on.clone(),
        };
        taken(driver, now, work, (&mut reads, "the try"), ran);
        let measures = work::Measures {
            model_calls: 3,
            first_read: Some(10),
            first_context: Some(40_000),
            given: 1_000,
            received: true,
            ..work::Measures::default()
        };
        let measured = Event::Measured {
            run,
            attempt: 1,
            measures,
        };
        taken(driver, now, work, (&mut reads, "the try's measures"), measured);
        let guarded = Event::Failed {
            run,
            why: "The run guard stopped the round.".to_string(),
            failure: decide::run::Failure::Guarded,
            resets: None,
            hindrance: None,
            spent: writers_spend(),
            stopped_after_ms: None,
        };
        taken(driver, now, work, (&mut reads, "the guard's stop"), guarded);
        if decide::uncounted(|| decide::paused(&driver.works[&work].work.records)) {
            taken(driver, now, work, (&mut reads, "the letting on"), Event::Resumed);
        }
        let again = given_round(driver, work);
        let ran = Event::Ran {
            run: again,
            attempt: 1,
            on,
        };
        taken(driver, now, work, (&mut reads, "the try again"), ran);
        let handed = engine::Handed {
            block: BlockId::from("text"),
            content: "The text.".to_string(),
            matters: true,
            value: None,
        };
        let returned = Event::Returned {
            run: again,
            came: engine::Came::hands_in(vec![handed]),
            spent: writers_spend(),
        };
        taken(driver, now, work, (&mut reads, "the writer's return"), returned);
        let merge = given_round(driver, work);
        let merged = engine::Handed {
            block: BlockId::from("merged"),
            content: "The merged.".to_string(),
            matters: true,
            value: None,
        };
        let returned = Event::Returned {
            run: merge,
            came: engine::Came::hands_in(vec![merged]),
            spent: engine::Spent::NOTHING,
        };
        taken(driver, now, work, (&mut reads, "the merge's return"), returned);
        reads
    }

    /// What reading the misses of the cache of the work's latest run of the writer reads, as a page of its history reads
    /// them, with how many there are.
    fn misses_of_the_latest_run(driver: &Driver, work: WorkNumber) -> (u64, usize) {
        let records = &driver.works[&work].work.records;
        let run = (records.started.iter().rev())
            .find(|s| s.cell.as_str() == "write")
            .expect("a run of the writer started")
            .run;
        let rounds = records.rounds.iter().filter(|round| round.run == run).count();
        let read = history::TALLY_READ.with(std::cell::Cell::get) as u64 + decide::entries_read();
        let misses = driver.misses_of(work, &[(run, rounds)]);
        let read = history::TALLY_READ.with(std::cell::Cell::get) as u64 + decide::entries_read() - read;
        (read, misses.len())
    }

    // One more request of the owner's to a work that never ends, read through whole steps: everything each step reads of
    // the work, before the walk, in it, as it keeps the work and as it works the work out after (how the work stands,
    // its tally, its rounds as the waits read them, the turn's stretches, the sessions it keeps warm and the prices they
    // are worth pinging by), reads as many entries of a longer history as of a shorter one, thing by thing; and so do
    // the misses of the latest run as a page reads them. What it counts is what the tally, the kept index and the
    // counted lists and maps of the records and the work count, so a plain scan of a list inside a step is counted too.
    // Fails where the tally starts over at a step, as where a step's moment came after a catch-up inside it, or where a
    // step reads every round, or every entry of a list, of the work, however it reads it.
    #[test]
    fn a_step_reads_as_many_entries_of_a_long_history_as_of_a_short_one() {
        let mut now = Time(1_800_000_000_000);
        let (mut driver, work) = endless_work(&mut now);
        // The first request finds no session gone on in; in the second, the version each block had before is its first,
        // which nothing comes before: the third and the fourth are measured.
        one_more(&mut driver, &mut now, work);
        one_more(&mut driver, &mut now, work);
        let short = one_more(&mut driver, &mut now, work);
        let (page_short, missed) = misses_of_the_latest_run(&driver, work);
        assert_eq!(
            missed, 1,
            "the first round of the writer's run missed its session's cache"
        );
        let records = &driver.works[&work].work.records;
        assert!(
            (driver.works[&work].work.sessions.iter()).any(|s| s.why == work::Why::Guarded),
            "the run guard's stop began a new session"
        );
        assert!(
            decide::lettings_on(records).len() >= 2,
            "the work was paused for the miss and let on"
        );
        assert!(short.iter().any(|(_, read)| *read > 0), "the steps read nothing");
        assert_eq!(
            one_more(&mut driver, &mut now, work),
            short,
            "entries read by each step of one more request after three and after two"
        );
        assert_eq!(
            misses_of_the_latest_run(&driver, work),
            (page_short, 1),
            "entries read for the misses of the latest run after four requests and after three"
        );
    }

    /// One more request of the owner's to the work of [`endless`], each thing it brings taken in a step a second after
    /// the last: the writer's round, measured, hands in its text, a round of the flow's history; then the merge's round.
    /// The work is let on where the end of a round paused it.
    fn one_measured(driver: &mut Driver, now: &mut Time, work: WorkNumber) {
        let mut step = |driver: &mut Driver, event: Event| {
            now.0 += 1_000;
            (driver.happened(*now, work, event)).expect("the step is taken");
        };
        let request = Event::Wrote {
            block: BlockId::from("request"),
            by: decide::Outsider::Person,
            content: "Write it.".to_string(),
            matters: true,
            value: None,
        };
        step(driver, request);
        let run = given_round(driver, work);
        let on = engine::RanOn {
            program: "claude".to_string(),
            level: "1".to_string(),
            model: "opus".to_string(),
            effort: None,
            directory: None,
            account: None,
        };
        step(driver, Event::Ran { run, attempt: 1, on });
        let measures = work::Measures {
            model_calls: 3,
            first_read: Some(45_000),
            first_context: Some(50_000),
            added: 2_000,
            given: 1_000,
            received: true,
            ..work::Measures::default()
        };
        step(
            driver,
            Event::Measured {
                run,
                attempt: 1,
                measures,
            },
        );
        let handed = |block: &str| engine::Handed {
            block: BlockId::from(block),
            content: format!("The {block}."),
            matters: true,
            value: None,
        };
        let returned = Event::Returned {
            run,
            came: engine::Came::hands_in(vec![handed("text")]),
            spent: writers_spend(),
        };
        step(driver, returned);
        if decide::uncounted(|| decide::paused(&driver.works[&work].work.records)) {
            step(driver, Event::Resumed);
        }
        let merge = given_round(driver, work);
        let returned = Event::Returned {
            run: merge,
            came: engine::Came::hands_in(vec![handed("merged")]),
            spent: engine::Spent::NOTHING,
        };
        step(driver, returned);
    }

    /// Holds the lines of each cell of the work's flow, its act lines and its limits of calls, as the driver reads them
    /// from the flow's history kept in order, to those drawn from the flow's whole history, sorted; and gives how many
    /// samples, act rounds and rows of runs of the tallies the reading read.
    fn read_in_order(driver: &Driver, work: WorkNumber) -> usize {
        let held = &driver.works[&work];
        let flow = held.head.flow.clone();
        let on_flow = || {
            (driver.works.every())
                .filter(|other| other.head.flow == flow)
                .map(|other| driver.whole(other.head.number).expect("the work is read"))
        };
        let samples = driver.history(&flow);
        let acts: Vec<&history::ActRound> = on_flow().flat_map(|other| other.tally.act_rounds()).collect();
        let rows: Vec<&history::Streaked> = on_flow().flat_map(|other| other.tally.streaks()).collect();
        let before = history::IN_ORDER_READ.with(|read| read.replace(0));
        let mut read = 0;
        for cell in &held.flow.cells {
            let lines = driver.lines(work, cell);
            read += history::IN_ORDER_READ.with(|read| read.replace(0));
            let whole = history::Lines {
                test_time: lines.test_time,
                act_time: lines.act_time,
                suites: lines.suites.clone(),
                workflow_times: lines.workflow_times.clone(),
                on_main: lines.on_main.clone(),
                built_on: lines.built_on.clone(),
                ..history::Lines::of(&samples, &cell.id, "opus", 1)
            };
            assert_eq!(lines, whole, "the lines of {}", cell.id);
            assert_eq!(
                driver.act_time(work, &cell.id),
                history::act_line(&acts, &cell.id, 1),
                "the act line of {}",
                cell.id
            );
            assert_eq!(
                driver.calls_line(work, &cell.id),
                history::calls_line(&rows, &cell.id, 1),
                "the limit of calls of {}",
                cell.id
            );
            read += history::IN_ORDER_READ.with(|read| read.replace(0));
        }
        history::IN_ORDER_READ.with(|read| read.set(before));
        read
    }

    /// One more measured request to the work `asked` ([`one_measured`]), and then the lines of the work `read` held to
    /// those of the whole history ([`read_in_order`]): how many samples, act rounds and rows of runs of the tallies the
    /// flow's history kept in order read, in the steps, where the end of a round reads the limit of calls, and after.
    fn read_after(driver: &mut Driver, now: &mut Time, asked: WorkNumber, read: WorkNumber) -> usize {
        history::IN_ORDER_READ.with(|count| count.set(0));
        one_measured(driver, now, asked);
        let in_the_steps = history::IN_ORDER_READ.with(|count| count.replace(0));
        in_the_steps + read_in_order(driver, read)
    }

    // The lines a round of a cell is judged by, the line of its act and its limit of calls are read from the flow's
    // history kept in order, and are those its whole history gives sorted, after every request; a read after one more
    // request reads that request's rounds alone, as many after four as after two; and a tally that starts over, as
    // where the work is read again from the store, has the history read anew from every tally, the same still. Fails
    // where a line read from the kept order differs from the line of the values sorted, or where a read after one more
    // round reads every round of the flow, as each round handed out did.
    #[test]
    fn the_lines_of_a_flows_history_read_from_its_kept_order_are_those_of_its_values_sorted() {
        let mut now = Time(1_800_000_000_000);
        let (mut driver, work) = endless_work(&mut now);
        let mut reads = Vec::new();
        for _ in 0..4 {
            reads.push(read_after(&mut driver, &mut now, work, work));
        }
        let tally = &driver.works[&work].tally;
        assert!(tally.samples().len() >= 4, "each request's writer's round is history");
        assert!(reads[1] > 0, "a read after one more request reads its rounds");
        assert_eq!(
            reads[3], reads[1],
            "what a read after one more request reads, after four and after two"
        );
        let whole = tally.samples().len() + tally.act_rounds().len() + tally.streaks().len();
        let Driver {
            store, works, policy, ..
        } = &mut driver;
        let change = works.get_mut(&work).expect("the work is held");
        assert!(
            reload(store.as_mut(), change.held, policy.as_ref()).is_ok(),
            "the work is read again"
        );
        drop(change);
        assert_eq!(
            read_in_order(&driver, work),
            whole,
            "a tally started over has every tally read anew"
        );
    }

    // A second work that joins the flow adds its own rounds to the flow's history kept in order, and only those; and
    // once a work leaves the flow, what it gave is taken back and no tally is read, the lines the same as those of the
    // values of the works still on it sorted. Fails where the works read before are read again as one joins or leaves,
    // or where the rounds of a work that left still count in the lines.
    #[test]
    fn a_work_that_joins_a_flow_adds_its_rounds_to_its_history_and_one_that_leaves_takes_them_back() {
        let mut now = Time(1_800_000_000_000);
        let (mut driver, first) = endless_work(&mut now);
        one_measured(&mut driver, &mut now, first);
        read_in_order(&driver, first);
        now.0 += 1_000;
        let new = NewItem {
            title: "Endless too".to_string(),
            level: Some("1".to_string()),
            default_level: "1".to_string(),
            project: "other".to_string(),
            flow: "endless".to_string(),
            root: true,
            ..NewItem::default()
        };
        let (_, second, _, _) = driver
            .add(now, new, &work::Actor::Owner)
            .expect("the second item is added");
        let read = read_after(&mut driver, &mut now, second, first);
        let values = |driver: &Driver, work: WorkNumber| {
            let tally = &driver.works[&work].tally;
            tally.samples().len() + tally.act_rounds().len() + tally.streaks().len()
        };
        assert!(values(&driver, second) > 0, "the second work's rounds are history");
        assert_eq!(
            read,
            values(&driver, second),
            "a work that joins the flow adds its own rounds alone"
        );
        driver.works.remove(&second);
        assert_eq!(
            read_in_order(&driver, first),
            0,
            "no tally of the works left on the flow is read as one leaves"
        );
    }

    // Read again from the store, as where the store does not take what the driver holds, a work's rounds as the waits
    // read them keep what came back of each failed round as the work read again holds it. Fails where they keep what the
    // work held before it was read again: every such return then in memory twice, for as long as the process runs.
    #[test]
    fn the_rounds_of_a_work_read_again_share_what_came_back_with_it() {
        let mut now = Time(1_800_000_000_000);
        let (mut driver, work) = endless_work(&mut now);
        one_more(&mut driver, &mut now, work);
        let mut held = driver.works[&work].clone();
        assert!(
            reload(driver.store.as_mut(), &mut held, None).is_ok(),
            "the work is read again"
        );
        let failed = held.rounds.failed();
        assert!(!failed.is_empty(), "the run guard stopped a round");
        for (run, number, back) in failed {
            let kept = &held.work.back[&(run, number)];
            assert!(Arc::ptr_eq(back, kept), "round {number} of run {}", run.0);
        }
    }

    /// A driver on a store of its own file, with two works added and let on, and the directory the file is in, which
    /// goes with it.
    fn two_works() -> (tempfile::TempDir, Driver, WorkNumber, WorkNumber) {
        let dir = tempfile::tempdir().expect("a directory for the store");
        let store = Store::open(dir.path().join("store.db")).expect("the store opens");
        let mut now = Time(1_800_000_000_000);
        let (mut driver, _) = Driver::open(
            Box::new(store),
            vec![flow(), repo_flows::home(), repo_flows::deliver()],
            [("small".to_string(), 1)].into(),
            None,
            now,
            Launch::new("test", &["claude"]),
        )
        .expect("the driver opens");
        let one = added(&mut driver, &mut now);
        let two = added(&mut driver, &mut now);
        (dir, driver, one, two)
    }

    // Of a work's results held in memory, the text of each the store keeps none of is dropped once the run given it
    // finished, and not while a run still open is given it; the text of a tool whose results are kept, of a call that
    // brought in what the records hold nowhere else, and of one the work held as it was read from the store, the store
    // keeps, and none is dropped. Fails where a text held in memory alone stays after the run given it finished, which
    // grew the root's work in memory for as long as the process ran.
    #[test]
    fn a_result_held_in_memory_alone_is_dropped_once_the_run_given_it_finished() {
        let (_dir, driver, one, _) = two_works();
        let mut held = driver.works[&one].clone();
        let tool = |name: &str| {
            Halt::Asked(Ask::Tool {
                name: name.to_string(),
                input: String::new(),
            })
        };
        let calls: [(u64, &str); 4] = [(901, "query"), (902, "run_tests"), (903, "look"), (904, "query")];
        for (call, name) in calls {
            held.work.halts.insert(HaltId(call), tool(name));
            // A result comes with its call's entry of having had it.
            held.work.records.push_done(decide::Done {
                halt: HaltId(call),
                at: Seq(8_000 + call),
            });
            held.work
                .results
                .insert(HaltId(call), format!("what call {call} came to").into());
        }
        held.work.brought.insert(HaltId(903), ());
        held.stored.insert(HaltId(904));
        held.work.records.push_started(decide::Started {
            run: decide::RunId(77),
            cell: "write".into(),
            at: Seq(9_000),
            because: vec![decide::Cause::Results {
                halts: calls.iter().map(|(call, _)| HaltId(*call)).collect(),
            }],
            basis: Default::default(),
        });
        let not_kept: BTreeSet<String> = ["query".to_string(), "look".to_string()].into();
        let all: BTreeSet<HaltId> = calls.iter().map(|(call, _)| HaltId(*call)).collect();
        held.drop_given(&not_kept);
        let results = |held: &Held| held.work.results.keys().copied().collect::<BTreeSet<_>>();
        assert_eq!(results(&held), all, "a result a run still open is given was dropped");
        held.work.records.push_finished(decide::Finished {
            run: decide::RunId(77),
            at: Seq(9_001),
            writes: Vec::new(),
            dealt_with: Some(Vec::new()),
            waits_for: None,
            waits_for_questions: None,
        });
        held.drop_given(&not_kept);
        let left: BTreeSet<HaltId> = [HaltId(902), HaltId(903), HaltId(904)].into();
        assert_eq!(results(&held), left);
    }

    /// Script steps of a work's records that `drop_given` reads, each entry at the next place from 10,000 on. The
    /// work's own runs and calls are numbered from 1, so a script numbers its runs from 1,001 and its calls from 9,000.
    struct Script {
        place: u64,
    }

    impl Script {
        fn at(&mut self) -> Seq {
            self.place += 1;
            Seq(self.place)
        }

        /// The run starts, for these results where any are given, and its first round begins, given its task or them.
        fn starts(&mut self, held: &mut Held, run: u64, for_results: &[u64]) {
            let halts: Vec<HaltId> = for_results.iter().copied().map(HaltId).collect();
            let because = match halts.is_empty() {
                true => Vec::new(),
                false => vec![decide::Cause::Results { halts: halts.clone() }],
            };
            let at = self.at();
            held.work.records.push_started(decide::Started {
                run: decide::RunId(run),
                cell: "write".into(),
                at,
                because,
                basis: Default::default(),
            });
            let given = match halts.is_empty() {
                true => work::Given::Task,
                false => work::Given::Results(halts),
            };
            self.round(held, run, 1, given);
        }

        /// The round of this number of the run begins, given this.
        fn round(&mut self, held: &mut Held, run: u64, number: usize, given: work::Given) {
            let at = self.at();
            held.work.records.push_rounds(decide::Round {
                run: decide::RunId(run),
                at,
            });
            held.work.given.insert((decide::RunId(run), number), given);
        }

        /// The run asks the tool `query`, whose results the store does not keep, in the call of this number, and the
        /// call has its result.
        fn asks(&mut self, held: &mut Held, run: u64, call: u64) {
            let halt = HaltId(call);
            held.work.halts.insert(
                halt,
                Halt::Asked(Ask::Tool {
                    name: "query".to_string(),
                    input: String::new(),
                }),
            );
            let at = self.at();
            held.work.records.push_halted(decide::Halted {
                halt,
                run: decide::RunId(run),
                on: None,
                at,
            });
            let at = self.at();
            held.work.records.push_done(decide::Done { halt, at });
            held.work
                .results
                .insert(halt, format!("what call {call} came to").into());
        }

        fn finishes(&mut self, held: &mut Held, run: u64) {
            let at = self.at();
            held.work.records.push_finished(decide::Finished {
                run: decide::RunId(run),
                at,
                writes: Vec::new(),
                dealt_with: Some(Vec::new()),
                waits_for: None,
                waits_for_questions: None,
            });
        }
    }

    /// The results the work holds in memory.
    fn results(held: &Held) -> BTreeSet<HaltId> {
        held.work.results.keys().copied().collect()
    }

    // A result held in memory alone is dropped at each save as the whole reading of the work drops it (every result
    // held alone, and of them those given for good, `Work::given_for_good`), after every step of a script. A call's
    // result is given to the next round of the run that asked for it, which began before the result came, and the run
    // finishes. The work loses the text of a call as it is read again from the store; the call is made again for the
    // run still open that lacked it, and given at once to that run's round already under way, with no new round; and
    // the run finishes. A run is abandoned with a result held alone, which is never dropped. A run is started for a
    // result, and finishes. Fails where a save keeps a result the whole reading drops, or drops one a run still open is
    // given.
    #[test]
    fn results_held_alone_are_dropped_as_the_whole_reading_drops_them_after_every_step() {
        let (_dir, driver, one, _) = two_works();
        let mut held = driver.works[&one].clone();
        let not_kept: BTreeSet<String> = ["query".to_string()].into();
        let mut script = Script { place: 10_000 };
        // Each step, then the save: what is left is what the whole reading leaves.
        let saved = |held: &mut Held, step: &str| {
            let work = &held.work;
            let alone: BTreeSet<HaltId> = (work.results.keys())
                .filter(|call| !held.stored.contains(*call) && !work.brought.contains_key(*call))
                .filter(|call| {
                    let tool = work.halts.get(*call);
                    matches!(tool, Some(Halt::Asked(Ask::Tool { name, .. })) if not_kept.contains(name))
                })
                .copied()
                .collect();
            let wanted: BTreeSet<HaltId> = results(held)
                .difference(&work.given_for_good(&alone))
                .copied()
                .collect();
            held.drop_given(&not_kept);
            assert_eq!(results(held), wanted, "after {step}");
        };
        script.starts(&mut held, 1001, &[]);
        script.asks(&mut held, 1001, 9501);
        saved(&mut held, "the first run asked");
        script.round(&mut held, 1001, 2, work::Given::Results(vec![HaltId(9501)]));
        saved(&mut held, "its next round was given the result");
        assert!(results(&held).contains(&HaltId(9501)), "an open run is given it");
        script.finishes(&mut held, 1001);
        saved(&mut held, "the first run finished");
        assert!(!results(&held).contains(&HaltId(9501)), "dropped once its run finished");
        // The second run asks, its next round is given the result, and the work is read again from the store, which
        // keeps no text of it: the run still open lacks it, and it is made again and given to that round at once.
        script.starts(&mut held, 1002, &[]);
        script.asks(&mut held, 1002, 9502);
        script.round(&mut held, 1002, 2, work::Given::Results(vec![HaltId(9502)]));
        saved(&mut held, "the second run's next round was given its result");
        held.work.results.remove(&HaltId(9502));
        held.stored = results(&held);
        held.alone = HeldAlone::of(&held.work);
        saved(&mut held, "the work was read again");
        let at = script.at();
        held.work.made_again.push(work::MadeAgain { at, halt: HaltId(9502) });
        held.work
            .results
            .insert(HaltId(9502), "what call 9502 came to again".into());
        saved(&mut held, "the call was made again for the round under way");
        assert!(results(&held).contains(&HaltId(9502)), "the open run is given it");
        script.finishes(&mut held, 1002);
        saved(&mut held, "the second run finished");
        assert!(
            !results(&held).contains(&HaltId(9502)),
            "dropped once the run given it again finished"
        );
        // The third run asks twice, its next round is given the first, and it is abandoned.
        script.starts(&mut held, 1003, &[]);
        script.asks(&mut held, 1003, 9503);
        script.asks(&mut held, 1003, 9504);
        script.round(&mut held, 1003, 2, work::Given::Results(vec![HaltId(9503)]));
        let at = script.at();
        held.work.records.push_abandoned(decide::Abandoned {
            run: decide::RunId(1003),
            at,
            guarded: false,
            why: None,
        });
        saved(&mut held, "the third run was abandoned");
        assert!(
            results(&held).contains(&HaltId(9503)),
            "a run abandoned gives no result for good"
        );
        // A fourth run is started for the result the third did not get, and finishes.
        script.starts(&mut held, 1004, &[9504]);
        saved(&mut held, "a run was started for the result");
        script.finishes(&mut held, 1004);
        saved(&mut held, "that run finished");
        assert!(!results(&held).contains(&HaltId(9504)));
    }

    // A save reads the results, the calls made again, the rounds and the starts the work added since the last save, and
    // the runs of the results it holds alone: as many entries after 200 calls whose results were dropped as after 10.
    // Fails where a save reads every result the work holds, or every round or start it ever had.
    #[test]
    fn a_save_reads_the_results_and_rounds_added_since_the_last_one() {
        let not_kept: BTreeSet<String> = ["query".to_string()].into();
        // Each reading starts from a copy of the same work, as the driver holds it.
        let (_dir, driver, one, _) = two_works();
        let read = |calls: u64| {
            let mut held = driver.works[&one].clone();
            let mut script = Script { place: 10_000 };
            script.starts(&mut held, 1001, &[]);
            for call in 0..calls {
                script.asks(&mut held, 1001, 20_000 + call);
                let number = call as usize + 2;
                script.round(
                    &mut held,
                    1001,
                    number,
                    work::Given::Results(vec![HaltId(20_000 + call)]),
                );
            }
            script.finishes(&mut held, 1001);
            held.drop_given(&not_kept);
            assert_eq!(held.alone.pending.len(), 0, "every result was dropped");
            // One more run asks once, is given the result, and finishes.
            script.starts(&mut held, 1002, &[]);
            script.asks(&mut held, 1002, 30_000);
            script.round(&mut held, 1002, 2, work::Given::Results(vec![HaltId(30_000)]));
            script.finishes(&mut held, 1002);
            let before = decide::entries_read();
            held.drop_given(&not_kept);
            assert!(!results(&held).contains(&HaltId(30_000)));
            decide::entries_read() - before
        };
        assert_eq!(read(10), read(200));
    }

    /// A copy of the work as the driver holds it, paused by the owner at this time, in memory alone.
    fn paused(driver: &Driver, work: WorkNumber, at: Time) -> Held {
        let mut held = driver.works[&work].clone();
        let paused = Event::Paused {
            by: Pauser::Person,
            why: Some("To see it kept.".to_string()),
            waits_for: Vec::new(),
            batch: None,
        };
        let taken = Taken {
            at,
            launch: held.launch,
            applied: held.applied,
            round: None,
        };
        engine::handle(&held.brief.flow, &mut held.work, taken, paused).expect("the pause is taken");
        held
    }

    /// The records of the work as the store keeps them.
    fn kept(driver: &Driver, work: WorkNumber) -> Result<decide::Records, store::Fault> {
        driver.store.load(work).map(|kept| kept.records)
    }

    // Two works that grew, kept together, are both kept, and each is held as the store keeps it. Fails where either is
    // not kept.
    #[test]
    fn works_kept_together_are_all_kept() {
        let (_dir, mut driver, one, two) = two_works();
        let at = Time(1_800_000_100_000);
        let (mut first, mut second) = (paused(&driver, one, at), paused(&driver, two, at));
        assert_ne!(
            first.work.records, driver.works[&one].work.records,
            "the work did not grow"
        );
        let saved = keep_all(driver.store.as_mut(), &mut [&mut first, &mut second], None);
        assert!(saved.is_ok(), "the works were not kept");
        assert_eq!(kept(&driver, one), Ok(first.work.records));
        assert_eq!(kept(&driver, two), Ok(second.work.records));
    }

    // Where the store does not take the second of two works kept together, neither is kept, not even the first, which
    // it would have taken alone, and each work in memory is brought back to what the store keeps. Fails where the first
    // is kept on its own, or held ahead of the store.
    #[test]
    fn where_the_store_does_not_take_one_of_the_works_kept_together_neither_is_kept() {
        let (_dir, mut driver, one, two) = two_works();
        let at = Time(1_800_000_100_000);
        let (one_before, two_before) = (kept(&driver, one), kept(&driver, two));
        let mut first = paused(&driver, one, at);
        // The second lacks what the store holds of it.
        let mut second = driver.works[&two].clone();
        second.work = Work::default();
        let saved = keep_all(driver.store.as_mut(), &mut [&mut first, &mut second], None);
        assert!(
            matches!(saved, Err(StepFailed::Unsaved(store::Fault::Diverged { .. }))),
            "the store took a work that lacks what it holds"
        );
        assert_eq!(
            (kept(&driver, one), kept(&driver, two)),
            (one_before.clone(), two_before.clone())
        );
        assert_eq!(
            (Ok(first.work.records), Ok(second.work.records)),
            (one_before, two_before)
        );
    }

    // What the fast requests of a project usually take is worked out from the records of its works once, and again only
    // where a work of the project holds another reading: every call of `run_tests` asks, and a read where nothing came
    // reads no work's records. Fails where each ask works it out again, or where a reading that came is not worked in.
    #[test]
    fn what_the_fast_requests_usually_take_is_worked_out_again_only_where_a_reading_came() {
        let dir = tempfile::tempdir().expect("a directory for the store");
        let store = Store::open(dir.path().join("store.db")).expect("the store opens");
        let mut now = Time(1_800_000_000_000);
        let policy = Policy {
            samples: 2,
            program: Some("claude".to_string()),
            model_of: Box::new(|_, model| model.to_string()),
            new_session_at: Box::new(|_, _, _| None),
            model: Box::new(|_, _, _| Some("opus".to_string())),
            changed: None,
            warm: Default::default(),
        };
        let (mut driver, _) = Driver::open(
            Box::new(crate::accounts::with_account_in_use(store, "claude")),
            vec![flow(), repo_flows::home(), repo_flows::deliver()],
            [("small".to_string(), 10)].into(),
            Some(policy),
            now,
            Launch::new("test", &["claude"]),
        )
        .expect("the driver opens");
        let work = added(&mut driver, &mut now);
        (driver.happened(now, work, reading(work, "call/1", work::Source::Fast))).expect("the reading is taken");
        let worked_out = || FAST_WORKED_OUT.with(|worked_out| worked_out.replace(0));
        worked_out();
        let first = driver.fast_usual(work, "{}");
        for _ in 0..5 {
            assert_eq!(driver.fast_usual(work, "{}"), first);
            assert_eq!(driver.queue_thresholds(), driver.queue_thresholds());
        }
        assert_eq!(worked_out(), 1, "worked out once for six asks, with no reading between");
        now.0 += 1_000;
        (driver.happened(now, work, reading(work, "call/2", work::Source::Fast))).expect("the reading is taken");
        driver.fast_usual(work, "{}");
        driver.fast_usual(work, "{}");
        assert_eq!(worked_out(), 1, "worked out once more for the reading that came");
        assert_eq!(
            driver.fast_usual(WorkNumber(999), "{}"),
            std::sync::Arc::default(),
            "a work that is not held has nothing usual"
        );
    }
}
