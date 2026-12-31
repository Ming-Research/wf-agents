//! What one work adds to the System view, whatever the span: each thing of it that is counted, with when it happened,
//! worked out from the work's records alone, and the parts of every work kept between reads.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use decide::{CellId, Decision, End, RunId};
use driver::history::{ListRead, Tally};
use driver::{Driver, HeldChanged, Kept};
use store::WorkNumber;
use work::Time;

use super::{LeftOf, RanOn, WaitReason};
use crate::ended::Shown;
use crate::outside::{self, MergedBy};
use crate::works::{
    Back, Broken, Failure, Given, Halt, Holding, Run, Spent, Unmet, WholeLife, beside_after, beside_rounds,
    count_detail_read, runs, runs_in, time, viewed_at,
};

/// What one work adds to the System view, whatever the span: each thing of it that is counted, with when it happened,
/// and each round and call of a tool, by which the judgments of the time it is read are looked up. Worked out from the
/// work's records alone ([`Part::of`]).
#[derive(Clone, Debug)]
pub(crate) struct Part {
    pub(super) work: u64,
    pub(super) item: u64,
    pub(super) project: Option<String>,
    pub(super) flow: String,
    /// When its item was added.
    pub(super) added: u64,
    /// When the work was added.
    pub(super) work_added: u64,
    /// Each of its calls beside its rounds, with when it ended and what it took ([`crate::works::beside_rounds`]). It and
    /// the lists below that hold a time are each kept in the order of those times, those of one time in the order of
    /// their places, so that a span finds its first by halving whatever the work's moments do.
    pub(super) beside: Vec<(u64, work::BesideKind, Spent)>,
    /// Each program run for it that left processes running, with when it ended.
    pub(super) left_behind: Vec<(u64, LeftOf, usize)>,
    /// Each call of `run_tests` whose tests the budget kept from their end, with when it was kept, and how many of its
    /// tests were stopped, not started and refused.
    pub(super) short_of_time: Vec<(u64, [usize; 3])>,
    /// Its runs, in the order they started.
    pub(super) runs: Vec<PartRun>,
    /// How it ended, where it has.
    pub(super) ending: Option<Ended>,
    /// The pull request the engine kept for it that is its own, the latest, which it was checked through.
    pub(super) pull: Option<u64>,
    /// The commit the engine's latest merge of it landed on main, where it kept one.
    pub(super) landed: Option<String>,
    /// How its item was ended as merged outside the engine, where it was: the pull request said, when it was ended, and
    /// what whoever ended it said.
    pub(super) merged_outside: Option<(u64, u64, Option<String>)>,
    /// What it stopped for, in order; none where that is not known ([`stops_of`]).
    pub(super) stops: Option<Vec<WaitSpan>>,
    /// Whether `stops` are read from the flow its work is on and what holds every work at once, rather than from what the
    /// work kept as it ended: they are read again as that changes.
    pub(super) live: bool,
    /// The times the stops of the part after it may be read again from, where they are live: the start of the run of
    /// waits the work's latest moment falls in, or of the stretch that ran or that the engine held back for the host it
    /// falls in, and each such start after it ([`driver::time::Waits::cut_stretches`]). None where they are not live.
    pub(super) cuts: Vec<Time>,
    /// What the work waited for at the places of its records, as read from the flow installed, kept for the next time its
    /// part is worked out ([`driver::time::Decided`]); none for a work whose stops are not read from it.
    pub(super) decided: driver::time::Decided,
    /// Each call and round that waited for a run of the project's CI and ended, from when it was made to when it ended,
    /// in the order of those ends.
    pub(super) ci: Vec<(u64, u64)>,
    /// How long each job of a run of the project's CI waited for a runner, with when the run was read.
    pub(super) queued: Vec<(u64, u64)>,
    /// The numbers GitHub gives the runs whose jobs `queued` holds: a run read again under a later round of the check
    /// waited once, and is not counted again ([`queued_in`]).
    pub(super) queued_runs: BTreeSet<u64>,
    /// Each stretch it held a slot, as the version its work is on says which cells take one, and each stretch a round or
    /// a call of a tool of it was under way, merged; the end none while it is under way. None where that version is
    /// not known.
    pub(super) taking: Spans,
    pub(super) running: Spans,
    /// What it was read by, and how far it read each list it reads entry by entry: what the part after it reads the
    /// entries added since by ([`Read`]).
    pub(super) read: Read,
    /// Each run's position in `runs`, by its name.
    pub(super) placed: BTreeMap<u64, usize>,
    /// What the runs of the CI it read were read for, those whose call or round has ended and whose stretches `ci`
    /// counts, and those not yet ended, read again until they have ([`Askings`]).
    pub(super) askings: Askings,
    /// Where its rounds and calls of tools are by time, so that a span reads those it can show alone ([`ByTime`]).
    pub(super) by_time: ByTime,
    /// Of `stops`, `taking` and `running`, the latest end up to each, one going on counted as ending never
    /// ([`reach`]): each list keeps its own order, which a step back of the clock can leave out of the order of times,
    /// and a span finds the first of it that can reach the span by halving this.
    pub(super) stops_reach: Vec<u64>,
    pub(super) taking_reach: Vec<u64>,
    pub(super) running_reach: Vec<u64>,
    /// The latest time the part holds anything a span can show, of a work that ended; `u64::MAX` of a work going on,
    /// which may wait in any span ([`latest_of`]): a span that begins after it reads nothing of the part, and a read
    /// visits it no more ([`Parts::reaching`]).
    pub(super) latest: u64,
}

/// What the runs of the project's CI a part read were read for ([`driver::time::Asked`]): those whose call or round has
/// ended, counted in its `ci` once, however many readings name them; and those whose call or round has not ended, or
/// that the work does not hold, which the part after it reads again.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Askings {
    counted: BTreeSet<driver::time::Asked>,
    pending: BTreeSet<driver::time::Asked>,
}

/// What a part of a work was read by, so that the part after it reads only what changed since: the key the work's tally
/// was read by ([`Tally::by`]), which a reading that renames the records' cells or a reopen onto another version
/// changes; how far each list whose entries touch a run was read; how many cancels, reopens and merges from outside the
/// work it had, each of which changes which calls are withdrawn; whether the work was then withdrawn, cancelled and not
/// reopened or merged outside the engine; and the time of its latest moment.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Read {
    by: Option<(Option<String>, usize)>,
    started: ListRead,
    rounds: ListRead,
    returned: ListRead,
    halted: ListRead,
    done: ListRead,
    finished: ListRead,
    abandoned: ListRead,
    ran: ListRead,
    pinged: ListRead,
    forked: ListRead,
    paid: ListRead,
    left_behind: ListRead,
    short_of_time: ListRead,
    timed: ListRead,
    /// The place of the latest keep-warm ping or fork read: those added since come after it, so that they are added
    /// after those read in the order of their places.
    beside_last: Option<decide::Seq>,
    ends: (usize, usize, usize),
    withdrawn: bool,
    latest: Option<Time>,
}

impl Read {
    /// What a part of the work as it is now is read by, the work withdrawn where `withdrawn` says.
    fn of(tally: &Tally, work: &work::Work, withdrawn: bool) -> Read {
        let r = &work.records;
        Read {
            by: tally.by().cloned(),
            started: ListRead::of(&r.started, |e| e.at),
            rounds: ListRead::of(&r.rounds, |e| e.at),
            returned: ListRead::of(&r.returned, |e| e.at),
            halted: ListRead::of(&r.halted, |e| e.at),
            done: ListRead::of(&r.done, |e| e.at),
            finished: ListRead::of(&r.finished, |e| e.at),
            abandoned: ListRead::of(&r.abandoned, |e| e.at),
            ran: ListRead::of(&work.ran, |e| e.at),
            pinged: ListRead::of(&work.pinged, |e| e.at),
            forked: ListRead::of(&work.forked, |e| e.at),
            paid: ListRead::of(&work.paid, |e| e.at),
            left_behind: ListRead::of(&work.left_behind, |e| e.at),
            short_of_time: ListRead::of(&work.short_of_time, |e| e.at),
            timed: ListRead::of(&work.timed, |e| e.at),
            beside_last: (work.pinged.last().map(|e| e.at))
                .max(work.forked.last().map(|e| e.at))
                .max(work.paid.last().map(|e| e.at)),
            ends: (r.cancels.len(), r.reopens.len(), r.outside_merges.len()),
            withdrawn,
            latest: work.moments.last().map(|moment| moment.at),
        }
    }

    /// Whether a part read so can be carried on to the work as it is now: its tally was read by the same key, each list
    /// goes on from where it was read, the pings and forks added since come after those read, and no cancel, reopen or
    /// merge from outside came since.
    fn goes_on(&self, tally: &Tally, work: &work::Work) -> bool {
        let r = &work.records;
        let after = |at: decide::Seq| self.beside_last.is_none_or(|last| at > last);
        self.by.as_ref() == tally.by()
            && self.started.goes_on(&r.started, |e| e.at)
            && self.rounds.goes_on(&r.rounds, |e| e.at)
            && self.returned.goes_on(&r.returned, |e| e.at)
            && self.halted.goes_on(&r.halted, |e| e.at)
            && self.done.goes_on(&r.done, |e| e.at)
            && self.finished.goes_on(&r.finished, |e| e.at)
            && self.abandoned.goes_on(&r.abandoned, |e| e.at)
            && self.ran.goes_on(&work.ran, |e| e.at)
            && self.pinged.goes_on(&work.pinged, |e| e.at)
            && self.forked.goes_on(&work.forked, |e| e.at)
            && self.paid.goes_on(&work.paid, |e| e.at)
            && self.left_behind.goes_on(&work.left_behind, |e| e.at)
            && self.short_of_time.goes_on(&work.short_of_time, |e| e.at)
            && self.timed.goes_on(&work.timed, |e| e.at)
            && work.pinged[self.pinged.len..].iter().all(|e| after(e.at))
            && work.forked[self.forked.len..].iter().all(|e| after(e.at))
            && work.paid[self.paid.len..].iter().all(|e| after(e.at))
            && self.ends == (r.cancels.len(), r.reopens.len(), r.outside_merges.len())
    }

    /// The runs that the entries added since it was read touch: each with a new start, round, return, call, result,
    /// finish, abandonment or try, a result by the run of its call.
    fn touched(&self, tally: &Tally, work: &work::Work) -> BTreeSet<RunId> {
        let r = &work.records;
        let mut touched = BTreeSet::new();
        let mut add = |runs: &mut dyn Iterator<Item = RunId>| {
            for run in runs {
                count_detail_read(1);
                touched.insert(run);
            }
        };
        add(&mut r.started[self.started.len..].iter().map(|e| e.run));
        add(&mut r.rounds[self.rounds.len..].iter().map(|e| e.run));
        add(&mut r.returned[self.returned.len..].iter().map(|e| e.run));
        add(&mut r.halted[self.halted.len..].iter().map(|e| e.run));
        add(&mut (r.done[self.done.len..].iter()).filter_map(|e| tally.made(e.halt).map(|(run, _)| run)));
        add(&mut r.finished[self.finished.len..].iter().map(|e| e.run));
        add(&mut r.abandoned[self.abandoned.len..].iter().map(|e| e.run));
        add(&mut work.ran[self.ran.len..].iter().map(|e| e.run));
        touched
    }
}

/// Whether the work is withdrawn: cancelled and not reopened since, or merged outside the engine. A call of it with no
/// result is then withdrawn, as is one whose run was abandoned ([`driver::judged::withdrawn`]).
fn withdrawn_now(r: &decide::Records) -> bool {
    let cancelled = (r.cancels.iter().max()).is_some_and(|cancel| !r.reopens.iter().any(|reopen| reopen > cancel));
    cancelled || !r.outside_merges.is_empty()
}

/// Puts each entry in its place among `kept`, which are in the order of their keys (`key`), after every entry of the
/// same key: found by halving, so that an entry later than all, as the engine adds them, goes at the end, and one an
/// earlier time puts before others, as a step back of the clock does, goes in its place.
fn sorted_in<T, K: Ord>(kept: &mut Vec<T>, added: impl IntoIterator<Item = T>, key: impl Fn(&T) -> K) {
    for entry in added {
        let at = key(&entry);
        let i = kept.partition_point(|was| key(was) <= at);
        kept.insert(i, entry);
    }
}

/// The position of the first of these entries, in the order of their times (`time`), at or after `from`; the first of
/// all where a span has no start.
fn first_from<T>(list: &[T], from: Option<u64>, time: impl Fn(&T) -> u64) -> usize {
    // default: a span with no start shows every entry.
    from.map_or(0, |from| list.partition_point(|entry| time(entry) < from))
}

/// The latest end up to each of these ends, carried on from `reach`, which holds it for the ends before them: what a
/// span halves to find the first of a list whose end can reach it, whatever order the list's times run in.
fn reach(mut reach: Vec<u64>, ends: impl Iterator<Item = u64>) -> Vec<u64> {
    for end in ends {
        // default: the first end has no end before it to be later than.
        let latest = reach.last().map_or(end, |last| (*last).max(end));
        reach.push(latest);
    }
    reach
}

/// When a stop ends, as a span reads it: one going on never.
fn stop_end(stop: &WaitSpan) -> u64 {
    if stop.open { u64::MAX } else { stop.until }
}

/// When a stretch ends, as a span reads it: one under way never.
fn span_end(span: &(u64, Option<u64>)) -> u64 {
    // default: a stretch with no end is under way, and reaches every span after its start.
    span.1.unwrap_or(u64::MAX)
}

/// The latest end up to each of these stops ([`reach`]), worked out whole.
pub(super) fn stops_reached(stops: Option<&[WaitSpan]>) -> Vec<u64> {
    reach(Vec::new(), stops.into_iter().flatten().map(stop_end))
}

/// The latest end up to each of these stretches ([`reach`]), worked out whole.
pub(super) fn spans_reached(spans: Option<&[(u64, Option<u64>)]>) -> Vec<u64> {
    reach(Vec::new(), spans.into_iter().flatten().map(span_end))
}

/// The latest time the part holds anything a span can show ([`Part::latest`]): of a work going on, or one whose stops
/// are read up to now, `u64::MAX`, as it may wait in any span; of one that ended, the latest of its item's adding, its
/// end, and the last of each of its lists, each kept in the order of its times or with its reach.
pub(super) fn latest_of(part: &Part) -> u64 {
    let ended = match &part.ending {
        Some(Ended::Merged { at, .. } | Ended::Cancelled { at, .. }) => Some(*at),
        None => None,
    };
    let outside = part.merged_outside.as_ref().map(|(_, at, _)| *at);
    if part.live || (ended.is_none() && outside.is_none()) {
        return u64::MAX;
    }
    let lasts = [
        Some(part.added),
        Some(part.work_added),
        ended,
        outside,
        part.beside.last().map(|e| e.0),
        part.left_behind.last().map(|e| e.0),
        part.short_of_time.last().map(|e| e.0),
        part.queued.last().map(|e| e.0),
        part.ci.last().map(|e| e.1),
        part.stops_reach.last().copied(),
        part.taking_reach.last().copied(),
        part.running_reach.last().copied(),
        part.by_time.latest(&part.runs),
    ];
    // default: a part with nothing in it but its adding has that time; one with none holds nothing a span reads.
    lasts.into_iter().flatten().max().unwrap_or(0)
}

/// The entries of a list kept with its reach ([`reach`]) that can reach a span from `at` on: from the first whose latest
/// end up to it is at or after `at`, so that every entry before it ended before the span; the whole list where `at` is
/// none.
fn reaching_from<'l, T>(list: &'l [T], reach: &[u64], at: Option<u64>) -> &'l [T] {
    // default: a span with no start reaches every entry.
    let first = at.map_or(0, |at| reach.partition_point(|latest| *latest < at));
    let reaching = &list[first.min(list.len())..];
    count_detail_read(reaching.len());
    reaching
}

