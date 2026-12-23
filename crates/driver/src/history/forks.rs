//! The historical session records a fork reads.

use std::cell::Cell;
use std::collections::BTreeMap;

use decide::shared::Part;
use decide::{BlockId, HaltId, RunId, Seq, SharedMap, SharedVec, count_read};
use work::{Back, Given, Ran, SaidSession, Session, Took, Unreadable, Why, Work};

use super::Tally;
use crate::prices::{ForkPrices, ModelOf, ModelReports, count_summary_read};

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
    last_first: Option<Seq>,
    last: Option<usize>,
    said: Option<usize>,
}

thread_local! {
    static LATER_ROUNDS_READ: Cell<u64> = const { Cell::new(0) };
}

/// Later attempted rounds as the work stood when the fork was requested.
#[derive(Clone, Default)]
pub struct LaterRounds {
    attempted: SharedVec<Attempted>,
    from: usize,
    through: Option<Seq>,
}

/// The most omitted rounds one reply to the command line gives.
pub const FORK_LATER_LIMIT: usize = 20;

/// One page of a fork's omitted rounds and how many still follow it.
#[derive(Debug, PartialEq, Eq)]
pub struct LaterRoundsPage {
    pub rounds: Vec<(RunId, usize)>,
    pub remaining: usize,
}

impl std::fmt::Debug for LaterRounds {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LaterRounds").field("len", &self.len()).finish()
    }
}

impl LaterRounds {
    pub fn len(&self) -> usize {
        self.attempted.len() - self.from
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// The first try of the last included round. A later try cannot extend this range.
    pub fn through(&self) -> Option<Seq> {
        self.through
    }

    pub fn first_page(&self) -> LaterRoundsPage {
        page_of(self.attempted.all().skip(self.from))
    }

    /// How many omitted rounds this thread has read through the iterator, excluding origin lookup's index probes.
    #[doc(hidden)]
    pub fn entries_read() -> u64 {
        LATER_ROUNDS_READ.with(Cell::get)
    }

    #[doc(hidden)]
    pub fn iter(&self) -> impl Iterator<Item = Round> + '_ {
        self.attempted.all().skip(self.from).iter().map(read_round)
    }
}

fn read_round(attempted: &Attempted) -> Round {
    count_read(1);
    LATER_ROUNDS_READ.with(|read| read.set(read.get() + 1));
    attempted.round
}

fn page_of(part: Part<'_, Attempted>) -> LaterRoundsPage {
    let page = part.take(FORK_LATER_LIMIT);
    LaterRoundsPage {
        rounds: page.iter().map(read_round).collect(),
        remaining: part.len() - page.len(),
    }
}

/// The part of one session that determines a fork's origin and cache reference.
#[derive(Clone, Debug)]
pub struct ForkOrigin {
    pub line: String,
    pub session: u32,
    pub last: Option<Ran>,
    pub session_id: Option<String>,
    pub first_later: Option<Seq>,
    pub lost: bool,
    pub cache_end: Option<work::Time>,
    pub cache_next: Option<work::Time>,
    /// When the latest fork of the session ended, which read its prompt anew.
    pub forked_at: Option<work::Time>,
    pub held: Option<u64>,
    /// Why the session's last round cannot be forked either, where it cannot.
    pub last_refused: Option<LastRefusal>,
}

/// Why a round of a session cannot be forked now, whichever round is asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LastRefusal {
    UnderWay,
    Flagged,
}

/// A recorded attempt of the requested round and the design tree its session held at that point.
#[derive(Clone, Debug)]
pub struct ForkTry {
    pub ran: Ran,
    pub tree: Option<std::sync::Arc<str>>,
}

#[derive(Clone, Debug, Default)]
pub(super) struct Forks {
    tries: BTreeMap<(String, u32), SessionTries>,
    lost: BTreeMap<String, Vec<Seq>>,
    prices: BTreeMap<String, ForkPrices>,
    /// Reported pings whose session's opening try has yet to be read.
    pending_pings: BTreeMap<(String, u32), ModelReports>,
    /// The rounds of each run given results that came back without a recorded failure, in round order.
    result_rounds: SharedMap<RunId, SharedVec<usize>>,
    /// Each session's filled versions by block and position, for a fork of a round that held an earlier fill.
    filled: BTreeMap<(String, u32, BlockId), BTreeMap<Seq, Seq>>,
    trials: BTreeMap<(u64, HaltId), usize>,
    /// The place of the latest end of a fork of each session.
    ended: BTreeMap<(String, u32), Seq>,
}

