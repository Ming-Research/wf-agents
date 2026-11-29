//! The driver of simulated histories of whole works through `handle` only (design document `testing`, 4), which the
//! tests of histories share. It holds what the engine gave to be done and not yet done (rounds to end, calls to answer,
//! rounds to stop, calls to withdraw) and at each step does one of those things, or a person or the outside acts; at
//! any step the engine may stop, and the driver then forgets what it held and takes `pending` instead. What an agent
//! returns at the end of a round, and what a person or the outside does, is the test's own: its [`Part`].

use std::collections::BTreeSet;

use decide::run::Failure;
use decide::{CallId, Cause, CellId, Decision, Finished, Outsider, Pauser, Records, RunId, Started, Waited, decide};
use engine::{Ask, Back, Call, Came, Effect, Event, Refused, Spent, Time, Work, handle, pending};
use flow::Compiled;

/// A small deterministic generator (xorshift), so that a seed gives the same history every time.
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Self(
            seed.wrapping_mul(0x9E37_79B9_7F4A_7C15)
                .wrapping_add(0x2545_F491_4F6C_DD1D)
                | 1,
        )
    }

    pub fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }

    pub fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }

    pub fn chance(&mut self, percent: u64) -> bool {
        self.next() % 100 < percent
    }
}

/// What the histories of all seeds did, so that every class of step is known to occur.
#[derive(Default, Debug)]
pub struct Seen {
    pub limits: usize,
    pub abandons: usize,
    pub withdrawn: usize,
    pub refused: usize,
    pub stops: usize,
    /// Stops of the engine while the driver held a stop or a withdrawal not yet done.
    pub stops_undoing: usize,
    /// Rounds stopped by a cancel.
    pub stopped: usize,
    /// Histories that ended cancelled.
    pub cancels: usize,
    /// Rounds that failed, of a run that went on.
    pub failed: usize,
    /// Rounds given again once the work was let on, the round before them having failed.
    pub retried: usize,
    /// Runs abandoned, while the work was not cancelled, after their last round failed.
    pub failed_abandoned: usize,
    /// Histories whose work came to rest, once people stopped, not paused.
    pub rested_unpaused: usize,
    /// Rounds given while the work was paused: of a run started for a note a person wrote.
    pub paused_rounds: usize,
    /// Hand-ins that lacked a block their cell must write, by a run still open after them: sent back, or resting at
    /// the limit of returns.
    pub lacking: usize,
    /// Finished runs of cells that must write a block each time.
    pub bound_finished: usize,
    /// Releases given of what a work that ended held.
    pub released: usize,
    /// Words told to a round under way.
    pub told: usize,
    /// Cells let go on, each where the work waited at it past its limit.
    pub let_go: usize,
    /// Let-gos refused, each of a cell the work did not wait at past its limit.
    pub let_go_refused: usize,
    /// Lettings on refused, each of a work that no pause holds.
    pub resume_refused: usize,
    /// Pauses by the owner refused, each of a work that has ended.
    pub pause_refused: usize,
    /// Blocks a person wrote refused, each to a work that merged.
    pub write_refused: usize,
    /// Answers refused, each to a version that is not the question's latest.
    pub answer_not_latest: usize,
    /// Answers refused, each taking again the option the latest version is answered with.
    pub answer_again: usize,
}

/// How the work has ended, where it has, as the deciding code decides it.
fn ended(flow: &Compiled, records: &Records) -> Option<decide::End> {
    match decide(&flow.flow, records) {
        Decision::Ended(end) => Some(end),
        _ => None,
    }
}

/// Whether letting go of what the work holds failed and waits for the owner, read from the records as the design says:
/// the engine paused the work after it ended, and the owner has not let it on since.
fn letting_go_failed(records: &Records, end: decide::End) -> bool {
    let ended_at = decide::ended_at(end, records);
    let failed =
        (records.pauses.iter()).filter(|p| p.paused && p.by == Pauser::Engine && ended_at.is_some_and(|e| p.at > e));
    match failed.map(|p| p.at).max() {
        Some(at) => !records.pauses.iter().any(|p| !p.paused && p.at > at),
        None => false,
    }
}

