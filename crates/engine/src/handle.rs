//! The loop: one thing that happened is added to the work's records, and the deciding code is asked what follows
//! until nothing more does.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use decide::records::{CallEvidence, CallProgress};
use decide::run::{self, Answer, Failure, Pausing, Requires, Step, Told, Unmet};
use decide::{
    Abandoned, BlockId, CellId, Cleared, CompletionInvalidated, Decision, Done, End, Ending, FailedAs, Finished,
    Follow, FollowCause, Gathered, HaltId, Halted, Heard, Held, LetGo, MergeSent, MergeSettled, Obstacle, OutsideMerge,
    Outsider, Pause, Pauser, PutIn, Reach, ReadMark, Retry, Returned, Room, Round, RunId, Seq, SlotHold, Started,
    Waited, Who, Write, Written, decide, decide_in, hold_in, told,
};
use flow::{Compiled, Kind};

use crate::asked;
use crate::event::{Effect, Event, Gate, Hold, Refused};
use crate::gathering;
use crate::handed_in;
use crate::remark::{self, NoRemark};
use crate::spoken;
use work::timed::Asked;
use work::{
    Actor, Ask, Back, BeganOn, EndAsked, Fill, Filled, ForkBegan, ForkPaid, Forked, Given, Halt, Left, LeftBehind,
    LotChecked, MeasureCancelled, Measured, Merged, Moment, Pinged, Pulled, Ran, Restore, Restored, SaidSession,
    Session, ShortOfTime, Taken, Time, Timed, Work,
};
use work::{Text, Unreadable};

/// Writes a version of the block into the work's records as one written from outside the walk is kept: its text, and
/// the entry that says who wrote it. Gives its place. Nothing is checked or decided here: [`Event::Wrote`] is taken so,
/// and the driver writes so into a work it decides nothing more of.
pub fn write_version(
    work: &mut Work,
    block: &BlockId,
    by: Outsider,
    content: String,
    matters: bool,
    value: Option<String>,
) -> Seq {
    let at = work.tick();
    let empty = decide::holds_nothing(value.as_deref(), &content);
    work.contents.insert((block.clone(), at), content.into());
    work.records.push_written(Written {
        block: block.clone(),
        by,
        matters,
        value,
        empty,
        said_to: None,
        exchange: None,
        at,
    });
    at
}

/// Takes one thing that happened to the work, at the time the driver's clock gives, and gives what is to be done for
/// it outside the engine, were nothing outside the work to hold it back ([`Room::FREE`], [`Gate::Open`]). Where the
/// records cannot be those of a work nothing is given: the deciding code says so when asked.
pub fn handle(flow: &Compiled, work: &mut Work, now: Taken, event: Event) -> Result<Vec<Effect>, Refused> {
    handle_held(flow, work, now, event, Room::FREE, Gate::Open)
}

/// Takes one thing that happened to the work as [`handle`] does, in the room the engine leaves the work: where no slot
/// is free for a round that takes one, or it is not the work's turn to take it, what would begin such a round waits,
/// and everything else is done.
pub fn handle_in(
    flow: &Compiled,
    work: &mut Work,
    now: Taken,
    event: Event,
    room: Room,
) -> Result<Vec<Effect>, Refused> {
    handle_held(flow, work, now, event, room, Gate::Open)
}

/// Takes one thing that happened to the work as [`handle`] does, the rounds of every work being free to begin or held
/// as the gate says: no run of a cell whose rounds it holds starts, no round of one begins, and everything else goes
/// on.
pub fn handle_with(
    flow: &Compiled,
    work: &mut Work,
    now: Taken,
    event: Event,
    gate: Gate,
) -> Result<Vec<Effect>, Refused> {
    handle_held(flow, work, now, event, Room::FREE, gate)
}

/// Takes one thing that happened to the work as [`handle`] does, in the room the engine leaves it ([`handle_in`]) and
/// with the rounds held as the hold says: a gate alone ([`handle_with`]), which is the wait every work shares, or that
/// and the lines whose session is pinged ([`Hold`]). What either holds back waits, and everything else is done.
pub fn handle_held(
    flow: &Compiled,
    work: &mut Work,
    now: Taken,
    event: Event,
    room: Room,
    hold: impl Into<Hold>,
) -> Result<Vec<Effect>, Refused> {
    handle_then(flow, work, now, event, room, hold, &mut |_, _| Vec::new())
}

/// Takes one thing that happened to the work as [`handle_held`] does, and then, before the deciding code is asked what
/// follows, what `then` says follows from it: what someone who writes from outside the work, reading the work as it
/// now is, adds in the same moment, so that the walk decides with it. `then` is called once, and may keep what it read
/// of the work, as the driver keeps what it reads of a work's rounds. The step's moment is recorded before `then` reads
/// the work, where the step added an entry by then, so that every entry it reads has its time.
pub fn handle_then(
    flow: &Compiled,
    work: &mut Work,
    now: Taken,
    event: Event,
    room: Room,
    hold: impl Into<Hold>,
    then: &mut dyn FnMut(&Compiled, &Work) -> Vec<Event>,
) -> Result<Vec<Effect>, Refused> {
    handle_with_inputs(flow, work, now, (Vec::new(), event), room, hold, then)
}

/// Takes outside inputs read for this step before accepting its event.
pub fn handle_with_inputs(
    flow: &Compiled,
    work: &mut Work,
    now: Taken,
    (inputs, event): (Vec<Event>, Event),
    room: Room,
    hold: impl Into<Hold>,
    then: &mut dyn FnMut(&Compiled, &Work) -> Vec<Event>,
) -> Result<Vec<Effect>, Refused> {
    let hold: Hold = hold.into();
    let taken = work.not_before_last(now);
    let now = taken.at;
    let returned = match &event {
        Event::Returned { run, .. } => Some(*run),
        _ => None,
    };
    let result_of = match &event {
        Event::Done { halt, .. }
        | Event::Brought { halt, .. }
        | Event::Verified { halt, .. }
        | Event::Queried { halt, .. } => Some(*halt),
        _ => None,
    };
    // What a round's carrier reports of the round is taken under the application the round was given under; what the
    // walk adds after it is taken under the application in force.
    let (own, taken) = (taken.own(), taken.in_force());
    let from = work.tick();
    let releasing = release(end_of(flow, work), work).is_some();
    let ended = end_of(flow, work).is_some();
    let mut effects = Vec::new();
    let made_again_before = work.made_again.len();
    for input in inputs {
        take(flow, work, now, input, &mut effects)?;
    }
    if !ended && matches!(&event, Event::Look) {
        asked::reconcile_completion(flow, work)?;
    }
    take(flow, work, now, event, &mut effects)?;
    // A call held is asked for again once its wait has its result.
    if let Some(wait) = result_of {
        asked_again(flow, work, wait, &mut effects);
    }
    // A round under way that was held back for the results of calls made again is given once it has them all.
    if let Some(halt) = result_of.filter(|_| work.made_again.len() > made_again_before) {
        effects.extend(given_again(work, halt));
    }
    // What a round returned is taken as the round ends: where it meets everything the flow requires, the run finishes
    // here, before the walk, so that no cell before it comes between.
    if let Some(run) = returned
        && open(work, run)
        && let Some(told) = told(&flow.flow, &work.records, run)
    {
        let choices = choices(flow);
        let rules = return_rules(flow, work, run);
        let answers = answers(flow, work, run);
        let log = log(flow, work, run, &told)?;
        let stuck = |dealt_with: &[BlockId], writes: &[Write], asks: &[run::Asking]| {
            stuck_blocks(flow, work, &choices, run, dealt_with, writes, asks)
        };
        let asked = |name: &str| decide::questions::asked_of_run(&flow.flow, &work.records, run, name);
        if let Some(requires) = requires(
            flow,
            &choices,
            &rules,
            &answers,
            &told,
            Some(run::Stuck(&stuck)),
            run::AskedOf(&asked),
            work,
            run,
        ) && let Step::Finish { dealt_with, writes } =
            run::next(&log, requires, hold_in(&flow.flow, &work.records, run, room))
        {
            finish(flow, work, run, &log, dealt_with, writes, &mut effects)?;
        }
    }
    // Everything added for this thing that happened is added in one moment, which begins at its first entry: recorded
    // now where something was added, so that what reads the work below, `then` first, reads the time of each entry.
    let mut moment = false;
    let mut walk_from = from;
    if work.tick() > from {
        work.moments.push(Moment::of(from, own));
        moment = true;
        // What follows begins a moment of its own where the report's application is not the one in force.
        walk_from = work.tick();
    }
    for event in then(flow, work) {
        take(flow, work, now, event, &mut effects)?;
    }
    let at = At {
        from,
        now,
        room,
        hold: &hold,
    };
    advance(flow, work, at, &mut effects)?;
    // A work that has just ended withdraws the calls its cells were waiting on: no cell is entered for their results.
    // Those of a run abandoned were withdrawn as it was.
    let end = end_of(flow, work);
    if !ended && end.is_some() {
        let finished =
            |halt: &HaltId| (work.records.halted_of(*halt)).is_some_and(|c| work.records.run_finished(c.run));
        let calls: Vec<HaltId> = unwanted(true, work).into_iter().filter(finished).collect();
        effects.extend(calls.into_iter().map(|halt| Effect::Withdraw { halt }));
    }
    // The work's end lets go of what it holds outside once, as the last of it comes to rest.
    if !releasing && let Some(end) = release(end, work) {
        effects.push(Effect::Release { end });
    }
    // Where only what followed added something, the moment is recorded now; where the report added entries under
    // another application than the one in force, what followed is a moment of its own.
    if !moment && work.tick() > from {
        work.moments.push(Moment::of(from, taken));
    } else if moment && own.applied != taken.applied && work.tick() > walk_from {
        work.moments.push(Moment::of(walk_from, taken));
    }
    Ok(effects)
}

/// Takes one thing that happened to a work that has ended, so, and that no flow decides now: one that ended on a
/// version of its flow that is not installed, or on none that was kept (decision a-work-that-ended-stays-on-its-version).
/// What its records keep with no flow is taken: what a round under way of a run abandoned came to, the results of its
/// calls, its pauses, its pull requests and the letting go of what it holds outside, which `let_go` words where it
/// failed, as the engine's pause of the work. Anything else would be decided by a flow, and is refused.
pub fn handle_ended(end: End, let_go: &str, work: &mut Work, now: Taken, event: Event) -> Result<Vec<Effect>, Refused> {
    let taken = work.not_before_last(now);
    let from = work.tick();
    let releasing = release(Some(end), work).is_some();
    // How the round ended, where the event ends one, and what it failed of where it did.
    let ending = match &event {
        Event::Failed {
            failure: Failure::Guarded,
            ..
        } => Ending::Guarded,
        Event::Failed { .. } => Ending::Failed,
        _ => Ending::CameBack,
    };
    let failed = match &event {
        Event::Failed {
            failure,
            hindrance,
            stopped_after_ms,
            ..
        } => Some(FailedAs {
            failure: *failure,
            obstacle: hindrance.map(|hindrance| hindrance.obstacle),
            stopped_after_ms: *stopped_after_ms,
        }),
        _ => None,
    };
    match event {
        // A call of a work that has ended is withdrawn, and is not held.
        Event::Held { .. } => {}
        // A remark is refused for the end itself, whatever flow would number the versions it names.
        Event::Remarked { .. } => return Err(Refused::NoRemark(NoRemark::Ended)),
        // What a round of a run abandoned came to is dropped, as [`take`] drops it; what it took is kept.
        Event::Returned { run, spent, .. } | Event::Failed { run, spent, .. } => {
            if !work.records.run_unended(run) {
                return Err(Refused::NoRoundUnderWay(run));
            }
            if open(work, run) {
                return Err(Refused::NotInstalled);
            }
            let at = work.tick();
            work.records.push_returned(Returned {
                run,
                at,
                ended: ending,
                calls_line: None,
                failed,
            });
            let number = rounds_ended(work, run);
            work.spent.insert((run, number), spent);
        }
        event => take_kept(&|_| Some(end), let_go, work, event)?,
    }
    let mut effects = Vec::new();
    if !releasing && let Some(end) = release(Some(end), work) {
        effects.push(Effect::Release { end });
    }
    // What a run abandoned's round came to is the round's own, taken under the application the round was given under.
    if work.tick() > from {
        work.moments.push(Moment::of(from, taken.own()));
    }
    Ok(effects)
}

/// How the work has ended on the flow, where it has.
fn end_of(flow: &Compiled, work: &Work) -> Option<End> {
    match decide(&flow.flow, &work.records) {
        Decision::Ended(end) => Some(end),
        _ => None,
    }
}

/// What was to be done for the work and is not yet known as done. Of a run that goes on: its round under way, and
/// its calls that have no result; where the round is given results the work does not hold, as those of a tool whose
/// results are not kept, the calls made again in its place, the round being given once they have their results. Of a
/// run that finished: the calls its return asked for that have no result, while the work has not ended. Of a run that
/// was abandoned: the stopping of its round under way, and the withdrawing of its calls that have no result; so too the
/// calls a work that has ended was waiting on. Of a work that has ended with nothing under way: letting go of what it
/// holds outside, until it is said to be let go. A driver that starts anew asks for these again.
pub fn pending(flow: &Compiled, work: &Work) -> Vec<Effect> {
    pending_after(end_of(flow, work), work)
}

/// What was to be done for the work and is not yet known as done, as [`pending`] says, the work having ended so where
/// `end` says it has: for a work no flow decides now ([`handle_ended`]).
pub fn pending_after(end: Option<End>, work: &Work) -> Vec<Effect> {
    let r = &work.records;
    let mut effects = Vec::new();
    // The calls with no result, and the runs that have something to be done, a round under way or such a call, in the
    // order of their names, as the index kept of the records finds them.
    let open = r.open_halts();
    let runs: BTreeSet<RunId> = (r.unended_runs().into_iter())
        .chain(open.iter().map(|c| c.run))
        .collect();
    for run in runs {
        let Some(started) = r.started_of(run) else {
            continue;
        };
        let (number, _) = r.rounds_of(run);
        let under_way = r.run_unended(run);
        if r.run_open(run) && under_way && work.end_asked_of(run, number).is_some() {
            // A round asked to end is stopped, not given again.
            effects.push(Effect::Stop { run });
        } else if r.run_open(run)
            && under_way
            && let Some(given) = work.given.get(&(run, number))
        {
            // A round given results the work does not hold is given once the calls are made again and have them
            // ([`given_again`]).
            let lost = made_again(work, run);
            match lost.is_empty() {
                true => effects.push(Effect::Round {
                    run,
                    cell: started.cell.clone(),
                    number,
                    given: given.clone(),
                }),
                false => effects.extend(lost),
            }
        }
        let abandoned = r.run_abandoned(run);
        if abandoned && under_way {
            effects.push(Effect::Stop { run });
        }
        for halt in open.iter().filter(|c| c.run == run).map(|c| c.halt) {
            if end.is_some() || abandoned {
                effects.push(Effect::Withdraw { halt });
            } else if r.is_held(halt) {
                // Held: it is asked for again once the wait it was held until has its result.
            } else if let Some(what) = work.halts.get(&halt) {
                effects.push(Effect::Halt {
                    halt,
                    run,
                    what: what.clone(),
                });
            }
        }
    }
    effects.extend(release(end, work).map(|end| Effect::Release { end }));
    effects
}