/// A call of a tool or a round of one of a part's runs, by its position among the run's calls or rounds; in the order a
/// run holds them, its calls before its rounds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Of {
    Call(usize),
    Round(usize),
}

/// Where a part's rounds and calls of tools are by time, each by its run's position among the part's runs and its own
/// among the run's rounds or calls: those that ended, and those that had their result, in the order of those times,
/// each put in its place by halving as it comes; and those under way, and those with no result yet, apart. A span reads
/// those that ended at or after its start and those under way, and no other ([`ByTime::reaching`]): what a span shows of
/// a round is counted by its end, and its being sent back by its begin, and a round that began in the span has ended
/// since or is under way.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct ByTime {
    ended: Vec<(u64, usize, usize)>,
    open: BTreeSet<(usize, usize)>,
    done: Vec<(u64, usize, usize)>,
    waiting: BTreeSet<(usize, usize)>,
}

impl ByTime {
    /// Where the rounds and calls of these runs are by time.
    fn of(runs: &[PartRun]) -> ByTime {
        let mut by = ByTime::default();
        for (at, run) in runs.iter().enumerate() {
            by.take(at, None, run);
        }
        by
    }

    /// Takes in the run at this position as it is read now, `before` being the run as it was there, where it was: each
    /// round that ended and each call that had its result since is put in its place by time, and each new one under way
    /// or with no result kept apart. A round's end and a call's result, once kept, do not change.
    fn take(&mut self, at: usize, before: Option<&PartRun>, run: &PartRun) {
        for (k, call) in run.calls.iter().enumerate() {
            let had = (before.and_then(|before| before.calls.get(k))).is_some_and(|was| was.done.is_some());
            match call.done {
                _ if had => {}
                Some(done) => {
                    self.waiting.remove(&(at, k));
                    sorted_in(&mut self.done, [(done, at, k)], |entry| *entry);
                }
                None => {
                    self.waiting.insert((at, k));
                }
            }
        }
        for (k, round) in run.rounds.iter().enumerate() {
            let had = (before.and_then(|before| before.rounds.get(k))).is_some_and(|was| was.ended.is_some());
            match round.ended {
                _ if had => {}
                Some(ended) => {
                    self.open.remove(&(at, k));
                    sorted_in(&mut self.ended, [(ended, at, k)], |entry| *entry);
                }
                None => {
                    self.open.insert((at, k));
                }
            }
        }
    }

    /// Whether a round of these runs ended at or after this time: a round still under way has not ended.
    pub(super) fn round_ended_since(&self, from: u64) -> bool {
        self.ended.last().is_some_and(|ended| ended.0 >= from)
    }

    /// The latest end of a round or result of a call of these runs; `u64::MAX` while a round is under way or a call
    /// with no result is not withdrawn, as a span shows each such as under way.
    fn latest(&self, runs: &[PartRun]) -> Option<u64> {
        let calling = (self.waiting.iter()).any(|&(run, k)| {
            runs.get(run)
                .and_then(|run| run.calls.get(k))
                .is_some_and(|call| !call.withdrawn)
        });
        if !self.open.is_empty() || calling {
            return Some(u64::MAX);
        }
        let (ended, done) = (self.ended.last().map(|e| e.0), self.done.last().map(|e| e.0));
        ended.max(done)
    }

    /// The calls and rounds a span from `from` on can show, each by its run's position and itself, in the order the runs
    /// hold them: those that had their result or ended at or after `from`, and those with none yet or under way; every
    /// one where the span has no start.
    pub(super) fn reaching(&self, from: Option<u64>) -> Vec<(usize, Of)> {
        let done = &self.done[first_from(&self.done, from, |entry| entry.0)..];
        let ended = &self.ended[first_from(&self.ended, from, |entry| entry.0)..];
        count_detail_read(done.len() + ended.len() + self.waiting.len() + self.open.len());
        let mut out: Vec<(usize, Of)> = (done.iter().map(|&(_, run, k)| (run, Of::Call(k))))
            .chain(self.waiting.iter().map(|&(run, k)| (run, Of::Call(k))))
            .chain(ended.iter().map(|&(_, run, k)| (run, Of::Round(k))))
            .chain(self.open.iter().map(|&(run, k)| (run, Of::Round(k))))
            .collect();
        out.sort_unstable();
        out
    }
}

/// What of a part a span from its start on can show of what is counted where it happened: the calls beside its rounds,
/// what its programs left running and the calls short of time, from the first at or after the start, and its calls and
/// rounds as [`ByTime::reaching`] gives them ([`Part::in_span`]).
pub(super) struct InSpan<'p> {
    pub(super) beside: &'p [(u64, work::BesideKind, Spent)],
    pub(super) left_behind: &'p [(u64, LeftOf, usize)],
    pub(super) short_of_time: &'p [(u64, [usize; 3])],
    pub(super) runs: Vec<(usize, Of)>,
}

/// Stretches of time from a time to its end (none while under way), or none where they are not known.
pub(super) type Spans = Option<Vec<(u64, Option<u64>)>>;

/// A stretch of time a work stopped for one cause.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct WaitSpan {
    pub(super) from: u64,
    /// Where it has not ended, the time it was worked out to.
    pub(super) until: u64,
    pub(super) cause: Cause,
    /// Whether it has not ended: its end is now, whenever it is read.
    pub(super) open: bool,
}

/// What a work stopped for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Cause {
    Wait(WaitReason),
    /// A wait whose cause the records cannot establish.
    Unseparated,
}

/// A run of a work, as the System view reads it.
#[derive(Clone, Debug)]
pub(super) struct PartRun {
    pub(super) run: u64,
    pub(super) cell: String,
    /// Its calls of tools, in the order they were made.
    pub(super) calls: Vec<PartCall>,
    /// Its rounds, in order.
    pub(super) rounds: Vec<PartRound>,
}

/// A call of a tool by a run.
#[derive(Clone, Debug)]
pub(super) struct PartCall {
    pub(super) call: u64,
    pub(super) tool: String,
    pub(super) made: u64,
    /// When it had its result; none while it has none.
    pub(super) done: Option<u64>,
    /// Whether it is withdrawn with its run or its work, where it has no result ([`driver::judged::withdrawn`]).
    pub(super) withdrawn: bool,
}

/// A round of a run.
#[derive(Clone, Debug)]
pub(super) struct PartRound {
    pub(super) number: usize,
    pub(super) began: u64,
    pub(super) ended: Option<u64>,
    pub(super) spent: Option<Spent>,
    /// Why what the round before handed in was given back to it, where it was.
    pub(super) sent_back: Option<Vec<Unmet>>,
    /// Why it failed, and of what kind of cause, where it did.
    pub(super) failed: Option<(String, Failure)>,
    /// What it ran on ([`RanOn::of`]).
    pub(super) on: RanOn,
    /// The level its last try ran at; none for a round with no try recorded, as an engine's act's.
    pub(super) level: Option<String>,
}

/// How a work ended, and when, with what the System view says of a merged work.
#[derive(Clone, Debug)]
pub(super) enum Ended {
    Merged {
        at: u64,
        /// When its first round began.
        from: Option<u64>,
        reviewed: Option<u64>,
        /// What it took in all: its rounds, and its keep-warm pings and forks in no round, as the driver kept them as its
        /// records grew ([`WholeLife`]).
        spent: Spent,
    },
    Cancelled {
        at: u64,
        why: Option<String>,
    },
}

/// What the work's programs left running as they ended, each with when it was kept and what left it, each run's cell and
/// each call's run read where the driver keeps them (`tally`). A record of one left by a run, a call or a round the work
/// does not hold, by a call that is no tool's, or kept at no time, cannot be read: the work's part of the view is broken
/// and says which, and no process is dropped from it unsaid.
fn left_behind_of(kept: Kept<'_>, tally: &Tally) -> Result<Vec<(u64, LeftOf, usize)>, Broken> {
    left_behind_in(kept, tally, &kept.work.left_behind)
}

/// Of these records of what the work's programs left running, what [`left_behind_of`] gives of each.
fn left_behind_in(
    kept: Kept<'_>,
    tally: &Tally,
    lefts: &[work::LeftBehind],
) -> Result<Vec<(u64, LeftOf, usize)>, Broken> {
    let mut left_behind = Vec::new();
    for left in lefts {
        count_detail_read(1);
        let place = left.at.0;
        let at = (kept.work.time_of(left.at))
            .map(|at| at.0)
            .ok_or_else(|| Broken(format!("the process left behind at place {place} was kept at no time")))?;
        let cell_of = |of: RunId| {
            (tally.cell(of)).map(|cell| cell.to_string()).ok_or_else(|| {
                Broken(format!(
                    "the process left behind at place {place} was left by run {}, which the work does not hold",
                    of.0
                ))
            })
        };
        let of = match &left.of {
            work::Left::Try { run, round, attempt } => LeftOf::Try {
                cell: cell_of(*run)?,
                run: run.0,
                round: *round,
                attempt: *attempt,
            },
            work::Left::Act { run, round } => LeftOf::Act {
                cell: cell_of(*run)?,
                run: run.0,
                round: *round,
            },
            work::Left::Call { call } => {
                let (run, cell) = (tally.made(*call))
                    .and_then(|(run, _)| Some((run, tally.cell(run)?)))
                    .ok_or_else(|| {
                        Broken(format!(
                            "the process left behind at place {place} was left by call {}, which the work does not hold",
                            call.0
                        ))
                    })?;
                let Some(work::Halt::Asked(work::Ask::Tool { name, .. })) = kept.work.halts.get(call) else {
                    return Err(Broken(format!(
                        "the process left behind at place {place} was left by call {}, which is no tool's",
                        call.0
                    )));
                };
                LeftOf::Call {
                    cell: cell.to_string(),
                    run: run.0,
                    call: call.0,
                    tool: name.clone(),
                }
            }
            work::Left::Ping { line, session } => LeftOf::Ping {
                line: line.clone(),
                session: *session,
            },
            work::Left::Fork { run, round } => LeftOf::Fork {
                cell: cell_of(*run)?,
                run: run.0,
                round: *round,
            },
        };
        left_behind.push((at, of, left.processes));
    }
    Ok(left_behind)
}

/// The calls of `run_tests` whose budget kept tests from their end, each with when it was kept and how many tests it
/// stopped, did not start and refused. One kept at no time cannot be placed: the work's part of the view is broken and
/// says so, and the call is not left out unsaid.
fn short_of_time_of(kept: Kept<'_>) -> Result<Vec<(u64, [usize; 3])>, Broken> {
    short_of_time_in(kept.work, &kept.work.short_of_time)
}

/// Of these calls of `run_tests` whose budget kept tests from their end, what [`short_of_time_of`] gives of each.
fn short_of_time_in(work: &work::Work, shorts: &[work::ShortOfTime]) -> Result<Vec<(u64, [usize; 3])>, Broken> {
    (shorts.iter())
        .map(|short| {
            count_detail_read(1);
            let at = (work.time_of(short.at)).map(|at| at.0).ok_or_else(|| {
                Broken(format!(
                    "the tests kept from their end at place {} were kept at no time",
                    short.at.0
                ))
            })?;
            let count = |how: work::ShortHow| short.tests.iter().filter(|t| t.how == how).count();
            Ok((
                at,
                [
                    count(work::ShortHow::Stopped),
                    count(work::ShortHow::NotStarted),
                    count(work::ShortHow::Refused),
                ],
            ))
        })
        .collect()
}

impl Part {
    /// What the work is to the reading of its project's main ([`outside::read`]): its pull request, how and when it was
    /// merged, where it was, and the commit the engine's merge landed.
    pub(super) fn for_outside(&self) -> outside::Work {
        let merged = match (&self.merged_outside, &self.ending) {
            (Some((pull, at, why)), _) => Some((
                MergedBy::Outside {
                    pull: *pull,
                    why: why.clone(),
                },
                *at,
            )),
            (None, Some(Ended::Merged { at, .. })) => Some((MergedBy::Engine, *at)),
            _ => None,
        };
        outside::Work {
            work: self.work,
            item: self.item,
            added: self.work_added,
            pull: self.pull,
            merged,
            landed: self.landed.clone(),
        }
    }