/// Whether an answer adds nothing as the records stand: the version it names is one the question has, and it is not the
/// question's latest, or it takes again the option the latest is answered with. Read from the records alone.
fn answer_adds_nothing(flow: &Compiled, records: &Records, question: &str, version: u64, option: u64) -> bool {
    let number = |q: &decide::Questioned| engine::asked::number_of(flow, records, &q.cell, q.at);
    let named = (records.questions.iter()).any(|q| q.name == question && !q.withdrawn && number(q) == Some(version));
    let Some(latest) = records
        .questions
        .iter()
        .filter(|q| q.name == question)
        .max_by_key(|q| q.at)
    else {
        return false;
    };
    if !named {
        return false;
    }
    if latest.withdrawn || number(latest) != Some(version) {
        return true;
    }
    let answered = (records.answers.iter())
        .filter(|a| a.question == question && a.version == latest.at)
        .max_by_key(|a| a.at);
    answered.is_some_and(|a| a.option == option)
}

/// Whether the owner's act changes nothing of the work as its records stand, for the acts whose refusal is the whole
/// of the rule (a letting on, an owner's pause): a letting on where no pause holds the work, or the work has ended and
/// there is no letting go to try again; a pause of a work that has ended.
fn changes_nothing(flow: &Compiled, records: &Records, event: &Event) -> Option<bool> {
    let end = ended(flow, records);
    match event {
        Event::Resumed => Some(!decide::paused(records) || end.is_some_and(|end| !letting_go_failed(records, end))),
        Event::Paused { by: Pauser::Owner, .. } => Some(end.is_some()),
        _ => None,
    }
}

/// Whether the work waits at the cell for the owner past the cell's limit, as the deciding code reads the records: the
/// one place a cell is let go on.
pub fn waits_at_its_limit(flow: &Compiled, records: &Records, cell: &CellId) -> bool {
    match decide(&flow.flow, records) {
        Decision::Wait { at, on } => {
            at == *cell && (on.iter()).any(|w| matches!(w, Waited::Limit { .. } | Waited::Calls { .. }))
        }
        _ => false,
    }
}

/// The first finished run of the records that lacks a write of a block its cell must write, read from the records of
/// the finishes and the cells' definitions (property a-run-is-one-mechanism), said in words; none where there is none.
/// A run is held to what its cell must write where its return asked for no call, however much of what ran its round it
/// dealt with (decision a-return-hands-in-what-its-cell-must-every-time). A return with a question its cell waits for,
/// one the run asked and did not withdraw, is not held either. Nor is a run entered while
/// its cell waited ([`waited`]), nor one that only answered the owner: it dealt with its cell's own words alone, wrote
/// nothing among its cell's outputs but its answer in them, what it committed being none of them, and asked nothing
/// ([`answered_alone`]).
pub fn lacking_a_must_write(flow: &Compiled, records: &Records) -> Option<String> {
    for finished in &records.finished {
        let started = (records.started.iter())
            .find(|s| s.run == finished.run)
            .expect("a finished run started");
        let ended = (records.returned.iter())
            .filter(|r| r.run == finished.run)
            .map(|r| r.at)
            .max();
        let asked = (records.called.iter())
            .any(|c| c.run == finished.run && c.at < finished.at && ended.is_none_or(|e| c.at > e));
        let asks_and_waits =
            (records.questions.iter()).any(|q| q.run == finished.run && !q.engine && q.waits && !q.withdrawn);
        if asked || asks_and_waits || waited(records, started) || answered_alone(flow, records, finished, &started.cell)
        {
            continue;
        }
        let spec = (flow.cells.iter())
            .find(|c| c.id == started.cell)
            .expect("the cell is in the flow");
        for block in &spec.must_write {
            if !finished.writes.iter().any(|w| w.block == *block) {
                return Some(format!(
                    "run {:?} of {} finished without writing {block}, which its cell must write",
                    finished.run, started.cell
                ));
            }
        }
    }
    None
}

/// Whether the finished run of this cell only answered the owner, read from the records: it dealt with the cell's own
/// words alone, wrote nothing among the cell's outputs but its answer in them, and asked no question (design document
/// `data-and-context`, 35).
pub fn answered_alone(flow: &Compiled, records: &Records, finished: &Finished, cell: &CellId) -> bool {
    let Some(own) = engine::spoken::words_of(flow, cell) else {
        return false;
    };
    let outputs = (flow.flow.place(cell)).map_or(&[][..], |place| &flow.flow.cells()[place].outputs[..]);
    finished.dealt_with.as_deref() == Some(std::slice::from_ref(own))
        && (finished.writes.iter()).all(|w| w.block == *own || !outputs.contains(&w.block))
        && !(records.questions.iter()).any(|q| q.run == finished.run && !q.engine)
}