/// The calls that have no result and are no longer wanted: those of a run that was abandoned, and, once the work has
/// ended, every one; as the index kept of the records finds the calls that have none.
fn unwanted(ended: bool, work: &Work) -> Vec<HaltId> {
    let r = &work.records;
    (r.open_halts().into_iter())
        .filter(|c| ended || r.run_abandoned(c.run))
        .map(|c| c.halt)
        .collect()
}

/// Whether what the work holds outside is being let go: it has ended, and the letting go is to be done, once what is
/// under way of the work has ended, or under way, and has not been said to be done or to have failed.
pub fn letting_go(flow: &Compiled, work: &Work) -> bool {
    letting_go_after(end_of(flow, work), work)
}

/// Whether what the work holds outside is being let go, as [`letting_go`] says, the work having ended so where `end`
/// says it has.
pub fn letting_go_after(end: Option<End>, work: &Work) -> bool {
    to_let_go(end, work).is_some()
}

/// How the work ended, where it has (`end`) and what it holds outside is to be let go: nothing of it is under way, no
/// round and no call, since a round or a tool may be working in its worktree; it is not let go already since the work
/// was last reopened; and no failure to let go waits for the owner, as the engine's pause of the work after its end
/// that the owner has not let on from.
fn release(end: Option<End>, work: &Work) -> Option<End> {
    // The runs and the calls are read only where there is something to let go, which is only once the work has ended.
    to_let_go(end, work).filter(|_| at_rest(work))
}

/// How the work ended, where it has (`end`) and what it holds outside is to be let go, whatever is under way of it
/// still: the letting go has begun with its end, and a round or a call under way is stopped or withdrawn before it is
/// done. It is not let go already since the work was last reopened, and no failure to let go waits for the owner.
fn to_let_go(end: Option<End>, work: &Work) -> Option<End> {
    let r = &work.records;
    if r.released().is_some() {
        return None;
    }
    let end = end?;
    if letting_go_failed(end, r) {
        return None;
    }
    Some(end)
}

/// Whether letting go of what the work holds failed and waits for the owner: the engine paused the work after it
/// ended (where it ended is its cancel that stands, its end as merged outside the engine, or its merge's finish, the
/// last of all), and the owner has not let it on since. It is the one case where letting an ended work on changes
/// anything: the letting go is tried again. Of records in the order of their places, only the pauses after the end are
/// read, found by halving; of others, every pause.
fn letting_go_failed(end: End, r: &decide::Records) -> bool {
    let Some(end_at) = decide::ended_at(end, r) else {
        return false;
    };
    let pauses = match r.orderly() {
        true => r.pauses.since(Seq(end_at.0 + 1), |p| p.at),
        false => r.pauses.as_slice(),
    };
    let failed = (pauses.iter()).rposition(|p| p.paused && p.by == Pauser::Engine && p.at > end_at);
    failed.is_some_and(|failed| !pauses[failed + 1..].iter().any(|p| !p.paused))
}

/// Whether nothing of the work is under way: every round of its runs has come back and every call has its result, so
/// that nothing more of what it does will be recorded but by a new run.
pub fn at_rest(work: &Work) -> bool {
    // The runs whose rounds are under way and the calls with no result, as the index kept of the records keeps them.
    let r = &work.records;
    (r.unended_runs().into_iter()).all(|run| r.started_of(run).is_none()) && r.open_halts().is_empty()
}

/// Adds what happened to the records, with what is to be done outside for it alone, or refuses what cannot have
/// happened to this work, or would change nothing of it.
fn take(flow: &Compiled, work: &mut Work, now: Time, event: Event, effects: &mut Vec<Effect>) -> Result<(), Refused> {
    match event {
        Event::Talked {
            who,
            to: work::talk::Who::Line(line),
            after,
            text,
        } => {
            spoken::addressed(flow, work, who, line, after, text, effects)?;
        }
        Event::Fyi { who, to, after, text } => spoken::fyi(flow, work, who, to, after, text, effects)?,
        event @ (Event::WaitWake { .. }
        | Event::Look
        | Event::Paused { .. }
        | Event::SlotHeld { .. }
        | Event::Followed { .. }
        | Event::Unfollowed { .. }
        | Event::Cleared { .. }
        | Event::Marked { .. }
        | Event::Talked { .. }
        | Event::AskedInTalk { .. }
        | Event::AnsweredInTalk { .. }
        | Event::WithdrewInTalk { .. }
        | Event::Resumed
        | Event::Done { .. }
        | Event::Brought { .. }
        | Event::Verified { .. }
        | Event::Queried { .. }
        | Event::Ran { .. }
        | Event::Filled { .. }
        | Event::Measured { .. }
        | Event::LeftBehind { .. }
        | Event::SaidSession { .. }
        | Event::BeganOn { .. }
        | Event::MainConflicted { .. }
        | Event::RestoreKept { .. }
        | Event::RestoreCame { .. }
        | Event::ForkBegan { .. }
        | Event::Forked { .. }
        | Event::ForkRead { .. }
        | Event::ForkPaid { .. }
        | Event::Pulled { .. }
        | Event::Merged { .. }
        | Event::LotChecked { .. }
        | Event::WorkflowCancel { .. }
        | Event::CheckCi { .. }
        | Event::MergeSent { .. }
        | Event::MergeSettled { .. }
        | Event::MergesNotLanded { .. }
        | Event::Timed { .. }
        | Event::ShortOfTime { .. }
        | Event::NotReleased { .. }
        | Event::Released) => {
            // A work whose round is still being stopped is taken as one that has ended: what holds back nothing of it
            // is not added, as is so of one that has.
            let end = |work: &Work| end_of(flow, work).or_else(|| decide::stopping(&work.records));
            let event = kept_in_datum(flow, work, now, event, effects)?;
            take_kept(&end, &flow.waits.paused.let_go, work, event)?;
        }
        Event::Held { halt, obstacle, retry } => hold_call(flow, work, now, (halt, obstacle, retry), effects)?,
        Event::Wrote {
            block,
            by,
            content,
            matters,
            value,
        } => {
            let Some(declared) = flow.blocks.get(&block) else {
                return Err(Refused::NoSuchBlock(block));
            };
            // A block whose source is the overseer, the session outside the engine, is written by people too: the
            // overseer through the command line, the owner on the page.
            let theirs = match by {
                Outsider::Person => {
                    declared.writers.people || declared.writers.outside.as_deref() == Some(work::OVERSEER)
                }
                Outsider::Outside => outside_writes(declared),
            };
            if !theirs {
                return Err(Refused::NotTheirs { block, by });
            }
            // A block a person writes to a work that merged is read by no cell, ever: the merge is permanent. One
            // written to a cancelled work is the latest input of the work once it is reopened.
            if by == Outsider::Person
                && let Some(end @ (End::Merged | End::MergedOutside | End::Completed)) = end_of(flow, work)
            {
                return Err(Refused::HasEnded(end));
            }
            match (&declared.values, &value) {
                (Some(_), None) => return Err(Refused::NoValue { block }),
                (Some(values), Some(v)) if !values.contains(v) => {
                    let value = v.clone();
                    return Err(Refused::NotAValue { block, value });
                }
                (None, Some(_)) => return Err(Refused::NotAChoice { block }),
                _ => {}
            }
            let at = write_version(work, &block, by, content, matters, value);
            if by == Outsider::Outside {
                spoken::put_in(flow, work, &block, at, effects)?;
            }
            if declared.writers.outside.as_deref() == Some(flow::COMPLETION_HOLD) {
                asked::reconcile_completion(flow, work)?;
            }
        }
        event @ (Event::WroteForRound { .. } | Event::AdoptedMain { .. }) => {
            let (adopted, run, block, content, value) = match event {
                Event::WroteForRound {
                    run,
                    block,
                    content,
                    value,
                } => (None, run, block, content, value),
                Event::AdoptedMain {
                    run,
                    round,
                    block,
                    content,
                } => (Some(round), run, block, content, None),
                _ => unreachable!(),
            };
            if !work.records.run_unended(run) {
                return Err(Refused::NoRoundUnderWay(run));
            }
            if let Some(round) = adopted
                && (!open(work, run) || work.records.rounds_of(run) != (round, round.saturating_sub(1)))
            {
                return Ok(());
            }
            // What the block says already is not written again: the round is told of the version that says it.
            let known = says_already(flow, work, &block, &content)?;
            let known = if adopted.is_some() && known.is_none() {
                main_seen_by_check(work, run, &block, &content)?
            } else {
                known
            };
            let version = match known {
                Some(version) => version,
                None => {
                    let wrote = Event::Wrote {
                        block: block.clone(),
                        by: Outsider::Outside,
                        content,
                        matters: true,
                        value,
                    };
                    take(flow, work, now, wrote, effects)?;
                    (work.records.written.last())
                        .map(|w| w.at)
                        .expect("the version was written")
                }
            };
            // A run abandoned while its round is under way consumes nothing, and a round told of the version already
            // is not told of it again.
            let already = if let Some(round) = adopted {
                let began = work.records.round_place(run, round);
                work.records.put_in_of(run).iter().rev().any(|put| {
                    put.adopted_main
                        && put.block == block
                        && put.version == version
                        && began.is_some_and(|began| put.at > began)
                })
            } else {
                told_of(work, run, &block).is_some_and(|told| told >= version)
            };
            if !open(work, run) || already {
                return Ok(());
            }
            let at = work.tick();
            work.records.push_put_in(PutIn {
                adopted_main: adopted.is_some(),
                run,
                block,
                version,
                at,
            });
        }
        Event::ReleaseExchange { wait } => {
            if !matches!(decide(&flow.flow,&work.records), Decision::Wait { on,.. }
                if on.iter().any(|w|matches!(w,Waited::Exchange{wait:current,..} if current == &wait)))
            {
                return Err(Refused::NotAtExchange);
            }
            let at = work.tick();
            work.records
                .push_exchange_releases(decide::ExchangeRelease { wait, at });
        }
        Event::LetGo { cell } => {
            if flow.flow.place(&cell).is_none() {
                return Err(Refused::NoSuchCell(cell));
            }
            // A cell is let go on only where the work waits at it past its limit.
            let at_its_limit = match decide(&flow.flow, &work.records) {
                Decision::Wait { at, on } => {
                    at == cell
                        && (on.iter())
                            .any(|w| matches!(w, Waited::Limit { .. } | Waited::Calls { .. } | Waited::Left { .. }))
                }
                _ => false,
            };
            if !at_its_limit {
                return Err(Refused::NotAtItsLimit(cell));
            }
            let at = work.tick();
            work.records.push_let_go(LetGo { cell, at });
        }
        Event::Cancelled { why } => cancel(work, why)?,
        Event::MergedOutside { pull, why } => {
            // A work that has ended, or is stopped, takes no merge outside the engine. Nor does one with a round under
            // way of a cell that ends it, which merges the work as it ends. One whose merge landed ends as merged as
            // the walk next reads it, which is as this is handled. One whose merge failed and waits, or whose request
            // has no answer, takes it: its run is abandoned, as a cancel's is.
            let under_way = (flow.flow.ending().iter()).any(|cell| work.run_under_way(cell).is_some());
            let ended = matches!(decide(&flow.flow, &work.records), Decision::Ended(_));
            if work.records.stopped().is_some() || ended || under_way || work.records.merge_landed().is_some() {
                return Err(Refused::AlreadyStopped);
            }
            let at = work.tick();
            work.records.push_outside_merges(OutsideMerge { at, pull, why });
        }
        Event::Reopened { why } => {
            if work.records.cancelled().is_none() {
                return Err(Refused::NotCancelled);
            }
            // Reopened, the work runs again as its item stands in the running scope and by its holds, as a work added
            // does: the engine's block of the running scope holds it back where the item does not run.
            let at = work.tick();
            work.records.push_reopens(at);
            work.why_reopened.insert(at, why);
        }
        // A call for a person to answer is one no agent can make: the engine has no one to give it to. The carrier that
        // returned it cannot go on, and only a person mends that, so the round fails as any other of its kind does.
        Event::Returned { run, came, spent } if came.asks.iter().any(|ask| matches!(ask, Ask::Person { .. })) => {
            let why = "the carrier returned a call for a person to answer, which the engine does not make".to_string();
            return take(
                flow,
                work,
                now,
                Event::Failed {
                    run,
                    why,
                    failure: Failure::Other,
                    resets: None,
                    hindrance: None,
                    spent,
                    stopped_after_ms: None,
                },
                effects,
            );
        }
        Event::Returned { run, came, spent }
            if came.stopped && open(work, run) && work.end_asked_of(run, began(work, run)).is_some() =>
        {
            let why = ended_why(flow, work, run);
            return take(
                flow,
                work,
                now,
                Event::Failed {
                    run,
                    why,
                    failure: Failure::Ended,
                    resets: None,
                    hindrance: None,
                    spent,
                    stopped_after_ms: None,
                },
                effects,
            );
        }
        Event::CancelMeasure { call, place } => {
            if !work.halts.contains_key(&call) {
                return Err(Refused::NoSuchHalt(call));
            }
            if !work.records.open_halts().iter().any(|open| open.halt == call) {
                return Err(Refused::AlreadyDone(call));
            }
            // Cancelled twice, the first cancel stands.
            if work.measure_cancelled(call, place).is_none() {
                let at = work.tick();
                work.measures_cancelled.push(MeasureCancelled { at, call, place });
            }
        }
        Event::EndRound { run } => {
            if !open(work, run) || !work.records.run_unended(run) {
                return Err(Refused::NoRoundUnderWay(run));
            }
            let number = began(work, run);
            // Asked again, the carrier is told again, and the first ask stands.
            if work.end_asked_of(run, number).is_none() {
                let at = work.tick();
                work.end_asked.push(EndAsked { at, run, round: number });
            }
            effects.push(Effect::Stop { run });
        }
        Event::Returned { run, came, spent } => {
            if !work.records.run_unended(run) {
                return Err(Refused::NoRoundUnderWay(run));
            }
            // What the carrier read of the branch is of the blocks a source outside the work writes, none a choice.
            for read in came.read.iter().chain(&came.seen) {
                let Some(declared) = flow.blocks.get(&read.block) else {
                    return Err(Refused::NoSuchBlock(read.block.clone()));
                };
                if !outside_writes(declared) || declared.values.is_some() {
                    let (block, by) = (read.block.clone(), Outsider::Outside);
                    return Err(Refused::NotTheirs { block, by });
                }
            }
            // The round of a run that was abandoned has ended too, and what came back from it is dropped; what it
            // took is kept.
            let kept = open(work, run);
            let at = work.tick();
            work.records.push_returned(Returned {
                run,
                at,
                ended: Ending::CameBack,
                calls_line: came.calls_line,
                failed: None,
            });
            let number = rounds_ended(work, run);
            work.spent.insert((run, number), spent);
            if let Some(waited) = came.waited {
                work.waited.insert((run, number), waited);
            }
            if kept {
                // A return that does not say what it dealt with dealt with everything that ran its round.
                let dealt_with = match came.dealt_with {
                    Some(named) => named,
                    // default: a run never started has no one that ran it, which a round under way rules out.
                    None => told(&flow.flow, &work.records, run).map_or_else(Vec::new, |t| t.ran_by),
                };
                // What the engine asks with the round is the work's from the round's end, whatever becomes of the
                // return.
                let cell = work.records.started_of(run).map(|s| s.cell.clone());
                if let Some(cell) = cell {
                    // default: a flow that names no cell for what the engine asks has it asked in the cell of the
                    // round it was found at.
                    let asks_in = flow.engine_asks_in.as_ref().unwrap_or(&cell);
                    asked::record(flow, work, run, asks_in, true, &came.engine);
                }
                let back = Back::Returned {
                    dealt_with,
                    handed: work::Handed::all_held(came.writes),
                    asks: came.asks,
                    found: came.found,
                    said: came.said,
                    engine: came.engine,
                    waits_for: came.waits_for,
                    read: work::Handed::all_held(came.read),
                    seen: work::Handed::all_held(came.seen),
                    expected: came.expected,
                    protected_reasons: Box::new(came.protected_reasons),
                    branch_tree: came.branch_tree,
                };
                work.back.insert((run, number), back.into());
                asked::tell(flow, work)?;
            }
        }
        Event::Failed {
            run,
            why,
            failure,
            resets,
            hindrance,
            stopped_after_ms,
            spent,
        } => {
            if !work.records.run_unended(run) {
                return Err(Refused::NoRoundUnderWay(run));
            }
            // The round has ended, failed, and what it took is kept. Of a run that goes on, the failure is kept as
            // what came of the round, and where its kind calls for it the work is paused with its reason in the same
            // moment, so that the round is not given again before the owner has seen it, and nothing begins but what
            // answers the owner. Of a run that was abandoned it is dropped, as what came back is.
            let kept = open(work, run);
            let at = work.tick();
            work.records.push_returned(Returned {
                run,
                at,
                ended: match failure {
                    Failure::Guarded => Ending::Guarded,
                    _ => Ending::Failed,
                },
                calls_line: None,
                failed: Some(FailedAs {
                    failure,
                    obstacle: hindrance.map(|hindrance| hindrance.obstacle),
                    stopped_after_ms,
                }),
            });
            let number = rounds_ended(work, run);
            work.spent.insert((run, number), spent);
            if kept {
                work.back.insert(
                    (run, number),
                    Back::Failed {
                        why: why.clone(),
                        failure,
                        resets,
                        hindrance,
                        outside: Vec::new(),
                    }
                    .into(),
                );
                // default: told is none only for a run never started, which a round under way rules out.
                let told = told(&flow.flow, &work.records, run).unwrap_or_default();
                if let Some(pausing) = run::pausing(&log(flow, work, run, &told)?) {
                    let at = work.tick();
                    work.records.push_pauses(Pause {
                        paused: true,
                        at,
                        by: Pauser::Engine,
                        why: Some(pausing_words(
                            &flow.waits.paused,
                            &pausing,
                            &why,
                            &message_of(work, run, number),
                        )),
                        waits_for: Vec::new(),
                        batch: None,
                        waits_on_owner: false,
                    });
                }
            }
        }
        Event::Answer {
            question,
            version,
            option,
            why,
        } => {
            asked::answer(flow, work, question, version, option, why)?;
            asked::tell(flow, work)?;
        }
        Event::Remarked {
            question,
            version,
            text,
            reservation,
            awaits,
        } => remark::write(flow, work, question, version, text, reservation, awaits).map_err(Refused::NoRemark)?,
        Event::Said { to, words } => spoken::said(flow, work, to, words, effects)?,
        Event::SaidToRound { run, versions } => spoken::heard(flow, work, run, versions)?,
        Event::Anew { line, why } => {
            // A request for a new session is taken only of a work that goes on. Any other reason records a session a
            // round began or compacted, or one begun for a round that failed, which is kept even where that round is
            // the one a stop came of.
            if matches!(why, work::Why::Architect | work::Why::Owner)
                && let Some(end) = end_of(flow, work).or_else(|| decide::stopping(&work.records))
            {
                return Err(Refused::HasEnded(end));
            }
            if !flow
                .cells
                .iter()
                .any(|cell| cell.line.as_deref() == Some(line.as_str()))
            {
                return Err(Refused::NoSuchLine(line));
            }
            let at = work.tick();
            work.sessions.push(Session { at, line, why });
        }
        Event::Pinged {
            line,
            session,
            spent,
            failed,
            on,
        } => {
            if !flow
                .cells
                .iter()
                .any(|cell| cell.line.as_deref() == Some(line.as_str()))
            {
                return Err(Refused::NoSuchLine(line));
            }
            let at = work.tick();
            let compactions = spent.compactions;
            work.pinged.push(Pinged {
                at,
                line: line.clone(),
                session,
                spent,
                failed,
                on,
            });
            // Count a ping's compactions as a round's. Neither starts a session or runs a cell.
            for _ in 0..compactions {
                let at = work.tick();
                work.sessions.push(Session {
                    at,
                    line: line.clone(),
                    why: work::Why::Compacted,
                });
            }
        }
    }
    Ok(())
}