    /// What of the part a span from `from` on can show of what is counted where it happened ([`InSpan`]), each list read
    /// from its first entry that can fall in the span, found by halving; every entry where the span has no start.
    pub(super) fn in_span(&self, from: Option<u64>) -> InSpan<'_> {
        let beside = &self.beside[first_from(&self.beside, from, |entry| entry.0)..];
        let left_behind = &self.left_behind[first_from(&self.left_behind, from, |entry| entry.0)..];
        let short_of_time = &self.short_of_time[first_from(&self.short_of_time, from, |entry| entry.0)..];
        count_detail_read(beside.len() + left_behind.len() + short_of_time.len());
        InSpan {
            beside,
            left_behind,
            short_of_time,
            runs: self.by_time.reaching(from),
        }
    }

    /// The stops that can reach a span from `at` on: every stop before them ended before it.
    pub(super) fn stops_from(&self, at: Option<u64>) -> &[WaitSpan] {
        // default: a part whose stops are not known has none to read.
        let stops = self.stops.as_deref().unwrap_or(&[]);
        reaching_from(stops, &self.stops_reach, at)
    }

    /// The stretches it held a slot in that can reach a span from `at` on.
    pub(super) fn taking_from(&self, at: Option<u64>) -> &[(u64, Option<u64>)] {
        // default: a part whose stretches are not known has none to read.
        let taking = self.taking.as_deref().unwrap_or(&[]);
        reaching_from(taking, &self.taking_reach, at)
    }

    /// The stretches a round or a call of it was under way in that can reach a span from `at` on.
    pub(super) fn running_from(&self, at: Option<u64>) -> &[(u64, Option<u64>)] {
        // default: a part whose stretches are not known has none to read.
        let running = self.running.as_deref().unwrap_or(&[]);
        reaching_from(running, &self.running_reach, at)
    }

    /// The stretches that waited for a run of the CI and ended at or after `at`, kept in the order of their ends.
    pub(super) fn ci_from(&self, at: u64) -> &[(u64, u64)] {
        let ci = &self.ci[self.ci.partition_point(|(_, until)| *until < at)..];
        count_detail_read(ci.len());
        ci
    }

    /// The jobs of the CI's runs read at or after `at`, kept in the order of those times.
    pub(super) fn queued_from(&self, at: u64) -> &[(u64, u64)] {
        let queued = &self.queued[self.queued.partition_point(|(read, _)| *read < at)..];
        count_detail_read(queued.len());
        queued
    }

    /// What the work adds to the System view, as the driver holds it, in the room what holds every work at once leaves
    /// it, worked out from what changed since the part `before` where that part can be carried on ([`Part::worked_out`]),
    /// what held every work having changed since it was read as `changed` says, where that is known.
    #[allow(clippy::too_many_arguments)]
    fn of(
        driver: &Driver,
        kept: Kept<'_>,
        at_once: &driver::AtOnce,
        held: &Holding<'_>,
        changed: Option<&HeldChanged>,
        now: Time,
        before: Option<Part>,
    ) -> Result<Part, Broken> {
        let number = kept.head.number;
        let tally = (driver.tally(number))
            .ok_or_else(|| Broken(format!("the driver shows {number} and has no tally of it")))?;
        let how = ended(driver, kept, at_once)?;
        Part::worked_out(kept, tally, how, held, changed, now, before)
    }

    /// What a work that ended adds to the System view, read whole at `now`, its own last moment: it waits for nothing.
    pub(crate) fn ended(driver: &Driver, kept: Kept<'_>, at_once: &driver::AtOnce, now: Time) -> Result<Part, Broken> {
        Part::of(driver, kept, at_once, &Holding::of(driver), None, now, None)
    }

    /// What the work kept adds to the System view, its tally as the driver keeps it and ended as `how` says. Its runs,
    /// their calls and the stretches it held a slot or ran in are carried on from the part `before`, where that part
    /// was read by the same key of the tally, each list it read goes on from where it read it, and no cancel, reopen or
    /// merge from outside came since ([`Read::goes_on`]): only the runs the entries added since touch are read again,
    /// and the stretches from the last of the part before on. Else they are worked out from every run. Its stops are
    /// carried on from that part too, where both are of a work going on whose stops are read from the flow installed and
    /// how what held every work changed since the part before was read (`changed`) is known ([`Carry`]).
    fn worked_out(
        kept: Kept<'_>,
        tally: &Tally,
        how: Option<Ending>,
        held: &Holding<'_>,
        changed: Option<&HeldChanged>,
        now: Time,
        before: Option<Part>,
    ) -> Result<Part, Broken> {
        let work = kept.work;
        let mut before = before;
        // What the part before it decided at the places of the records stays decided: the records are only added to.
        let mut decided = match before.as_mut() {
            Some(part) => std::mem::take(&mut part.decided),
            // A work with no part before has decided nothing.
            None => driver::time::Decided::default(),
        };
        let mut carried = before.filter(|before| before.read.goes_on(tally, work));
        let carry = (carried.as_mut()).and_then(|before| Carry::of(before, changed?));
        let read = Read::of(
            tally,
            work,
            match &carried {
                Some(before) => before.read.withdrawn,
                None => withdrawn_now(&work.records),
            },
        );
        let (of_runs, lists) = match carried {
            Some(mut before) => {
                let lists = Lists::carried(kept, tally, &mut before, now)?;
                (carried_on(kept, tally, before, read.withdrawn)?, lists)
            }
            None => {
                let runs = runs(kept, tally)?;
                let (taking, running) = held_slots(kept, &runs)?;
                let part_runs = (runs.iter())
                    .map(|run| part_run(kept, tally, run, read.withdrawn))
                    .collect::<Vec<PartRun>>();
                let of_runs = OfRuns {
                    placed: placed_of(&part_runs),
                    by_time: ByTime::of(&part_runs),
                    runs: part_runs,
                    taking_reach: spans_reached(taking.as_deref()),
                    running_reach: spans_reached(running.as_deref()),
                    taking,
                    running,
                };
                (of_runs, Lists::whole(kept, tally, now)?)
            }
        };
        let OfRuns {
            runs,
            placed,
            by_time,
            taking,
            taking_reach,
            running,
            running_reach,
        } = of_runs;
        let ending = match how {
            // A merge made outside the engine brought the work to main as well, and is counted as one.
            Some(Ending::Merged(at) | Ending::MergedOutside(at)) => {
                // What it took in all, and when its first round began, as the driver kept them as its records grew.
                let whole = WholeLife::of(tally, work)?;
                Some(Ended::Merged {
                    at,
                    from: whole.from,
                    reviewed: kept
                        .flow
                        .flow
                        .cells()
                        .iter()
                        .flat_map(|c| c.verdicts.keys())
                        .filter_map(|block| decide::latest_version(&work.records, block, None))
                        .filter_map(|seq| work.time_of(seq))
                        .map(|t| t.0)
                        .filter(|t| *t <= at)
                        .max(),
                    spent: whole.spent,
                })
            }
            Some(Ending::Cancelled(at)) => Some(Ended::Cancelled {
                at,
                why: (work.records.cancelled()).and_then(|at| work.why_cancelled.get(&at).cloned()),
            }),
            None => None,
        };
        let merged_outside = match how {
            Some(Ending::MergedOutside(at)) => {
                (work.records.merged_outside()).map(|outside| (outside.pull, at, outside.why.clone()))
            }
            _ => None,
        };
        let (stops, stops_reach, live, cuts) = stops_of(kept, tally, held, how.is_none(), now, carry, &mut decided);
        let Lists {
            beside,
            left_behind,
            short_of_time,
            queued,
            queued_runs,
            ci,
            askings,
        } = lists;
        let mut part = Part {
            work: kept.head.number.0,
            item: kept.item.number.0,
            project: kept.item.project.clone(),
            flow: kept.head.flow.clone(),
            added: kept.item.added.0,
            work_added: kept.head.added.0,
            beside,
            left_behind,
            short_of_time,
            runs,
            ending,
            pull: work.pulls.last().map(|pulled| pulled.number),
            landed: work.merges.last().map(|merged| merged.commit.clone()),
            merged_outside,
            stops,
            live,
            cuts,
            decided: if live { decided } else { Default::default() },
            ci,
            queued,
            queued_runs,
            taking,
            running,
            read,
            placed,
            askings,
            by_time,
            stops_reach,
            taking_reach,
            running_reach,
            latest: 0,
        };
        part.latest = latest_of(&part);
        Ok(part)
    }
}

/// What a part reads entry by entry of the lists that only grow: the calls beside its rounds, what its programs left
/// running, the calls whose budget kept tests from their end, how long each job of a run of the CI waited for a runner,
/// and the stretches that waited for a run of the CI with what those runs were read for.
struct Lists {
    beside: Vec<(u64, work::BesideKind, Spent)>,
    left_behind: Vec<(u64, LeftOf, usize)>,
    short_of_time: Vec<(u64, [usize; 3])>,
    queued: Vec<(u64, u64)>,
    queued_runs: BTreeSet<u64>,
    ci: Vec<(u64, u64)>,
    askings: Askings,
}

impl Lists {
    /// The lists of the work read whole, each in the order of its times, those of one time in the order of their places.
    fn whole(kept: Kept<'_>, tally: &Tally, now: Time) -> Result<Lists, Broken> {
        let work = kept.work;
        let (ci, askings) = ci_of(work, tally, Vec::new(), Askings::default(), &work.timed, now);
        let mut queued_runs = BTreeSet::new();
        let mut lists = Lists {
            beside: beside_rounds(work, &|_| true)?,
            left_behind: left_behind_of(kept, tally)?,
            short_of_time: short_of_time_of(kept)?,
            queued: queued_in(work, &work.timed, &mut queued_runs),
            queued_runs,
            ci,
            askings,
        };
        lists.beside.sort_by_key(|entry| entry.0);
        lists.left_behind.sort_by_key(|entry| entry.0);
        lists.short_of_time.sort_by_key(|entry| entry.0);
        lists.queued.sort_by_key(|entry| entry.0);
        Ok(lists)
    }

    /// The lists of the part before, taken from it, each with the entries added since it read them.
    fn carried(kept: Kept<'_>, tally: &Tally, before: &mut Part, now: Time) -> Result<Lists, Broken> {
        let work = kept.work;
        let r = &before.read;
        // Each entry added is put in its place by its time.
        let mut beside = std::mem::take(&mut before.beside);
        sorted_in(
            &mut beside,
            beside_after(work, r.pinged.len, r.forked.len, r.paid.len)?,
            |entry| entry.0,
        );
        let mut left_behind = std::mem::take(&mut before.left_behind);
        let added = left_behind_in(kept, tally, &work.left_behind[r.left_behind.len..])?;
        sorted_in(&mut left_behind, added, |entry| entry.0);
        let mut short_of_time = std::mem::take(&mut before.short_of_time);
        let added = short_of_time_in(work, &work.short_of_time[r.short_of_time.len..])?;
        sorted_in(&mut short_of_time, added, |entry| entry.0);
        let mut queued = std::mem::take(&mut before.queued);
        let mut queued_runs = std::mem::take(&mut before.queued_runs);
        let added = &work.timed[r.timed.len..];
        sorted_in(&mut queued, queued_in(work, added, &mut queued_runs), |entry| entry.0);
        let (ci, askings) = ci_of(
            work,
            tally,
            std::mem::take(&mut before.ci),
            std::mem::take(&mut before.askings),
            added,
            now,
        );
        Ok(Lists {
            beside,
            left_behind,
            short_of_time,
            queued,
            queued_runs,
            ci,
            askings,
        })
    }
}

/// How long each job of these runs of the CI waited for a runner, with when its run was read: a run read at no time, or a
/// job with no time of its wait, gives none. A run among `counted`, the runs whose jobs were counted before, waited once
/// and gives none again, as a run read under two rounds of the check is (`work::timed::each_run_once_by`); each run
/// counted here is added to them.
fn queued_in(work: &work::Work, readings: &[work::Timed], counted: &mut BTreeSet<u64>) -> Vec<(u64, u64)> {
    (readings.iter())
        .filter(|timed| timed.reading.run.is_none_or(|run| counted.insert(run)))
        .filter_map(|timed| {
            count_detail_read(1);
            let at = work.time_of(timed.at)?.0;
            Some(
                timed
                    .reading
                    .jobs
                    .iter()
                    .filter_map(move |job| Some((at, job.queued_millis?))),
            )
        })
        .flatten()
        .collect()
}

/// The stretches that waited for a run of the CI, `ci`, and what the runs were read for, `askings`, with those these
/// readings of the CI add: each new asking is read until its call or round has ended, and then counted once, each of its
/// stretches put in `ci` in the order of their ends, however many readings name it ([`driver::time::ci_wait`]).
fn ci_of(
    work: &work::Work,
    tally: &Tally,
    mut ci: Vec<(u64, u64)>,
    mut askings: Askings,
    readings: &[work::Timed],
    now: Time,
) -> (Vec<(u64, u64)>, Askings) {
    for timed in readings {
        count_detail_read(1);
        if let Some(asked) = driver::time::Asked::of(&timed.reading.asking)
            && !askings.counted.contains(&asked)
        {
            askings.pending.insert(asked);
        }
    }
    for asked in std::mem::take(&mut askings.pending) {
        count_detail_read(1);
        match driver::time::ci_wait(work, tally, asked, now) {
            Some((stretches, true)) => {
                askings.counted.insert(asked);
                // In the order of their ends, a span counting a stretch that ended in it or reaches into it.
                let ended = stretches.into_iter().map(|stretch| (stretch.from.0, stretch.until.0));
                sorted_in(&mut ci, ended, |(from, until)| (*until, *from));
            }
            Some((_, false)) | None => {
                askings.pending.insert(asked);
            }
        }
    }
    (ci, askings)
}

/// A part's runs and what is worked out of them: each run's position by its name, where its rounds and calls are by
/// time, and the stretches it held a slot and ran in, each with its reach ([`reach`]).
struct OfRuns {
    runs: Vec<PartRun>,
    placed: BTreeMap<u64, usize>,
    by_time: ByTime,
    taking: Spans,
    taking_reach: Vec<u64>,
    running: Spans,
    running_reach: Vec<u64>,
}

/// The runs, their positions, where their rounds and calls are by time, and the stretches the work held a slot and ran
/// in, carried on from the part before: each run the entries added since touch read again, put in its place and taken in
/// by time, a new run after the others in the order it started; and the stretches as [`carried_spans`] carries them on,
/// all but the last of each keeping its reach. A call with no result is withdrawn where its run was abandoned or the work
/// is withdrawn (`withdrawn`).
fn carried_on(kept: Kept<'_>, tally: &Tally, before: Part, withdrawn: bool) -> Result<OfRuns, Broken> {
    let touched = before.read.touched(tally, kept.work);
    let Part {
        mut runs,
        mut placed,
        mut by_time,
        taking,
        running,
        mut taking_reach,
        mut running_reach,
        read,
        ..
    } = before;
    for run in runs_in(kept, tally, &touched)? {
        let part = part_run(kept, tally, &run, withdrawn);
        match placed.get(&run.run) {
            Some(&at) => {
                by_time.take(at, Some(&runs[at]), &part);
                runs[at] = part;
            }
            None => {
                let at = runs.len();
                placed.insert(run.run, at);
                by_time.take(at, None, &part);
                runs.push(part);
            }
        }
    }
    // What [`carried_spans`] keeps of each: all but the last stretch.
    // default: a part with no stretches keeps none.
    let kept_of = |spans: &Spans| spans.as_ref().map_or(0, |spans| spans.len().saturating_sub(1));
    let (keep_taking, keep_running) = (kept_of(&taking), kept_of(&running));
    let (taking, running, taking_reach, running_reach) =
        match carried_spans(kept, tally, (taking, running), read.latest)? {
            Some((taking, running)) => {
                taking_reach.truncate(keep_taking);
                running_reach.truncate(keep_running);
                // The ends of the stretches after those kept.
                let tail = |spans: &Spans, keep: usize| -> Vec<u64> {
                    // default: the stretches carried on are known; none would add no end.
                    let spans = spans.as_deref().unwrap_or(&[]);
                    spans[keep.min(spans.len())..].iter().map(span_end).collect()
                };
                let taking_reach = reach(taking_reach, tail(&taking, keep_taking).into_iter());
                let running_reach = reach(running_reach, tail(&running, keep_running).into_iter());
                (taking, running, taking_reach, running_reach)
            }
            // A work on a version not kept has none: the version does not tell which of its cells takes a slot.
            None if kept.on.outline().is_none() => (None, None, Vec::new(), Vec::new()),
            // Stretches that cannot be carried on are worked out from every run, once for both.
            None => {
                let (taking, running) = held_slots(kept, &crate::works::runs(kept, tally)?)?;
                let (taking_reach, running_reach) =
                    (spans_reached(taking.as_deref()), spans_reached(running.as_deref()));
                (taking, running, taking_reach, running_reach)
            }
        };
    Ok(OfRuns {
        runs,
        placed,
        by_time,
        taking,
        taking_reach,
        running,
        running_reach,
    })
}

/// Each run's position among these runs, by its name.
fn placed_of(runs: &[PartRun]) -> BTreeMap<u64, usize> {
    (runs.iter().enumerate()).map(|(at, run)| (run.run, at)).collect()
}

/// A run of the work as the System view reads it: its calls of tools, each withdrawn, where it has no result, if its run
/// was abandoned or the work is withdrawn (`withdrawn`); and its rounds, each with the model and the level its last try ran on, as
/// the driver keeps the tries of each round.
fn part_run(kept: Kept<'_>, tally: &Tally, run: &Run, withdrawn: bool) -> PartRun {
    count_detail_read(1);
    let abandoned = tally.detail().abandoned.contains_key(&RunId(run.run));
    PartRun {
        run: run.run,
        cell: run.cell.clone(),
        calls: (run.halts.iter())
            .filter_map(|call| match &call.what {
                Halt::Tool { name, .. } => Some(PartCall {
                    call: call.halt,
                    tool: name.clone(),
                    made: call.made,
                    done: call.done,
                    withdrawn: call.done.is_none() && (abandoned || withdrawn),
                }),
                _ => None,
            })
            .collect(),
        rounds: (run.rounds.iter())
            .map(|round| {
                count_detail_read(1);
                let tries = tally.detail().tries.get(&(RunId(run.run), round.number));
                let last = tries.and_then(|tries| tries.last()).map(|&at| &kept.work.ran[at].on);
                let model = last.map(|on| &on.model);
                PartRound {
                    number: round.number,
                    began: round.began,
                    ended: round.ended,
                    spent: round.spent,
                    sent_back: match &round.given {
                        Given::SentBack { unmet } => Some(unmet.clone()),
                        _ => None,
                    },
                    failed: match &round.back {
                        Some(Back::Failed { why, failure, .. }) => Some((why.clone(), *failure)),
                        _ => None,
                    },
                    on: RanOn::of(kept, &run.cell, model),
                    level: last.map(|on| on.level.clone()),
                }
            })
            .collect(),
    }
}