/// Whether the cell of the run waited, as the run started, for what an earlier run of it asked: the result of a call
/// that run asked for as its return was taken, given to no run of the cell since and not in yet; or the owner's answer
/// to a question of the cell that waits, with no answer to its latest version. A run entered meanwhile, for the owner's
/// words, answers them and goes on waiting, held to nothing its cell must write (design document `data-and-context`,
/// 42). Read from the records.
pub fn waited(records: &Records, started: &Started) -> bool {
    let at = started.at;
    let earlier: Vec<&Started> = (records.started.iter())
        .filter(|s| s.cell == started.cell && s.at < at)
        .collect();
    let given: BTreeSet<CallId> = (earlier.iter())
        .flat_map(|s| &s.because)
        .flat_map(|c| match c {
            Cause::Results { calls } => calls.clone(),
            _ => Vec::new(),
        })
        .collect();
    let open = earlier.iter().any(|s| {
        let Some(finished) = records.finished.iter().find(|f| f.run == s.run && f.at < at) else {
            return false;
        };
        let ended = (records.returned.iter()).filter(|r| r.run == s.run).map(|r| r.at).max();
        (records.called.iter()).any(|c| {
            c.run == s.run
                && c.at < finished.at
                && ended.is_none_or(|e| c.at > e)
                && !given.contains(&c.call)
                && !records.done.iter().any(|d| d.call == c.call && d.at < at)
        })
    });
    let held = (records.questions.iter())
        .filter(|q| q.cell == started.cell && q.at < at)
        .any(|q| {
            let latest = !(records.questions.iter()).any(|o| o.name == q.name && o.at > q.at && o.at < at);
            let answered = (records.answers.iter()).any(|a| a.question == q.name && a.version == q.at && a.at < at);
            latest && q.waits && !q.withdrawn && !answered
        });
    open || held
}

/// Whether the run started for a note a person wrote, or for the owner turning to its cell: one of its reasons is a
/// note that a person wrote, or a block the owner turns to the cell by that the outside wrote, since its cell last ran
/// (since the start of the run of its record, or with no record of its first run), after the version its cell's record
/// knew, and before the run started; for a cell with no record, one the run started from. A cell no run of which
/// started before has not run. Read from the records and the flow's notes; it does not ask whether the write changed
/// the block's meaning, nor, with no record, whether the cell reads it, so it is a little wider than the rule.
pub fn for_a_note(flow: &decide::Flow, records: &Records, run: RunId) -> bool {
    let r = records;
    let Some(started) = r.started.iter().find(|s| s.run == run) else {
        return false;
    };
    // Since the cell last ran: since the start of its latest run that finished dealing with something, or with none of
    // its first run. A run that only asked for calls dealt with nothing.
    let of_cell = || (r.started.iter()).filter(|s| s.cell == started.cell && s.at < started.at);
    let record = (r.finished.iter())
        .filter(|f| f.at < started.at && f.dealt_with.as_ref().is_none_or(|d| !d.is_empty()))
        .filter_map(|f| of_cell().find(|s| s.run == f.run).map(|s| (f.at, s.at)))
        .max();
    let Some(since) = record.map(|(_, at)| at).or_else(|| of_cell().map(|s| s.at).min()) else {
        return false;
    };
    let by_person = |block: &decide::BlockId, was: Option<decide::Seq>| {
        let by = if flow.is_note(block) {
            Outsider::Person
        } else if flow.interrupts(block) {
            Outsider::Outside
        } else {
            return false;
        };
        (r.written.iter())
            .any(|w| w.by == by && w.block == *block && w.at > since && Some(w.at) > was && w.at < started.at)
    };
    started.because.iter().any(|c| match c {
        Cause::NoRecord => started.basis.keys().any(|block| by_person(block, None)),
        Cause::Changed { block, was, .. } => by_person(block, *was),
        Cause::Results { .. } => false,
    })
}

