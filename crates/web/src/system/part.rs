//! What one work adds to the System view, whatever the span: each thing of it that is counted, with when it happened,
//! worked out from the work's records alone, and the parts of every work kept between reads.

use std::collections::BTreeMap;

use decide::{CellId, Decision, End, HaltId, RunId};
use driver::{Driver, Kept};
use store::WorkNumber;
use work::Time;
use work::timed::each_run_once_by;

use super::{LeftOf, RanOn, WaitReason};
use crate::outside::{self, MergedBy};
use crate::works::{Back, Broken, Failure, Given, Halt, HeldAll, Run, Spent, Unmet, runs, time, viewed_at};

/// What one work adds to the System view, whatever the span: each thing of it that is counted, with when it happened,
/// and each round and call of a tool, by which the judgments of the time it is read are looked up. Worked out from the
/// work's records alone ([`Part::of`]).
#[derive(Clone, Debug)]
pub(super) struct Part {
    pub(super) work: u64,
    pub(super) item: u64,
    pub(super) project: Option<String>,
    pub(super) flow: String,
    /// When its item was added.
    pub(super) added: u64,
    /// When the work was added.
    pub(super) work_added: u64,
    /// Each of its calls beside its rounds, with when it ended and what it took ([`crate::works::beside_rounds`]).
    pub(super) beside: Vec<(u64, work::BesideKind, Spent)>,
    /// Each program run for it that left processes running, the earliest first, with when it ended.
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
    /// What the work waited for at the places of its records, as read from the flow installed, kept for the next time its
    /// part is worked out ([`driver::time::Decided`]); none for a work whose stops are not read from it.
    pub(super) decided: driver::time::Decided,
    /// Each call and round that waited for a run of the project's CI and ended, from when it was made to when it ended.
    pub(super) ci: Vec<(u64, u64)>,
    /// How long each job of a run of the project's CI waited for a runner, with when the run was read.
    pub(super) queued: Vec<(u64, u64)>,
    /// Each stretch it held a slot, as the version its work is on says which cells take one, and each stretch a round or
    /// a call of a tool of it was under way, merged; the end none while it is under way. None where that version is
    /// not known.
    pub(super) taking: Spans,
    pub(super) running: Spans,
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
    /// What a work that ended before a wait for a slot was told apart kept as anything else.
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
}

/// How a work ended, and when, with what the System view says of a merged work.
#[derive(Clone, Debug)]
pub(super) enum Ended {
    Merged {
        at: u64,
        /// When its first round began.
        from: Option<u64>,
        /// What it took in all ([`spent_in_all`]).
        spent: Spent,
    },
    Cancelled {
        at: u64,
        why: Option<String>,
    },
}

