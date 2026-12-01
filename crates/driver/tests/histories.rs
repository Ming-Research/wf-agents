//! Simulated histories of several works through the driver (design document `testing`, 4). Items are added, some
//! depending on others; what the driver gives to be done is answered in a random order and in random ways; people act
//! at random; and the process stops, or the store fails, at random calls, the driver being opened anew each time on the
//! same file.
//!
//! What is checked after every step is what the harness in `support` checks after every call: the store holds what
//! the driver shows; no work has two rounds under way; what was given and not yet answered is exactly what is pending,
//! and nothing is given twice unless it was pending across an opening; the stored records walk to the decision shown;
//! every dependencies block agrees with which of the items its item depends on have merged or were cancelled; no work
//! began a run while its block said it waited; no work that waits for its dependencies merged while one of them had
//! not ended; and a work never let on has started none. When the driver stops, what it says was kept is what the
//! store holds. A round or a call of a tool that ended is judged against the lines of its history as it was when first
//! seen, however the history grew since. What needs the planner, read from what the reads before kept of each work, is
//! what working it out afresh gives; where the lines' sessions are kept warm it is read after one step in four alone, so
//! that several things happen between two reads.
//!
//! Once people stop, the works left paused are let on as their last act, and the rounds, the tools' calls, the
//! withdrawals and the stops are answered until nothing more is given: within a bound each work then waits, saying for
//! what and for whom, or has ended, and what is pending is only what people are to answer (property
//! a-work-comes-to-rest). A history with stops and failures, the owner letting on at once the works the driver pauses
//! as it opens on works going on, ends as the same history with none, each entry added at the same time.
//!
//! What a step is, roughly. In the first 0 to 79 steps people act at a step with a chance of one in four; otherwise,
//! and always once they stop, one of the things given to be done is answered, each with an equal chance:
//! - a round ends: an engine's act hands in its outputs, or, one in seven, asks for nothing; an agent hands in what its
//!   cell may write in half of them (each output with a chance of six in ten, a choice with one of its values), hands
//!   in what does not meet the flow in three in twenty (a block it may not write, or a choice with a wrong value), asks
//!   for one to three tools in three in twenty, and asks for nothing in four in twenty;
//! - a call has its result: always for a tool, and at a limit only while people act;
//! - a call withdrawn is said to be; a round stopped ends.
//!
//! A person's act is, about: a write of a block people may write, or a look where they may write none; a pause or a
//! letting on; a cancel, of a work whose round is under way where there is one; letting a cell go on, at its limit
//! where a work waits at one, and otherwise a random cell, which the driver must refuse; the result of a limit; adding
//! an item, depending on some of those
//! there; or something the driver must refuse, which must change nothing. An item is added on one of the small flows
//! of the tests or on the deliver flow as the repository defines it, whose items are made of the items they depend on
//! and wait for them at their one cell, so that items depending on a deliverable wait for it in turn. One item in five
//! is a deliverable, drawn by a generator of its own, so that the other draws keep their order.
//!
//! The process stops before a step with a chance of one in sixteen; with one in twenty-five the store is set to fail
//! at one of its next three calls, and with one in fifty the process to stop right after one of them.
//!
//! The driver has two slots. Every item is added paused; one in three is let on by the owner at once as it is added,
//! drawn by a generator of its own, and the others are let on later, as before; and, drawn by another, the owner sets
//! presses Pause all or Start all before a step with a chance of one in twenty while people act, and presses Start all
//! as people stop.
//!
//! A failing case prints its seed and the steps it took; `one_history(seed, ..)` replays it.

#[macro_use]
extern crate test_support;

#[allow(dead_code)]
#[path = "support/mod.rs"]
mod support;

use std::collections::{BTreeMap, BTreeSet};
use std::panic::{self, AssertUnwindSafe};

use decide::{BlockId, CallId, Decision, End, Outsider, Pauser, RunId, Waited};
use driver::attention::Heed;
use driver::{Asked, FirstWrite, NewItem, Todo};
use engine::{Ask, Call, Came, Effect, Event, Handed, Spent, Time};
use store::{ItemChange, ItemNumber, WorkHead, WorkNumber};
use support::*;

/// How many histories are run: enough that each class of step is reached. With a deliverable among every five items,
/// twenty-four histories reached no round stopped in one draw and no stop that kept what it was asked in another; the
/// histories take some fifteen seconds of CI for every twenty-four.
const SEEDS: u64 = 48;

/// How many steps, at most, people act in.
const PEOPLE: usize = 80;

/// How many items a history holds at most.
const ITEMS: usize = 7;

/// A small deterministic generator (xorshift), so that a seed gives the same history every time.
struct Rng(u64);

impl Rng {
    fn new(seed: u64) -> Self {
        Self(
            seed.wrapping_mul(0x9E37_79B9_7F4A_7C15)
                .wrapping_add(0x2545_F491_4F6C_DD1D)
                | 1,
        )
    }

    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }

    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }

    fn chance(&mut self, percent: u64) -> bool {
        self.next() % 100 < percent
    }
}

/// What the histories did, so that each property is known to have been put to the test.
#[derive(Default, Debug)]
struct Seen {
    stops: Stops,
    /// Openings anew between two steps.
    reopens: usize,
    /// Acts the driver refused, each leaving everything as it was.
    refused: usize,
    /// Items added while people acted.
    added: usize,
    cancels: usize,
    /// Calls given at a limit.
    limits: usize,
    /// Calls withdrawn and rounds stopped.
    withdrawn: usize,
    stopped: usize,
    /// Calls in which a work merged and another work's first round was given.
    started_at_merge: usize,
    /// Steps after which a work let on waited for its dependencies.
    waited: usize,
    /// Steps after which a work had never been let on.
    never_let_on: usize,
    /// Items let on as they were added, steps after which a work waited for a slot, and steps after which one was held
    /// back by a pause written in a batch.
    let_on_as_added: usize,
    waited_for_a_slot: usize,
    held_by_a_batch: usize,
    /// Steps after which a work waited for the turn of its project to check and merge, and steps after which a work held
    /// it.
    waited_for_the_turn: usize,
    held_the_turn: usize,
    /// Bars drawn of works that wait for the turn, each saying so as the walk does.
    bars_of_the_wait_for_the_turn: usize,
    /// Works found waiting at rest, and works found ended.
    rested_waiting: usize,
    rested_ended: usize,
    /// Rounds given again by an opening because they were pending across it.
    given_again: usize,
    /// Changes of an item the driver made, and those it refused or that changed nothing.
    changed: usize,
    change_refused: usize,
    /// Changes refused for a main dependency that would go round, and for one asked for that the change does not leave.
    detours_refused: usize,
    not_main_refused: usize,
    /// Works reopened, their items cancelled before.
    reopened: usize,
    /// Openings on works going on, at which the driver paused them until the owner let them on.
    held_at_start: usize,
    /// Keep-warm pings given.
    pinged: usize,
    /// Judgments of a round or a call of a tool that ended, seen again unchanged after a later step.
    judged: usize,
    /// Lines for the planner, read from what was kept and worked out afresh alike, after the steps it was read after: of
    /// works waiting for items none of which is going on, and of works waiting on the owner.
    idle: usize,
    for_a_person: usize,
}