/// Why the round of the run that has this number may not be given while the work is paused, if it may not: a paused
/// work gives a round only of a run started for a note a person wrote ([`for_a_note`]), and never the round after
/// one whose failure paused the work, which waits for the owner to let the work on.
pub fn held_back(flow: &Compiled, work: &Work, run: RunId, number: usize) -> Option<String> {
    if !for_a_note(&flow.flow, &work.records, run) {
        return Some(format!(
            "round {number} of {run:?}, which started for no note a person wrote"
        ));
    }
    if failure_paused(work, run, number - 1) {
        return Some(format!(
            "round {number} of {run:?}, given again after its failure paused the work"
        ));
    }
    None
}

/// What a test makes of the steps that are its own: whether a round fails, what an agent returns, and what a person or
/// the outside does.
pub trait Part {
    /// Whether the round under way, or one given to be stopped where `stopped` says so, fails as it ends instead of
    /// returning, `people` saying whether people still act.
    fn fails(&mut self, d: &mut Driver, stopped: bool, people: bool) -> bool;

    /// How the round under way of this run of this cell fails as it ends, where its carrier finds it cannot go on, as
    /// the check before the merge fails in passing on a head the review has not seen: the kind of the failure and why.
    /// None where it returns; a part says none unless it says otherwise.
    fn failure(&mut self, _: &mut Driver, _: RunId, _: &str) -> Option<(Failure, String)> {
        None
    }

    /// What the round under way of this run of this cell returns as it ends.
    fn returns(&mut self, d: &mut Driver, run: RunId, cell: &str) -> Came;

    /// What a person or the outside does now.
    fn acts(&mut self, d: &mut Driver) -> Event;
}

/// A key that orders effects the same way however they came to be held.
pub fn key(effect: &Effect) -> String {
    format!("{effect:?}")
}

/// A history being driven: the work, and what the driver holds to be done.
pub struct Driver {
    pub flow: Compiled,
    pub work: Work,
    pub rng: Rng,
    /// Draws the stops alone, so that a history with stops makes the same choices as one without.
    pub stops: Option<Rng>,
    /// What the engine gave to be done and is not yet done, in a fixed order.
    pub held: Vec<Effect>,
    /// Every round given, by run and number.
    pub rounds: BTreeSet<(RunId, usize)>,
    /// Calls that were withdrawn or have their result.
    pub closed: Vec<CallId>,
    /// The driver's clock, in milliseconds; it never goes back.
    pub clock: u64,
    /// Whether the work is paused, by whoever, as the records said after the last event.
    pub paused: bool,
    pub log: Vec<String>,
    pub seen: Seen,
}

impl Driver {
    /// The driver of a history of a new work on this flow, drawing from this generator; with stops of the engine
    /// drawn apart, from the seed, where `stops` says so.
    pub fn new(flow: Compiled, rng: Rng, seed: u64, stops: bool) -> Self {
        Self {
            flow,
            work: Work::default(),
            rng,
            stops: stops.then(|| Rng::new(seed ^ 0x5DEE_CE66_D1CE_F00D)),
            held: Vec::new(),
            rounds: BTreeSet::new(),
            closed: Vec::new(),
            clock: 1_800_000_000_000,
            paused: false,
            log: Vec::new(),
            seen: Seen::default(),
        }
    }

    pub fn note(&mut self, what: String) {
        self.log.push(what);
    }