/// The stretches the work held a slot in, and those it ran in, carried on from those of the part before: all but the
/// last of each stay, as each ended before anything added since began, and the last is worked out again with every
/// round and call that reaches into it, and every slot given and taken back ([`slot_stretches`]), from its start on;
/// where the part before had none, from the time of its latest moment on. What reaches into either is read once, from
/// the earlier of the two starts. Read so only where the records can be read from a time on
/// ([`driver::time::reaching`]), and the version the work is on is known; else none, for its caller to work them out
/// from every run.
fn carried_spans(
    kept: Kept<'_>,
    tally: &Tally,
    before: (Spans, Spans),
    latest: Option<Time>,
) -> Result<Option<(Spans, Spans)>, Broken> {
    let (Some(mut taking), Some(mut running)) = before else {
        return Ok(None);
    };
    if kept.on.outline().is_none() {
        return Ok(None);
    }
    // Where the last stretch of each began, or, with none, the time of the latest moment read.
    let start = |spans: &mut Vec<(u64, Option<u64>)>| spans.pop().map(|(from, _)| from).or(latest.map(|at| at.0));
    // default: with no stretch before and no moment read, everything reaches into the stretch from the first time.
    let (since_taking, since_running) = (start(&mut taking).unwrap_or(0), start(&mut running).unwrap_or(0));
    let Some((rounds, calls)) = driver::time::reaching(kept.work, tally, Time(since_taking.min(since_running))) else {
        return Ok(None);
    };
    count_detail_read(rounds.len() + calls.len());
    let work = kept.work;
    let end = |at: Option<decide::Seq>| at.map(|at| time(work, at)).transpose();
    // Each round and call of a tool that reaches into the stretch, whether it is a round of an agent's cell.
    let mut reach: Vec<(u64, Option<u64>, bool)> = Vec::new();
    for (run, number) in rounds {
        let Some(began) = tally.began_at(run, number) else {
            continue;
        };
        let agent = (tally.cell(run))
            .and_then(|cell| kept.cell(cell))
            .is_some_and(|cell| cell.agent);
        reach.push((time(work, began)?, end(tally.returned_at(run, number))?, agent));
    }
    for call in calls {
        let tool = matches!(work.halts.get(&call), Some(work::Halt::Asked(work::Ask::Tool { .. })));
        if let (true, Some((_, made))) = (tool, tally.made(call)) {
            reach.push((time(work, made)?, end(tally.done(call))?, false));
        }
    }
    let from = |since: u64, agents: bool| {
        (reach.iter())
            .filter(|(_, until, agent)| (*agent || !agents) && until.is_none_or(|until| until >= since))
            .map(|(from, until, _)| (*from, *until))
            .collect::<Vec<_>>()
    };
    taking.extend(slot_stretches(kept, from(since_taking, true), since_taking)?);
    running.extend(joined(from(since_running, false)));
    Ok(Some((Some(taking), Some(running))))
}

/// What a work stopped for, in order, from what it kept as it ended where it kept it since it was last reopened, else
/// from the flow installed where the work is on it, with what holds every work at once ([`driver::time::waits_of`]):
/// a work that has not ended is read up to `now`. Each stop is a stretch of one cause, where the stretches that follow
/// one another of the same cause are one. A stretch of what the work ran in is no stop. None where the work ended on a
/// version no longer installed and kept nothing: what it waited for is not known. Whether it was read from the flow
/// installed is the second, and the times the stops of the part after it may be read again from the third. Read from
/// the flow installed, the stops of the part before (`carry`) are kept up to the time they are read again from, where
/// one is found ([`Carry::again_from`]), and only the waits from then on are read, through what the driver keeps of the
/// work (`tally`). What an earlier reading of the work decided is in `decided`, and what this one decides is left in it.
#[allow(clippy::too_many_arguments)]
fn stops_of(
    kept: Kept<'_>,
    tally: &Tally,
    held: &Holding<'_>,
    going: bool,
    now: Time,
    carry: Option<Carry<'_>>,
    decided: &mut driver::time::Decided,
) -> (Option<Vec<WaitSpan>>, Vec<u64>, bool, Vec<Time>) {
    let work = kept.work;
    let kept_time = (work.kept_time.last()).filter(|k| !work.records.reopens.iter().any(|reopen| *reopen > k.at));
    if let Some(kept_time) = kept_time {
        let stops = stops_in(Vec::new(), &kept_time.stretches, kept_time.separated, None);
        let reached = stops_reached(Some(&stops));
        return (Some(stops), reached, false, Vec::new());
    }
    if !kept.on.installed() {
        return (None, Vec::new(), false, Vec::new());
    }
    // A work going on, read from a time on, has its stops before that time from the part before.
    let carry = carry.filter(|_| going && driver::time::read_from_a_time(work, tally));
    let again = (carry.as_ref()).and_then(|carry| carry.again_from(kept.item.project.as_deref()));
    let (stretches, mut cuts, open) = driver::time::waits_of(
        &kept,
        tally,
        held.retired,
        held.stops,
        &held.outside,
        held.turns_of_project(&kept, again),
        now,
        going.then_some(now),
        again,
        decided,
    );
    let (before, reached) = match (again, carry) {
        (Some(at), Some(carry)) => carry.before(at),
        _ => (Vec::new(), Vec::new()),
    };
    // The stops carried on keep their reach but the last, which the stops after it may join; the rest is worked out.
    let kept_reach = reached.len();
    let stops = stops_in(before, &stretches, true, open.map(|went| (now, went)));
    let reached = reach(reached, stops[kept_reach.min(stops.len())..].iter().map(stop_end));
    // The part after reads the stops again from no earlier than the run its latest moment falls in.
    let latest = work.moments.last().map(|moment| moment.at);
    let first =
        (latest.map(|latest| cuts.partition_point(|cut| *cut <= latest))).and_then(|after| after.checked_sub(1));
    // default: a work with no moment, or no cut at or before its latest, keeps every cut.
    let cuts = cuts.split_off(first.unwrap_or(0));
    (Some(stops), reached, true, cuts)
}

/// The stops of the part before a part of a work going on whose stops are read from the flow installed, what they
/// were read with, and how far: where the stops after them may be read again from.
struct Carry<'h> {
    stops: Vec<WaitSpan>,
    /// The latest end up to each of them ([`reach`]).
    reached: Vec<u64>,
    cuts: Vec<Time>,
    /// The time of the latest moment of the work the part before read.
    latest: Time,
    /// How what holds every work at once changed since the part before was read.
    changed: &'h HeldChanged,
}

impl<'h> Carry<'h> {
    /// What the part before gives the part after it, where its stops were read from the flow installed as a work going
    /// on, and what held every work changed since it was read as `changed` says: its stops and its cuts, taken from it.
    fn of(before: &mut Part, changed: &'h HeldChanged) -> Option<Carry<'h>> {
        if !before.live || before.ending.is_some() {
            return None;
        }
        Some(Carry {
            stops: std::mem::take(&mut before.stops)?,
            reached: std::mem::take(&mut before.stops_reach),
            cuts: std::mem::take(&mut before.cuts),
            latest: before.read.latest?,
            changed,
        })
    }

    /// The time the stops are read again from: the latest of the cuts at or before the latest moment the part before
    /// read, and before the earliest time what holds a work of its `project` changed since it was read
    /// ([`HeldChanged::of_project`]). What the records decided before their latest place cannot change, nor what held
    /// the work before it changed, and no run of waits begun before such a cut reaches past it. None where no cut is so.
    fn again_from(&self, project: Option<&str>) -> Option<Time> {
        let differs = self.changed.of_project(project);
        (self.cuts.iter().rev().copied()).find(|cut| *cut <= self.latest && differs.is_none_or(|at| *cut < at))
    }

    /// The stops before `at`, a stop that goes on past it cut there, with the reach of all of them but the last, which
    /// the cut may change and the stops after it may join.
    fn before(mut self, at: Time) -> (Vec<WaitSpan>, Vec<u64>) {
        while self.stops.last().is_some_and(|stop| stop.from >= at.0) {
            self.stops.pop();
        }
        if let Some(last) = self.stops.last_mut() {
            last.until = last.until.min(at.0);
            last.open = false;
        }
        self.reached.truncate(self.stops.len().saturating_sub(1));
        (self.stops, self.reached)
    }
}

/// The stops `stops` followed by those of these stretches of what a work did, in order: each stretch it waited in for
/// a cause the view counts, the stretches that follow one another of one cause one stop. `separated` says whether a
/// wait for a slot was told apart from what nothing says as the stretches were read. `open` gives the time and cause
/// of the wait still under way, which may have begun at that very time.
fn stops_in(
    mut stops: Vec<WaitSpan>,
    stretches: &[work::Stretch],
    separated: bool,
    open: Option<(Time, work::Went)>,
) -> Vec<WaitSpan> {
    let reason = |went| {
        use work::Went;
        Some(Cause::Wait(match went {
            // A hold and the running scope are what the owner and the architect chose not to run, not what the system
            // was slow to give: counted as waits, they would drown the waits the view is for.
            Went::Model | Went::Tools | Went::OnHold | Went::OutOfScope => return None,
            Went::Owner => WaitReason::Owner,
            Went::Items => WaitReason::Items,
            Went::Slot => WaitReason::Slot,
            Went::Turn => WaitReason::Turn,
            Went::Paused | Went::Stopping => WaitReason::Paused,
            Went::UsageLimit => WaitReason::UsageLimit,
            Went::Offline => WaitReason::Offline,
            Went::Unavailable => WaitReason::Unavailable,
            Went::HostLimit => WaitReason::HostLimit,
            Went::HostFault => WaitReason::HostFault,
            Went::NoRunner => WaitReason::NoRunner,
            Went::UnknownWait => return Some(Cause::Unseparated),
            Went::Other => return (!separated).then_some(Cause::Unseparated),
        }))
    };
    let mut waits: Vec<(u64, u64, Cause)> = (stretches.iter())
        .filter_map(|s| {
            let cause = reason(s.went)?;
            (s.until > s.from).then_some((s.from.0, s.until.0, cause))
        })
        .collect();
    waits.sort();
    for (from, until, cause) in waits {
        match stops.last_mut() {
            Some(last) if last.until == from && last.cause == cause => last.until = until,
            _ => stops.push(WaitSpan {
                from,
                until,
                cause,
                open: false,
            }),
        }
    }
    if let Some((at, cause)) = open.and_then(|(at, went)| reason(went).map(|cause| (at.0, cause))) {
        match stops.last_mut() {
            Some(last) if last.until == at && last.cause == cause => last.open = true,
            _ => stops.push(WaitSpan {
                from: at,
                until: at,
                cause,
                open: true,
            }),
        }
    }
    stops
}

/// Each stretch the work held a slot ([`slot_stretches`]), and each stretch a round or a call of a tool of it was under
/// way, as the version the work is on says which of its cells an agent runs; none of both for a work on none kept,
/// whose cells that version does not tell.
fn held_slots(kept: Kept<'_>, runs: &[Run]) -> Result<(Spans, Spans), Broken> {
    if kept.on.outline().is_none() {
        return Ok((None, None));
    }
    let mut taking: Vec<(u64, Option<u64>)> = Vec::new();
    let mut running: Vec<(u64, Option<u64>)> = Vec::new();
    for run in runs {
        let agent = kept
            .cell(&CellId::from(run.cell.as_str()))
            .is_some_and(|cell| cell.agent);
        for round in &run.rounds {
            running.push((round.began, round.ended));
            if agent {
                taking.push((round.began, round.ended));
            }
        }
        for call in &run.halts {
            if matches!(call.what, Halt::Tool { .. }) {
                running.push((call.made, call.done));
            }
        }
    }
    let taking = slot_stretches(kept, taking, 0)?;
    Ok((Some(taking), Some(joined(running))))
}

/// The stretches the work held a slot in, joined, that end at `since` or after: from each slot the driver gave it to
/// the take-back after it, or to the work's end, or on where it has neither, as its records keep them; and, before the
/// first give or take-back they keep, the stretches of `agents`, those a round of an agent's cell was under way in, as
/// a round under way held a slot then (principle `the-past-as-it-ran`).
fn slot_stretches(
    kept: Kept<'_>,
    agents: Vec<(u64, Option<u64>)>,
    since: u64,
) -> Result<Vec<(u64, Option<u64>)>, Broken> {
    let (work, holds) = (kept.work, kept.work.records.slot_holds.as_slice());
    let first = holds.first().map(|hold| time(work, hold.at)).transpose()?;
    let mut stretches: Vec<(u64, Option<u64>)> = (agents.into_iter())
        .filter(|(from, _)| first.is_none_or(|first| *from < first))
        .collect();
    let mut given = None;
    for hold in holds {
        let at = time(work, hold.at)?;
        match (hold.holds, given) {
            (true, None) => given = Some(at),
            (false, Some(from)) => {
                stretches.push((from, Some(at)));
                given = None;
            }
            _ => {}
        }
    }
    if let Some(from) = given {
        // A work that ended gives its slot back as it ends, with no take-back kept but at a cancel, which a reopen
        // undoes.
        let end = decide::ended_with(kept.flow.flow.ending(), kept.flow.flow.completing(), &work.records);
        let at = end.and_then(|end| decide::ended_at(end, &work.records));
        stretches.push((from, at.map(|at| time(work, at)).transpose()?));
    }
    stretches.retain(|(_, until)| until.is_none_or(|until| until >= since));
    Ok(joined(stretches))
}

/// The stretches, joined where they overlap or touch, in order; an end of none is a stretch still going on.
fn joined(mut stretches: Vec<(u64, Option<u64>)>) -> Vec<(u64, Option<u64>)> {
    // default: an open stretch sorts last and joins to an open end, which is its meaning.
    stretches.sort_by_key(|(from, until)| (*from, until.unwrap_or(u64::MAX)));
    let mut out: Vec<(u64, Option<u64>)> = Vec::new();
    for (from, until) in stretches {
        match out.last_mut() {
            Some(last) if last.1.is_none_or(|end| from <= end) => {
                last.1 = match (last.1, until) {
                    (Some(a), Some(b)) => Some(a.max(b)),
                    _ => None,
                };
            }
            _ => out.push((from, until)),
        }
    }
    out
}

/// What each work adds to the System view, kept between reads with the revision of the work it was worked out from
/// ([`Driver::revision`]): a read works out again only the parts of the works that changed since the last, so that it
/// reads no other work's records, and puts the parts together for its span.
#[derive(Debug, Default)]
pub struct Parts {
    /// Each work's part, with the revision of the work and the generation of what held every work at once that it was
    /// worked out from: the latter matters only to a part read from the flow installed ([`Part::live`]).
    pub(super) kept: BTreeMap<WorkNumber, (u64, u64, Arc<Part>)>,
    /// How many times what held every work at once changed, as the reads that asked the driver found it: the stops of a
    /// work that has not ended, which it is read by, are worked out again as it changes.
    pub(super) generation: u64,
    /// How what held every work at once changed as it last did, from the generation before to this one, as the driver
    /// said ([`Driver::take_held_changed`]): the stops of a part read with the generation before are carried on to the
    /// earliest time it says, and read again from there.
    changed: HeldChanged,
    /// How many works' parts the latest read worked out again.
    pub(super) worked_out: usize,
    /// Each work by the latest time its part holds anything ([`Part::latest`]), in the order of those times, each work
    /// once: what a read finds the parts that reach its span by.
    pub(super) by_latest: BTreeSet<(u64, WorkNumber)>,
}

impl Parts {
    /// How many works' parts the latest read worked out again, the others' being as they were kept.
    pub fn worked_out(&self) -> usize {
        self.worked_out
    }

    /// The part of the work of this number, which the parts were brought up to hold.
    pub(super) fn part(&self, number: WorkNumber) -> &Part {
        &self.kept[&number].2
    }

    /// The works whose parts can reach a span from `since` on, in the order of their numbers: those whose latest time is
    /// at or after it, the works going on among them; every work where the span has no start. A part that ends before
    /// the span reads nothing of it, so a read visits it no more.
    pub(super) fn reaching(&self, since: Option<u64>) -> Vec<WorkNumber> {
        let mut works: Vec<WorkNumber> = match since {
            Some(since) => (self.by_latest.range((since, WorkNumber(0))..))
                // Each found as the part kept stands, which the read indexes.
                .filter(|(latest, number)| (self.kept.get(number)).is_some_and(|(_, _, part)| part.latest == *latest))
                .map(|(_, number)| *number)
                .collect(),
            None => self.kept.keys().copied().collect(),
        };
        works.sort_unstable();
        count_detail_read(works.len());
        works
    }

