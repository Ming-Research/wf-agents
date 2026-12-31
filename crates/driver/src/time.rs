//! What a work's time went to, from its first round's begin to the end of its last round or call of a tool: what ran
//! it, a model or the tools, and between, what the work waited for (decision `a-work-keeps-what-its-time-went-to`).
//!
//! What ran is read from the records, with whether each run's cell is an agent's. What a work waited for is read on
//! the flow that decides it, as the records stood then, by the one definition of what waits on the owner
//! ([`crate::owner`]): so it is worked out for a work on the installed version, and kept as such a work ends; a work
//! that ended without keeping it has what ran read from its records alone, and what it waited for is not known.
//!
//! What holds every work at once then is read with it: the retired pause of everything, the stop of the engine, every stretch
//! in which a cause every work shares held the rounds of a service ([`OutsideSpan`]), and, for the turn of the work's
//! project to check and merge, each stretch another work of the project held it. The walk is asked in the room of that
//! moment, so that a wait for the turn is the walk's own, as it was when the work waited. A wait for a slot is read from
//! the walk too: the scheduler gives a slot to every work that waits for one while any is free (module `driver`), so a
//! work the walk would run, where nothing holds every work and no round of it began, waited for the slots. What the
//! engine held a call or an act's round for, until the host could carry it out, is read from the records of the hold
//! ([`held_waits`]). All of it is read from the records alone, so that a restart of the engine changes none of it
//! (principle `state-from-records`).

use std::collections::{BTreeMap, BTreeSet};

use decide::records::Obstacle;
use decide::run::Failure;
use decide::{Decision, HaltId, Holder, Records, Room, RunId, Seq, TurnWait, Waited};
use store::WorkNumber;
use work::{Ask, Back, Halt, Stretch, Time, TurnSpan, Went, Work};

use crate::attention::on_items;
use crate::history::Tally;
use crate::outage::{OutsideFailure, OutsideSpan, Service};
use crate::{Kept, Lent, Span, StopSpan, owner, turn};

/// Each stretch of the work's time that ran, from its begin to its end, one under way to `now`: each round, a model's
/// where `model` says its run is an agent's, else the tools'; and each call of a tool, the tools', from when it was made
/// to when it was done. A round or a call whose times the records do not tell is left out.
pub fn ran(work: &Work, model: &dyn Fn(RunId) -> bool, now: Time) -> Vec<Stretch> {
    let r = &work.records;
    // When what ended at this place ended; now for what has not ended.
    let end_of = |at: Option<decide::Seq>| match at {
        Some(at) => work.time_of(at),
        None => Some(now),
    };
    let mut out = Vec::new();
    let returns = returns_of(r);
    let mut counted: BTreeMap<RunId, usize> = BTreeMap::new();
    for round in &r.rounds {
        let number = counted.entry(round.run).or_default();
        *number += 1;
        let ended = returns.get(&round.run).and_then(|returned| returned.get(*number - 1));
        let (Some(from), Some(until)) = (work.time_of(round.at), end_of(ended.copied())) else {
            continue;
        };
        let went = if model(round.run) { Went::Model } else { Went::Tools };
        out.push(Stretch {
            from,
            until: until.max(from),
            went,
        });
    }
    for called in &r.halted {
        if matches!(work.halts.get(&called.halt), Some(Halt::Asked(Ask::Tool { .. }))) {
            out.extend(call_stretches(work, called.halt, called.at, now));
        }
    }
    out
}

/// The places where each run's rounds returned, in order: the nth round of a run ended at the nth.
fn returns_of(r: &Records) -> BTreeMap<RunId, Vec<Seq>> {
    let mut returns: BTreeMap<RunId, Vec<Seq>> = BTreeMap::new();
    for returned in &r.returned {
        returns.entry(returned.run).or_default().push(returned.at);
    }
    returns
}

/// The stretches of the tools' time of a call of a tool, made at this place: from when it was made to when it was done,
/// one under way to `now`, less each wait the engine made for the host. A call whose times the records do not tell has
/// none.
fn call_stretches(work: &Work, call: HaltId, made: Seq, now: Time) -> Vec<Stretch> {
    let done = work
        .records
        .done
        .iter()
        .find(|done| done.halt == call)
        .map(|done| done.at);
    call_stretches_of(work, made, done, held_of(work, call, now), now)
}

/// The stretches of the tools' time of a call made at this place and done at `done`, one under way to `now`, less these
/// waits the engine made for the host ([`call_stretches`]).
fn call_stretches_of(
    work: &Work,
    made: Seq,
    done: Option<Seq>,
    holds: Vec<(Time, Time, Obstacle)>,
    now: Time,
) -> Vec<Stretch> {
    let end_of = |at: Option<Seq>| match at {
        Some(at) => work.time_of(at),
        None => Some(now),
    };
    let (Some(from), Some(until)) = (work.time_of(made), end_of(done)) else {
        return Vec::new();
    };
    let until = until.max(from);
    // The engine's wait for a call the host could not carry out for now is no time of the tools: nothing runs in
    // it, so it is cut out of the call's stretch and read as a wait like any other ([`held_waits`]).
    let mut cuts: Vec<(Time, Time)> = holds.into_iter().map(|(from, until, _)| (from, until)).collect();
    let tools = |from, until| Stretch {
        from,
        until,
        went: Went::Tools,
    };
    if cuts.is_empty() {
        return vec![tools(from, until)];
    }
    cuts.sort();
    let mut out = Vec::new();
    let mut at = from;
    for (cut_from, cut_until) in cuts {
        if cut_from > at {
            out.push(tools(at, cut_from.min(until)));
        }
        at = at.max(cut_until);
    }
    if at < until {
        out.push(tools(at, until));
    }
    out
}

/// Each wait the engine made for a call of a tool the host could not carry out for now: from when its wait was made to
/// when it had its result, one under way to `now`, with what kept the host from carrying the call out. A hold's wait is
/// a foreign key to the work's calls in the store's schema (`held.wait`), and the store gives no work with an entry no
/// moment covers, so each hold is counted.
fn held_of(work: &Work, call: HaltId, now: Time) -> Vec<(Time, Time, Obstacle)> {
    let r = &work.records;
    let end_of = |at: Option<Seq>| match at {
        Some(at) => work.time_of(at),
        None => Some(now),
    };
    (r.held.iter())
        .filter(|held| held.halt == call)
        .filter_map(|held| {
            let wait = r.halted.iter().find(|c| c.halt == held.wait)?;
            let ended = r.done.iter().find(|d| d.halt == held.wait);
            Some((work.time_of(wait.at)?, end_of(ended.map(|d| d.at))?, held.obstacle))
        })
        .collect()
}

/// Each time the engine held something back for the host, which nothing of the work ran in: from when it made its wait
/// to when the wait had its result, for a call of a tool, and, for a round of an act that the host only kept from
/// running for now, from when the round ended to when the run's next round began, one not yet begun counted to `now`.
/// Each says what kept the host from carrying it out, as the wait's cause ([`went_of_obstacle`]), read from the records
/// of the hold.
pub fn held_waits(work: &Work, now: Time) -> Vec<(Time, Time, Went)> {
    let r = &work.records;
    let mut out: Vec<(Time, Time, Went)> = Vec::new();
    let calls: BTreeSet<HaltId> = r.held.iter().map(|held| held.halt).collect();
    for call in calls {
        out.extend(
            held_of(work, call, now)
                .into_iter()
                .map(|(from, until, obstacle)| (from, until, went_of_obstacle(obstacle))),
        );
    }
    let returns = returns_of(r);
    let mut begun: BTreeMap<RunId, Vec<Seq>> = BTreeMap::new();
    for round in &r.rounds {
        begun.entry(round.run).or_default().push(round.at);
    }
    for ((run, number), back) in &work.back {
        let Back::Failed {
            failure: Failure::Held,
            hindrance: Some(hindrance),
            ..
        } = &**back
        else {
            continue;
        };
        let ended = returns.get(run).and_then(|returned| returned.get(*number - 1));
        let next = begun.get(run).and_then(|begun| begun.get(*number));
        let (Some(from), until) = (
            ended.and_then(|at| work.time_of(*at)),
            // default: a wait with no later entry is still on, so it is counted to now.
            next.map_or(Some(now), |at| work.time_of(*at)),
        ) else {
            continue;
        };
        if let Some(until) = until.filter(|until| *until > from) {
            out.push((from, until, went_of_obstacle(hindrance.obstacle)));
        }
    }
    out.sort();
    out
}

/// Since when no machine has taken what a call or the latest run of the work asks for, tried again and again: from the
/// first of the holds in a row for that cause ([`Obstacle::NoRunner`]). None where nothing of the work waits so.
pub fn no_machine_since(work: &Work) -> Option<Time> {
    let r = &work.records;
    let mut calls: BTreeMap<HaltId, Option<Time>> = BTreeMap::new();
    for held in &r.held {
        if r.done.iter().any(|done| done.halt == held.halt) {
            continue;
        }
        let since = calls.entry(held.halt).or_default();
        *since = match held.obstacle {
            Obstacle::NoRunner => since.or_else(|| work.time_of(held.at)),
            _ => None,
        };
    }
    let round = r.rounds.last().and_then(|last| {
        let ended: Vec<Seq> = (r.returned.iter())
            .filter(|one| one.run == last.run)
            .map(|one| one.at)
            .collect();
        let held = |number: &usize| {
            let back = work.back.get(&(last.run, *number));
            back.is_some_and(
                |back| matches!(&**back, Back::Failed { hindrance: Some(h), .. } if h.obstacle == Obstacle::NoRunner),
            )
        };
        let first = (1..=ended.len()).rev().take_while(held).last()?;
        work.time_of(ended[first - 1])
    });
    calls.into_values().flatten().chain(round).min()
}

thread_local! {
    /// How many entries of a work's records, and of what the driver keeps of them, a reading of a stretch of its time
    /// visited on this thread ([`since`]): what a test of a reading that must not grow with the work's age counts, in
    /// this crate and in those that read a work's time through it.
    static SINCE_READ: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// How many entries a reading of a stretch of a work's time visited on this thread so far ([`SINCE_READ`]).
#[doc(hidden)]
pub fn since_read() -> usize {
    SINCE_READ.with(std::cell::Cell::get)
}

/// Counts entries a reading of a stretch of a work's time visited ([`SINCE_READ`]).
fn count_read(entries: usize) {
    SINCE_READ.with(|read| read.set(read.get() + entries));
}

/// What ran from `since` on, as [`ran`] gives it, each stretch of it that ends at or after `since`, read through what
/// the driver keeps of the work as its records grow (`tally`, [`crate::history::Ran`]): the rounds and calls that began
/// or ended at the first place of the work at or after `since` or later, found by halving its lists, which keep the
/// order of places, and those still under way. The work's moments must keep the order of their times, as
/// [`crate::history::Ran::ordered`] says. Where the records give a run's rounds no number the driver knows, they are
/// left out, as [`ran`] leaves out what it cannot time.
pub fn ran_since(work: &Work, tally: &Tally, model: &dyn Fn(RunId) -> bool, now: Time, since: Time) -> Vec<Stretch> {
    since_reading(work, tally, model, now, since).0
}

/// The rounds, each by its run and its number, and the calls that reach into the stretch of the work's time from `since`
/// on: those that began or ended at the first place of the work at or after `since` or later, found by halving the
/// lists of rounds, returns, calls and results, and those still under way, as the driver keeps them (`tally`). None
/// where the records' lists are not in the order of their places ([`decide::Records::orderly`]) or their moments not in
/// the order of their times ([`Tally::ordered`]): such lists are not found by halving. Every reader of a stretch from a
/// time on reads through this, and so shares its guard.
#[allow(clippy::type_complexity)]
pub fn reaching(work: &Work, tally: &Tally, since: Time) -> Option<(BTreeSet<(RunId, usize)>, BTreeSet<HaltId>)> {
    let r = &work.records;
    if !read_from_a_time(work, tally) {
        return None;
    }
    let kept = tally.ran();
    // The first place at or after `since`: every place after it came at or after `since`, and every place before it
    // came before, as the moments keep the order of their times.
    let first = work.moments.partition_point(|m| m.at < since);
    let cut = work.moments.get(first).map(|m| m.from);
    // The rounds that began or came back from there on, and those under way.
    let mut rounds: BTreeSet<(RunId, usize)> = BTreeSet::new();
    let mut calls: BTreeSet<HaltId> = BTreeSet::new();
    if let Some(cut) = cut {
        let began = r.rounds.partition_point(|round| round.at < cut);
        count_read(r.rounds.len() - began);
        for (i, round) in r.rounds[began..].iter().enumerate() {
            if let Some(number) = tally.number_of(round.run, began + i) {
                rounds.insert((round.run, number));
            }
        }
        let returned = r.returned.partition_point(|returned| returned.at < cut);
        count_read(r.returned.len() - returned);
        for returned in &r.returned[returned..] {
            if let Some(number) = tally.number_returned_at(returned.run, returned.at) {
                rounds.insert((returned.run, number));
            }
        }
        let made = r.halted.partition_point(|halted| halted.at < cut);
        count_read(r.halted.len() - made);
        calls.extend(r.halted[made..].iter().map(|halted| halted.halt));
        let done = r.done.partition_point(|done| done.at < cut);
        count_read(r.done.len() - done);
        calls.extend(r.done[done..].iter().map(|done| done.halt));
    }
    count_read(kept.open_rounds.len() + kept.open_calls.len());
    rounds.extend(kept.open_rounds.iter().copied());
    calls.extend(kept.open_calls.iter().copied());
    Some((rounds, calls))
}

/// Whether the work can be read from a time on, its lists found by halving: its records' lists are in the order of their
/// places ([`decide::Records::orderly`]), so that the first round in the list of rounds is the first that began, and its
/// moments and pauses in the order of their times and places ([`Tally::ordered`]). The one guard of every reading from a
/// time on: a work that cannot be is read whole.
pub fn read_from_a_time(work: &Work, tally: &Tally) -> bool {
    tally.ordered() && work.records.orderly()
}

/// What ran from `since` on ([`ran_since`]), and what the engine held back for the host that ended at or after it, as
/// [`held_waits`] gives it. Of records that cannot be read from a time on ([`reaching`]), both are read whole, and what
/// ended before `since` is left out.
#[allow(clippy::type_complexity)]
fn since_reading(
    work: &Work,
    tally: &Tally,
    model: &dyn Fn(RunId) -> bool,
    now: Time,
    since: Time,
) -> (Vec<Stretch>, Vec<(Time, Time, Went)>) {
    let Some((rounds, calls)) = reaching(work, tally, since) else {
        let mut ran = ran(work, model, now);
        ran.retain(|stretch| stretch.until >= since);
        let mut held = held_waits(work, now);
        held.retain(|(_, until, _)| *until >= since);
        held.sort();
        return (ran, held);
    };
    let kept = tally.ran();
    let end_of = |at: Option<Seq>| match at {
        Some(at) => work.time_of(at),
        None => Some(now),
    };
    count_read(kept.held_waiting.len());
    let mut ran = Vec::new();
    for &(run, number) in &rounds {
        let (Some(began), ended) = (tally.began_at(run, number), tally.returned_at(run, number)) else {
            continue;
        };
        let (Some(from), Some(until)) = (work.time_of(began), end_of(ended)) else {
            continue;
        };
        let went = if model(run) { Went::Model } else { Went::Tools };
        ran.push(Stretch {
            from,
            until: until.max(from),
            went,
        });
    }
    // The waits the engine made for the host of a call lie within the call: a hold that ended at or after `since`
    // is of a call read here.
    let holds_of = |call: HaltId| kept_holds(work, tally, call, now);
    let mut held: Vec<(Time, Time, Went)> = Vec::new();
    for &call in &calls {
        let holds = holds_of(call);
        held.extend(
            holds
                .iter()
                .map(|(from, until, obstacle)| (*from, *until, went_of_obstacle(*obstacle))),
        );
        let Some((_, made)) = kept.made.get(&call) else {
            continue;
        };
        if matches!(work.halts.get(&call), Some(Halt::Asked(Ask::Tool { .. }))) {
            ran.extend(call_stretches_of(
                work,
                *made,
                kept.done.get(&call).copied(),
                holds,
                now,
            ));
        }
    }
    // A round of an act the host kept from running waits from its end until its run's next round begins: the round
    // before each round read here, and each that waits still.
    let mut held_rounds: BTreeSet<(RunId, usize)> = rounds.clone();
    held_rounds.extend(
        rounds
            .iter()
            .filter(|(_, number)| *number > 1)
            .map(|(run, number)| (*run, number - 1)),
    );
    held_rounds.extend(kept.held_waiting.iter().copied());
    for (run, number) in held_rounds {
        let Some(Back::Failed {
            failure: Failure::Held,
            hindrance: Some(hindrance),
            ..
        }) = work.back.get(&(run, number)).map(|back| &**back)
        else {
            continue;
        };
        let ended = tally.returned_at(run, number).and_then(|at| work.time_of(at));
        // default: a wait with no later round is still on, so it is counted to now.
        let until = tally.began_at(run, number + 1).map_or(Some(now), |at| work.time_of(at));
        if let (Some(from), Some(until)) = (ended, until)
            && until > from
        {
            held.push((from, until, went_of_obstacle(hindrance.obstacle)));
        }
    }
    ran.retain(|stretch| stretch.until >= since);
    held.retain(|(_, until, _)| *until >= since);
    held.sort();
    (ran, held)
}

/// Each wait the engine made for the call of a tool the host could not carry out for now, as [`held_of`] gives them, read
/// where the driver keeps them (`tally`): the holds of the call, and each wait's call and first result.
fn kept_holds(work: &Work, tally: &Tally, call: HaltId, now: Time) -> Vec<(Time, Time, Obstacle)> {
    let kept = tally.ran();
    let end_of = |at: Option<Seq>| match at {
        Some(at) => work.time_of(at),
        None => Some(now),
    };
    // default: a call the engine held nothing of for the host has no hold.
    let holds = kept.holds.get(&call).map_or(&[][..], Vec::as_slice);
    count_read(holds.len());
    (holds.iter())
        .filter_map(|(wait, obstacle)| {
            let (_, made) = kept.made.get(wait)?;
            Some((work.time_of(*made)?, end_of(kept.done.get(wait).copied())?, *obstacle))
        })
        .collect()
}

/// What a run of the project's CI was read for, as the reading's asking names it: kept beside the reading
/// ([`work::timed::Asked`]), which the engine reads it by too.
pub use work::timed::Asked;

/// The stretches in which what a run of the CI was read for waited for it, as [`ci_waits`] gives those of it, with
/// whether it has ended, read where the driver keeps the work's rounds and calls (`tally`): a call's tools' time, from
/// when it was made to its first result, one under way to `now`, less the engine's waits for the host; a round's, from
/// its begin to its end, one under way to `now`. None where the work has no such call or round.
pub fn ci_wait(work: &Work, tally: &Tally, asked: Asked, now: Time) -> Option<(Vec<Stretch>, bool)> {
    match asked {
        Asked::Call(call) => {
            let (_, made) = tally.made(call)?;
            let done = tally.done(call);
            let holds = kept_holds(work, tally, call, now);
            Some((call_stretches_of(work, made, done, holds, now), done.is_some()))
        }
        Asked::Round(run, number) => {
            let began = tally.began_at(run, number)?;
            let ended = tally.returned_at(run, number);
            let until = match ended {
                Some(at) => work.time_of(at),
                None => Some(now),
            };
            let (Some(from), Some(until)) = (work.time_of(began), until) else {
                return Some((Vec::new(), ended.is_some()));
            };
            let stretch = Stretch {
                from,
                until: until.max(from),
                went: Went::Tools,
            };
            Some((vec![stretch], ended.is_some()))
        }
    }
}

/// What a wait on the host kept from running by this obstacle is.
fn went_of_obstacle(obstacle: Obstacle) -> Went {
    match obstacle {
        Obstacle::Limit => Went::HostLimit,
        Obstacle::Fault => Went::HostFault,
        Obstacle::NoRunner => Went::NoRunner,
        Obstacle::Network => Went::Offline,
    }
}

/// What a wait on the outside is, by the kind of the failure that began it. A command line that could not run is the
/// owner's to mend, as the one definition of what waits on the owner says ([`owner::waits`]).
fn went_of_failure(failure: Failure) -> Went {
    match failure {
        Failure::UsageLimit => Went::UsageLimit,
        Failure::CannotRun => Went::Owner,
        Failure::Offline => Went::Offline,
        Failure::Unavailable => Went::Unavailable,
        _ => Went::Other,
    }
}

/// The stretches of the work's time in which a call of a tool or a round of an engine's cell waited for a run of the
/// project's CI: each call or round that a run of the CI was read for, by what asked for the run ([`work::Timed`]:
/// `call/<call>`, `run/<run>/round/<round>`), as the tools' time of it is ([`ran`]), less the engine's wait for the host.
/// Nothing names a tool or a cell: a run the CI was read for says what asked for it. Each stretch says whether the call
/// or round it is of has ended; one under way is counted to `now`.
pub fn ci_waits(work: &Work, now: Time) -> Vec<(Stretch, bool)> {
    let askings: BTreeSet<&str> = work.timed.iter().map(|t| t.reading.asking.as_str()).collect();
    if askings.is_empty() {
        return Vec::new();
    }
    let r = &work.records;
    let mut out = Vec::new();
    for called in &r.halted {
        if askings.contains(format!("call/{}", called.halt.0).as_str()) {
            let done = r.done.iter().any(|done| done.halt == called.halt);
            out.extend(
                call_stretches(work, called.halt, called.at, now)
                    .into_iter()
                    .map(|s| (s, done)),
            );
        }
    }
    let returns = returns_of(r);
    let mut counted: BTreeMap<RunId, usize> = BTreeMap::new();
    for round in &r.rounds {
        let number = counted.entry(round.run).or_default();
        *number += 1;
        if !askings.contains(format!("run/{}/round/{number}", round.run.0).as_str()) {
            continue;
        }
        let ended = returns.get(&round.run).and_then(|returned| returned.get(*number - 1));
        let until = match ended {
            Some(at) => work.time_of(*at),
            None => Some(now),
        };
        if let (Some(from), Some(until)) = (work.time_of(round.at), until) {
            let stretch = Stretch {
                from,
                until: until.max(from),
                went: Went::Tools,
            };
            out.push((stretch, ended.is_some()));
        }
    }
    out
}

/// What the work's time went to as the flow installed decides it, as `kept` holds it, as of `now`: what ran ([`ran`]),
/// and between, each stretch nothing ran all through, what the work waited for then ([`Waits::wents`]). None for a work no
/// round of which began.
pub fn stretches(
    kept: &Kept<'_>,
    spans: &[Span],
    stops: &[StopSpan],
    outside: &[OutsideSpan],
    turns: Vec<Lent<'_>>,
    now: Time,
) -> Vec<Stretch> {
    stretches_to(kept, spans, stops, outside, turns, now, None, &mut Decided::default())
}

/// The stretches each work of a project held or wanted the turn, as a reading of a work's waits is lent them: each
/// work's as a part of the list it is kept in, not a copy, of works none of which was ever put first in the queue.
pub fn lent(turns: &[(WorkNumber, Vec<TurnSpan>)]) -> Vec<Lent<'_>> {
    (turns.iter())
        .map(|(work, spans)| (*work, spans.as_slice(), &[][..]))
        .collect()
}