/// Keeps the merge that landed `commit` on main, the check having judged `checked`: once, however often it is said.
fn keep_merge(work: &mut Work, checked: String, commit: String) {
    if work.merges.iter().any(|m| m.checked == checked && m.commit == commit) {
        return;
    }
    let at = work.tick();
    work.merges.push(Merged { at, checked, commit });
}

/// Keeps an item question asked by the architect, as the talk's next message. One that says nothing, or offers fewer
/// than two options or recommends none of them, is refused. Whether a question of whether an item on hold is to start
/// may be asked is the driver's to judge, as the hold is its item's.
fn ask_in_talk(work: &mut Work, mut question: work::talk::ItemQuestion) -> Result<(), Refused> {
    if question.ask.trim().is_empty()
        || question.why.trim().is_empty()
        || question.options.len() < 2
        || question
            .options
            .iter()
            .any(|option| option.way.does.trim().is_empty() || option.way.follows.trim().is_empty())
    {
        return Err(Refused::SaysNothing);
    }
    let n = work::talk::latest(work) + 1;
    if question.option(question.recommends).is_none() {
        return Err(Refused::NotAnOption {
            question: n.to_string(),
            option: question.recommends,
        });
    }
    question.pause = None;
    let at = work.tick();
    work::talk::keep_message(
        work,
        work::Talked {
            at,
            n,
            who: work::talk::Who::Architect,
            to: work::talk::Who::Owner,
            after: 0,
            text: String::new(),
            question: Some(question),
        },
    );
    Ok(())
}

/// Takes back an item question the owner has not chosen an option of, for the architect's reason
/// ([`Event::WithdrewInTalk`]).
fn withdraw_in_talk(work: &mut Work, message: u64, reason: String) -> Result<(), Refused> {
    let Some(question) = work::talk::question(work, message) else {
        return Err(Refused::NoSuchQuestion(message.to_string()));
    };
    let version = question.version;
    if let Some(answer) = work::talk::answer(work, message, version) {
        return Err(Refused::AlreadyAnswered {
            question: message.to_string(),
            option: answer.option,
        });
    }
    if work::talk::withdrawn(work, message).is_some() {
        return Err(Refused::NotTheLatest {
            question: message.to_string(),
            version,
            latest: None,
        });
    }
    if reason.trim().is_empty() {
        return Err(Refused::SaysNothing);
    }
    let at = work.tick();
    work::talk::keep_withdrawal(work, work::talk::ItemWithdrawal { at, message, reason });
    Ok(())
}

fn lift_pause(work: &mut Work) {
    let at = work.tick();
    work.records.push_pauses(Pause {
        paused: false,
        at,
        by: Pauser::Person,
        why: None,
        waits_for: Vec::new(),
        batch: None,
        waits_on_owner: false,
    });
}

fn cancel(work: &mut Work, why: Option<String>) -> Result<(), Refused> {
    if work.records.merged_outside().is_some() {
        return Err(Refused::AlreadyStopped);
    }
    if work.records.cancelled().is_none() {
        let at = work.tick();
        work.records.push_cancels(at);
        if let Some(why) = why {
            work.why_cancelled.insert(at, why);
        }
        // A cancel is the one end a reopen undoes: the slot the work held is taken back as it ends, so that reopened it
        // holds none until one is given to it.
        if work.records.slot_holds.last().is_some_and(|hold| hold.holds) {
            let at = work.tick();
            work.records.push_slot_holds(SlotHold { at, holds: false });
        }
    }
    Ok(())
}