    /// Keeps the part of the work in place of the one it had, if any, with the revision and generation it was worked out
    /// at, among `kept`, and finds it by its latest time.
    fn keep(
        &mut self,
        kept: &mut BTreeMap<WorkNumber, (u64, u64, Arc<Part>)>,
        number: WorkNumber,
        (revision, generation): (u64, u64),
        part: Arc<Part>,
    ) {
        self.by_latest.insert((part.latest, number));
        kept.insert(number, (revision, generation, part));
    }

    /// Brings the parts to every work the driver shows as it holds them now: a part kept of a work whose revision is
    /// not the one it was worked out from is worked out again, and one of a work the driver no longer shows dropped. The
    /// part of a work that ended is the one kept in the place of its records ([`crate::ended`]), shared and not worked
    /// out here.
    pub(super) fn bring_up(&mut self, driver: &Driver, now: Time) -> Result<(), Broken> {
        let works: Vec<(Shown<'_>, u64)> = (driver.works())
            .filter_map(|listed| Some((Shown::of(driver, &listed)?, listed.revision)))
            .collect();
        // What holds every work at once is read only where a part is to be worked out, or one of a work that has not ended
        // is to be told still current: a read that finds every part kept of works that ended asks the driver for nothing
        // beyond their revisions.
        let asks = works
            .iter()
            .any(|(work, revision)| match (work, self.kept.get(&work.head().number)) {
                (Shown::Ended(..), _) => false,
                (_, Some((was, _, part))) => was != revision || part.live,
                (_, None) => true,
            });
        if asks {
            let changed = driver.take_held_changed();
            if !changed.is_empty() {
                self.changed = changed;
                self.generation += 1;
            }
        }
        // What holds every work at once, lent by the driver, where a part may be worked out.
        let held = asks.then(|| Holding::of(driver));
        let unchanged = HeldChanged::default();
        // The times the parts are found by stand for the parts kept: where a read that failed left them apart, they are
        // found again from the parts.
        if self.by_latest.len() != self.kept.len() {
            self.by_latest = (self.kept.iter())
                .map(|(number, (_, _, part))| (part.latest, *number))
                .collect();
        }
        let mut kept = BTreeMap::new();
        let mut at_once = None;
        self.worked_out = 0;
        for (work, revision) in works {
            let number = work.head().number;
            let before = self.kept.remove(&number);
            let work = match work {
                Shown::Whole(kept) => kept,
                Shown::Ended(_, ended) => {
                    let part = ended.part.as_ref().map_err(Broken::clone)?;
                    if let Some((_, _, before)) = &before
                        && before.latest != part.latest
                    {
                        self.by_latest.remove(&(before.latest, number));
                    }
                    self.keep(&mut kept, number, (revision, self.generation), part.clone());
                    continue;
                }
            };
            match before {
                Some((was, generation, part)) if was == revision && (!part.live || generation == self.generation) => {
                    kept.insert(number, (was, generation, part));
                }
                before => {
                    if let Some((_, _, part)) = &before {
                        self.by_latest.remove(&(part.latest, number));
                    }
                    let at_once = at_once.get_or_insert_with(|| driver.at_once());
                    let held = (held.as_ref()).expect("what holds every work is lent where a part is worked out");
                    // How what held every work changed since the part before was read, where it was read with the
                    // generation now or the one before.
                    let changed = match &before {
                        Some((_, generation, _)) if *generation == self.generation => Some(&unchanged),
                        Some((_, generation, _)) if generation + 1 == self.generation => Some(&self.changed),
                        _ => None,
                    };
                    let part = Part::of(
                        driver,
                        work,
                        at_once,
                        held,
                        changed,
                        now,
                        before.map(|(_, _, part)| Arc::unwrap_or_clone(part)),
                    )?;
                    self.worked_out += 1;
                    self.keep(&mut kept, number, (revision, self.generation), Arc::new(part));
                }
            }
        }
        // The parts of works the driver no longer shows are dropped, and found no more.
        for (number, (_, _, part)) in &self.kept {
            self.by_latest.remove(&(part.latest, *number));
        }
        self.kept = kept;
        Ok(())
    }
}

/// How a work ended, and when.
#[derive(Clone, Copy)]
enum Ending {
    Merged(u64),
    Cancelled(u64),
    /// Its item was ended as merged outside the engine, at this time.
    MergedOutside(u64),
}

/// How the work ended, where it has, and when, as the work's summary says it ([`decide::ended_at`]): merged when a cell
/// that ends it, the merge, finished, the latest finish of all; or cancelled when its item was; or merged outside the
/// engine when its item was ended as so merged, which is dated by when it was so ended.
fn ended(driver: &Driver, kept: Kept<'_>, at_once: &driver::AtOnce) -> Result<Option<Ending>, Broken> {
    if driver.fault_hold(kept.head.number).is_some() {
        return Ok(None);
    }
    let view = viewed_at(driver, kept.head.number, at_once)?;
    let Decision::Ended(end) = view.decision else {
        return Ok(None);
    };
    let ending: fn(u64) -> Ending = match end {
        End::Merged => Ending::Merged,
        End::Cancelled => Ending::Cancelled,
        End::Completed => return Ok(None),
        End::MergedOutside => Ending::MergedOutside,
    };
    let Some(at) = decide::ended_at(end, &kept.work.records) else {
        return Ok(None);
    };
    Ok(Some(ending(time(kept.work, at)?)))
}

#[cfg(test)]
pub(super) mod tests {
    use decide::HaltId;
    use work::Work;

    use super::*;

    use crate::system::fixtures::{OWNER, SLOT, stop};
    use crate::works::tests::{Stored, earlier, flow, running_written, scoped_flow, tally_of};

    /// A work of the plain writer ([`flow`]) built entry by entry, each entry at the next place with a moment of its own a
    /// second after the one before, as the engine records them, but where the clock stepped back by `behind`
    /// milliseconds.
    #[derive(Default)]
    pub(in crate::system) struct Built {
        pub(in crate::system) work: Work,
        place: u64,
        behind: u64,
    }

    impl Built {
        pub(in crate::system) fn next(&mut self) -> decide::Seq {
            self.place += 1;
            let at = self.now();
            self.work.moments.push(work::Moment {
                from: decide::Seq(self.place),
                at: Time(at),
                launch: None,
                applied: None,
            });
            decide::Seq(self.place)
        }

        /// The time of the latest place's moment.
        fn now(&self) -> u64 {
            1_000 * self.place - self.behind
        }

        /// The clock steps back so many milliseconds: the moments after it come earlier than those before.
        fn step_back(&mut self, ms: u64) {
            self.behind += ms;
        }

        pub(in crate::system) fn start(&mut self, run: u64, cell: &str) {
            let at = self.next();
            self.work.records.push_started(decide::Started {
                run: RunId(run),
                cell: cell.into(),
                at,
                because: Vec::new(),
                basis: BTreeMap::new(),
            });
        }

        /// The run's next round begins, given its task or, after the first, what the round before handed in, sent back;
        /// with a try on `model`.
        pub(in crate::system) fn round(&mut self, run: u64, model: &str) {
            let run = RunId(run);
            let at = self.next();
            self.work.records.push_rounds(decide::Round { run, at });
            let number = self.work.records.rounds.iter().filter(|r| r.run == run).count();
            let given = match number {
                1 => work::Given::Task,
                _ => work::Given::SentBack(Vec::new()),
            };
            self.work.given.insert((run, number), given);
            let at = self.next();
            self.work.ran.push(work::Ran {
                at,
                run,
                round: number,
                attempt: 1,
                on: work::RanOn {
                    program: "claude".to_string(),
                    level: "2".to_string(),
                    model: model.to_string(),
                    effort: None,
                    directory: None,
                    account: None,
                },
            });
        }

        /// The run's latest round comes back, having failed where `failed` says.
        fn back(&mut self, run: u64, failed: bool) {
            let run = RunId(run);
            let at = self.next();
            self.work.records.push_returned(decide::Returned {
                run,
                at,
                calls_line: None,
                ended: if failed {
                    decide::Ending::Failed
                } else {
                    decide::Ending::CameBack
                },
                failed: None,
            });
            let number = self.work.records.returned.iter().filter(|r| r.run == run).count();
            self.work.spent.insert((run, number), work::Spent::NOTHING);
            if failed {
                let back = work::Back::Failed {
                    why: "it broke".to_string(),
                    failure: decide::run::Failure::Other,
                    resets: None,
                    hindrance: None,
                    outside: Vec::new(),
                };
                self.work.back.insert((run, number), back.into());
            }
        }

        /// The run calls a tool, `call` naming the call.
        pub(in crate::system) fn call(&mut self, run: u64, call: u64) {
            let at = self.next();
            self.work.records.push_halted(decide::Halted {
                halt: HaltId(call),
                run: RunId(run),
                on: None,
                at,
            });
            self.work.halts.insert(
                HaltId(call),
                work::Halt::Asked(work::Ask::Tool {
                    name: "run_tests".to_string(),
                    input: String::new(),
                }),
            );
        }

        /// The call has its result.
        pub(in crate::system) fn done(&mut self, call: u64) {
            let at = self.next();
            self.work.records.push_done(decide::Done { halt: HaltId(call), at });
        }

        pub(in crate::system) fn finish(&mut self, run: u64) {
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

        fn abandon(&mut self, run: u64) {
            let at = self.next();
            self.work.records.push_abandoned(decide::Abandoned {
                run: RunId(run),
                at,
                guarded: false,
                why: None,
            });
        }

        /// A process the call left behind is stopped.
        fn left(&mut self, call: u64) {
            let at = self.next();
            self.work.left_behind.push(work::LeftBehind {
                at,
                of: work::Left::Call { call: HaltId(call) },
                processes: 1,
            });
        }

        /// A fork this work asked of a round of another work and paid for.
        fn paid(&mut self) {
            let at = self.next();
            self.work.paid.push(work::ForkPaid {
                at,
                of: 9,
                run: RunId(1),
                round: 1,
                took: work::Took {
                    usd_micros: 500,
                    ..work::Took::NOTHING
                },
                on: None,
            });
        }

        /// A keep-warm ping of the writer's line, or a fork of the run's first round.
        fn beside(&mut self, fork: Option<u64>) {
            let at = self.next();
            match fork {
                Some(run) => self.work.forked.push(work::Forked {
                    payer: None,
                    reading: None,
                    at,
                    run: RunId(run),
                    round: 1,
                    took: work::Took::NOTHING,
                    on: None,
                }),
                None => self.work.pinged.push(work::Pinged {
                    at,
                    line: "main".to_string(),
                    session: 0,
                    spent: work::Spent::NOTHING,
                    failed: None,
                    on: None,
                }),
            }
        }
    }

    impl Built {
        /// A run of the project's CI is read for what `asking` names, one of its jobs having waited this long for a
        /// runner.
        fn timed(&mut self, asking: &str, queued: u64) {
            let at = self.next();
            let job = work::timed::Job {
                name: "test".to_string(),
                millis: Some(1_000),
                queued_millis: Some(queued),
                passed: Some(true),
                named_check: false,
                machine: None,
                runner: None,
                created_at: None,
                failed_step: None,
                cut_off: false,
                stopped_step: None,
            };
            self.work.timed.push(work::Timed {
                at,
                reading: work::Reading {
                    asking: asking.to_string(),
                    source: work::Source::Fast,
                    commit: "c".to_string(),
                    workflow: "ci.yml".to_string(),
                    again: 0,
                    slice: 0,
                    measure: String::new(),
                    base: None,
                    steps: Vec::new(),
                    run: None,
                    picked: None,
                    jobs: vec![job],
                    tests: Vec::new(),
                    measured_slice: None,
                },
            });
        }

        /// The call's budget kept a test from its end.
        fn short(&mut self, call: u64) {
            let at = self.next();
            self.work.short_of_time.push(work::ShortOfTime {
                at,
                call: HaltId(call),
                budget: 60,
                tests: vec![work::Short {
                    name: "slow".to_string(),
                    how: work::ShortHow::Stopped,
                    millis: Some(60_000),
                }],
            });
        }
    }

    /// A step of a work the tests build.
    type BuildStep = Box<dyn Fn(&mut Built)>;

    /// A work of the plain writer through a round, a call that has its result, a round sent back, a failed round tried
    /// again, a ping and a fork, two runs under way at once (the writer's and the merge's), a call that has its result
    /// after its run finished and leaves a process behind after its result, an abandoned run with a call that has none, a
    /// cancel and a reopen, and a reading of the records, as a reopen onto a version that renumbered the cells adds one.
    /// Runs of the CI are read for a call that had its result, for a call before it had it and again after, and for a
    /// round; and a call's budget keeps a test from its end.
    fn build_steps() -> Vec<BuildStep> {
        vec![
            Box::new(|b: &mut Built| b.start(1, "write")),
            Box::new(|b: &mut Built| b.round(1, "opus")),
            Box::new(|b: &mut Built| b.call(1, 100)),
            Box::new(|b: &mut Built| b.short(100)),
            Box::new(|b: &mut Built| b.done(100)),
            Box::new(|b: &mut Built| b.timed("call/100", 4_000)),
            Box::new(|b: &mut Built| b.back(1, false)),
            Box::new(|b: &mut Built| b.round(1, "opus")),
            Box::new(|b: &mut Built| b.back(1, true)),
            Box::new(|b: &mut Built| b.round(1, "sonnet")),
            Box::new(|b: &mut Built| b.back(1, false)),
            Box::new(|b: &mut Built| b.beside(None)),
            Box::new(|b: &mut Built| b.beside(Some(1))),
            Box::new(|b: &mut Built| b.paid()),
            Box::new(|b: &mut Built| b.finish(1)),
            Box::new(|b: &mut Built| b.start(2, "write")),
            Box::new(|b: &mut Built| b.round(2, "opus")),
            Box::new(|b: &mut Built| b.start(3, "merge")),
            Box::new(|b: &mut Built| b.round(3, "none")),
            Box::new(|b: &mut Built| b.back(3, false)),
            Box::new(|b: &mut Built| b.call(2, 101)),
            Box::new(|b: &mut Built| b.timed("call/101", 2_000)),
            Box::new(|b: &mut Built| b.back(2, false)),
            Box::new(|b: &mut Built| b.finish(2)),
            Box::new(|b: &mut Built| b.done(101)),
            Box::new(|b: &mut Built| b.left(101)),
            Box::new(|b: &mut Built| b.timed("call/101", 3_000)),
            Box::new(|b: &mut Built| b.timed("run/1/round/2", 1_000)),
            Box::new(|b: &mut Built| b.beside(None)),
            Box::new(|b: &mut Built| b.paid()),
            Box::new(|b: &mut Built| b.finish(3)),
            Box::new(|b: &mut Built| b.start(4, "write")),
            Box::new(|b: &mut Built| b.round(4, "opus")),
            Box::new(|b: &mut Built| b.call(4, 102)),
            Box::new(|b: &mut Built| b.abandon(4)),
            Box::new(|b: &mut Built| {
                let at = b.next();
                b.work.records.push_cancels(at);
            }),
            Box::new(|b: &mut Built| {
                let at = b.next();
                b.work.records.push_reopens(at);
            }),
            Box::new(|b: &mut Built| {
                let at = b.next();
                b.work.readings.push(work::Read {
                    at,
                    reading: decide::Reading::default(),
                });
            }),
            Box::new(|b: &mut Built| b.start(5, "write")),
            Box::new(|b: &mut Built| b.round(5, "opus")),
            Box::new(|b: &mut Built| b.call(5, 103)),
        ]
    }

