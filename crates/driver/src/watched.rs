//! What the architect of a project watches, and the entries of [`HAPPENED`] the driver adds for it.
//!
//! The architect of a project is the work of the project's root item, whose flow keeps the record of what happened
//! ([`HAPPENED`]): the works that keep it watch the project. What they watch is a small set worked out of the records
//! of the project's other works ([`Watched`]): the items whose work ended, and how; the pauses of a person each of
//! whose items has ended; the works the engine paused, saying why; the works that are stuck; the questions to the owner
//! that stand unanswered, at their versions, the question in which a cell asks how its work is to be split told apart
//! by the cell's file; how many observations each work's runs kept from their returns; the items of other projects that
//! an item of the project depends on and that were cancelled; and whether a slot of the project is free while an item
//! of it could start.
//!
//! The driver keeps the set of each project in memory. Each call of the driver that keeps something works the sets out
//! again as it ends ([`Driver::filled`]), adds one entry of [`HAPPENED`] to the project's architect for each thing that
//! came to be since the set before ([`happened`], a function of the two sets alone), and keeps the new sets. The call
//! opens a scope of the store as it begins, where a project is watched, and commits it as it ends
//! ([`Driver::open_watch`], [`Driver::close_watch`]), so that what the call keeps and the entries it causes are kept
//! together or not at all: a stop between them keeps neither, and nothing is to be caught up as the driver opens. As
//! the driver opens, the sets are worked out of the records, and nothing is written. A call made by the architect of a
//! project, an act of its own, works the set of that project out again and adds it no entry.
//!
//! A round under way crosses the line the engine draws from its cell's past rounds by the clock, which no call of the
//! driver marks: it is to be told as the round ends. A work whose state the page cannot work out, which the page calls
//! Broken, is the page's alone: the driver has no such state to compare, and tells only that a work is stuck. A red
//! main, a nightly workflow, an observation the engine added and a round past its lines are not watched yet.

use std::collections::{BTreeMap, BTreeSet};

use decide::{End, Outsider, Pauser, Seq};
use engine::Event;
use flow::agents::fill;
use store::{ItemNumber, WorkNumber};
use work::{Actor, Time};

use crate::attention;
use crate::entries::HAPPENED;
use crate::{Driver, Failed, Fault, Held, Source, Standing, Todo, cell_now};

/// The texts the engine fills for an entry of [`HAPPENED`], which its block gives in its `writes`: one for each kind of
/// thing that happened, and the words they are made of. In each, `{item}` is an item by its number and title.
/// - `ended`: the item's work ended as the cell `{cell}` that ends it finished.
/// - `merged_outside`: the item was ended as merged outside the engine by the pull request `{pull}`, by `{who}`.
/// - `cancelled`: the item was cancelled by `{who}`.
/// - `pause_over`: every item the pause of the item's work waited for, `{items}`, has merged or was cancelled.
/// - `held`: the engine paused the item's work, saying `{why}`.
/// - `stuck`: no cell of the item's work will write what it waits for; `at_fault`: its records cannot be a work's.
/// - `asked`: the cell `{cell}` of the item's work asked the owner the question `{question}`, at version `{version}`;
///   `split`: the same, of the question in which the cell asks how its work is to be split.
/// - `observed`: the cell `{cell}` of the item's work reported an observation, whose first words are `{words}`.
/// - `cancelled_elsewhere`: the item `{other}` of the project `{project}`, which the item depends on, was cancelled by
///   `{who}`.
/// - `slot_free`: a slot of the project came free while `{count}` of its items could start, among them `{item}`.
/// - `owner`, `session` (`{name}`), `architect` (`{project}`): who did it; `because`, `{why}`: the first words of the
///   reason they gave, after the sentence, where they gave one; `between`, between two items.
pub const HAPPENED_WORDS: [&str; 18] = [
    "ended",
    "merged_outside",
    "cancelled",
    "pause_over",
    "held",
    "stuck",
    "at_fault",
    "asked",
    "split",
    "observed",
    "cancelled_elsewhere",
    "slot_free",
    "owner",
    "session",
    "architect",
    "because",
    "between",
    "engine",
];

/// How many characters of a reason an entry gives at most: its first words, so that an entry stays one short line.
const REASON_CHARS: usize = 160;

