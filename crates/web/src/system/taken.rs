//! What the grouped usage and the charts read of a work beside its part of the view: what each of its rounds, keep-warm
//! pings and forks took and ran on, what its checks came to, and what its merge took. Of a work going on it is read
//! from the records from the start of the span on; of one that ended it is worked out whole once, while the driver holds
//! its records, and kept in their place ([`crate::ended`]).

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use decide::RunId;
use driver::history::Tally;
use driver::{Driver, Kept};
use store::WorkNumber;
use work::{Took, Work};

use super::charts::{Merged, Request, why};
use super::checks::{self, Checked, Queue};
use super::part::{Ended, Of, Part};
use crate::works::Broken;

/// How far a step back of the clock may put an entry's time before that of an entry kept earlier: a list is read from
/// this much before the time asked, and each entry is then taken by its own time.
const CLOCK_STEP_MS: u64 = 60 * 60 * 1000;

/// What the grouped usage and the charts read of a work ([the module](self)).
#[derive(Clone)]
#[cfg_attr(test, derive(Default))]
pub(crate) struct Taken {
    /// Each round that ended with what it took kept, in the order of the part's runs and of their rounds.
    rounds: Vec<RoundTaken>,
    /// Each ping, fork the work pays for and fork it paid for in another work, in the order of their times.
    beside: Vec<Beside>,
    /// Each run of the fast or the full workflow read, in the order they were read.
    readings: Vec<Reading>,
    /// Completed checks on a direct builder, including those of the merge queue.
    pub(super) direct: Vec<(String, service::machine::Check)>,
    /// Each check of the work that ended, in the order they ended; none of one that keeps a merge queue.
    checked: Vec<Checked>,
    /// The merge queue it keeps, where it keeps one.
    pub(super) queue: Option<Queue>,
    /// The address of its latest pull request.
    pub(super) pull_url: Option<String>,
    /// What its merge took, where it merged.
    pub(super) merged: Option<Merged>,
}

/// What a call ran on.
#[derive(PartialEq, Eq)]
pub(super) struct RanOn {
    pub(super) program: String,
    pub(super) model: String,
    pub(super) account: Option<String>,
}

/// What a round took.
#[derive(Clone)]
pub(super) struct RoundTaken {
    /// Its run's position among the part's runs, and its own among the run's rounds.
    place: (usize, usize),
    /// What its last try ran on; none where it has no try recorded.
    pub(super) on: Option<Arc<RanOn>>,
    pub(super) took: Took,
    pub(super) compactions: u32,
    /// Whether what it took was priced from its calls, its program having printed no result.
    pub(super) priced: bool,
    /// Why a session began with it, where one did and the charts tell the reason.
    pub(super) change: Option<&'static str>,
    /// The tokens its context grew by, where it was measured.
    pub(super) added: Option<u64>,
    /// Whether the line it is of is known.
    pub(super) line: bool,
}

/// What a call beside the rounds is.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum BesideKind {
    /// A ping, and whether it came back, so that its cost is its program's own report.
    Ping { reported: bool },
    /// A fork of a round of this run of the work.
    Fork(RunId),
    /// A fork of a round of this run of another work.
    Paid(WorkNumber, RunId),
}

/// A call beside the rounds, and what it took.
#[derive(Clone)]
pub(super) struct Beside {
    pub(super) at: u64,
    pub(super) kind: BesideKind,
    pub(super) on: Option<Arc<RanOn>>,
    pub(super) took: Took,
    pub(super) compactions: u32,
}

/// A run of the fast or the full workflow, as it was read.
#[derive(Clone)]
pub(super) struct Reading {
    pub(super) full: bool,
    /// The place of the request it is of among the work's: the runs of one request have the same.
    pub(super) request: usize,
    pub(super) run: Option<u64>,
    /// What it alone says of the request.
    pub(super) says: Request,
}

/// The entries of a list of the work, kept in the order of their places, from the first thing taken at or after `from`
/// on, so that a read takes of a list what its span can show (decision
/// `a-read-of-the-system-view-takes-of-each-part-what-its-span-can-show`); all of them where there is no `from`.
fn since<'w, T>(work: &Work, list: &'w decide::List<T>, from: Option<u64>, at: impl Fn(&T) -> decide::Seq) -> &'w [T] {
    let Some(from) = from else {
        return list;
    };
    let from = from.saturating_sub(CLOCK_STEP_MS);
    let first = work.moments.partition_point(|moment| moment.at.0 < from);
    match work.moments.get(first) {
        Some(moment) => list.since(moment.from, at),
        None => &[],
    }
}

/// What the calls of a work ran on, each kept once.
#[derive(Default)]
struct RanOns(Vec<Arc<RanOn>>);