    /// What of a part the tests hold step by step to the part worked out whole: its runs and their positions, the
    /// stretches it held a slot and ran in, the calls beside its rounds, what was left behind, the calls short of time,
    /// what waited for the CI and for a runner and what the CI was read for, how it ended, what it was read by, and
    /// where its rounds and calls are by time with the reach of its stretches.
    fn compared(part: &Part) -> String {
        format!(
            "{:?}",
            (
                (&part.runs, &part.placed, &part.taking, &part.running),
                (&part.beside, &part.left_behind, &part.short_of_time),
                (&part.ci, &part.queued, &part.askings),
                (&part.ending, &part.read),
                (&part.by_time, &part.taking_reach, &part.running_reach)
            )
        )
    }

    /// The plain writer, compiled once for a test, and an earlier version of it, which the tests' works are on.
    struct PlainWriter {
        installed: flow::Compiled,
        on: driver::On,
    }

    impl PlainWriter {
        fn new() -> PlainWriter {
            let installed = flow();
            let on = earlier(flow::Outline::of(&installed));
            PlainWriter { installed, on }
        }

        /// The part of the work on the earlier version of the plain writer, its tally caught up with its records, at
        /// `now`, carried on from `before` where it is given. On a version no longer installed its stops are not worked
        /// out from the flow, which these tests do not hold: only what is carried on is.
        fn part_at(&self, work: &Work, how: Option<Ending>, now: u64, before: Option<Part>) -> Part {
            part_on(&self.installed, &self.on, work, how, now, before)
        }
    }

    /// The part of a work going on, on this version of this flow, worked out whole at `now`.
    pub(in crate::system) fn going_on(installed: &flow::Compiled, on: &driver::On, work: &Work, now: u64) -> Part {
        part_on(installed, on, work, None, now, None)
    }

    /// The part of the work on this version of this flow ([`PlainWriter::part_at`]).
    fn part_on(
        installed: &flow::Compiled,
        on: &driver::On,
        work: &Work,
        how: Option<Ending>,
        now: u64,
        before: Option<Part>,
    ) -> Part {
        let stored = Stored::new(&installed.name);
        let kept = stored.kept(installed, on, work);
        let held = driver::HeldAll::default();
        let unchanged = HeldChanged::default();
        Part::worked_out(
            kept,
            &tally_of(kept),
            how,
            &Holding::copied(&held),
            Some(&unchanged),
            Time(now),
            before,
        )
        .expect("the part is worked out")
    }

    // The part carried on from the part before at each step is the part worked out from every run, at every step of a
    // work that goes through a round, a call and its result, a round sent back, a failed round tried again, a ping and a
    // fork, two runs under way at once, a call that has its result after its run finished, an abandoned run whose call
    // has none, a cancel and a reopen, a reading of the records and, last, a merge. Fails where a run, a call's
    // withdrawal, a round's model or a stretch it ran or held a slot in is carried on otherwise than worked out anew.
    // Milliseconds.
    #[test]
    fn a_part_carried_on_from_the_part_before_is_the_part_worked_out_from_every_run() {
        let writer = PlainWriter::new();
        let mut built = Built::default();
        let mut before: Option<Part> = None;
        for (n, step) in build_steps().iter().enumerate() {
            step(&mut built);
            let now = built.now() + 500;
            let whole = writer.part_at(&built.work, None, now, None);
            let carried = writer.part_at(&built.work, None, now, before.take());
            assert_eq!(compared(&carried), compared(&whole), "after step {n}");
            // What waited for the CI is what the whole reading of it gives, each asking once, in the order of their
            // times.
            let mut waited: Vec<(u64, u64)> = (driver::time::ci_waits(&built.work, Time(now)).into_iter())
                .filter(|(_, ended)| *ended)
                .map(|(stretch, _)| (stretch.from.0, stretch.until.0))
                .collect();
            waited.sort_unstable_by_key(|(from, until)| (*until, *from));
            assert_eq!(carried.ci, waited, "after step {n}");
            before = Some(carried);
        }
        let carried = before.expect("a part was worked out");
        assert!(
            (carried.runs.iter().flat_map(|run| &run.calls)).any(|call| call.withdrawn),
            "the abandoned run's call is withdrawn"
        );
        assert_eq!(carried.ci.len(), 3, "call 100, call 101 once, and round 2 of run 1");
        assert_eq!(
            (
                carried.beside.len(),
                carried.left_behind.len(),
                carried.short_of_time.len(),
                carried.queued.len()
            ),
            (5, 1, 1, 4)
        );
        let at = 1_000 * built.place;
        let merged = writer.part_at(&built.work, Some(Ending::Merged(at)), at, Some(carried));
        let whole = writer.part_at(&built.work, Some(Ending::Merged(at)), at, None);
        assert_eq!(compared(&merged), compared(&whole), "merged");
        assert!(matches!(merged.ending, Some(Ended::Merged { from: Some(2_000), .. })));
    }

    /// A work of the plain writer of `runs` runs of `write`, each a round with a try, a call of a tool that has its
    /// result, a run of the CI read for the call, a process it left behind and a test its budget kept from its end, its
    /// return, a keep-warm ping, then its finish, and every other run a fork of its round.
    fn long_work(runs: u64) -> Built {
        let mut built = Built::default();
        for run in 1..=runs {
            long_run(&mut built, run);
        }
        built
    }

    /// One run of [`long_work`].
    fn long_run(built: &mut Built, run: u64) {
        let call = 1_000 + run;
        built.start(run, "write");
        built.round(run, "opus");
        built.call(run, call);
        built.done(call);
        built.timed(&format!("call/{call}"), 1_000);
        built.left(call);
        built.short(call);
        built.back(run, false);
        built.beside(None);
        if run.is_multiple_of(2) {
            built.beside(Some(run));
        }
        built.finish(run);
    }

    // One more run of a long work, its part carried on from the part before, reads as many entries with 200 runs before it
    // as with 20, and no run and no list of the work whole: the entries added, the run they touch, its rounds' tries and
    // whether its call with no result is withdrawn, what reaches into the last stretch it held a slot and ran in, and the
    // ping, the reading of the CI and the process left behind added. No call is asked of whether it is withdrawn from
    // every call and result, and a try of an earlier run changed after the part before is not read: the runs the entries
    // added do not touch are not read again. Fails where the part carried on reads every run, every try, every call for
    // each call with no result, a list whole, or more of a longer work.
    #[test]
    fn one_more_run_carried_on_reads_as_much_of_a_long_work_as_of_a_short_one() {
        let writer = PlainWriter::new();
        let visited = |runs: u64| {
            let mut built = long_work(runs);
            let before = writer.part_at(&built.work, None, 1_000 * built.place, None);
            built.start(runs + 1, "write");
            built.round(runs + 1, "opus");
            let call = 1_000 + runs + 1;
            built.call(runs + 1, call);
            built.timed(&format!("call/{call}"), 1_000);
            built.short(call);
            built.beside(None);
            let now = 1_000 * built.place + 500;
            let whole_reads = crate::works::WHOLE_READS.with(std::cell::Cell::get);
            let withdrawn_read = driver::judged::withdrawn_read();
            let read = crate::works::DETAIL_READ.with(std::cell::Cell::get);
            let carried = writer.part_at(&built.work, None, now, Some(before.clone()));
            let read = crate::works::DETAIL_READ.with(std::cell::Cell::get) - read;
            assert_eq!(
                driver::judged::withdrawn_read(),
                withdrawn_read,
                "no call is read against every call"
            );
            assert_eq!(
                crate::works::WHOLE_READS.with(std::cell::Cell::get),
                whole_reads,
                "no run, and no call beside the rounds, is read whole"
            );
            assert_eq!(
                compared(&carried),
                compared(&writer.part_at(&built.work, None, now, None))
            );
            // A try of the first run, changed after the part before, is not read again: the first run is untouched.
            built.work.ran[0].on.model = "changed".to_string();
            built.work.ran[0].on.level = "9".to_string();
            let again = writer.part_at(&built.work, None, now, Some(before));
            assert_eq!(
                format!("{:?}", (&again.runs[0].rounds[0].on, &again.runs[0].rounds[0].level)),
                format!(
                    "{:?}",
                    (&carried.runs[0].rounds[0].on, &carried.runs[0].rounds[0].level)
                )
            );
            read
        };
        assert_eq!(visited(20), visited(200));
    }

    // The waits of a work's runs for a runner are each job's once: a run the check read under two rounds counts once, a
    // run made afresh counts again, and each is placed at the time it was read at. Fails where each reading counts its
    // jobs.
    #[test]
    fn a_run_read_under_two_rounds_of_the_check_waited_once() {
        use work::timed::{Job, Reading, Source, Timed};
        let mut work = Work::default();
        for (from, at) in [(1, 1_000), (5, 2_000), (9, 3_000)] {
            work.moments.push(work::Moment {
                from: decide::Seq(from),
                at: Time(at),
                launch: None,
                applied: None,
            });
        }
        let read = |place: u64, asking: &str, number: u64, queued: u64| Timed {
            at: decide::Seq(place),
            reading: Reading {
                asking: asking.to_string(),
                source: Source::Full,
                commit: "c".to_string(),
                workflow: "gate.yml".to_string(),
                again: 0,
                slice: 0,
                measure: String::new(),
                base: None,
                steps: Vec::new(),
                run: Some(number),
                picked: None,
                jobs: vec![Job {
                    name: "gate".to_string(),
                    millis: Some(5),
                    queued_millis: Some(queued),
                    passed: Some(true),
                    named_check: false,
                    machine: None,
                    runner: None,
                    created_at: Some(number),
                    failed_step: None,
                    cut_off: false,
                    stopped_step: None,
                }],
                tests: Vec::new(),
                measured_slice: None,
            },
        };
        work.timed = vec![
            read(2, "run/1/round/1", 10, 4_000),
            read(6, "run/1/round/2", 10, 4_000),
            read(10, "run/1/round/3", 50, 7_000),
        ]
        .into();
        assert_eq!(
            queued_in(&work, &work.timed, &mut BTreeSet::new()),
            [(1_000, 4_000), (3_000, 7_000)]
        );
        // Read again from the part before, the readings added after the first are counted against the runs it counted.
        let mut counted = BTreeSet::new();
        let first = queued_in(&work, &work.timed[..1], &mut counted);
        let rest = queued_in(&work, &work.timed[1..], &mut counted);
        assert_eq!((first, rest), (vec![(1_000, 4_000)], vec![(3_000, 7_000)]));
    }

    /// The work, with a process left behind by this, kept at the place 2 which a moment covers, and one that covers none
    /// where `timed` says so.
    fn left_by(of: work::Left, timed: bool) -> Work {
        let mut work = Work::default();
        if timed {
            work.moments.push(work::Moment {
                from: decide::Seq(1),
                at: Time(1_000),
                launch: None,
                applied: None,
            });
        }
        work.left_behind.push(work::LeftBehind {
            at: decide::Seq(2),
            of,
            processes: 1,
        });
        work
    }

    /// What the work's part of the System view says of the process the work's records name as left behind by this.
    fn said_of(of: work::Left, timed: bool) -> Result<Vec<(u64, LeftOf, usize)>, Broken> {
        let installed = flow();
        let on = driver::On::NotKept { end: End::Merged };
        let work = left_by(of, timed);
        let stored = Stored::new(&installed.name);
        let kept = stored.kept(&installed, &on, &work);
        left_behind_of(kept, &tally_of(kept))
    }

    // A process left behind by a run, a try or a call the work does not hold, or kept at no time, is a record the part
    // of the view cannot be made from: it is Broken and says which, where it was dropped from the view with the rest
    // shown. Fails where such a process is left out. Milliseconds.
    #[test]
    fn a_process_left_behind_by_what_the_work_does_not_hold_breaks_its_part_of_the_view_and_says_which() {
        let run = RunId(9);
        for of in [
            work::Left::Try {
                run,
                round: 1,
                attempt: 1,
            },
            work::Left::Act { run, round: 1 },
            work::Left::Fork { run, round: 1 },
        ] {
            let broken = said_of(of, true).expect_err("the part is broken");
            assert_eq!(
                broken.0,
                "the process left behind at place 2 was left by run 9, which the work does not hold"
            );
        }
        let broken = said_of(work::Left::Call { call: HaltId(5) }, true).expect_err("the part is broken");
        assert_eq!(
            broken.0,
            "the process left behind at place 2 was left by call 5, which the work does not hold"
        );
        let ping = work::Left::Ping {
            line: "engineer".to_string(),
            session: 0,
        };
        let broken = said_of(ping.clone(), false).expect_err("the part is broken");
        assert_eq!(broken.0, "the process left behind at place 2 was kept at no time");
        // A process of a line's session needs no run, and is given as it was kept.
        assert_eq!(
            said_of(ping, true).expect("the part is made"),
            vec![(
                1_000,
                LeftOf::Ping {
                    line: "engineer".to_string(),
                    session: 0
                },
                1
            )]
        );
    }

    // The tests a budget kept from their end, kept at no time, break the work's part of the view and say so, where the
    // call was left out of it; kept at a time, they are counted by how they were kept. Fails where the call is left out.
    // Milliseconds.
    #[test]
    fn tests_kept_from_their_end_at_no_time_break_the_part_of_the_view_and_say_so() {
        let installed = flow();
        let on = driver::On::NotKept { end: End::Merged };
        let stored = Stored::new(&installed.name);
        let short = |how| work::ShortOfTime {
            at: decide::Seq(2),
            call: HaltId(1),
            budget: 60,
            tests: vec![work::Short {
                name: "a".to_string(),
                how,
                millis: None,
            }],
        };
        let mut work = Work::default();
        work.short_of_time.push(short(work::ShortHow::Stopped));
        let broken = short_of_time_of(stored.kept(&installed, &on, &work)).expect_err("the part is broken");
        assert_eq!(
            broken.0,
            "the tests kept from their end at place 2 were kept at no time"
        );
        work.moments.push(work::Moment {
            from: decide::Seq(1),
            at: Time(1_000),
            launch: None,
            applied: None,
        });
        assert_eq!(
            short_of_time_of(stored.kept(&installed, &on, &work)).expect("the part is made"),
            vec![(1_000, [1, 0, 0])]
        );
    }

    fn stretch(from: u64, until: u64, went: work::Went) -> work::Stretch {
        work::Stretch {
            from: Time(from),
            until: Time(until),
            went,
        }
    }

    // What a work stopped for is what it kept as it ended: each stretch it waited in, the stretches of one cause that
    // follow one another one stop, a pause and a stop of the engine both a pause, an empty stretch none, and what ran
    // no stop. What was kept before a wait for a slot was told apart holds such waits in its `Other`, which are then a
    // cause of their own, never a slot's; where it tells them apart, `Other` is no cause the view counts. A work on no
    // version kept that kept nothing is not known. Milliseconds.
    #[test]
    fn what_a_work_stopped_for_is_what_it_kept_by_cause_with_the_stretches_of_one_cause_made_one_stop() {
        use work::Went;
        let stretches = vec![
            stretch(0, 1_000, Went::Model),
            stretch(1_000, 2_000, Went::Owner),
            stretch(2_000, 3_000, Went::Owner),
            stretch(3_000, 4_000, Went::Tools),
            stretch(4_000, 4_500, Went::Slot),
            stretch(5_000, 6_000, Went::Stopping),
            stretch(6_000, 7_000, Went::Paused),
            stretch(8_000, 9_000, Went::Other),
            stretch(9_000, 9_000, Went::Turn),
            stretch(10_000, 11_000, Went::Items),
        ];
        let installed = flow();
        let none = driver::On::NotKept { end: End::Merged };
        let stored = Stored::new(&installed.name);
        let held = driver::HeldAll::default();
        let paused = Cause::Wait(WaitReason::Paused);
        let items = Cause::Wait(WaitReason::Items);
        for separated in [true, false] {
            let mut work = Work::default();
            work.kept_time.push(work::KeptTime {
                at: decide::Seq(9),
                stretches: stretches.clone(),
                turn: None,
                separated,
            });
            let kept = stored.kept(&installed, &none, &work);
            let (stops, _, live, _) = stops_of(
                kept,
                &tally_of(kept),
                &Holding::copied(&held),
                false,
                Time(20_000),
                None,
                &mut Default::default(),
            );
            let mut expected = vec![
                stop(1_000, 3_000, OWNER, false),
                stop(4_000, 4_500, SLOT, false),
                stop(5_000, 7_000, paused, false),
                stop(10_000, 11_000, items, false),
            ];
            if !separated {
                expected.insert(3, stop(8_000, 9_000, Cause::Unseparated, false));
            }
            assert_eq!(stops, Some(expected), "separated: {separated}");
            assert!(!live, "what was kept is not worked out again");
        }
        let work = Work::default();
        let kept = stored.kept(&installed, &none, &work);
        let (stops, _, live, _) = stops_of(
            kept,
            &tally_of(kept),
            &Holding::copied(&held),
            false,
            Time(20_000),
            None,
            &mut Default::default(),
        );
        assert_eq!((stops, live), (None, false), "a work that kept nothing, on no version");
    }