/// What the architect of a project watches of the project's works, as they stand.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Watched {
    /// How each item of the project whose work ended ended.
    pub ended: BTreeMap<ItemNumber, End>,
    /// Each item whose work a person paused waiting for items, each of which has merged or was cancelled, with the
    /// place of the pause in the work's records.
    pub pauses_over: BTreeSet<(ItemNumber, Seq)>,
    /// Each item whose work the engine paused, saying why, with the place of the pause in the work's records.
    pub held: BTreeSet<(ItemNumber, Seq)>,
    /// Each item whose work is stuck, and whether it is so because its records cannot be a work's.
    pub stuck: BTreeMap<ItemNumber, bool>,
    /// Each question to the owner that stands unanswered.
    pub questions: BTreeSet<Question>,
    /// How many observations the runs of each item's work kept from their returns, where they kept any.
    pub observed: BTreeMap<ItemNumber, usize>,
    /// Each item of the project with an item of another project that it depends on and that was cancelled.
    pub cancelled_elsewhere: BTreeSet<(ItemNumber, ItemNumber)>,
    /// Whether a slot of the project is free while an item of it could start: the works of the project's architect
    /// left out of the slots taken, so that its own rounds neither take nor free one here.
    pub slot_free: bool,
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

/// One thing that happened in a project, which its architect is told of as one entry of [`HAPPENED`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Happened {
    /// The item's work ended, so.
    Ended { item: ItemNumber, end: End },
    /// Every item the pause of the item's work waited for has merged or was cancelled.
    PauseOver { item: ItemNumber },
    /// The engine paused the item's work, saying why.
    Held { item: ItemNumber },
    /// The item's work is stuck; `fault`, because its records cannot be a work's.
    Stuck { item: ItemNumber, fault: bool },
    /// A question to the owner was asked, or asked anew.
    Asked(Question),
    /// The item's work's runs kept the observation that is `nth` among those they kept, counting from one.
    Observed { item: ItemNumber, nth: usize },
    /// The item `other`, of another project, which the item depends on, was cancelled.
    CancelledElsewhere { item: ItemNumber, other: ItemNumber },
    /// A slot of the project came free while an item of it could start.
    SlotFree,
}

/// What happened in a project between two sets of what its architect watches, in the order an entry of each is
/// written: what ended, then what waits, then what was asked and observed, then a slot that came free. A thing is new
/// where `now` holds it and `before` does not: an item ended, or ended otherwise than before; a pause over, a pause of
/// the engine, a work stuck, a question at a version and an item of another project cancelled that `before` did not
/// hold; each observation past those `before` counted; and a slot free where `before` had none. What `before` holds
/// and `now` does not, such as a question answered, an item reopened or a slot taken, is no entry.
pub fn happened(before: &Watched, now: &Watched) -> Vec<Happened> {
    let mut found = Vec::new();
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
    if now.slot_free && !before.slot_free {
        found.push(Happened::SlotFree);
    }
    found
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
    /// Whether the work is stuck, and whether it is so because its records cannot be a work's.
    stuck: Option<bool>,
    /// Each question of the work that stands unanswered: its name, the place of its latest version, and whether it is
    /// the question in which its cell asks how its work is to be split.
    questions: Vec<(String, Seq, bool)>,
    /// How many observations the work's runs kept from their returns.
    observed: usize,
    depends_on: Vec<ItemNumber>,
    /// Whether the item stands at a root of the tree, on a flow that says so: the owner lets such an item on, as he
    /// lets on a project's root, and it is none of the items the architect could start.
    root: bool,
}

impl OfWork {
    /// What the architect watches of the work as it is held now.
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
            None => (decide::questions::questions(records).into_iter())
                .filter(|(_, standing)| standing.unanswered())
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
            stuck,
            questions,
            observed: held.work.observed.len(),
            depends_on: held.item.depends_on.clone(),
            root: held.flow.root,
        }
    }
}