/// The model every agent's round of the histories runs on.
const MODEL: &str = "the model";

/// The account a history that keeps sessions warm runs its agents under.
const ACCOUNT: &str = "work";

/// The policy the histories' driver is opened with: each line's session kept warm, at most twice in a wait, whoever
/// holds the work.
fn warm() -> driver::Policy {
    driver::Policy {
        samples: 3,
        program: "claude".to_string(),
        model_of: Box::new(|_, model| model.to_string()),
        model: Box::new(|_, _| Some(MODEL.to_string())),
        changed: None,
        warm: Some(driver::Warm {
            life_ms: 3_600_000,
            after_ms: 3_300_000,
            unmeasured_pings: 2,
            shape: driver::prices::Shape {
                written: 2.0,
                output: Some(5.0),
                read_most: 0.1,
            },
            budget: None,
        }),
    }
}

/// A history: the harness, the draws of the history and, apart, of its stops.
struct History {
    h: H,
    rng: Rng,
    /// Draws the stops and failures alone, so that a history with them makes the same choices as one without.
    faults: Option<Rng>,
    /// Draws which items are deliverables alone, so that the other draws keep the order they had before the deliver
    /// flow was among the flows.
    delivers: Rng,
    /// Draws which items are added going on, and when the owner presses Pause all or Start all, alone, so that the
    /// other draws keep the order they had before.
    room: Rng,
    /// Draws when an item is changed, and how, alone, so that the other draws keep the order they had before.
    changes: Rng,
    step: usize,
    /// How far the history waited ahead for the driver's wakes, in milliseconds.
    waited: u64,
    /// Draws when the history waits for what the driver waits for, alone, so that the other draws keep the order they
    /// had before.
    wakes: Rng,
    /// Whether the lines' sessions are kept warm, and the history waits for the driver's wakes.
    warming: bool,
    /// The calls that have their result, each with its work.
    done: Vec<(WorkNumber, CallId)>,
    log: Vec<String>,
    seen: Seen,
    /// What each round and call of a tool that ended was judged as when first seen, by its name.
    judged: BTreeMap<String, String>,
    /// Draws when what needs the planner is read, where it is not read after every step, alone, so that the other draws
    /// keep the order they had before.
    reads: Rng,
}

/// How a history ended: every work with its head and all that is kept of it, what each does next, and every round and
/// call given and answered.
#[derive(Debug, PartialEq)]
struct Ending {
    works: Vec<(WorkHead, String, Decision)>,
    ever: BTreeSet<String>,
    undone: BTreeSet<String>,
    answered: BTreeSet<String>,
}

/// The flows the histories add items on: those of the tests, and the deliver flow as the repository defines it, whose
/// items are made of the items they depend on.
fn every_flow() -> Vec<flow::Compiled> {
    let mut flows = flows();
    flows.push(deliver());
    flows.push(turning());
    flows
}

/// A writer that takes no turn, a check that takes the turn of the project to check and merge, and the merge, the
/// engine's own cell, which takes it too and so keeps it from the check on: the works of one project on it take turns,
/// whatever each round hands in.
fn turning() -> flow::Compiled {
    let flow = r#"
        name = "turning"
        order = ["write", "check", "merge"]
        [limits]
        runs = 3
        returns = 2
        calls = 3
        [lines.main]
        [blocks.request]
        people = true
        [blocks.text]
        [blocks.verdict]
        [blocks.merged]
        shown = true
        [blocks.start]
        outside = "start"
        writes = { text = "The owner started the work." }
    "#;
    let write = r#"
        title = "Write"
        kind = "agent"
        effort = "high"
        line = "main"
        task = "Write the text the request asks for."
        watches = ["start", "request"]
        outputs = ["text"]

        [kinds]
        start = "last_and_latest"
        request = "last_and_latest"
    "#;
    let check = r#"
        title = "Check"
        kind = "agent"
        effort = "high"
        line = "main"
        task = "Check the text."
        takes_turn = true
        watches = ["text"]
        outputs = ["verdict"]

        [kinds]
        text = "last_and_latest"
    "#;
    let merge = r#"
        title = "Merge"
        kind = "engine"
        act = "merge"
        takes_turn = true
        watches = ["verdict"]
        outputs = ["merged"]
    "#;
    support::compiled(flow, &[("write", write), ("check", check), ("merge", merge)])
}

impl History {
    /// A history of the seed, with stops and failures where `faults`, and with the lines' sessions kept warm and the
    /// time waited for now and then where `warming`, which no stop is drawn in: a ping is of the time and lost in a
    /// stop, so a history with stops would not end as one without. A history that keeps sessions warm runs its agents
    /// under an account the owner took, since a session is kept warm only under the account in use.
    fn new(seed: u64, faults: bool, warming: bool) -> Self {
        let mut h = H::with_policy(every_flow(), 2, warming.then_some(warm as fn() -> driver::Policy));
        h.share_homes = true;
        if warming {
            h.reads_attention = false;
            h.add_account(ACCOUNT);
            h.take_account(ACCOUNT);
        }
        Self {
            h,
            rng: Rng::new(seed),
            faults: faults.then(|| Rng::new(seed ^ 0x5DEE_CE66_D1CE_F00D)),
            delivers: Rng::new(seed ^ 0xDE11_7E2A_B1E5_0F00),
            room: Rng::new(seed ^ 0x0000_5107_5A0F_A11D),
            changes: Rng::new(seed ^ 0x00C4_A93E_D17E_0000),
            step: 0,
            waited: 0,
            wakes: Rng::new(seed ^ 0x0000_00A1_A2B3_C4D5),
            warming,
            done: Vec::new(),
            log: Vec::new(),
            seen: Seen::default(),
            judged: BTreeMap::new(),
            reads: Rng::new(seed ^ 0x0000_A77E_4710_0000),
        }
    }