    /// Hands the event to the loop, and takes what is to be done, or checks a refusal left the work as it was.
    pub fn take(&mut self, event: Event) -> bool {
        self.note(format!("event: {event:?}"));
        let before = self.work.clone();
        let failed = matches!(event, Event::Failed { .. });
        // A cell is let go on exactly where the work waits at it past its limit; anywhere else the let-go is refused.
        let at_its_limit = match &event {
            Event::LetGo { cell } => Some(waits_at_its_limit(&self.flow, &self.work.records, cell)),
            _ => None,
        };
        // An act that changes nothing is refused, and one that changes something is not (a letting on, a pause).
        let nothing = changes_nothing(&self.flow, &self.work.records, &event);
        let ended_before = ended(&self.flow, &self.work.records);
        let persons_write = matches!(
            event,
            Event::Wrote {
                by: Outsider::Person,
                ..
            }
        );
        let resumes = matches!(event, Event::Resumed);
        // An answer is taken only to the latest version of its question, with an option other than the one the latest
        // version is answered with.
        let answers = match &event {
            Event::Answer {
                question,
                version,
                option,
            } => Some(answer_adds_nothing(
                &self.flow,
                &self.work.records,
                question,
                *version,
                *option,
            )),
            _ => None,
        };
        // The driver's clock: a second for each thing it hands the engine, so that a history with stops keeps the same
        // times as one without.
        self.clock += 1000;
        let now = Time(self.clock);
        match handle(&self.flow, &mut self.work, now, event) {
            Ok(effects) => {
                self.note(format!("effects: {effects:?}"));
                if let Some(at_its_limit) = at_its_limit {
                    assert!(
                        at_its_limit,
                        "a cell the work did not wait at past its limit was let go on"
                    );
                    self.seen.let_go += 1;
                }
                assert_ne!(nothing, Some(true), "an act that changes nothing was taken");
                assert!(
                    !(persons_write && matches!(ended_before, Some(decide::End::Merged | decide::End::MergedOutside))),
                    "a person's block was written to a work that merged"
                );
                assert_ne!(answers, Some(true), "an answer that adds nothing was taken");
                if failed && decide::pause(&self.work.records).is_some_and(|p| p.by == Pauser::Engine) {
                    self.seen.failed += 1;
                }
                let r = &self.work.records;
                for a in &r.abandoned[before.records.abandoned.len()..] {
                    let ended = r.returned.iter().filter(|e| e.run == a.run).count();
                    let last = self.work.back.get(&(a.run, ended));
                    if r.cancelled().is_none() && matches!(last, Some(Back::Failed { .. })) {
                        self.seen.failed_abandoned += 1;
                    }
                }
                self.paused = decide::paused(&self.work.records);
                for effect in effects {
                    match &effect {
                        // Words told to a round under way are handed to it and kept by no one: a stop does not give
                        // them again.
                        Effect::Tell { run, .. } => {
                            let r = &self.work.records;
                            let began = r.rounds.iter().filter(|x| x.run == *run).count();
                            let ended = r.returned.iter().filter(|x| x.run == *run).count();
                            assert!(began > ended, "words are told to a run with no round under way");
                            self.seen.told += 1;
                            continue;
                        }
                        Effect::Round { run, number, .. } => {
                            assert!(
                                self.rounds.insert((*run, *number)),
                                "round {number} of {run:?} given twice"
                            );
                            if matches!(self.work.back.get(&(*run, number - 1)), Some(Back::Failed { .. })) {
                                self.seen.retried += 1;
                            }
                            // A paused work begins a round only of a run for a note a person wrote.
                            if self.paused {
                                if let Some(why) = held_back(&self.flow, &self.work, *run, *number) {
                                    panic!("the work is paused and gives {why}");
                                }
                                self.seen.paused_rounds += 1;
                            }
                        }
                        // What is withdrawn or stopped is no longer to be done as it was: it is to be undone.
                        Effect::Withdraw { call } => {
                            let at = self
                                .held
                                .iter()
                                .position(|e| matches!(e, Effect::Call { call: c, .. } if c == call));
                            self.held.remove(at.expect("a withdrawn call was held"));
                            self.seen.withdrawn += 1;
                        }
                        Effect::Stop { run } => {
                            let at = self
                                .held
                                .iter()
                                .position(|e| matches!(e, Effect::Round { run: r, .. } if r == run));
                            self.held.remove(at.expect("a stopped round was held"));
                            self.seen.stopped += 1;
                        }
                        Effect::Call {
                            what: Call::AtLimit(_), ..
                        } => self.seen.limits += 1,
                        Effect::Call { .. } => {}
                        Effect::Release { .. } => {
                            assert!(
                                !self.held.iter().any(|e| matches!(e, Effect::Release { .. })),
                                "the release is given while it is held already"
                            );
                            self.seen.released += 1;
                        }
                        Effect::Ping { .. } => panic!("the work's loop gives a ping, which only its driver gives"),
                    }
                    self.held.push(effect);
                }
                self.held.sort_by_key(key);
                true
            }
            Err(why) => {
                self.note(format!("refused: {why:?}"));
                assert_eq!(self.work, before, "a refused event changed the work");
                match &why {
                    Refused::NotPaused { .. } | Refused::HasEnded(_) if nothing.is_some() => {
                        assert_eq!(
                            nothing,
                            Some(true),
                            "an act that changes something was refused: {why:?}"
                        );
                        match resumes {
                            true => self.seen.resume_refused += 1,
                            false => self.seen.pause_refused += 1,
                        }
                    }
                    Refused::HasEnded(end) => {
                        assert!(persons_write, "{why:?} refused what is no person's write");
                        assert_eq!(ended_before, Some(*end), "the work had not ended as the refusal says");
                        assert!(matches!(end, decide::End::Merged | decide::End::MergedOutside));
                        self.seen.write_refused += 1;
                    }
                    Refused::NotTheLatest { .. } => {
                        assert_eq!(
                            answers,
                            Some(true),
                            "an answer that adds something was refused: {why:?}"
                        );
                        self.seen.answer_not_latest += 1;
                    }
                    Refused::AlreadyAnswered { .. } => {
                        assert_eq!(
                            answers,
                            Some(true),
                            "an answer that adds something was refused: {why:?}"
                        );
                        self.seen.answer_again += 1;
                    }
                    _ => {}
                }
                if let Some(at_its_limit) = at_its_limit {
                    assert!(
                        !at_its_limit,
                        "a cell the work waited at past its limit was not let go on: {why:?}"
                    );
                    self.seen.let_go_refused += 1;
                }
                self.seen.refused += 1;
                false
            }
        }
    }