/// What the work's time went to ([`stretches`]), its waits carried on after the last of what ran up to `to`, where one
/// is given and is later: what a work that has not ended waits for now, which `stretches` leaves out because it reads
/// only the time from the first round's begin to the last of what ran. What an earlier reading of the same work decided
/// is in `decided`, and what this one decides is left in it ([`Decided`]). What a stretch of consecutive times that
/// nothing ran in waited for is looked at at its two ends and, where they differ, at the middle again ([`Waits::wents`]).
#[allow(clippy::too_many_arguments)]
pub fn stretches_to(
    kept: &Kept<'_>,
    spans: &[Span],
    stops: &[StopSpan],
    outside: &[OutsideSpan],
    turns: Vec<Lent<'_>>,
    now: Time,
    to: Option<Time>,
    decided: &mut Decided,
) -> Vec<Stretch> {
    let mut waits = Waits::new(*kept, spans, stops, outside, turns, now);
    waits.recall(decided);
    waits.carry_to(to);
    let mut out = waits.ran.clone();
    out.extend(waits.wait_stretches(&distinct_times(&kept.work.moments)));
    waits.remember(decided);
    out
}

/// What the work waited for, as stretches, with the times its waits may be read again from ([`Waits::cut_stretches`]):
/// read from `since` on, where it is given, through what the driver keeps of the work as its records grow (`tally`,
/// [`Waits::since`]), else over the work's whole span ([`Waits::new`]); carried on to `to` where it is given and later,
/// as [`stretches_to`] carries them. What ran is left out. What an earlier reading of the same work decided is in
/// `decided`, and what this one decides is left in it ([`Decided`]). Includes the cause at `to` for a work going on.
/// From `since` on, the stretches are those the whole
/// reading gives only where `since` is one of the times the whole reading gives its waits may be read again from.
#[allow(clippy::too_many_arguments)]
pub fn waits_of(
    kept: &Kept<'_>,
    tally: &Tally,
    spans: &[Span],
    stops: &[StopSpan],
    outside: &[OutsideSpan],
    turns: Vec<Lent<'_>>,
    now: Time,
    to: Option<Time>,
    since: Option<Time>,
    decided: &mut Decided,
) -> (Vec<Stretch>, Vec<Time>, Option<Went>) {
    // Give unfinished rounds, tools and host holds room to reach the cutoff itself. Recorded ends still end there.
    let through = to.map(|at| Time(at.0.saturating_add(1)));
    // default: a read with no cutoff is made at the time the caller gives.
    let read_at = through.map_or(now, |through| now.max(through));
    let mut waits = match since {
        Some(since) => Waits::since(*kept, tally, spans, stops, outside, turns, read_at, since),
        None => Waits::new(*kept, spans, stops, outside, turns, read_at),
    };
    waits.recall(decided);
    waits.carry_to(through);
    let open = to.and_then(|at| waits.at(at));
    if let Some(to) = to {
        waits.until = waits.until.map(|until| until.min(to));
    }
    let (stretches, cuts) = waits.cut_stretches(tally.moment_times());
    waits.remember(decided);
    (stretches, cuts, open)
}

/// How many distinct times the moments came at, up to and including each, in their order: what the driver keeps as it
/// reads each moment of a work ([`Tally::moment_times`]), and a whole reading works out from the moments. Of moments
/// that keep the order of their times, how many distinct times come before a time, and the time at a position among
/// them, are then found by halving ([`Waits::wait_stretches`]).
pub fn distinct_times(moments: &[work::Moment]) -> Vec<u32> {
    let mut out = Vec::with_capacity(moments.len());
    let mut count = 0u32;
    let mut last: Option<Time> = None;
    for moment in moments {
        if last != Some(moment.at) {
            count += 1;
        }
        last = Some(moment.at);
        out.push(count);
    }
    out
}

/// The stretches of what a work waited for, from what it waited for at each of the times that begin one: a stretch
/// ends where the next time begins, and two that touch and wait for the same thing are one.
fn join(points: &[Time], wents: &[Option<Went>]) -> Vec<Stretch> {
    let mut stretches: Vec<Stretch> = Vec::new();
    for (pair, went) in points.windows(2).zip(wents) {
        let (a, b) = (pair[0], pair[1]);
        // Nothing that holds the work changes within the stretch, so what it waited for at its start it waited for
        // all through.
        let Some(went) = *went else {
            continue;
        };
        match stretches.last_mut() {
            Some(last) if last.until == a && last.went == went => last.until = b,
            _ => stretches.push(Stretch {
                from: a,
                until: b,
                went,
            }),
        }
    }
    stretches
}

/// What a work waited for at each time of its span that nothing of it ran, as the flow installed decides on its records
/// as they stood then, with the retired pause of everything as `spans` say it held, the stop of the engine as `stops`
/// say it stood, the rounds of each service held by a cause every work shares, in each stretch of `outside` with what
/// it said, what the engine held back for the host, as the records of the hold say ([`held_waits`]), and the turn of
/// the work's project as `turns` say the works of the project stood as to it ([`waited`]). The span runs from the first
/// of what ran or the first time the work came to run, whichever was earlier, to the last of what ran. The times of one
/// wait share the place of the first entry after them, whether the retired pause of everything stood, whether a stop
/// stood, which cause held the rounds of each service and what kept the work from the turn, and each such wait is
/// decided once. Few of the times of a long wait are decided at all ([`Waits::wents`]). What a work keeps as it ends is
/// read at each time its waits may change at, and the bar of a work going on at the middle of each of its cells, by
/// that same reading, so that the two are the same wherever no wait came and went between two of the times looked at
/// (decision `the-time-bar-looks-at-the-ends-of-a-run`).
///
/// What holds every work is given as the driver gives it: the retired stretches and the stops each in the order of
/// their starts, none overlapping the next, and the outside stretches of the agents' service before the host's, each
/// service's so too ([`crate::outage::outside_spans`]), and each work's stretches of the turn so too
/// ([`turn::in_order`]). A reading cuts each list to the times it asks about and finds what holds a time by halving
/// ([`Waits::within`]), so that it visits no more of what holds every work than those times reach, whatever the
/// installation's age.
pub struct Waits<'a> {
    kept: Kept<'a>,
    spans: &'a [Span],
    stops: &'a [StopSpan],
    /// Each stretch a cause every work shares held the rounds of a service.
    outside: &'a [OutsideSpan],
    /// Each time the engine held a call or an act's round back for the host, which nothing of the work ran in.
    pub held: Vec<(Time, Time, Went)>,
    /// Each stretch each work of the work's project, its own among them, held or wanted the turn to check and merge.
    turns: Vec<Lent<'a>>,
    /// What ran ([`ran`]), as of the time given.
    pub ran: Vec<Stretch>,
    /// What ran, as stretches that do not overlap or touch, in order.
    busy: Vec<(Time, Time)>,
    /// Whether the times of the work's moments do not go back, so that the first moment after a time is found by halving.
    ordered: bool,
    /// Whether the work's pauses keep the order of their places, so that the latest before a place is found by halving.
    pauses_ordered: bool,
    /// When the work first came to run or its first round began, whichever was first.
    pub from: Option<Time>,
    /// The time a reading from a time on was read from, where the stretches it gives begin ([`Waits::since`]); none for
    /// a whole reading, whose stretches begin at `from`.
    since: Option<Time>,
    /// When the last of what ran ended, or the time the waits were carried to.
    pub until: Option<Time>,
    decided: BTreeMap<Then, Went>,
    /// The work, copied once with the records of the place being decided in place of its own, for the engine to read
    /// what holds a run at rest back ([`kept_from_turn`]): made when a decision first needs it.
    scratch: Option<Work>,
}

/// What a wait is decided by: the place of the first entry after the time, whether the work's own pause held it then,
/// whether the retired pause of everything stood, whether a stop stood, what held the rounds of the agents' service and
/// of the acts' host, and what kept the work from the turn.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Then {
    place: Option<Seq>,
    paused: bool,
    retired: bool,
    stopping: bool,
    agents: Option<Went>,
    host: Option<Went>,
    turn: Option<TurnWait>,
}

impl Then {
    /// What stands but for the place, which is the records before the time: the factors that are cheap to read at a time.
    fn but_for_place(self) -> Then {
        Then { place: None, ..self }
    }
}

/// What held the rounds of each service at a time, where a cause every work shares did.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Outside {
    agents: Option<Went>,
    host: Option<Went>,
}

/// What a work waited for at the places of its records, kept from one reading of its stretches to the next. A wait is
/// decided by the flow installed, the records before the place it is decided at, and the rest of what [`Then`] says;
/// records are only added, so what was decided at a place that records follow is what a later reading would decide there
/// again, and is not decided again. What was decided after the latest record is not kept: the records that follow it
/// will change what it was decided on. Kept for the version of the flow it was decided on, and dropped for another.
#[derive(Clone, Debug, Default)]
pub struct Decided {
    version: Option<String>,
    by: BTreeMap<Then, Went>,
}

impl<'a> Waits<'a> {
    /// Include waits up to this time once the work has begun, even if no round has run yet.
    pub fn carry_to(&mut self, to: Option<Time>) {
        if let Some(to) = to.filter(|to| self.from.is_some_and(|from| from <= *to)) {
            // default: a work that has begun but whose time ends nowhere yet is waited for up to this time.
            self.until = Some(self.until.map_or(to, |until| until.max(to)));
        }
    }

    /// Takes what an earlier reading of the work decided on this version of the flow, leaving none in `decided`.
    fn recall(&mut self, decided: &mut Decided) {
        let version = self.kept.on.version();
        if version.is_some() && decided.version.as_deref() == version {
            self.decided = std::mem::take(&mut decided.by);
        } else {
            *decided = Decided::default();
        }
    }

    /// Leaves in `decided` what was decided at a place that records follow, for the next reading.
    fn remember(&mut self, decided: &mut Decided) {
        decided.version = self.kept.on.version().map(str::to_string);
        decided.by = std::mem::take(&mut self.decided)
            .into_iter()
            .filter(|(then, _)| then.place.is_some())
            .collect();
    }