    /// The time of the step: a second after the one before, the same however often the step is told, and later by as
    /// much as the history waited for the driver's wakes.
    fn time(&self) -> Time {
        Time(START + 1_000_000 + self.step as u64 * 1000 + self.waited)
    }

    /// Does the act, opening the driver anew where it or the process stopped.
    fn act(&mut self, act: Act) -> Option<Vec<Todo>> {
        self.log.push(format!("{}: {act:?}", self.step));
        let now = self.time();
        let todos = perform(&mut self.h, now, &act, &mut self.seen.stops);
        // What was told is kept by now, told again where the driver said it was not.
        if let Act::On(work, Event::Done { call, .. }) = &act {
            self.done.push((*work, *call));
        }
        if let Some(todos) = &todos {
            self.note(&act, todos);
        }
        todos
    }

    /// Counts what was given.
    fn note(&mut self, act: &Act, todos: &[Todo]) {
        for todo in todos {
            match &todo.effect {
                Effect::Call {
                    what: Call::AtLimit(_), ..
                } => self.seen.limits += 1,
                Effect::Withdraw { .. } => self.seen.withdrawn += 1,
                Effect::Ping { .. } => self.seen.pinged += 1,
                Effect::Stop { .. } => self.seen.stopped += 1,
                Effect::Round { number: 1, .. } => {
                    if let Act::On(work, _) = act
                        && *work != todo.work
                    {
                        self.seen.started_at_merge += 1;
                    }
                }
                _ => {}
            }
        }
    }

    /// The works that have not ended.
    fn going(&self) -> Vec<WorkNumber> {
        (self.h.tested())
            .map(|k| k.head.number)
            .filter(|n| !matches!(self.h.decision(*n), Decision::Ended(_)))
            .collect()
    }

    fn pick<T: Clone>(&mut self, of: &[T]) -> T {
        of[self.rng.below(of.len())].clone()
    }

    /// Adds an item, depending on some of those there, cancelled ones among them, on a random flow, with a first write
    /// or none.
    fn add(&mut self, title: &str) {
        self.add_on(title, false);
    }

    /// Adds an item as [`History::add`] does, or, where `contends`, depending on none and on the flow whose works take
    /// turns to check and merge: of two such items let on, one waits for the turn of the other, which a history reaches
    /// by chance only seldom among so many other things.
    fn add_on(&mut self, title: &str, contends: bool) {
        let numbers: Vec<ItemNumber> = self.h.tested().map(|k| k.head.item).collect();
        let depends_on: Vec<ItemNumber> = numbers.into_iter().filter(|_| self.rng.chance(35)).collect();
        let flow = ["judged", "short", "plain", "turning"][self.rng.below(4)];
        let flow = if self.delivers.chance(20) { "deliver" } else { flow };
        let (flow, depends_on) = if contends {
            ("turning", Vec::new())
        } else {
            (flow, depends_on)
        };
        let has_request = (self.h.d().flows()).any(|f| f.name == flow && f.blocks.contains_key(&block("request")));
        let writes: Vec<FirstWrite> = if self.rng.chance(50) && has_request {
            vec![first_write("request", None)]
        } else {
            Vec::new()
        };
        let new = NewItem {
            title: title.to_string(),
            level: "1".to_string(),
            project: "one".to_string(),
            depends_on,
            tags: Vec::new(),
            continues: None,
            flow: flow.to_string(),
            writes,
            why: None,
            waits_for: Vec::new(),
            follow: false,
            under: Vec::new(),
            root: false,
        };
        let let_on = self.room.chance(33);
        let depends_on = new.depends_on.clone();
        self.act(Act::Add(new));
        let (item, work) = self.h.latest();
        // Each item it depends on that stands under a home of its own is made to stand under it, as it did under the
        // first item that depended on it before every item stood under a home: the main dependency of an item is then
        // the first item that depends on it, as the refusals for one that goes round are put to the test on.
        let under_it: Vec<(ItemNumber, Asked)> = (depends_on.into_iter())
            .filter(|on| (self.h.d().main_dependent(*on)).is_some_and(|main| self.h.homes.values().any(|h| *h == main)))
            .map(|on| (item, Asked::Item(ItemChange::Main(on))))
            .collect();
        if !under_it.is_empty() {
            self.act(Act::Change(under_it));
        }
        if let_on {
            self.seen.let_on_as_added += 1;
            self.act(Act::On(work, Event::Resumed));
        }
    }

    /// A change that would make a main dependency go round, where the items stand so that one can: an item that
    /// depends on the main dependent of another item is made to depend on that other item too. None where no item
    /// stands so. Without this the draws all but never make the main dependency of an item reach another item that
    /// depends on it.
    fn round_about(&mut self) -> Option<(ItemNumber, Asked)> {
        let depends: BTreeMap<ItemNumber, Vec<ItemNumber>> = (self.h.tested())
            .map(|k| (k.head.item, k.item.depends_on.clone()))
            .collect();
        let mut made = Vec::new();
        for (of, main) in self.h.d().mains() {
            for other in depends.get(main).into_iter().flatten().filter(|other| *other != of) {
                if !depends.get(other).is_some_and(|on| on.contains(of)) {
                    made.push((*other, *of));
                }
            }
        }
        if made.is_empty() {
            return None;
        }
        let (item, on) = made[self.changes.below(made.len())];
        Some((item, Asked::Item(ItemChange::DependsOn(on))))
    }

    /// A change that asks for a main dependency the store would not keep, where the items stand so that one can: the
    /// dependency of a cancelled item on an item that another item that is not cancelled depends on, made the main
    /// one. None where no item stands so.
    fn main_on_a_cancelled_item(&mut self, cancelled: &[ItemNumber]) -> Option<(ItemNumber, Asked)> {
        let depends: BTreeMap<ItemNumber, Vec<ItemNumber>> = (self.h.tested())
            .map(|k| (k.head.item, k.item.depends_on.clone()))
            .collect();
        let mut asked = Vec::new();
        for cancel in cancelled {
            for on in depends.get(cancel).into_iter().flatten() {
                let beside = depends
                    .iter()
                    .any(|(other, of)| other != cancel && of.contains(on) && !cancelled.contains(other));
                if beside {
                    asked.push((*cancel, *on));
                }
            }
        }
        if asked.is_empty() {
            return None;
        }
        let (item, on) = asked[self.changes.below(asked.len())];
        Some((item, Asked::Item(ItemChange::Main(on))))
    }