    /// What must hold of the engine after every step.
    pub fn check(&self) {
        let r = &self.work.records;
        let mut pending = pending(&self.flow, &self.work);
        pending.sort_by_key(key);
        assert_eq!(pending, self.held, "what is pending is not what the driver holds");
        // A round that ended, as a failed one has, is not under way: none is to be done again.
        for effect in &pending {
            if let Effect::Round { run, number, .. } = effect {
                assert!(
                    !self.work.spent.contains_key(&(*run, *number)),
                    "round {number} of {run:?} is pending though it ended"
                );
            }
        }
        // A round after one that failed is given what the failed one was given.
        for (&(run, number), given) in &self.work.given {
            if number > 1 && matches!(self.work.back.get(&(run, number - 1)), Some(Back::Failed { .. })) {
                assert_eq!(
                    Some(given),
                    self.work.given.get(&(run, number - 1)),
                    "round {number} of {run:?}, after a round that failed, is given otherwise than that round was"
                );
            }
        }
        // No round was under way as the engine paused the work for a failed round: while that pause holds, a round is
        // pending only where it began since, of a run for a note a person wrote.
        if decide::pause(r).is_some_and(|p| p.by == Pauser::Engine) {
            for effect in &pending {
                if let Effect::Round { run, number, .. } = effect
                    && let Some(why) = held_back(&self.flow, &self.work, *run, *number)
                {
                    panic!("{why} is pending while the engine's pause for a failed round holds the work");
                }
            }
        }
        let under_way = (r.started.iter())
            .filter(|s| {
                let began = r.rounds.iter().filter(|x| x.run == s.run).count();
                let ended = r.returned.iter().filter(|x| x.run == s.run).count();
                began > ended
            })
            .count();
        assert!(under_way <= 1, "{under_way} rounds are under way");
        let times: Vec<Time> = self.work.moments.iter().map(|m| m.at).collect();
        assert!(
            times.windows(2).all(|t| t[0] <= t[1]),
            "the times of the moments go back: {times:?}"
        );
        let places: Vec<_> = self.work.moments.iter().map(|m| m.from).collect();
        assert!(
            places.windows(2).all(|p| p[0] < p[1]),
            "the moments do not follow the records: {places:?}"
        );
        assert!(
            !matches!(decide(&self.flow.flow, r), Decision::Fault(_)),
            "the records are faulty"
        );
        if let Some(why) = lacking_a_must_write(&self.flow, r) {
            panic!("{why}");
        }
        for effect in &self.held {
            match effect {
                Effect::Tell { .. } => panic!("words told to a round are held"),
                Effect::Round { run, .. } => assert!(r.started.iter().any(|s| s.run == *run), "an unknown run"),
                Effect::Call { call, run, .. } => {
                    assert!(
                        r.called.iter().any(|c| c.call == *call && c.run == *run),
                        "an unknown call"
                    );
                }
                Effect::Withdraw { call } => {
                    assert!(r.called.iter().any(|c| c.call == *call), "an unknown call withdrawn");
                }
                Effect::Stop { run } => assert!(r.started.iter().any(|s| s.run == *run), "an unknown run stopped"),
                Effect::Ping { .. } => panic!("the work's loop gives a ping, which only its driver gives"),
                // Nothing of a work is under way as it lets go of what it holds: no round, and no call, which a tool
                // may be working at in the worktree.
                Effect::Release { end } => {
                    assert_eq!(
                        decide(&self.flow.flow, r),
                        Decision::Ended(*end),
                        "what the work holds is let go though it has not ended so"
                    );
                    let nothing = (self.held.iter()).all(|e| matches!(e, Effect::Release { .. }));
                    assert!(
                        nothing,
                        "what the work holds is let go while something of it is to be done"
                    );
                }
            }
        }
        // A work that ended with nothing under way has let go of what it holds, or is to.
        let ended = matches!(decide(&self.flow.flow, r), Decision::Ended(_));
        if ended && r.released().is_none() && (self.held.iter()).all(|e| matches!(e, Effect::Release { .. })) {
            assert_eq!(
                self.held.len(),
                1,
                "a work that ended is not to let go of what it holds: {:?}",
                self.held
            );
        }
    }