/// Adds to the records what happened that no flow decides, as [`take`] does, the work having ended so where `end`
/// says it has as its records stand, and `let_go` being the words of the engine's pause where letting go failed; refuses
/// any other thing as decided by a flow that no longer decides the work ([`handle_ended`]).
fn take_kept(end: &dyn Fn(&Work) -> Option<End>, let_go: &str, work: &mut Work, event: Event) -> Result<(), Refused> {
    match event {
        Event::WaitWake { mark, change } => {
            let at = work.tick();
            work::remark::keep_wake(work, work::remark::Wake { at, mark, change });
        }
        Event::Look => {}
        Event::Paused {
            by,
            why,
            waits_for,
            batch,
        } => {
            // The engine's pause of a work that has ended, as one a carrier asks for as a round of a cancelled work
            // ends, would hold back nothing and say what is not so: it adds nothing.
            if by == Pauser::Engine && end(work).is_some() {
                return Ok(());
            }
            // The owner's pause of a work that has ended would hold nothing back.
            if let Some(end) = end(work).filter(|_| by == Pauser::Person) {
                return Err(Refused::HasEnded(end));
            }
            let at = work.tick();
            work.records.push_pauses(Pause {
                paused: true,
                at,
                by,
                why,
                waits_for,
                batch,
                waits_on_owner: false,
            });
        }
        Event::SlotHeld { holds } => {
            let holds_now = work.records.slot_holds.last().is_some_and(|hold| hold.holds);
            if end(work).is_none() && holds_now != holds {
                let at = work.tick();
                work.records.push_slot_holds(SlotHold { at, holds });
            }
        }
        Event::Followed { added, why } => {
            // One followed already adds nothing: the entry that stands keeps its baseline.
            if !work.records.followed() {
                let at = work.tick();
                // What is added with the follow option is wholly new to the owner; what someone asks to follow later is
                // new from the moment it is followed.
                let (cause, baseline) = match added {
                    true => (FollowCause::Added, None),
                    false => (FollowCause::Asked { why }, Some(at)),
                };
                work.records.push_follows(Follow {
                    at,
                    followed: true,
                    cause,
                    baseline,
                });
            }
        }
        Event::Unfollowed { why } => {
            if work.records.followed() {
                let at = work.tick();
                work.records.push_follows(Follow {
                    at,
                    followed: false,
                    cause: FollowCause::Asked { why },
                    baseline: None,
                });
            }
        }
        Event::Cleared { upto } => {
            if upto >= work.tick() {
                return Err(Refused::NoSuchPlace { upto: upto.0 });
            }
            // What was cleared already is not cleared again: a clear is kept only past every one before it, so the last
            // reaches furthest.
            if work.records.clears.last().is_none_or(|c| c.upto < upto) {
                let at = work.tick();
                work.records.push_clears(Cleared {
                    at,
                    upto,
                    reach: Reach::Sections,
                });
            }
        }
        Event::Marked { of, read } => {
            if !work.records.followed() {
                return Err(Refused::NotFollowed);
            }
            // The message marked, found by its number among the talk's, which go up by one as each is said, or as the
            // run's write of the cell's words at its place, through the index kept of the records.
            let there = match &of {
                Heard::Talk { n } => work::talk::message(work, *n).is_some_and(|m| m.to == work::talk::Who::Owner),
                Heard::Reply { block, at } => (work.records.run_write_at(block, *at)).is_some_and(|w| !w.empty),
            };
            if !there {
                return Err(Refused::NoSuchMessage);
            }
            // A message that stands as the mark says is not marked again.
            if work::conversation::is_read(work, &of) != read {
                let at = work.tick();
                work.records.push_read_marks(ReadMark { at, of, read });
            }
        }
        Event::Talked { who, to, after, text } => {
            if let work::talk::Who::Line(line) = to {
                // This path has no live flow in which a line could take the message.
                return Err(Refused::NoOneSpokenTo(if end(work).is_some() {
                    spoken::NoOne::Ended
                } else {
                    spoken::NoOne::NoneOfTheLine(line)
                }));
            }
            spoken::talked(work, who, to, after, text)?;
        }
        // Without a live flow no line has an input to write it into.
        Event::Fyi { to, .. } => {
            let work::talk::Who::Line(line) = to else {
                return Err(Refused::NoFyi);
            };
            return Err(Refused::NoOneSpokenTo(if end(work).is_some() {
                spoken::NoOne::Ended
            } else {
                spoken::NoOne::NoneOfTheLine(line)
            }));
        }
        Event::AskedInTalk { question } => ask_in_talk(work, question)?,
        Event::AnsweredInTalk {
            message,
            version,
            option,
        } => {
            let Some(question) = work::talk::question(work, message) else {
                return Err(Refused::NoSuchQuestion(message.to_string()));
            };
            if work::talk::withdrawn(work, message).is_some() {
                return Err(Refused::NotTheLatest {
                    question: message.to_string(),
                    version,
                    latest: None,
                });
            }
            if question.version != version {
                return Err(Refused::NotTheLatest {
                    question: message.to_string(),
                    version,
                    latest: Some(question.version),
                });
            }
            if let Some(answer) = work::talk::answer(work, message, version) {
                if answer.option != option {
                    return Err(Refused::AlreadyAnswered {
                        question: message.to_string(),
                        option: answer.option,
                    });
                }
            } else {
                let chosen = question.option(option).ok_or_else(|| Refused::NotAnOption {
                    question: message.to_string(),
                    option,
                })?;
                // What a choice does to the item's hold is the driver's: the work keeps the choice, and a cancel.
                match chosen.action {
                    work::talk::ChoiceAction::Record
                    | work::talk::ChoiceAction::Unhold
                    | work::talk::ChoiceAction::KeepOnHold => {}
                    work::talk::ChoiceAction::Cancel => cancel(work, Some(chosen.way.does.clone()))?,
                }
                let at = work.tick();
                work::talk::keep_answer(
                    work,
                    work::talk::ItemAnswer {
                        at,
                        message,
                        version,
                        option,
                    },
                );
            }
        }
        Event::WithdrewInTalk { message, reason } => withdraw_in_talk(work, message, reason)?,
        Event::Resumed => {
            // A work that has ended is let on only to try again to let go of what it holds: what ended it is said
            // first, as it tells the owner how the work could run again, paused or not.
            if let Some(end) = end(work).filter(|end| !letting_go_failed(*end, &work.records)) {
                return Err(Refused::HasEnded(end));
            }
            if !decide::paused(&work.records) {
                return Err(Refused::NotPaused);
            }
            lift_pause(work);
        }
        Event::Done { halt, result } => {
            if work.records.halted_of(halt).is_none() {
                return Err(Refused::NoSuchHalt(halt));
            }
            if done(work, halt).is_some() {
                return answered_again(work, halt, result);
            }
            // The call of a run that was abandoned has its result too: that it was withdrawn, or what came back
            // before it could be.
            let at = work.tick();
            work.records.push_done(Done { halt, at });
            work.results.insert(halt, result.into());
        }
        Event::Verified {
            halt,
            result,
            waits,
            brought,
        } => {
            if work.records.halted_of(halt).is_none() || done(work, halt).is_some() {
                return take_kept(end, let_go, work, Event::Done { halt, result });
            }
            if !waits.is_empty() {
                let at = work.tick();
                work.records.push_call_progress(CallProgress {
                    at,
                    evidence: CallEvidence::Disposed { halt, waits },
                });
            }
            take_kept(end, let_go, work, Event::Done { halt, result })?;
            if brought {
                work.brought.insert(halt, ());
            }
        }
        // Taken as the same result would be, and what came of it is kept where the result was taken: an answer to a
        // call already answered that the engine drops keeps nothing.
        Event::Queried { halt, result, outcome } => {
            let (answered, made) = (done(work, halt), work.made_again.len());
            take_kept(end, let_go, work, Event::Done { halt, result })?;
            let at = match answered {
                None => done(work, halt),
                Some(_) => work.made_again.after(made).last().map(|m| m.at),
            };
            if let Some(at) = at {
                work.query_outcomes.push(work::Queried { at, halt, outcome });
            }
        }
        // Taken as the same result would be, and marked as one whose text the work's records keep.
        Event::Brought { halt, result } => {
            take_kept(end, let_go, work, Event::Done { halt, result })?;
            work.brought.insert(halt, ());
        }
        Event::Ran { run, attempt, on } => {
            let number = began(work, run);
            if !work.records.run_unended(run) {
                return Err(Refused::NoRoundUnderWay(run));
            }
            let at = work.tick();
            work.ran.push(Ran {
                at,
                run,
                round: number,
                attempt,
                on,
            });
        }
        Event::Filled { run, attempt, fills } => {
            let number = began(work, run);
            if !work.records.run_unended(run) {
                return Err(Refused::NoRoundUnderWay(run));
            }
            let at = work.tick();
            work.filled.push(Filled {
                at,
                run,
                round: number,
                attempt,
                fills,
            });
        }
        Event::Measured { run, attempt, measures } => {
            let number = began(work, run);
            if !work.records.run_unended(run) {
                return Err(Refused::NoRoundUnderWay(run));
            }
            let at = work.tick();
            work.measured.push(Measured {
                at,
                run,
                round: number,
                attempt,
                measures,
            });
        }
        Event::LeftBehind { of, processes } => {
            match &of {
                Left::Try { run, round, .. } | Left::Act { run, round } => {
                    let number = began(work, *run);
                    if !work.records.run_unended(*run) || number != *round {
                        return Err(Refused::NoRoundUnderWay(*run));
                    }
                }
                Left::Call { call } => {
                    if work.records.halted_of(*call).is_none() {
                        return Err(Refused::NoSuchHalt(*call));
                    }
                    if done(work, *call).is_some() {
                        return Err(Refused::AlreadyDone(*call));
                    }
                }
                Left::Ping { .. } => {}
                // A round that began, as a fork's cost is kept: a fork is asked of a round that ran, under way or not.
                Left::Fork { run, round } => {
                    if *round == 0 || *round > began(work, *run) {
                        return Err(Refused::NoSuchRound {
                            run: *run,
                            round: *round,
                        });
                    }
                }
            }
            let at = work.tick();
            work.left_behind.push(LeftBehind { at, of, processes });
        }
        Event::SaidSession { run, attempt, id } => {
            let number = began(work, run);
            if !work.records.run_unended(run) {
                return Err(Refused::NoRoundUnderWay(run));
            }
            let at = work.tick();
            work.said_sessions.push(SaidSession {
                at,
                run,
                round: number,
                attempt,
                id,
            });
        }
        Event::BeganOn { run, round, head } => {
            // The round under way, which its carrier says before its program is started.
            if round == 0 || round != began(work, run) {
                return Err(Refused::NoSuchRound { run, round });
            }
            if !work.records.run_unended(run) {
                return Err(Refused::NoRoundUnderWay(run));
            }
            // Said again for the same round, it is kept once: what was kept for it was kept since the round began.
            let kept = match work.records.round_place(run, round) {
                Some(began) => work.began_on.since(began, |b| b.at),
                None => work.began_on.as_slice(),
            };
            if kept.iter().any(|b| b.run == run && b.round == round) {
                return Ok(());
            }
            let at = work.tick();
            work.began_on.push(BeganOn { at, run, round, head });
        }
        Event::MainConflicted { run, main, files } => {
            if !work.records.run_unended(run) {
                return Err(Refused::NoRoundUnderWay(run));
            }
            // Said again for the same run, as of a run's rounds read back after a stop, it is kept once.
            if work.main_conflicts.iter().any(|c| c.run == run) {
                return Ok(());
            }
            let at = work.tick();
            work.main_conflicts.push(work::MainConflict { at, run, main, files });
        }
        Event::RestoreKept {
            run,
            round,
            began: on,
            agents,
            files,
        } => {
            if round == 0 || round > began(work, run) {
                return Err(Refused::NoSuchRound { run, round });
            }
            let same = |r: &Restore| {
                r.run == run && r.round == round && r.began == on && r.agents == agents && r.files == files
            };
            if work::restores::owed(work).iter().any(|r| same(r)) {
                return Ok(());
            }
            let at = work.tick();
            work.restores.push(Restore {
                at,
                run,
                round,
                began: on,
                agents,
                files,
            });
        }
        Event::RestoreCame { run, round, outcome } => {
            let kept = work.restores.iter().rfind(|r| r.run == run && r.round == round);
            let Some(of) = kept
                .map(|r| r.at)
                .filter(|of| work::restores::outcome(work, *of).is_none())
            else {
                return Ok(());
            };
            let at = work.tick();
            work.restored.push(Restored { at, of, outcome });
        }
        Event::ForkBegan {
            run,
            round,
            n,
            payer,
            reading,
        } => {
            // A round that began, as a fork's cost is kept: a fork is asked of a round that ran, of a work that has
            // ended too.
            if round == 0 || round > began(work, run) {
                return Err(Refused::NoSuchRound { run, round });
            }
            let at = work.tick();
            work.fork_began.push(ForkBegan {
                at,
                run,
                round,
                n,
                payer,
                reading,
            });
        }
        Event::Forked {
            run,
            round,
            took,
            payer,
            ref on,
        }
        | Event::ForkRead {
            run,
            round,
            took,
            payer,
            ref on,
            ..
        } => {
            let on = on.clone();
            // A round that began, at the place its run's entry says; a work that has ended has its fork's cost too.
            if round == 0 || round > began(work, run) {
                return Err(Refused::NoSuchRound { run, round });
            }
            let at = work.tick();
            let reading = match event {
                Event::ForkRead { reading, .. } => Some(reading),
                _ => None,
            };
            work.forked.push(Forked {
                at,
                run,
                round,
                took,
                payer,
                reading,
                on,
            });
        }
        // No round of this work is checked: the fork is of a round of the work `of`, which checked it.
        Event::ForkPaid {
            of,
            run,
            round,
            took,
            on,
        } => {
            let at = work.tick();
            work.paid.push(ForkPaid {
                at,
                of,
                run,
                round,
                took,
                on,
            });
        }
        Event::Pulled { number, url } => {
            // Found again at each check, the same pull request is kept once.
            if (work.pulls.last()).is_some_and(|last| last.number == number && last.url == url) {
                return Ok(());
            }
            let at = work.tick();
            work.pulls.push(Pulled { at, number, url });
        }
        Event::Merged { checked, commit } => keep_merge(work, checked, commit),
        Event::LotChecked { check } => {
            // Said again by a round tried again on the same verdict, it is kept once.
            if work.records.lot_checks.iter().any(|kept| kept.check == check) {
                return Ok(());
            }
            let at = work.tick();
            work.records.push_lot_checks(LotChecked { at, check });
        }
        Event::CheckCi { run, round, operation } => {
            if work.records.run_unended(run) && work.records.rounds_of(run).0 == round {
                let at = work.tick();
                work.keep_check_ci(work::CheckCi {
                    at,
                    run,
                    round,
                    operation,
                });
            }
        }
        Event::WorkflowCancel { key, state } => {
            let answered = state.answered();
            let Some(halted) = work.records.halted_of(key.call) else {
                return Err(Refused::NoSuchHalt(key.call));
            };
            let store_key = (key.clone(), answered);
            if work.workflow_cancellations.get(&store_key).is_some() {
                return Ok(());
            }
            if answered {
                if work.workflow_cancellations.get(&(key, false)).is_none() {
                    return Ok(());
                }
            } else if !matches!(
                work.halts.get(&key.call),
                Some(work::Halt::Asked(work::Ask::Tool { .. }))
            ) || done(work, key.call).is_some()
                || work.records.run_abandoned(halted.run)
                || end(work).is_some()
            {
                return Ok(());
            }
            let at = work.tick();
            work.workflow_cancellations
                .insert(store_key, work::WorkflowCancellation { at, state });
        }
        Event::MergeSent { pull, checked } => {
            let at = work.tick();
            work.records.push_merge_sent(MergeSent { at, pull, checked });
        }
        Event::MergeSettled { pull, checked, landed } => {
            // The latest request for this pull request that has no answer and asked to merge the commit is the one
            // answered: said where there is none, nothing is kept.
            let unanswered = (work.records.merge_sent.iter().rev())
                .find(|m| {
                    m.pull == pull && m.checked == checked && !work.records.merge_settled.iter().any(|s| s.sent == m.at)
                })
                .map(|m| m.at);
            if let Some(sent) = unanswered {
                let at = work.tick();
                work.records.push_merge_settled(MergeSettled { at, sent, landed });
                // A request lands the very commit it asked to merge, so the merge is kept with its answer: in one
                // save, whatever then becomes of the merge's round.
                if landed {
                    keep_merge(work, checked.clone(), checked);
                }
            }
        }
        Event::MergesNotLanded { pull } => {
            // Each request for this pull request that has no answer is answered, the earliest first, in an entry of its
            // own: said where none waits, nothing is kept.
            let unanswered: Vec<Seq> = (work.records.merge_sent.iter())
                .filter(|m| m.pull == pull && !work.records.merge_settled.iter().any(|s| s.sent == m.at))
                .map(|m| m.at)
                .collect();
            for sent in unanswered {
                let at = work.tick();
                work.records.push_merge_settled(MergeSettled {
                    at,
                    sent,
                    landed: false,
                });
            }
        }
        Event::Timed { reading } => {
            // Read again after the engine started again, the same run is kept once: a reading of it comes after what
            // asked for it, so those kept since then are read, and every one where what asked for it is not known.
            let kept = match asked_at(work, &reading.asking) {
                Some(asked) => work.timed.since(asked, |t| t.at),
                None => work.timed.as_slice(),
            };
            if kept.iter().any(|t| t.reading.same_run(&reading)) {
                return Ok(());
            }
            let at = work.tick();
            work.timed.push(Timed {
                at,
                reading: reading.normalised(),
            });
        }
        Event::ShortOfTime { call, budget, tests } => {
            let Some(called) = work.records.halted_of(call) else {
                return Err(Refused::NoSuchHalt(call));
            };
            // Said again after the engine started again, as the same call reads the same run again, it is kept once:
            // what was kept of the call was kept since it was made.
            if (work.short_of_time.since(called.at, |s| s.at).iter()).any(|s| s.call == call) {
                return Ok(());
            }
            if done(work, call).is_some() {
                return Err(Refused::AlreadyDone(call));
            }
            let at = work.tick();
            work.short_of_time.push(ShortOfTime {
                at,
                call,
                budget,
                tests,
            });
        }
        Event::NotReleased { why } => {
            // The engine's pause of the ended work, with why: the owner sees it where the engine's other reasons are,
            // and letting the work on tries again.
            if release(end(work), work).is_none() {
                return reopened_since(work);
            }
            let at = work.tick();
            work.records.push_pauses(Pause {
                paused: true,
                at,
                by: Pauser::Engine,
                why: Some(flow::agents::fill(let_go, &[("why", &flow::agents::sentence(&why))])),
                waits_for: Vec::new(),
                batch: None,
                waits_on_owner: false,
            });
        }
        Event::Released => {
            // Said twice, as by a carrier that let go again after the engine started again, it was let go once.
            if work.records.released().is_some() {
                return Ok(());
            }
            if release(end(work), work).is_none() {
                return reopened_since(work);
            }
            let at = work.tick();
            work.records.push_releases(at);
        }
        _ => return Err(Refused::NotInstalled),
    }
    Ok(())
}