    /// The waits of the work `kept` holds, as of `now`.
    pub fn new(
        kept: Kept<'a>,
        spans: &'a [Span],
        stops: &'a [StopSpan],
        outside: &'a [OutsideSpan],
        turns: Vec<Lent<'a>>,
        now: Time,
    ) -> Waits<'a> {
        let (flow, work) = (kept.flow, kept.work);
        // Each run's cell, read once: a run is looked up for each of its rounds, and a work that never ends has many.
        let cells: BTreeMap<RunId, &decide::CellId> = (work.records.started.iter())
            .map(|started| (started.run, &started.cell))
            .collect();
        let agent = |run: RunId| {
            let cell = cells.get(&run).copied();
            (flow.cells.iter()).any(|spec| Some(&spec.id) == cell && spec.act.is_none())
        };
        let ran = ran(work, &agent, now);
        let mut busy: Vec<(Time, Time)> = ran.iter().map(|s| (s.from, s.until)).collect();
        busy.sort();
        let mut merged: Vec<(Time, Time)> = Vec::new();
        for (a, b) in busy {
            match merged.last_mut() {
                Some(last) if a <= last.1 => last.1 = last.1.max(b),
                _ => merged.push((a, b)),
            }
        }
        // The work's time begins where it first came to run ([`came_to_run`]), which can be long before its first
        // round: what it waited for in between is its time, and the time before, outside the scope or paused, is not.
        let first_let_on = (work.records.pauses.iter()).find(|pause| !pause.paused);
        let let_on = came_to_run(flow, work, first_let_on.map(|pause| pause.at)).and_then(|at| work.time_of(at));
        let first = ran.iter().map(|s| s.from).min();
        Waits {
            kept,
            spans,
            stops,
            outside,
            held: held_waits(work, now),
            turns,
            from: let_on.into_iter().chain(first).min(),
            since: None,
            until: ran.iter().map(|s| s.until).max(),
            ran,
            busy: merged,
            ordered: work.moments.is_sorted_by_key(|moment| moment.at),
            pauses_ordered: false,
            decided: BTreeMap::new(),
            scratch: None,
        }
    }

    /// The waits of the work `kept` holds, as of `now`, read from `since` on: what ran and what the engine held back for
    /// the host is read as [`ran_since`] reads it, from the first place at or after `since`, through what the driver
    /// keeps of the work as its records grow (`tally`), and what holds the work at a time is found by halving its
    /// moments and its pauses, so that the reading visits what the span holds, whatever the work's age. What it gives
    /// at a time at or after `since` is what [`Waits::new`] gives. Its span begins where the work's time does, at its
    /// first coming to run or its first round; it ends where the last of what ran from `since` on ended, or at `since`
    /// where nothing ran from then on, the last of what ran having ended before. A work whose moments or pauses do not
    /// keep their order, or whose records' lists do not keep the order of their places ([`read_from_a_time`]), is read
    /// whole.
    #[allow(clippy::too_many_arguments)]
    pub fn since(
        kept: Kept<'a>,
        tally: &Tally,
        spans: &'a [Span],
        stops: &'a [StopSpan],
        outside: &'a [OutsideSpan],
        turns: Vec<Lent<'a>>,
        now: Time,
        since: Time,
    ) -> Waits<'a> {
        if !read_from_a_time(kept.work, tally) {
            return Waits::new(kept, spans, stops, outside, turns, now);
        }
        let (flow, work) = (kept.flow, kept.work);
        let agent = |run: RunId| {
            let cell = tally.cell(run);
            (flow.cells.iter()).any(|spec| Some(&spec.id) == cell && spec.act.is_none())
        };
        let (ran, held) = since_reading(work, tally, &agent, now, since);
        let mut busy: Vec<(Time, Time)> = ran.iter().map(|s| (s.from, s.until)).collect();
        busy.sort();
        let mut merged: Vec<(Time, Time)> = Vec::new();
        for (a, b) in busy {
            match merged.last_mut() {
                Some(last) if a <= last.1 => last.1 = last.1.max(b),
                _ => merged.push((a, b)),
            }
        }
        // Where the work first came to run, as [`Waits::new`] reads it.
        let let_on = came_to_run(flow, work, tally.first_let_on()).and_then(|at| work.time_of(at));
        // The work's first round, which the rounds list first, with what of it the records time.
        let first = (work.records.rounds.iter())
            .inspect(|_| count_read(1))
            .find_map(|round| work.time_of(round.at));
        let from = let_on.into_iter().chain(first).min();
        // default: where nothing ran from `since` on, what ran last ended before it.
        let until = ran.iter().map(|s| s.until).max().or(from.map(|_| since));
        Waits {
            kept,
            spans,
            stops,
            outside,
            held,
            turns,
            from,
            since: Some(since),
            until,
            ran,
            busy: merged,
            ordered: true,
            pauses_ordered: true,
            decided: BTreeMap::new(),
            scratch: None,
        }
    }

    /// What the work waited for at this time, each time decided on its own: none where something of it ran then, or the
    /// time is outside its span. What [`Waits::wents`] gives is this at each of many times, without deciding each.
    pub fn at(&mut self, at: Time) -> Option<Went> {
        let within = self.within(at, at);
        self.at_within(at, &within)
    }

    /// What the work waited for at this time ([`Waits::at`]), with what holds every work cut to times that hold it.
    fn at_within(&mut self, at: Time, within: &Within<'a>) -> Option<Went> {
        Some(match self.standing(at, within)? {
            Standing::Held(went) => went,
            Standing::Waiting { key, cannot_run } => self.decide(key, cannot_run),
        })
    }

    /// What holds every work at once from `lo` to `hi`: of each list, the part whose stretches reach those times, and
    /// the works of the project with a stretch of the turn that does, each list found by halving. The lists are given
    /// as the driver gives them, in order and none overlapping another (see [`Waits`]), so a reading of a few times
    /// visits no more of them than those times reach, whatever the installation's age. Worked out for each reading, as
    /// the times a reading asks about are known only then: `until` is carried on after the waits are made.
    fn within(&self, lo: Time, hi: Time) -> Within<'a> {
        let (spans, stops, outside) = (self.spans, self.stops, self.outside);
        debug_assert!(
            in_order(spans, |s| s.from, |s| s.until),
            "the retired stretches are in order"
        );
        debug_assert!(in_order(stops, |s| s.from, |s| s.until), "the stops are in order");
        // The shared stretches come first, by service, then the account groups in name order.
        let (shared, accounts) = outside.split_at(outside.partition_point(|span| span.account.is_none()));
        let (agents, host) = shared.split_at(shared.partition_point(|span| span.service == Service::Agents));
        debug_assert!(in_order(agents, |s| s.from, |s| s.until) && in_order(host, |s| s.from, |s| s.until));
        let turns = (self.turns.iter().enumerate())
            .filter(|(_, (_, spans, _))| {
                count_held(1);
                !reaching_times(spans, lo, hi, |s| s.from, |s| s.until).is_empty()
            })
            .map(|(i, _)| i)
            .collect();
        Within {
            retired: reaching_times(spans, lo, hi, |s| s.from, |s| s.until),
            stops: reaching_times(stops, lo, hi, |s| s.from, |s| s.until),
            agents: reaching_times(agents, lo, hi, |s| s.from, |s| s.until),
            host: reaching_times(host, lo, hi, |s| s.from, |s| s.until),
            accounts,
            turns,
        }
    }

    /// What stands at this time, which is cheap to say and says what is to be decided: none where something of the work
    /// ran then or the time is outside its span, what the engine held back for the host, or a wait. What holds every
    /// work at once is read from `within`, which must reach the time ([`Waits::within`]), each list found by halving.
    fn standing(&self, at: Time, within: &Within<'a>) -> Option<Standing<'a>> {
        let (Some(from), Some(until)) = (self.from, self.until) else {
            return None;
        };
        // The stretches of `busy` are in order and do not touch, so only the last that began by `at` can hold it.
        let began = self.busy.partition_point(|(x, _)| *x <= at);
        if at < from || at >= until || began.checked_sub(1).is_some_and(|last| at < self.busy[last].1) {
            return None;
        }
        // What the engine held back for the host is what the work waited for, whatever else stood.
        if let Some((_, _, went)) = (self.held.iter())
            .inspect(|_| count_read(1))
            .find(|(a, b, _)| *a <= at && at < *b)
        {
            return Some(Standing::Held(*went));
        }
        let work = self.kept.work;
        let place = if self.ordered {
            let after = work.moments.partition_point(|m| m.at <= at);
            work.moments.get(after).map(|m| m.from)
        } else {
            (work.moments.iter()).find(|m| m.at > at).map(|m| m.from)
        };
        // Whether the work's own pause held it: the latest of its pauses and lettings on before the place is a pause,
        // as `decide::paused` reads it on the records before the place, found by halving where the pauses keep the
        // order of their places.
        let pauses = &work.records.pauses;
        let paused = if self.pauses_ordered {
            (pauses.partition_point(|pause| place.is_none_or(|place| pause.at < place)))
                .checked_sub(1)
                .is_some_and(|latest| pauses[latest].paused)
        } else {
            (pauses.iter())
                .filter(|pause| place.is_none_or(|place| pause.at < place))
                .max_by_key(|pause| pause.at)
                .is_some_and(|pause| pause.paused)
        };
        let HeldAt {
            retired,
            stopping,
            agents,
            uncertain_limit,
            host,
            turn,
        } = self.held_at(at, within);
        // What the command line said, where it could not run: the owner's to mend.
        let cannot_run = agents
            .filter(|(failure, _)| *failure == Failure::CannotRun)
            .map(|(_, why)| why);
        Some(Standing::Waiting {
            key: Then {
                place,
                paused,
                retired,
                stopping,
                agents: agents.map(|(failure, _)| {
                    if failure == Failure::UsageLimit && uncertain_limit {
                        Went::UnknownWait
                    } else {
                        went_of_failure(failure)
                    }
                }),
                host: host.map(|(failure, _)| went_of_failure(failure)),
                turn,
            },
            cannot_run,
        })
    }

    /// What held every work at once at this time, read from `within`, which must reach the time ([`Waits::within`]):
    /// whether the retired pause of everything and a stop of the engine stood, what held the rounds of each service,
    /// and what kept the work from the turn, each found by halving.
    fn held_at(&self, at: Time, within: &Within<'a>) -> HeldAt<'a> {
        // A usage limit of an account counts only where the try that met it began no earlier than the account of its
        // name was added, as it stood at this time.
        let counts = |account: Option<&str>, failed: &OutsideFailure| {
            !(self.kept.accounts.zip(account))
                .is_some_and(|(accounts, account)| accounts.replaced_since(account, failed.tried, at))
        };
        let failure_of = |spans: &'a [OutsideSpan]| {
            let span = holding(spans, at, |s| s.from, |s| s.until)?;
            span.failure_at(at, |failed| counts(span.account.as_deref(), failed))
        };
        let cause = |failed: &'a OutsideFailure| (failed.failure, failed.why.as_str());
        let shared = failure_of(within.agents);
        let account = if within.accounts.is_empty() {
            None
        } else {
            self.account_at(at)
        };
        let limited = match account {
            Some(account) => failure_of(account_spans(within.accounts, account)),
            None => by_account(within.accounts)
                .filter_map(failure_of)
                .max_by_key(|failed| failed.time),
        };
        let use_limit = limited.is_some_and(|limited| shared.is_none_or(|shared| limited.time > shared.time));
        HeldAt {
            retired: holding(within.retired, at, |s| s.from, |s| s.until).is_some(),
            stopping: holding(within.stops, at, |s| s.from, |s| s.until).is_some(),
            agents: (if use_limit { limited } else { shared }).map(cause),
            uncertain_limit: !use_limit || account.is_none(),
            host: failure_of(within.host).map(cause),
            turn: turn::standing_at(
                (within.turns.iter()).map(|&i| {
                    count_held(1);
                    self.turns[i]
                }),
                at,
                self.kept.head.number,
            ),
        }
    }

    /// An item's own pin takes precedence over the account selected for unpinned work at the time.
    fn account_at(&self, at: Time) -> Option<&'a str> {
        self.kept.item.pin_at(at).or_else(|| self.kept.accounts?.in_use_at(at))
    }

    /// What a wait stood as `key` says was for, decided once for each key.
    fn decide(&mut self, key: Then, cannot_run: Option<&str>) -> Went {
        let kept = self.kept;
        *self.decided.entry(key).or_insert_with(|| {
            // What is read here is who the work waits for, which no account changes.
            let then = owner::Shared {
                cannot_run,
                met_under: None,
            };
            let outside = Outside {
                agents: key.agents,
                host: key.host,
            };
            // What kept the work from the turn is the room the work was left, the walk deciding it as the driver did.
            let room = Room {
                turn: key.turn,
                ..Room::FREE
            };
            waited(
                &kept,
                key.place,
                then,
                key.retired,
                key.stopping,
                outside,
                room,
                &mut self.scratch,
            )
        })
    }

    /// Whether something of the work began to run after `a` and before `b`, so that the two times, both waits, have a
    /// round between them.
    fn ran_between(&self, a: Time, b: Time) -> bool {
        // The stretches of `busy` are in order and do not touch, so only the first that began after `a` can.
        let began = self.busy.partition_point(|(x, _)| *x <= a);
        self.busy.get(began).is_some_and(|(x, _)| *x < b)
    }

    /// The span the reading's stretches cover: from the first of the work's time, or from the time a reading from a time
    /// on was read from where that is later, to the last of what ran. None where the work has no time yet.
    fn span(&self) -> Option<(Time, Time)> {
        let (Some(from), Some(until)) = (self.from, self.until) else {
            return None;
        };
        // default: a whole reading begins where the work's time does.
        Some((self.since.map_or(from, |since| since.max(from)), until))
    }

    /// The times at which what holds the work may change: as something happened to it, and as what holds every work
    /// changed, over the reading's span ([`Waits::span`]), in order. None where it has no time yet.
    fn points(&self) -> Vec<Time> {
        let Some((start, until)) = self.span() else {
            return Vec::new();
        };
        let within = self.within(start, until);
        let mut points = self.others(start, until, &within);
        points.extend(
            (self.kept.work.moments.iter())
                .map(|m| m.at)
                .filter(|at| *at >= start && *at <= until),
        );
        points.sort();
        points.dedup();
        points
    }

    /// Of the times [`Waits::points`] gives, those that are no time of the work's moments: the span's two ends, and the
    /// edges of what holds every work and of what the engine held back for the host, within the span, in order. What
    /// holds every work is read from `within`, cut to the span ([`Waits::within`]).
    fn others(&self, start: Time, until: Time, within: &Within<'a>) -> Vec<Time> {
        let mut points: Vec<Time> = vec![start, until];
        points.extend(
            (within.retired.iter())
                .inspect(|_| count_held(1))
                .flat_map(|span| [Some(span.from), span.until])
                .flatten(),
        );
        points.extend(
            (within.stops.iter())
                .inspect(|_| count_held(1))
                .flat_map(|stop| [Some(stop.from), stop.until])
                .flatten(),
        );
        for span in within.agents.iter().chain(within.host) {
            count_held(1);
            points.extend([Some(span.from), span.until].into_iter().flatten());
            points.extend(span.failures.iter().map(|failed| failed.time));
        }
        self.account_points(start, until, within.accounts, &mut points);
        for (a, b, _) in &self.held {
            points.extend([*a, *b]);
        }
        for &i in &within.turns {
            let (_, spans, marks) = self.turns[i];
            let spans = reaching_times(spans, start, until, |s| s.from, |s| s.until);
            count_held(spans.len());
            points.extend((spans.iter()).flat_map(|span| [Some(span.from), span.until]).flatten());
            // A work put first in the queue, or taken back, can change whose turn is next.
            points.extend((marks.iter()).map(|&(at, _)| at));
        }
        points.retain(|at| *at >= start && *at <= until);
        points.sort();
        points.dedup();
        points
    }

    /// Times when the applicable limit may change, including a change of pin or of the account in use.
    fn account_points(&self, start: Time, until: Time, spans: &'a [OutsideSpan], points: &mut Vec<Time>) {
        if spans.is_empty() || start > until {
            return;
        }
        let mut changes: Vec<Time> = self.kept.item.pin_changes_in(start, until).collect();
        if let Some(accounts) = self.kept.accounts {
            changes.extend(accounts.takes_in(start, until));
        }
        changes.push(start);
        changes.sort_unstable();
        changes.dedup();
        for (i, &from) in changes.iter().enumerate() {
            // default: the last change holds up to the end of the span.
            let to = changes.get(i + 1).copied().unwrap_or(until);
            let mut add = |spans: &[OutsideSpan]| {
                for span in reaching_times(spans, from, to, |s| s.from, |s| s.until) {
                    points.extend([Some(span.from), span.until].into_iter().flatten());
                    let first = span.failures.partition_point(|failed| failed.time < from);
                    points.extend(
                        span.failures[first..]
                            .iter()
                            .map(|failed| failed.time)
                            .take_while(|at| *at <= to),
                    );
                }
            };
            match self.account_at(from) {
                Some(name) => {
                    add(account_spans(spans, name));
                    if let Some(accounts) = self.kept.accounts {
                        points.extend(accounts.additions_in(name, from, to));
                    }
                }
                None => by_account(spans).for_each(add),
            }
        }
        points.extend(changes);
    }

    /// What the work waited for over the reading's span ([`Waits::span`]), as stretches: what the times
    /// [`Waits::points`] gives, read as [`Waits::wents`] reads them, give, two that touch and wait for the same being
    /// one. It is read by runs, not time by time: what stands at a time but for the records before it changes only at
    /// what breaks a run (the span's ends, the edges of what ran, of what the engine held back and of what holds every
    /// work, and the work's own pauses and lettings on), so it is read once between two breaks, and of each run of
    /// waits only the times [`Waits::wents`] looks at are found and decided, by their positions among the times
    /// ([`Points`]). A run of many moments so costs the looks at its ends and middles, not a time for each moment.
    /// `distinct` says how many distinct times the work's moments came at, up to each ([`distinct_times`]); where the
    /// moments do not keep the order of their times, or `distinct` is not of them all, every time is read. Of a reading
    /// from a time on ([`Waits::since`]), what it gives is what the whole reading gives from that time only where the
    /// time is where a run begins, or a stretch that ran or that the engine held back for the host: elsewhere the run
    /// the time cuts is looked at from the time, not from where the run begins.
    pub fn wait_stretches(&mut self, distinct: &[u32]) -> Vec<Stretch> {
        self.cut_stretches(distinct).0
    }

    /// What [`Waits::wait_stretches`] gives, with the times a reading of the waits may begin again at and give what
    /// this one gives from then on: where each run of waits begins, and each stretch of what ran or what the engine held
    /// back for the host, in order. None where every time is read, the moments out of the order of their times.
    pub fn cut_stretches(&mut self, distinct: &[u32]) -> (Vec<Stretch>, Vec<Time>) {
        let work: &'a Work = self.kept.work;
        if !self.ordered || distinct.len() != work.moments.len() {
            let points = self.points();
            let wents = self.wents(&points);
            return (join(&points, &wents), Vec::new());
        }
        let Some((start, until)) = self.span() else {
            return (Vec::new(), Vec::new());
        };
        let within = self.within(start, until);
        let others = self.others(start, until, &within);
        let points = Points::new(&work.moments, distinct, &others);
        // Where a run of waits may break: the times other than the moments, the edges of what ran, and the times of
        // the work's own pauses and lettings on, which change whether it was paused.
        let mut breaks = others;
        let first = self.busy.partition_point(|(_, b)| *b < start);
        for (a, b) in self.busy[first..].iter().take_while(|(a, _)| *a <= until) {
            count_read(1);
            breaks.extend([*a, *b]);
        }
        breaks.extend(self.pause_times(start, until));
        breaks.retain(|at| *at >= start && *at <= until);
        breaks.sort();
        breaks.dedup();
        // Each stretch between two breaks holds points that stand alike but for the records before them: read at the
        // first of them. Stretches of waits in a row, alike but for the records, with nothing of the work beginning to
        // run between, make a run, as `wents` makes one.
        let starts: Vec<usize> = breaks.iter().map(|at| points.position(*at)).collect();
        let mut out: Vec<Stretch> = Vec::new();
        let mut cuts: Vec<Time> = Vec::new();
        let mut run: Option<(usize, usize, Then)> = None;
        for (k, lo) in starts.iter().copied().enumerate() {
            // default: the stretch of the last break reaches past the last time.
            let hi = starts.get(k + 1).copied().unwrap_or(points.len);
            if lo == hi {
                continue;
            }
            match self.standing(points.at(lo), &within) {
                Some(Standing::Waiting { key, .. }) => match run {
                    Some((first, _, was))
                        if was.but_for_place() == key.but_for_place()
                            && !self.ran_between(points.at(lo - 1), points.at(lo)) =>
                    {
                        run = Some((first, hi - 1, was));
                    }
                    _ => {
                        if let Some((first, last, _)) = run {
                            self.run_into(&points, first, last, &within, &mut out);
                        }
                        cuts.push(points.at(lo));
                        run = Some((lo, hi - 1, key));
                    }
                },
                standing => {
                    if let Some((first, last, _)) = run.take() {
                        self.run_into(&points, first, last, &within, &mut out);
                    }
                    cuts.push(points.at(lo));
                    if let Some(Standing::Held(went)) = standing {
                        push_stretch(&mut out, points.at(lo), points.at(hi), went);
                    }
                }
            }
        }
        if let Some((first, last, _)) = run {
            self.run_into(&points, first, last, &within, &mut out);
        }
        (out, cuts)
    }

    /// The times of the work's own pauses and lettings on within the span, at which whether it was paused may change:
    /// found by halving where the pauses keep the order of their places and the moments that of their times.
    fn pause_times(&self, start: Time, until: Time) -> Vec<Time> {
        let work = self.kept.work;
        let pauses = &work.records.pauses;
        // A pause before the first moment has no time, and holds the work all through the span alike.
        let time = |pause: &decide::Pause| {
            count_read(1);
            work.time_of(pause.at)
        };
        if !self.pauses_ordered {
            return (pauses.iter().filter_map(time))
                .filter(|at| *at >= start && *at <= until)
                .collect();
        }
        let first = pauses.partition_point(|pause| work.time_of(pause.at).is_none_or(|at| at < start));
        (pauses[first..].iter().filter_map(time))
            .take_while(|at| *at <= until)
            .collect()
    }

    /// Puts the stretches of the run of waits from the point at `first` to that at `last` into `out`: what `wents`
    /// gives each of its points, looking at its two ends and, where they differ, at the middles ([`fill`]).
    fn run_into(
        &mut self,
        points: &Points<'_>,
        first: usize,
        last: usize,
        within: &Within<'a>,
        out: &mut Vec<Stretch>,
    ) {
        let mut look = |place: usize| self.at_within(points.at(place), within);
        let mut put = |from: usize, until: usize, went: Option<Went>| {
            if let Some(went) = went {
                push_stretch(out, points.at(from), points.at(until + 1), went);
            }
        };
        let (a, b) = (look(first), look(last));
        if last > first {
            fill_ranges((first, a), (last, b), &mut look, &mut put);
        }
        put(last, last, b);
    }

    /// What the work waited for at each of these times, in order, as [`Waits::at`] says it, except that a wait is not
    /// decided at each time. Whether a time is one something ran in or is outside the span, what the engine held back
    /// and what held every work at once are worked out at every time. What the records decide, which is the dear part
    /// (the walk reads all the records before the time), is looked at only at the two ends of a run: times in a row that
    /// are all waits, are alike but for the records before them, and have no round of the work between any two of them,
    /// whether or not a time given falls in it. Where the two ends of a run are the same wait, the
    /// times between are taken as that wait; where they differ the run is cut at its middle and each half looked at in
    /// the same way. So a wait that began and ended between two times looked at, and left the work waiting as it was,
    /// is not seen; one that is seen is seen at the time it began. The times are given in order: the times the work's
    /// waits may change at ([`Waits::points`]) for what a work keeps, or the middle of each cell for a bar.
    pub fn wents(&mut self, points: &[Time]) -> Vec<Option<Went>> {
        let (Some(&lo), Some(&hi)) = (points.first(), points.last()) else {
            return Vec::new();
        };
        let within = self.within(lo, hi);
        let standing: Vec<Option<Standing<'a>>> = points.iter().map(|at| self.standing(*at, &within)).collect();
        let mut wents: Vec<Option<Went>> = vec![None; points.len()];
        let mut at = 0;
        while at < standing.len() {
            match standing[at] {
                None => at += 1,
                Some(Standing::Held(went)) => {
                    wents[at] = Some(went);
                    at += 1;
                }
                Some(Standing::Waiting { key, cannot_run }) => {
                    // The run: this wait and the waits after it that are alike but for the records before them.
                    let mut run = vec![(key, cannot_run)];
                    while let Some(Standing::Waiting { key: next, cannot_run }) =
                        standing.get(at + run.len()).copied().flatten()
                    {
                        // A round that ran between two of the times ends the run, whether or not a time given falls
                        // inside it: a bar is given only the times that wait.
                        let (prev, this) = (points[at + run.len() - 1], points[at + run.len()]);
                        if next.but_for_place() != key.but_for_place() || self.ran_between(prev, this) {
                            break;
                        }
                        run.push((next, cannot_run));
                    }
                    let mut look = |place: usize| self.decide(run[place].0, run[place].1);
                    let (first, last) = (look(0), look(run.len() - 1));
                    let end = run.len() - 1;
                    fill(&mut wents[at..at + run.len()], (0, first), (end, last), &mut look);
                    at += run.len();
                }
            }
        }
        wents
    }
}

/// Puts into `wents` what the waits from `first` to `last`, the two ends of a run looked at, were for, place by place,
/// as [`fill_ranges`] says them. `look` says what the wait at a place is for.
fn fill(wents: &mut [Option<Went>], first: (usize, Went), last: (usize, Went), look: &mut impl FnMut(usize) -> Went) {
    fill_ranges(first, last, look, &mut |from, to, went| {
        wents[from..=to].fill(Some(went))
    });
    wents[last.0] = Some(last.1);
}

/// What the waits from `first` up to but not including `last`, the two ends of a run looked at, were for, said to `put`
/// as ranges of places that wait for the same, in order: the one the two ends share where they are the same, else what
/// looking at the middle, and at the middle of each half, gives, down to two neighbours ([`fill`]).
fn fill_ranges<T: Copy + PartialEq>(
    first: (usize, T),
    last: (usize, T),
    look: &mut impl FnMut(usize) -> T,
    put: &mut impl FnMut(usize, usize, T),
) {
    if last.0 - first.0 <= 1 {
        put(first.0, first.0, first.1);
    } else if first.1 == last.1 {
        put(first.0, last.0 - 1, first.1);
    } else {
        let at = (first.0 + last.0) / 2;
        let middle = (at, look(at));
        fill_ranges(first, middle, look, put);
        fill_ranges(middle, last, look, put);
    }
}

/// Adds a stretch to those before it, as [`join`] does: one that touches the last and waits for the same is part of it.
fn push_stretch(out: &mut Vec<Stretch>, from: Time, until: Time, went: Went) {
    match out.last_mut() {
        Some(last) if last.until == from && last.went == went => last.until = until,
        _ => out.push(Stretch { from, until, went }),
    }
}

/// The times [`Waits::points`] gives, as positions in their order, without listing them: the distinct times of the
/// work's moments within the span, found by halving the moments and how many distinct times came up to each, merged
/// with the few other times ([`Waits::others`]), the first of which is where the span begins and the last where it
/// ends. Each moment read is counted.
struct Points<'m> {
    moments: &'m [work::Moment],
    /// How many distinct times the moments came at, up to and including each ([`distinct_times`]).
    distinct: &'m [u32],
    /// The other times, in order, each with its position among all the times.
    others: Vec<(Time, usize)>,
    /// How many times there are.
    len: usize,
}

impl<'m> Points<'m> {
    fn new(moments: &'m [work::Moment], distinct: &'m [u32], others: &[Time]) -> Points<'m> {
        let mut points = Points {
            moments,
            distinct,
            others: Vec::with_capacity(others.len()),
            len: 0,
        };
        // default: no other time is no span, and has no times.
        let Some(start) = others.first() else {
            return points;
        };
        let skipped = points.moments_before(*start);
        // How many of the other times before this one are times of moments too, counted once.
        let mut shared = 0;
        for (j, at) in others.iter().enumerate() {
            let before = points.moments_before(*at);
            points.others.push((*at, (before - skipped) as usize + j - shared));
            if points.moments_by(*at) > before {
                shared += 1;
            }
        }
        // default: the last other time is where the span ends, after every other.
        points.len = points.others.last().map_or(0, |(_, position)| position + 1);
        points
    }

    /// How many distinct times the moments came at before `at`.
    fn moments_before(&self, at: Time) -> u32 {
        let k = self.moments.partition_point(|m| m.at < at);
        count_read(1);
        // default: no moment before the time is no time.
        k.checked_sub(1).map_or(0, |k| self.distinct[k])
    }

    /// How many distinct times the moments came at, up to and including `at`.
    fn moments_by(&self, at: Time) -> u32 {
        let k = self.moments.partition_point(|m| m.at <= at);
        count_read(1);
        // default: no moment at or before the time is no time.
        k.checked_sub(1).map_or(0, |k| self.distinct[k])
    }

    /// The time at this position.
    fn at(&self, position: usize) -> Time {
        // The other time at or before the position: the first is at position 0.
        let j = self.others.partition_point(|(_, p)| *p <= position).saturating_sub(1);
        let (other, at) = self.others[j];
        if at == position {
            return other;
        }
        // A time of a moment after that other time and before the next: the one so many distinct times after it.
        let r = self.moments_by(other) + (position - at - 1) as u32;
        let k = self.distinct.partition_point(|d| *d <= r);
        count_read(1);
        self.moments[k].at
    }

    /// How many of the times come before `at`, a time within the span.
    fn position(&self, at: Time) -> usize {
        let j = self.others.partition_point(|(other, _)| *other < at);
        let Some(&(other, p)) = j.checked_sub(1).map(|j| &self.others[j]) else {
            return 0;
        };
        p + 1 + (self.moments_before(at) - self.moments_by(other)) as usize
    }
}