impl RanOns {
    fn once(&mut self, program: &str, model: &str, account: Option<&String>) -> Arc<RanOn> {
        let same = |on: &&Arc<RanOn>| on.program == program && on.model == model && on.account.as_ref() == account;
        if let Some(on) = self.0.iter().find(same) {
            return on.clone();
        }
        let on = Arc::new(RanOn {
            program: program.to_string(),
            model: model.to_string(),
            account: account.cloned(),
        });
        self.0.push(on.clone());
        on
    }
}

impl Taken {
    /// What is read of the work of this number, whose part of the view is `part`, by a read of what ended at or after
    /// `from`: as it was kept of a work that ended, which may hold more. None where the driver has no such work, or
    /// cannot read its records, which it then tells ([`Driver::take_unread`]).
    pub(super) fn read<'a>(
        driver: &'a Driver,
        number: WorkNumber,
        part: &Part,
        from: u64,
    ) -> Result<Option<Cow<'a, Taken>>, Broken> {
        match crate::ended::Shown::number(driver, number) {
            Some(crate::ended::Shown::Ended(_, ended)) => match &ended.taken {
                Ok(taken) => Ok(Some(Cow::Borrowed(taken))),
                Err(broken) => Err(broken.clone()),
            },
            Some(crate::ended::Shown::Whole(kept)) => {
                let tally = driver
                    .tally(number)
                    .ok_or_else(|| Broken(format!("the driver shows {number} and has no tally of it")))?;
                Taken::of(part, kept, tally, Some(from)).map(|taken| Some(Cow::Owned(taken)))
            }
            None => Ok(None),
        }
    }

    /// What is read of the work whose records these are, of what ended at or after `from`, or of all of it.
    pub(crate) fn of(part: &Part, kept: Kept<'_>, tally: &Tally, from: Option<u64>) -> Result<Taken, Broken> {
        let work = kept.work;
        let mut ons = RanOns::default();
        // What the merge took is read whole where it is in the span.
        let merge = match &part.ending {
            Some(Ended::Merged { at, from: start, .. }) if from.is_none_or(|from| *at >= from) => Some((*at, *start)),
            _ => None,
        };
        let queue = checks::queue(kept, tally, from)?;
        let mut direct = Vec::new();
        let readings = readings(work, from, |reading| {
            if let Some(check) = service::machine::Check::of(part.work, reading) {
                direct.push(check);
            }
        })?;
        Ok(Taken {
            direct,
            rounds: rounds(part, work, tally, from, &mut ons)?,
            beside: beside(work, from, &mut ons)?,
            readings,
            // What the agents of a merge queue ask for is in the course of its batches.
            checked: match &queue {
                Some(_) => Vec::new(),
                None => checks::checked(part, work, tally, from)?,
            },
            queue,
            pull_url: work.pulls.last().map(|pull| pull.url.clone()),
            merged: merge.map(|(at, start)| Merged::of(part, work, at, start)).transpose()?,
        })
    }

    /// The round at this position of the part's runs, and at this one of the run's rounds, where it ended.
    pub(super) fn round(&self, run: usize, round: usize) -> Option<&RoundTaken> {
        let at = (self.rounds).binary_search_by_key(&(run, round), |taken| taken.place);
        // default: a round not found has not ended, or took nothing that was kept.
        at.ok().map(|at| &self.rounds[at])
    }

    /// The calls beside the rounds that ended at or after `from`.
    pub(super) fn beside_from(&self, from: u64) -> &[Beside] {
        &self.beside[self.beside.partition_point(|beside| beside.at < from)..]
    }

    /// The runs of the checks read at or after `from`.
    pub(super) fn readings_from(&self, from: u64) -> &[Reading] {
        &self.readings[self.readings.partition_point(|reading| reading.says.at < from)..]
    }

    /// The checks of the work that ended at or after `from`.
    pub(super) fn checked_from(&self, from: u64) -> &[Checked] {
        &self.checked[self.checked.partition_point(|checked| checked.ended < from)..]
    }
}