    // Adjacent outside waits of different causes are separate stops, including a wait that is still going on.
    #[test]
    fn the_system_counts_each_outside_wait_by_its_own_cause() {
        use work::Went;

        let stretches = [
            stretch(0, 1_000, Went::UsageLimit),
            stretch(1_000, 3_000, Went::Offline),
            stretch(3_000, 6_000, Went::Unavailable),
            stretch(6_000, 10_000, Went::HostLimit),
            stretch(10_000, 15_000, Went::HostFault),
            stretch(15_000, 21_000, Went::NoRunner),
        ];
        let stops = stops_in(Vec::new(), &stretches, true, Some((Time(21_000), Went::NoRunner)));
        let shown: Vec<_> = stops
            .iter()
            .map(|stop| {
                let Cause::Wait(reason) = stop.cause else {
                    panic!("outside wait counted as unseparated: {stop:?}");
                };
                (serde_json::to_value(reason).unwrap(), stop.until - stop.from, stop.open)
            })
            .collect();
        assert_eq!(
            shown,
            [
                (serde_json::json!("usageLimit"), 1_000, false),
                (serde_json::json!("offline"), 2_000, false),
                (serde_json::json!("unavailable"), 3_000, false),
                (serde_json::json!("hostLimit"), 4_000, false),
                (serde_json::json!("hostFault"), 5_000, false),
                (serde_json::json!("noRunner"), 6_000, true),
            ]
        );
    }

    #[test]
    fn kept_limits_without_an_account_are_counted_as_unknown() {
        let stretches = serde_json::from_value::<Vec<work::Stretch>>(serde_json::json!([
            { "from": 1000, "until": 2000, "went": "usage_limit" }
        ]))
        .expect("the older kept stretch can be read");
        let stops = stops_in(Vec::new(), &stretches, true, None);
        assert_eq!(stops.len(), 1);
        assert_eq!(
            (stops[0].cause, stops[0].from, stops[0].until),
            (Cause::Unseparated, 1000, 2000)
        );
    }

    // A work's time begins where it first came to run, and the stops are counted from the same stretches: the time its
    // item stood outside the running scope before is no stop, and what it waited for between that and its first round
    // is one. The item stood outside the scope from the start, a request was written at 1000, the item came to run at
    // 3000, the work's first round began at 9000 and failed at 12_000; with nothing in the way, it waited for a slot
    // from 3000 to 9000. Milliseconds. Fails where the stops begin at the first round, or the time outside the scope
    // before the work first came to run is counted.
    #[test]
    fn a_wait_before_the_first_round_is_a_stop_from_the_time_the_work_first_came_to_run() {
        use engine::{Event, Gate};
        let flow = scoped_flow();
        let mut work = Work::default();
        let free = decide::Room::FREE;
        let out = running_written(driver::OUT);
        engine::handle_held(&flow, &mut work, Time(0).into(), out, free, Gate::Open)
            .expect("the item is out of the scope");
        let wrote = Event::Wrote {
            block: "request".into(),
            by: decide::Outsider::Person,
            content: "Greet.".to_string(),
            matters: true,
            value: None,
        };
        engine::handle_held(&flow, &mut work, Time(1000).into(), wrote, free, Gate::Open)
            .expect("the request is taken");
        let runs = running_written(driver::RUNNING_NOW);
        engine::handle_held(&flow, &mut work, Time(3000).into(), runs, free, Gate::Agents)
            .expect("the item comes to run");
        let effects = engine::handle_held(&flow, &mut work, Time(9000).into(), Event::Look, free, Gate::Open)
            .expect("it is looked at");
        let run = effects
            .iter()
            .find_map(|effect| match effect {
                engine::Effect::Round { run, .. } => Some(*run),
                _ => None,
            })
            .expect("the writer's round begins");
        let failed = Event::Failed {
            run,
            why: "it broke".to_string(),
            failure: decide::run::Failure::Other,
            resets: None,
            hindrance: None,
            spent: work::Spent::NOTHING,
            stopped_after_ms: None,
        };
        engine::handle(&flow, &mut work, Time(12_000).into(), failed).expect("the round fails");
        let held = driver::HeldAll::default();
        let stored = Stored::new(&flow.name);
        let on = driver::On::installed_flow(&flow);
        let kept = stored.kept(&flow, &on, &work);
        let (stops, _, live, _) = stops_of(
            kept,
            &tally_of(kept),
            &Holding::copied(&held),
            false,
            Time(13_000),
            None,
            &mut Default::default(),
        );
        assert_eq!(stops, Some(vec![stop(3_000, 9_000, SLOT, false)]));
        assert!(live);
    }

    /// Nothing holding every work at once.
    fn nothing_held() -> driver::HeldAll {
        driver::HeldAll::default()
    }

    /// The part of the work on the flow installed, with what holds every work at once now (`held`) and as the part
    /// `before` was read (`held_before`), at `now`, as a work going on.
    fn live_part(
        installed: &flow::Compiled,
        work: &Work,
        held: &driver::HeldAll,
        held_before: &driver::HeldAll,
        now: u64,
        before: Option<Part>,
    ) -> Part {
        let stored = Stored::new(&installed.name);
        let on = driver::On::installed_flow(installed);
        let kept = stored.kept(installed, &on, work);
        let changed = held.changed_from(held_before);
        Part::worked_out(
            kept,
            &tally_of(kept),
            None,
            &Holding::copied(held),
            Some(&changed),
            Time(now),
            before,
        )
        .expect("the part is worked out")
    }

    // The stops of a work going on, carried on from the part before at each step, are the stops worked out whole at
    // every step of a work whose first round fails and waits on the owner, whom the owner lets on to wait for a slot,
    // whose item leaves the running scope and comes back inside that wait, that runs a round which fails and waits on
    // the owner as writes come, and is let on again; while what holds every work changes between its records: a stop
    // of the engine set and lifted, the agents' service held and let go, the retired pause of everything long before
    // the latest moment, and another work's turn. Each part is read between two records. Most steps read the stops
    // again from a time; the retired pause, set long before, has them read whole.
    // Fails where the stops before the time they are read again from are not those the whole reading gives, where a
    // stop that crosses that time is not one, or where a change of what holds every work is read from too late.
    #[test]
    fn the_stops_carried_on_from_the_part_before_are_the_stops_worked_out_whole_at_every_step() {
        use driver::{OutsideSpan, Service, Span, StopSpan};
        use engine::{Effect, Event, Gate};
        let flow = scoped_flow();
        let wrote = || Event::Wrote {
            block: "request".into(),
            by: decide::Outsider::Person,
            content: "Greet.".to_string(),
            matters: true,
            value: None,
        };
        // Each step: its time, and what happens then, with the gate of the agents' slots; `None` is the round's failure.
        let steps: Vec<(u64, Option<Event>, Gate)> = vec![
            (0, Some(wrote()), Gate::Open),
            (1_000, None, Gate::Open),
            (1_500, Some(wrote()), Gate::Open),
            (3_000, Some(Event::Resumed), Gate::Agents),
            (3_500, Some(wrote()), Gate::Agents),
            (4_000, Some(running_written(driver::OUT)), Gate::Agents),
            (4_500, Some(running_written(driver::RUNNING_NOW)), Gate::Agents),
            (5_000, Some(wrote()), Gate::Agents),
            (5_500, Some(wrote()), Gate::Agents),
            (6_000, Some(Event::Look), Gate::Open),
            (7_000, None, Gate::Open),
            (7_500, Some(wrote()), Gate::Open),
            (8_000, Some(wrote()), Gate::Open),
            (8_500, Some(wrote()), Gate::Open),
            (9_000, Some(Event::Resumed), Gate::Open),
            (9_500, Some(wrote()), Gate::Open),
        ];
        // What holds every work as the part after each step is read.
        let held_at = |step: usize| {
            let mut held = nothing_held();
            if step >= 7 {
                held.stops.push(StopSpan {
                    from: Time(5_200),
                    until: (step >= 8).then_some(Time(5_800)),
                });
            }
            if step >= 11 {
                held.outside.push(OutsideSpan {
                    service: Service::Agents,
                    account: None,
                    from: Time(7_200),
                    until: (step >= 12).then_some(Time(7_900)),
                    failures: vec![driver::OutsideFailure {
                        time: Time(7_200),
                        failure: decide::run::Failure::UsageLimit,
                        why: String::new(),
                        tried: Time(7_200),
                    }],
                });
            }
            if step >= 13 {
                held.retired.push(Span {
                    from: Time(3_800),
                    until: Some(Time(4_200)),
                });
            }
            if step >= 15 {
                let span = work::TurnSpan {
                    from: Time(9_200),
                    until: Some(Time(9_400)),
                    stand: work::Stand::Holds,
                    first: false,
                    leads_since: None,
                };
                held.turns.push((None, store::WorkNumber(9), vec![span]));
            }
            held
        };
        let mut work = Work::default();
        let mut run = None;
        let mut before: Option<Part> = None;
        let (mut again, mut whole_again) = (0, 0);
        for (step, (at, event, gate)) in steps.into_iter().enumerate() {
            let event = event.unwrap_or_else(|| Event::Failed {
                run: run.expect("a round under way"),
                why: "it broke".to_string(),
                failure: decide::run::Failure::Other,
                resets: None,
                hindrance: None,
                spent: work::Spent::NOTHING,
                stopped_after_ms: None,
            });
            let effects = engine::handle_held(&flow, &mut work, Time(at).into(), event, decide::Room::FREE, gate)
                .expect("it is taken");
            if let Some(began) = effects.iter().find_map(|effect| match effect {
                Effect::Round { run, .. } => Some(*run),
                _ => None,
            }) {
                run = Some(began);
            }
            let now = at + 300;
            let (held, held_before) = (held_at(step), held_at(step.saturating_sub(1)));
            let whole = live_part(&flow, &work, &held, &held, now, None);
            // Whether the stops are read again from a time, or whole.
            let mut probe = before.clone();
            let changed = held.changed_from(&held_before);
            match (probe.as_mut()).and_then(|part| Carry::of(part, &changed)?.again_from(None)) {
                Some(_) => again += 1,
                None => whole_again += usize::from(before.is_some()),
            }
            let carried = live_part(&flow, &work, &held, &held_before, now, before.take());
            assert_eq!(carried.stops, whole.stops, "after step {step}");
            assert_eq!(carried.stops_reach, whole.stops_reach, "after step {step}");
            // The cuts carried on are those of the whole reading: after the write at 8,000 the run of waits from the
            // failure at 7,000 crosses the latest moment the part before read, and is read again from 7,000, where the
            // whole reading's cuts begin too, not from 8,000.
            assert_eq!(carried.cuts, whole.cuts, "after step {step}");
            assert!(carried.live, "after step {step}");
            before = Some(carried);
        }
        let stops = before.and_then(|part| part.stops).expect("stops");
        let causes: BTreeSet<Cause> = stops.iter().map(|stop| stop.cause).collect();
        assert!(causes.len() >= 3, "the work waited in several ways: {stops:?}");
        assert!(again >= 10, "{again} steps read the stops again from a time");
        assert!(
            whole_again >= 1,
            "the retired pause set long before has the stops read whole"
        );
    }

    /// The plain writer's work of three runs ([`long_work`]), then paused by its owner, and the request written every
    /// four hours for `days` days while it stands paused: a long last wait of many moments.
    fn paused_while_writes_come(days: u64) -> Built {
        let mut built = long_work(3);
        let at = built.next();
        built.work.records.push_pauses(decide::Pause {
            paused: true,
            at,
            by: decide::Pauser::Person,
            why: None,
            waits_for: Vec::new(),
            batch: None,
            waits_on_owner: false,
        });
        let from = 1_000 * built.place;
        for k in 1..=days * 6 {
            write_at(&mut built, from + k * 4 * 3_600_000);
        }
        built
    }

    /// The owner writes the request at this time, a moment of its own.
    fn write_at(built: &mut Built, time: u64) {
        built.place += 1;
        let at = decide::Seq(built.place);
        built.work.moments.push(work::Moment {
            from: at,
            at: Time(time),
            launch: None,
            applied: None,
        });
        built.work.records.push_written(decide::Written {
            block: "request".into(),
            by: decide::Outsider::Person,
            matters: true,
            value: None,
            empty: false,
            said_to: None,
            exchange: None,
            at,
        });
    }

    // One more write to a work paused while writes come, its part carried on from the part before, visits as many
    // moments and stretches of a wait of a year as of a wait of a week: the stops are read again from the start of the
    // run of waits the latest moment of the part before falls in, the pause, which is one run, looked at at its ends,
    // and the stops before it are kept. Fails where the stops are read from the work's first time, or a run of waits is
    // read a time for each moment.
    #[test]
    fn one_more_write_to_a_long_pause_reads_as_much_of_a_year_as_of_a_week() {
        let installed = flow();
        let held = nothing_held();
        let visited = |days: u64| {
            let mut built = paused_while_writes_come(days);
            // default: the work has moments.
            let last = built.work.moments.last().map_or(0, |moment| moment.at.0);
            let before = live_part(&installed, &built.work, &held, &held, last + 1_000, None);
            write_at(&mut built, last + 3_600_000);
            let now = last + 3_600_000 + 1_000;
            let (since, detail) = (
                driver::time::since_read(),
                crate::works::DETAIL_READ.with(std::cell::Cell::get),
            );
            let carried = live_part(&installed, &built.work, &held, &held, now, Some(before));
            let read = (
                driver::time::since_read() - since,
                crate::works::DETAIL_READ.with(std::cell::Cell::get) - detail,
            );
            let whole = live_part(&installed, &built.work, &held, &held, now, None);
            assert_eq!(carried.stops, whole.stops, "{days} days");
            let paused = (carried.stops.as_ref())
                .and_then(|stops| stops.last())
                .map(|stop| stop.cause);
            assert_eq!(paused, Some(Cause::Wait(WaitReason::Paused)), "{days} days");
            read
        };
        assert_eq!(visited(7), visited(365));
    }

    /// A run of a cell with these rounds and tool calls, each from a time to its end, as the page reads one.
    fn run_of(cell: &str, rounds: &[(u64, Option<u64>)], calls: &[(u64, Option<u64>)]) -> Run {
        let rounds: Vec<_> = (rounds.iter().enumerate())
            .map(|(i, (began, ended))| {
                serde_json::json!({
                    "number": i + 1, "began": began, "ended": ended, "given": { "kind": "task" },
                    "compactions": 0, "tries": [],
                })
            })
            .collect();
        let calls: Vec<_> = (calls.iter().enumerate())
            .map(|(i, (made, done))| {
                serde_json::json!({
                    "halt": i + 1, "what": { "kind": "tool", "name": "ci", "input": "" }, "made": made, "done": done,
                })
            })
            .collect();
        serde_json::from_value(serde_json::json!({
            "run": 1, "cell": cell, "at": 1, "time": 0, "because": [], "basis": [], "rounds": rounds, "halts": calls,
            "end": null, "spent": serde_json::to_value(Spent::default()).expect("nothing spent is said"),
        }))
        .expect("a run is read")
    }