#[cfg(test)]
thread_local! {
    /// How many times what the architect watches of a work was worked out on this thread ([`OfWork::of`]): what a test
    /// of what a call costs reads.
    pub(crate) static WORKED_OUT: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// The projects watched now: each project with a work not ended whose flow keeps the record of what happened, with
/// those works, which are its architect.
type Watching = BTreeMap<String, BTreeSet<WorkNumber>>;

impl Driver {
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

    /// Works out again what the architect of each project watches, adds an entry of [`HAPPENED`] to each work of the
    /// project that keeps the record for each thing that happened since the set before ([`happened`]), and keeps the
    /// new sets; where it added any, gives away the slots again, and adds what is to be done to `todos`. A project
    /// watched for the first time, and the project whose architect makes the call, is told nothing. Where the store
    /// fails, the fault is given.
    pub(crate) fn notice(&mut self, now: Time, todos: &mut Vec<Todo>) -> Result<(), Fault> {
        let watching = self.watching();
        let sets = self.watched_now(&watching);
        let mut told: Vec<(WorkNumber, Vec<Happened>)> = Vec::new();
        for (project, set) in &sets {
            let Some(before) = self.watched.get(project) else {
                continue;
            };
            let works = &watching[project];
            let own = matches!(&self.acting, Some(Actor::Architect { work, .. }) if works.contains(&WorkNumber(*work)));
            if own {
                continue;
            }
            let found = happened(before, set);
            if !found.is_empty() {
                told.extend(works.iter().map(|work| (*work, found.clone())));
            }
        }
        self.watched = sets;
        let mut wrote = false;
        for (work, found) in told {
            for happened in found {
                // Each thing is found in the works its set was just worked out of, and the work keeps the record: an
                // entry is made of each.
                let Some((block, text)) = self.entry(work, &happened) else {
                    continue;
                };
                let event = Event::Wrote {
                    block: block.clone(),
                    by: Outsider::Outside,
                    content: text,
                    matters: true,
                    value: None,
                };
                self.step_one(now, work, (Source::OutsideWrite { block }, event), false, todos)?;
                wrote = true;
            }
        }
        if wrote {
            todos.extend(self.give_away(now)?);
        }
        Ok(())
    }

    /// Works out what the architect of each project watches, from the records, as the driver opens: nothing is
    /// written, and nothing that happened before is told.
    pub(crate) fn watch_from_the_records(&mut self) {
        let watching = self.watching();
        self.watched = self.watched_now(&watching);
    }

    /// Each project watched now, with the works of it that watch it: those that have not ended and whose flow keeps the
    /// record of what happened. Where no flow installed keeps it, none is watched, and no work is read.
    fn watching(&self) -> Watching {
        let keeping: BTreeSet<&str> = (self.flows.values())
            .filter(|installed| keeps_what_happened(&installed.flow))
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

    /// What the architect of each project watched now watches, as the works stand: what is kept of each work is worked
    /// out again only where the work changed since ([`OfWork`]). Nothing is worked out of the architects' own works,
    /// which no architect watches.
    fn watched_now(&mut self, watching: &Watching) -> BTreeMap<String, Watched> {
        if watching.is_empty() {
            self.of_works.clear();
            return BTreeMap::new();
        }
        let architects: BTreeSet<WorkNumber> = watching.values().flatten().copied().collect();
        let mut of_works = std::mem::take(&mut self.of_works);
        of_works.retain(|number, _| self.works.contains_key(number) && !architects.contains(number));
        for (number, held) in &self.works {
            if architects.contains(number) {
                continue;
            }
            if of_works.get(number).is_none_or(|of| of.revision != held.revision) {
                of_works.insert(*number, OfWork::of(held));
            }
        }
        let sets: BTreeMap<String, Watched> = (watching.iter())
            .map(|(project, works)| (project.clone(), self.watched_of(project, works, &of_works)))
            .collect();
        self.of_works = of_works;
        sets
    }

    /// What the architect of the project watches, these being its works, from what is kept of each work.
    fn watched_of(
        &self,
        project: &str,
        architect: &BTreeSet<WorkNumber>,
        of: &BTreeMap<WorkNumber, OfWork>,
    ) -> Watched {
        let of_item = |item: &ItemNumber| self.of_item.get(item).and_then(|work| of.get(work));
        let ended = |item: &ItemNumber| of_item(item).is_some_and(|other| other.end.is_some());
        let mut watched = Watched::default();
        let mut could_start = false;
        for (number, one) in of {
            if one.project.as_deref() != Some(project) || architect.contains(number) {
                continue;
            }
            if one.observed > 0 {
                watched.observed.insert(one.item, one.observed);
            }
            if let Some(end) = one.end {
                watched.ended.insert(one.item, end);
                continue;
            }
            match &one.pause {
                Some((Pauser::Person, at, waits)) => {
                    if !waits.is_empty() && waits.iter().all(ended) {
                        watched.pauses_over.insert((one.item, *at));
                    }
                    could_start |= !one.root && waits.iter().all(ended) && one.depends_on.iter().all(ended);
                }
                Some((Pauser::Engine, at, _)) => {
                    watched.held.insert((one.item, *at));
                }
                None => {}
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
                let elsewhere = of_item(on).filter(|other| other.project.as_deref() != Some(project));
                if elsewhere.is_some_and(|other| other.end == Some(End::Cancelled)) {
                    watched.cancelled_elsewhere.insert((one.item, *on));
                }
            }
        }
        watched.slot_free = could_start && self.slot_free_beside(project, architect);
        watched
    }

    /// Whether a slot of the project is free, the rounds of its architect, these works, not counted among those that
    /// take one. A project the slots do not name has none free.
    fn slot_free_beside(&self, project: &str, architect: &BTreeSet<WorkNumber>) -> bool {
        let Some(&slots) = self.slots.get(project) else {
            return false;
        };
        let taking: BTreeSet<WorkNumber> = (self.taking().into_iter())
            .filter(|work| !architect.contains(work))
            .collect();
        self.taken_of(&taking, Some(project), None) < slots
    }

    /// The block of [`HAPPENED`] of the work and the entry it is written of what happened, in the words its block
    /// gives; none where the work keeps no such record.
    fn entry(&self, work: WorkNumber, happened: &Happened) -> Option<(decide::BlockId, String)> {
        let held = self.works.get(&work)?;
        let (block, declared) = record_of_what_happened(&held.flow)?;
        let writes = &declared.writes;
        let words = |key: &str| writes.must(key);
        let text = match happened {
            Happened::Ended { item, end } => self.ended_words(*item, *end, writes),
            Happened::PauseOver { item } => {
                let waited = (self.held_of(*item))
                    .and_then(|held| decide::pause(&held.work.records))
                    .map(|pause| {
                        pause
                            .waits_for
                            .iter()
                            .map(|on| self.named(ItemNumber(*on)))
                            .collect::<Vec<_>>()
                    })
                    // default: a pause over has waited for items, and with none named the sentence still says whose.
                    .unwrap_or_default();
                let items = waited.join(words("between"));
                fill(words("pause_over"), &[("item", &self.named(*item)), ("items", &items)])
            }
            Happened::Held { item } => {
                let why = (self.held_of(*item))
                    .and_then(|held| decide::pause(&held.work.records))
                    .and_then(|pause| pause.why.as_deref())
                    .map(first_words);
                // default: the engine always says why it pauses a work; a pause with no reason says only whose.
                let why = why.unwrap_or_default();
                fill(words("held"), &[("item", &self.named(*item)), ("why", &why)])
            }
            Happened::Stuck { item, fault } => {
                let key = if *fault { "at_fault" } else { "stuck" };
                fill(words(key), &[("item", &self.named(*item))])
            }
            Happened::Asked(question) => {
                let held = self.held_of(question.item)?;
                let latest = (held.work.records.questions.iter()).find(|q| q.at == question.at)?;
                let version = held.kept().question_version(&latest.cell, question.at);
                // default: a question asked is a version of its cell's questions; where none is found, its place in
                // the records names it.
                let version = version.unwrap_or(question.at.0).to_string();
                let key = if question.split { "split" } else { "asked" };
                let found = [
                    ("item", self.named(question.item)),
                    ("cell", latest.cell.to_string()),
                    ("question", question.name.clone()),
                    ("version", version),
                ];
                fill(
                    words(key),
                    &found.each_ref().map(|(name, value)| (*name, value.as_str())),
                )
            }
            Happened::Observed { item, nth } => {
                let held = self.held_of(*item)?;
                let observed = held.work.observed.get(nth.checked_sub(1)?)?;
                let cell = (held.work.records.started.iter())
                    .find(|started| started.run == observed.run)
                    .map(|started| started.cell.to_string());
                let text = match held.work.back.get(&(observed.run, observed.round)) {
                    Some(work::Back::Returned { said, .. }) => said.observations.get(observed.n.checked_sub(1)?),
                    _ => None,
                }?;
                // default: a run that kept an observation was started; where its start is not found, the cell is not
                // named.
                let cell = cell.unwrap_or_default();
                let found = [
                    ("item", self.named(*item)),
                    ("cell", cell),
                    ("words", first_words(text)),
                ];
                fill(
                    words("observed"),
                    &found.each_ref().map(|(name, value)| (*name, value.as_str())),
                )
            }
            Happened::CancelledElsewhere { item, other } => {
                let theirs = self.held_of(*other)?;
                // default: an item of another project names it; one of no project, which items kept before projects
                // are, names none.
                let project = theirs.item.project.clone().unwrap_or_default();
                let at = decide::ended_at(End::Cancelled, &theirs.work.records);
                let (who, why) = self.who_and_why(theirs, at, writes);
                let found = [
                    ("item", self.named(*item)),
                    ("other", self.named(*other)),
                    ("project", project),
                    ("who", who),
                ];
                let sentence = fill(
                    words("cancelled_elsewhere"),
                    &found.each_ref().map(|(name, value)| (*name, value.as_str())),
                );
                format!("{sentence}{why}")
            }
            Happened::SlotFree => {
                let project = held.item.project.as_deref()?;
                let could = self.could_start(project);
                let first = could.first().map(|item| self.named(*item))?;
                let count = could.len().to_string();
                fill(words("slot_free"), &[("count", &count), ("item", &first)])
            }
        };
        Some((block.clone(), text))
    }

    /// The words of the entry that tells that the item's work ended, so.
    fn ended_words(&self, item: ItemNumber, end: End, writes: &flow::Texts) -> String {
        let words = |key: &str| writes.must(key);
        let named = self.named(item);
        let Some(held) = self.held_of(item) else {
            return fill(words("ended"), &[("item", &named), ("cell", "")]);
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
                // default: a work that ended by a cell has a run that finished; where none is found, no cell is named.
                let cell = cell.unwrap_or_default();
                fill(words("ended"), &[("item", &named), ("cell", &cell)])
            }
            End::MergedOutside => {
                let (who, why) = self.who_and_why(held, at, writes);
                // default: a work ended as merged outside the engine has the record of it; with none, no number is
                // given.
                let pull = (records.merged_outside()).map_or_else(String::new, |outside| outside.pull.to_string());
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

    /// The items of the project that could start now, in the order of their numbers: each paused by a person alone,
    /// every item it depends on and every item its pause waits for having merged or been cancelled. The project's
    /// architect is none of them.
    fn could_start(&self, project: &str) -> Vec<ItemNumber> {
        // default: a project no work watches has no architect, whose works would be left out.
        let architect = self.watching().remove(project).unwrap_or_default();
        let of_item = |item: &ItemNumber| self.of_item.get(item).and_then(|work| self.of_works.get(work));
        let ended = |item: &ItemNumber| of_item(item).is_some_and(|other| other.end.is_some());
        let mut could: Vec<ItemNumber> = (self.of_works.iter())
            .filter(|(number, of)| of.project.as_deref() == Some(project) && !architect.contains(*number))
            .filter(|(_, of)| of.end.is_none() && !of.root)
            .filter(|(_, of)| match &of.pause {
                Some((Pauser::Person, _, waits)) => waits.iter().all(ended) && of.depends_on.iter().all(ended),
                _ => false,
            })
            .map(|(_, of)| of.item)
            .collect();
        could.sort();
        could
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
fn record_of_what_happened(flow: &flow::Compiled) -> Option<(&decide::BlockId, &flow::Block)> {
    (flow.blocks.iter()).find(|(block, declared)| {
        declared.writers.outside.as_deref() == Some(HAPPENED) && flow.flow.adds_entries(block)
    })
}

/// Whether the flow keeps the record of what happened: its works are the architect of their project.
fn keeps_what_happened(flow: &flow::Compiled) -> bool {
    record_of_what_happened(flow).is_some()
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