    /// Whoever plans the work changes items, one or two together: a title or a level, what one depends on, which of the
    /// items depending on one is its main one, a cancel or the reopening of a cancelled one, which may be refused; and,
    /// three times in ten, a change that would make a main dependency go round, and, one time in six, one that asks for
    /// a main dependency of a cancelled item, where the items stand so.
    fn change(&mut self) {
        let items: Vec<ItemNumber> = self.h.tested().map(|k| k.head.item).collect();
        if items.is_empty() {
            return;
        }
        let cancelled: Vec<ItemNumber> = (self.h.tested())
            .filter(|k| self.h.decision(k.head.number) == Decision::Ended(End::Cancelled))
            .map(|k| k.head.item)
            .collect();
        let mut asked = Vec::new();
        for _ in 0..1 + usize::from(self.changes.chance(25)) {
            if self.changes.chance(30)
                && let Some(round_about) = self.round_about()
            {
                asked.push(round_about);
                continue;
            }
            if self.changes.chance(15)
                && let Some(main) = self.main_on_a_cancelled_item(&cancelled)
            {
                asked.push(main);
                continue;
            }
            let item = items[self.changes.below(items.len())];
            let on = items[self.changes.below(items.len())];
            let depends_on = (self.h.tested())
                .find(|k| k.head.item == item)
                .map(|k| k.item.depends_on.clone())
                .unwrap_or_default();
            let change = match self.changes.below(13) {
                0..=2 => Asked::Item(ItemChange::Title(format!("retitled at step {}", self.step))),
                3 => Asked::Item(ItemChange::Level(["1", "2"][self.changes.below(2)].to_string())),
                4..=6 => Asked::Item(ItemChange::DependsOn(on)),
                7 | 8 => Asked::Item(ItemChange::NoLongerDependsOn(match depends_on.as_slice() {
                    [] => on,
                    some => some[self.changes.below(some.len())],
                })),
                9 => Asked::Cancel,
                10 => Asked::Item(ItemChange::Main(match depends_on.as_slice() {
                    [] => on,
                    some => some[self.changes.below(some.len())],
                })),
                _ => match cancelled.as_slice() {
                    [] => Asked::Reopen,
                    some => {
                        asked.push((some[self.changes.below(some.len())], Asked::Reopen));
                        continue;
                    }
                },
            };
            asked.push((item, change));
        }
        let counts = |h: &H| -> (usize, usize) {
            (h.d().works()).fold((0, 0), |(changes, reopens), k| {
                (changes + k.item.changes.len(), reopens + k.work.records.reopens.len())
            })
        };
        let before = counts(&self.h);
        let (refused, not_left) = (self.h.detours_refused, self.h.not_main_refused);
        let acted = self.act(Act::Change(asked));
        self.seen.detours_refused += self.h.detours_refused - refused;
        self.seen.not_main_refused += self.h.not_main_refused - not_left;
        if acted.is_some() {
            let after = counts(&self.h);
            if after.1 > before.1 {
                self.seen.reopened += after.1 - before.1;
            }
            if after.0 > before.0 {
                self.seen.changed += 1;
            } else {
                self.seen.change_refused += 1;
            }
        }
    }

    /// Before a step the process may stop, or the store be set to fail.
    fn maybe_fault(&mut self) {
        let Some(faults) = &mut self.faults else {
            return;
        };
        if faults.chance(6) {
            self.log.push("the process stops between two steps".into());
            self.h.clock = self.time().0;
            let todos = self.h.reopen();
            self.h.check();
            self.seen.reopens += 1;
            self.seen.given_again += todos.len();
            if self.h.d().paused_together().by_engine > 0 {
                self.log
                    .push("the owner lets on the works the driver paused as it opened".into());
                self.seen.held_at_start += 1;
                self.h.lift_the_starts_pause();
            }
        } else if faults.chance(4) {
            let plan = Plan::Fail {
                op: None,
                n: 1 + faults.below(3),
                on: faults.chance(30),
            };
            self.log.push(format!("the store is set: {plan:?}"));
            self.h.arm(plan);
        } else if faults.chance(2) {
            let plan = Plan::DieAfter { n: 1 + faults.below(3) };
            self.log.push(format!("the store is set: {plan:?}"));
            self.h.arm(plan);
        }
    }

    /// One step. Says whether anything was done: once people stop, nothing is when nothing given can be answered.
    fn step(&mut self, people: bool) -> bool {
        self.maybe_fault();
        if people && self.room.chance(5) {
            let pause = self.h.d().paused_together().all() == 0;
            self.act(Act::All(pause));
        }
        if people && self.changes.chance(8) {
            self.change();
        }
        // Now and then the history waits for what the driver waits for, as the time it asks to be told comes.
        if self.warming && self.wakes.chance(10) && !self.h.dead() {
            if let Some(wake) = self.h.d().wake()
                && wake.at > self.time()
            {
                self.waited += wake.at.0 - self.time().0;
            }
            self.h.clock = self.time().0;
            if let Some(todos) = self.h.wake_up() {
                self.seen.pinged += (todos.iter())
                    .filter(|t| matches!(t.effect, Effect::Ping { .. }))
                    .count();
            }
        }
        let done = if people && self.rng.chance(25) {
            self.person_acts();
            true
        } else if self.answer(people) {
            true
        } else if people {
            self.person_acts();
            true
        } else {
            false
        };
        if done {
            self.after();
        }
        self.step += 1;
        done
    }