    /// The round under way of the run ends, having returned this.
    pub fn returned(&mut self, run: RunId, came: Came) {
        let spent = self.spent(run);
        let taken = self.take(Event::Returned { run, came, spent });
        assert!(taken, "the return of a round under way was refused");
    }

    /// The call has its result.
    pub fn give_result(&mut self, call: CallId) {
        let taken = self.take(Event::Done {
            call,
            result: format!("the result of {}", call.0),
        });
        assert!(taken, "the result of an open call was refused");
        self.closed.push(call);
    }

    /// A person or the outside acts as the part says.
    pub fn acts(&mut self, part: &mut impl Part) {
        let event = part.acts(self);
        let cancel = matches!(event, Event::Cancelled { .. });
        let taken = self.take(event);
        if cancel {
            assert!(taken, "a cancel was refused");
        }
    }

    /// What a round of the run took, as its agent reports it: told apart by the run and the clock.
    pub fn spent(&self, run: RunId) -> Spent {
        Spent {
            usd_micros: run.0,
            uncached_tokens: self.clock % 997,
            cached_tokens: 0,
            output_tokens: 1,
            ..Default::default()
        }
    }

    /// The driver forgets what it held and takes what is pending instead.
    pub fn stop(&mut self) {
        self.note("the engine stops".into());
        let mut held = pending(&self.flow, &self.work);
        held.sort_by_key(key);
        self.held = held;
        self.seen.stops += 1;
    }

    /// The engine stops, where the generator of stops says so: with a chance of one in twelve, and of one in two when
    /// the driver holds a stop or a withdrawal not yet done.
    pub fn maybe_stop(&mut self) {
        let undoing = (self.held.iter()).any(|e| matches!(e, Effect::Withdraw { .. } | Effect::Stop { .. }));
        if let Some(stops) = &mut self.stops
            && stops.chance(if undoing { 50 } else { 8 })
        {
            if undoing {
                self.seen.stops_undoing += 1;
            }
            self.stop();
        }
    }

    /// What the driver holds that it can do now: everything, but the owner's call at a limit only while people act.
    pub fn doable(&self, people: bool) -> Vec<Effect> {
        (self.held.iter())
            .filter(|e| match e {
                Effect::Round { .. } => true,
                Effect::Call { what, .. } => people || matches!(what, Call::Asked(Ask::Tool { .. })),
                Effect::Withdraw { .. } | Effect::Stop { .. } | Effect::Release { .. } | Effect::Ping { .. } => true,
                Effect::Tell { .. } => false,
            })
            .cloned()
            .collect()
    }

