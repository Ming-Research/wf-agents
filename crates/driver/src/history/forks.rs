//! The session records a fork reads from the work's current outline.

use std::cell::Cell;
use std::collections::BTreeMap;

use decide::shared::Part;
use decide::{CellId, RunId, Seq, SharedMap, SharedVec, count_read};
use work::{Back, Given, Ran, SaidSession, Session, Why, Work};

use super::Tally;
use crate::prices::{ForkPrices, ModelOf};

type Round = (RunId, usize);

#[derive(Clone, Debug)]
struct Attempted {
    round: Round,
    began: Seq,
    first: usize,
}

#[derive(Clone, Debug, Default)]
struct SessionTries {
    attempted: SharedVec<Attempted>,
    last: Option<usize>,
    said: Option<usize>,
}

thread_local! {
    static LATER_ROUNDS_READ: Cell<u64> = const { Cell::new(0) };
}

/// Later attempted rounds as the work stood when the fork was requested. Only the CLI expands these rounds.
#[derive(Clone, Default)]
pub struct LaterRounds {
    attempted: SharedVec<Attempted>,
    from: usize,
}

impl std::fmt::Debug for LaterRounds {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LaterRounds")
            .field("len", &(self.attempted.len() - self.from))
            .finish()
    }
}

impl PartialEq for LaterRounds {
    fn eq(&self, other: &Self) -> bool {
        self.iter().eq(other.iter())
    }
}

impl LaterRounds {
    /// How many omitted rounds this thread has read through the iterator, excluding origin lookup's index probes.
    #[doc(hidden)]
    pub fn entries_read() -> u64 {
        LATER_ROUNDS_READ.with(Cell::get)
    }

    pub fn iter(&self) -> impl Iterator<Item = Round> + '_ {
        self.attempted.all().skip(self.from).iter().map(|r| {
            count_read(1);
            LATER_ROUNDS_READ.with(|read| read.set(read.get() + 1));
            r.round
        })
    }
}

/// The part of one session that determines a fork's origin and cache reference.
#[derive(Clone, Debug)]
pub struct ForkOrigin {
    pub line: String,
    pub session: u32,
    pub last: Option<Ran>,
    pub session_id: Option<String>,
    pub later: LaterRounds,
    pub first_later: Option<Seq>,
    pub lost: bool,
    pub cache_end: Option<work::Time>,
    pub cache_next: Option<work::Time>,
    pub held: Option<u64>,
}

#[derive(Clone, Debug, Default)]
pub(super) struct Forks {
    tries: BTreeMap<(String, u32), SessionTries>,
    lost: BTreeMap<String, Vec<Seq>>,
    prices: BTreeMap<String, ForkPrices>,
    /// The current outline can leave a session's pings without a first try to price them against.
    pending_pings: BTreeMap<(String, u32), Vec<(Seq, work::Took)>>,
    /// The rounds of each run given results that came back without a recorded failure, in round order.
    result_rounds: SharedMap<RunId, SharedVec<usize>>,
}

/// The recorded start of a round determines its session, even if its first try comes after a new session record.
fn of_round(tally: &Tally, line_of: &dyn Fn(&CellId) -> Option<String>, round: Round) -> Option<(String, Seq)> {
    let line = line_of(tally.cell_of(round.0)?)?;
    let began = tally.began_at(round.0, round.1)?;
    Some((line, began))
}

impl Tally {
    pub(super) fn keep_fork_result_round(&mut self, work: &Work, run: RunId, round: usize, back: Option<&Back>) {
        if !matches!(back, Some(Back::Failed { .. }))
            && matches!(work.given.get(&(run, round)), Some(Given::Results(_)))
        {
            self.forks.result_rounds.get_or_default(run).push(round);
        }
    }