    /// Counts what the step left, and holds that what ended is judged as it was when first seen.
    fn after(&mut self) {
        let now = self.time();
        let d = self.h.d();
        let judged = d.judged(None, now);
        let rounds = (judged.rounds.iter()).filter_map(|((work, run, number), round)| {
            let kept = d.work(*work)?;
            let ended = (kept.work.records.returned.iter()).filter(|r| r.run == *run).count() >= *number;
            let name = format!("W{} run {} round {number}", work.0, run.0);
            ended.then(|| (name, format!("{:?} {:?}", round.cost, round.time)))
        });
        let calls = (judged.calls.iter()).filter_map(|((work, call), against)| {
            let kept = d.work(*work)?;
            let done = kept.work.records.done.iter().any(|done| done.call == *call);
            done.then(|| (format!("W{} call {}", work.0, call.0), format!("{against:?}")))
        });
        for (name, judged) in rounds.chain(calls) {
            match self.judged.get(&name) {
                Some(first) => {
                    assert_eq!(*first, judged, "{name} is judged otherwise than when it was first seen");
                    self.seen.judged += 1;
                }
                None => {
                    self.judged.insert(name, judged);
                }
            }
        }
        if !self.warming || self.reads.chance(25) {
            self.h.attention_is_as_afresh();
            for line in d.attention().expect("the driver answers") {
                match line.heed {
                    Heed::Idle { .. } => self.seen.idle += 1,
                    Heed::ForAPerson { .. } => self.seen.for_a_person += 1,
                    _ => {}
                }
            }
        }
        // The works of a project take turns to check and merge: of the works that have not ended, one holds the turn at
        // most, whatever stopped or failed before, the turn being worked out from the records alone. A work holds it
        // where the last stretch it held it is open.
        let holding: BTreeSet<u64> = (d.turn_spans().into_iter())
            .filter(|(_, _, spans)| {
                (spans.last()).is_some_and(|span| span.until.is_none() && span.stand == work::Stand::Holds)
            })
            .map(|(_, work, _)| work.0)
            .collect();
        let holders: Vec<u64> = (d.works())
            .map(|kept| kept.head.number.0)
            .filter(|number| holding.contains(number))
            .collect();
        assert!(
            holders.len() <= 1,
            "works {holders:?} hold the turn of their project at once"
        );
        for kept in self.h.tested() {
            let number = kept.head.number;
            if matches!(self.h.decision(number), Decision::Ended(_)) {
                continue;
            }
            match d.held(number) {
                Some(decide::Holder::Slot) => self.seen.waited_for_a_slot += 1,
                Some(decide::Holder::Pause) if decide::pause(&kept.work.records).is_some_and(|p| p.batch.is_some()) => {
                    self.seen.held_by_a_batch += 1
                }
                _ => {}
            }
            // A work that waits for the turn is told whose it is and since when it has wanted it, as the page shows it,
            // by the decision of the walk or by what holds its next round back: the work that has the turn as the
            // driver works it out, and the time its stretch of wanting began, a pause of its own not breaking it.
            let waits = matches!(self.h.decision(number), Decision::Wait { on, .. } if matches!(on.as_slice(), [Waited::Turn(_)]));
            let told = match (self.h.decision(number), d.held(number)) {
                (Decision::Wait { on, .. }, _) => match on.as_slice() {
                    [Waited::Turn(turn)] => Some(*turn),
                    _ => None,
                },
                (_, Some(decide::Holder::Turn(turn))) => Some(turn),
                _ => None,
            };
            if let Some(turn) = told {
                assert_eq!(
                    d.at_once().turn_of(kept.item.project.as_deref()),
                    Some(WorkNumber(turn.holder)),
                    "W{} is told a turn that is not the one the driver gives its project",
                    number.0
                );
                let since = (d.turn_spans().into_iter())
                    .find(|(_, work, _)| *work == number)
                    .and_then(|(_, _, spans)| spans.last().copied())
                    .map(|span| match span.stand {
                        work::Stand::Wants { since, .. } => since.0,
                        work::Stand::Holds => span.from.0,
                    });
                assert_eq!(
                    Some(turn.since),
                    since,
                    "W{} is told it has wanted the turn since a time its stretches do not say",
                    number.0
                );
            }
            // The bar of the work, drawn at the latest time, says the work waits for the turn where the walk or what
            // holds its next round back says it: drawn for every work that waits for it, which the histories reach
            // seldom, and for the others sampled, for drawing a bar decides the walk at each place of the work.
            let sampled = self.reads.chance(15);
            let turn_waited = told.is_some();
            if sampled || turn_waited {
                let at_once = d.at_once();
                let shared_holds = at_once.stopping.is_some() || at_once.agents.is_some() || at_once.host.is_some();
                let now = Time(self.h.clock + 1000);
                let drawn = driver::time::stretches_to(
                    &kept,
                    d.retired_spans(),
                    &d.stop_spans(),
                    &d.outside_spans(),
                    (d.turn_spans().into_iter())
                        .filter(|(project, _, _)| project.as_deref() == kept.item.project.as_deref())
                        .map(|(_, work, spans)| (work, spans))
                        .collect(),
                    now,
                    Some(now),
                    &mut driver::time::Decided::default(),
                );
                let at = Time(now.0 - 1);
                let went = (drawn.iter())
                    .find(|s| s.from <= at && at < s.until && !matches!(s.went, work::Went::Model | work::Went::Tools))
                    .map(|s| s.went);
                let held_back = (driver::time::held_waits(kept.work, now).iter())
                    .any(|(from, until, _)| *from <= at && at < *until);
                // A work no round of which began has no bar to draw.
                let has_bar = drawn
                    .iter()
                    .any(|s| matches!(s.went, work::Went::Model | work::Went::Tools));
                if has_bar && !shared_holds && !held_back {
                    assert_eq!(
                        went == Some(work::Went::Turn),
                        turn_waited,
                        "W{}: the bar says {went:?} and the walk {:?}, held back {:?}",
                        number.0,
                        self.h.decision(number),
                        d.held(number)
                    );
                    if turn_waited {
                        self.seen.bars_of_the_wait_for_the_turn += 1;
                    }
                }
            }
            if waits {
                self.seen.waited_for_the_turn += 1;
            }
            if holding.contains(&number.0) {
                self.seen.held_the_turn += 1;
            }
            if !self.h.let_on.contains(&number) {
                self.seen.never_let_on += 1;
            } else if dependencies_value(kept.flow, kept.work).as_deref() == Some(driver::WAITING) {
                self.seen.waited += 1;
            }
        }
    }