/// What a carrier's word about letting go comes to where the work has nothing to let go: nothing, where the work was
/// reopened since it last ended, as a word about the letting go of that end; the work makes its place again as it is
/// let on. Otherwise it cannot have happened.
fn reopened_since(work: &Work) -> Result<(), Refused> {
    let r = &work.records;
    let reopened = (r.reopens.iter().max()).is_some_and(|reopen| r.cancels.iter().all(|cancel| cancel < reopen));
    if reopened { Ok(()) } else { Err(Refused::NotToRelease) }
}

/// When something that happened is taken: the first place given to its entries, the time, the room the engine leaves
/// the work, and which rounds may begin.
#[derive(Clone, Copy)]
struct At<'a> {
    from: Seq,
    now: Time,
    room: Room,
    hold: &'a Hold,
}

impl At<'_> {
    /// When the entry at this place was added: now, for one added for what is being taken; none where the records hold
    /// no time of it.
    fn time_of(self, work: &Work, place: Seq) -> Option<Time> {
        if place >= self.from {
            return Some(self.now);
        }
        work.time_of(place)
    }

    /// Whether the rounds of the cell are held ([`Hold::holds`]).
    fn holds(self, flow: &Compiled, cell: &CellId) -> bool {
        self.hold.holds(flow, cell)
    }
}

/// Asks the deciding code what follows, and does it, until the work has a round under way, waits or has ended. Each
/// time round abandons a run, starts one, which then begins its round or rests, or goes on with one, which then
/// finishes, makes a wait or rests at a limit: so no more often than twice the runs the work has started, and once
/// for each cell besides. Going round more often, the deciding code decides without end on these records, which is
/// refused with what it decided last, rather than the engine holding the process for ever.
fn advance(flow: &Compiled, work: &mut Work, at: At<'_>, effects: &mut Vec<Effect>) -> Result<(), Refused> {
    let bound = 2 * work.records.started.len() + flow.cells.len() + 2;
    let mut passes = 0;
    loop {
        let decision = decide_in(&flow.flow, &work.records, at.room);
        passes += 1;
        if passes > bound {
            return Err(Refused::WithoutEnd(decision));
        }
        // A cell that gathers whose earliest version gathered has waited as long as its file says has gathered long
        // enough: that is recorded, and the walk taken again runs it. Till then the work waits.
        if let Some((cell, since)) = gathering::gathering(&decision) {
            let due = (at.time_of(work, since)).and_then(|since| gathering::until(flow, cell, since));
            if due.is_none_or(|due| due > at.now) {
                return Ok(());
            }
            let cell = cell.clone();
            let place = work.tick();
            work.records.push_gathered(Gathered { cell, at: place });
            continue;
        }
        let run = match decision {
            // A run of a cell whose rounds are held is not started: its first round could not begin.
            Decision::Run { cell, .. } if at.holds(flow, &cell) => return Ok(()),
            Decision::Run { cell, because, basis } => {
                let run = RunId(work.name());
                let at = work.tick();
                work.records.push_started(Started {
                    run,
                    cell,
                    at,
                    because,
                    basis,
                });
                run
            }
            Decision::GoOn { run, .. } => run,
            Decision::Hurry {
                run, block, version, ..
            } => {
                // The round under way is told to hand in what it has, and goes on: it is not stopped.
                spoken::hurry(flow, work, run, block, version, effects)?;
                continue;
            }
            Decision::Abandon { run, .. } => {
                // What the run had under way is stopped, and what it rested at is withdrawn.
                if work.records.run_unended(run) {
                    effects.push(Effect::Stop { run });
                }
                effects.extend(open_halts(work, run).into_iter().map(|halt| Effect::Withdraw { halt }));
                let at = work.tick();
                work.records.push_abandoned(Abandoned {
                    run,
                    at,
                    guarded: false,
                    why: None,
                });
                continue;
            }
            Decision::Fault(_)
            | Decision::Ended(_)
            | Decision::Busy { .. }
            | Decision::Paused { .. }
            | Decision::Stopped { .. }
            | Decision::Wait { .. }
            | Decision::Stalled { .. } => {
                return Ok(());
            }
        };
        if !step(flow, work, run, at, effects)? {
            return Ok(());
        }
    }
}

/// Does what the run does next. Says whether the deciding code is to be asked again: it is when the run finished, had
/// a wait made or came to rest for the owner at a limit, and not when a round of it began or is held.
fn step(flow: &Compiled, work: &mut Work, run: RunId, at: At<'_>, effects: &mut Vec<Effect>) -> Result<bool, Refused> {
    let choices = choices(flow);
    let rules = return_rules(flow, work, run);
    let answers = answers(flow, work, run);
    // What the round was told is read from the run's start, and the deciding code names no run it has no start of: a run
    // with no start record is refused here, saying so.
    let started = work.records.started_of(run);
    let (Some(started), Some(told)) = (started, told(&flow.flow, &work.records, run)) else {
        return Err(Refused::RunLacks { run, what: "its start" });
    };
    let stuck = |dealt_with: &[BlockId], writes: &[Write], asks: &[run::Asking]| {
        stuck_blocks(flow, work, &choices, run, dealt_with, writes, asks)
    };
    let asked = |name: &str| decide::questions::asked_of_run(&flow.flow, &work.records, run, name);
    let Some(requires) = requires(
        flow,
        &choices,
        &rules,
        &answers,
        &told,
        Some(run::Stuck(&stuck)),
        run::AskedOf(&asked),
        work,
        run,
    ) else {
        return Err(Refused::RunLacks {
            run,
            what: "its cell in the flow",
        });
    };
    let cell = started.cell.clone();
    // A run entered for the results of its cell's calls is given them in its first round.
    let results = started.because.iter().find_map(|cause| match cause {
        decide::Cause::Results { halts: calls } => Some(calls.clone()),
        _ => None,
    });
    let log = log(flow, work, run, &told)?;
    let next = run::next(&log, requires, hold_in(&flow.flow, &work.records, run, at.room));
    // While the cell's rounds are held, none begins; the run rests until they may.
    let begins = matches!(next, Step::Begin | Step::Retry | Step::SendBack { .. });
    if begins && at.holds(flow, &cell) {
        return Ok(false);
    }
    // A round of a run given results the work does not hold, as those of a tool whose results are not kept once the
    // work was read from the store again, does not begin: each such call is made again, and the run rests until it has
    // their results. A call made again while its answer is still to come is answered twice, and the second is dropped
    // ([`answered_again`]).
    if begins {
        let lost = made_again(work, run);
        if !lost.is_empty() {
            effects.extend(lost);
            return Ok(false);
        }
    }
    let mut written_over = Vec::new();
    let given = match next {
        // default: a round that took no results is given the task, which is how a run begins.
        Step::Begin => results.map_or(Given::Task, Given::Results),
        Step::Retry => {
            let Some(given) = work.given.get(&(run, rounds_ended(work, run))) else {
                return Err(Refused::RunLacks {
                    run,
                    what: "what its last round was given",
                });
            };
            given.clone()
        }
        Step::SendBack { unmet } => {
            // The round that rewrites a return that would have written over what it never saw is told of the version.
            written_over = (unmet.iter())
                .filter_map(|u| match u {
                    Unmet::WrittenOver { block, version } => Some((block.clone(), *version)),
                    _ => None,
                })
                .collect();
            Given::SentBack(unmet)
        }
        Step::Wait { failed, ms, not_before } => {
            // The wait is counted from the end of the round that failed, and where the host named a time, ends not
            // before it.
            let ended_at = (work.records.returns_of_run(run).iter()).map(|r| r.at).max();
            let Some(ended_at) = ended_at else {
                return Err(Refused::RunLacks {
                    run,
                    what: "the end of the round that failed",
                });
            };
            let Some(ended) = at.time_of(work, ended_at) else {
                return Err(Refused::RunLacks {
                    run,
                    what: "the time of the end of the round that failed",
                });
            };
            // default: a host that names no retry time gives the wait no lower bound, so the wait ends at the time the
            // failure counted for.
            let until = Time((ended.0.saturating_add(ms)).max(not_before.unwrap_or(0)));
            rest_at(work, run, None, Halt::Wait { until, failed }, effects);
            return Ok(true);
        }
        Step::Finish { dealt_with, writes } => {
            finish(flow, work, run, &log, dealt_with, writes, effects)?;
            return Ok(true);
        }
        Step::AtLimit(limit) => {
            rest_at(work, run, Some(Who::Owner), Halt::AtLimit(limit), effects);
            return Ok(true);
        }
        Step::Rest { .. } | Step::UnderWay | Step::Held => return Ok(false),
    };
    let anew = told_anew(flow, work, run, &cell);
    let at = work.tick();
    work.records.push_rounds(Round { run, at });
    for (block, version) in written_over.into_iter().chain(anew) {
        let at = work.tick();
        work.records.push_put_in(PutIn {
            adopted_main: false,
            run,
            block,
            version,
            at,
        });
    }
    let number = began(work, run);
    work.given.insert((run, number), given.clone());
    effects.push(Effect::Round {
        run,
        cell,
        number,
        given,
    });
    Ok(false)
}

/// Takes the run's return, which met everything the flow requires: the calls it asks for are made, and the run
/// finishes, recording what it dealt with, the blocks it wrote and their content under the place of the finish, and
/// then the questions it asks, asks anew or withdraws, each a
/// version of its own and of its cell's questions, and after them the question of each test of an answer that reads a
/// block it wrote, which the engine asks ([`asked::of_tests`]). A run kept from before a return that asks ended its run
/// made all its calls at once as it was taken, and rested at them, unless the owner's word at the limit of calls was
/// asked for first: such a run finishes making none again, or all it asked for where it made none, and its cell is owed
/// those it made. The run keeps, as it finishes, the observations its returns said that it keeps (crate `work`, module
/// `observations`). A run that dealt with something writes that
/// its cell has handed its work in, where the cell has a datum of that ([`handed_in`]). What the run returns is what
/// its returns come to taken together (`run::together`): of each block it writes, its content is the latest return's
/// that wrote it, and so is each question it asks.
fn finish(
    flow: &Compiled,
    work: &mut Work,
    run: RunId,
    log: &run::Log,
    dealt_with: Vec<BlockId>,
    writes: Vec<Write>,
    effects: &mut Vec<Effect>,
) -> Result<(), Refused> {
    let completing = work
        .records
        .started_of(run)
        .is_some_and(|started| flow.flow.completing().contains(&started.cell));
    if completing {
        let words = &flow.waits.abandoned;
        let why = match decide::check_completion_finish(&flow.flow, &work.records, run) {
            Err(CompletionInvalidated::Input(block)) => Some(flow::agents::fill(
                &words.completion_input_changed,
                &[("block", block.as_str())],
            )),
            Err(CompletionInvalidated::Conditions) => Some(words.completion_conditions_changed.clone()),
            Ok(()) if work.merge_may_have_landed() => Some(words.completion_merge_pending.clone()),
            Ok(()) => None,
        };
        if let Some(why) = why {
            let at = work.tick();
            work.records.push_abandoned(Abandoned {
                run,
                at,
                guarded: false,
                why: Some(why),
            });
            return Ok(());
        }
    }
    let mut questions = Vec::new();
    let mut waits = None;
    let mut waits_for_questions = None;
    let mut read = Vec::new();
    let mut branch_tree = None;
    let round = rounds_ended(work, run);
    let (asks, handed) = match work.back.get(&(run, round)).map(|back| &**back) {
        Some(Back::Returned {
            asks,
            waits_for,
            read: on_branch,
            branch_tree: tree,
            ..
        }) => {
            branch_tree = tree.clone();
            // What the returns of the run come to taken together (`run::together`): each block it writes as the latest
            // return that wrote it did, and each question it asks as the latest return that asked it did.
            // default: only a return that came reaches here, so the taken-together returns exist, and a write with no
            // handed content is what the round read from the branch.
            let taken = run::together(&log.rounds, questions_block(flow, work, run)).unwrap_or_default();
            questions = (taken.questions.iter())
                .filter_map(|asked| work.asked_by(run, round, &asked.name).cloned())
                .collect();
            waits = waits_for.clone();
            waits_for_questions = taken.waits_for_questions;
            read = on_branch.clone();
            let handed: Vec<work::Handed<Text>> = (writes.iter())
                .filter_map(|w| latest_handed(work, run, round, &w.block))
                .collect();
            (asks.clone(), handed)
        }
        Some(Back::HandedIn(handed)) => (Vec::new(), handed.clone()),
        Some(Back::Asked(asks)) => {
            let r = &work.records;
            let ended_at = (r.returns_of_run(run).iter()).map(|e| e.at).max();
            let made = (r.halts_of_run(run).iter())
                .any(|c| ended_at.is_none_or(|e| c.at > e) && matches!(work.halts.get(&c.halt), Some(Halt::Asked(_))));
            (if made { Vec::new() } else { asks.clone() }, Vec::new())
        }
        Some(Back::Failed { .. }) | None => (Vec::new(), Vec::new()),
    };
    // `take` refuses a return that asks for a person, so each call asked for here is of a tool, which the engine makes
    // itself.
    let asked = !asks.is_empty();
    // The row of calls the cell's runs asked in is read before this run's calls are rested at, so that none of them is
    // in it.
    let row = if asked { row_of_calls(work, run) } else { Vec::new() };
    let halts: Vec<HaltId> = asks
        .into_iter()
        .map(|ask| rest_at(work, run, None, Halt::Asked(ask), effects))
        .collect();
    let anew = judge_requests(work, &row, &halts);
    if asked && dealt_with.is_empty() {
        let evidence = track_calls(flow, &work.records, run)
            .into_iter()
            .chain(new_requests(flow, work, run, &anew))
            .chain(branch_tree.and_then(|tree| judge_tree(work, run, tree)));
        for evidence in evidence.collect::<Vec<_>>() {
            let at = work.tick();
            work.records.push_call_progress(CallProgress { at, evidence });
        }
    }
    let at = work.tick();
    // A version has a text of its own: what came back may be saved already, under its own row, which is not the row the
    // version is kept in.
    for h in handed {
        work.contents.insert((h.block, at), Text::from(h.content.read()?));
    }
    // What the round committed, as the carrier read it of the branch as the round ended, is among what the run writes
    // where the deciding code took it, which it does where the block does not say it already (decision
    // a-version-read-at-a-rounds-end-is-that-rounds).
    for r in read.into_iter().filter(|r| writes.iter().any(|w| w.block == r.block)) {
        let version = (r.block, at);
        if !work.contents.contains_key(&version) {
            work.contents.insert(version, Text::from(r.content.read()?));
        }
    }
    let cell = work.records.started_of(run).map(|s| s.cell.clone());
    let handed_in = !dealt_with.is_empty();
    let written: Vec<BlockId> = writes.iter().map(|w| w.block.clone()).collect();
    let asked_here: Vec<run::Asking> = (questions.iter())
        .map(|question| run::Asking {
            name: question.name().to_string(),
            waits: matches!(question, work::Question::Asked { waits: true, .. }),
            withdrawn: matches!(question, work::Question::Withdrawn { .. }),
        })
        .collect();
    let waits_for_questions = decide::standing_waits(&flow.flow, &work.records, run, waits_for_questions, &asked_here);
    work.records.push_finished(Finished {
        run,
        at,
        writes,
        dealt_with: Some(dealt_with),
        waits_for: waits,
        waits_for_questions,
    });
    work::observations::keep(work, run);
    if handed_in && let Some(cell) = &cell {
        handed_in::tell(flow, work, cell);
    }
    let asked_before = work.records.questions.len();
    if let Some(cell) = &cell {
        asked::record(flow, work, run, cell, false, &questions);
    }
    // After the run's own questions, the engine asks the question of each test of an answer that reads a block the run
    // wrote.
    asked::of_tests(flow, work, run, &written);
    if work.records.questions.len() > asked_before {
        asked::tell(flow, work)?;
    }
    asked::reconcile_completion(flow, work)?;
    Ok(())
}