    // A round holds a slot where the version its work is on says its cell is an agent's, whichever flow is installed
    // now, and a round or a call of a tool is running whichever its cell is. The cell `old` is an agent's in the
    // version the work is on and in none installed; `merge` is an act in both. Read by the version installed, `old`
    // would take no slot; a work on none kept has no outline to read, so it is none, not nothing.
    #[test]
    fn a_work_held_a_slot_in_the_rounds_of_the_cells_its_own_version_says_an_agent_runs() {
        let installed = flow();
        let mut outline = flow::Outline::of(&installed);
        let merge = (outline.cells.iter_mut())
            .find(|c| c.id.as_str() == "merge")
            .expect("the merge");
        merge.agent = false;
        let mut old = merge.clone();
        old.id = CellId::from("old");
        old.agent = true;
        outline.cells.push(old);
        let runs = [
            run_of(
                "old",
                &[(1_000, Some(5_000)), (4_000, Some(9_000))],
                &[(9_000, Some(12_000))],
            ),
            run_of("merge", &[(2_000, Some(3_000))], &[]),
            run_of("old", &[(20_000, None)], &[]),
        ];
        let work = Work::default();
        let stored = Stored::new(&installed.name);
        let on = earlier(outline);
        assert_eq!(
            held_slots(stored.kept(&installed, &on, &work), &runs).expect("the stretches are read"),
            (
                Some(vec![(1_000, Some(9_000)), (20_000, None)]),
                Some(vec![(1_000, Some(12_000)), (20_000, None)])
            )
        );
        let now = driver::On::installed_flow(&installed);
        assert_eq!(
            held_slots(stored.kept(&installed, &now, &work), &runs).expect("the stretches are read"),
            (Some(Vec::new()), Some(vec![(1_000, Some(12_000)), (20_000, None)])),
            "read by the version installed, where `old` is no cell"
        );
        let none = driver::On::NotKept { end: End::Merged };
        assert_eq!(
            held_slots(stored.kept(&installed, &none, &work), &runs).expect("the stretches are read"),
            (None, None)
        );
    }

    // A slot the driver gave a work is held from the give to the take-back after it, and on where none came after;
    // before the first give or take-back the work's records keep, a round of an agent's cell under way held one, and
    // after it no round does. Read from a time on, only the stretches that reach it are given. Fails where a round
    // after the first give counts as a slot held, a round before it does not, a slot given is not held from its give to
    // its take-back, or one still given has an end.
    #[test]
    fn a_slot_is_held_from_its_give_to_its_take_back_and_a_round_before_the_first_held_one() {
        let installed = flow();
        let mut built = Built::default();
        let mut give = |holds: bool| {
            let at = built.next();
            built.work.records.push_slot_holds(decide::SlotHold { at, holds });
            built.now()
        };
        let (first, back, again) = (give(true), give(false), give(true));
        let work = built.work;
        let stored = Stored::new(&installed.name);
        let on = driver::On::installed_flow(&installed);
        let kept = stored.kept(&installed, &on, &work);
        let agents = vec![(500, Some(700)), (1_500, Some(2_500)), (4_000, None)];
        assert_eq!(
            slot_stretches(kept, agents, 0).expect("the stretches are read"),
            vec![(500, Some(700)), (first, Some(back)), (again, None)]
        );
        assert_eq!(
            slot_stretches(kept, Vec::new(), back + 1).expect("the stretches are read"),
            vec![(again, None)],
            "read from a time on"
        );
    }

    /// Of a list a span reads from `read`, its last so many entries, `first` being where they begin: every entry before
    /// them ends before `from`, and, where the list is kept in the order of those ends (`sorted`), every one of them ends
    /// at or after it.
    fn holds_from<T: std::fmt::Debug>(list: &[T], read: usize, from: u64, end: impl Fn(&T) -> u64, sorted: bool) {
        let first = list.len() - read;
        assert!(
            list[..first].iter().all(|entry| end(entry) < from),
            "an entry not read reaches {from}: {list:?}"
        );
        if sorted {
            assert!(
                list[first..].iter().all(|entry| end(entry) >= from),
                "an entry read ends before {from}: {list:?}"
            );
        }
    }

    /// Holds what a span of the part from `from` on reads to what it can show: each list's entries from where the span
    /// reads them, and its calls and rounds, those that ended or had their result at or after `from` and those that
    /// have not yet.
    fn read_from(part: &Part, from: u64) {
        let in_span = part.in_span(Some(from));
        holds_from(&part.beside, in_span.beside.len(), from, |e| e.0, true);
        holds_from(&part.left_behind, in_span.left_behind.len(), from, |e| e.0, true);
        holds_from(&part.short_of_time, in_span.short_of_time.len(), from, |e| e.0, true);
        holds_from(&part.ci, part.ci_from(from).len(), from, |e| e.1, true);
        holds_from(&part.queued, part.queued_from(from).len(), from, |e| e.0, true);
        let open = |end: &Option<u64>| end.unwrap_or(u64::MAX);
        let (taking, running) = (
            part.taking.as_deref().unwrap_or(&[]),
            part.running.as_deref().unwrap_or(&[]),
        );
        holds_from(taking, part.taking_from(Some(from)).len(), from, |e| open(&e.1), false);
        holds_from(
            running,
            part.running_from(Some(from)).len(),
            from,
            |e| open(&e.1),
            false,
        );
        let mut shown: Vec<(usize, Of)> = Vec::new();
        for (at, run) in part.runs.iter().enumerate() {
            for (k, call) in run.calls.iter().enumerate() {
                if call.done.is_none_or(|done| done >= from) {
                    shown.push((at, Of::Call(k)));
                }
            }
            for (k, round) in run.rounds.iter().enumerate() {
                if round.ended.is_none_or(|ended| ended >= from) {
                    shown.push((at, Of::Round(k)));
                }
            }
        }
        assert_eq!(in_span.runs, shown, "the calls and rounds read from {from}");
    }

    /// Every time of the part's lists, and the times on either side of each, at which a span may begin.
    fn times_of(part: &Part) -> BTreeSet<u64> {
        let mut times: BTreeSet<u64> = BTreeSet::from([0, u64::MAX]);
        let spans = (part.taking.iter().flatten()).chain(part.running.iter().flatten());
        let ends = (part.beside.iter().map(|e| e.0))
            .chain(part.left_behind.iter().map(|e| e.0))
            .chain(part.short_of_time.iter().map(|e| e.0))
            .chain(part.ci.iter().flat_map(|e| [e.0, e.1]))
            .chain(part.queued.iter().map(|e| e.0))
            .chain(spans.flat_map(|e| [Some(e.0), e.1]).flatten())
            .chain(
                (part.runs.iter())
                    .flat_map(|run| run.calls.iter().flat_map(|call| [Some(call.made), call.done]))
                    .flatten(),
            )
            .chain(
                (part.runs.iter())
                    .flat_map(|run| run.rounds.iter().flat_map(|round| [Some(round.began), round.ended]))
                    .flatten(),
            );
        for at in ends {
            times.extend([at.saturating_sub(1), at, at.saturating_add(1)]);
        }
        times
    }

    // A part read for a span from any time on reads every entry the span can show and, of the lists kept in the order
    // of their times, no other, at every step of a work whose clock steps back 20 s midway, so that the moments after it
    // come earlier than those before; and the part carried on is the part worked out whole. The lists: the calls beside
    // its rounds, what was left behind, the calls short of time, the waits for the CI and its jobs, its calls and
    // rounds, and the stretches it held a slot and ran in. Fails where a list halved by time loses an entry the span can
    // show, as one kept in the order of its places does once the clock steps back.
    #[test]
    fn a_part_read_from_any_time_reads_what_the_span_can_show_though_the_clock_steps_back() {
        let writer = PlainWriter::new();
        let mut built = Built::default();
        let mut before: Option<Part> = None;
        let steps = build_steps();
        for (n, step) in steps.iter().enumerate() {
            if n == steps.len() / 2 {
                built.step_back(20_000);
            }
            step(&mut built);
            let now = built.now() + 500;
            let carried = writer.part_at(&built.work, None, now, before.take());
            assert_eq!(
                compared(&carried),
                compared(&writer.part_at(&built.work, None, now, None)),
                "after step {n}"
            );
            for from in times_of(&carried) {
                read_from(&carried, from);
            }
            before = Some(carried);
        }
        let part = before.expect("a part was worked out");
        assert!(
            (part.beside.windows(2)).all(|pair| pair[0].0 <= pair[1].0),
            "the calls beside the rounds are in the order of their times, not of their places"
        );
    }

    // A part of a long work read for a span from its latest three runs on reads as many entries with 200 runs before
    // them as with 20, the clock having stepped back 5 s among the earlier runs: of each list, the stops the work kept
    // among them, those of the latest runs alone. Fails where a list is read whole, from its first entry, or from where
    // the clock stepped back.
    #[test]
    fn a_part_read_for_a_span_of_its_latest_runs_reads_as_much_of_a_long_work_as_of_a_short_one() {
        let writer = PlainWriter::new();
        let read = |runs: u64| -> usize {
            let mut built = Built::default();
            // Before each run the work waited 400 ms for the owner, as it kept its time.
            let mut waited = Vec::new();
            let mut run_after_a_wait = |built: &mut Built, run: u64| {
                let at = built.now();
                waited.push(stretch(at, at + 400, work::Went::Owner));
                long_run(built, run);
            };
            for run in 1..=runs {
                if run == runs / 2 {
                    built.step_back(5_000);
                }
                run_after_a_wait(&mut built, run);
            }
            let from = built.now() + 1;
            for run in runs + 1..=runs + 3 {
                run_after_a_wait(&mut built, run);
            }
            let at = built.next();
            built.work.kept_time.push(work::KeptTime {
                at,
                stretches: waited,
                turn: None,
                separated: true,
            });
            let part = writer.part_at(&built.work, None, built.now() + 500, None);
            let before = crate::works::DETAIL_READ.with(std::cell::Cell::get);
            let in_span = part.in_span(Some(from));
            let (ci, queued) = (part.ci_from(from).len(), part.queued_from(from).len());
            let (taking, running) = (part.taking_from(Some(from)).len(), part.running_from(Some(from)).len());
            let stops = part.stops_from(Some(from)).len();
            let read = crate::works::DETAIL_READ.with(std::cell::Cell::get) - before;
            assert_eq!(in_span.runs.len(), 6, "the latest three runs' rounds and calls");
            // Three keep-warm pings and the fork of the middle run's round; a wait for the CI and a job of it for each call.
            assert_eq!((in_span.beside.len(), ci, queued), (4, 3, 3));
            assert!(taking > 0 && running > 0, "the latest runs held a slot and ran");
            assert_eq!(
                stops, 3,
                "the waits before the latest three runs, of the stops the work kept"
            );
            read
        };
        assert_eq!(read(20), read(200));
    }

    // A part of a work that ended holds nothing after its latest time, so that a span that begins after it reads
    // nothing of it, at every step of the work merged then or cancelled then, by turns, the clock stepping back midway;
    // and the part of a work going on reaches every span. Fails where a part's latest time is earlier than something a span can
    // show of it, so that a read that visits no part ending before its span would leave that out.
    #[test]
    fn a_part_of_a_work_that_ended_shows_nothing_of_a_span_after_its_latest_time() {
        let writer = PlainWriter::new();
        let mut built = Built::default();
        let steps = build_steps();
        let mut ended = 0;
        for (n, step) in steps.iter().enumerate() {
            if n == steps.len() / 2 {
                built.step_back(20_000);
            }
            step(&mut built);
            let now = built.now() + 500;
            if n + 1 == steps.len() {
                assert_eq!(
                    writer.part_at(&built.work, None, now, None).latest,
                    u64::MAX,
                    "a work going on reaches every span"
                );
            }
            // The work merged then at the even steps, cancelled then at the odd ones.
            let how = if n % 2 == 0 {
                Ending::Merged(now)
            } else {
                Ending::Cancelled(now)
            };
            let part = writer.part_at(&built.work, Some(how), now, None);
            // A part with a round under way, or a call with no result not withdrawn, reaches every span however its
            // work ended.
            if part.latest < u64::MAX {
                ended += 1;
            }
            let mut froms = times_of(&part);
            froms.extend([part.latest, part.latest.saturating_add(1)]);
            for from in froms.into_iter().filter(|from| *from > part.latest) {
                let in_span = part.in_span(Some(from));
                assert!(
                    in_span.beside.is_empty()
                        && in_span.left_behind.is_empty()
                        && in_span.short_of_time.is_empty()
                        && in_span.runs.is_empty(),
                    "after step {n}, the part shows something of a span from {from}"
                );
                assert!(
                    part.stops_from(Some(from)).is_empty()
                        && part.taking_from(Some(from)).is_empty()
                        && part.running_from(Some(from)).is_empty()
                        && part.ci_from(from).is_empty()
                        && part.queued_from(from).is_empty(),
                    "after step {n}, the part's waits reach a span from {from}"
                );
                assert!(part.added < from && part.work_added < from, "after step {n}");
            }
        }
        assert!(ended > 5, "{ended} parts of the work ended had nothing under way");
    }

    /// The parts of works numbered from one, each that of a work that ended at the time given, or of one going on where
    /// none is, kept as a read of the System view keeps them.
    fn parts_of(ends: &[Option<u64>]) -> Parts {
        let mut parts = Parts::default();
        let mut kept = BTreeMap::new();
        for (n, end) in ends.iter().enumerate() {
            let mut part = crate::system::fixtures::part(Some(Vec::new()), Some(Vec::new()), Some(Vec::new()));
            part.ending = end.map(|at| Ended::Cancelled { at, why: None });
            part.latest = latest_of(&part);
            parts.keep(&mut kept, WorkNumber(n as u64 + 1), (0, 0), Arc::new(part));
        }
        parts.kept = kept;
        parts
    }

    // A read of the System view visits, of the works' parts, those that reach its span and every work going on: of
    // works that ended at 10, 20 and 30 s and two going on, a span from 20 s visits the second and the third with the
    // two going on, in the order of their numbers; a span with no start visits every one. And it visits as many parts
    // with a thousand works ended before the span as with ten. Fails where a read visits a part that ends before its
    // span, or leaves out one that reaches it.
    #[test]
    fn a_read_visits_the_parts_that_reach_its_span_and_every_work_going_on() {
        let parts = parts_of(&[Some(10_000), None, Some(20_000), Some(30_000), None]);
        let numbers = |works: Vec<WorkNumber>| works.into_iter().map(|work| work.0).collect::<Vec<u64>>();
        assert_eq!(numbers(parts.reaching(Some(20_000))), [2, 3, 4, 5]);
        assert_eq!(numbers(parts.reaching(Some(30_001))), [2, 5]);
        assert_eq!(numbers(parts.reaching(None)), [1, 2, 3, 4, 5]);
        let visited = |old: u64| {
            let mut ends: Vec<Option<u64>> = (0..old).map(|n| Some(1_000 + n)).collect();
            ends.extend([Some(5_000_000), None]);
            let parts = parts_of(&ends);
            let before = crate::works::DETAIL_READ.with(std::cell::Cell::get);
            let reaching = parts.reaching(Some(4_000_000));
            let read = crate::works::DETAIL_READ.with(std::cell::Cell::get) - before;
            assert_eq!(
                reaching.len(),
                2,
                "the work that ended in the span and the one going on"
            );
            read
        };
        assert_eq!(visited(1_000), visited(10));
    }
}