    /// Answers one of the things given to be done that can be answered now; says whether there was one.
    fn answer(&mut self, people: bool) -> bool {
        let doable: Vec<Todo> = (sorted(&self.h.outstanding).into_iter())
            .filter(|t| match &t.effect {
                Effect::Call { what, .. } => people || matches!(what, Call::Asked(Ask::Tool { .. })),
                _ => true,
            })
            .collect();
        if doable.is_empty() {
            return false;
        }
        let todo = self.pick(&doable);
        let event = match todo.effect {
            Effect::Round { run, cell, .. } => {
                // An agent's round says what it ran on, so that its session is kept warm as its model makes worth it.
                let agent = (self.h.d().work(todo.work).expect("the work").flow.cells.iter())
                    .any(|c| c.id.as_str() == cell.as_str() && c.kind == flow::Kind::Agent);
                if agent && self.warming {
                    let on = engine::RanOn {
                        program: "claude".to_string(),
                        level: "1".to_string(),
                        model: MODEL.to_string(),
                        effort: None,
                        directory: None,
                        account: Some(ACCOUNT.to_string()),
                    };
                    let ran = Event::Ran { run, attempt: 1, on };
                    if self.act(Act::On(todo.work, ran)).is_none() {
                        return true;
                    }
                }
                let came = self.came(todo.work, cell.as_str());
                Event::Returned {
                    run,
                    came,
                    spent: self.spent(run),
                }
            }
            Effect::Call { call, .. } => Event::Done {
                call,
                result: format!("the result of {}", call.0),
            },
            Effect::Withdraw { call } => Event::Done {
                call,
                result: "withdrawn".to_string(),
            },
            Effect::Stop { run } => Event::Returned {
                run,
                came: Came::asks(vec![]),
                spent: self.spent(run),
            },
            Effect::Release { .. } => Event::Released,
            Effect::Ping { line, session } => Event::Pinged {
                line,
                session,
                spent: self.spent(RunId(0)),
                failed: self.rng.chance(20).then(|| "no network".to_string()),
            },
            Effect::Tell { .. } => unreachable!("words told to a round are not held"),
        };
        self.act(Act::On(todo.work, event));
        true
    }

    /// What a round of the cell comes back with.
    fn came(&mut self, work: WorkNumber, cell: &str) -> Came {
        let kept = self.h.d().work(work).expect("the work is there");
        let flow = kept.flow.clone();
        if engine_cell(&flow, cell) {
            return if self.rng.chance(14) {
                Came::asks(vec![])
            } else {
                proper(&flow, cell)
            };
        }
        let place = flow.flow.place(&cell.into()).expect("the cell is in the flow");
        let outputs = flow.flow.cells()[place].outputs.clone();
        // A block may be handed in as changing nothing in meaning only where that can be true: it is none the cell writes
        // in a dialogue, and has a version before. A return that meets the flow does not mark any other so.
        let decided = &flow.flow.cells()[place];
        let may_stand: BTreeSet<BlockId> = (outputs.iter())
            .filter(|b| !decided.dialogues.contains_key(*b) && !decided.judges.contains_key(*b))
            .filter(|b| kept.work.records.next_number([*b]) > 1)
            .cloned()
            .collect();
        match self.rng.below(20) {
            0..=9 => {
                let mut handed = Vec::new();
                for block in outputs {
                    if !self.rng.chance(60) {
                        continue;
                    }
                    let value = (flow.blocks.get(&block))
                        .and_then(|b| b.values.clone())
                        .map(|values| values[self.rng.below(values.len())].clone());
                    let matters = self.rng.chance(70) || !may_stand.contains(&block);
                    handed.push(Handed {
                        content: format!("{block} by {cell} at {}", self.step),
                        block,
                        matters,
                        value,
                    });
                }
                Came::hands_in(handed)
            }
            10..=12 => {
                if self.rng.chance(50) {
                    hands_in(&[("request", None)])
                } else {
                    let first = outputs[0].as_str().to_string();
                    let value = flow.blocks.get(&outputs[0]).and_then(|b| b.values.as_ref());
                    // A choice with a wrong value, or a prose block with one.
                    let wrong = if value.is_some() { "maybe" } else { "yes" };
                    hands_in(&[(first.as_str(), Some(wrong))])
                }
            }
            13..=15 => {
                let n = 1 + self.rng.below(3);
                Came::asks((0..n).map(|i| tool(&format!("tool {i}"))).collect())
            }
            _ => Came::asks(vec![]),
        }
    }

    /// What a round of the run took, as its agent reports it: told apart by the run and the step.
    fn spent(&self, run: RunId) -> Spent {
        Spent {
            usd_micros: run.0,
            uncached_tokens: self.step as u64,
            cached_tokens: 0,
            output_tokens: 1,
            ..Spent::NOTHING
        }
    }

    /// A person acts.
    fn person_acts(&mut self) {
        let going = self.going();
        let r = self.rng.below(100);
        if going.is_empty() || (55..63).contains(&r) {
            if self.h.tested().count() < ITEMS {
                let title = format!("item {}", self.step);
                self.add(&title);
                self.seen.added += 1;
            } else {
                self.refuse();
            }
            return;
        }
        let work = self.pick(&going);
        let flow = self.h.d().work(work).expect("the work is there").flow.clone();
        let event = match r {
            0..=17 => {
                let people: Vec<String> = (flow.blocks.iter())
                    .filter(|(_, b)| b.writers.people)
                    .map(|(id, _)| id.0.clone())
                    .collect();
                // A flow people write nothing of, as the deliver flow, is only looked at.
                if people.is_empty() {
                    self.act(Act::On(work, Event::Look));
                    return;
                }
                let block = self.pick(&people);
                let value = (flow.blocks.get(&block.as_str().into()))
                    .and_then(|b| b.values.clone())
                    .map(|values| values[self.rng.below(values.len())].clone());
                wrote(&block, Outsider::Person, value.as_deref())
            }
            18..=29 => {
                let kept = self.h.d().work(work).expect("the work is there");
                if decide::paused(&kept.work.records) {
                    Event::Resumed
                } else {
                    Event::Paused {
                        by: Pauser::Owner,
                        why: None,
                        waits_for: Vec::new(),
                        batch: None,
                    }
                }
            }
            30..=32 => {
                // A cancel is of a work whose round is under way, where there is one, so that its round is stopped
                // and the histories reach that case.
                let under_way: Vec<WorkNumber> = (sorted(&self.h.outstanding).into_iter())
                    .filter(|t| matches!(t.effect, Effect::Round { .. }) && going.contains(&t.work))
                    .map(|t| t.work)
                    .filter(|w| (self.h.d().work(*w)).is_some_and(|k| k.work.records.cancelled().is_none()))
                    .collect();
                let work = if under_way.is_empty() {
                    work
                } else {
                    self.pick(&under_way)
                };
                self.seen.cancels += 1;
                self.act(Act::On(work, Event::Cancelled { why: None }));
                return;
            }
            33..=41 => match self.h.decision(work) {
                Decision::Wait { at, on }
                    if on
                        .iter()
                        .any(|w| matches!(w, Waited::Limit { .. } | Waited::Calls { .. })) =>
                {
                    Event::LetGo { cell: at }
                }
                // A cell the work does not wait at past its limit is not let go on: the driver refuses it, leaving
                // everything as it was.
                _ => {
                    let cells = flow.flow.cells();
                    let cell = cells[self.rng.below(cells.len())].id.clone();
                    self.log
                        .push(format!("{}: a let-go of {cell} of work {}, refused", self.step, work.0));
                    self.h
                        .refused(|d, now| d.happened(now, work, Event::LetGo { cell }).map(drop));
                    self.seen.refused += 1;
                    return;
                }
            },
            42..=54 => {
                let asked: Vec<Todo> = (sorted(&self.h.outstanding).into_iter())
                    .filter(|t| matches!(&t.effect, Effect::Call { what, .. } if !matches!(what, Call::Asked(Ask::Tool { .. }))))
                    .collect();
                if asked.is_empty() {
                    Event::Look
                } else {
                    let todo = self.pick(&asked);
                    let Effect::Call { call, .. } = todo.effect else {
                        unreachable!("a call was picked");
                    };
                    self.act(Act::On(
                        todo.work,
                        Event::Done {
                            call,
                            result: "the answer".to_string(),
                        },
                    ));
                    return;
                }
            }
            _ => {
                self.refuse();
                return;
            }
        };
        self.act(Act::On(work, event));
    }