    /// The inputs that may supply a fork's files. Earlier rounds count only if they have no recorded failure.
    /// The target's inputs count even if it failed.
    pub fn fork_result_inputs<'a>(
        &'a self,
        work: &'a Work,
        run: RunId,
        round: usize,
    ) -> impl Iterator<Item = &'a Given> {
        let rounds = self
            .forks
            .result_rounds
            .get(&run)
            .inspect(|_| count_read(1))
            // default: a run absent from the index has no earlier rounds whose results can be restored.
            .map_or(Part::none(), SharedVec::all);
        let end = rounds.partition_point(|earlier| {
            count_read(1);
            *earlier < round
        });
        rounds
            .take(end)
            .iter()
            .copied()
            .inspect(|_| count_read(1))
            .chain((round != 0).then_some(round))
            .filter_map(move |number| work.given.get(&(run, number)))
    }

    fn fork_number_at(&self, line: &str, at: Seq) -> u32 {
        // default: a line that has no recorded new session is in session zero.
        let number = self.own.get(line).map_or(0, |starts| {
            starts.partition_point(|start| {
                count_read(1);
                *start < at
            })
        });
        // default: the clamp matches Tally::number_at once a line has over four billion sessions.
        u32::try_from(number).unwrap_or(u32::MAX)
    }

    pub(super) fn fork_try(
        &mut self,
        line_of: &dyn Fn(&CellId) -> Option<String>,
        ran: &Ran,
        position: usize,
        first: usize,
        historical: Option<(&str, u32)>,
        model_of: ModelOf<'_>,
    ) {
        let round = (ran.run, ran.round);
        if let Some((line, began)) = of_round(self, line_of, round) {
            let same_line = historical.filter(|(old, _)| *old == line);
            // default: if the flow versions give different lines, the fork counts sessions on the current line.
            let number = same_line.map_or_else(|| self.number_at(&line, began), |(_, number)| number);
            let key = (line, number);
            if first == position
                && let Some(pending) = self.forks.pending_pings.remove(&key)
            {
                let on = &ran.on;
                let model = model_of(&on.program, &on.model);
                let prices = self.forks.prices.entry(on.program.clone()).or_default();
                for (at, took) in pending {
                    prices.ping(model.clone(), at, took);
                }
            }
            let session = self.forks.tries.entry(key).or_default();
            if first == position {
                session.attempted.push(Attempted { round, began, first });
            }
            session.last = Some(position);
        }
    }

    pub(super) fn fork_said(
        &mut self,
        line_of: &dyn Fn(&CellId) -> Option<String>,
        said: &SaidSession,
        position: usize,
    ) {
        if let Some((line, began)) = of_round(self, line_of, (said.run, said.round)) {
            let session = self.number_at(&line, began);
            self.forks.tries.entry((line, session)).or_default().said = Some(position);
        }
    }

    pub(super) fn fork_session_change(&mut self, changed: &Session) {
        if changed.why == Why::Lost {
            self.forks
                .lost
                .entry(changed.line.clone())
                .or_default()
                .push(changed.at);
        }
    }

    pub(super) fn fork_round_report(&mut self, work: &Work, round: Round, model_of: ModelOf<'_>) {
        if let Some(spent) = work.spent.get(&round)
            && priced_report(&spent.took)
            && self.measures(work, round.0, round.1).is_some_and(|m| !m.priced)
            && let Some(try_) = self.last_try(work, round.0, round.1)
        {
            let on = &try_.on;
            let model = model_of(&on.program, &on.model);
            self.forks
                .prices
                .entry(on.program.clone())
                .or_default()
                .round(model, round, spent.took);
        }
    }

    pub(super) fn fork_ping_report(&mut self, work: &Work, ping: &work::Pinged, model_of: ModelOf<'_>) {
        if !priced_report(&ping.spent.took) {
            return;
        }
        let key = (ping.line.clone(), ping.session);
        if let Some(first) = self.forks.tries.get(&key).and_then(|session| session.attempted.first()) {
            let on = &work.ran[first.first].on;
            let model = model_of(&on.program, &on.model);
            self.forks
                .prices
                .entry(on.program.clone())
                .or_default()
                .ping(model, ping.at, ping.spent.took);
        } else {
            self.forks
                .pending_pings
                .entry(key)
                .or_default()
                .push((ping.at, ping.spent.took));
        }
    }

    pub fn fork_prices(&self, program: &str) -> ForkPrices {
        // default: a program that has no reports has no learned prices.
        self.forks.prices.get(program).cloned().unwrap_or_default()
    }

    pub fn fork_origin(&self, work: &Work, outline: &flow::Outline, run: RunId, round: usize) -> Option<ForkOrigin> {
        let line_of = |cell: &CellId| outline.cell(cell)?.line.clone();
        let (line, began) = of_round(self, &line_of, (run, round))?;
        let session = self.fork_number_at(&line, began);
        let key = (line.clone(), session);
        let mut later = LaterRounds::default();
        let mut last = None;
        let mut session_id = None;
        let mut first_later = None;
        if let Some(tries) = self.forks.tries.get(&key) {
            count_read(1);
            // The engine runs one round of a work at a time, so first tries are in round start order.
            let from = tries.attempted.partition_point(|r| {
                count_read(1);
                r.began <= began
            });
            first_later = tries.attempted.get(from).map(|later| {
                count_read(1);
                work.ran[later.first].at
            });
            later = LaterRounds {
                attempted: tries.attempted.clone(),
                from,
            };
            last = tries.last.map(|position| work.ran[position].clone());
            session_id = tries.said.map(|position| work.said_sessions[position].id.clone());
        }
        let asked_end = self.returned_at(run, round);
        // If a round has no end, a loss after its start still prevents forking at its message.
        // default: a round that has no recorded end is checked for losses since its start.
        let after = asked_end.unwrap_or(began);
        let lost = self.forks.lost.get(&line).is_some_and(|losses| {
            let next = losses.partition_point(|at| {
                count_read(1);
                *at <= after
            });
            losses.get(next).is_some_and(|at| {
                count_read(1);
                self.fork_number_at(&line, *at) == session
            })
        });
        let pings = self.contexts.get(&key).map(|context| context.called.as_slice());
        let (held_round, cache_end, cache_next) = if let Some(until) = first_later {
            let ping = asked_end.and_then(|end| {
                let pings = pings?;
                let next = pings.partition_point(|at| {
                    count_read(1);
                    *at <= end
                });
                pings.get(next).copied().filter(|at| {
                    count_read(1);
                    *at < until
                })
            });
            // default: without an intervening successful ping, the later attempt is the next chance to read the old prompt.
            let next = ping.unwrap_or(until);
            ((run, round), asked_end, Some(next))
        } else if let Some(last) = &last {
            let round = (last.run, last.round);
            let ping = pings.and_then(|pings| pings.last()).copied().inspect(|_| count_read(1));
            (round, self.returned_at(round.0, round.1).max(ping), None)
        } else {
            ((run, round), None, None)
        };
        let cache_time = |at| work.time_of_with_probes(at, || count_read(1));
        Some(ForkOrigin {
            line,
            session,
            last,
            session_id,
            later,
            first_later,
            lost,
            cache_end: cache_end.and_then(cache_time),
            cache_next: cache_next.and_then(cache_time),
            held: work.spent.get(&held_round).and_then(|s| s.context_tokens),
        })
    }
}

fn priced_report(took: &work::Took) -> bool {
    took.usd_micros != 0 && !took.unpriced && took.cache_written_tokens.is_some()
}