/// What the cell's runs before this one asked in its row of calls, as the calls with their asks, the earliest first.
fn row_of_calls(work: &Work, run: RunId) -> Vec<(HaltId, Ask)> {
    let Some(started) = work.records.started_of(run) else {
        return Vec::new();
    };
    let mut row: Vec<(HaltId, Ask)> = (decide::asked_in_call_row(&work.records, &started.cell).iter())
        .filter_map(|halt| match work.halts.get(halt)? {
            Halt::Asked(ask) => Some((*halt, ask.clone())),
            _ => None,
        })
        .collect();
    // Calls are named in the order they were made, so the earliest of the row is the one of the least name.
    row.sort_by_key(|(halt, _)| *halt);
    row
}

/// Judges each call of a tool the run asked, once, as its return is taken: the call that first asked the same request
/// among the row's and this return's earlier ones, itself where none did, kept in `first_asked`. Gives the calls of new
/// requests, which the limit of calls and the records of the calls both read.
fn judge_requests(work: &mut Work, row: &[(HaltId, Ask)], halts: &[HaltId]) -> Vec<HaltId> {
    let mut seen: Vec<(HaltId, Ask)> = row.to_vec();
    let mut anew = Vec::new();
    for halt in halts {
        // default: a halt that is not of a tool, which no return that asks a person gets so far as to rest at, is not a
        // request of a tool, and nothing is judged of it.
        let Some(Halt::Asked(ask @ Ask::Tool { .. })) = work.halts.get(halt) else {
            continue;
        };
        let ask = ask.clone();
        let first = (seen.iter().find(|(_, before)| before.same_request(&ask))).map(|(first, _)| *first);
        if first.is_none() {
            anew.push(*halt);
            seen.push((*halt, ask));
        }
        // default: a request no earlier call asked is first asked by this one.
        work.first_asked.insert(*halt, first.unwrap_or(*halt));
    }
    anew
}

/// The evidence of what the run asked that no earlier run of its cell's row of calls asked: of the calls of new requests
/// ([`judge_requests`]), those of the tools that say a new request is progress. It is judged as the return is taken, with
/// the request in hand, and kept as it was judged: the deciding code reads no request, and a flow of a later day must
/// not judge the past again. A request the tool will refuse counts as new, since no result exists as the return is
/// taken. None where the run dealt with something, which ends the row, or where no request is new.
fn new_requests(flow: &Compiled, work: &Work, run: RunId, anew: &[HaltId]) -> Option<CallEvidence> {
    let anew: Vec<HaltId> = (anew.iter())
        .filter(|halt| {
            matches!(work.halts.get(*halt), Some(Halt::Asked(Ask::Tool { name, .. })) if flow.progress_tools.contains(name))
        })
        .copied()
        .collect();
    (!anew.is_empty()).then_some(CallEvidence::NewRequests { run, halts: anew })
}

/// The evidence of the tree of the work's branch the run's return was taken at: new where the earlier runs of its cell's
/// row of calls kept a tree and none kept this one. The first run of a row to keep one has nothing to differ from. Judged
/// as the return is taken and kept as it was judged, as [`new_requests`] is.
fn judge_tree(work: &Work, run: RunId, tree: String) -> Option<CallEvidence> {
    let cell = &work.records.started_of(run)?.cell;
    let before = decide::trees_in_call_row(&work.records, cell);
    let new = !before.is_empty() && !before.contains(&tree);
    Some(CallEvidence::BranchTree { run, tree, new })
}

/// The watched entries the cell was given and can still dispose of through its calls: of the first block its run was
/// given as new entries, which the cell watches and its flow says the dispositions of are verified
/// (`verifies_dispositions`), the versions from the one its cell consumed before the run to the one the run's basis
/// names.
pub fn track_calls(flow: &Compiled, records: &decide::Records, run: RunId) -> Option<CallEvidence> {
    let start = records.started_of(run)?;
    let spec = &flow.cells[flow.flow.place(&start.cell)?];
    for given in &spec.given {
        if !matches!(given.kind, flow::InputKind::NewEntries(_))
            || !flow.blocks[&given.block].verifies_dispositions
            || !spec.watches.iter().any(|watch| watch.blocks.contains(&given.block))
        {
            continue;
        }
        if let Some(through) = start.basis.get(&given.block).copied().flatten() {
            let from = decide::view::consumed_version_before(records, &start.cell, &given.block, start.at);
            if from.is_none_or(|from| through > from) {
                return Some(CallEvidence::Track {
                    run,
                    block: given.block.clone(),
                    from,
                    through,
                });
            }
        }
    }
    None
}

/// The block as the latest return of the run up to this round that wrote it handed it in: what a return sent back, and
/// completed by later ones, wrote of it that they did not write again stands.
fn latest_handed(work: &Work, run: RunId, round: usize, block: &BlockId) -> Option<work::Handed<Text>> {
    (1..=round).rev().find_map(|n| match &**work.back.get(&(run, n))? {
        Back::Returned { handed, .. } | Back::HandedIn(handed) => handed.iter().find(|h| &h.block == block).cloned(),
        _ => None,
    })
}

/// Records a halt of the run, and gives it to be made.
fn rest_at(work: &mut Work, run: RunId, on: Option<Who>, what: Halt, effects: &mut Vec<Effect>) -> HaltId {
    let halt = HaltId(work.name());
    let at = work.tick();
    work.records.push_halted(Halted { halt, run, on, at });
    work.halts.insert(halt, what.clone());
    effects.push(Effect::Halt { halt, run, what });
    halt
}

/// Holds a call the host could not carry out for now: the engine makes a wait of its own, as long as the host's retry
/// and the number of times the call was held in a row say ([`run::held_wait`]), and records that the call is held until
/// it has its result. A call of a work that has ended or of a run abandoned is withdrawn and not held, and one held
/// already, which was said again, stays as it is.
fn hold_call(
    flow: &Compiled,
    work: &mut Work,
    now: Time,
    (held, obstacle, retry): (HaltId, Obstacle, Option<Retry>),
    effects: &mut Vec<Effect>,
) -> Result<(), Refused> {
    let Some(called) = work.records.halted_of(held) else {
        return Err(Refused::NoSuchHalt(held));
    };
    let of_run = called.run;
    if done(work, held).is_some() {
        return Err(Refused::AlreadyDone(held));
    }
    if end_of(flow, work).is_some() || abandoned(work, of_run) || work.records.is_held(held) {
        return Ok(());
    }
    let times = u32::try_from(work.records.holds(held))
        // default: the count of holds clamps at the largest u32, which only a count beyond four billion reaches.
        .unwrap_or(u32::MAX)
        .saturating_add(1);
    let waiting = run::held_wait(times, retry);
    // default: a host that names no retry time gives the wait no lower bound, so the wait ends when its own delay does.
    let until = Time(now.0.saturating_add(waiting.ms).max(waiting.not_before.unwrap_or(0)));
    let wait = rest_at(work, of_run, None, Halt::Wait { until, failed: times }, effects);
    let at = work.tick();
    work.records.push_held(Held {
        halt: held,
        wait,
        at,
        obstacle,
    });
    Ok(())
}

/// Asks for the calls held until this wait, which has its result now, again, unless their run was abandoned or the work
/// has ended and withdraws them.
fn asked_again(flow: &Compiled, work: &Work, wait: HaltId, effects: &mut Vec<Effect>) {
    if end_of(flow, work).is_some() {
        return;
    }
    for held in work.records.held_until(wait) {
        let Some(called) = work.records.halted_of(held.halt) else {
            continue;
        };
        if done(work, held.halt).is_some() || abandoned(work, called.run) {
            continue;
        }
        if let Some(what) = work.halts.get(&held.halt) {
            effects.push(Effect::Halt {
                halt: held.halt,
                run: called.run,
                what: what.clone(),
            });
        }
    }
}

/// The values of each block of the flow that is a choice.
pub(crate) fn choices(flow: &Compiled) -> BTreeMap<BlockId, Vec<String>> {
    (flow.blocks.iter())
        .filter_map(|(block, declared)| declared.values.clone().map(|values| (block.clone(), values)))
        .collect()
}

/// The rules of which blocks a return of the run's cell holds, as its rounds are told them
/// ([`Compiled::return_rules`]); none where the run's cell is not in the flow.
pub(crate) fn return_rules(flow: &Compiled, work: &Work, run: RunId) -> run::ReturnRules {
    (work.records.started_of(run))
        .and_then(|started| flow.flow.place(&started.cell))
        .map(|place| flow.return_rules(place))
        // default: documented as none where the run's cell is not in the flow, and `requires` refuses that same case
        // right after.
        .unwrap_or_default()
}

/// What the flow requires of what the run's cell returns, with what its round was told; none where the run's cell is
/// not in the flow.
#[allow(clippy::too_many_arguments)]
pub(crate) fn requires<'a>(
    flow: &'a Compiled,
    choices: &'a BTreeMap<BlockId, Vec<String>>,
    rules: &'a run::ReturnRules,
    answered_by: &'a BTreeMap<BlockId, Answer>,
    told: &'a Told,
    stuck: Option<run::Stuck<'a>>,
    asked: run::AskedOf<'a>,
    work: &Work,
    run: RunId,
) -> Option<Requires<'a>> {
    let started = work.records.started_of(run)?;
    let place = flow.flow.place(&started.cell)?;
    let spec = flow.cells.get(place)?;
    Some(Requires {
        outputs: &flow.flow.cells()[place].outputs,
        groups: &flow.flow.cells()[place].groups,
        rules,
        choices,
        returns: spec.returns,
        told,
        answered_by,
        dialogues: &flow.flow.cells()[place].dialogues,
        judges: &flow.flow.cells()[place].judges,
        questions: asked::questions_of(flow, &spec.id),
        stuck,
        asked: Some(asked),
    })
}

/// What a return of the run's cell that meets everything else would leave the work unable to do ([`run::Stuck`]): the
/// blocks of an agent's cell that would let the work go on, as the walk reads the records with the return taken
/// ([`decide::stuck_blocks`]). An act of the engine's has none.
pub(crate) fn stuck_blocks(
    flow: &Compiled,
    work: &Work,
    choices: &BTreeMap<BlockId, Vec<String>>,
    run: RunId,
    dealt_with: &[BlockId],
    writes: &[Write],
    questions: &[run::Asking],
) -> Vec<BlockId> {
    let agent = (work.records.started_of(run))
        .and_then(|s| flow.flow.place(&s.cell))
        .and_then(|place| flow.cells.get(place))
        .is_some_and(|spec| spec.kind == Kind::Agent);
    match agent {
        true => {
            let answered = (flow.blocks.iter())
                .find(|(_, b)| b.writers.outside.as_deref() == Some(asked::ASKED))
                .map(|(block, _)| (block, asked::ANSWERED));
            let taken = decide::AsTaken { questions, answered };
            decide::stuck_blocks(&flow.flow, &work.records, run, dealt_with, writes, taken, choices)
        }
        false => Vec::new(),
    }
}

/// Of each block that runs the run's cell and that an act of the engine's after the cell writes, what runs that act
/// again, as the flow's graph says it: the blocks that run the act, and whether the block of the questions' standing is
/// among them; and, as the records say it, whether one of them is new to the act already. Where several acts write a
/// block and some apply to the work now, those that do not run on nothing and answer nothing for it; where none
/// applies, each answers as its graph says. None where the run's cell is not in the flow.
pub(crate) fn answers(flow: &Compiled, work: &Work, run: RunId) -> BTreeMap<BlockId, Answer> {
    let mut answers: BTreeMap<BlockId, Answer> = BTreeMap::new();
    let started = work.records.started_of(run);
    let Some(place) = started.and_then(|s| flow.flow.place(&s.cell)) else {
        return answers;
    };
    let asked = (flow.blocks.iter()).find(|(_, b)| b.writers.outside.as_deref() == Some(asked::ASKED));
    let cells = flow.flow.cells();
    let runs_on = &cells[place].runs_on;
    let acts = (flow.cells.iter().zip(cells)).skip(place + 1);
    let acts: Vec<_> = acts
        .filter(|(spec, act)| spec.kind == Kind::Engine && act.outputs.iter().any(|b| runs_on.contains(b)))
        .map(|(_, act)| (act, decide::applies(&flow.flow, &work.records, &act.id)))
        .collect();
    for (act, applies) in &acts {
        // What is new to the act is the act's alone, whichever of the cell's blocks it wrote.
        let new = !decide::new_to(&flow.flow, &work.records, &act.id).is_empty();
        for block in runs_on.iter().filter(|b| act.outputs.contains(b)) {
            // The cells of a completion without changes write `check` beside the check before the merge, and each runs
            // only for its own result of the work: what runs one that does not apply runs nothing, so that a return is
            // not taken as answering the check of a merge by what runs the completion.
            let another_applies =
                (acts.iter()).any(|(other, other_applies)| *other_applies && other.outputs.contains(block));
            if !applies && another_applies {
                continue;
            }
            let answer = answers.entry(block.clone()).or_default();
            // Several acts may write one block; what runs each is told once, in the order of the acts.
            for read in &act.runs_on {
                if !answer.runs.contains(read) {
                    answer.runs.push(read.clone());
                }
            }
            answer.question |= asked.is_some_and(|(id, _)| act.runs_on.contains(id));
            answer.new |= new;
        }
    }
    answers
}