pub(super) enum PriceChange<'w> {
    OpeningTry {
        session: (String, u32),
        round_position: usize,
        first_try: usize,
    },
    Returned(Round),
    Ping(&'w work::Pinged),
}

/// A fork's recorded start and the price view reconstructed for recovery during driver opening.
#[derive(Debug)]
pub struct ForkRecovery {
    pub work: store::WorkNumber,
    pub start: work::ForkBegan,
    pub program: Option<String>,
    pub prices: ForkPrices,
    pub next_file: Option<usize>,
}

impl ForkRecovery {
    pub(crate) fn of_work(number: store::WorkNumber, work: &Work) -> Vec<Self> {
        let mut next = BTreeMap::new();
        let mut recoveries: Vec<_> = work::unended_forks(work)
            .into_iter()
            .rev()
            .map(|start| Self {
                work: number,
                start: start.clone(),
                program: None,
                prices: ForkPrices::default(),
                next_file: next.insert((start.run, start.round), start.n),
            })
            .collect();
        recoveries.reverse();
        recoveries
    }
}

/// The recorded start of a round determines its session, even if its first try comes after a new session record.
fn of_round(tally: &Tally, round: Round) -> Option<(&str, Seq)> {
    let line = tally.line_of_round(round.0, round.1)?;
    let began = tally.began_at(round.0, round.1)?;
    Some((line, began))
}

impl Tally {
    pub(super) fn fork_reading(&mut self, fork: &work::Forked, index: usize) {
        if let Some(reading) = &fork.reading {
            self.forks.trials.insert((reading.caller, reading.call), index);
        }
        if let Some((session, _)) = self.fork_session((fork.run, fork.round)) {
            let latest = self.forks.ended.entry(session).or_insert(fork.at);
            *latest = (*latest).max(fork.at);
        }
    }