fn rounds(
    part: &Part,
    work: &Work,
    tally: &Tally,
    from: Option<u64>,
    ons: &mut RanOns,
) -> Result<Vec<RoundTaken>, Broken> {
    let mut rounds = Vec::new();
    for (at, of) in part.in_span(from).runs {
        let Of::Round(k) = of else {
            continue;
        };
        let run = &part.runs[at];
        let round = &run.rounds[k];
        if round.ended.is_none_or(|ended| from.is_some_and(|from| ended < from)) || round.spent.is_none() {
            continue;
        }
        let key = (RunId(run.run), round.number);
        let spent = work.spent.get(&key);
        let last = (tally.detail().tries.get(&key))
            .and_then(|tries| tries.last())
            .map(|&last| &work.ran[last].on);
        let measures = tally.measures(work, key.0, key.1);
        let change = match last {
            Some(_) => {
                let started = (tally.detail().started.get(&key.0))
                    .ok_or_else(|| Broken(format!("{} has a round without a run", WorkNumber(part.work))))?;
                let first = (round.began, *started, round.number);
                let sessions = &tally.used().sessions;
                sessions
                    .get(sessions.partition_point(|session| session.first < first))
                    .filter(|session| session.first == first)
                    .and_then(|session| session.why.as_ref())
                    .and_then(why)
            }
            None => None,
        };
        rounds.push(RoundTaken {
            place: (at, k),
            on: last.map(|on| ons.once(&on.program, &on.model, on.account.as_ref())),
            // default: a round that keeps no spend took nothing.
            took: spent.map_or(Took::NOTHING, |spent| spent.took),
            // default: a round of the engine's own used no program's session.
            compactions: spent.map_or(0, |spent| spent.compactions),
            // default: a round with no measure kept is not marked, as the footer of the usage says.
            priced: measures.is_some_and(|measures| measures.priced),
            change,
            added: measures.map(|measures| measures.added),
            line: tally.line_of_round(key.0, key.1).is_some(),
        });
    }
    rounds.sort_by_key(|round| round.place);
    Ok(rounds)
}

fn beside(work: &Work, from: Option<u64>, ons: &mut RanOns) -> Result<Vec<Beside>, Broken> {
    let mut beside = Vec::new();
    let mut add = |place: decide::Seq, kind, on: &Option<work::RanAs>, took, compactions| {
        let at = (work.time_of(place))
            .ok_or_else(|| Broken(format!("the call at place {} has no time", place.0)))?
            .0;
        if from.is_none_or(|from| at >= from) {
            let on = (on.as_ref()).map(|on| ons.once(&on.program, &on.model, on.account.as_ref()));
            beside.push(Beside {
                at,
                kind,
                on,
                took,
                compactions,
            });
        }
        Ok::<_, Broken>(())
    };
    for ping in since(work, &work.pinged, from, |ping| ping.at) {
        let kind = BesideKind::Ping {
            reported: ping.failed.is_none(),
        };
        add(ping.at, kind, &ping.on, ping.spent.took, ping.spent.compactions)?;
    }
    // A fork has no session to compact.
    for fork in since(work, &work.forked, from, |fork| fork.at) {
        if fork.payer.is_none() {
            add(fork.at, BesideKind::Fork(fork.run), &fork.on, fork.took, 0)?;
        }
    }
    for paid in since(work, &work.paid, from, |paid| paid.at) {
        let kind = BesideKind::Paid(WorkNumber(paid.of), paid.run);
        add(paid.at, kind, &paid.on, paid.took, 0)?;
    }
    beside.sort_by_key(|beside| beside.at);
    Ok(beside)
}

fn readings(work: &Work, from: Option<u64>, mut direct: impl FnMut(&work::Reading)) -> Result<Vec<Reading>, Broken> {
    let mut read = Vec::new();
    for timed in since(work, &work.timed, from, |timed| timed.at) {
        let reading = &timed.reading;
        direct(reading);
        let full = match reading.source {
            work::Source::Fast => false,
            work::Source::Full => true,
            _ => continue,
        };
        let at = (work.time_of(timed.at))
            .ok_or_else(|| Broken("A CI reading has no time".to_string()))?
            .0;
        // One full check can have parallel workflows.
        let request = (
            full,
            &reading.asking,
            &reading.commit,
            reading.again,
            (!full).then_some(&reading.workflow),
        );
        read.push((request, at, reading));
    }
    let places: BTreeMap<_, usize> = (read.iter().map(|(request, ..)| *request))
        .collect::<BTreeSet<_>>()
        .into_iter()
        .enumerate()
        .map(|(place, request)| (request, place))
        .collect();
    Ok(read
        .iter()
        .map(|(request, at, reading)| Reading {
            full: request.0,
            request: places[request],
            run: reading.run,
            says: Request::of(*at, reading),
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    // A read of a span takes of a list only what was kept in it, however long the list: 100 pings an hour apart, read
    // from the last one's time, give it and the one the clock's allowance reaches.
    #[test]
    fn a_span_reads_of_a_list_only_what_was_kept_in_it() {
        const HOUR: u64 = 60 * 60 * 1000;
        let mut work = work::Work::default();
        for i in 0..100 {
            work.moments.push(work::Moment {
                from: decide::Seq(i + 1),
                at: work::Time((i + 1) * HOUR),
                launch: None,
                applied: None,
            });
            work.pinged.push(work::Pinged {
                at: decide::Seq(i + 1),
                line: "engineer".to_string(),
                session: 0,
                spent: work::Spent::NOTHING,
                failed: None,
                on: None,
            });
        }
        let read = since(&work, &work.pinged, Some(100 * HOUR), |ping| ping.at);
        assert_eq!(read.iter().map(|ping| ping.at.0).collect::<Vec<_>>(), [99, 100]);
    }
}