/// The blocks that run an act of the engine's after the run's cell, for each block among `dealt_with` (as a return
/// names what it dealt with, a datum or a group) that the cell runs and the act writes: what the return must leave new
/// for the act to run again ([`answers`]). The carrier looks at the branch for these only, where it may not read it.
/// None where `dealt_with` names no such block, or the run's cell is not in the flow.
pub fn answered_by(flow: &Compiled, work: &Work, run: RunId, dealt_with: &[BlockId]) -> Vec<BlockId> {
    let started = work.records.started_of(run);
    let Some(place) = started.and_then(|s| flow.flow.place(&s.cell)) else {
        return Vec::new();
    };
    let answers = answers(flow, work, run);
    let groups = &flow.flow.cells()[place].groups;
    let mut blocks: Vec<BlockId> = Vec::new();
    for named in dealt_with {
        for block in decide::flow::stands_on(groups, named) {
            // A block no act after the cell writes is answered by none: no block runs an act for it.
            let Some(answer) = answers.get(block) else {
                continue;
            };
            for read in &answer.runs {
                if !blocks.contains(read) {
                    blocks.push(read.clone());
                }
            }
        }
    }
    blocks
}

/// Whether the run is there only to reply to the owner's messages, as one begun while its work is held back
/// (decision a-held-back-work-holds-an-answer-and-answers-messages).
pub fn replies_only(flow: &Compiled, work: &Work, run: RunId) -> bool {
    // default: told is none only for a run that never started, which has no rounds and so replies to nothing.
    told(&flow.flow, &work.records, run).is_some_and(|told| told.held_back_for_messages)
}

/// What the next return of the run completes, as the deciding code reads it (`run::carried`): what the returns of the
/// run that came back come to taken together, but for what the faults the last of them was sent back for name. The
/// carrier reads it to hold what the next return says to what the returns before it said too.
pub fn carried(flow: &Compiled, work: &Work, run: RunId) -> Result<run::Together, Unreadable> {
    // default: told is none only for a run that never started, which has no rounds, so the empty result is the true
    // one.
    let told = told(&flow.flow, &work.records, run).unwrap_or_default();
    Ok(run::carried(
        &log(flow, work, run, &told)?.rounds,
        questions_block(flow, work, run),
    ))
}

/// How many of the rounds of the run before its `number`th failed in passing, in a row from the one before it, as the
/// deciding code counts them to wait and to pause (`run::passing_before`): the carrier of an engine's act gives its round
/// a limit that grows with them.
pub fn passing_before(flow: &Compiled, work: &Work, run: RunId, number: usize) -> Result<u32, Unreadable> {
    // default: told is none only for a run that never started, which has no rounds, so the empty result is the true
    // one.
    let told = told(&flow.flow, &work.records, run).unwrap_or_default();
    Ok(run::passing_before(&log(flow, work, run, &told)?, number))
}

/// The block the questions of the run's cell are written in, where it has its own.
fn questions_block<'f>(flow: &'f Compiled, work: &Work, run: RunId) -> Option<&'f BlockId> {
    let started = work.records.started_of(run)?;
    asked::questions_of(flow, &started.cell)
}

/// The run so far, as the deciding code reads it. A return of the form before a return said what it dealt with reads
/// as one that dealt with nothing where it asked, and with everything that ran its round where it handed in.
pub(crate) fn log(flow: &Compiled, work: &Work, run: RunId, told: &Told) -> Result<run::Log, Unreadable> {
    let of_run = RunEntries::of(work, run);
    // Whether a write holds nothing is told of the content the engine keeps of it.
    let writes = |handed: &[work::Handed<Text>]| {
        (handed.iter())
            .map(|h| Write {
                block: h.block.clone(),
                meaning_unchanged: !h.matters,
                value: h.value.clone(),
                empty: h.value.is_none() && h.content.is_blank(),
            })
            .collect()
    };
    // A read that failed is what the log fails on, once it is built.
    let unreadable: RefCell<Option<Unreadable>> = RefCell::default();
    let says = |block: &BlockId, text: &Text| {
        // default: the failed read is kept, and the log fails on it once it is built.
        says_text(work, block, text).unwrap_or_else(|why| {
            unreadable.borrow_mut().get_or_insert(why);
            false
        })
    };
    let returned = |i: usize, b: &Back| match b {
        Back::Returned {
            dealt_with,
            handed,
            asks,
            found,
            said,
            read,
            seen,
            ..
        } => run::Return::Came {
            dealt_with: dealt_with.clone(),
            writes: writes(handed),
            calls: asks.len(),
            found: found.clone(),
            waits: said.waits(),
            waits_for_questions: (said.waits_for_questions.as_ref())
                .map(|names| names.iter().map(|name| name.to_string()).collect()),
            questions: (said.questions.iter())
                .map(|q| run::Asking {
                    name: q.name().to_string(),
                    withdrawn: matches!(q, work::Question::Withdrawn { .. }),
                    waits: matches!(q, work::Question::Asked { waits: true, .. }),
                })
                .collect(),
            // What the round committed, where the block does not say it already.
            read: (read.iter())
                .filter(|r| !says(&r.block, &r.content))
                .map(|r| r.block.clone())
                .collect(),
            // What the branch held new that the round did not read, where the block does not say it already.
            seen: (seen.iter())
                .filter(|r| !says(&r.block, &r.content))
                .map(|r| r.block.clone())
                .collect(),
        },
        Back::Asked(asks) => run::Return::Came {
            dealt_with: Vec::new(),
            writes: Vec::new(),
            calls: asks.len(),
            found: Vec::new(),
            waits: false,
            waits_for_questions: None,
            questions: Vec::new(),
            read: Vec::new(),
            seen: Vec::new(),
        },
        Back::HandedIn(handed) => run::Return::Came {
            dealt_with: told.ran_by.clone(),
            writes: writes(handed),
            calls: 0,
            found: Vec::new(),
            waits: false,
            waits_for_questions: None,
            questions: Vec::new(),
            read: Vec::new(),
            seen: Vec::new(),
        },
        Back::Failed {
            why,
            failure,
            hindrance,
            ..
        } => run::Return::Failed {
            failure: *failure,
            why: why.clone(),
            hindrance: *hindrance,
            waits: (waits(work, &of_run, i).into_iter())
                .map(|halt| run::Made {
                    halt,
                    done: done(work, halt).is_some(),
                })
                .collect(),
        },
    };
    let rounds = (0..of_run.began.len())
        .map(|i| run::Round {
            returned: work.back.get(&(run, i + 1)).map(|b| returned(i, b)),
            // What the round after it was told it was sent back for (`Given::SentBack`), which is what the returns after
            // it complete.
            sent_back: match work.given.get(&(run, i + 2)) {
                Some(Given::SentBack(unmet)) => unmet.clone(),
                _ => Vec::new(),
            },
        })
        .collect();
    // How many of the run's rounds had ended before this place.
    let ended_before = |at: Seq| of_run.returns.iter().filter(|r| r.at < at).count();
    // How many rounds had ended when the owner last let the run go on at a limit.
    let let_go = (of_run.halts.iter())
        .filter(|c| matches!(work.halts.get(&c.halt), Some(Halt::AtLimit(_))))
        .filter_map(|c| done(work, c.halt))
        .max()
        // default: no limit call answered or no let-on means zero rounds counted, a legal count, and a round with no
        // kept return is still under way.
        .map_or(0, ended_before);
    // How many rounds had ended when the owner last let the work on after a pause of its own: Start all after a pause of
    // every work is none.
    let let_on = decide::latest_letting_on(&work.records)
        .map(|p| p.at)
        // default: no limit call answered or no let-on means zero rounds counted, a legal count, and a round with no
        // kept return is still under way.
        .map_or(0, ended_before);
    // Whether the run's cell is an engine cell, as the flow says: an act of the engine's own carries it out. Its start
    // is read through the index kept of the records.
    let engine_cell =
        (work.records.started_of(run)).is_some_and(|s| flow.cells.iter().any(|c| c.id == s.cell && c.act.is_some()));
    match unreadable.into_inner() {
        Some(why) => Err(why),
        None => Ok(run::Log {
            rounds,
            let_go,
            let_on,
            engine_cell,
        }),
    }
}

/// What the records hold of one run's rounds, read once through the index kept of them: its returns and the places its
/// rounds began at, and its halts, each in the order of its list.
struct RunEntries<'a> {
    returns: Vec<&'a Returned>,
    began: Vec<Seq>,
    halts: Vec<&'a Halted>,
}

impl<'a> RunEntries<'a> {
    fn of(work: &'a Work, run: RunId) -> Self {
        let r = &work.records;
        RunEntries {
            returns: r.returns_of_run(run),
            began: r.round_places(run),
            halts: r.halts_of_run(run),
        }
    }
}

/// The waits the engine made after the run's round at this place, counted from none, which failed in passing or which
/// the host only kept from running for now: those made after the round ended and before the next began.
fn waits(work: &Work, of_run: &RunEntries<'_>, round: usize) -> Vec<HaltId> {
    let Some(ended) = of_run.returns.get(round).map(|e| e.at) else {
        return Vec::new();
    };
    let next = of_run.began.get(round + 1).copied();
    (of_run.halts.iter())
        .filter(|c| c.at > ended && next.is_none_or(|next| c.at < next))
        .filter(|c| matches!(work.halts.get(&c.halt), Some(Halt::Wait { .. })))
        .map(|c| c.halt)
        .collect()
}

/// Whether the run was abandoned, as the index kept of the records finds it.
fn abandoned(work: &Work, run: RunId) -> bool {
    work.records.run_abandoned(run)
}

/// The place of what asked for a run of the project's CI, by the name a reading of the run gives it ([`Asked`]): the call
/// that made it, or the round that began it. A reading of the run comes after it. None where the name is of neither
/// form, or names no call or round the work holds.
fn asked_at(work: &Work, asking: &str) -> Option<Seq> {
    match Asked::of(asking)? {
        Asked::Call(call) => work.records.halted_of(call).map(|c| c.at),
        Asked::Round(run, round) => work.records.round_place(run, round),
    }
}

/// Whether a source outside the work writes the block: what stands for the questions and their answers, and for the
/// owner's words, the engine writes itself, as they are taken.
pub fn outside_writes(declared: &flow::Block) -> bool {
    let engines = [asked::ASKED, flow::ANSWER, flow::CONVERSATION];
    (declared.writers.outside.as_deref()).is_some_and(|s| !engines.contains(&s))
}

/// The latest version of the block, where the block is one a source outside the work writes and no choice, and the
/// version says this content: written from outside, or by a run that handed in what its round read of the work's
/// branch.
fn says_already(flow: &Compiled, work: &Work, block: &BlockId, content: &str) -> Result<Option<Seq>, Unreadable> {
    let Some(declared) = flow.blocks.get(block) else {
        return Ok(None);
    };
    if !outside_writes(declared) || declared.values.is_some() {
        return Ok(None);
    }
    let Some(latest) = decide::latest_version(&work.records, block, None) else {
        return Ok(None);
    };
    Ok((says_now(work, block)?.as_deref() == Some(content)).then_some(latest))
}

/// A late adoption can name a version already replaced by the watch. Refer to the earlier version without writing it
/// again as today's main. Only inspect the versions the check could have adopted since it began.
fn main_seen_by_check(work: &Work, run: RunId, block: &BlockId, content: &str) -> Result<Option<Seq>, Unreadable> {
    let Some(start) = work.records.started_of(run) else {
        return Ok(None);
    };
    let mut version = start.basis.get(block).copied().flatten();
    if version.is_none() {
        version = work.records.next_block_version(block, Some(start.at));
    }
    while let Some(at) = version {
        if work.content(block, at)?.as_deref() == Some(content) {
            return Ok(Some(at));
        }
        version = work.records.next_block_version(block, version);
    }
    Ok(None)
}

/// What the latest version of the block says, where it has one, found through the index kept of the records.
fn says_now(work: &Work, block: &BlockId) -> Result<Option<Arc<str>>, Unreadable> {
    match decide::latest_version(&work.records, block, None) {
        Some(latest) => work.content(block, latest),
        None => Ok(None),
    }
}

/// Whether the latest version of the block says this text already. Texts of different lengths differ without a read.
fn says_text(work: &Work, block: &BlockId, text: &Text) -> Result<bool, Unreadable> {
    let latest = decide::latest_version(&work.records, block, None);
    let Some(says) = latest.and_then(|at| work.contents.get(&(block.clone(), at))) else {
        return Ok(false);
    };
    Ok(says.len() == text.len() && says.read()? == text.read()?)
}

/// The latest version of the block the run's round was told of: the one it started from, or one put in to it since,
/// as the index kept of the records finds them.
fn told_of(work: &Work, run: RunId, block: &BlockId) -> Option<Seq> {
    work.records.run_told(run, block)
}

/// The versions a round of the run, of this cell, is told of as it begins beside what the run was told: where the cell
/// is an act of the engine's, the latest version of each block the cell runs on, where the run was told of an earlier
/// one, as where it was written while the run rested. An act reads the work as it stands as its round begins, so what the
/// round does is for those versions, and the run that finishes has dealt with them: one left untold would run the cell
/// again for what its round had already read. None for an agent's cell, whose round is told to hand in what it has
/// instead.
fn told_anew(flow: &Compiled, work: &Work, run: RunId, cell: &CellId) -> Vec<(BlockId, Seq)> {
    let Some(own) = flow.flow.place(cell).map(|i| &flow.flow.cells()[i]) else {
        return Vec::new();
    };
    if own.agent {
        return Vec::new();
    }
    (own.runs_on.iter())
        .filter_map(|block| {
            let latest = decide::latest_version(&work.records, block, None)?;
            told_of(work, run, block)
                .is_none_or(|told| told < latest)
                .then(|| (block.clone(), latest))
        })
        .collect()
}

/// Whether the run started and has neither finished nor been abandoned, as the index kept of the records finds it.
fn open(work: &Work, run: RunId) -> bool {
    work.records.run_open(run)
}

/// How many rounds of the run began, as the index kept of the records finds them.
fn began(work: &Work, run: RunId) -> usize {
    work.records.rounds_of(run).0
}