    /// The owner lets the work on: where a pause holds it, that is taken; where none does, as where it was let on as it
    /// was added, the driver refuses it, leaving everything as it was.
    fn lets_on(&mut self, work: WorkNumber) {
        let paused = (self.h.d().work(work)).is_some_and(|kept| decide::paused(&kept.work.records));
        if paused {
            self.act(Act::On(work, Event::Resumed));
            return;
        }
        self.log.push(format!(
            "{}: a letting on of work {}, which no pause holds, refused",
            self.step, work.0
        ));
        self.h.refused(|d, now| d.happened(now, work, Event::Resumed).map(drop));
        self.seen.refused += 1;
    }

    /// Something the driver must refuse, leaving the driver and the store as they were.
    fn refuse(&mut self) {
        let works: Vec<WorkNumber> = self.h.tested().map(|k| k.head.number).collect();
        if works.is_empty() {
            return;
        }
        let pick = if self.done.is_empty() {
            self.rng.below(4)
        } else {
            self.rng.below(5)
        };
        let work = self.pick(&works);
        let (of, call) = if self.done.is_empty() {
            (work, CallId(10_000))
        } else {
            self.pick(&self.done.clone())
        };
        self.log
            .push(format!("{}: a refused act ({pick}) of work {}", self.step, work.0));
        self.h.refused(|d, now| match pick {
            0 => d
                .happened(now, work, wrote("nowhere", Outsider::Person, None))
                .map(drop),
            1 => {
                let late = Event::Done {
                    call: CallId(10_000),
                    result: "late".into(),
                };
                d.happened(now, work, late).map(drop)
            }
            2 => {
                let returned = Event::Returned {
                    run: RunId(10_000),
                    came: Came::asks(vec![]),
                    spent: Spent::NOTHING,
                };
                d.happened(now, work, returned).map(drop)
            }
            3 => d.happened(now, WorkNumber(1000), Event::Look).map(drop),
            // The result of a call that has its result already.
            _ => {
                let again = Event::Done {
                    call,
                    result: "again".into(),
                };
                d.happened(now, of, again).map(drop)
            }
        });
        self.seen.refused += 1;
    }

    /// How many steps, once people stop, the works may take before they rest (property a-work-comes-to-rest): for each
    /// work, the bound the engine's own histories state for a work alone, from its flow's limits and cells.
    fn bound(&self) -> u64 {
        (self.h.d().works())
            .map(|k| {
                let flow = k.flow;
                let rounds = u64::from(flow.limits.returns + flow.limits.calls + 2);
                let mut before: u64 = 0;
                for c in flow.flow.cells() {
                    let s = (u64::from(c.limit) + u64::from(c.calls) + 2)
                        .saturating_mul(3 + c.runs_on.len() as u64 + before);
                    before = before.saturating_add(s);
                }
                (before + 1).saturating_mul(4 * rounds + 4)
            })
            .sum::<u64>()
            + 10
    }

    fn ending(&self) -> Ending {
        let works = (self.h.d().works())
            .map(|k| (k.head.clone(), as_kept_by_time(k.work), self.h.decision(k.head.number)))
            .collect();
        Ending {
            works,
            ever: self.h.ever.clone(),
            undone: self.h.undone.clone(),
            answered: self.h.answered.clone(),
        }
    }
}