/// What holds every work at once within the times a reading asks about ([`Waits::within`]): of the retired stretches,
/// the stops and each service's outside stretches, the part of the list given that reaches those times; and the
/// positions, in the reading's turns, of the works with a stretch of the turn that reaches them.
struct Within<'a> {
    retired: &'a [Span],
    stops: &'a [StopSpan],
    agents: &'a [OutsideSpan],
    host: &'a [OutsideSpan],
    accounts: &'a [OutsideSpan],
    turns: Vec<usize>,
}

/// What held every work at once at a time ([`Waits::held_at`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct HeldAt<'a> {
    retired: bool,
    stopping: bool,
    agents: Option<(Failure, &'a str)>,
    uncertain_limit: bool,
    host: Option<(Failure, &'a str)>,
    turn: Option<TurnWait>,
}

fn account_spans<'a>(spans: &'a [OutsideSpan], account: &str) -> &'a [OutsideSpan] {
    let first = spans.partition_point(|span| span.account.as_deref() < Some(account));
    let count = spans[first..].partition_point(|span| span.account.as_deref() == Some(account));
    &spans[first..first + count]
}

/// The account groups, stepping past each group's history by halving.
fn by_account(mut spans: &[OutsideSpan]) -> impl Iterator<Item = &[OutsideSpan]> {
    std::iter::from_fn(move || {
        let account = &spans.first()?.account;
        let count = spans.partition_point(|span| &span.account == account);
        let (group, rest) = spans.split_at(count);
        spans = rest;
        Some(group)
    })
}

/// The part of a list of stretches in order of their starts, none overlapping another, that reaches the times from `lo`
/// to `hi`: from the first that has not ended by `lo` to the last that began by `hi`, found by halving. As no two
/// overlap and only the last can be open, the stretches that ended by `lo` come first.
fn reaching_times<T>(
    list: &[T],
    lo: Time,
    hi: Time,
    from: impl Fn(&T) -> Time,
    until: impl Fn(&T) -> Option<Time>,
) -> &[T] {
    let first = list.partition_point(|s| until(s).is_some_and(|until| until <= lo));
    let last = list.partition_point(|s| from(s) <= hi);
    count_held(1);
    &list[first..last.max(first)]
}

/// The stretch of a list in order of their starts, none overlapping another, that holds the time, found by halving: the
/// last that began by it, where it has not ended by then.
fn holding<T>(list: &[T], at: Time, from: impl Fn(&T) -> Time, until: impl Fn(&T) -> Option<Time>) -> Option<&T> {
    count_held(1);
    let last = &list[list.partition_point(|s| from(s) <= at).checked_sub(1)?];
    until(last).is_none_or(|until| at < until).then_some(last)
}

/// Whether the stretches are in the order of their starts and none overlaps the next: what [`reaching_times`] and
/// [`holding`] need, checked in tests alone.
fn in_order<T>(list: &[T], from: impl Fn(&T) -> Time, until: impl Fn(&T) -> Option<Time>) -> bool {
    list.windows(2)
        .all(|pair| until(&pair[0]).is_some_and(|until| until <= from(&pair[1])) && from(&pair[0]) <= from(&pair[1]))
}