/// How many rounds of the run ended, as the index kept of the records finds them.
fn rounds_ended(work: &Work, run: RunId) -> usize {
    work.records.rounds_of(run).1
}

/// The event that gives a call its result, with the result kept in the datum that gives it, where one does: of the first
/// result of a call of `run_tests` or `fork` of a work that has not ended, on a flow with a block its source writes
/// (`test_runs`, `fork_runs`), a version of that block is written first, in the definition's `call` words, holding the
/// result whole, and the call's result is where in that version it stands ([`work::Gave::Within`]), so that the text is
/// kept once. Written in the same step as the result, no stop of the engine comes between them. Any other event, and
/// any other result, is as it came.
fn kept_in_datum(
    flow: &Compiled,
    work: &mut Work,
    now: Time,
    mut event: Event,
    effects: &mut Vec<Effect>,
) -> Result<Event, Refused> {
    let (halt, result) = match &mut event {
        Event::Done { halt, result }
        | Event::Brought { halt, result }
        | Event::Verified { halt, result, .. }
        | Event::Queried { halt, result, .. } => (*halt, result),
        _ => return Ok(event),
    };
    let Some(Halt::Asked(Ask::Tool { name, input })) = work.halts.get(&halt) else {
        return Ok(event);
    };
    let source = match name.as_str() {
        work::RUN_TESTS => work::TEST_RUNS,
        work::FORK => work::FORK_RUNS,
        _ => return Ok(event),
    };
    let ours = (flow.blocks.iter()).find(|(_, block)| block.writers.outside.as_deref() == Some(source));
    let Some((block, declared)) = ours else {
        return Ok(event);
    };
    if work.records.halted_of(halt).is_none() || done(work, halt).is_some() || end_of(flow, work).is_some() {
        return Ok(event);
    }
    let block = block.clone();
    let words = declared.writes.must("call");
    // default: words that name no place for the result are followed by it, so that the version still holds it whole.
    let (before, after) = words.split_once("{result}").unwrap_or((words, ""));
    let number = (decide::version_count(&work.records, &block) + 1).to_string();
    let slots = [("n", number.as_str()), ("request", input.as_str())];
    // Each side of the result is filled by itself, so that nothing the request says moves the result.
    let mut content = flow::agents::fill(before, &slots);
    let (from, len) = (content.len(), result.len());
    content.push_str(result);
    content.push_str(&flow::agents::fill(after, &slots));
    let wrote = Event::Wrote {
        block: block.clone(),
        by: Outsider::Outside,
        content,
        matters: true,
        value: None,
    };
    take(flow, work, now, wrote, effects)?;
    let at = (work.records.written.last())
        .map(|written| written.at)
        .expect("the version was written");
    *result = work::Gave::Within { block, at, from, len }.kept();
    Ok(event)
}

/// When the call had its result, if it has one, as the index kept of the records finds it.
fn done(work: &Work, halt: HaltId) -> Option<decide::Seq> {
    work.records.done_at(halt)
}

/// The result of a call that has its result already. Of a call whose result the work does not hold and a run still open
/// is given, as one of a tool whose results are not kept once the work was read from the store again, it is the answer
/// of the call made again ([`made_again`], [`Work::lacks`]): the work holds the result again, and the records keep that
/// the call was made again, at this place. A call made again before its first answer came, as when a round would begin
/// twice meanwhile, is answered more than once: each later answer is dropped, and changes nothing, though the work no
/// longer holds the text once no run is given it. Any other call that has its result is refused.
fn answered_again(work: &mut Work, halt: HaltId, result: String) -> Result<(), Refused> {
    if work.lacks(halt) {
        let at = work.tick();
        work.made_again.push(work::MadeAgain { at, halt });
        work.results.insert(halt, result.into());
        return Ok(());
    }
    // A call is made again after its first answer: what was made again of it was kept since then.
    let made_again = match done(work, halt) {
        Some(answered) => work.made_again.since(answered, |m| m.at),
        None => work.made_again.as_slice(),
    };
    if made_again.iter().any(|m| m.halt == halt) {
        return Ok(());
    }
    Err(Refused::AlreadyDone(halt))
}

/// Each call the run is given the result of that the work does not hold ([`Work::lost`]), to be made again, as the run
/// that asked for it made it.
fn made_again(work: &Work, run: RunId) -> Vec<Effect> {
    (work.lost(run).into_iter())
        .filter_map(|halt| {
            let asked_by = work.records.halted_of(halt)?.run;
            let what = work.halts.get(&halt)?.clone();
            Some(Effect::Halt {
                halt,
                run: asked_by,
                what,
            })
        })
        .collect()
}

/// The round under way of each open run that the result of this call, made again, was the last the run lacked of: given
/// again, as the driver that starts anew gives it ([`pending`]), which held it back until the run had every result.
fn given_again(work: &Work, halt: HaltId) -> Vec<Effect> {
    let mut effects = Vec::new();
    // The runs whose rounds are under way, as the index kept of the records finds them: of those, the open ones.
    for run in work.records.unended_runs() {
        let Some(started) = work.records.started_of(run) else {
            continue;
        };
        if !open(work, run) || !work.lost(run).is_empty() {
            continue;
        }
        let number = began(work, run);
        let gives = work.given_results(run).contains(&halt);
        if let (true, Some(given)) = (gives, work.given.get(&(run, number))) {
            effects.push(Effect::Round {
                run,
                cell: started.cell.clone(),
                number,
                given: given.clone(),
            });
        }
    }
    effects
}

/// The calls of the run that have no result: the run's own halts, as the index kept of the records finds them.
fn open_halts(work: &Work, run: RunId) -> Vec<HaltId> {
    (work.records.halts_of_run(run).into_iter())
        .filter(|c| done(work, c.halt).is_none())
        .map(|c| c.halt)
        .collect()
}

/// How many of the latest entries of the work's fillings are looked through for those of the round that failed: the
/// round's own are the last that were made.
const FILLINGS_READ: usize = 16;

/// What the message of the round of this number of the run was made of, as the records say what was filled into its
/// session for its latest try: the parts of the message that the session lacked, the blocks it was given, and the
/// results of calls and the reasons a return was sent back that it held, each by its name, in the order filled.
/// Nothing the session lacked where it lacked nothing; not known where no filling of the round was kept.
fn message_of(work: &Work, run: RunId, number: usize) -> String {
    let Some(filled) = work
        .filled
        .back()
        .take(FILLINGS_READ)
        .find(|filled| filled.run == run && filled.round == number)
    else {
        return "not known".to_string();
    };
    if filled.fills.is_empty() {
        return "nothing the session lacked".to_string();
    }
    let named: Vec<String> = (filled.fills.iter())
        .map(|fill| match fill {
            Fill::Part { part, .. } => part.clone(),
            Fill::ProjectNotice { .. } => flow::PROJECT_NOTICE.to_string(),
            Fill::Whole { block, .. } | Fill::Change { block, .. } => block.as_str().to_string(),
            Fill::Results(_) => "results".to_string(),
            Fill::SentBack { .. } => "sent-back reason".to_string(),
        })
        .collect();
    named.join(", ")
}

/// Why the round of the run that was ended failed: who ended it and why, in the words beside the flows.
fn ended_why(flow: &Compiled, work: &Work, run: RunId) -> String {
    let words = &flow.waits.ended;
    let acted = (work.end_asked_of(run, began(work, run))).and_then(|asked| work.acted_for(asked.at));
    let who = match acted.map(|acted| &acted.by) {
        Some(Actor::Session(_)) => &words.overseer,
        _ => &words.owner,
    };
    // default: whoever asks a round to end gives a reason, so only a record that kept none says nothing of it.
    let why = acted.and_then(|acted| acted.why.clone()).unwrap_or_default();
    flow::agents::fill(&words.round, &[("who", who), ("why", &flow::agents::sentence(&why))])
}

/// Why the engine pauses the work as a round fails, in the words beside the flows ([`flow::agents::PausedWords`]), with
/// the reason whatever carried the round out gave: a cause its kind adds nothing to is said by that reason alone.
/// `message` is what the round's message was made of ([`message_of`]), which the words for a round the service's safety
/// check flagged say.
fn pausing_words(words: &flow::agents::PausedWords, pausing: &Pausing, why: &str, message: &str) -> String {
    let fill = |text: &str, failed: Option<u32>| {
        // default: `{failed}` is empty only for pause kinds that carry no failure count, and their words do not use it.
        let failed = failed.map(|n| n.to_string()).unwrap_or_default();
        flow::agents::fill(text, &[("why", &flow::agents::sentence(why)), ("failed", &failed)])
    };
    match pausing {
        Pausing::Failed(Failure::PromptTooLong) => fill(&words.too_long, None),
        Pausing::Failed(Failure::Flagged) => flow::agents::fill(
            &words.flagged,
            &[("why", &flow::agents::sentence(why)), ("message", message)],
        ),
        Pausing::Failed(_) => fill(&words.failed, None),
        Pausing::Passing { failed } => fill(&words.passing, Some(*failed)),
        Pausing::Outside { failed } => fill(&words.outside, Some(*failed)),
    }
}

#[cfg(test)]
mod tests {
    //! What `step` refuses where the records of a run lack what it reads. The deciding code names a run only from the
    //! same records, so each test gives `step` the run and the records the refusal is of, as a store that holds records
    //! another way would.

    use flow::{Has, Source, compile};

    use super::*;

    /// One agent cell, `write`, on one line.
    fn flow() -> Compiled {
        let text = r#"
            name = "step"
            order = ["write"]
            [limits]
            runs = 3
            returns = 2
            calls = 3
            leaves = 3
        "#;
        let write = "title = \"Write\"\nkind = \"agent\"\nline = \"main\"\ntask = \"Do it.\"\n\
                     watches = [\"request\"]\noutputs = [\"text\"]\n[kinds]\nrequest = \"last_and_latest\"\n";
        let source = Source {
            flow: text.to_string(),
            cells: [("write".to_string(), write.to_string())].into(),
            files: test_support::texts(&[
                (&flow::waits_file(), include_str!("../../../flow/agents/waits.toml")),
                ("lines/main.toml", ""),
                ("blocks/request.toml", "from = \"owner\"\n"),
                ("blocks/text.toml", "shown = true\n"),
            ]),
        };
        compile(&source, &Has::default()).expect("the definition compiles")
    }

    const RUN: RunId = RunId(7);

    /// The work of a run of this cell, started and with its first round begun and ended in a failure that is in passing,
    /// which the engine waits out: the next step of the run is a wait counted from the end of that round.
    fn failed_round_of(cell: &str) -> Work {
        let mut work = Work::default();
        work.records.push_started(Started {
            run: RUN,
            cell: cell.into(),
            at: Seq(1),
            because: Vec::new(),
            basis: BTreeMap::new(),
        });
        work.records.push_rounds(Round { run: RUN, at: Seq(2) });
        work.back.insert(
            (RUN, 1),
            Back::Failed {
                why: "the program could not start".to_string(),
                failure: Failure::Passing,
                resets: None,
                hindrance: None,
                outside: Vec::new(),
            }
            .into(),
        );
        work
    }

    /// What `step` says of the run, the work being taken at a place after every entry it holds.
    fn stepped(flow: &Compiled, work: &mut Work) -> Result<bool, Refused> {
        let hold = Hold::default();
        let at = At {
            from: Seq(100),
            now: Time(1_800_000_000_000),
            room: Room::FREE,
            hold: &hold,
        };
        step(flow, work, RUN, at, &mut Vec::new())
    }

    // A run the records have no start of is refused naming its start, and the work is left as it was. Fails where the
    // run is stepped as one that started with no cell or no round told.
    #[test]
    fn a_run_with_no_start_record_is_refused_naming_its_start() {
        let mut work = Work::default();
        let before = work.clone();
        let why = stepped(&flow(), &mut work).expect_err("the run is refused");
        assert_eq!(
            why,
            Refused::RunLacks {
                run: RUN,
                what: "its start"
            }
        );
        assert_eq!(work, before);
    }

    // A run started at a cell the flow does not have is refused naming its cell, and the work is left as it was.
    #[test]
    fn a_run_of_a_cell_the_flow_does_not_have_is_refused_naming_its_cell() {
        let mut work = failed_round_of("gone");
        let before = work.clone();
        let why = stepped(&flow(), &mut work).expect_err("the run is refused");
        assert_eq!(
            why,
            Refused::RunLacks {
                run: RUN,
                what: "its cell in the flow"
            }
        );
        assert_eq!(work, before);
    }

    // The wait before a failed round is tried again is counted from the end of that round: a run whose failed round has
    // no record of its end is refused naming it, and makes no wait.
    #[test]
    fn a_run_whose_failed_round_has_no_record_of_its_end_is_refused_and_makes_no_wait() {
        let mut work = failed_round_of("write");
        let before = work.clone();
        let why = stepped(&flow(), &mut work).expect_err("the run is refused");
        assert_eq!(
            why,
            Refused::RunLacks {
                run: RUN,
                what: "the end of the round that failed"
            }
        );
        assert_eq!(work, before);
    }

    // The same wait ends at a time the records keep of the end of the round: where no moment of the work covers that
    // entry, the run is refused naming it, and makes no wait.
    #[test]
    fn a_run_whose_failed_round_ended_at_no_time_the_work_keeps_is_refused_and_makes_no_wait() {
        let mut work = failed_round_of("write");
        work.records.push_returned(Returned {
            run: RUN,
            at: Seq(3),
            ended: Ending::CameBack,
            calls_line: None,
            failed: None,
        });
        let before = work.clone();
        let why = stepped(&flow(), &mut work).expect_err("the run is refused");
        assert_eq!(
            why,
            Refused::RunLacks {
                run: RUN,
                what: "the time of the end of the round that failed"
            }
        );
        assert_eq!(work, before);
    }

    // The two refusals above are of the records, not of the wait: with the end of the round and a moment that covers it,
    // the same run makes its wait, so that each test's refusal is for what it lacks. Fails where the wait is refused
    // whatever the records hold.
    #[test]
    fn a_run_whose_failed_round_has_its_end_and_its_time_makes_its_wait() {
        let mut work = failed_round_of("write");
        work.records.push_returned(Returned {
            run: RUN,
            at: Seq(3),
            ended: Ending::CameBack,
            calls_line: None,
            failed: None,
        });
        work.moments.push(Moment {
            from: Seq(0),
            at: Time(1_700_000_000_000),
            launch: None,
            applied: None,
        });
        assert_eq!(stepped(&flow(), &mut work), Ok(true));
        assert_eq!(work.records.halted.len(), 1);
    }
}