    /// Does this, which the driver holds: a round fails or ends as the part says, a call has its result, a call
    /// withdrawn is said to have its result, a round stopped fails as the part says or ends with what it returns
    /// dropped. `people` says whether people still act.
    pub fn carry_out(&mut self, effect: Effect, part: &mut impl Part, people: bool) {
        let at = self.held.iter().position(|e| *e == effect).expect("held");
        self.held.remove(at);
        match effect {
            Effect::Round { run, cell, .. } => {
                if part.fails(self, false, people) {
                    let spent = self.spent(run);
                    let why = format!("the agent of {cell} could not start");
                    let taken = self.take(Event::Failed {
                        run,
                        why,
                        failure: Failure::Other,
                        resets: None,
                        hindrance: None,
                        spent,
                    });
                    assert!(taken, "the failure of a round under way was refused");
                    return;
                }
                if let Some((failure, why)) = part.failure(self, run, cell.as_str()) {
                    let spent = self.spent(run);
                    let taken = self.take(Event::Failed {
                        run,
                        why,
                        failure,
                        resets: None,
                        hindrance: None,
                        spent,
                    });
                    assert!(taken, "the failure of a round under way was refused");
                    return;
                }
                let came = part.returns(self, run, cell.as_str());
                let place = self.flow.flow.place(&cell).expect("the cell is in the flow");
                let must = &self.flow.cells[place].must_write;
                // A hand-in deals with what ran its round, by naming it or by naming nothing, or writes something;
                // a return that asks for calls, or for nothing, is none.
                let hand_in = came.dealt_with.as_ref().is_none_or(|d| !d.is_empty()) || !came.writes.is_empty();
                let lacks = came.asks.is_empty()
                    && hand_in
                    && !came.said.waits()
                    && must.iter().any(|b| !came.writes.iter().any(|h| h.block == *b));
                self.returned(run, came);
                let r = &self.work.records;
                let open = !r.finished.iter().any(|f| f.run == run) && !r.abandoned.iter().any(|a| a.run == run);
                if lacks && open {
                    self.seen.lacking += 1;
                }
            }
            Effect::Call { call, .. } => self.give_result(call),
            Effect::Withdraw { call } => {
                let taken = self.take(Event::Done {
                    call,
                    result: "withdrawn".to_string(),
                });
                assert!(taken, "the result of a withdrawn call was refused");
                self.closed.push(call);
            }
            Effect::Stop { run } => {
                let spent = self.spent(run);
                let end = if part.fails(self, true, people) {
                    Event::Failed {
                        run,
                        why: "stopped".to_string(),
                        failure: Failure::Other,
                        resets: None,
                        hindrance: None,
                        spent,
                    }
                } else {
                    Event::Returned {
                        run,
                        came: Came::asks(vec![]),
                        spent,
                    }
                };
                assert!(self.take(end), "the end of a stopped round was refused");
            }
            Effect::Release { .. } => {
                assert!(
                    self.take(Event::Released),
                    "the release of a work that ended was refused"
                );
            }
            Effect::Ping { .. } => panic!("the work's loop gives a ping, which only its driver gives"),
            Effect::Tell { .. } => unreachable!("words told to a round are not held"),
        }
    }

    /// One step: the engine may stop first; then, while people act, they do so with a chance of one in four, and
    /// otherwise the driver does one of the things it can, each with an equal chance. Says whether anything was done:
    /// once people stop, nothing is when the driver holds nothing it can do.
    pub fn step(&mut self, part: &mut impl Part, people: bool) -> bool {
        self.maybe_stop();
        if people && self.rng.chance(25) {
            self.acts(part);
            return true;
        }
        let doable = self.doable(people);
        if doable.is_empty() {
            if people {
                self.acts(part);
                return true;
            }
            return false;
        }
        let effect = doable[self.rng.below(doable.len())].clone();
        self.carry_out(effect, part, people);
        true
    }
}

/// Whether the run's round of this number failed and the engine paused the work for it, which was not let on since:
/// the engine paused it after the round began, as for its failure or its going over the budget, and no letting on came
/// after the round's beginning.
pub fn failure_paused(work: &Work, run: RunId, number: usize) -> bool {
    if number == 0 || !matches!(work.back.get(&(run, number)), Some(Back::Failed { .. })) {
        return false;
    }
    let r = &work.records;
    let Some(began) = r.rounds.iter().filter(|e| e.run == run).map(|e| e.at).nth(number - 1) else {
        return false;
    };
    let paused = (r.pauses.iter()).any(|p| p.paused && p.by == Pauser::Engine && p.at > began);
    let let_on = (r.pauses.iter()).any(|p| !p.paused && p.at > began);
    paused && !let_on
}