    pub fn fork_trial<'a>(&self, work: &'a Work, caller: u64, call: HaltId) -> Option<&'a work::Forked> {
        let &index = self.forks.trials.get(&(caller, call))?;
        count_read(1);
        work.forked.get(index)
    }

    pub(super) fn fork_filled(&mut self, filled: &work::Filled) {
        let Some((line, began)) = of_round(self, (filled.run, filled.round)) else {
            return;
        };
        let session = self.fork_number_at(line, began);
        let line = line.to_owned();
        for fill in &filled.fills {
            if let work::Fill::Whole { block, version } | work::Fill::Change { block, version, .. } = fill {
                self.forks
                    .filled
                    .entry((line.clone(), session, block.clone()))
                    .or_default()
                    .insert(filled.at, *version);
            }
        }
    }

    pub(crate) fn fork_tries(
        &self,
        work: &Work,
        (run, round): Round,
        tree: &BlockId,
    ) -> Option<Result<Vec<ForkTry>, Unreadable>> {
        let ((line, session), _) = self.fork_session((run, round))?;
        let (_, began) = of_round(self, (run, round))?;
        let held = self.forks.filled.get(&(line.clone(), session, tree.clone()));
        let tries = self.detail().tries.get(&(run, round))?;
        let mut found = Vec::with_capacity(tries.len());
        for (index, &position) in tries.iter().enumerate() {
            count_read(1);
            let ran = work.ran.get(position)?;
            if ran.attempt != index + 1 || self.fork_number_at(&line, ran.at) != session {
                return None;
            }
            let mut versions = self
                .detail()
                .fills
                .get(&(run, round, ran.attempt))
                .into_iter()
                .flatten()
                .filter_map(|&index| work.filled.get(index))
                .flat_map(|filled| &filled.fills)
                .filter_map(|fill| match fill {
                    work::Fill::Whole { block, version } | work::Fill::Change { block, version, .. }
                        if block == tree =>
                    {
                        Some(*version)
                    }
                    _ => None,
                });
            let version = versions.next().or_else(|| {
                let (at, version) = held?.range(..ran.at).next_back()?;
                let lost = self.forks.lost.get(&line).is_some_and(|losses| {
                    let next = losses.partition_point(|loss| {
                        count_read(1);
                        *loss <= *at
                    });
                    losses.get(next).is_some_and(|loss| {
                        count_read(1);
                        *loss < ran.at
                    })
                });
                (!lost).then_some(*version)
            });
            if versions.any(|other| Some(other) != version) {
                return None;
            }
            let text = version.and_then(|version| {
                // A version from outside has a written entry, renamed with its content on a flow move. A version a run
                // committed has none: its content is under the name the moves since the round began give the tree.
                let written = &work.records.written;
                let index = written.partition_point(|entry| entry.at < version);
                let block = match written.get(index).filter(|entry| entry.at == version) {
                    Some(entry) => entry.block.clone(),
                    None => (work.readings.iter())
                        .filter(|read| read.at > began)
                        .fold(tree.clone(), |name, read| read.reading.block(&name)),
                };
                work.content(&block, version).transpose()
            });
            let text = match text.transpose() {
                Ok(text) => text,
                Err(unreadable) => return Some(Err(unreadable)),
            };
            found.push(ForkTry {
                ran: ran.clone(),
                tree: text,
            });
        }
        Some(Ok(found))
    }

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
        key: &(String, u32),
        round: Round,
        began: Seq,
        tried: Seq,
        position: usize,
        first: usize,
    ) {
        let session = self.forks.tries.entry(key.clone()).or_default();
        if first == position {
            session.attempted.push(Attempted { round, began, first });
            session.last_first = Some(tried);
        }
        session.last = Some(position);
    }

    pub(super) fn fork_said(&mut self, said: &SaidSession, position: usize) {
        if let Some((line, began)) = of_round(self, (said.run, said.round)) {
            let key = (line.to_string(), self.number_at(line, began));
            self.forks.tries.entry(key).or_default().said = Some(position);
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

    fn fork_round_report(&mut self, work: &Work, round: Round, model_of: ModelOf<'_>) {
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
                .report(model, &spent.took);
        }
    }

    fn fork_ping_report(&mut self, work: &Work, ping: &work::Pinged, model_of: ModelOf<'_>) {
        if !priced_report(&ping.spent.took) {
            return;
        }
        let key = (ping.line.clone(), ping.session);
        if let Some(on) = self.began_on(work, &ping.line, ping.session) {
            self.forks
                .prices
                .entry(on.program.clone())
                .or_default()
                .report(model_of(&on.program, &on.model), &ping.spent.took);
        } else {
            count_summary_read();
            self.forks.pending_pings.entry(key).or_default().add(&ping.spent.took);
        }
    }

    pub(super) fn associate_try(
        &mut self,
        work: &Work,
        key: (String, u32),
        round_position: usize,
        first_try: usize,
        model_of: ModelOf<'_>,
    ) {
        let context = self.contexts.entry(key.clone()).or_default();
        if context.began_on.is_some_and(|(earlier, _)| earlier <= round_position) {
            return;
        }
        context.began_on = Some((round_position, first_try));
        if let Some(pending) = self.forks.pending_pings.remove(&key) {
            count_summary_read();
            let on = &work.ran[first_try].on;
            let model = model_of(&on.program, &on.model);
            self.forks
                .prices
                .entry(on.program.clone())
                .or_default()
                .merge(model, pending);
        }
    }

    pub(super) fn fold_fork_prices(
        &mut self,
        work: &Work,
        mut changes: Vec<(Seq, PriceChange<'_>)>,
        snapshots: &mut [ForkRecovery],
        model_of: ModelOf<'_>,
    ) {
        changes.sort_unstable_by_key(|(at, _)| *at);
        let mut snapshots = snapshots.iter_mut().peekable();
        for (at, change) in changes {
            while let Some(snapshot) = snapshots.next_if(|s| s.start.at <= at) {
                self.capture_fork_prices(work, snapshot);
            }
            match change {
                PriceChange::OpeningTry {
                    session,
                    round_position,
                    first_try,
                } => {
                    self.associate_try(work, session, round_position, first_try, model_of);
                }
                PriceChange::Returned(round) => self.fork_round_report(work, round, model_of),
                PriceChange::Ping(ping) => self.fork_ping_report(work, ping, model_of),
            }
        }
        for snapshot in snapshots {
            self.capture_fork_prices(work, snapshot);
        }
    }

    fn capture_fork_prices(&self, work: &Work, snapshot: &mut ForkRecovery) {
        let start = &snapshot.start;
        if let Some(reading) = &start.reading {
            snapshot.program = Some(reading.program.clone());
            snapshot.prices = self.fork_prices(&reading.program);
            return;
        }
        let tried = self.detail.tries.get(&(start.run, start.round)).and_then(|tries| {
            let before = tries.partition_point(|&i| {
                count_read(1);
                work.ran[i].at < start.at
            });
            tries.get(before.checked_sub(1)?).map(|&i| &work.ran[i])
        });
        if let Some(tried) = tried {
            snapshot.program = Some(tried.on.program.clone());
            snapshot.prices = self.fork_prices(&tried.on.program);
        }
    }

    pub fn fork_prices(&self, program: &str) -> ForkPrices {
        // default: a program that has no reports has no learned prices.
        self.forks.prices.get(program).cloned().unwrap_or_default()
    }

    fn fork_session(&self, round: Round) -> Option<((String, u32), Seq)> {
        let (line, began) = of_round(self, round)?;
        let session = self.fork_number_at(line, began);
        Some(((line.to_string(), session), began))
    }

    /// The latest round tried before this one in its session that put its message into it
    /// ([`work::sessions::wrote_into`]), by its run and number: none where no round before it did, or for a round no
    /// try of which is recorded. A round that did not left nothing a fork could begin at.
    pub fn round_before(&self, work: &Work, run: RunId, round: usize) -> Option<(RunId, usize)> {
        let (key, began) = self.fork_session((run, round))?;
        let attempted = self.forks.tries.get(&key)?.attempted.all();
        let index = attempted.partition_point(|r| {
            count_read(1);
            r.began < began
        });
        attempted.get(index).filter(|r| r.round == (run, round))?;
        (0..index)
            .rev()
            .filter_map(|earlier| attempted.get(earlier))
            .map(|earlier| {
                count_read(1);
                earlier.round
            })
            .find(|&(run, round)| work::sessions::wrote_into(work, run, round))
    }

    pub fn fork_origin(&self, work: &Work, run: RunId, round: usize) -> Option<(ForkOrigin, LaterRounds)> {
        let (key, began) = self.fork_session((run, round))?;
        let (line, session) = &key;
        let mut later = LaterRounds::default();
        let mut last = None;
        let mut session_id = None;
        let mut first_later = None;
        if let Some(tries) = self.forks.tries.get(&key) {
            count_read(1);
            let from = through_round(tries.attempted.all(), began);
            first_later = tries.attempted.get(from).map(|later| {
                count_read(1);
                work.ran[later.first].at
            });
            if first_later.is_some() {
                later = LaterRounds {
                    attempted: tries.attempted.clone(),
                    from,
                    through: tries.last_first,
                };
            }
            last = tries.last.map(|position| work.ran[position].clone());
            session_id = tries.said.map(|position| work.said_sessions[position].id.clone());
        }
        let asked_end = self.returned_at(run, round);
        // If a round has no end, a loss after its start still prevents forking at its message.
        // default: a round that has no recorded end is checked for losses since its start.
        let after = asked_end.unwrap_or(began);
        let lost = self.forks.lost.get(line).is_some_and(|losses| {
            let next = losses.partition_point(|at| {
                count_read(1);
                *at <= after
            });
            losses.get(next).is_some_and(|at| {
                count_read(1);
                self.fork_number_at(line, *at) == *session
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
        let forked = self.forks.ended.get(&key).copied();
        Some((
            ForkOrigin {
                line: key.0,
                session: key.1,
                last,
                session_id,
                first_later,
                lost,
                cache_end: cache_end.and_then(cache_time),
                cache_next: cache_next.and_then(cache_time),
                forked_at: forked.and_then(cache_time),
                held: work.spent.get(&held_round).and_then(|s| s.context_tokens),
                last_refused: None,
            },
            later,
        ))
    }

    /// Reads one page of the original suffix for a round with a recorded try. Both the last try and the offset
    /// must be in that suffix.
    pub fn fork_later_page(
        &self,
        work: &Work,
        round: (RunId, usize),
        through: Seq,
        offset: usize,
    ) -> Option<LaterRoundsPage> {
        if !self.first_tries.contains_key(&round) {
            return None;
        }
        let (key, began) = self.fork_session(round)?;
        let attempted = self.forks.tries.get(&key)?.attempted.all();
        let suffix = attempted.skip(through_round(attempted, began));
        // default: a last try absent from the suffix makes the continuation unavailable.
        let Ok(last) = suffix.binary_search_by_key(&through, |entry| {
            count_read(1);
            work.ran[entry.first].at
        }) else {
            return None;
        };
        (offset <= last).then(|| page_of(suffix.take(last + 1).skip(offset)))
    }
}

// The engine runs one round of a work at a time, so first tries are in round start order.
fn through_round(attempted: Part<'_, Attempted>, began: Seq) -> usize {
    attempted.partition_point(|r| {
        count_read(1);
        r.began <= began
    })
}

fn priced_report(took: &Took) -> bool {
    took.usd_micros != 0 && !took.unpriced && !took.uncounted && took.cache_written_tokens.is_some()
}