/// One history, with or without stops and failures: how it ended and what it saw.
fn one_history(seed: u64, faults: bool, warming: bool, log: &mut Vec<String>) -> (Ending, Seen) {
    let mut x = History::new(seed, faults, warming);
    let result = panic::catch_unwind(AssertUnwindSafe(|| {
        let first = 2 + x.rng.below(3);
        for i in 0..first {
            x.add_on(&format!("first {i}"), i < 2);
        }
        let works: Vec<WorkNumber> = x.h.tested().map(|k| k.head.number).collect();
        for (i, work) in works.into_iter().enumerate() {
            // The first two are let on whatever is drawn: they are the ones that take turns.
            if x.rng.chance(70) || i < 2 {
                x.lets_on(work);
            }
        }
        let people = x.rng.below(PEOPLE);
        for _ in 0..people {
            x.step(true);
        }
        // The last acts of people: Start all is pressed, and every work left paused is let on.
        x.log.push("people stop".into());
        if x.h.d().paused_together().all() > 0 {
            x.act(Act::All(false));
        }
        for work in x.going() {
            let kept = x.h.d().work(work).expect("the work is there");
            if decide::paused(&kept.work.records) {
                x.act(Act::On(work, Event::Resumed));
            }
        }
        let bound = x.bound();
        let mut steps = 0;
        while x.step(false) {
            steps += 1;
            assert!(steps <= bound, "the works have not come to rest within {bound} steps");
        }
        x.h.check();
        for kept in x.h.tested() {
            let number = kept.head.number;
            match x.h.decision(number) {
                Decision::Ended(_) => x.seen.rested_ended += 1,
                Decision::Wait { on, .. } => {
                    assert!(!on.is_empty(), "work {} waits for nothing", number.0);
                    assert!(
                        !on.iter().any(|waited| matches!(waited, Waited::Turn(_))),
                        "work {} waits at rest for a turn no work holds or has: {on:?}",
                        number.0
                    );
                    for waited in &on {
                        if let Waited::Call { on: None, .. } = waited {
                            panic!("work {} waits at rest for the engine: {on:?}", number.0);
                        }
                    }
                    x.seen.rested_waiting += 1;
                }
                // It can go on by itself no further, and is shown as waiting for the owner.
                Decision::Stalled { .. } => x.seen.rested_waiting += 1,
                other => panic!("work {} rests deciding {other:?}", number.0),
            }
        }
        for todo in x.h.d().pending() {
            let Effect::Call { what, .. } = &todo.effect else {
                panic!("at rest something other than a call is pending: {todo:?}");
            };
            assert!(
                !matches!(what, Call::Asked(Ask::Tool { .. })),
                "at rest a tool's call is pending: {todo:?}"
            );
        }
    }));
    *log = std::mem::take(&mut x.log);
    if let Err(e) = result {
        panic::resume_unwind(e);
    }
    (x.ending(), x.seen)
}

#[test]
fn many_works_keep_the_drivers_properties_with_and_without_stops_and_failures() {
    let panics = test_support::Panics::hold();
    let mut cases = test_support::Cases::default();
    let mut seen = Seen::default();
    for seed in 0..SEEDS {
        let mut log = Vec::new();
        let outcome = panics.catch(|| {
            let (stopped, mut s) = one_history(seed, true, false, &mut log);
            let mut quiet = Vec::new();
            let (straight, _) = one_history(seed, false, false, &mut quiet);
            assert_eq!(stopped, straight, "the history with stops ended otherwise than without");
            // The same history with the lines' sessions kept warm, the time waited for now and then.
            let (_, warm) = one_history(seed, false, true, &mut log);
            s.pinged += warm.pinged;
            s.judged += warm.judged;
            s.idle += warm.idle;
            s.for_a_person += warm.for_a_person;
            s
        });
        match outcome {
            Ok(s) => {
                seen.stops.kept += s.stops.kept;
                seen.stops.not_kept += s.stops.not_kept;
                seen.stops.deaths += s.stops.deaths;
                seen.reopens += s.reopens;
                seen.refused += s.refused;
                seen.added += s.added;
                seen.cancels += s.cancels;
                seen.limits += s.limits;
                seen.withdrawn += s.withdrawn;
                seen.stopped += s.stopped;
                seen.started_at_merge += s.started_at_merge;
                seen.waited += s.waited;
                seen.never_let_on += s.never_let_on;
                seen.let_on_as_added += s.let_on_as_added;
                seen.waited_for_a_slot += s.waited_for_a_slot;
                seen.held_by_a_batch += s.held_by_a_batch;
                seen.waited_for_the_turn += s.waited_for_the_turn;
                seen.held_the_turn += s.held_the_turn;
                seen.bars_of_the_wait_for_the_turn += s.bars_of_the_wait_for_the_turn;
                seen.rested_waiting += s.rested_waiting;
                seen.rested_ended += s.rested_ended;
                seen.given_again += s.given_again;
                seen.changed += s.changed;
                seen.change_refused += s.change_refused;
                seen.detours_refused += s.detours_refused;
                seen.not_main_refused += s.not_main_refused;
                seen.reopened += s.reopened;
                seen.held_at_start += s.held_at_start;
                seen.pinged += s.pinged;
                seen.judged += s.judged;
                seen.idle += s.idle;
                seen.for_a_person += s.for_a_person;
            }
            Err(panicked) => cases.add_panic(seed, &panicked, log),
        }
    }
    drop(panics);
    if let Some(report) = cases.report(SEEDS) {
        panic!("{report}");
    }
    let counts = [
        ("kept as the driver stopped", seen.stops.kept),
        ("not kept as the driver stopped", seen.stops.not_kept),
        ("the process stopped after a call", seen.stops.deaths),
        ("opened anew between steps", seen.reopens),
        ("given again by an opening", seen.given_again),
        ("openings that paused works going on", seen.held_at_start),
        ("keep-warm pings given", seen.pinged),
        ("judgments of what ended seen again unchanged", seen.judged),
        (
            "works waiting for items none of which goes on, for the planner",
            seen.idle,
        ),
        ("works waiting on the owner, for the planner", seen.for_a_person),
        ("refused", seen.refused),
        ("added while people acted", seen.added),
        ("cancelled", seen.cancels),
        ("calls at a limit", seen.limits),
        // A call is withdrawn only as a run at rest at it is abandoned or its work ends with a cell waiting for it,
        // which these histories all but never reach; the engine's own histories put it to the test.
        ("rounds stopped", seen.stopped),
        ("first rounds given by another work's merge", seen.started_at_merge),
        ("works waiting for their dependencies", seen.waited),
        ("works never let on", seen.never_let_on),
        ("items let on as they were added", seen.let_on_as_added),
        ("works waiting for a slot", seen.waited_for_a_slot),
        ("works held back by a pause written in a batch", seen.held_by_a_batch),
        (
            "works waiting for the turn to check and merge",
            seen.waited_for_the_turn,
        ),
        ("works holding the turn to check and merge", seen.held_the_turn),
        (
            "bars drawn of works that wait for the turn, which say so",
            seen.bars_of_the_wait_for_the_turn,
        ),
        ("works waiting at rest", seen.rested_waiting),
        ("works ended at rest", seen.rested_ended),
        ("items changed", seen.changed),
        ("items reopened", seen.reopened),
        ("changes of items refused or changing nothing", seen.change_refused),
        (
            "changes refused for a main dependency that would go round",
            seen.detours_refused,
        ),
        (
            "changes refused for a main dependency asked for and not left",
            seen.not_main_refused,
        ),
    ];
    let never: Vec<&str> = counts.iter().filter(|(_, n)| *n == 0).map(|(what, _)| *what).collect();
    assert!(never.is_empty(), "never put to the test: {never:?} ({seen:?})");
}