#[cfg(test)]
thread_local! {
    /// How many stretches of what holds every work at once, and works of the project, a reading visited on this thread
    /// ([`Waits::within`], [`Waits::standing`]): what a test of a reading that must not grow with the installation's
    /// age counts.
    static HELD_READ: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// Counts stretches of what holds every work, and works of the project, a reading visited ([`HELD_READ`]).
#[cfg(test)]
fn count_held(read: usize) {
    HELD_READ.with(|held| held.set(held.get() + read));
}

/// Counts nothing outside the tests.
#[cfg(not(test))]
fn count_held(_: usize) {}

/// What stands at a time of the work's span that nothing of it ran in.
#[derive(Clone, Copy)]
enum Standing<'a> {
    /// What the engine held back for the host: the wait is that, whatever else stood.
    Held(Went),
    /// A wait that the records and what [`Then`] says decide, with what the command line said where it could not run.
    Waiting { key: Then, cannot_run: Option<&'a str> },
}

/// What the work waited for on its records as they stood before `place`, or as they stand where there is none, with
/// what held every work at once then: the owner, where the one definition of that says it waited on them
/// ([`owner::waits`]); a pause, its own or, where `retired`, the pause of everything the installation kept before Pause
/// all became a batch of pauses of the works; the stop of the engine, where `stopping`, which holds a work that would
/// begin a round or waits for a slot or for the turn;
/// the turn of its project, which another work holds; what held the rounds of the service the round it would begin is
/// of (`outside`), where it would begin one ([`owner::would_begin`]); the items its item depends on; the slots, where the
/// walk would run a cell that takes one in a room with every slot free and nothing held back the rounds of its service,
/// so that only the slots can have kept the round from beginning; anything else, a stalled work among it; as the flow
/// installed decides on them, in the room the engine left the work.
#[allow(clippy::too_many_arguments)]
fn waited(
    kept: &Kept<'_>,
    place: Option<Seq>,
    then: owner::Shared<'_>,
    retired: bool,
    stopping: bool,
    outside: Outside,
    room: Room,
    scratch: &mut Option<Work>,
) -> Went {
    // The records as they stood before the place, read through the index kept of them, with no copy.
    let records = &kept.work.records;
    let decision = decide::decide_before(&kept.flow.flow, records, room, place);
    // The engine's pause, or a person's pause or a batch's from before the engine wrote whether the work runs, which
    // held works then.
    let paused =
        decide::pause_before(records, place).is_some() || decide::retired_pause_before(&kept.flow.flow, records, place);
    let begins = matches!(&decision, Decision::Run { .. } | Decision::GoOn { .. })
        || matches!(&decision, Decision::Wait { on, .. } if matches!(on.as_slice(), [Waited::Turn(_)]));
    // The retired pause of everything held a work that would begin a round, where its own pause did not: it is drawn as a
    // pause held it.
    let held = (retired && begins && !paused).then_some(Holder::Pause);
    if !owner::waits(kept, records, place, &decision, held, then).is_empty() {
        return Went::Owner;
    }
    // What held the rounds of the service of the round the work would begin.
    let outside_of = owner::would_begin(&decision, held).and_then(|cell| match is_agent(kept, cell) {
        true => outside.agents,
        false => outside.host,
    });
    match decision {
        Decision::Paused { .. } => Went::Paused,
        Decision::Stalled { .. } | Decision::Run { .. } | Decision::GoOn { .. } if paused => Went::Paused,
        _ if held.is_some() => Went::Paused,
        Decision::Run { .. } | Decision::GoOn { .. } if stopping => Went::Stopping,
        Decision::Wait { on, .. } if stopping && matches!(on.as_slice(), [Waited::Slot] | [Waited::Turn(_)]) => {
            Went::Stopping
        }
        Decision::Stopped { value, .. } => stopped(&value),
        Decision::GoOn { run, .. }
            if let Some(value) = decide::stopped_before(&kept.flow.flow, records, run, place) =>
        {
            stopped(&value)
        }
        Decision::Wait { on, .. } if matches!(on.as_slice(), [Waited::Turn(_)]) => Went::Turn,
        Decision::GoOn { cell, .. } if kept_from_turn(kept, place, &cell, room, scratch) => Went::Turn,
        // default: the last `_ => Went::Other` is the named "anything else, a stalled work among it" bucket, and
        // `unwrap_or(Went::Other)` is guarded by `is_some()`.
        Decision::Run { .. } | Decision::GoOn { .. } if outside_of.is_some() => outside_of.unwrap_or(Went::Other),
        Decision::Wait { on, .. } if on.iter().any(on_items) => Went::Items,
        Decision::Run { cell, .. } | Decision::GoOn { cell, .. } if takes_slot(kept, &cell) => Went::Slot,
        _ => Went::Other,
    }
}

/// What a work held back by its item's hold or the running scope waited for, by the value of the datum that held it
/// back ([`crate::RUNNING`]).
fn stopped(value: &str) -> Went {
    match value {
        crate::ON_HOLD => Went::OnHold,
        _ => Went::OutOfScope,
    }
}

/// The place of its records where the work first came to run, `let_on` being where the owner first let it on: the first
/// version of its block of whether it runs that lets it run ([`decide::first_let_go_on`]); the owner's first letting
/// on, of a work kept before the running scope, which was paused as it was added; or, of a flow with no such block,
/// where the work was added, unless a pause held it then; whichever was first.
fn came_to_run(flow: &flow::Compiled, work: &Work, let_on: Option<Seq>) -> Option<Seq> {
    let first = work.moments.first();
    // A pause kept at the time the work was added held it from then, as every work was added before the running scope.
    let paused_as_added = (work.records.pauses.first())
        .is_some_and(|pause| pause.paused && work.time_of(pause.at) == first.map(|moment| moment.at));
    let added = first
        .filter(|_| flow.flow.holds_rounds().is_none() && !paused_as_added)
        .map(|moment| moment.from);
    (let_on.into_iter())
        .chain(decide::first_let_go_on(&flow.flow, &work.records))
        .chain(added)
        .min()
}

/// Whether the cell is one an agent carries out, as the flow that decides the work has it.
fn is_agent(kept: &Kept<'_>, cell: &decide::CellId) -> bool {
    (kept.flow.cells.iter()).any(|spec| spec.id == *cell && spec.act.is_none())
}

/// Whether a round of the cell takes a slot, as the flow that decides the work has it.
fn takes_slot(kept: &Kept<'_>, cell: &decide::CellId) -> bool {
    let flow = &kept.flow.flow;
    flow.place(cell).is_some_and(|i| flow.cells()[i].slot)
}

/// Whether the cell takes the turn of its work's project, as the flow that decides the work has it.
fn takes_turn(kept: &Kept<'_>, cell: &decide::CellId) -> bool {
    let flow = &kept.flow.flow;
    flow.place(cell).is_some_and(|i| flow.cells()[i].turn)
}

/// Whether the turn keeps a run at rest, which the walk goes on at the cell, from beginning its next round, as the
/// engine says it of the same records in the same room ([`engine::held`]): the room keeps the work from the turn, the
/// cell takes it, and what the run does next is a round, for a run that sends back what it returned or ends begins
/// none and waits for nothing. The engine reads a whole work, so where the records are read as they stand the work is
/// read as it is, and where they are read before a place the work is read from `scratch` with a copy of what it
/// recorded before the place ([`Records::before`]): `scratch` is copied once with the records of the first place that
/// needs it ([`Work::on_records`]) and has them replaced at each place after. Only a run at a cell that takes the turn
/// in a room that keeps the work from it needs either, and this is the one reading of a past place that copies the
/// records.
fn kept_from_turn(
    kept: &Kept<'_>,
    place: Option<Seq>,
    cell: &decide::CellId,
    room: Room,
    scratch: &mut Option<Work>,
) -> bool {
    if room.turn.is_none() || !takes_turn(kept, cell) {
        return false;
    }
    let then = match place {
        None => kept.work,
        Some(place) => {
            let copy = scratch.get_or_insert_with(|| kept.work.on_records(Records::default()));
            copy.records = kept.work.records.before(place);
            &*copy
        }
    };
    matches!(engine::held(kept.flow, then, room), Some(Holder::Turn(_)))
}

#[cfg(test)]
mod tests {
    //! What a stretch of a work's time no round ran in went to, on the records as they stood then, with what held every
    //! work at once then.

    use decide::run::Failure;
    use decide::{Outsider, Pause, Pauser, Seq, Written};
    use engine::{Effect, Event};
    use flow::{Compiled, Has, Source, compile};
    use store::{First, Item, ItemNumber, WorkHead, WorkNumber};
    use work::{Spent, Stand};

    use super::*;
    use crate::On;

    /// A writer the owner's request runs, and the merge, with the repository's words beside it.
    fn flow() -> Compiled {
        flow_with("")
    }

    /// The same, the writer's file holding these lines besides.
    fn flow_with(own: &str) -> Compiled {
        flow_of(own, false)
    }

    /// The same, with the block of whether the work's item runs, which holds back its rounds while it says the item
    /// does not run, as a work of every flow of the repository has it.
    fn scoped_flow() -> Compiled {
        flow_of("", true)
    }

    /// The writer and the merge, the writer's file holding these lines besides, and with the block of whether the
    /// item runs where `scoped`.
    fn flow_of(own: &str, scoped: bool) -> Compiled {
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
        let mut files = vec![
            (flow::waits_file(), include_str!("../../../flow/agents/waits.toml")),
            (
                flow::act_file("merge"),
                include_str!("../../../flow/agents/acts/merge.toml"),
            ),
            ("lines/main.toml".to_string(), ""),
            ("blocks/request.toml".to_string(), "from = \"owner\"\n"),
            ("blocks/text.toml".to_string(), ""),
            ("blocks/merged.toml".to_string(), "shown = true\n"),
        ];
        if scoped {
            let (path, text) = crate::RUNNING_BLOCK_FILE;
            files.push((path.to_string(), text));
        }
        let files: Vec<(&str, &str)> = files.iter().map(|(path, text)| (path.as_str(), *text)).collect();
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
            sources: scoped.then(|| crate::RUNNING.to_string()).into_iter().collect(),
            ..Has::default()
        };
        compile(&source, &has).expect("the definition compiles")
    }

    /// What reads the work on the flow, held on the version it is.
    fn with_kept<T>(flow: &Compiled, work: &Work, read: impl FnOnce(&Kept<'_>) -> T) -> T {
        let head = WorkHead {
            number: WorkNumber(1),
            item: ItemNumber(1),
            flow: "small".to_string(),
            added: Time(0),
        };
        let first = First {
            title: "Greet".to_string(),
            level: None,
            project: None,
            depends_on: Vec::new(),
            tags: Vec::new(),
            continues: None,
        };
        let item = Item::new(ItemNumber(1), Time(0), first, Vec::new());
        let on = On::installed_flow(flow);
        let kept = Kept {
            head: &head,
            item: &item,
            flow,
            on: &on,
            accounts: None,
            passed: &[],
            work,
        };
        read(&kept)
    }

    /// The stretches of the works of a project as the bar of the work reads them: another work's, as given, and the
    /// work's own, which wants the turn from the time it was let on, 3000, until its round began, 6000.
    fn project_turns(other: Vec<TurnSpan>) -> Vec<(WorkNumber, Vec<TurnSpan>)> {
        let wants = TurnSpan {
            from: Time(3000),
            until: Some(Time(6000)),
            stand: Stand::Wants {
                since: Time(3000),
                passed_over: false,
            },
            first: false,
            leads_since: None,
        };
        vec![(WorkNumber(2), other), (WorkNumber(1), vec![wants])]
    }

    /// What a work on these records waited for, with what held every work at once then; `retired` is whether the retired
    /// pause of everything stood.
    fn waited_on(work: &Work, retired: bool) -> Went {
        waited_in(&flow(), work, retired)
    }

    /// The same, as this flow decides the work.
    fn waited_in(flow: &Compiled, work: &Work, retired: bool) -> Went {
        let then = owner::Shared::default();
        with_kept(flow, work, |kept| {
            waited(
                kept,
                None,
                then,
                retired,
                false,
                Outside::default(),
                Room::FREE,
                &mut None,
            )
        })
    }

    /// A flow of the merge alone, which the owner's request runs: a cell of the engine's own act, which takes no slot.
    fn act_flow() -> Compiled {
        let text = r#"
            name = "small"
            order = ["merge"]
            [limits]
            runs = 3
            returns = 2
            calls = 3
            leaves = 3
        "#;
        let merge =
            "title = \"Merge\"\nkind = \"engine\"\nact = \"merge\"\nwatches = [\"request\"]\noutputs = [\"merged\"]\n";
        let source = Source {
            flow: text.to_string(),
            cells: [("merge".to_string(), merge.to_string())].into(),
            files: test_support::texts(&[
                (&flow::waits_file(), include_str!("../../../flow/agents/waits.toml")),
                (
                    &flow::act_file("merge"),
                    include_str!("../../../flow/agents/acts/merge.toml"),
                ),
                ("lines/main.toml", ""),
                ("blocks/request.toml", "from = \"owner\"\n"),
                ("blocks/merged.toml", "shown = true\n"),
            ]),
        };
        let has = Has {
            acts: ["merge".to_string()].into(),
            ..Has::default()
        };
        compile(&source, &has).expect("the definition compiles")
    }

    /// A work the owner's request runs the writer of, paused by this pauser where one is given.
    fn requested(paused: Option<Pauser>) -> Work {
        requested_in(paused, None)
    }

    /// The same, the pause written in this batch where one is given.
    fn requested_in(paused: Option<Pauser>, batch: Option<u64>) -> Work {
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
        if let Some(by) = paused {
            work.records.push_pauses(Pause {
                paused: true,
                at: Seq(2),
                by,
                why: Some("it spent more than it may".to_string()),
                waits_for: Vec::new(),
                batch,
                waits_on_owner: false,
            });
        }
        work
    }

    #[test]
    fn a_pause_the_engine_made_is_the_owners_and_a_stalled_work_is_nobodys() {
        assert_eq!(waited_on(&requested(Some(Pauser::Engine)), false), Went::Owner);
        assert_eq!(waited_on(&requested(Some(Pauser::Person)), false), Went::Paused);
        // Nothing runs a cell of a work nothing was written to: it is stalled, which waits on no one.
        assert_eq!(waited_on(&Work::default(), false), Went::Other);
    }

    // A work whose request the writer, a cell of an agent, runs, with nothing holding it, would begin its round: that no
    // round began is the slots', where every slot is free for it in the room the walk is asked in. A cell of the engine's
    // own act takes no slot, so a wait before one is nobody's. Fails where the wait for a slot is read as any other, or a
    // cell that takes none is read as waiting for one.
    #[test]
    fn a_work_that_would_begin_a_round_of_an_agent_s_cell_that_did_not_begin_waited_for_a_slot() {
        assert_eq!(waited_on(&requested(None), false), Went::Slot);
        let flow = flow();
        with_kept(&flow, &requested(None), |kept| {
            assert!(takes_slot(kept, &decide::CellId::from("write")));
            assert!(!takes_slot(kept, &decide::CellId::from("merge")));
        });
        // The same request run by a cell that takes no slot: the walk says it would begin that, and no slot kept it.
        let act = act_flow();
        with_kept(&act, &requested(None), |kept| {
            let decision = decide::decide_in(&kept.flow.flow, &requested(None).records, Room::FREE);
            assert!(matches!(decision, Decision::Run { .. }), "{decision:?}");
        });
        assert_eq!(waited_in(&act, &requested(None), false), Went::Other);
    }

    #[test]
    fn a_pause_written_in_a_batch_is_a_pause_whoever_pressed_it_and_the_retired_pause_of_everything_is_one_too() {
        // A pause held the work, which is what it is, whether the owner pressed Pause all or the engine did as it started
        // again, in records kept before the running scope held works back: the bar draws it as it ran, though it holds
        // nothing now. The retired pause of everything, which the installation kept before the batches, is drawn the
        // same where a work lived through it.
        for by in [Pauser::Engine, Pauser::Person] {
            assert_eq!(
                waited_on(&requested_in(Some(by), Some(3)), false),
                Went::Paused,
                "{by:?}"
            );
        }
        assert_eq!(waited_on(&requested(None), true), Went::Paused);
        assert_eq!(waited_on(&requested(None), false), Went::Slot);
    }

    // A round that fails pauses its work for the owner: from its end to the round that begins as the owner lets the
    // work on, the work waited on the owner, and each round was a model's, the writer being an agent's cell.
    // A call the host could not carry out for now ran as the tools from when it was made to when it was done, but for
    // the engine's wait it was held until: nothing ran then, so that time is no stretch of the tools.
    #[test]
    fn the_wait_a_call_was_held_until_is_no_time_of_the_tools() {
        use decide::{Done, HaltId, Halted, Held, Obstacle};
        let mut work = Work::default();
        let called = |call, at| Halted {
            halt: HaltId(call),
            run: RunId(1),
            on: None,
            at: Seq(at),
        };
        work.records.extend_halted([called(2, 1), called(3, 3)]);
        work.records.extend_held([Held {
            halt: HaltId(2),
            wait: HaltId(3),
            at: Seq(2),
            obstacle: Obstacle::Limit,
        }]);
        work.records.extend_done([
            Done {
                halt: HaltId(3),
                at: Seq(4),
            },
            Done {
                halt: HaltId(2),
                at: Seq(5),
            },
        ]);
        work.halts.insert(
            HaltId(2),
            Halt::Asked(Ask::Tool {
                name: "run_tests".to_string(),
                input: String::new(),
            }),
        );
        work.moments = [(1, 1000), (3, 5000), (4, 65_000), (5, 70_000)]
            .iter()
            .map(|(from, at)| work::Moment {
                from: Seq(*from),
                at: Time(*at),
                launch: None,
                applied: None,
            })
            .collect();
        let tools = |from: u64, until: u64| Stretch {
            from: Time(from),
            until: Time(until),
            went: Went::Tools,
        };
        assert_eq!(
            ran(&work, &|_| true, Time(80_000)),
            [tools(1000, 5000), tools(65_000, 70_000)]
        );
        // A call held and not yet done: the wait under way is cut out up to now, and what came before is kept.
        work.records.change_in_place(|r| r.done.clear());
        assert_eq!(ran(&work, &|_| true, Time(20_000)), [tools(1000, 5000)]);
    }

    #[test]
    fn what_ran_is_read_from_the_records_and_what_the_work_waited_for_between_as_they_stood_then() {
        let flow = flow();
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
            spent: Spent::NOTHING,
            stopped_after_ms: None,
        };
        engine::handle(&flow, &mut work, Time(1000).into(), failed()).expect("the round fails");
        engine::handle(&flow, &mut work, Time(3000).into(), Event::Resumed).expect("the owner lets it on");
        engine::handle(&flow, &mut work, Time(4000).into(), failed()).expect("the round fails again");
        let stretches = with_kept(&flow, &work, |kept| {
            stretches(kept, &[], &[], &[], Vec::new(), Time(9000))
        });
        let stretch = |from: u64, until: u64, went: Went| Stretch {
            from: Time(from),
            until: Time(until),
            went,
        };
        assert_eq!(
            stretches,
            [
                stretch(0, 1000, Went::Model),
                stretch(3000, 4000, Went::Model),
                stretch(1000, 3000, Went::Owner)
            ]
        );
    }
    // What was decided at a place that records follow is kept for the next reading of the work's stretches and is not
    // decided again, and what was decided after the latest record is not kept, as the records that follow it change
    // what it waited for: a work the owner lets on after a reading waits on the owner no more. Fails where nothing is
    // kept (a decision put wrong in `decided` is not read back), and where what was decided after the latest record is
    // kept (it then reads as the wrong decision put in, or as the owner's wait after the letting on).
    #[test]
    fn what_was_decided_at_a_place_records_follow_is_kept_for_the_next_reading_and_the_rest_is_not() {
        let flow = flow();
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
            spent: Spent::NOTHING,
            stopped_after_ms: None,
        };
        engine::handle(&flow, &mut work, Time(1000).into(), failed()).expect("the round fails");
        engine::handle(&flow, &mut work, Time(3000).into(), Event::Resumed).expect("the owner lets it on");
        engine::handle(&flow, &mut work, Time(4000).into(), failed()).expect("the round fails again");
        let read = |work: &Work, decided: &mut Decided| {
            with_kept(&flow, work, |kept| {
                stretches_to(kept, &[], &[], &[], Vec::new(), Time(9000), Some(Time(9000)), decided)
            })
        };
        let model = |from, until| stretch(from, until, Went::Model);
        let mut decided = Decided::default();
        assert_eq!(
            read(&work, &mut decided),
            [
                model(0, 1000),
                model(3000, 4000),
                stretch(1000, 3000, Went::Owner),
                stretch(4000, 9000, Went::Owner)
            ]
        );
        // Whatever was decided at a place a record follows is read back, and nothing decided after the last record is: a
        // decision put wrong everywhere in what was kept reads back before the last record only.
        let mut put_wrong = decided.clone();
        put_wrong.by.values_mut().for_each(|went| *went = Went::Items);
        assert_eq!(
            read(&work, &mut put_wrong),
            [
                model(0, 1000),
                model(3000, 4000),
                stretch(1000, 3000, Went::Items),
                stretch(4000, 9000, Went::Owner)
            ]
        );
        // The owner lets the work on after the reading: what the stretch from the latest record on waited for is read
        // anew, the owner's wait ending at the letting on, and what came before it is as it was.
        engine::handle(&flow, &mut work, Time(5000).into(), Event::Resumed).expect("the owner lets it on again");
        let again = read(&work, &mut decided);
        assert_eq!(again, read(&work, &mut Decided::default()));
        assert!(again.contains(&stretch(4000, 5000, Went::Owner)), "{again:?}");
        assert!(!again.contains(&stretch(4000, 9000, Went::Owner)), "{again:?}");
        // Another version of the flow decided nothing that is kept.
        let mut of_another = decided.clone();
        of_another.version = Some("another".to_string());
        of_another.by.values_mut().for_each(|went| *went = Went::Items);
        assert_eq!(read(&work, &mut of_another), again);
    }

    // What a work waited for at a time is the same where the moment after the time and the round it falls in are found
    // by halving the moments and the stretches that ran, and where the moments are looked through one by one, as they must
    // be where their times go back; and no time a round ran in is a wait. Fails where a time is put in the wrong moment,
    // or in a stretch of what ran that it is outside of.
    #[test]
    fn a_wait_is_the_same_found_by_halving_the_moments_and_found_one_by_one() {
        let flow = flow();
        let work = held_back(&flow);
        with_kept(&flow, &work, |kept| {
            let mut halved = Waits::new(*kept, &[], &[], &[], Vec::new(), Time(9000));
            let mut by_one = Waits::new(*kept, &[], &[], &[], Vec::new(), Time(9000));
            assert!(halved.ordered, "the times of these moments do not go back");
            by_one.ordered = false;
            let mut waited = 0;
            for at in (0u64..9500).step_by(25).map(Time) {
                let ran_in = halved.ran.iter().any(|s| s.from <= at && at < s.until);
                let found = halved.at(at);
                assert_eq!(found, by_one.at(at), "{at:?}");
                assert_eq!(found.is_none(), ran_in || at >= halved.until.unwrap(), "{at:?}");
                waited += usize::from(found.is_some());
            }
            assert!(waited > 0, "the work waited at some time that was looked at");
        });
    }

    /// What the work waited for at each time its waits may change at, decided at each time on its own and as the bar looks
    /// at them, with how many different waits each decided.
    struct Readings {
        points: Vec<Time>,
        by_time: Vec<Option<Went>>,
        looked: Vec<Option<Went>>,
        decided_by_time: usize,
        decided_by_looking: usize,
    }

    fn read_both(
        flow: &Compiled,
        work: &Work,
        spans: &[Span],
        stops: &[StopSpan],
        turns: impl Fn() -> Vec<(WorkNumber, Vec<TurnSpan>)>,
    ) -> Readings {
        let turns = turns();
        with_kept(flow, work, |kept| {
            // The waits go on to the time the work is read at, as `stretches_to` has them where it is given one.
            let waits = || {
                let mut waits = Waits::new(*kept, spans, stops, &[], lent(&turns), Time(20_000));
                waits.until = waits.until.map(|until| until.max(Time(20_000)));
                waits
            };
            let (mut exact, mut looking) = (waits(), waits());
            let points = exact.points();
            assert_eq!(points, looking.points());
            let by_time = points.iter().map(|at| exact.at(*at)).collect();
            let looked = looking.wents(&points);
            // The stretches read by runs are those the times looked at give, joined.
            let mut by_runs = waits();
            assert_eq!(
                by_runs.wait_stretches(&distinct_times(&work.moments)),
                join(&points, &looked),
                "the stretches read by runs"
            );
            Readings {
                points,
                by_time,
                looked,
                decided_by_time: exact.decided.len(),
                decided_by_looking: looking.decided.len(),
            }
        })
    }

    // A long wait of many records is read from two of its ends, and is the wait each record would have been decided as:
    // the work here waits after its last round up to the time it is read at, with a record every ten milliseconds from
    // 10000. Fails where the looking is not what deciding each time gives, and where each time is still decided (the
    // times decided are as many as the records, not a few).
    #[test]
    fn a_long_wait_of_many_records_is_what_deciding_each_time_gives_and_is_decided_at_few_of_them() {
        let flow = flow();
        let writes: Vec<u64> = (0..120).map(|i| 10_000 + i * 10).collect();
        let work = held_back_writing(&flow, &writes);
        let read = read_both(&flow, &work, &[], &[], Vec::new);
        assert_eq!(read.looked, read.by_time);
        assert!(read.decided_by_time > 100, "{} decided by time", read.decided_by_time);
        assert!(
            read.decided_by_looking < 10,
            "{} decided by looking",
            read.decided_by_looking
        );
    }

    // A wait between two rounds is seen whatever lies in the rounds either side of it: the times of the rounds are no
    // waits, and they end a run, so the two rounds, both with records in them, do not hide the wait between them (the
    // owner's, from 1000 to 3000, with records in it too), nor the one after (held back for the agents from 3000 to 6000).
    // Fails where the two ends of the whole are looked at across a round.
    #[test]
    fn a_wait_between_two_rounds_with_records_in_each_is_seen_as_it_is_decided_at_each_time() {
        let flow = flow();
        let writes: Vec<u64> = (1..90)
            .map(|i| i * 100)
            .filter(|at| ![1000, 3000, 6000, 7000].contains(at))
            .collect();
        let work = held_back_writing(&flow, &writes);
        let read = read_both(&flow, &work, &[], &[], Vec::new);
        assert_eq!(read.looked, read.by_time);
        // Rounds and waits take turns: a time of a round, a wait, a round and a wait again.
        let mut turns: Vec<bool> = read.by_time.iter().map(Option::is_some).collect();
        turns.dedup();
        assert!(turns.len() >= 4, "the times go {turns:?} in turn");
    }

    // The bar of a work going on is read at the middle of each of its 96 cells, times that are no moment of the work, with
    // a record every hundred milliseconds in its rounds and its waits: each is what deciding that time on its own gives,
    // and the waits are decided at fewer of them than there are. Fails where a time between two moments is put in the
    // wrong place, or where each of the cells is decided.
    #[test]
    fn the_waits_at_the_middles_of_a_bars_cells_are_what_deciding_each_of_them_gives_and_are_decided_at_fewer() {
        let flow = flow();
        let writes: Vec<u64> = (1..90)
            .map(|i| i * 100)
            .filter(|at| ![1000, 3000, 6000, 7000].contains(at))
            .collect();
        let work = held_back_writing(&flow, &writes);
        with_kept(&flow, &work, |kept| {
            let waits = || Waits::new(*kept, &[], &[], &[], Vec::new(), Time(9000));
            let (mut exact, mut looking) = (waits(), waits());
            let (from, until) = (exact.from.expect("a time").0, exact.until.expect("a time").0);
            let middles: Vec<Time> = (0..96u64)
                .map(|i| Time(from + (until - from) * (2 * i + 1) / 192))
                .collect();
            let by_time: Vec<Option<Went>> = middles.iter().map(|at| exact.at(*at)).collect();
            assert_eq!(looking.wents(&middles), by_time);
            let waiting = by_time.iter().flatten().count();
            assert!(waiting > 40, "{waiting} of the cells wait");
            assert!(
                looking.decided.len() * 4 <= exact.decided.len(),
                "{} decided by looking, {} by time",
                looking.decided.len(),
                exact.decided.len()
            );
        });
    }

    // A bar is given only the times that wait, with the times of its rounds left out, and the waits either side of a round
    // are still two runs: the work here waits for the owner from 1000 to 3000, for the agents' wait from 3000 to 6000,
    // runs a round to 7000 and waits for the owner again, so that the first and the last time given are the same wait
    // and the one between them is not. Fails where a round no time given falls in does not end a run, as the wait between
    // is then taken for the owner's.
    #[test]
    fn the_waits_either_side_of_a_round_are_two_runs_where_no_time_given_falls_in_the_round() {
        let flow = flow();
        let work = held_back(&flow);
        with_kept(&flow, &work, |kept| {
            let waits = || {
                let mut waits = Waits::new(*kept, &[], &[], &[], Vec::new(), Time(20_000));
                waits.until = waits.until.map(|until| until.max(Time(20_000)));
                waits
            };
            let (mut exact, mut looking) = (waits(), waits());
            let waiting: Vec<Time> = (0..200u64)
                .map(|i| Time(i * 100))
                .filter(|at| exact.at(*at).is_some())
                .collect();
            assert!(exact.at(Time(6500)).is_none(), "a round runs from 6000 to 7000");
            let by_time: Vec<Option<Went>> = waiting.iter().map(|at| exact.at(*at)).collect();
            let kinds: std::collections::BTreeSet<Went> = by_time.iter().flatten().copied().collect();
            assert!(kinds.len() >= 2, "the work waits for {kinds:?}");
            assert_eq!(
                by_time.first(),
                by_time.last(),
                "the first and the last time given are the same wait"
            );
            assert_eq!(looking.wents(&waiting), by_time);
        });
    }

    // A pause, a stop and another work's turn inside a long wait cut it, each at its own time, and what each holds is read
    // as deciding each time reads it: the work here, whose cell takes the turn, would begin its round from 3000 to
    // 6000, with a record every hundred, the pause of everything from 4000 to 5000, a stop from 3500 to 4500 and
    // another work holding the turn from 5500 to 5800.
    #[test]
    fn a_pause_a_stop_and_a_turn_inside_a_long_wait_cut_it_and_are_what_deciding_each_time_gives() {
        let flow = flow_with("takes_turn = true\n");
        let writes: Vec<u64> = (31..60).map(|i| i * 100).collect();
        let work = held_back_writing(&flow, &writes);
        let spans = [Span {
            from: Time(4000),
            until: Some(Time(5000)),
        }];
        let stops = [StopSpan {
            from: Time(3500),
            until: Some(Time(4500)),
        }];
        let holds = || {
            project_turns(vec![TurnSpan {
                from: Time(5500),
                until: Some(Time(5800)),
                stand: Stand::Holds,
                first: false,
                leads_since: None,
            }])
        };
        let read = read_both(&flow, &work, &spans, &stops, holds);
        assert_eq!(read.looked, read.by_time);
        let at = |time: u64| {
            let place = read
                .points
                .iter()
                .position(|at| at.0 == time)
                .expect("a time looked at");
            read.looked[place]
        };
        assert_eq!(at(3500), Some(Went::Stopping));
        assert_eq!(at(4000), Some(Went::Paused));
        assert_eq!(at(5500), Some(Went::Turn));
    }

    // Where the two ends of a run are the same wait the times between are that wait, which is what is given up: a wait
    // that began and ended between them is not drawn. Where they differ, the run is cut at its middle again and again
    // down to the time the wait changed at, which is found exactly, with a few looks. Fails where a change is moved or
    // missed, or where every time is looked at.
    #[test]
    fn a_run_whose_ends_differ_is_cut_down_to_its_change_and_one_whose_ends_are_alike_is_not_looked_into() {
        let truth = |changes: &[(usize, Went)]| {
            let mut truth = vec![Went::Owner; 1000];
            for (at, went) in changes {
                truth[*at..].fill(*went);
            }
            truth
        };
        let by_looking = |truth: &[Went]| {
            let mut looks = 0;
            let mut wents = vec![None; truth.len()];
            let end = truth.len() - 1;
            fill(&mut wents, (0, truth[0]), (end, truth[end]), &mut |at| {
                looks += 1;
                truth[at]
            });
            (wents, looks)
        };
        // One wait all through: the two ends are all that is looked at.
        let alike = truth(&[]);
        let (wents, looks) = by_looking(&alike);
        assert_eq!(wents, alike.iter().map(|went| Some(*went)).collect::<Vec<_>>());
        assert_eq!(looks, 0);
        // One change, at every place it can be: found at its place, in at most ten looks (the halvings of 1000).
        for change in [1, 2, 333, 500, 501, 998, 999] {
            let one = truth(&[(change, Went::Slot)]);
            let (wents, looks) = by_looking(&one);
            assert_eq!(
                wents,
                one.iter().map(|went| Some(*went)).collect::<Vec<_>>(),
                "change at {change}"
            );
            assert!(looks <= 10, "{looks} looks for a change at {change}");
        }
        // Two changes: found where each is.
        let two = truth(&[(100, Went::Slot), (700, Went::Turn)]);
        let (wents, looks) = by_looking(&two);
        assert_eq!(wents, two.iter().map(|went| Some(*went)).collect::<Vec<_>>());
        assert!(looks <= 20, "{looks} looks for two changes");
        // A wait that began and ended between the ends, which are the same, is not seen: what the design gives up.
        let blip = truth(&[(400, Went::Paused), (410, Went::Owner)]);
        let (wents, _) = by_looking(&blip);
        assert_eq!(wents, alike.iter().map(|went| Some(*went)).collect::<Vec<_>>());
        assert_ne!(wents, blip.iter().map(|went| Some(*went)).collect::<Vec<_>>());
    }

    // The retired pause of everything holds a work that would begin a round from the time it was set, and no longer from
    // the time it was lifted, a pause not lifted holding it to the end: between, the work waited for nothing
    // that holds it. The work here, let on as the agents' wait held its round back, would begin the round all along.
    // Fails where a pause is read as holding at the time it was lifted, or not at the time it was set, or one not lifted
    // as over. Milliseconds; the one test that reads the pause of everything through its stretches.
    #[test]
    fn the_retired_pause_of_everything_holds_a_work_from_the_time_it_was_set_up_to_the_time_it_was_lifted() {
        let flow = flow();
        let work = held_back(&flow);
        let span = |from: u64, until: Option<u64>| Span {
            from: Time(from),
            until: until.map(Time),
        };
        let spans = [span(4000, Some(5000)), span(5500, None)];
        let stretches = with_kept(&flow, &work, |kept| {
            stretches(kept, &spans, &[], &[], Vec::new(), Time(9000))
        });
        assert_eq!(
            stretches,
            [
                stretch(0, 1000, Went::Model),
                stretch(6000, 7000, Went::Model),
                stretch(1000, 3000, Went::Owner),
                stretch(3000, 4000, Went::Slot),
                stretch(4000, 5000, Went::Paused),
                stretch(5000, 5500, Went::Slot),
                stretch(5500, 6000, Went::Paused),
            ]
        );
    }

    // A stop of the engine holds a work that would begin a round from the time it was asked for up to the time the
    // engine started again, as a stretch of its own, and not the pause's: what the time went to keeps the two apart,
    // though the bar draws them alike. Fails where the stop is read as holding past its end or not from its start, or
    // as a pause. Milliseconds; the one test that reads a stop through its stretches.
    #[test]
    fn a_stop_holds_a_work_from_the_time_it_was_asked_for_up_to_the_engine_s_start_after_it() {
        let flow = flow();
        let work = held_back(&flow);
        let stops = [StopSpan {
            from: Time(3500),
            until: Some(Time(4500)),
        }];
        let stretches = with_kept(&flow, &work, |kept| {
            stretches(kept, &[], &stops, &[], Vec::new(), Time(9000))
        });
        assert_eq!(
            stretches,
            [
                stretch(0, 1000, Went::Model),
                stretch(6000, 7000, Went::Model),
                stretch(1000, 3000, Went::Owner),
                stretch(3000, 3500, Went::Slot),
                stretch(3500, 4500, Went::Stopping),
                stretch(4500, 6000, Went::Slot),
            ]
        );
    }

    // Where another work of the project held the turn to check and merge, or was before it in the queue, a work that
    // would begin a round of a cell that takes it waited for it, as the walk says it in that room; a cell that takes
    // none is not held back by it. The work here is paused from 1000 to 3000 and would begin its round from then to
    // 6000. Fails where the wait is read with the turn free, or not stopped at the time the holder let go.
    #[test]
    fn a_work_that_would_begin_a_round_of_a_cell_that_takes_the_turn_waits_for_it_while_another_work_holds_it() {
        let flow = flow_with("takes_turn = true\n");
        let work = held_back(&flow);
        let at = |others: Vec<TurnSpan>| {
            with_kept(&flow, &work, |kept| {
                stretches(kept, &[], &[], &[], lent(&project_turns(others)), Time(9000))
            })
        };
        let held = |from: u64, until: Option<u64>| TurnSpan {
            from: Time(from),
            until: until.map(Time),
            stand: Stand::Holds,
            first: false,
            leads_since: None,
        };
        let rest = [
            stretch(0, 1000, Went::Model),
            stretch(6000, 7000, Went::Model),
            stretch(1000, 3000, Went::Owner),
        ];
        let with = |last: &[Stretch]| [&rest[..], last].concat();
        assert_eq!(
            at(vec![held(2000, Some(6000))]),
            with(&[stretch(3000, 6000, Went::Turn)])
        );
        // Nothing holds it: the turn is free, and no round began, which is the slots'.
        assert_eq!(at(Vec::new()), with(&[stretch(3000, 6000, Went::Slot)]));
        // Held until the holder let go before the work began, and so for no longer.
        assert_eq!(
            at(vec![held(2000, Some(4000))]),
            with(&[stretch(3000, 4000, Went::Turn), stretch(4000, 6000, Went::Slot)])
        );
        // Held from after the work was let on.
        assert_eq!(
            at(vec![held(4000, None)]),
            with(&[stretch(3000, 4000, Went::Slot), stretch(4000, 6000, Went::Turn)])
        );
        // Another work that has wanted the turn longer and has begun no round, as it waits for a slot, has the turn
        // though it holds none yet: the work waits for it. One that came to want it after, or that its own pause passes
        // over, has not, and what keeps the work from beginning its round is the slots'.
        let wants = |from: u64, since: u64, passed_over: bool| TurnSpan {
            from: Time(from),
            until: None,
            stand: Stand::Wants {
                since: Time(since),
                passed_over,
            },
            first: false,
            leads_since: None,
        };
        assert_eq!(
            at(vec![wants(2000, 2000, false)]),
            with(&[stretch(3000, 6000, Went::Turn)])
        );
        assert_eq!(
            at(vec![wants(3500, 3500, false)]),
            with(&[stretch(3000, 6000, Went::Slot)])
        );
        assert_eq!(
            at(vec![wants(2000, 2000, true)]),
            with(&[stretch(3000, 6000, Went::Slot)])
        );
    }

    // A work going on, whose bar is drawn up to now, waits for the turn after its latest entry as it did before it: no
    // entry follows to cut its records at, so they are read as they are. The work here failed its round again at 7000,
    // which paused it, was let on at 8000 and would begin the round again from then to 9000, while another work holds the
    // turn from 2000 and this one has wanted it from 3000. Fails where the records of the time after the latest entry
    // are read as none, or the work without its other records, or the turn is read as free there.
    #[test]
    fn a_work_going_on_waits_for_the_turn_after_its_latest_entry_as_before_it() {
        let flow = flow_with("takes_turn = true\n");
        let mut work = held_back(&flow);
        assert!(decide::paused(&work.records), "the second failure paused the work");
        engine::handle_held(
            &flow,
            &mut work,
            Time(8000).into(),
            Event::Resumed,
            Room::FREE,
            engine::Gate::Agents,
        )
        .expect("the owner lets the work on");
        let turns = |other: Option<TurnSpan>| {
            let wants = TurnSpan {
                from: Time(3000),
                until: None,
                stand: Stand::Wants {
                    since: Time(3000),
                    passed_over: false,
                },
                first: false,
                leads_since: None,
            };
            vec![
                (WorkNumber(2), other.into_iter().collect()),
                (WorkNumber(1), vec![wants]),
            ]
        };
        let holds = TurnSpan {
            from: Time(2000),
            until: None,
            stand: Stand::Holds,
            first: false,
            leads_since: None,
        };
        let to = |other: Option<TurnSpan>| {
            with_kept(&flow, &work, |kept| {
                stretches_to(
                    kept,
                    &[],
                    &[],
                    &[],
                    lent(&turns(other)),
                    Time(9000),
                    Some(Time(9000)),
                    &mut Decided::default(),
                )
            })
        };
        let rest = [
            stretch(0, 1000, Went::Model),
            stretch(6000, 7000, Went::Model),
            stretch(1000, 3000, Went::Owner),
        ];
        assert_eq!(
            to(Some(holds)),
            [
                &rest[..],
                &[
                    stretch(3000, 6000, Went::Turn),
                    stretch(7000, 8000, Went::Owner),
                    stretch(8000, 9000, Went::Turn)
                ]
            ]
            .concat()
        );
        // Nothing holds it: the turn is free, and no round began, which is the slots'.
        assert_eq!(
            to(None),
            [
                &rest[..],
                &[
                    stretch(3000, 6000, Went::Slot),
                    stretch(7000, 8000, Went::Owner),
                    stretch(8000, 9000, Went::Slot)
                ]
            ]
            .concat()
        );
    }

    #[test]
    fn a_cell_that_takes_no_turn_is_not_held_back_by_another_work_holding_it() {
        let flow = flow();
        let work = held_back(&flow);
        let turns = project_turns(vec![TurnSpan {
            from: Time(2000),
            until: Some(Time(6000)),
            stand: Stand::Holds,
            first: false,
            leads_since: None,
        }]);
        let got = with_kept(&flow, &work, |kept| {
            stretches(kept, &[], &[], &[], lent(&turns), Time(9000))
        });
        assert!(!got.iter().any(|s| s.went == Went::Turn), "{got:?}");
    }

    #[test]
    fn a_stop_of_the_engine_is_said_before_the_turn() {
        let flow = flow_with("takes_turn = true\n");
        let work = held_back(&flow);
        let turns = project_turns(vec![TurnSpan {
            from: Time(2000),
            until: Some(Time(6000)),
            stand: Stand::Holds,
            first: false,
            leads_since: None,
        }]);
        let stops = [StopSpan {
            from: Time(3500),
            until: Some(Time(4500)),
        }];
        let got = with_kept(&flow, &work, |kept| {
            stretches(kept, &[], &stops, &[], lent(&turns), Time(9000))
        });
        assert_eq!(
            got,
            [
                stretch(0, 1000, Went::Model),
                stretch(6000, 7000, Went::Model),
                stretch(1000, 3000, Went::Owner),
                stretch(3000, 3500, Went::Turn),
                stretch(3500, 4500, Went::Stopping),
                stretch(4500, 6000, Went::Turn),
            ]
        );
    }

    /// A stretch in which a cause every work shares held the rounds of a service, each failure given with when its round
    /// ended.
    fn outside(service: Service, from: u64, until: Option<u64>, failures: &[(u64, Failure)]) -> OutsideSpan {
        OutsideSpan {
            service,
            account: None,
            from: Time(from),
            until: until.map(Time),
            failures: (failures.iter())
                .map(|(at, failure)| OutsideFailure {
                    time: Time(*at),
                    failure: *failure,
                    why: "why it said".to_string(),
                    tried: Time(*at),
                })
                .collect(),
        }
    }

    /// The stretches of the work `held_back` makes, with these stretches of waits on the outside, as the flow decides.
    fn held_back_with(flow: &Compiled, outside: &[OutsideSpan]) -> Vec<Stretch> {
        let work = held_back(flow);
        with_kept(flow, &work, |kept| {
            stretches(kept, &[], &[], outside, Vec::new(), Time(9000))
        })
    }

    // A wait in which the agents' command line could not run is a wait on the owner from the time its first round failed
    // so up to the time the next round of an agent began, whether it stands or is over: the work here would begin its
    // round from 3000 to 6000, and the wait is said to have held from 2000 to 4500, after which nothing says what the
    // work waited for. Fails where only the wait that stands is read, or one that is over is read as not holding.
    #[test]
    fn a_wait_in_which_the_command_line_could_not_run_is_a_wait_on_the_owner_while_it_lasted_and_nothing_after() {
        let flow = flow();
        let wait = |from: u64, until: Option<u64>| outside(Service::Agents, from, until, &[(from, Failure::CannotRun)]);
        let ran = [stretch(0, 1000, Went::Model), stretch(6000, 7000, Went::Model)];
        let with = |waited: &[Stretch]| [&ran[..], waited].concat();
        assert_eq!(
            held_back_with(&flow, &[wait(2000, Some(4500))]),
            with(&[stretch(1000, 4500, Went::Owner), stretch(4500, 6000, Went::Slot)])
        );
        // Nothing says it held: the pause the engine made, then the slots'.
        assert_eq!(
            held_back_with(&flow, &[]),
            with(&[stretch(1000, 3000, Went::Owner), stretch(3000, 6000, Went::Slot)])
        );
        // The wait that stands has no end.
        assert_eq!(
            held_back_with(&flow, &[wait(4000, None)]),
            with(&[
                stretch(1000, 3000, Went::Owner),
                stretch(3000, 4000, Went::Slot),
                stretch(4000, 6000, Went::Owner)
            ])
        );
    }

    // While a cause every work shares held the rounds of agents, each cause is what the work waited for, and no wait for a
    // slot whatever the slots were: the work here would begin its round from 3000 to 6000, and the stretch said to have
    // held is from 2000 to 4500, or from 4000 with no end. Fails where such a wait is read as a wait for a slot or as
    // nobody's, or one cause as another, or one still standing as over.
    #[test]
    fn a_wait_in_which_a_shared_cause_held_every_round_is_that_cause_while_it_lasted_and_no_wait_for_a_slot() {
        let flow = flow();
        let ran = [stretch(0, 1000, Went::Model), stretch(6000, 7000, Went::Model)];
        let with = |waited: &[Stretch]| [&ran[..], waited].concat();
        for (failure, went) in [
            (Failure::UsageLimit, Went::UnknownWait),
            (Failure::Offline, Went::Offline),
            (Failure::Unavailable, Went::Unavailable),
        ] {
            let wait = |from: u64, until: Option<u64>| outside(Service::Agents, from, until, &[(from, failure)]);
            assert_eq!(
                held_back_with(&flow, &[wait(2000, Some(4500))]),
                with(&[
                    stretch(1000, 3000, Went::Owner),
                    stretch(3000, 4500, went),
                    stretch(4500, 6000, Went::Slot)
                ]),
                "{failure:?}"
            );
            // The wait that stands has no end.
            assert_eq!(
                held_back_with(&flow, &[wait(4000, None)]),
                with(&[
                    stretch(1000, 3000, Went::Owner),
                    stretch(3000, 4000, Went::Slot),
                    stretch(4000, 6000, went)
                ]),
                "{failure:?}"
            );
        }
        // Nothing held every round: the whole of it is the slots'.
        assert_eq!(
            held_back_with(&flow, &[]),
            with(&[stretch(1000, 3000, Went::Owner), stretch(3000, 6000, Went::Slot)])
        );
    }

    // One stretch holds the rounds for the cause of its latest failure by the time asked: here a wait for want of the
    // network, which a command line that could not run followed at 3500 and so held until 4500.
    #[test]
    fn a_stretch_of_several_failures_is_the_cause_of_the_latest_one_that_ended_by_the_time() {
        let flow = flow();
        let span = outside(
            Service::Agents,
            2000,
            Some(4500),
            &[(2000, Failure::Offline), (3500, Failure::CannotRun)],
        );
        assert_eq!(
            held_back_with(&flow, &[span]),
            [
                stretch(0, 1000, Went::Model),
                stretch(6000, 7000, Went::Model),
                stretch(1000, 3000, Went::Owner),
                stretch(3000, 3500, Went::Offline),
                stretch(3500, 4500, Went::Owner),
                stretch(4500, 6000, Went::Slot),
            ]
        );
    }

    // A pause, a stop of the engine and the turn of the project are what a work waited for first where a cause every work
    // shares held its rounds too: the pause of everything from 4000 to 5000 and a stop from 3500 to 4500 inside a wait
    // for the usage limit from 2000 to 6000, and the turn held by another work from 2000 to 6000 in the same wait.
    // Fails where the outside is read before one of them.
    #[test]
    fn what_holds_a_work_first_is_said_before_a_wait_on_the_outside() {
        let flow = flow();
        let work = held_back(&flow);
        let limit = [outside(
            Service::Agents,
            2000,
            Some(6000),
            &[(2000, Failure::UsageLimit)],
        )];
        let ran = [stretch(0, 1000, Went::Model), stretch(6000, 7000, Went::Model)];
        let with = |waited: &[Stretch]| [&ran[..], waited].concat();
        let spans = [Span {
            from: Time(4000),
            until: Some(Time(5000)),
        }];
        let paused = with_kept(&flow, &work, |kept| {
            stretches(kept, &spans, &[], &limit, Vec::new(), Time(9000))
        });
        assert_eq!(
            paused,
            with(&[
                stretch(1000, 3000, Went::Owner),
                stretch(3000, 4000, Went::UnknownWait),
                stretch(4000, 5000, Went::Paused),
                stretch(5000, 6000, Went::UnknownWait),
            ])
        );
        let stops = [StopSpan {
            from: Time(3500),
            until: Some(Time(4500)),
        }];
        let stopped = with_kept(&flow, &work, |kept| {
            stretches(kept, &[], &stops, &limit, Vec::new(), Time(9000))
        });
        assert_eq!(
            stopped,
            with(&[
                stretch(1000, 3000, Went::Owner),
                stretch(3000, 3500, Went::UnknownWait),
                stretch(3500, 4500, Went::Stopping),
                stretch(4500, 6000, Went::UnknownWait),
            ])
        );
        let takes_turn = flow_with("takes_turn = true\n");
        let work = held_back(&takes_turn);
        let turns = project_turns(vec![TurnSpan {
            from: Time(2000),
            until: Some(Time(6000)),
            stand: Stand::Holds,
            first: false,
            leads_since: None,
        }]);
        let turned = with_kept(&takes_turn, &work, |kept| {
            stretches(kept, &[], &[], &limit, lent(&turns), Time(9000))
        });
        assert_eq!(
            turned,
            with(&[stretch(1000, 3000, Went::Owner), stretch(3000, 6000, Went::Turn)])
        );
    }

    // The rounds of the agents' service and of the acts' host are held by each their own stretches: a work that would
    // begin a round of an agent is held by the agents' cause alone, one that would begin an act by the host's alone, and
    // where both stood at once each reads its own. Fails where one service's stretch holds a round of the other.
    #[test]
    fn a_cell_waits_on_the_outside_of_its_own_service_alone() {
        let flow = flow();
        let agents = [outside(
            Service::Agents,
            3500,
            Some(4500),
            &[(3500, Failure::UsageLimit)],
        )];
        let host = outside(Service::Host, 2000, Some(6000), &[(2000, Failure::Offline)]);
        let both = [agents[0].clone(), host];
        assert_eq!(
            held_back_with(&flow, &both),
            [
                stretch(0, 1000, Went::Model),
                stretch(6000, 7000, Went::Model),
                stretch(1000, 3000, Went::Owner),
                stretch(3000, 3500, Went::Slot),
                stretch(3500, 4500, Went::UnknownWait),
                stretch(4500, 6000, Went::Slot),
            ]
        );
        // An act is held by the host's alone, and an agent's round by the agents'.
        let held_by = |flow: &Compiled, outside: Outside| {
            let work = requested(None);
            with_kept(flow, &work, |kept| {
                waited(
                    kept,
                    None,
                    owner::Shared::default(),
                    false,
                    false,
                    outside,
                    Room::FREE,
                    &mut None,
                )
            })
        };
        let act = act_flow();
        let (agents, host) = (Some(Went::UsageLimit), Some(Went::Offline));
        assert_eq!(held_by(&act, Outside { agents, host }), Went::Offline);
        assert_eq!(held_by(&act, Outside { agents, host: None }), Went::Other);
        assert_eq!(held_by(&flow, Outside { agents, host }), Went::UsageLimit);
        assert_eq!(held_by(&flow, Outside { agents: None, host }), Went::Slot);
    }

    // Where a work first comes to run before its first round begins, its time begins there, and what it waited for in
    // between is drawn as the rest is. Here the work's item stood outside the running scope from 500, a request was
    // written at 1000, and the item came to run at 3000, while the agents' wait held its round back until 6000. A
    // reading through 4000 sees a wait from 3000, before anything ran. A reading without a later end has no stretches
    // until a round begins. Fails where the time the item stood outside the scope before it first ran is the work's,
    // or the time from where it came to run until its first round is not.
    #[test]
    fn a_works_time_begins_where_it_first_came_to_run() {
        let flow = scoped_flow();
        let mut work = Work::default();
        let held = |work: &mut Work, at: u64, event: Event, gate: engine::Gate| {
            engine::handle_held(&flow, work, Time(at).into(), event, decide::Room::FREE, gate).expect("it is taken")
        };
        let running = |value: &str| Event::Wrote {
            block: "running".into(),
            by: Outsider::Outside,
            content: format!("The item is {value}."),
            matters: true,
            value: Some(value.to_string()),
        };
        held(&mut work, 500, running(crate::OUT), engine::Gate::Open);
        let wrote = Event::Wrote {
            block: "request".into(),
            by: Outsider::Person,
            content: "Greet.".to_string(),
            matters: true,
            value: None,
        };
        held(&mut work, 1000, wrote, engine::Gate::Open);
        held(&mut work, 3000, running(crate::RUNNING_NOW), engine::Gate::Agents);
        let none = with_kept(&flow, &work, |kept| {
            stretches(kept, &[], &[], &[], Vec::new(), Time(9000))
        });
        assert!(none.is_empty(), "no round began: {none:?}");
        let before_round = with_kept(&flow, &work, |kept| {
            stretches_to(
                kept,
                &[],
                &[],
                &[],
                Vec::new(),
                Time(4000),
                Some(Time(4000)),
                &mut Decided::default(),
            )
        });
        assert_eq!(before_round, [stretch(3000, 4000, Went::Slot)]);
        let effects = held(&mut work, 6000, Event::Look, engine::Gate::Open);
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
            spent: Spent::NOTHING,
            stopped_after_ms: None,
        };
        engine::handle(&flow, &mut work, Time(7000).into(), failed).expect("the round fails");
        let got = with_kept(&flow, &work, |kept| {
            stretches(kept, &[], &[], &[], Vec::new(), Time(9000))
        });
        assert_eq!(got, [stretch(6000, 7000, Went::Model), stretch(3000, 6000, Went::Slot)]);
    }

    // What the engine held back for the host is read from the records of the hold: a call of a tool from the wait the
    // engine made to its result, by what kept the host from carrying it out, and a round of an act that the host only
    // kept from running for now from the end of that round to the beginning of the run's next, or to now where none
    // began. Fails where a call or a round held is left out, or its cause is another, or its end is not the next round's.
    #[test]
    fn the_waits_the_engine_made_for_the_host_are_read_from_the_records_of_the_hold_by_what_kept_it() {
        use decide::{Done, Halted, Held, Hindrance, Returned, Round};
        let mut work = Work::default();
        let called = |call, at| Halted {
            halt: HaltId(call),
            run: RunId(1),
            on: None,
            at: Seq(at),
        };
        work.records.extend_halted([called(2, 1), called(3, 3)]);
        work.records.extend_held([Held {
            halt: HaltId(2),
            wait: HaltId(3),
            at: Seq(2),
            obstacle: Obstacle::Fault,
        }]);
        work.records.extend_done([Done {
            halt: HaltId(3),
            at: Seq(4),
        }]);
        // A round of an act that the host kept from running for now, whose run's next round began later, and one that no
        // round of its run follows.
        work.records.extend_rounds([
            Round {
                run: RunId(2),
                at: Seq(5),
            },
            Round {
                run: RunId(2),
                at: Seq(8),
            },
            Round {
                run: RunId(3),
                at: Seq(9),
            },
        ]);
        work.records.extend_returned([
            Returned {
                run: RunId(2),
                at: Seq(6),
                ended: decide::Ending::CameBack,
                calls_line: None,
                failed: None,
            },
            Returned {
                run: RunId(3),
                at: Seq(10),
                ended: decide::Ending::CameBack,
                calls_line: None,
                failed: None,
            },
        ]);
        let held_back = |obstacle| Back::Failed {
            why: "held".to_string(),
            failure: Failure::Held,
            resets: None,
            hindrance: Some(Hindrance { obstacle, retry: None }),
            outside: Vec::new(),
        };
        work.back = BTreeMap::from([
            ((RunId(2), 1), std::sync::Arc::new(held_back(Obstacle::NoRunner))),
            ((RunId(3), 1), std::sync::Arc::new(held_back(Obstacle::Network))),
        ])
        .into();
        work.moments = [
            (1, 1000),
            (3, 5000),
            (4, 65_000),
            (5, 70_000),
            (6, 71_000),
            (8, 90_000),
            (9, 91_000),
            (10, 92_000),
        ]
        .iter()
        .map(|(from, at)| work::Moment {
            from: Seq(*from),
            at: Time(*at),
            launch: None,
            applied: None,
        })
        .collect();
        assert_eq!(
            held_waits(&work, Time(100_000)),
            [
                (Time(5000), Time(65_000), Went::HostFault),
                (Time(71_000), Time(90_000), Went::NoRunner),
                (Time(92_000), Time(100_000), Went::Offline),
            ]
        );
        assert_eq!(no_machine_since(&work), None, "the latest run waits for the network");
        // The engine's wait for a call under way is counted to now.
        work.records.change_in_place(|r| r.done.clear());
        assert_eq!(
            held_waits(&work, Time(20_000)).first(),
            Some(&(Time(5000), Time(20_000), Went::HostFault))
        );
    }

    // A run no machine takes waits since the first of its tries in a row that found none, the try under way among them,
    // and no longer once one ended in another way.
    #[test]
    fn a_run_no_machine_takes_waits_since_the_first_try_in_a_row_that_found_none() {
        let mut work = Work::default();
        let run = RunId(2);
        let failed = |obstacle| {
            std::sync::Arc::new(Back::Failed {
                why: "held".to_string(),
                failure: Failure::Held,
                resets: None,
                hindrance: Some(decide::Hindrance { obstacle, retry: None }),
                outside: Vec::new(),
            })
        };
        work.records
            .extend_rounds([1, 3, 5, 7].map(|at| decide::Round { run, at: Seq(at) }));
        work.records.extend_returned([2, 4, 6].map(|at| decide::Returned {
            run,
            at: Seq(at),
            ended: decide::Ending::CameBack,
            calls_line: None,
            failed: None,
        }));
        work.moments = (1..8)
            .map(|n| work::Moment {
                from: Seq(n),
                at: Time(n * 1000),
                launch: None,
                applied: None,
            })
            .collect();
        for (last, since) in [(Obstacle::NoRunner, Some(Time(4000))), (Obstacle::Fault, None)] {
            work.back = BTreeMap::from([
                ((run, 1), failed(Obstacle::Fault)),
                ((run, 2), failed(Obstacle::NoRunner)),
                ((run, 3), failed(last)),
            ])
            .into();
            assert_eq!(no_machine_since(&work), since);
        }
    }

    // What the engine held back for the host is what the work waited for in it: here a call of a tool held from 5000 to
    // 65_000, and the tools' time on either side of it. Fails where the held time is the tools', or another wait.
    #[test]
    fn a_call_the_engine_held_for_the_host_is_a_wait_on_the_host_between_the_tools_time() {
        use decide::{Done, Halted, Held};
        let mut work = Work::default();
        let called = |call, at| Halted {
            halt: HaltId(call),
            run: RunId(1),
            on: None,
            at: Seq(at),
        };
        work.records.extend_halted([called(2, 1), called(3, 3)]);
        work.records.extend_held([Held {
            halt: HaltId(2),
            wait: HaltId(3),
            at: Seq(2),
            obstacle: Obstacle::Limit,
        }]);
        work.records.extend_done([
            Done {
                halt: HaltId(3),
                at: Seq(4),
            },
            Done {
                halt: HaltId(2),
                at: Seq(5),
            },
        ]);
        work.halts.insert(
            HaltId(2),
            Halt::Asked(Ask::Tool {
                name: "run_tests".to_string(),
                input: String::new(),
            }),
        );
        work.moments = [(1, 1000), (3, 5000), (4, 65_000), (5, 70_000)]
            .iter()
            .map(|(from, at)| work::Moment {
                from: Seq(*from),
                at: Time(*at),
                launch: None,
                applied: None,
            })
            .collect();
        let got = with_kept(&flow(), &work, |kept| {
            stretches(kept, &[], &[], &[], Vec::new(), Time(80_000))
        });
        assert_eq!(
            got,
            [
                stretch(1000, 5000, Went::Tools),
                stretch(65_000, 70_000, Went::Tools),
                stretch(5000, 65_000, Went::HostLimit),
            ]
        );
    }

    // What the engine held back for the host is what the work waited for in it before anything else that stood then. The
    // work of `held_back` would begin its round from 3000 to 6000 and waits there for a slot; a call the engine held from
    // 3500 to 5500 is a wait on the host in all of that time, though the owner paused everything from 4000 to 5000, the
    // engine was stopped from 4500 to 5200 and a usage limit held the agents' rounds from 3600 to 4000. The call's records
    // follow the work's own, with moments of their own, so that the walk decides the work as `held_back` has it. Fails
    // where the hold is read after the retired pause of everything, a stop of the engine or a wait on the outside.
    #[test]
    fn a_call_the_engine_held_is_a_wait_on_the_host_whatever_else_stood_in_it() {
        use decide::{Done, Halted, Held};
        let flow = flow();
        let mut work = held_back(&flow);
        let base = work.tick().0;
        work.records.push_halted(Halted {
            halt: HaltId(900),
            run: RunId(1),
            on: None,
            at: Seq(base),
        });
        work.records.push_held(Held {
            halt: HaltId(899),
            wait: HaltId(900),
            at: Seq(base + 1),
            obstacle: Obstacle::Limit,
        });
        work.records.push_done(Done {
            halt: HaltId(900),
            at: Seq(base + 2),
        });
        work.moments.push(work::Moment {
            from: Seq(base),
            at: Time(3500),
            launch: None,
            applied: None,
        });
        work.moments.push(work::Moment {
            from: Seq(base + 2),
            at: Time(5500),
            launch: None,
            applied: None,
        });
        let everything = [Span {
            from: Time(4000),
            until: Some(Time(5000)),
        }];
        let stops = [StopSpan {
            from: Time(4500),
            until: Some(Time(5200)),
        }];
        let limit = [outside(
            Service::Agents,
            3600,
            Some(4000),
            &[(3600, Failure::UsageLimit)],
        )];
        let got = with_kept(&flow, &work, |kept| {
            stretches(kept, &everything, &stops, &limit, Vec::new(), Time(9000))
        });
        let mut waits: Vec<Stretch> = got.into_iter().filter(|s| s.went != Went::Model).collect();
        waits.sort_by_key(|s| s.from);
        let mut joined: Vec<Stretch> = Vec::new();
        for s in waits {
            match joined.last_mut() {
                Some(last) if last.until == s.from && last.went == s.went => last.until = s.until,
                _ => joined.push(s),
            }
        }
        assert_eq!(
            joined,
            [
                stretch(1000, 3000, Went::Owner),
                stretch(3000, 3500, Went::Slot),
                stretch(3500, 5500, Went::HostLimit),
                stretch(5500, 6000, Went::Slot),
            ]
        );
    }

    // What waited for a run of the project's CI: a call of a tool, and a round, that a run was read for, by what asked for
    // it, as the tools' time of each less the engine's wait for the host, and nothing named: a call no run was read for is
    // not one, and a call or round under way is told so. Fails where a call is counted that no run was read for, or the
    // wait the engine made for the host is counted, or the round of an engine's cell is left out.
    #[test]
    fn what_a_call_or_a_round_waited_for_a_run_of_the_ci_is_told_by_what_asked_for_the_run() {
        use decide::{Done, Halted, Held, Obstacle, Returned, Round};
        use work::{Reading, Timed};
        let mut work = Work::default();
        let called = |call, at| Halted {
            halt: HaltId(call),
            run: RunId(1),
            on: None,
            at: Seq(at),
        };
        work.records.extend_halted([called(2, 1), called(3, 3), called(4, 6)]);
        work.records.extend_held([Held {
            halt: HaltId(2),
            wait: HaltId(3),
            at: Seq(2),
            obstacle: Obstacle::Limit,
        }]);
        let done = |call, at| Done {
            halt: HaltId(call),
            at: Seq(at),
        };
        work.records.extend_done([done(3, 4), done(2, 5), done(4, 7)]);
        for call in [2, 4] {
            work.halts.insert(
                HaltId(call),
                Halt::Asked(Ask::Tool {
                    name: "a_tool".to_string(),
                    input: String::new(),
                }),
            );
        }
        work.records.extend_rounds([Round {
            run: RunId(2),
            at: Seq(8),
        }]);
        work.records.extend_returned([Returned {
            run: RunId(2),
            at: Seq(9),
            ended: decide::Ending::CameBack,
            calls_line: None,
            failed: None,
        }]);
        work.moments = [
            (1, 1000),
            (3, 5000),
            (4, 65_000),
            (5, 70_000),
            (6, 71_000),
            (7, 72_000),
            (8, 73_000),
            (9, 80_000),
        ]
        .iter()
        .map(|(from, at)| work::Moment {
            from: Seq(*from),
            at: Time(*at),
            launch: None,
            applied: None,
        })
        .collect();
        let reading = |asking: &str| Timed {
            at: Seq(10),
            reading: Reading {
                asking: asking.to_string(),
                source: work::Source::Fast,
                commit: "c".to_string(),
                workflow: "w.yml".to_string(),
                again: 0,
                slice: 0,
                measure: String::new(),
                base: None,
                steps: Vec::new(),
                run: None,
                picked: None,
                jobs: Vec::new(),
                tests: Vec::new(),
                measured_slice: None,
            },
        };
        // A run was read for call 2 and for the first round of run 2; none for call 4.
        work.timed = vec![reading("call/2"), reading("run/2/round/1")].into();
        let tools = |from: u64, until: u64| Stretch {
            from: Time(from),
            until: Time(until),
            went: Went::Tools,
        };
        let waits: Vec<(Stretch, bool)> = ci_waits(&work, Time(90_000));
        assert_eq!(
            waits,
            [
                // Call 2: the engine's wait for the host, from 5000 to 65_000, is no time of the tools.
                (tools(1000, 5000), true),
                (tools(65_000, 70_000), true),
                (tools(73_000, 80_000), true),
            ]
        );
        // A measurement's run is a run of the CI like another: a call that only a measurement was read for waited for CI.
        let mut measured = reading("call/2");
        measured.reading.source = work::Source::Measure;
        measured.reading.measure = "rust-build".to_string();
        work.timed = vec![measured].into();
        assert_eq!(
            ci_waits(&work, Time(90_000)),
            [(tools(1000, 5000), true), (tools(65_000, 70_000), true)]
        );
        // No run was read for any: nothing waited for CI.
        work.timed.clear();
        assert!(ci_waits(&work, Time(90_000)).is_empty());
    }

    /// A stretch of the work's time, in milliseconds.
    fn stretch(from: u64, until: u64, went: Went) -> Stretch {
        Stretch {
            from: Time(from),
            until: Time(until),
            went,
        }
    }

    /// A work whose round failed, paused it, and was let on at 3000 while the agents' wait held its round back, then
    /// began the round at 6000 and failed again at 7000: from 3000 to 6000 it would begin the round all along.
    fn held_back(flow: &Compiled) -> Work {
        held_back_writing(flow, &[])
    }

    /// The same work, the request written again at each of these times, in order: a record in a round, in a wait, or
    /// after the last round, each a time the work's waits may change at.
    fn held_back_writing(flow: &Compiled, writes: &[u64]) -> Work {
        let mut work = Work::default();
        let wrote = |content: String| Event::Wrote {
            block: "request".into(),
            by: Outsider::Person,
            content,
            matters: true,
            value: None,
        };
        let effects =
            engine::handle(flow, &mut work, Time(0).into(), wrote("Greet.".to_string())).expect("the request is taken");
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
            spent: Spent::NOTHING,
            stopped_after_ms: None,
        };
        let held = |work: &mut Work, at: u64, event: Event, gate: engine::Gate| {
            engine::handle_held(flow, work, Time(at).into(), event, decide::Room::FREE, gate).expect("it is taken")
        };
        let mut writes: std::collections::VecDeque<u64> = writes.iter().copied().collect();
        // The writes before this time, held back while the agents' wait holds the round, which it does from 3000 to 6000.
        let mut write_before = |work: &mut Work, until: u64| {
            while let Some(at) = writes.front().copied().filter(|at| *at < until) {
                writes.pop_front();
                let gate = match at {
                    3000..6000 => engine::Gate::Agents,
                    _ => engine::Gate::Open,
                };
                held(work, at, wrote(format!("Greet at {at}.")), gate);
            }
        };
        write_before(&mut work, 1000);
        engine::handle(flow, &mut work, Time(1000).into(), failed()).expect("the round fails");
        write_before(&mut work, 3000);
        held(&mut work, 3000, Event::Resumed, engine::Gate::Agents);
        write_before(&mut work, 6000);
        held(&mut work, 6000, Event::Look, engine::Gate::Open);
        write_before(&mut work, 7000);
        engine::handle(flow, &mut work, Time(7000).into(), failed()).expect("the round fails again");
        write_before(&mut work, u64::MAX);
        work
    }

    /// What the driver keeps of the work as its records grow, caught up with them as they stand.
    fn tally_of(work: &Work) -> Tally {
        let mut tally = Tally::default();
        tally.catch_up(
            (Some("1"), work.readings.len()),
            work,
            (&|_| None, &|_, _| crate::versions::RoundLine::BeforeVersions),
            &|cell| Some(cell.clone()),
            &|_, model| model.to_string(),
        );
        tally
    }

    /// Of what ran and what was held, as the whole reading gives them, each stretch that ends at or after `since`, in
    /// order: what a reading from `since` on gives.
    #[allow(clippy::type_complexity)]
    fn whole_since(
        ran: Vec<Stretch>,
        held: Vec<(Time, Time, Went)>,
        since: Time,
    ) -> (Vec<Stretch>, Vec<(Time, Time, Went)>) {
        let key = |s: &Stretch| (s.from, s.until, s.went);
        let mut ran: Vec<Stretch> = ran.into_iter().filter(|s| s.until >= since).collect();
        ran.sort_by_key(key);
        (ran, held.into_iter().filter(|(_, until, _)| *until >= since).collect())
    }

    /// A work of `days` runs of `write`, each a round on a day of its own, which called a tool and was held for the host
    /// for a while: the run begins at the day's start, its round from the first to the fourth hour, the call from the
    /// second to the third, held from a quarter past to half past; and a round of the merge, an act the host kept from
    /// running, from the fifth to the sixth hour, its run's next round beginning the next day.
    fn days_of_work(days: u64) -> Work {
        use decide::{Done, Halted, Held, Hindrance, Returned, Round, Started};

        let hour = 3_600_000;
        let mut work = Work::default();
        let mut place = 0;
        let mut at = |work: &mut Work, time: u64| {
            place += 1;
            work.moments.push(work::Moment {
                from: Seq(place),
                at: Time(time),
                launch: None,
                applied: None,
            });
            Seq(place)
        };
        for day in 0..days {
            let start = day * 24 * hour;
            let (run, merge) = (RunId(2 * day + 1), RunId(2 * day + 2));
            let begun = at(&mut work, start);
            work.records.push_started(Started {
                run,
                cell: "write".into(),
                at: begun,
                because: Vec::new(),
                basis: Default::default(),
            });
            let round = at(&mut work, start + hour);
            work.records.push_rounds(Round { run, at: round });
            work.given.insert((run, 1), work::Given::Task);
            let (call, wait) = (HaltId(4 * day + 1), HaltId(4 * day + 2));
            let made = at(&mut work, start + 2 * hour);
            work.records.push_halted(Halted {
                halt: call,
                run,
                on: None,
                at: made,
            });
            work.halts.insert(
                call,
                Halt::Asked(Ask::Tool {
                    name: "run_tests".to_string(),
                    input: String::new(),
                }),
            );
            let waits = at(&mut work, start + 2 * hour + hour / 4);
            work.records.push_halted(Halted {
                halt: wait,
                run,
                on: None,
                at: waits,
            });
            work.records.push_held(Held {
                halt: call,
                wait,
                at: waits,
                obstacle: Obstacle::Limit,
            });
            let waited = at(&mut work, start + 2 * hour + hour / 2);
            work.records.push_done(Done { halt: wait, at: waited });
            let done = at(&mut work, start + 3 * hour);
            work.records.push_done(Done { halt: call, at: done });
            let returned = at(&mut work, start + 4 * hour);
            work.records.push_returned(Returned {
                run,
                at: returned,
                calls_line: None,
                ended: decide::Ending::CameBack,
                failed: None,
            });
            work.spent.insert((run, 1), Spent::NOTHING);
            let begun = at(&mut work, start + 5 * hour);
            work.records.push_started(Started {
                run: merge,
                cell: "merge".into(),
                at: begun,
                because: Vec::new(),
                basis: Default::default(),
            });
            let round = at(&mut work, start + 5 * hour);
            work.records.push_rounds(Round { run: merge, at: round });
            work.given.insert((merge, 1), work::Given::Task);
            let returned = at(&mut work, start + 6 * hour);
            work.records.push_returned(Returned {
                run: merge,
                at: returned,
                calls_line: None,
                ended: decide::Ending::Failed,
                failed: None,
            });
            work.spent.insert((merge, 1), Spent::NOTHING);
            work.back.insert(
                (merge, 1),
                Back::Failed {
                    why: "held".to_string(),
                    failure: Failure::Held,
                    resets: None,
                    hindrance: Some(Hindrance {
                        obstacle: Obstacle::NoRunner,
                        retry: None,
                    }),
                    outside: Vec::new(),
                }
                .into(),
            );
            if day + 1 < days {
                let again = at(&mut work, start + 24 * hour - hour);
                work.records.push_rounds(Round { run: merge, at: again });
                work.given.insert((merge, 2), work::Given::Task);
                let returned = at(&mut work, start + 24 * hour - hour / 2);
                work.records.push_returned(Returned {
                    run: merge,
                    at: returned,
                    calls_line: None,
                    ended: decide::Ending::CameBack,
                    failed: None,
                });
                work.spent.insert((merge, 2), Spent::NOTHING);
            }
        }
        work
    }

    // What ran and what was held for the host from a time on, read through what the driver keeps of the work, is what
    // the whole reading gives from that time on: rounds and calls that began before it and ended after, a call cut
    // where the engine held it, a round of an act held until its run's next round, and what is under way now. Fails
    // where a stretch that ends after the time is left out, or one is cut otherwise than the whole reading cuts it.
    #[test]
    fn what_ran_and_was_held_from_a_time_on_is_what_the_whole_reading_gives_from_then() {
        let hour = 3_600_000;
        let work = days_of_work(4);
        let tally = tally_of(&work);
        let model = |run: RunId| run.0 % 2 == 1;
        let now = Time(4 * 24 * hour);
        for since in [
            0,
            hour / 2,
            2 * hour + hour / 3,
            5 * hour + hour / 2,
            30 * hour,
            3 * 24 * hour + 7 * hour,
            now.0,
        ] {
            let since = Time(since);
            let read = since_reading(&work, &tally, &model, now, since);
            let mut ran = read.0.clone();
            ran.sort_by_key(|s| (s.from, s.until, s.went));
            let whole = whole_since(super::ran(&work, &model, now), held_waits(&work, now), since);
            assert_eq!((ran, read.1), whole, "from {}", since.0);
        }
        // A round under way now, and a call with no result yet, are read to now.
        let mut open = work.clone();
        open.records.change_in_place(|r| r.returned.pop());
        open.records.change_in_place(|r| r.done.pop());
        let tally = tally_of(&open);
        let since = Time(3 * 24 * hour);
        let read = since_reading(&open, &tally, &model, now, since);
        let mut ran = read.0.clone();
        ran.sort_by_key(|s| (s.from, s.until, s.went));
        assert_eq!(
            (ran, read.1),
            whole_since(super::ran(&open, &model, now), held_waits(&open, now), since)
        );
    }

    // Records whose lists are out of the order of their places, their moments in order, are read whole from a time on,
    // by every reader that reads from a time on: halved, the round of run 1, which began and came back after the time but
    // is listed before the round of run 2, which ended before it, would be left out. Fails where a reading from a time
    // on halves lists that are not in order.
    #[test]
    fn records_out_of_the_order_of_their_places_are_read_whole_from_a_time_on() {
        use decide::{Returned, Round, Started};

        let mut work = Work::default();
        for place in 1..=10 {
            work.moments.push(work::Moment {
                from: Seq(place),
                at: Time(1_000 * place),
                launch: None,
                applied: None,
            });
        }
        for (run, started) in [(1, 1), (2, 2)] {
            work.records.push_started(Started {
                run: RunId(run),
                cell: "write".into(),
                at: Seq(started),
                because: Vec::new(),
                basis: Default::default(),
            });
            work.given.insert((RunId(run), 1), work::Given::Task);
            work.spent.insert((RunId(run), 1), Spent::NOTHING);
        }
        for (run, began, returned) in [(1, 8, 9), (2, 3, 4)] {
            work.records.push_rounds(Round {
                run: RunId(run),
                at: Seq(began),
            });
            work.records.push_returned(Returned {
                run: RunId(run),
                at: Seq(returned),
                calls_line: None,
                ended: decide::Ending::CameBack,
                failed: None,
            });
        }
        assert!(!work.records.orderly());
        let tally = tally_of(&work);
        let model = |_: RunId| true;
        let (now, since) = (Time(20_000), Time(5_000));
        let read = since_reading(&work, &tally, &model, now, since);
        let whole = whole_since(super::ran(&work, &model, now), held_waits(&work, now), since);
        assert_eq!(read, whole);
        assert_eq!(
            ran_since(&work, &tally, &model, now, since),
            [Stretch {
                from: Time(8_000),
                until: Time(9_000),
                went: Went::Model,
            }]
        );
        // The waits read from the time on begin where the work's first round did, run 2's at 3000, though run 1's is
        // listed first, and say what the whole reading says between the two rounds. The work's flow has the block of
        // whether its item runs, which no version says, so that the work came to run nowhere before its first round.
        let flow = scoped_flow();
        with_kept(&flow, &work, |kept| {
            let mut since = Waits::since(*kept, &tally, &[], &[], &[], Vec::new(), now, since);
            let mut whole = Waits::new(*kept, &[], &[], &[], Vec::new(), now);
            assert_eq!((since.from, since.until), (Some(Time(3_000)), Some(Time(9_000))));
            assert_eq!((since.from, since.until), (whole.from, whole.until));
            for at in [2_000, 4_500, 6_000, 8_500] {
                assert_eq!(since.at(Time(at)), whole.at(Time(at)), "at {at}");
            }
        });
    }

    // What the work waited for at a time from `since` on is the same read from `since` as read whole: a work whose round
    // failed and paused it, let on later, its waits read at every hundredth second. Fails where what holds the work at a
    // time is read from what the reading from `since` left out.
    #[test]
    fn what_a_work_waited_for_from_a_time_on_is_what_the_whole_reading_says_then() {
        let flow = flow();
        let work = held_back(&flow);
        let tally = tally_of(&work);
        with_kept(&flow, &work, |kept| {
            for since in [0, 2500, 4000, 6500] {
                let now = Time(9000);
                let mut whole = Waits::new(*kept, &[], &[], &[], Vec::new(), now);
                let mut read = Waits::since(*kept, &tally, &[], &[], &[], Vec::new(), now, Time(since));
                let times: Vec<Time> = (since..9000).step_by(100).map(Time).collect();
                assert_eq!(read.wents(&times), whole.wents(&times), "from {since}");
                assert_eq!(read.from, whole.from, "from {since}");
            }
        });
    }

    // A reading from the start of the latest days visits as many entries of a work of a year as of a week: the rounds,
    // returns, calls and results from the first place of those days on, and what is under way, as the waits are read
    // from there; the work's first round and its first letting on, of a work paused each day and never let on; and the
    // holds looked at in the middle of each of the bar's cells. Fails where the reading visits the work's earlier
    // records, which grow with its age.
    #[test]
    fn a_reading_of_the_latest_days_visits_as_much_of_a_year_as_of_a_week() {
        let hour = 3_600_000;
        let flow = flow();
        let visited = |days: u64| {
            let mut work = days_of_work(days);
            let now = Time(days * 24 * hour);
            // The engine paused the work once for each day, and nobody let it on.
            let next = work.tick().0;
            for day in 0..days {
                let at = Seq(next + day);
                work.moments.push(work::Moment {
                    from: at,
                    at: now,
                    launch: None,
                    applied: None,
                });
                work.records.push_pauses(decide::Pause {
                    paused: true,
                    at,
                    by: decide::Pauser::Engine,
                    why: Some("It broke.".to_string()),
                    waits_for: Vec::new(),
                    batch: None,
                    waits_on_owner: false,
                });
            }
            let tally = tally_of(&work);
            let since = Time(now.0 - 7 * 24 * hour);
            with_kept(&flow, &work, |kept| {
                let before = SINCE_READ.with(std::cell::Cell::get);
                let waits = Waits::since(*kept, &tally, &[], &[], &[], Vec::new(), now, since);
                assert!(!waits.ran.is_empty());
                let within = waits.within(since, now);
                for i in 0..96 {
                    let at = Time(since.0 + (now.0 - since.0) * (2 * i + 1) / 192);
                    std::hint::black_box(waits.standing(at, &within));
                }
                SINCE_READ.with(std::cell::Cell::get) - before
            })
        };
        assert_eq!(visited(8), visited(365));
    }

    // The stretches of a long last wait of many moments, read by runs from the end of the last round on through what the
    // driver keeps of the work, visit as many moments of a wait of a year as of a wait of a week, and are the stretches
    // the whole reading gives from then: the wait, with nothing in it but its moments, is one run, whose two ends are
    // alike. Fails where the stretches of a wait are read time by time, a time for each of its moments.
    #[test]
    fn the_stretches_of_a_long_last_wait_visit_as_many_moments_of_a_year_as_of_a_week() {
        use decide::{Returned, Round};

        let hour = 3_600_000;
        let flow = flow();
        let visited = |days: u64| {
            let mut work = days_of_work(3);
            // default: the work of three days has moments.
            let mut place = work.moments.last().map_or(0, |m| m.from.0);
            let mut moment = |work: &mut Work, time: u64| {
                place += 1;
                work.moments.push(work::Moment {
                    from: Seq(place),
                    at: Time(time),
                    launch: None,
                    applied: None,
                });
                Seq(place)
            };
            // The merge's round the host kept from running on the last day runs again and comes back, as on the days
            // before, so that nothing is held back for the host while the work waits.
            let merge = RunId(6);
            let again = moment(&mut work, 3 * 24 * hour - hour);
            work.records.push_rounds(Round { run: merge, at: again });
            work.given.insert((merge, 2), work::Given::Task);
            let since = Time(3 * 24 * hour - hour / 2);
            let returned = moment(&mut work, since.0);
            work.records.push_returned(Returned {
                run: merge,
                at: returned,
                calls_line: None,
                ended: decide::Ending::CameBack,
                failed: None,
            });
            work.spent.insert((merge, 2), Spent::NOTHING);
            // Then a moment every hour for the days of the wait.
            for h in 1..=days * 24 {
                moment(&mut work, since.0 + h * hour);
            }
            let now = Time(since.0 + days * 24 * hour + hour);
            let tally = tally_of(&work);
            with_kept(&flow, &work, |kept| {
                let mut whole = Waits::new(*kept, &[], &[], &[], Vec::new(), now);
                whole.until = whole.until.map(|until| until.max(now));
                let every = whole.wait_stretches(&distinct_times(&work.moments));
                let mut read = Waits::since(*kept, &tally, &[], &[], &[], Vec::new(), now, since);
                read.until = read.until.map(|until| until.max(now));
                let before = SINCE_READ.with(std::cell::Cell::get);
                let stretches = read.wait_stretches(tally.moment_times());
                let visited = SINCE_READ.with(std::cell::Cell::get) - before;
                let from_then: Vec<Stretch> = every.into_iter().filter(|s| s.from >= since).collect();
                assert_eq!(stretches, from_then, "{days} days");
                assert_eq!(stretches.len(), 1, "one wait: {stretches:?}");
                visited
            })
        };
        assert_eq!(visited(7), visited(365));
    }

    // What ran and what was held from a time on, and what the work waited for at each time, read through a tally caught
    // up after each entry of the work alone, is what the whole reading gives of the records as they stood then: a return
    // and the round after it, each caught up alone, leave no round under way; a call's result leaves no call open; and a
    // round the host kept from running waits until its run's next round begins. Fails where what the tally keeps of the
    // rounds under way, the calls with no result or the rounds the host kept from running goes wrong between two
    // catch-ups.
    #[test]
    fn what_ran_from_a_time_on_is_the_whole_reading_after_each_entry_caught_up_alone() {
        let hour = 3_600_000;
        let flow = flow();
        let work = days_of_work(3);
        let model = |run: RunId| run.0 % 2 == 1;
        let mut tally = Tally::default();
        // default: a work with no moment has no entry to catch up with.
        let last = work.moments.last().map_or(0, |m| m.from.0);
        for place in 1..=last {
            let mut then = work.clone();
            then.records = work.records.before(Seq(place + 1));
            then.moments.retain(|m| m.from.0 <= place);
            tally.catch_up(
                (Some("1"), then.readings.len()),
                &then,
                (&|_| None, &|_, _| crate::versions::RoundLine::BeforeVersions),
                &|cell| Some(cell.clone()),
                &|_, model| model.to_string(),
            );
            // default: the moments kept hold the first, which every place here is at or after.
            let now = Time(then.moments.last().map_or(0, |m| m.at.0) + hour / 4);
            for since in [0, now.0.saturating_sub(30 * hour), now.0.saturating_sub(hour)] {
                let since = Time(since);
                let read = since_reading(&then, &tally, &model, now, since);
                let mut ran = read.0.clone();
                ran.sort_by_key(|s| (s.from, s.until, s.went));
                let whole = whole_since(super::ran(&then, &model, now), held_waits(&then, now), since);
                assert_eq!((ran, read.1), whole, "at {place}, from {}", since.0);
                // What the work waited for, every two hours from the time on, as the bar looks at it.
                let times: Vec<Time> = (since.0..now.0).step_by(2 * hour as usize).map(Time).collect();
                with_kept(&flow, &then, |kept| {
                    let mut whole = Waits::new(*kept, &[], &[], &[], Vec::new(), now);
                    let mut read = Waits::since(*kept, &tally, &[], &[], &[], Vec::new(), now, since);
                    assert_eq!(read.wents(&times), whole.wents(&times), "at {place}, from {}", since.0);
                });
            }
        }
    }

    /// Draws numbers from a seed, the same each time for the same seed.
    struct Draw(u64);

    impl Draw {
        /// A number below `below`.
        fn below(&mut self, below: u64) -> u64 {
            self.0 = self
                .0
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            (self.0 >> 33) % below
        }

        /// So many stretches in order, none overlapping the next, from near 0, each up to 60 long and up to 40 after the
        /// one before, the last open where `open` says.
        fn stretches(&mut self, count: u64, open: bool) -> Vec<(Time, Option<Time>)> {
            let mut at = self.below(50);
            let mut out = Vec::new();
            for i in 0..count {
                let from = at + 1 + self.below(40);
                let until = from + 1 + self.below(60);
                let open = i + 1 == count && open;
                out.push((Time(from), (!open).then_some(Time(until))));
                at = until;
            }
            out
        }
    }

    /// What holds every work at once, as the driver gives it, generated from a seed: the retired stretches, the stops,
    /// the outside stretches of the agents' service and then of the host's, each list in the order of its starts and
    /// none overlapping the next, the last of each open, each outside stretch with up to three failures in the order of
    /// their times; and the stretches of the turn of 5 works of the project and of the work's own, in order, the last
    /// of a work open now and then.
    #[allow(clippy::type_complexity)]
    fn generated(
        seed: u64,
    ) -> (
        Vec<Span>,
        Vec<StopSpan>,
        Vec<OutsideSpan>,
        Vec<(WorkNumber, Vec<TurnSpan>)>,
    ) {
        let mut draw = Draw(seed);
        let retired = (draw.stretches(6, true).into_iter())
            .map(|(from, until)| Span { from, until })
            .collect();
        let stops = (draw.stretches(6, true).into_iter())
            .map(|(from, until)| StopSpan { from, until })
            .collect();
        let mut outside = Vec::new();
        for service in [Service::Agents, Service::Host] {
            for (from, until) in draw.stretches(8, true) {
                let mut failures = vec![OutsideFailure {
                    time: from,
                    failure: Failure::UsageLimit,
                    why: "the first".to_string(),
                    tried: from,
                }];
                // default: an open stretch has its failures in its first 60.
                let last = until.map_or(from.0 + 60, |until| until.0);
                for failure in [Failure::Offline, Failure::CannotRun] {
                    // default: `failures` has its first failure from the start.
                    let after = failures.last().map_or(from.0, |failed| failed.time.0);
                    let at = after + 1 + draw.below(20);
                    if at < last && draw.below(2) == 0 {
                        failures.push(OutsideFailure {
                            time: Time(at),
                            failure,
                            why: format!("{failure:?} at {at}"),
                            tried: Time(at),
                        });
                    }
                }
                outside.push(OutsideSpan {
                    service,
                    account: None,
                    from,
                    until,
                    failures,
                });
            }
        }
        let turns = (1..=6)
            .map(|work| {
                let count = draw.below(5);
                let open = draw.below(3) == 0;
                let spans = (draw.stretches(count, open).into_iter())
                    .map(|(from, until)| {
                        let stand = match draw.below(2) {
                            0 => Stand::Holds,
                            _ => Stand::Wants {
                                since: from,
                                passed_over: draw.below(2) == 0,
                            },
                        };
                        TurnSpan {
                            from,
                            until,
                            stand,
                            first: false,
                            leads_since: None,
                        }
                    })
                    .collect();
                (WorkNumber(work), spans)
            })
            .collect();
        (retired, stops, outside, turns)
    }

    /// What held every work at once at a time, read by scanning every stretch of the lists the waits were given,
    /// whatever their order, as the time bar read it before it cut and halved them: what [`Waits::held_at`] is compared
    /// with.
    fn held_at_by_scan<'a>(waits: &Waits<'a>, at: Time) -> HeldAt<'a> {
        let holds = |from: Time, until: Option<Time>| from <= at && until.is_none_or(|until| at < until);
        let outside: &'a [OutsideSpan] = waits.outside;
        let cause_of = |service: Service| {
            (outside.iter())
                .filter(|span| span.service == service && span.holds(at))
                .find_map(|span| {
                    (span.failures.iter())
                        .rev()
                        .find(|failed| failed.time <= at)
                        .map(|failed| (failed.failure, failed.why.as_str()))
                })
        };
        HeldAt {
            retired: (waits.spans.iter()).any(|span| holds(span.from, span.until)),
            stopping: (waits.stops.iter()).any(|stop| holds(stop.from, stop.until)),
            agents: cause_of(Service::Agents),
            uncertain_limit: true,
            host: cause_of(Service::Host),
            turn: turn::standing_at(waits.turns.iter().copied(), at, waits.kept.head.number),
        }
    }

    /// The times [`Waits::others`] lists from `start` to `until`, read by scanning every stretch of the lists the waits
    /// were given, as the time bar listed them before it cut them.
    fn others_by_scan(waits: &Waits<'_>, start: Time, until: Time) -> Vec<Time> {
        let mut points: Vec<Time> = vec![start, until];
        points.extend(
            (waits.spans.iter())
                .flat_map(|span| [Some(span.from), span.until])
                .flatten(),
        );
        points.extend(
            (waits.stops.iter())
                .flat_map(|stop| [Some(stop.from), stop.until])
                .flatten(),
        );
        for span in waits.outside {
            points.extend([Some(span.from), span.until].into_iter().flatten());
            points.extend(span.failures.iter().map(|failed| failed.time));
        }
        for (a, b, _) in &waits.held {
            points.extend([*a, *b]);
        }
        points.extend(
            (waits.turns.iter())
                .flat_map(|(_, spans, _)| spans.iter())
                .flat_map(|span| [Some(span.from), span.until])
                .flatten(),
        );
        points.retain(|at| *at >= start && *at <= until);
        points.sort();
        points.dedup();
        points
    }

    /// Every edge of what holds every work in the lists the waits were given: each stretch's start and end, and each
    /// failure's time, in order, each once.
    fn edges(waits: &Waits<'_>) -> Vec<Time> {
        let mut edges: Vec<Time> = Vec::new();
        edges.extend(
            (waits.spans.iter())
                .flat_map(|span| [Some(span.from), span.until])
                .flatten(),
        );
        edges.extend(
            (waits.stops.iter())
                .flat_map(|stop| [Some(stop.from), stop.until])
                .flatten(),
        );
        for span in waits.outside {
            edges.extend([Some(span.from), span.until].into_iter().flatten());
            edges.extend(span.failures.iter().map(|failed| failed.time));
        }
        edges.extend(
            (waits.turns.iter())
                .flat_map(|(_, spans, _)| spans.iter())
                .flat_map(|span| [Some(span.from), span.until])
                .flatten(),
        );
        edges.sort();
        edges.dedup();
        edges
    }

    // What holds every work at once, found by halving within the times a reading asks about, is what a scan of every
    // stretch of the lists gives, where halving goes wrong if it does: at each stretch's start and end and each
    // failure's time, and a millisecond either side of each, within the time alone, within the times from the edge to
    // the time and from the time to the edge, and within longer times that begin or end on the edge; and the edges a
    // reading lists over spans that begin or end on an edge. On lists generated as the driver gives them, the last
    // stretch of each list open. Fails where halving misses a stretch, a failure or a work that holds or wants the
    // turn, or where cutting a list to the times leaves out one that reaches them. Milliseconds: no wait is decided.
    #[test]
    fn what_holds_every_work_found_by_halving_is_what_a_scan_of_every_stretch_gives() {
        let flow = flow();
        // What holds every work is read of the lists alone, and of the work only its number: a work with no records.
        let work = Work::default();
        let (retired, stops, outside, turns) = generated(1);
        assert!(
            retired.last().is_some_and(|s| s.until.is_none())
                && stops.last().is_some_and(|s| s.until.is_none())
                && [Service::Agents, Service::Host].iter().all(|service| {
                    (outside.iter().rev())
                        .find(|span| span.service == *service)
                        .is_some_and(|span| span.until.is_none())
                }),
            "the last stretch of each list is open"
        );
        with_kept(&flow, &work, |kept| {
            let waits = Waits::new(*kept, &retired, &stops, &outside, lent(&turns), Time(9000));
            for edge in edges(&waits) {
                for at in [Time(edge.0.saturating_sub(1)), edge, Time(edge.0 + 1)] {
                    let (near, far) = (edge.min(at), edge.max(at));
                    let cuts = [
                        (at, at),
                        (near, far),
                        (Time(near.0.saturating_sub(50)), far),
                        (near, Time(far.0 + 50)),
                    ];
                    for (lo, hi) in cuts {
                        assert_eq!(
                            waits.held_at(at, &waits.within(lo, hi)),
                            held_at_by_scan(&waits, at),
                            "at {at:?} within {lo:?} to {hi:?}"
                        );
                    }
                }
                for (start, until) in [(edge, Time(edge.0 + 120)), (Time(edge.0.saturating_sub(120)), edge)] {
                    assert_eq!(
                        waits.others(start, until, &waits.within(start, until)),
                        others_by_scan(&waits, start, until),
                        "from {start:?} to {until:?}"
                    );
                }
            }
        });
    }

    // The looks of a bar of the latest week of a work at the middles of its 96 cells visit as many stretches of what
    // holds every work, and as many works of the project, after a year as after a week, with a stop, a stretch of each
    // service held and a work that held the turn on each day; the cut to the bar's times, made once for the bar, visits
    // each work of the project once and each list once. Fails where a look scans the installation's history or every
    // work the project ever had.
    #[test]
    fn the_looks_of_a_bar_visit_as_much_of_what_holds_every_work_after_a_year_as_after_a_week() {
        let hour = 3_600_000;
        let day = 24 * hour;
        let flow = flow();
        let visited = |days: u64| {
            let work = days_of_work(days);
            let now = Time(days * day);
            let stops: Vec<StopSpan> = (0..days)
                .map(|d| StopSpan {
                    from: Time(d * day + 2 * hour),
                    until: Some(Time(d * day + 3 * hour)),
                })
                .collect();
            let mut outside = Vec::new();
            for (service, at) in [(Service::Agents, 4), (Service::Host, 6)] {
                outside.extend((0..days).map(|d| OutsideSpan {
                    service,
                    account: None,
                    from: Time(d * day + at * hour),
                    until: Some(Time(d * day + (at + 1) * hour)),
                    failures: vec![
                        OutsideFailure {
                            time: Time(d * day + at * hour),
                            failure: Failure::UsageLimit,
                            why: "the limit".to_string(),
                            tried: Time(d * day + at * hour),
                        },
                        OutsideFailure {
                            time: Time(d * day + at * hour + hour / 2),
                            failure: Failure::Offline,
                            why: "no network".to_string(),
                            tried: Time(d * day + at * hour + hour / 2),
                        },
                    ],
                }));
            }
            let turns: Vec<(WorkNumber, Vec<TurnSpan>)> = (0..days)
                .map(|d| {
                    let held = TurnSpan {
                        from: Time(d * day + 8 * hour),
                        until: Some(Time(d * day + 9 * hour)),
                        stand: Stand::Holds,
                        first: false,
                        leads_since: None,
                    };
                    (WorkNumber(100 + d), vec![held])
                })
                .collect();
            let tally = tally_of(&work);
            let since = Time(now.0 - 7 * day);
            with_kept(&flow, &work, |kept| {
                let waits = Waits::since(*kept, &tally, &[], &stops, &outside, lent(&turns), now, since);
                let before = HELD_READ.with(std::cell::Cell::get);
                let within = waits.within(since, now);
                let cut = HELD_READ.with(std::cell::Cell::get) - before;
                for i in 0..96 {
                    let at = Time(since.0 + (now.0 - since.0) * (2 * i + 1) / 192);
                    std::hint::black_box(waits.held_at(at, &within));
                }
                let looks = HELD_READ.with(std::cell::Cell::get) - before - cut;
                (looks, cut, turns.len())
            })
        };
        let (week, week_cut, _) = visited(8);
        let (year, year_cut, works) = visited(365);
        assert_eq!(week, year, "the looks after a year visit what they visit after a week");
        assert_eq!(year_cut, 2 * works + 4, "the cut visits each work and each list once");
        assert!(week_cut < year_cut);
    }
}