/// What the work's programs left running as they ended, each with when it was kept and what left it. A record of one left
/// by a run, a call or a round the work does not hold, by a call that is no tool's, or kept at no time, cannot be read:
/// the work's part of the view is broken and says which, and no process is dropped from it unsaid.
fn left_behind_of(kept: Kept<'_>, runs: &[Run]) -> Result<Vec<(u64, LeftOf, usize)>, Broken> {
    let mut left_behind = Vec::new();
    for left in &kept.work.left_behind {
        let place = left.at.0;
        let at = (kept.work.time_of(left.at))
            .map(|at| at.0)
            .ok_or_else(|| Broken(format!("the process left behind at place {place} was kept at no time")))?;
        let cell_of = |of: RunId| {
            (runs.iter().find(|run| run.run == of.0))
                .map(|run| run.cell.clone())
                .ok_or_else(|| {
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
                let (run, made) = runs
                    .iter()
                    .find_map(|run| run.halts.iter().find(|c| c.halt == call.0).map(|made| (run, made)))
                    .ok_or_else(|| {
                        Broken(format!(
                            "the process left behind at place {place} was left by call {}, which the work does not hold",
                            call.0
                        ))
                    })?;
                let Halt::Tool { name, .. } = &made.what else {
                    return Err(Broken(format!(
                        "the process left behind at place {place} was left by call {}, which is no tool's",
                        call.0
                    )));
                };
                LeftOf::Call {
                    cell: run.cell.clone(),
                    run: run.run,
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
    (kept.work.short_of_time.iter())
        .map(|short| {
            let at = (kept.work.time_of(short.at)).map(|at| at.0).ok_or_else(|| {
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
        let merged = match (&self.ending, &self.merged_outside) {
            (Some(Ended::Merged { at, .. }), _) => Some((MergedBy::Engine, *at)),
            (_, Some((pull, at, why))) => Some((
                MergedBy::Outside {
                    pull: *pull,
                    why: why.clone(),
                },
                *at,
            )),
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

    /// What the work adds to the System view, as the driver holds it, in the room what holds every work at once leaves
    /// it.
    fn of(
        driver: &Driver,
        kept: Kept<'_>,
        at_once: &driver::AtOnce,
        held: &HeldAll,
        now: Time,
        mut decided: driver::time::Decided,
    ) -> Result<Part, Broken> {
        let runs = runs(kept)?;
        let models = models(kept);
        let left_behind = left_behind_of(kept, &runs)?;
        let short_of_time = short_of_time_of(kept)?;
        let how = ended(driver, kept, at_once)?;
        let ending = match how {
            Some(Ending::Merged(at)) => Some(Ended::Merged {
                at,
                from: runs.iter().flat_map(|run| &run.rounds).map(|round| round.began).min(),
                spent: spent_in_all(&runs, kept.work)?,
            }),
            Some(Ending::Cancelled(at)) => Some(Ended::Cancelled {
                at,
                why: (kept.work.records.cancelled()).and_then(|at| kept.work.why_cancelled.get(&at).cloned()),
            }),
            // The work produced no merge and was not cancelled: it is counted in neither.
            Some(Ending::MergedOutside(_)) | None => None,
        };
        let merged_outside = match how {
            Some(Ending::MergedOutside(at)) => {
                (kept.work.records.merged_outside()).map(|outside| (outside.pull, at, outside.why.clone()))
            }
            _ => None,
        };
        let (stops, live) = stops_of(kept, held, ending.is_none(), now, &mut decided);
        let (taking, running) = held_slots(kept, &runs);
        let ci = (driver::time::ci_waits(kept.work, now).into_iter())
            .filter(|(_, ended)| *ended)
            .map(|(stretch, _)| (stretch.from.0, stretch.until.0))
            .collect();
        let queued = queued_of(kept.work);
        let runs = (runs.iter())
            .map(|run| PartRun {
                run: run.run,
                cell: run.cell.clone(),
                calls: (run.halts.iter())
                    .filter_map(|call| match &call.what {
                        Halt::Tool { name, .. } => Some(PartCall {
                            call: call.halt,
                            tool: name.clone(),
                            made: call.made,
                            done: call.done,
                            withdrawn: call.done.is_none() && driver::judged::withdrawn(kept.work, HaltId(call.halt)),
                        }),
                        _ => None,
                    })
                    .collect(),
                rounds: (run.rounds.iter())
                    .map(|round| PartRound {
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
                        on: RanOn::of(kept, &run.cell, models.get(&(run.run, round.number))),
                    })
                    .collect(),
            })
            .collect();
        Ok(Part {
            work: kept.head.number.0,
            item: kept.item.number.0,
            project: kept.item.project.clone(),
            flow: kept.head.flow.clone(),
            added: kept.item.added.0,
            work_added: kept.head.added.0,
            beside: crate::works::beside_rounds(kept.work, &|_| true)?,
            left_behind,
            short_of_time,
            runs,
            ending,
            pull: kept.work.pulls.last().map(|pulled| pulled.number),
            landed: kept.work.merges.last().map(|merged| merged.commit.clone()),
            merged_outside,
            stops,
            live,
            decided: if live { decided } else { Default::default() },
            ci,
            queued,
            taking,
            running,
        })
    }
}

/// What a work stopped for, in order, from what it kept as it ended where it kept it since it was last reopened, else
/// from the flow installed where the work is on it, with what holds every work at once ([`driver::time::stretches_to`]):
/// a work that has not ended is read up to `now`. Each stop is a stretch of one cause, where the stretches that follow
/// one another of the same cause are one. A stretch of what the work ran in is no stop. None where the work ended on a
/// version no longer installed and kept nothing: what it waited for is not known. Whether it was read from the flow
/// installed is the second. What an earlier reading of the work decided is in `decided`, and what this one decides is
/// left in it.
fn stops_of(
    kept: Kept<'_>,
    held: &HeldAll,
    going: bool,
    now: Time,
    decided: &mut driver::time::Decided,
) -> (Option<Vec<WaitSpan>>, bool) {
    let work = kept.work;
    let kept_time = (work.kept_time.last()).filter(|k| !work.records.reopens.iter().any(|reopen| *reopen > k.at));
    let (stretches, separated, live) = match kept_time {
        Some(kept_time) => (kept_time.stretches.clone(), kept_time.separated, false),
        None if kept.on.installed() => {
            let stretches = driver::time::stretches_to(
                &kept,
                &held.retired,
                &held.stops,
                &held.outside,
                held.turns_of_project(&kept),
                now,
                going.then_some(now),
                decided,
            );
            (stretches, true, true)
        }
        None => return (None, false),
    };
    let mut waits: Vec<(u64, u64, Cause)> = (stretches.iter())
        .filter_map(|s| {
            let cause = match s.went {
                work::Went::Model | work::Went::Tools => return None,
                work::Went::Owner => Cause::Wait(WaitReason::Owner),
                work::Went::Items => Cause::Wait(WaitReason::Items),
                work::Went::Slot => Cause::Wait(WaitReason::Slot),
                work::Went::Turn => Cause::Wait(WaitReason::Turn),
                work::Went::Paused | work::Went::Stopping => Cause::Wait(WaitReason::Paused),
                // A wait on the outside, which the engine lifts by itself: no cause the view counts.
                work::Went::UsageLimit
                | work::Went::Offline
                | work::Went::Unavailable
                | work::Went::HostLimit
                | work::Went::HostFault
                | work::Went::NoRunner => return None,
                // What nothing says: no cause the view counts, but where it was kept before a wait for a slot was told
                // apart, it holds such waits.
                work::Went::Other if separated => return None,
                work::Went::Other => Cause::Unseparated,
            };
            (s.until > s.from).then_some((s.from.0, s.until.0, cause))
        })
        .collect();
    waits.sort();
    let mut stops: Vec<WaitSpan> = Vec::new();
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
    if live
        && going
        && let Some(last) = stops.last_mut()
    {
        last.open = last.until >= now.0;
    }
    (Some(stops), live)
}

/// Each stretch the work held a slot, and each stretch a round or a call of a tool of it was under way, as the version
/// the work is on says which of its cells an agent runs, and so takes a slot; none of both for a work on none kept, whose
/// cells that version does not tell.
fn held_slots(kept: Kept<'_>, runs: &[Run]) -> (Spans, Spans) {
    if kept.on.outline().is_none() {
        return (None, None);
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
    (Some(joined(taking)), Some(joined(running)))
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
    pub(super) kept: BTreeMap<WorkNumber, (u64, u64, Part)>,
    /// What held every work at once as the latest read that asked for it found it, and how many times it changed since the
    /// first: the stops of a work that has not ended, which it is read by, are worked out again as it changes.
    pub(super) held: Option<HeldAll>,
    pub(super) generation: u64,
    /// How many works' parts the latest read worked out again.
    pub(super) worked_out: usize,
}

impl Parts {
    /// How many works' parts the latest read worked out again, the others' being as they were kept.
    pub fn worked_out(&self) -> usize {
        self.worked_out
    }

    /// Brings the parts to every work the driver shows as it holds them now: a part kept of a work whose revision is
    /// not the one it was worked out from is worked out again, and one of a work the driver no longer shows dropped.
    pub(super) fn bring_up(&mut self, driver: &Driver, now: Time) -> Result<(), Broken> {
        let works: Vec<_> = driver
            .works()
            .map(|work| (work, driver.revision(work.head.number)))
            .collect();
        // What holds every work at once is read only where a part is to be worked out, or one of a work that has not ended
        // is to be told still current: a read that finds every part kept of works that ended asks the driver for nothing
        // beyond their revisions.
        let asks = works
            .iter()
            .any(|(work, revision)| match self.kept.get(&work.head.number) {
                Some((was, _, part)) => Some(*was) != *revision || part.live,
                None => true,
            });
        if asks {
            let held = HeldAll::of(driver);
            if self.held.as_ref() != Some(&held) {
                self.held = Some(held);
                self.generation += 1;
            }
        }
        let mut kept = BTreeMap::new();
        let mut at_once = None;
        self.worked_out = 0;
        for (work, revision) in works {
            let number = work.head.number;
            match self.kept.remove(&number) {
                Some((was, generation, part))
                    if Some(was) == revision && (!part.live || generation == self.generation) =>
                {
                    kept.insert(number, (was, generation, part));
                }
                before => {
                    let at_once = at_once.get_or_insert_with(|| driver.at_once());
                    let held = self
                        .held
                        .as_ref()
                        .expect("what held every work is kept where a part is worked out");
                    // What the part before it decided at the places of the records stays decided: the records are only
                    // added to.
                    // default: a work with no part before has decided nothing.
                    let decided = before.map(|(_, _, part)| part.decided).unwrap_or_default();
                    let part = Part::of(driver, work, at_once, held, now, decided)?;
                    self.worked_out += 1;
                    // A work with no revision is worked out again at every read: no revision given is nought.
                    // default: a work with no revision is worked out again at every read, so no revision given is
                    // nought.
                    kept.insert(number, (revision.unwrap_or_default(), self.generation, part));
                }
            }
        }
        self.kept = kept;
        Ok(())
    }
}

/// How long each job the work's runs of the project's CI had waited for a runner when it started, in milliseconds, each
/// with the time the run was read at. A run read under two rounds of the check waited once.
fn queued_of(work: &work::Work) -> Vec<(u64, u64)> {
    each_run_once_by(work.timed.iter(), |timed| &timed.reading)
        .filter_map(|timed| {
            let at = work.time_of(timed.at)?.0;
            Some((timed.reading.jobs.iter()).filter_map(move |job| Some((at, job.queued_millis?))))
        })
        .flatten()
        .collect()
}

/// What a work took in all, whenever it was: what its runs' rounds took, and its calls beside its rounds, its keep-warm
/// pings and its forks, counted in no round.
fn spent_in_all(runs: &[Run], work: &work::Work) -> Result<Spent, Broken> {
    Ok((runs.iter().fold(Spent::default(), |sum, run| sum.with(run.spent)))
        .with(crate::works::spent_beside_rounds(work, &|_| true)?.all().as_no_round()))
}

/// How a work ended, and when.
#[derive(Clone, Copy)]
enum Ending {
    Merged(u64),
    Cancelled(u64),
    /// Its item was ended as merged outside the engine, at this time.
    MergedOutside(u64),
}

/// How the work ended, where it has, and when, as the work's summary says it ([`decide::ended_at`]): merged when its
/// last cell, the merge, finished, the latest finish of all; or cancelled when its item was; or merged outside the engine
/// when its item was ended as so merged, which the engine did not merge and is counted as no merge of its own.
fn ended(driver: &Driver, kept: Kept<'_>, at_once: &driver::AtOnce) -> Result<Option<Ending>, Broken> {
    let view = viewed_at(driver, kept.head.number, at_once)?;
    let Decision::Ended(end) = view.decision else {
        return Ok(None);
    };
    let ending: fn(u64) -> Ending = match end {
        End::Merged => Ending::Merged,
        End::Cancelled => Ending::Cancelled,
        End::MergedOutside => Ending::MergedOutside,
    };
    let Some(at) = decide::ended_at(end, &kept.work.records) else {
        return Ok(None);
    };
    Ok(Some(ending(time(kept.work, at)?)))
}

/// The model each round of an agent's ran on: its last try's.
fn models(kept: Kept<'_>) -> BTreeMap<(u64, usize), String> {
    (kept.work.ran.iter())
        .map(|ran| ((ran.run.0, ran.round), ran.on.model.clone()))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use work::Work;

    use crate::system::fixtures::{OWNER, SLOT, stop};
    use crate::works::tests::{Stored, earlier, flow};

    // What a merged work took in all is its runs' rounds and its calls beside them, its pings and its forks, in no
    // round. Milliseconds; the merged works of the System view are the only reader of this sum.
    #[test]
    fn what_a_work_took_in_all_counts_its_forks_beside_its_pings_and_in_no_round() {
        let mut work = Work::default();
        work.moments.push(work::Moment {
            from: decide::Seq(1),
            at: Time(1_000),
            launch: None,
        });
        work.pinged.push(work::Pinged {
            at: decide::Seq(2),
            line: "engineer".to_string(),
            session: 0,
            spent: work::Spent {
                took: work::Took {
                    usd_micros: 20_000,
                    uncached_tokens: 5,
                    cache_written_tokens: Some(2),
                    ..work::Took::NOTHING
                },
                ..work::Spent::NOTHING
            },
            failed: None,
        });
        work.forked.push(work::Forked {
            at: decide::Seq(3),
            run: RunId(1),
            round: 1,
            took: work::Took {
                usd_micros: 300_000,
                unpriced: false,
                uncached_tokens: 120,
                cache_written_tokens: Some(100),
                cached_tokens: 18_100,
                output_tokens: 30,
            },
        });
        let spent = spent_in_all(&[], &work).expect("the records are sound");
        assert_eq!(
            (
                spent.usd_micros,
                spent.input_tokens,
                spent.cache_written_tokens,
                spent.cached_tokens,
                spent.rounds
            ),
            (320_000, 23, 102, 18_100, 0)
        );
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
                }],
                tests: Vec::new(),
            },
        };
        work.timed = vec![
            read(2, "run/1/round/1", 10, 4_000),
            read(6, "run/1/round/2", 10, 4_000),
            read(10, "run/1/round/3", 50, 7_000),
        ];
        assert_eq!(queued_of(&work), [(1_000, 4_000), (3_000, 7_000)]);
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
        left_behind_of(kept, &runs(kept)?)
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
        let held = HeldAll {
            retired: Vec::new(),
            stops: Vec::new(),
            outside: Vec::new(),
            turns: Vec::new(),
        };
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
            let (stops, live) = stops_of(
                stored.kept(&installed, &none, &work),
                &held,
                false,
                Time(20_000),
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
        let (stops, live) = stops_of(
            stored.kept(&installed, &none, &work),
            &held,
            false,
            Time(20_000),
            &mut Default::default(),
        );
        assert_eq!((stops, live), (None, false), "a work that kept nothing, on no version");
    }

    // A work's time begins where the owner first let it on, and the stops are counted from the same stretches: the time
    // the work stood paused before is no stop, and what it waited for between that and its first round is one. The
    // owner paused the work at once, a request was written at 1000, the owner let it on at 3000, its first round began
    // at 9000 and failed at 12_000; with nothing in the way, it waited for a slot from 3000 to 9000. Milliseconds.
    // Fails where the stops begin at the first round, or the pause before the letting on is counted.
    #[test]
    fn a_wait_before_the_first_round_is_a_stop_from_the_time_the_work_was_first_let_on() {
        use engine::{Event, Gate};
        let flow = flow();
        let mut work = Work::default();
        let free = decide::Room::FREE;
        let paused = Event::Paused {
            by: decide::Pauser::Person,
            why: None,
            waits_for: Vec::new(),
            batch: None,
        };
        engine::handle_held(&flow, &mut work, Time(0).into(), paused, free, Gate::Open).expect("the owner pauses it");
        let wrote = Event::Wrote {
            block: "request".into(),
            by: decide::Outsider::Person,
            content: "Greet.".to_string(),
            matters: true,
            value: None,
        };
        engine::handle_held(&flow, &mut work, Time(1000).into(), wrote, free, Gate::Open)
            .expect("the request is taken");
        engine::handle_held(&flow, &mut work, Time(3000).into(), Event::Resumed, free, Gate::Agents)
            .expect("it is let on");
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
        };
        engine::handle(&flow, &mut work, Time(12_000).into(), failed).expect("the round fails");
        let held = HeldAll {
            retired: Vec::new(),
            stops: Vec::new(),
            outside: Vec::new(),
            turns: Vec::new(),
        };
        let stored = Stored::new(&flow.name);
        let on = driver::On::installed_flow(&flow);
        let (stops, live) = stops_of(
            stored.kept(&flow, &on, &work),
            &held,
            false,
            Time(13_000),
            &mut Default::default(),
        );
        assert_eq!(stops, Some(vec![stop(3_000, 9_000, SLOT, false)]));
        assert!(live);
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
            held_slots(stored.kept(&installed, &on, &work), &runs),
            (
                Some(vec![(1_000, Some(9_000)), (20_000, None)]),
                Some(vec![(1_000, Some(12_000)), (20_000, None)])
            )
        );
        let now = driver::On::installed_flow(&installed);
        assert_eq!(
            held_slots(stored.kept(&installed, &now, &work), &runs),
            (Some(Vec::new()), Some(vec![(1_000, Some(12_000)), (20_000, None)])),
            "read by the version installed, where `old` is no cell"
        );
        let none = driver::On::NotKept { end: End::Merged };
        assert_eq!(held_slots(stored.kept(&installed, &none, &work), &runs), (None, None));
    }
}
