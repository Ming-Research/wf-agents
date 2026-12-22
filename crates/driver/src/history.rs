//! What a measured quantity is judged by: the history of its own kind, never a number set by hand (principle
//! `judged-by-own-history`). The driver alone sees every work, so it gathers the history from the records of every
//! work on a flow of the same name, and gives each judgment its line.
//!
//! A line stands past the largest value that is left when the history's top one in twenty (at least one value) is set
//! aside, by as much as that is past its median: `2 × x − median`, in the quantity's own units, so that it reaches past
//! the usual high end of the history. The values set aside are those no line should follow: one extreme round raises a
//! line drawn on the largest value so far that it judges nothing short of a more extreme one. A round is judged against
//! the rounds of its own cell where at least [`HISTORY_SAMPLES`] of them tell the quantity, with a median above
//! nothing, since a history with no scale gives no line; otherwise against every round of the flow, where a median of
//! nothing is usual and only a history of nothing at all gives no line; and with fewer there too, it is not judged. A
//! round that went past the lines of a signal that stops a round, stopped or let run, never enters the history: what
//! nothing explained never becomes the measure of what is usual, which it would raise for good.
//!
//! What a work adds to the history is worked out once for each round, as the round comes back, and kept with the work
//! for as long as the driver holds it ([`Tally`]): a step of a work reads the entries it added, not the work's whole
//! history.

use std::collections::{BTreeMap, BTreeSet};

use decide::run::Failure;
use decide::{CellId, RunId};
use flow::Compiled;
use work::{Back, Measures, RanOn, Spent, Why, Work};

use crate::prices::ModelOf;
use crate::timed::Suites;
use crate::versions::RoundLine;

mod forks;
use forks::PriceChange;
pub use forks::{FORK_LATER_LIMIT, ForkOrigin, ForkRecovery, ForkTry, LaterRounds, LaterRoundsPage};

/// How many values a history needs at least before it gives a line: 19, of which a value of the same kind is the largest
/// one time in twenty, so that a line from fewer would stand on too little. It is the same for every installation, and
/// the policy a judgment is made under carries it ([`crate::Policy`]).
pub const HISTORY_SAMPLES: usize = 19;

/// One in this many of a history's values, at least one, are set aside, the largest first, before its line is drawn.
const HISTORY_SET_ASIDE: usize = 20;

/// The line of a history: past the largest value that is left once the top `ceil(n / 20)` values are set aside, by as
/// much as that is past the median. None for an empty history. From three values the line stands at the median or past
/// it; of two, the largest left is the smaller, and the line may stand under their median: a history is asked for
/// [`HISTORY_SAMPLES`] values before it is judged by.
pub fn line(values: &[f64]) -> Option<f64> {
    line_of_sorted(sorted(values).as_slice())
}

/// The median of values, the mean of the middle two for an even number of them; none for no value.
pub fn median(values: &[f64]) -> Option<f64> {
    median_of_sorted(sorted(values).as_slice())
}

/// The values, the smallest first.
fn sorted(values: &[f64]) -> Vec<f64> {
    let mut sorted = values.to_vec();
    sorted.sort_by(f64::total_cmp);
    sorted
}

/// Values in order, the smallest first, as a history holds them: a sorted slice, or the counts the judgments keep as
/// they go through a flow's history ([`crate::judged`]).
pub(crate) trait Sorted {
    /// How many values there are.
    fn count(&self) -> usize;
    /// The value at this place, counted from nought for the smallest.
    fn nth(&self, place: usize) -> f64;
}

impl Sorted for [f64] {
    fn count(&self) -> usize {
        self.len()
    }

    fn nth(&self, place: usize) -> f64 {
        self[place]
    }
}

/// The line of a history whose values are sorted, the smallest first: the place of the largest value left after the
/// top `ceil(n / 20)` are set aside, the one value of a history of one.
pub(crate) fn line_of_sorted<S: Sorted + ?Sized>(sorted: &S) -> Option<f64> {
    let n = sorted.count();
    let median = median_of_sorted(sorted)?;
    let place = n.saturating_sub(n.div_ceil(HISTORY_SET_ASIDE) + 1);
    Some(2.0 * sorted.nth(place) - median)
}

/// The median of values sorted, the smallest first.
pub(crate) fn median_of_sorted<S: Sorted + ?Sized>(sorted: &S) -> Option<f64> {
    let n = sorted.count();
    match n {
        0 => None,
        _ if n % 2 == 1 => Some(sorted.nth(n / 2)),
        _ => Some((sorted.nth(n / 2 - 1) + sorted.nth(n / 2)) / 2.0),
    }
}

/// What a line was worked out from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scope {
    /// The rounds of the cell itself.
    Cell,
    /// Every round of the flow.
    Flow,
    /// The rounds of the line.
    Line,
    /// The calls of the tool.
    Tool,
    /// The work's own past days ([`Lately`]).
    Days,
}

/// A line, with how many values gave it and from where.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Line {
    pub value: f64,
    pub samples: usize,
    pub scope: Scope,
}

/// The line of values of one's own, where at least `least` of them have a median above nothing; else of everyone's,
/// from at least `least`, where a line above nothing; else none.
fn judged(own: &[f64], any: &[f64], least: usize, own_scope: Scope, any_scope: Scope) -> Option<Line> {
    judged_sorted(
        sorted(own).as_slice(),
        sorted(any).as_slice(),
        least,
        own_scope,
        any_scope,
    )
}

/// [`judged`] of values each sorted, the smallest first.
pub(crate) fn judged_sorted<A: Sorted + ?Sized, B: Sorted + ?Sized>(
    own: &A,
    any: &B,
    least: usize,
    own_scope: Scope,
    any_scope: Scope,
) -> Option<Line> {
    if own.count() >= least.max(1) && median_of_sorted(own).is_some_and(|m| m > 0.0) {
        return line_of_sorted(own).map(|value| Line {
            value,
            samples: own.count(),
            scope: own_scope,
        });
    }
    if any.count() < least.max(1) {
        return None;
    }
    let value = line_of_sorted(any).filter(|v| *v > 0.0)?;
    Some(Line {
        value,
        samples: any.count(),
        scope: any_scope,
    })
}

/// A round of the history: the cell it was of, its line, what its calls came to and what it took, the model it ran
/// on, how long it took, in milliseconds, and the prompt its session last had before it, in tokens, where the records
/// tell.
#[derive(Clone, Debug, PartialEq)]
pub struct Sample {
    /// The place where the round ended, in its work's order.
    pub at: decide::Seq,
    /// When it ended, where the records tell.
    pub ended: Option<work::Time>,
    /// Its cell, as the flow installed names it: none where it has no id there, as a cell taken out, or where the
    /// version its work ran on was not kept; such a round is history of the flow's alone (decision
    /// `a-work-that-ended-stays-on-its-version`).
    pub cell: Option<CellId>,
    pub line: Option<String>,
    pub measures: Measures,
    pub spent: Spent,
    /// The model its latest try ran on, by the name of the model its program gives it ([`crate::Policy::model_of`]).
    pub model: Option<String>,
    pub ms: Option<u64>,
    pub before: Option<u64>,
}

/// The rounds of a work that are history, read from the whole of its records: those that ended and whose carrier said
/// what their calls came to, at least one, but for those the run guard stopped; the line of each round's cell as
/// `line_of` tells it, of the version the work ran on, its cell as `now` reads it on the flow installed, and its model by
/// the name `model_of` gives it. The driver reads them from its [`Tally`] of the work, which works each round out once;
/// this reading of the whole is what the tests hold the tally to.
#[cfg(test)]
pub(crate) fn samples_read(
    work: &Work,
    line_of: &dyn Fn(&CellId) -> Option<String>,
    now: &dyn Fn(&CellId) -> Option<CellId>,
    model_of: ModelOf<'_>,
) -> Vec<Sample> {
    let mut out = Vec::new();
    let mut counted: Vec<RunId> = Vec::new();
    let r = &work.records;
    for round in &r.rounds {
        counted.push(round.run);
        let number = counted.iter().filter(|run| **run == round.run).count();
        let key = (round.run, number);
        let guarded = matches!(
            work.back.get(&key).map(|back| &**back),
            Some(Back::Failed {
                failure: Failure::Guarded,
                ..
            })
        );
        let (Some(spent), Some(measures)) = (
            work.spent.get(&key),
            work::measured::of_round(&work.measured, key.0, key.1),
        ) else {
            continue;
        };
        // A round past the lines of a signal that stops a round, stopped or let run, is no measure of what is usual.
        if guarded || measures.crossed || measures.model_calls == 0 {
            continue;
        }
        let Some(started) = r.started.iter().find(|s| s.run == round.run) else {
            continue;
        };
        let line = line_of(&started.cell);
        let ended = (r.returned.iter()).filter(|e| e.run == round.run).nth(number - 1);
        let ms = ended.and_then(|ended| {
            let (from, to) = (work.time_of(round.at)?, work.time_of(ended.at)?);
            Some(to.0.saturating_sub(from.0))
        });
        let model = (work.ran.iter().rev())
            .find(|t| t.run == round.run && t.round == number)
            .map(|t| model_of(&t.on.program, &t.on.model));
        let before = line
            .as_deref()
            .and_then(|line| last_prompt_by(line_of, work, line, round.run, number));
        let Some(ended) = ended else {
            continue;
        };
        out.push(Sample {
            at: ended.at,
            ended: work.time_of(ended.at),
            cell: now(&started.cell),
            line,
            measures: measures.clone(),
            spent: *spent,
            model,
            ms,
            before,
        });
    }
    out
}

#[cfg(test)]
thread_local! {
    /// How many entries the tallies read on this thread ([`Tally::catch_up`]): of the starts, the rounds, the returns,
    /// the tries and the pings as they catch up, of the measures and the tries of a round as it is worked out, and of
    /// the contexts of a session looked at for the prompt before a round. What a test of what one more round costs reads.
    pub(crate) static TALLY_READ: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// Counts entries a tally read ([`TALLY_READ`]).
#[cfg(test)]
fn count_read(entries: usize) {
    TALLY_READ.with(|read| read.set(read.get() + entries));
}

/// Counts nothing outside the tests.
#[cfg(not(test))]
fn count_read(_: usize) {}

#[cfg(test)]
thread_local! {
    /// How many samples, act rounds and rows of runs of the works' tallies a flow's history kept in order read on this
    /// thread ([`InOrder`]). What a test of what a line read after one more round costs reads.
    pub(crate) static IN_ORDER_READ: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// Counts what a flow's history kept in order read ([`IN_ORDER_READ`]).
#[cfg(test)]
fn count_in_order(read: usize) {
    IN_ORDER_READ.with(|count| count.set(count.get() + read));
}

/// Counts nothing outside the tests.
#[cfg(not(test))]
fn count_in_order(_: usize) {}

/// Which tally of this process a tally is: a number no other tally was given, a tally made, or started over, taking a
/// new one, and a copy keeping its own. A tally's samples, act rounds and rows of runs are only added to while it keeps
/// its number, so whoever keeps what it read of them knows by the number where the tally started over, taking back what
/// it gave ([`InOrder`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TallyId(u64);

impl Default for TallyId {
    /// The next number, one never given before in this process.
    fn default() -> Self {
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
        TallyId(NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed))
    }
}

/// How far a list was read: how many of its entries, and the place of the last of them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ListRead {
    pub len: usize,
    last: Option<decide::Seq>,
}

impl ListRead {
    /// The list read to its end as it is now: its length, and its last entry.
    pub fn of<T>(list: &decide::List<T>, at: impl Fn(&T) -> decide::Seq) -> ListRead {
        ListRead {
            len: list.len(),
            last: list.last().map(at),
        }
    }

    /// Whether the list goes on from where it was read: it is no shorter, and its entry at the last position read is
    /// still at the same place. An entry changed before that position, keeping its place, is not seen here.
    pub fn goes_on<T>(&self, list: &decide::List<T>, at: impl Fn(&T) -> decide::Seq) -> bool {
        match self.len.checked_sub(1) {
            None => true,
            Some(last) => list.get(last).map(at) == self.last,
        }
    }
}

/// How far each list a tally reads was read.
#[derive(Clone, Debug, Default)]
struct ListsRead {
    moments: ListRead,
    started: ListRead,
    rounds: ListRead,
    returned: ListRead,
    ran: ListRead,
    said_sessions: ListRead,
    measured: ListRead,
    sessions: ListRead,
    pinged: ListRead,
    forked: ListRead,
    halted: ListRead,
    finished: ListRead,
    let_go: ListRead,
    exchange_releases: ListRead,
    done: ListRead,
    held: ListRead,
    pauses: ListRead,
    owner_wait_withdrawals: ListRead,
    abandoned: ListRead,
    filled: ListRead,
    written: ListRead,
    cancels: ListRead,
    outside_merges: ListRead,
    reopens: ListRead,
}

/// What the rounds of a line's session of one number worked out so far, and its pings read so far, say of the context
/// the session held: what a later round of the session reads of the context it held before it ([`last_prompt_by`]).
/// Each list is kept in the order of its places, whatever order the work's lists hold them in, so that a search by
/// halving finds what came before a place.
#[derive(Clone, Debug, Default)]
struct SessionContexts {
    /// Where the earliest of its rounds that put its message into the session began ([`work::sessions::wrote_into`]):
    /// a round that began after it does not begin the session.
    first_writer: Option<decide::Seq>,
    /// Of its rounds that told the context they ended with: where each came back, that context, and where it began, in
    /// the order of where they came back and then of the context.
    rounds: Vec<(decide::Seq, u64, decide::Seq)>,
    /// Of its pings that told the context they ended with: where each was recorded, and that context, in that order.
    pings: Vec<(decide::Seq, u64)>,
    /// What it was begun on ([`Tally::began_on`]): of its rounds that have a try, the earliest in the list of rounds, by
    /// its position there, with the position of its first try in the list of tries.
    began_on: Option<(usize, usize)>,
    /// Of its rounds that put their message into it: where each came back, where it began, its run and its number, in
    /// the order of where they came back ([`Tally::last_call`]).
    writers: Vec<(decide::Seq, decide::Seq, RunId, usize)>,
    /// Where each of its pings that did not fail was recorded, in order: a call of the session's, as a round's is.
    called: Vec<decide::Seq>,
    /// Of its rounds that called the model, as their spend says, a round whose cost is not known among them: where each
    /// came back, its run and its number, in the order of where they came back ([`Tally::last_called`]).
    callers: Vec<(decide::Seq, RunId, usize)>,
}

/// How long a day is, in milliseconds: the stretch the 24-hour spend of a work is read over ([`Tally::lately`]).
pub const DAY_MS: u64 = 86_400_000;

/// How many of a work's own past days what it usually spends in a day is judged from, the latest first: four weeks, so
/// that the reading stays bounded however long the work lives, holds four of each weekday, and leaves nine days over the
/// [`HISTORY_SAMPLES`] a line needs.
pub const PAST_DAYS: u64 = 28;

/// What a call of a work cost, with when it ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Spend {
    /// When it ended, in milliseconds since 1970.
    ended: u64,
    usd_micros: u64,
    /// Whether some of its cost is not known.
    unpriced: bool,
}

/// A run of a work the walk abandoned because the run guard stopped its round twice, with no round coming back between
/// ([`decide::Abandoned::guarded`]): when, the run, and its last round, the second the guard stopped.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Guarded {
    /// When it was abandoned, in milliseconds since 1970.
    pub at: u64,
    pub run: RunId,
    pub round: usize,
}

/// How many of the work's runs [`LATELY_GUARDED`] gives, the latest first: what the root card's mark says of each.
pub const LATELY_GUARDED: usize = 3;

/// What a work spent over the last 24 hours, against what it usually spends in 24 hours ([`Tally::lately`]).
#[derive(Clone, Debug, PartialEq)]
pub struct Lately {
    /// In millionths of a dollar.
    pub usd_micros: u64,
    /// Whether some of it is not known: it cost more, by an amount not known.
    pub unpriced: bool,
    /// The line of what it spent over each of its own past days; none where too few days give one, where they give
    /// none above nothing, or where nothing judges it.
    pub line: Option<Line>,
    /// How many of its own past days it was judged from: whole days since it was added, at most [`PAST_DAYS`].
    pub days: usize,
    /// How many past days a line needs, as the policy says; none where no policy judges it.
    pub least: Option<usize>,
    /// The next time at which what this says may change with nothing recorded: a spend or a run abandoned for the guard
    /// leaves the last 24 hours or one of the past days, or one more past day becomes whole. None where nothing of it
    /// will change so.
    pub until: Option<work::Time>,
    /// How many of its runs were abandoned for the guard over the last 24 hours ([`Guarded`]).
    pub guarded: usize,
    /// The latest of them, at most [`LATELY_GUARDED`], the latest first.
    pub latest_guarded: Vec<Guarded>,
}

impl Lately {
    /// Whether it is far above what the work usually spends in 24 hours: past the line of its own past days.
    pub fn past(&self) -> bool {
        self.line.is_some_and(|line| self.usd_micros as f64 > line.value)
    }
}

/// The source outside the work each block is written by, as the version a work is on has it; and the line of a cell at
/// a place, as the version the work was on there has it: what a tally reads the work's rounds, its item's record and
/// its usage by ([`Tally::catch_up`]).
pub type OfVersion<'a> = (
    &'a dyn Fn(&decide::BlockId) -> Option<String>,
    &'a dyn Fn(&CellId, decide::Seq) -> RoundLine,
);

/// The line of a cell at any place, as `line_of` gives it, an engine's act where it gives none: what a work that was on
/// one version only gives the tally.
pub fn line_now<'a>(line_of: &'a dyn Fn(&CellId) -> Option<String>) -> impl Fn(&CellId, decide::Seq) -> RoundLine + 'a {
    move |cell, _| RoundLine::of(line_of(cell))
}

/// What a round of a work ran on as its usage tells rounds apart: the level, model and effort its last try recorded.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Tried {
    pub level: String,
    pub model: String,
    pub effort: Option<String>,
}

/// Where a round stands among a work's rounds as its usage orders them: when it began, in milliseconds, its run's
/// position among the starts, and its number in the run.
pub type RoundKey = (u64, usize, usize);

/// What a work's usage keeps of one of its cells: where its first round stands, how many of its rounds began, how many
/// of those that came back recorded a try, and what those that came back with a spend took, and how long.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UsedCell {
    pub first: RoundKey,
    pub rounds: usize,
    pub tried: usize,
    pub took: TookInAll,
    pub ms: u64,
}

/// What a work's usage keeps of the rounds of one cell that ran on one thing ([`Tried`], none where no try was
/// recorded) and came back with a spend: where the first of them stands, what they took, and how long.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UsedRan {
    pub first: RoundKey,
    pub took: TookInAll,
    pub ms: u64,
}

/// What a work's usage keeps of one tool: where its first call stands among the calls, by its run's position among the
/// starts and its own among the run's calls; how many calls were made; and how long those that had their result took.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UsedTool {
    pub first: (usize, usize),
    pub calls: usize,
    pub ms: u64,
}

/// What a work's usage keeps of one session of a line: where its first round stands, why it began (none for the line's
/// first, and where the records do not say), what its rounds that came back with a spend took and how long, the context
/// the latest of them that told one ended with, and their compactions.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UsedSession {
    pub line: String,
    pub number: u32,
    pub first: RoundKey,
    pub why: Option<Why>,
    pub took: TookInAll,
    pub ms: u64,
    pub context: Option<u64>,
    pub compactions: u64,
}

/// What a work used, kept as its rounds begin and come back and its calls are made and have their result, so that its
/// usage is read without reading every run ([`Tally::used`]): how many rounds began, the compactions of those that came
/// back and the latest end, each cell's rounds, the rounds of each cell by what they ran on, each tool's calls, the
/// calls that had their result by when, and each session in the order its first round began. A round's session is its
/// line on the version the work was on as it began. What the rounds and calls under way have taken so far is the
/// reader's to add ([`Ran`]).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Used {
    pub rounds: usize,
    /// When the earliest round began, none before one did.
    pub first_began: Option<u64>,
    pub compactions: u64,
    /// The latest end of a round that came back, none before one did; a round that came back before it began ends as
    /// it began.
    pub latest_end: Option<u64>,
    pub cells: BTreeMap<CellId, UsedCell>,
    pub ran: BTreeMap<(CellId, Option<Tried>), UsedRan>,
    pub tools: BTreeMap<String, UsedTool>,
    /// How long the calls that had their result took in all, and each of them by its result's time and when it was made,
    /// in the order of those results: what a reading of the work's time cuts at its end.
    pub calls_ms: u64,
    pub calls: Vec<(u64, u64)>,
    /// In the order their first rounds began.
    pub sessions: Vec<UsedSession>,
}

impl Used {
    /// The position among the sessions of the line's session of this number, found by halving its first round's place
    /// (`first`).
    fn session(&mut self, first: RoundKey) -> Option<&mut UsedSession> {
        let found = self.sessions.binary_search_by_key(&first, |session| session.first);
        // default: no session's first round stands there, and there is none to give, as the doc says.
        let at = found.ok()?;
        self.sessions.get_mut(at)
    }
}

/// What the rounds of one work come to, as far as its records were read ([`Tally::catch_up`]): its rounds that are
/// history ([`Sample`]), its rounds that came back of an act ([`ActRound`]), what it spent in all and how long its rounds
/// took in all ([`totals`]), and whether a cost of it is not known. A round is worked out once, when both its beginning
/// and its return have been read: the engine records the round's spend and what came back of it with its return, and its
/// tries and measures while it is under way, so nothing later changes what it comes to. So one more round reads one
/// more round, whatever the work's history.
///
/// What a later entry could change of a round worked out starts the tally over, from the first entry, which gives what
/// the reading of the whole gives: another version of the flow the work is on or another reading of its records, a list
/// that no longer goes on from its last entry read, an entry placed at or before one read before, and a round that came
/// back after a round that began after it and was worked out before. None of them happens to the records the engine
/// writes, whose entries each take the next place, of which one round is under way at a time.
///
/// Two changes it does not see: an entry changed before the last one read of its list, keeping its place, and a spend,
/// measures or what came back of a round changed after the round was worked out. No path of the engine makes either:
/// it only adds entries; a reading renames entries before a place, and comes with another count of readings; and what
/// the driver drops from memory is the text of results ([`work::Work::given_for_good`]), which the tally does not read.
#[derive(Clone, Debug, Default)]
pub struct Tally {
    /// Which tally it is ([`TallyId`]): a tally made, and one started over, takes a new one.
    id: TallyId,
    /// What it was read by: the version of its flow the work was on, none where none was kept, and how many readings
    /// the work's records were read through.
    by: Option<(Option<String>, usize)>,
    /// Whether the records already read also went into the fork index.
    indexes_forks: bool,
    /// How far each list was read.
    read: ListsRead,
    /// The latest place of the entries read.
    latest: Option<decide::Seq>,
    /// The cell of each run, by its first start.
    cells: BTreeMap<RunId, CellId>,
    /// Where each round of each run began, in order, with the round's position in the list of rounds.
    began: BTreeMap<RunId, Vec<(usize, decide::Seq)>>,
    /// The line each round ran in, by its run and number: its cell's, as the version the work was on as the round began
    /// puts it (principle the-past-as-it-ran). None for a round of a run that never started.
    lines: BTreeMap<(RunId, usize), RoundLine>,
    /// The first round, by its run and number, whose line the version the work was on cannot say ([`RoundLine::Unreadable`]).
    first_unreadable: Option<(RunId, usize)>,
    /// Where each round of each run came back, in order.
    returns: BTreeMap<RunId, Vec<decide::Seq>>,
    /// The position of the latest try of each round, by its run and number, in the list of tries.
    tries: BTreeMap<(RunId, usize), usize>,
    /// The position of the first try of each round, by its run and number, in the list of tries.
    first_tries: BTreeMap<(RunId, usize), usize>,
    forks: forks::Forks,
    /// The position of the latest measures of each round, by its run and number, in the list of measures.
    measures: BTreeMap<(RunId, usize), usize>,
    /// Of each line, its latest round that came back, in the order of the list of returns: its run and where it came
    /// back.
    last_returns: BTreeMap<String, (RunId, decide::Seq)>,
    /// Of each line, its rounds that failed so that the line begins a new session at once, stopped by the run guard or
    /// too long for the model, after which no session of it with an id of its own began: by run and number, with where
    /// each began and the reason of the session ([`Tally::tried_anew`]).
    anew: BTreeMap<String, Vec<(RunId, usize, decide::Seq, Why)>>,
    /// The places of each line's sessions with an id of their own, in the order of their places.
    own: BTreeMap<String, Vec<decide::Seq>>,
    /// What each line's session of each number held, as its rounds and pings told it.
    contexts: BTreeMap<(String, u32), SessionContexts>,
    /// The position in the list of rounds of the latest round worked out.
    worked: Option<usize>,
    samples: Vec<Sample>,
    act_rounds: Vec<ActRound>,
    /// The rows of runs that each asked for calls and dealt with nothing, ended so far, in the order of their ends.
    streaks: Vec<Streaked>,
    /// What the work spent in all, in millionths of a dollar.
    spent: u64,
    /// How long its rounds took in all, in milliseconds.
    ms: u64,
    /// What each of its rounds that came back, keep-warm pings and forks cost, with when it ended and whether some of
    /// its cost is not known, in the order of those times: what it spent in a stretch of time is read from here
    /// ([`Tally::lately`]).
    spends: Vec<Spend>,
    /// Its runs the walk abandoned because the run guard stopped their round twice ([`decide::Abandoned::guarded`]),
    /// with when, in the order of those times: what the project's root card says of the last 24 hours is read from here
    /// ([`Tally::lately`]).
    guarded: Vec<Guarded>,
    /// What its rounds that came back took in all, its keep-warm pings and its forks apart: what the work's summary
    /// gives of what it spent, read here rather than from every round.
    took: InAll,
    /// Of the entries the work's page could not read its runs by, as each entry arrives ([`Tally::check`]), and the
    /// records of what a call took that break the rule tokens are split by ([`TookInAll::of`]), the first the page meets
    /// in the order it reads them ([`FaultAt`]), in its words: what the work's summary is refused with, so that the
    /// summary and the page say alike, and name alike, what keeps the work from being read.
    fault: Option<(FaultAt, String)>,
    /// How many of its rounds that began were given what the round before handed in, sent back.
    sent_back: usize,
    /// Each cell's runs that finished: how many, and the latest of them, by the cell as each run started.
    finished: BTreeMap<CellId, Finished>,
    /// The runs whose finish was read, each counted once. It grows by one for each run of the work's life, as the
    /// records do: the driver's holding of only a recent part of a work's records is to bound it with them.
    finished_runs: BTreeSet<RunId>,
    /// What ran and what held the work, kept so that a stretch of its time is read from its start ([`Ran`]).
    ran: Ran,
    /// Where each run's entries are in the records' lists, so that a part of the work's history reads its own runs'
    /// entries alone ([`Detail`]).
    detail: Detail,
    /// The places of the work's reopens, in their order, which say of a pause one place after one that it is the
    /// reopen's and no entry of the item's record ([`Detail::record`]).
    reopened: Vec<decide::Seq>,
    /// What the work used, kept as its rounds and calls come ([`Used`]).
    used: Used,
    /// The first round of each line's session read, by the line and the number: what a round that comes back adds what it
    /// took to, as its session's row is made where it begins.
    session_first: BTreeMap<(String, u32), RoundKey>,
}

/// Where each run's entries are in the lists of a work's records, kept as they grow, so that a reading of some of its
/// runs in detail, a part of its history or one run, reads their entries alone and none of the other runs': each run's
/// first start, and its calls, by their positions in their lists; each call's first result, and each run's first finish
/// and first abandonment, by their positions; each round's tries, and each try's fills, by their positions; the first try
/// each call's result was filled into; each line's rounds, where each began and its run, in the order of their places,
/// each as the version the work was on as the round began puts its cell's line; and each line's new sessions in the
/// order of their places. And
/// where the writes of a person and those from outside the work are, so that a part of the history reads the writes that
/// can be its steps alone, and none of those from outside that cannot. Each map grows by an entry for each run, call, try,
/// session or write of the work's life, as the records do: the driver's holding of only a recent part of a work's records
/// is to bound them with them. And the entries of the work's item's record that the work holds, and the pauses the
/// engine made, each by its time, so that a page of the record reads its own entries alone.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Detail {
    /// Each run's first start, by its position in the list of starts.
    pub started: BTreeMap<RunId, usize>,
    pub calls: BTreeMap<RunId, Vec<usize>>,
    pub done: BTreeMap<decide::HaltId, usize>,
    pub finished: BTreeMap<RunId, usize>,
    pub abandoned: BTreeMap<RunId, usize>,
    pub tries: BTreeMap<(RunId, usize), Vec<usize>>,
    pub fills: BTreeMap<(RunId, usize, usize), Vec<usize>>,
    pub sent: BTreeMap<decide::HaltId, (RunId, usize, usize)>,
    pub line_rounds: BTreeMap<String, Vec<(decide::Seq, RunId)>>,
    /// Each line's new sessions, where each was recorded and its position in the list of sessions, in the order of
    /// their places, whatever order the list holds them in.
    pub line_sessions: BTreeMap<String, Vec<(decide::Seq, usize)>>,
    /// The writes a person made, where each was recorded and its position in the list of writes, in the order of their
    /// places, whatever order the list holds them in: each is a step of the work's history.
    pub people: Vec<(decide::Seq, usize)>,
    /// Each block's writes from outside the work, kept as [`Detail::people`] keeps a person's: those of a block the owner's
    /// words or the answers to questions come from are steps, and the others, most of the writes of a work that never
    /// ends, are none.
    pub outside: BTreeMap<decide::BlockId, Vec<(decide::Seq, usize)>>,
    /// The runs that did something, each by the place of its latest doing, in the order of those places: a doing is a
    /// call of the tool [`crate::batch::ACT`], and a finish that wrote a version holding something. What the page shows
    /// of what a work did reads it a page at a time ([`Detail::did`]). It grows by an entry for each run that did
    /// something, for the work's life, as the records do.
    pub did: Vec<(decide::Seq, RunId)>,
    /// The place of each run's latest doing, of the runs [`Detail::did`] holds; it grows with it.
    pub did_at: BTreeMap<RunId, decide::Seq>,
    /// The place of the latest change of what a run did: a doing, or the finish or abandonment of a run that did
    /// something; none before a run did anything. The page reads what a work did again where it moves.
    pub did_changed: Option<decide::Seq>,
    /// The entries of the work's item's record that the work holds ([`ByAPerson`]), each by its time, in milliseconds
    /// since 1970, its place and what it is, in that order, whatever order the lists hold them in: a page of the
    /// record finds a time among them by halving. It grows by an entry for each, for the work's life, as the records
    /// do.
    pub record: Vec<(u64, decide::Seq, ByAPerson)>,
    /// The place of the first entry of the item's record whose time the records do not keep, which the record is then
    /// refused by, as the page's reading of the runs refuses an entry with no time; none while every entry has one.
    pub record_fault: Option<decide::Seq>,
    /// The pauses the engine made, each by its time, its place and its position in the list of pauses, in that order:
    /// what the architect's view of an item gives beside its record, the engine's own pauses being no person's. A pause
    /// whose time the records do not keep was kept before times were, and is none of them.
    pub engine_pauses: Vec<(u64, decide::Seq, usize)>,
    /// The places of each cell's starts, in the order of their places, whatever order the list holds them in: when the
    /// run of a cell before a part of the work's history began is read from here by halving, as a row of the part names
    /// what was written since. It grows by an entry for each start, for the work's life, as the records do.
    pub cell_starts: BTreeMap<CellId, Vec<decide::Seq>>,
    /// Of each block with a version that holds something, the one cell whose runs wrote every such version, by the one
    /// rule of who wrote a version (an ask written into a cell's questions is the asking run's), none where two cells
    /// did or one is no run's: whom a section of the card is, read without passing over the block's versions
    /// ([`Detail::writer`]).
    pub writers: BTreeMap<decide::BlockId, Option<CellId>>,
}

/// An entry of an item's record that its work holds, by its position in its list of the work's records: a write a
/// person made, or one from outside the work that the one rule of who wrote a version says a person's
/// ([`engine::asked::outside_author`]), as the owner's words and the answers are; a pause a person made, but
/// the one a reopen makes in the moment of it, which is the reopen's, and a letting on, which only a person makes; a
/// cell let go on past its limit; a cancel; an end as merged outside the engine; and a reopen. What the engine or the
/// outside did to the work is the work's history's, and no entry of the record. Of entries at one place, they are in
/// the order these kinds are given in, then of their positions.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ByAPerson {
    Wrote(usize),
    Pause(usize),
    OwnerWaitWithdrawal(usize),
    LetGo(usize),
    ReleaseExchange(usize),
    Cancel(usize),
    MergedOutside(usize),
    Reopen(usize),
    Session(usize),
}

impl Detail {
    /// The one cell whose runs wrote every version of the block that holds something; none where two cells did, a person
    /// or the outside wrote one, or none holds anything.
    pub fn writer(&self, block: &decide::BlockId) -> Option<&CellId> {
        self.writers.get(block).and_then(Option::as_ref)
    }

    /// Takes in a version of the block that holds something, written by a run of `cell`, or by a person or the outside
    /// where `cell` is none ([`Detail::writers`]).
    fn take_writer(&mut self, block: &decide::BlockId, cell: Option<&CellId>) {
        match self.writers.get_mut(block) {
            None => {
                self.writers.insert(block.clone(), cell.cloned());
            }
            Some(was) if was.as_ref() != cell => *was = None,
            Some(_) => {}
        }
    }

    /// Takes in the doings and the ends of runs a catch-up of the records read, in the order of their places, so that
    /// a catch-up of many entries at once, as when the driver holds a work anew, orders the runs as one entry at a time
    /// does: a run that did something again is taken out of [`Detail::did`] at its earlier place and stands at the end.
    /// Taking it out moves only the entries after it, the runs that did something during its own life.
    fn take_doings(&mut self, mut doings: Vec<(decide::Seq, RunId)>, ends: &[(decide::Seq, RunId)]) {
        doings.sort_unstable();
        for (at, run) in doings {
            let was = self.did_at.insert(run, at);
            // default: a run the list holds stands at the place it was held at, and a run new to it has none to leave.
            if let Some(i) = was.and_then(|was| self.did.binary_search(&(was, run)).ok()) {
                self.did.remove(i);
            }
            let i = self.did.partition_point(|entry| *entry <= (at, run));
            self.did.insert(i, (at, run));
            self.did_changed = self.did_changed.max(Some(at));
        }
        for (at, run) in ends {
            if self.did_at.contains_key(run) {
                self.did_changed = self.did_changed.max(Some(*at));
            }
        }
    }

    /// Takes in the entries of the item's record and the engine's pauses a catch-up of the records read, each by its
    /// place, its time as the work's moments say it, and what it is: sorted first, then each put after those at or
    /// before it by halving, so that a catch-up of many entries at once orders them as one entry at a time does, and
    /// entries that come in the order of their times are each put at the end. An entry of the record with no time is
    /// kept as the record's fault, the first by its place.
    fn take_record(&mut self, work: &Work, record: Vec<(decide::Seq, ByAPerson)>, engine: Vec<(decide::Seq, usize)>) {
        let mut timed = Vec::with_capacity(record.len());
        for (at, by) in record {
            match work.time_of(at) {
                Some(time) => timed.push((time.0, at, by)),
                // default: with no fault kept, this one is the first; else the earlier of the two by place is.
                None => self.record_fault = Some(self.record_fault.map_or(at, |was| was.min(at))),
            }
        }
        keep_all_in_order(&mut self.record, timed);
        let engine = (engine.into_iter()).filter_map(|(at, i)| work.time_of(at).map(|time| (time.0, at, i)));
        keep_all_in_order(&mut self.engine_pauses, engine.collect());
    }
}

/// Puts each entry among those kept in order after those at or before it, the new entries sorted first, by halving:
/// entries that come after those kept, as they do where the clock went on, are each put at the end.
fn keep_all_in_order<T: Ord>(kept: &mut Vec<T>, mut new: Vec<T>) {
    new.sort_unstable();
    for entry in new {
        let i = kept.partition_point(|was| *was <= entry);
        kept.insert(i, entry);
    }
}

/// Whether the pause is an entry of the item's record ([`ByAPerson::Pause`]): a letting on, or a pause a person made but
/// the one a reopen makes in the moment of it, one place after the reopen; `reopened` says whether a reopen stands at a
/// place.
fn pause_by_a_person(pause: &decide::Pause, reopened: &dyn Fn(decide::Seq) -> bool) -> bool {
    let reopening = (pause.at.0.checked_sub(1)).is_some_and(|before| reopened(decide::Seq(before)));
    !pause.paused || (pause.by == decide::Pauser::Person && !reopening)
}

/// The cell of the run whose version a write of the work's records is, by the one rule of who wrote a version from
/// outside ([`engine::asked::outside_author`]), each block's source as `from` gives it: of a cell's questions, the cell
/// of the run that asked, found by halving; none of a person's write, the owner's answer, the engine's own question or
/// any other write from outside, which are no cell's. `cell_of` gives the cell of a run, as its first start read says.
fn asking_cell<'c>(
    work: &Work,
    written: &decide::Written,
    from: &dyn Fn(&decide::BlockId) -> Option<String>,
    cell_of: &dyn Fn(RunId) -> Option<&'c CellId>,
) -> Option<CellId> {
    match written.by {
        decide::Outsider::Person => None,
        decide::Outsider::Outside => {
            let source = from(&written.block);
            match engine::asked::outside_author(source.as_deref(), &work.records, written.at) {
                engine::asked::Author::Run(run) => cell_of(run).cloned(),
                engine::asked::Author::Person | engine::asked::Author::Nobody => None,
            }
        }
    }
}

/// Whether a write of the work's records is a person's, an entry of the item's record ([`ByAPerson::Wrote`]): every
/// write a person made, and one from outside the work that the one rule of who wrote a version says a person's, each
/// block's source as `from` gives it.
fn written_by_a_person(
    work: &Work,
    written: &decide::Written,
    from: &dyn Fn(&decide::BlockId) -> Option<String>,
) -> bool {
    match written.by {
        decide::Outsider::Person => true,
        decide::Outsider::Outside => {
            let source = from(&written.block);
            engine::asked::outside_author(source.as_deref(), &work.records, written.at) == engine::asked::Author::Person
        }
    }
}

/// The doings among these calls and finishes: each call of the tool [`crate::batch::ACT`], and each finish that wrote a
/// version holding something, by its place and its run.
fn doings_of(work: &Work, halted: &[decide::Halted], finished: &[decide::Finished]) -> Vec<(decide::Seq, RunId)> {
    let acts = (halted.iter())
        .filter(|h| {
            matches!(
                work.halts.get(&h.halt),
                Some(work::Halt::Asked(work::Ask::Tool { name, .. })) if name == crate::batch::ACT
            )
        })
        .map(|h| (h.at, h.run));
    let writes = (finished.iter())
        .filter(|f| f.writes.iter().any(|write| !write.empty))
        .map(|f| (f.at, f.run));
    acts.chain(writes).collect()
}

/// Where a fault of a work's records stands in the order the work's page reads its runs, which refuses the work with the
/// first it meets: the runs in the order of their names, which is the order the engine starts them in and the page reads
/// them in; of each run, its rounds in their order, each its beginning, its end, what it was given and what it took;
/// then its calls by their places, each held, made and done; its end; its start; the causes it started for; and the
/// versions it started from; and after every run, the calls beside the rounds by their places.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum FaultAt {
    /// Of a run: the part of it, the round's number, the call's place or the cause's or the version's position within
    /// the part, and the step within that.
    Run(RunId, RunPart, u64, u64),
    /// Of a keep-warm ping or a fork, at its place.
    Beside(decide::Seq),
}

/// A part of a run, in the order the work's page reads a run's parts in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum RunPart {
    Round,
    Call,
    End,
    Start,
    Cause,
    Basis,
}

/// What a work's records give of what ran and what the engine held back for the host, kept in the terms a reading of a
/// stretch of its time finds by halving: the rounds under way, each call's run and place and the first place it had its
/// result, the calls with no result yet, the holds of each call, the rounds of acts the host kept from running whose
/// run has begun no round since, and whether the work's moments keep the order of their times and its pauses the order
/// of their places (crate `time`, `Waits::since`).
#[derive(Clone, Debug, Default)]
pub(crate) struct Ran {
    pub(crate) open_rounds: BTreeSet<(RunId, usize)>,
    /// Each call's run and place. With `done` and `holds`, it grows by an entry for each call of the work's life, as the
    /// records do: the driver's holding of only a recent part of a work's records is to bound the three with them.
    pub(crate) made: BTreeMap<decide::HaltId, (RunId, decide::Seq)>,
    pub(crate) done: BTreeMap<decide::HaltId, decide::Seq>,
    pub(crate) open_calls: BTreeSet<decide::HaltId>,
    pub(crate) holds: BTreeMap<decide::HaltId, Vec<(decide::HaltId, decide::records::Obstacle)>>,
    pub(crate) held_waiting: BTreeSet<(RunId, usize)>,
    /// The place of the work's first letting on: where its span begins, if before its first round.
    pub(crate) first_let_on: Option<decide::Seq>,
    /// The time of the latest moment read, and whether every moment read came at or after the one before it.
    last_moment: Option<work::Time>,
    moments_unordered: bool,
    /// How many distinct times the moments read came at, up to and including each, in their order: what a reading of
    /// the stretches of a work's waits finds a time by its position with, by halving (`time::distinct_times`).
    pub(crate) distinct: Vec<u32>,
    /// The place of the latest pause read, and whether every pause read came after the one before it.
    last_pause: Option<decide::Seq>,
    pauses_unordered: bool,
}

impl Ran {
    /// Whether the work's moments keep the order of their times, and its pauses the order of their places: what a
    /// reading by halving needs of them.
    pub(crate) fn ordered(&self) -> bool {
        !self.moments_unordered && !self.pauses_unordered
    }
}

/// What a work's rounds that came back, its keep-warm pings and its forks took in all, each apart.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct InAll {
    pub rounds: TookInAll,
    pub pinged: TookInAll,
    pub forked: TookInAll,
}

/// A cell's runs that finished: how many, and the latest of them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Finished {
    pub count: usize,
    pub latest: RunId,
}

/// What calls took in all, in the terms the pages give it: the cost, how many of the calls had a cost not all known,
/// the tokens sent fresh, written to the cache, sent and not told apart, read from the cache, and that came back, and how
/// many calls.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TookInAll {
    pub usd_micros: u64,
    pub unpriced: usize,
    pub fresh_tokens: u64,
    pub cache_written_tokens: u64,
    pub unsplit_tokens: u64,
    pub cached_tokens: u64,
    pub output_tokens: u64,
    pub calls: usize,
}

impl TookInAll {
    /// What one call took as its record says it. The tokens sent and not read from the cache are split into those sent
    /// fresh and those written to it, where the record tells them apart, else counted as not told apart; a record that
    /// says it wrote more tokens to the cache than it sent and did not read from it is broken, and says why.
    pub fn of(took: &work::Took) -> Result<TookInAll, String> {
        let (fresh_tokens, cache_written_tokens, unsplit_tokens) = match took.cache_written_tokens {
            Some(written) => match took.uncached_tokens.checked_sub(written) {
                Some(fresh) => (fresh, written, 0),
                None => {
                    return Err(format!(
                        "a record says {written} tokens were written to the cache of the {} sent and not read from it",
                        took.uncached_tokens
                    ));
                }
            },
            None => (0, 0, took.uncached_tokens),
        };
        Ok(TookInAll {
            usd_micros: took.usd_micros,
            unpriced: usize::from(took.unpriced),
            fresh_tokens,
            cache_written_tokens,
            unsplit_tokens,
            cached_tokens: took.cached_tokens,
            output_tokens: took.output_tokens,
            calls: 1,
        })
    }

    /// These and those together.
    pub fn with(self, other: TookInAll) -> TookInAll {
        TookInAll {
            usd_micros: self.usd_micros + other.usd_micros,
            unpriced: self.unpriced + other.unpriced,
            fresh_tokens: self.fresh_tokens + other.fresh_tokens,
            cache_written_tokens: self.cache_written_tokens + other.cache_written_tokens,
            unsplit_tokens: self.unsplit_tokens + other.unsplit_tokens,
            cached_tokens: self.cached_tokens + other.cached_tokens,
            output_tokens: self.output_tokens + other.output_tokens,
            calls: self.calls + other.calls,
        }
    }

    /// These and what one more call took, as its record says it; where the record breaks the rule, these alone, and
    /// why.
    fn and(self, took: &work::Took) -> (TookInAll, Option<String>) {
        match TookInAll::of(took) {
            Ok(one) => (self.with(one), None),
            Err(why) => (self, Some(why)),
        }
    }
}

impl Tally {
    /// Reads the entries the work added since the tally was last caught up, and works out each round that has both
    /// begun and come back since: `by` is the version of its flow the work is on, none where none was kept, and how many
    /// readings its records were read through; the line of each round's cell is as `line_was` tells it at the place the
    /// round began, of the version the work was on there, and the source each block is written from outside the work by
    /// as `from` tells it, of the version the work is on; its cell as `now` reads it on the flow installed, and its
    /// model by the name `model_of` gives it. What a later entry could
    /// change of what it worked out starts it over ([`Tally`]).
    pub fn catch_up(
        &mut self,
        by: (Option<&str>, usize),
        work: &Work,
        of_version: OfVersion<'_>,
        now: &dyn Fn(&CellId) -> Option<CellId>,
        model_of: ModelOf<'_>,
    ) {
        self.catch_up_on(by, work, of_version, false, now, model_of);
    }

    /// Also keeps the historical session records a fork reads. Starts over when
    /// the caller switches whether it needs that index.
    pub(crate) fn catch_up_on(
        &mut self,
        by: (Option<&str>, usize),
        work: &Work,
        of_version: OfVersion<'_>,
        indexes_forks: bool,
        now: &dyn Fn(&CellId) -> Option<CellId>,
        model_of: ModelOf<'_>,
    ) {
        self.catch_up_with_fork_starts(by, work, of_version, (indexes_forks, &mut []), now, model_of);
    }

    pub(crate) fn catch_up_with_fork_starts(
        &mut self,
        by: (Option<&str>, usize),
        work: &Work,
        of_version: OfVersion<'_>,
        (indexes_forks, snapshots): (bool, &mut [ForkRecovery]),
        now: &dyn Fn(&CellId) -> Option<CellId>,
        model_of: ModelOf<'_>,
    ) {
        let by = (by.0.map(str::to_string), by.1);
        if self.by.as_ref() != Some(&by) || self.indexes_forks != indexes_forks || !self.goes_on(work) {
            *self = Tally::default();
        }
        if !self.read(work, of_version, (indexes_forks, snapshots), now, model_of) {
            *self = Tally::default();
            let anew = self.read(work, of_version, (indexes_forks, snapshots), now, model_of);
            debug_assert!(
                anew,
                "a tally read from the first entry has nothing read before to be out of order with"
            );
        }
        self.by = Some(by);
        self.indexes_forks = indexes_forks;
    }

    /// The tally of a work on the installed flow, read whole: each round's line and cell, and each block's source, as
    /// the flow has them, its model by the name its try recorded. For whoever reads one work beside the driver, which
    /// keeps a tally of each work it holds and catches it up.
    pub fn of_installed(flow: &Compiled, work: &Work) -> Tally {
        let line_of = |cell: &CellId| (flow.cells.iter()).find(|c| c.id == *cell).and_then(|c| c.line.clone());
        let from = |block: &decide::BlockId| (flow.blocks.get(block)).and_then(|b| b.writers.outside.clone());
        let mut tally = Tally::default();
        let as_recorded = |_: &str, model: &str| model.to_string();
        tally.catch_up(
            (None, work.readings.len()),
            work,
            (&from, &line_now(&line_of)),
            &|cell: &CellId| Some(cell.clone()),
            &as_recorded,
        );
        tally
    }

    /// Reads one snapshot on its outline, where the caller does not already hold a tally.
    pub fn of_outline(outline: &flow::Outline, work: &Work, model_of: ModelOf<'_>) -> Tally {
        let mut tally = Self::default();
        tally.catch_up_outline(outline, work, model_of);
        tally
    }

    /// Catches up a tally for a work read on the same outline throughout, including its fork index.
    pub fn catch_up_outline(&mut self, outline: &flow::Outline, work: &Work, model_of: ModelOf<'_>) {
        let line_was = |cell: &CellId, _: decide::Seq| match outline.cell(cell) {
            Some(placed) => RoundLine::in_outline(placed, outline),
            None => RoundLine::Unreadable,
        };
        let from = |block: &decide::BlockId| outline.from.get(block).cloned();
        self.catch_up_on(
            (None, work.readings.len()),
            work,
            (&from, &line_was),
            true,
            &|cell: &CellId| Some(cell.clone()),
            model_of,
        );
    }

    /// Which tally it is: a new number where it started over ([`TallyId`]).
    pub fn id(&self) -> TallyId {
        self.id
    }

    /// The work's rounds that are history, in the order of the list of rounds.
    pub fn samples(&self) -> &[Sample] {
        &self.samples
    }

    /// The work's rounds that came back, of an act or not, in the order of the list of rounds ([`act_line`]).
    pub fn act_rounds(&self) -> &[ActRound] {
        &self.act_rounds
    }

    /// The work's rows of runs that each asked for calls and dealt with nothing, which the limit of calls of every work
    /// on its flow is drawn from ([`calls_line`]), in the order of their ends.
    pub fn streaks(&self) -> &[Streaked] {
        &self.streaks
    }

    /// What the work has spent in all, in millionths of a dollar, and how long its rounds have taken in all, in
    /// milliseconds ([`totals`]).
    pub fn totals(&self) -> (f64, f64) {
        (self.spent as f64, self.ms as f64)
    }

    /// What the work's rounds that came back, its keep-warm pings and its forks took in all, with how long its rounds
    /// took in all, in milliseconds; or the first record that cannot be counted, and why.
    pub fn took(&self) -> Result<(InAll, u64), &str> {
        match &self.fault {
            Some((_, fault)) => Err(fault),
            None => Ok((self.took, self.ms)),
        }
    }

    /// How many of the work's rounds that began were given what the round before handed in, sent back.
    /// What the work used, kept as its rounds and calls came ([`Used`]).
    pub fn used(&self) -> &Used {
        &self.used
    }

    /// The rounds under way, each by its run and its number.
    pub fn rounds_under_way(&self) -> impl Iterator<Item = (RunId, usize)> + '_ {
        count_read(self.ran.open_rounds.len());
        self.ran.open_rounds.iter().copied()
    }

    /// The calls with no result yet.
    pub fn calls_open(&self) -> impl Iterator<Item = decide::HaltId> + '_ {
        count_read(self.ran.open_calls.len());
        self.ran.open_calls.iter().copied()
    }

    pub fn sent_back(&self) -> usize {
        self.sent_back
    }

    /// What ran and what held the work, kept in the order of places ([`Ran`]).
    pub(crate) fn ran(&self) -> &Ran {
        &self.ran
    }

    /// The first place at which the work was let on.
    pub fn first_let_on(&self) -> Option<decide::Seq> {
        self.ran.first_let_on
    }

    /// Whether the work's moments keep the order of their times, and its pauses the order of their places: what a
    /// reading of a stretch of its time by halving needs ([`Ran::ordered`]).
    pub fn ordered(&self) -> bool {
        self.ran.ordered()
    }

    /// How many distinct times the work's moments came at, up to and including each, in their order, as they were read:
    /// what a reading of the stretches of its waits is given ([`crate::time::Waits::wait_stretches`]).
    pub fn moment_times(&self) -> &[u32] {
        &self.ran.distinct
    }

    /// What the tally was read by: the version of the flow the work is on, none where none was kept, and how many readings
    /// its records were read through. Another starts the tally over, as a reading renames the records' cells and a
    /// reopen puts the work on the version installed: whoever keeps what it read of the work beside the tally starts
    /// over with it.
    pub fn by(&self) -> Option<&(Option<String>, usize)> {
        self.by.as_ref()
    }

    /// The run that made the call, and where, as the records first say it.
    pub fn made(&self, call: decide::HaltId) -> Option<(RunId, decide::Seq)> {
        self.ran.made.get(&call).copied()
    }

    /// Where the call had its first result, where it has one.
    pub fn done(&self, call: decide::HaltId) -> Option<decide::Seq> {
        self.ran.done.get(&call).copied()
    }

    /// The cell of the run, as its first start says.
    pub fn cell(&self, run: RunId) -> Option<&CellId> {
        self.cells.get(&run)
    }

    /// Whether a try of a round of the run was recorded.
    pub fn tried(&self, run: RunId) -> bool {
        (self.tries.range((run, 0)..=(run, usize::MAX))).next().is_some()
    }

    pub fn last_tried_round(&self, run: RunId) -> Option<usize> {
        self.tries
            .range((run, 0)..=(run, usize::MAX))
            .next_back()
            .map(|(&(_, round), _)| round)
    }

    /// The number of the round of the run that is at this position of the list of rounds.
    pub(crate) fn number_of(&self, run: RunId, position: usize) -> Option<usize> {
        let began = self.began.get(&run)?;
        // default: a position the run's rounds were not read at gives no number, which its reader leaves out.
        began.binary_search_by_key(&position, |(i, _)| *i).ok().map(|i| i + 1)
    }

    /// The number of the round of the run that came back at this place.
    pub(crate) fn number_returned_at(&self, run: RunId, at: decide::Seq) -> Option<usize> {
        let returns = self.returns.get(&run)?;
        // default: a place no return of the run was read at gives no number, which its reader leaves out.
        returns.binary_search(&at).ok().map(|i| i + 1)
    }

    /// Where the round of this number of the run came back.
    pub fn returned_at(&self, run: RunId, number: usize) -> Option<decide::Seq> {
        self.returns.get(&run)?.get(number.checked_sub(1)?).copied()
    }

    /// The runs of this cell, by the cell as each run started, that finished: how many, and the latest; none where none
    /// did.
    pub fn finished(&self, cell: &CellId) -> Option<Finished> {
        self.finished.get(cell).copied()
    }

    /// What the work spent over the 24 hours to `now`, and the line of what it spent over each of its own past 24
    /// hours before them, back [`PAST_DAYS`], each a whole day since it was added (`since`), from at least `least` of
    /// them ([`judged`], their values standing for their own scale and for the whole): none where there are fewer, where
    /// they give no line above nothing, or where `least` is none, as with no policy. With the next time it may change
    /// with nothing recorded. Read by halving, from the spends of those days alone.
    pub fn lately(&self, now: work::Time, since: work::Time, least: Option<usize>) -> Lately {
        // What was spent over the stretch after `from` to `to`, and whether some of it is not known.
        let within = |from: u64, to: u64| -> (u64, bool) {
            let first = self.spends.partition_point(|spend| spend.ended <= from);
            let end = self.spends.partition_point(|spend| spend.ended <= to);
            (self.spends[first..end].iter()).fold((0, false), |(usd, unpriced), spend| {
                (usd + spend.usd_micros, unpriced || spend.unpriced)
            })
        };
        let (usd_micros, unpriced) = within(now.0.saturating_sub(DAY_MS), now.0);
        let past: Vec<f64> = (1..=PAST_DAYS)
            .map(|k| (now.0.saturating_sub((k + 1) * DAY_MS), now.0.saturating_sub(k * DAY_MS)))
            .filter(|&(from, _)| from >= since.0 && from > 0)
            .map(|(from, to)| within(from, to).0 as f64)
            .collect();
        // The next time a spend crosses the edge of a day, the last 24 hours' or a past day's, which is when it leaves
        // the day it stood in: an edge `j` days back reaches the first spend after it in `j` days less what is between.
        let crossing = (1..=PAST_DAYS + 1).filter_map(|j| {
            let edge = now.0.checked_sub(j * DAY_MS)?;
            let next = self.spends.partition_point(|spend| spend.ended <= edge);
            self.spends.get(next).map(|spend| spend.ended + j * DAY_MS)
        });
        // The next time one more of its past days becomes whole, while fewer than [`PAST_DAYS`] are.
        let whole = ((past.len() as u64 + 2) * DAY_MS).checked_add(since.0);
        let whole = whole.filter(|at| *at > now.0 && past.len() < PAST_DAYS as usize);
        // The runs abandoned for the guard over the last 24 hours, by halving, and the next time the earliest leaves.
        let first = self.guarded.partition_point(|g| g.at <= now.0.saturating_sub(DAY_MS));
        let end = self.guarded.partition_point(|g| g.at <= now.0);
        let guarded = &self.guarded[first..end];
        let leaves = guarded.first().map(|g| g.at + DAY_MS);
        let until = crossing.chain(whole).chain(leaves).min().map(work::Time);
        Lately {
            usd_micros,
            unpriced,
            line: least.and_then(|least| judged(&past, &past, least, Scope::Days, Scope::Days)),
            days: past.len(),
            least,
            until,
            guarded: guarded.len(),
            latest_guarded: guarded.iter().rev().take(LATELY_GUARDED).copied().collect(),
        }
    }

    /// Whether each list the tally read goes on from where it was read.
    fn goes_on(&self, work: &Work) -> bool {
        let (m, r) = (&self.read, &work.records);
        m.moments.goes_on(&work.moments, |e| e.from)
            && m.started.goes_on(&r.started, |e| e.at)
            && m.rounds.goes_on(&r.rounds, |e| e.at)
            && m.returned.goes_on(&r.returned, |e| e.at)
            && m.ran.goes_on(&work.ran, |e| e.at)
            && m.said_sessions.goes_on(&work.said_sessions, |e| e.at)
            && m.measured.goes_on(&work.measured, |e| e.at)
            && m.sessions.goes_on(&work.sessions, |e| e.at)
            && m.pinged.goes_on(&work.pinged, |e| e.at)
            && m.forked.goes_on(&work.forked, |e| e.at)
            && m.halted.goes_on(&r.halted, |e| e.at)
            && m.finished.goes_on(&r.finished, |e| e.at)
            && m.let_go.goes_on(&r.let_go, |e| e.at)
            && m.exchange_releases.goes_on(&r.exchange_releases, |e| e.at)
            && m.done.goes_on(&r.done, |e| e.at)
            && m.held.goes_on(&r.held, |e| e.at)
            && m.pauses.goes_on(&r.pauses, |e| e.at)
            && m.owner_wait_withdrawals.goes_on(&r.owner_wait_withdrawals, |e| e.at)
            && m.abandoned.goes_on(&r.abandoned, |e| e.at)
            && m.filled.goes_on(&work.filled, |e| e.at)
            && m.written.goes_on(&r.written, |e| e.at)
            && m.cancels.goes_on(&r.cancels, |e| *e)
            && m.outside_merges.goes_on(&r.outside_merges, |e| e.at)
            && m.reopens.goes_on(&r.reopens, |e| *e)
    }

    /// Reads the entries after those read and works out the rounds they complete; false where an entry is placed at or
    /// before one read before, or a round completed began before one worked out before, the tally being then half read
    /// and to be started over. A tally read from the first entry has read nothing before, and is never refused so.
    fn read(
        &mut self,
        work: &Work,
        (from, line_was): OfVersion<'_>,
        (indexes_forks, snapshots): (bool, &mut [ForkRecovery]),
        now: &dyn Fn(&CellId) -> Option<CellId>,
        model_of: ModelOf<'_>,
    ) -> bool {
        // How far each list was read, kept apart from the tally, which the reading below changes.
        let (m, r) = (self.read.clone(), &work.records);
        let moments = &work.moments[m.moments.len..];
        let started = &r.started[m.started.len..];
        let rounds = &r.rounds[m.rounds.len..];
        let returned = &r.returned[m.returned.len..];
        let ran = &work.ran[m.ran.len..];
        let said_sessions = &work.said_sessions[m.said_sessions.len..];
        let measured = &work.measured[m.measured.len..];
        let sessions = &work.sessions[m.sessions.len..];
        let pinged = &work.pinged[m.pinged.len..];
        let forked = &work.forked[m.forked.len..];
        // The calls, finishes and lettings go of the runs, which the rows of runs that only ask for calls are read from,
        // from the place of the last finish read.
        let finished_after = m.finished.last.max(m.done.last);
        let (halted, finished, let_go, exchange_releases) = (
            &r.halted[m.halted.len..],
            &r.finished[m.finished.len..],
            &r.let_go[m.let_go.len..],
            &r.exchange_releases[m.exchange_releases.len..],
        );
        // The results of the calls, the holds the engine made for the host and the pauses, which what ran and what held
        // the work in a stretch of time are read by; the runs abandoned, which the faults the summary is refused with are
        // read from; and what was filled into the tries, which where a call's result was sent is read from.
        let filled = &work.filled[m.filled.len..];
        // The writes of a person and from outside the work, which a part of its history reads its writes from; and the
        // cancels, ends as merged outside the engine and reopens, which with them, the pauses and the lettings go are
        // the entries of the item's record.
        let written = &r.written[m.written.len..];
        let (cancels, outside_merges, reopens) = (
            &r.cancels[m.cancels.len..],
            &r.outside_merges[m.outside_merges.len..],
            &r.reopens[m.reopens.len..],
        );
        let (done, held, pauses, abandoned) = (
            &r.done[m.done.len..],
            &r.held[m.held.len..],
            &r.pauses[m.pauses.len..],
            &r.abandoned[m.abandoned.len..],
        );
        let withdrawals = &r.owner_wait_withdrawals[m.owner_wait_withdrawals.len..];
        let places: Vec<decide::Seq> = (moments.iter().map(|e| e.from))
            .chain(started.iter().map(|e| e.at))
            .chain(rounds.iter().map(|e| e.at))
            .chain(returned.iter().map(|e| e.at))
            .chain(ran.iter().map(|e| e.at))
            .chain(said_sessions.iter().map(|e| e.at))
            .chain(measured.iter().map(|e| e.at))
            .chain(sessions.iter().map(|e| e.at))
            .chain(pinged.iter().map(|e| e.at))
            .chain(forked.iter().map(|e| e.at))
            .chain(halted.iter().map(|e| e.at))
            .chain(finished.iter().map(|e| e.at))
            .chain(let_go.iter().map(|e| e.at))
            .chain(exchange_releases.iter().map(|e| e.at))
            .chain(done.iter().map(|e| e.at))
            .chain(held.iter().map(|e| e.at))
            .chain(pauses.iter().map(|e| e.at))
            .chain(withdrawals.iter().map(|e| e.at))
            .chain(abandoned.iter().map(|e| e.at))
            .chain(filled.iter().map(|e| e.at))
            .chain(written.iter().map(|e| e.at))
            .chain(cancels.iter().copied())
            .chain(outside_merges.iter().map(|e| e.at))
            .chain(reopens.iter().copied())
            .collect();
        if let Some(latest) = self.latest
            && places.iter().any(|at| *at <= latest)
        {
            return false;
        }
        count_read(started.len() + rounds.len() + returned.len() + ran.len() + pinged.len());
        // The cells of the runs, and the sessions with an id of their own, first: what is read after them names a run's
        // line, and a round's session, by them.
        for s in started {
            self.cells.entry(s.run).or_insert_with(|| s.cell.clone());
        }
        for s in sessions.iter().filter(|s| s.why.own_id()) {
            let own = self.own.entry(s.line.clone()).or_default();
            own.insert(own.partition_point(|at| *at <= s.at), s.at);
            // A round that failed so that its line begins a new session is tried again in this one, if it began before.
            if let Some(anew) = self.anew.get_mut(&s.line) {
                anew.retain(|&(.., began, _)| began > s.at);
            }
        }
        // The rounds that have both begun and come back now and had not before: each by its position in the list of
        // rounds, its run and its number in the run.
        let mut complete: Vec<(usize, RunId, usize)> = Vec::new();
        // The rounds that began now, each by its run, its number and its place, which the usage counts once the runs'
        // starts are read.
        let mut begun: Vec<(RunId, usize, decide::Seq)> = Vec::new();
        let first = m.rounds.len;
        for (i, round) in rounds.iter().enumerate() {
            let began = self.began.entry(round.run).or_default();
            began.push((first + i, round.at));
            let number = began.len();
            begun.push((round.run, number, round.at));
            self.ran.open_rounds.insert((round.run, number));
            if let Some(cell) = self.cells.get(&round.run) {
                let line = line_was(cell, round.at);
                if line == RoundLine::Unreadable && self.first_unreadable.is_none() {
                    self.first_unreadable = Some((round.run, number));
                }
                if let Some(name) = line.line() {
                    self.detail
                        .line_rounds
                        .entry(name.to_string())
                        .or_default()
                        .push((round.at, round.run));
                }
                self.lines.insert((round.run, number), line);
            }
            // The run's round before, which the host kept from running, waited no longer once this one began.
            self.ran.held_waiting.remove(&(round.run, number - 1));
            // What a round is given is recorded in the step that begins it.
            self.check_round(work, round.run, number, round.at);
            if self.returns.get(&round.run).is_some_and(|ends| ends.len() >= number) {
                complete.push((first + i, round.run, number));
            }
        }
        for ended in returned {
            let ends = self.returns.entry(ended.run).or_default();
            ends.push(ended.at);
            let number = ends.len();
            self.ran.open_rounds.remove(&(ended.run, number));
            if work.time_of(ended.at).is_none() {
                self.run_fault(ended.run, RunPart::Round, number as u64, 1, no_time(ended.at));
            }
            let back = work.back.get(&(ended.run, number)).map(|back| &**back);
            if indexes_forks {
                self.keep_fork_result_round(work, ended.run, number, back);
            }
            let held_back = matches!(
                back,
                Some(Back::Failed {
                    failure: Failure::Held,
                    hindrance: Some(_),
                    ..
                })
            );
            // A round the host kept from running waits until its run begins the next, which may have begun already.
            if held_back && self.began.get(&ended.run).is_none_or(|began| began.len() <= number) {
                self.ran.held_waiting.insert((ended.run, number));
            }
            if let Some(line) = self.line_of_round(ended.run, number) {
                self.last_returns.insert(line.to_string(), (ended.run, ended.at));
            }
            // The engine records a round's spend with its return.
            if let Some(spent) = work.spent.get(&(ended.run, number)) {
                self.spent += spent.took.usd_micros;
                keep_spend(&mut self.spends, work.time_of(ended.at), &spent.took);
                let (rounds, broken) = self.took.rounds.and(&spent.took);
                self.took.rounds = rounds;
                if let Some(why) = broken {
                    self.run_fault(ended.run, RunPart::Round, number as u64, 3, why);
                }
            } else {
                let words = format!("round {number} of run {} ended and took nothing", ended.run.0);
                self.run_fault(ended.run, RunPart::Round, number as u64, 3, words);
            }
            if let Some(&(i, _)) = self.began.get(&ended.run).and_then(|began| began.get(number - 1)) {
                complete.push((i, ended.run, number));
            }
        }
        complete.sort_unstable();
        if let (Some(worked), Some(&(i, ..))) = (self.worked, complete.first())
            && i < worked
        {
            return false;
        }
        for (j, h) in halted.iter().enumerate() {
            self.ran.made.entry(h.halt).or_insert((h.run, h.at));
            if !self.ran.done.contains_key(&h.halt) {
                self.ran.open_calls.insert(h.halt);
            }
            self.detail.calls.entry(h.run).or_default().push(m.halted.len + j);
        }
        for (j, d) in done.iter().enumerate() {
            self.ran.done.entry(d.halt).or_insert(d.at);
            self.ran.open_calls.remove(&d.halt);
            self.detail.done.entry(d.halt).or_insert(m.done.len + j);
        }
        for (j, s) in started.iter().enumerate() {
            self.detail.started.entry(s.run).or_insert(m.started.len + j);
            let starts = self.detail.cell_starts.entry(s.cell.clone()).or_default();
            starts.insert(starts.partition_point(|at| *at <= s.at), s.at);
        }
        for (j, f) in finished.iter().enumerate() {
            self.detail.finished.entry(f.run).or_insert(m.finished.len + j);
            for write in f.writes.iter().filter(|write| !write.empty) {
                // default: a finish whose run has no start read has no cell, and its version is taken as no one cell's.
                let cell = self.cells.get(&f.run).cloned();
                self.detail.take_writer(&write.block, cell.as_ref());
            }
        }
        for (j, a) in abandoned.iter().enumerate() {
            self.detail.abandoned.entry(a.run).or_insert(m.abandoned.len + j);
            if let (true, Some(at)) = (a.guarded, work.time_of(a.at)) {
                // default: a run abandoned with no round begun has none to name, and is named by its round nought.
                let round = self.began.get(&a.run).map_or(0, Vec::len);
                keep_guarded(
                    &mut self.guarded,
                    Guarded {
                        at: at.0,
                        run: a.run,
                        round,
                    },
                );
            }
        }
        let ends: Vec<(decide::Seq, RunId)> = (finished.iter().map(|f| (f.at, f.run)))
            .chain(abandoned.iter().map(|a| (a.at, a.run)))
            .collect();
        self.detail.take_doings(doings_of(work, halted, finished), &ends);
        for (j, s) in sessions.iter().enumerate() {
            if indexes_forks {
                self.fork_session_change(s);
            }
            let kept = self.detail.line_sessions.entry(s.line.clone()).or_default();
            kept.insert(kept.partition_point(|(at, _)| *at <= s.at), (s.at, m.sessions.len + j));
        }
        for (j, w) in written.iter().enumerate() {
            let kept = match w.by {
                decide::Outsider::Person => &mut self.detail.people,
                decide::Outsider::Outside => self.detail.outside.entry(w.block.clone()).or_default(),
            };
            kept.insert(kept.partition_point(|(at, _)| *at <= w.at), (w.at, m.written.len + j));
            if !w.empty {
                let cell = asking_cell(work, w, from, &|run| self.cells.get(&run));
                self.detail.take_writer(&w.block, cell.as_ref());
            }
        }
        // The entries of the item's record, and the engine's pauses: the reopens first, which say of a pause one place
        // after one that it is the reopen's.
        keep_all_in_order(&mut self.reopened, reopens.to_vec());
        let mut record: Vec<(decide::Seq, ByAPerson)> = Vec::new();
        let mut engine: Vec<(decide::Seq, usize)> = Vec::new();
        for (j, w) in written.iter().enumerate() {
            if written_by_a_person(work, w, from) {
                record.push((w.at, ByAPerson::Wrote(m.written.len + j)));
            }
        }
        let reopened = |at: decide::Seq| self.reopened.binary_search(&at).is_ok();
        record.extend(
            withdrawals
                .iter()
                .enumerate()
                .map(|(j, e)| (e.at, ByAPerson::OwnerWaitWithdrawal(m.owner_wait_withdrawals.len + j))),
        );
        for (j, pause) in pauses.iter().enumerate() {
            if pause_by_a_person(pause, &reopened) {
                record.push((pause.at, ByAPerson::Pause(m.pauses.len + j)));
            } else if pause.paused && pause.by == decide::Pauser::Engine {
                engine.push((pause.at, m.pauses.len + j));
            }
        }
        record.extend((let_go.iter().enumerate()).map(|(j, e)| (e.at, ByAPerson::LetGo(m.let_go.len + j))));
        record.extend(
            (exchange_releases.iter().enumerate())
                .map(|(j, e)| (e.at, ByAPerson::ReleaseExchange(m.exchange_releases.len + j))),
        );
        record.extend((cancels.iter().enumerate()).map(|(j, at)| (*at, ByAPerson::Cancel(m.cancels.len + j))));
        let merges = outside_merges.iter().enumerate();
        record.extend(merges.map(|(j, e)| (e.at, ByAPerson::MergedOutside(m.outside_merges.len + j))));
        record.extend((reopens.iter().enumerate()).map(|(j, at)| (*at, ByAPerson::Reopen(m.reopens.len + j))));
        record.extend(
            sessions
                .iter()
                .enumerate()
                .filter(|(_, s)| s.why == Why::Architect)
                .map(|(j, s)| (s.at, ByAPerson::Session(m.sessions.len + j))),
        );
        count_read(record.len() + engine.len());
        self.detail.take_record(work, record, engine);
        for (j, f) in filled.iter().enumerate() {
            let at = (f.run, f.round, f.attempt);
            self.detail.fills.entry(at).or_default().push(m.filled.len + j);
            if indexes_forks {
                self.fork_filled(f);
            }
            for fill in &f.fills {
                if let work::Fill::Results(given) = fill {
                    for halt in given {
                        self.detail.sent.entry(*halt).or_insert(at);
                    }
                }
            }
        }
        self.check(work, (started, halted, done, finished, abandoned));
        for h in held {
            self.ran.holds.entry(h.halt).or_default().push((h.wait, h.obstacle));
        }
        for moment in moments {
            self.ran.moments_unordered |= self.ran.last_moment.is_some_and(|last| moment.at < last);
            // default: the first moment read is the first distinct time.
            let before = self.ran.distinct.last().copied().unwrap_or(0);
            let new = self.ran.last_moment != Some(moment.at);
            self.ran.distinct.push(before + u32::from(new));
            self.ran.last_moment = Some(moment.at);
        }
        for pause in pauses {
            self.ran.pauses_unordered |= self.ran.last_pause.is_some_and(|last| pause.at <= last);
            self.ran.last_pause = Some(pause.at);
            if !pause.paused && self.ran.first_let_on.is_none() {
                self.ran.first_let_on = Some(pause.at);
            }
        }
        // Each run's first finish, by the cell it started as.
        for f in finished {
            if !self.finished_runs.insert(f.run) {
                continue;
            }
            if let Some(cell) = self.cells.get(&f.run) {
                let kept = (self.finished).entry(cell.clone()).or_insert(Finished {
                    count: 0,
                    latest: f.run,
                });
                kept.count += 1;
                kept.latest = kept.latest.max(f.run);
            }
        }
        let mut price_changes = Vec::new();
        let first = m.ran.len;
        for (j, t) in ran.iter().enumerate() {
            self.tries.insert((t.run, t.round), first + j);
            self.detail.tries.entry((t.run, t.round)).or_default().push(first + j);
            let first_try = *self.first_tries.entry((t.run, t.round)).or_insert(first + j);
            // What the round's session was begun on, where the round is the earliest of the session that has a try.
            let round = self
                .began
                .get(&t.run)
                .and_then(|began| began.get(t.round.checked_sub(1)?));
            let line = self.line_of_round(t.run, t.round).map(str::to_string);
            let historical = round.zip(line).map(|(&(position, began), line)| {
                let session = self.number_at(&line, began);
                (position, began, line, session)
            });
            if let Some((position, began, line, session)) = historical {
                let key = (line, session);
                if indexes_forks {
                    self.fork_try(&key, (t.run, t.round), began, t.at, first + j, first_try);
                    if first_try == first + j {
                        price_changes.push((
                            t.at,
                            PriceChange::OpeningTry {
                                session: key,
                                round_position: position,
                                first_try,
                            },
                        ));
                    }
                } else {
                    self.associate_try(work, key, position, first_try, model_of);
                }
            }
        }
        if indexes_forks {
            for (j, said) in said_sessions.iter().enumerate() {
                self.fork_said(said, m.said_sessions.len + j);
            }
        }
        let first = m.measured.len;
        for (j, t) in measured.iter().enumerate() {
            self.measures.insert((t.run, t.round), first + j);
        }
        for ping in pinged {
            if ping.failed.is_none() {
                if indexes_forks {
                    price_changes.push((ping.at, PriceChange::Ping(ping)));
                }
                let called = &mut self
                    .contexts
                    .entry((ping.line.clone(), ping.session))
                    .or_default()
                    .called;
                called.insert(called.partition_point(|at| *at <= ping.at), ping.at);
            }
            self.spent += ping.spent.took.usd_micros;
            let (pinged, broken) = self.took.pinged.and(&ping.spent.took);
            self.took.pinged = pinged;
            if let Some(why) = broken {
                self.fault_at(FaultAt::Beside(ping.at), why);
            }
            keep_spend(&mut self.spends, work.time_of(ping.at), &ping.spent.took);
            if let Some(context) = ping.spent.context_tokens {
                let pings = &mut self
                    .contexts
                    .entry((ping.line.clone(), ping.session))
                    .or_default()
                    .pings;
                pings.insert(
                    pings.partition_point(|was| *was <= (ping.at, context)),
                    (ping.at, context),
                );
            }
        }
        for (index, fork) in forked.iter().enumerate() {
            if indexes_forks {
                self.fork_reading(fork, m.forked.len + index);
            }
            self.spent += fork.took.usd_micros;
            let (forked, broken) = self.took.forked.and(&fork.took);
            self.took.forked = forked;
            if let Some(why) = broken {
                self.fault_at(FaultAt::Beside(fork.at), why);
            }
            keep_spend(&mut self.spends, work.time_of(fork.at), &fork.took);
        }
        // The usage: the rounds that began, the calls made and those that had their result, then the rounds that came back.
        for (run, number, began) in begun {
            self.use_begun(work, (run, number, began));
        }
        for (j, h) in halted.iter().enumerate() {
            self.use_made(work, h, m.halted.len + j);
        }
        for d in done {
            self.use_done(work, d.halt, d.at);
        }
        for (i, run, number) in complete {
            if indexes_forks && let Some(at) = self.returned_at(run, number).max(self.began_at(run, number)) {
                price_changes.push((at, PriceChange::Returned((run, number))));
            }
            self.work_out(work, (i, run, number), now, model_of);
            self.use_ended(work, (run, number));
        }
        self.fold_fork_prices(work, price_changes, snapshots, model_of);
        // The rows of runs that only ask for calls ended by the runs that finished since: read from the cells of those
        // runs alone.
        if !finished.is_empty() || (!r.call_progress.is_empty() && !done.is_empty()) {
            let streaks = decide::streaks_after(r, finished_after);
            self.streaks.extend(streaks.into_iter().map(|streak| Streaked {
                at: streak.at,
                cell: now(&streak.cell),
                runs: streak.runs,
            }));
        }
        self.read = ListsRead {
            moments: ListRead::of(&work.moments, |e| e.from),
            started: ListRead::of(&r.started, |e| e.at),
            rounds: ListRead::of(&r.rounds, |e| e.at),
            returned: ListRead::of(&r.returned, |e| e.at),
            ran: ListRead::of(&work.ran, |e| e.at),
            said_sessions: ListRead::of(&work.said_sessions, |e| e.at),
            measured: ListRead::of(&work.measured, |e| e.at),
            sessions: ListRead::of(&work.sessions, |e| e.at),
            pinged: ListRead::of(&work.pinged, |e| e.at),
            forked: ListRead::of(&work.forked, |e| e.at),
            halted: ListRead::of(&r.halted, |e| e.at),
            finished: ListRead::of(&r.finished, |e| e.at),
            let_go: ListRead::of(&r.let_go, |e| e.at),
            exchange_releases: ListRead::of(&r.exchange_releases, |e| e.at),
            done: ListRead::of(&r.done, |e| e.at),
            held: ListRead::of(&r.held, |e| e.at),
            pauses: ListRead::of(&r.pauses, |e| e.at),
            owner_wait_withdrawals: ListRead::of(&r.owner_wait_withdrawals, |e| e.at),
            abandoned: ListRead::of(&r.abandoned, |e| e.at),
            filled: ListRead::of(&work.filled, |e| e.at),
            written: ListRead::of(&r.written, |e| e.at),
            cancels: ListRead::of(&r.cancels, |e| *e),
            outside_merges: ListRead::of(&r.outside_merges, |e| e.at),
            reopens: ListRead::of(&r.reopens, |e| *e),
        };
        self.latest = self.latest.max(places.into_iter().max());
        true
    }

    /// Where the round of this run and number, which began at this place, stands among the work's rounds as its usage
    /// orders them ([`RoundKey`]).
    fn round_key(&self, work: &Work, run: RunId, number: usize, began: decide::Seq) -> RoundKey {
        // default: a round at a place no moment covers is a fault the work's page names ([`Tally::check`]); it stands
        // first meanwhile.
        let time = work.time_of(began).map_or(0, |at| at.0);
        // default: a round of a run that never started is no round of the usage, which reads only the runs' cells.
        let start = self.detail.started.get(&run).copied().unwrap_or(0);
        (time, start, number)
    }

    /// The session of its line the round of this number of the run, begun at this place, runs in: its line as the
    /// version the work was on as it began has it ([`Tally::line_of_round`]), and the number of the sessions with an id
    /// of their own the line recorded before it. None for a round on no line.
    fn session_of(&self, run: RunId, number: usize, began: decide::Seq) -> Option<(String, u32)> {
        let line = self.line_of_round(run, number)?.to_string();
        let session = self.number_at(&line, began);
        Some((line, session))
    }

    /// Why the line's session of this number began: the reason of the line's session with an id of its own that the
    /// number counts last; none for the line's first, the nought, and where the records hold no such session.
    fn why_of(&self, work: &Work, line: &str, number: u32) -> Option<Why> {
        // default: a number past what this machine counts is no session the records hold, and none is given.
        let k = usize::try_from(number).ok()?.checked_sub(1)?;
        let place = *self.own.get(line)?.get(k)?;
        let sessions = self.detail.line_sessions.get(line)?;
        let first = sessions.partition_point(|(at, _)| *at < place);
        (sessions[first..].iter())
            .take_while(|(at, _)| *at == place)
            .map(|&(_, j)| &work.sessions[j])
            .find(|session| session.why.own_id())
            .map(|session| session.why.clone())
    }

    /// Counts in the usage a round that began: for its cell, and as the first of its session where it is, the session's
    /// row made in the order the sessions' first rounds began.
    fn use_begun(&mut self, work: &Work, (run, number, began): (RunId, usize, decide::Seq)) {
        let Some(cell) = self.cells.get(&run).cloned() else {
            // default: a round of a run that never started is no round of the usage, as it reads the runs that started.
            return;
        };
        let key = self.round_key(work, run, number, began);
        self.used.rounds += 1;
        // default: the first round counted is the earliest so far.
        self.used.first_began = Some(self.used.first_began.map_or(key.0, |first| first.min(key.0)));
        let row = self.used.cells.entry(cell.clone()).or_insert(UsedCell {
            first: key,
            rounds: 0,
            tried: 0,
            took: TookInAll::default(),
            ms: 0,
        });
        row.rounds += 1;
        row.first = row.first.min(key);
        let Some((line, session)) = self.session_of(run, number, began) else {
            return;
        };
        match self.session_first.get(&(line.clone(), session)).copied() {
            Some(first) if first <= key => {}
            Some(first) => {
                // A round that began before the first counted of its session, as a step back of the clock puts it:
                // the session stands where it began.
                if let Some(at) = (self.used.sessions.iter()).position(|row| row.first == first) {
                    let mut row = self.used.sessions.remove(at);
                    row.first = key;
                    let at = self.used.sessions.partition_point(|was| was.first <= key);
                    self.used.sessions.insert(at, row);
                }
                self.session_first.insert((line, session), key);
            }
            None => {
                let row = UsedSession {
                    why: self.why_of(work, &line, session),
                    line: line.clone(),
                    number: session,
                    first: key,
                    took: TookInAll::default(),
                    ms: 0,
                    context: None,
                    compactions: 0,
                };
                let at = self.used.sessions.partition_point(|was| was.first <= key);
                self.used.sessions.insert(at, row);
                self.session_first.insert((line, session), key);
            }
        }
    }

    /// Counts in the usage a call made, at this position of the list of calls, where it is a call of a tool.
    fn use_made(&mut self, work: &Work, halted: &decide::Halted, position: usize) {
        let Some(work::Halt::Asked(work::Ask::Tool { name, .. })) = work.halts.get(&halted.halt) else {
            return;
        };
        // default: a call of a run that never started is the work's page's fault to name; it stands first meanwhile.
        let start = self.detail.started.get(&halted.run).copied().unwrap_or(0);
        // default: the call was just put among its run's calls, so it is found; were it not, it would stand first.
        let at = (self.detail.calls.get(&halted.run)).map_or(0, |calls| calls.partition_point(|&was| was < position));
        let row = self.used.tools.entry(name.clone()).or_insert(UsedTool {
            first: (start, at),
            calls: 0,
            ms: 0,
        });
        row.calls += 1;
        row.first = row.first.min((start, at));
    }

    /// Counts in the usage a call of a tool that had its result at this place: how long it took, from when it was made.
    fn use_done(&mut self, work: &Work, halt: decide::HaltId, at: decide::Seq) {
        let Some(work::Halt::Asked(work::Ask::Tool { name, .. })) = work.halts.get(&halt) else {
            return;
        };
        let (Some(&(_, made)), Some(row)) = (self.ran.made.get(&halt), self.used.tools.get_mut(name)) else {
            return;
        };
        // default: a call at a place no moment covers is a fault the work's page names; it took no time meanwhile.
        let made = work.time_of(made).map_or(0, |t| t.0);
        // default: as for when the call was made.
        let done = work.time_of(at).map_or(0, |t| t.0);
        let done = done.max(made);
        row.ms += done - made;
        self.used.calls_ms += done - made;
        let calls = &mut self.used.calls;
        calls.insert(calls.partition_point(|was| *was <= (done, made)), (done, made));
    }

    /// Counts in the usage a round that came back: whether it recorded a try, its end, and what it took, to its cell, to
    /// its cell's rows by what it ran on and to its session.
    fn use_ended(&mut self, work: &Work, (run, number): (RunId, usize)) {
        let (Some(cell), Some(&(_, began)), Some(&ended)) = (
            self.cells.get(&run).cloned(),
            self.began.get(&run).and_then(|began| began.get(number - 1)),
            self.returns.get(&run).and_then(|ends| ends.get(number - 1)),
        ) else {
            // default: a round of a run that never started is no round of the usage.
            return;
        };
        let key = self.round_key(work, run, number, began);
        // default: a round at a place no moment covers is a fault the work's page names; it took no time meanwhile.
        let from = work.time_of(began).map_or(0, |t| t.0);
        // default: as for when the round began.
        let to = work.time_of(ended).map_or(0, |t| t.0);
        let end = to.max(from);
        self.used.latest_end = self.used.latest_end.max(Some(end));
        let tried = (self.tries.get(&(run, number))).map(|&j| {
            count_read(1);
            let on = &work.ran[j].on;
            Tried {
                level: on.level.clone(),
                model: on.model.clone(),
                effort: on.effort.clone(),
            }
        });
        if let (Some(row), true) = (self.used.cells.get_mut(&cell), tried.is_some()) {
            row.tried += 1;
        }
        let Some(spent) = work.spent.get(&(run, number)) else {
            return;
        };
        self.used.compactions += u64::from(spent.compactions);
        // default: what a round took that breaks the rule its tokens are split by is a fault the tally names
        // ([`Tally::fault`]), which the usage is refused with.
        let Ok(took) = TookInAll::of(&spent.took) else {
            return;
        };
        let ms = end - from;
        if let Some(row) = self.used.cells.get_mut(&cell) {
            row.took = row.took.with(took);
            row.ms += ms;
        }
        let row = self.used.ran.entry((cell.clone(), tried)).or_insert(UsedRan {
            first: key,
            took: TookInAll::default(),
            ms: 0,
        });
        row.first = row.first.min(key);
        row.took = row.took.with(took);
        row.ms += ms;
        if let Some((line, session)) = self.session_of(run, number, began)
            && let Some(&first) = self.session_first.get(&(line, session))
            && let Some(row) = self.used.session(first)
        {
            row.took = row.took.with(took);
            row.ms += ms;
            row.compactions += u64::from(spent.compactions);
            if spent.context_tokens.is_some() {
                row.context = spent.context_tokens;
            }
        }
    }

    /// Works out the round of this position in the list of rounds, run and number, which has begun and come back: how
    /// long it took, what it adds to the history, and what it tells its line's session.
    fn work_out(
        &mut self,
        work: &Work,
        (i, run, number): (usize, RunId, usize),
        now: &dyn Fn(&CellId) -> Option<CellId>,
        model_of: ModelOf<'_>,
    ) {
        let key = (run, number);
        let (Some(&(_, began)), Some(&ended)) = (
            self.began.get(&run).and_then(|began| began.get(number - 1)),
            self.returns.get(&run).and_then(|ends| ends.get(number - 1)),
        ) else {
            // default: a round is worked out only once both are read, as `read` gives it.
            return;
        };
        self.worked = Some(i);
        let (from, to) = (work.time_of(began), work.time_of(ended));
        let ms = from.zip(to).map(|(from, to)| to.0.saturating_sub(from.0));
        if let Some(ms) = ms {
            self.ms += ms;
        }
        let back = work.back.get(&key).map(|back| &**back);
        let cell = self.cells.get(&run).cloned();
        // A round dropped with its run has nothing kept of what came back, and a failed one is no measure either.
        if !matches!(back, None | Some(Back::Failed { .. }))
            && let (Some(cell), Some(ms)) = (&cell, ms)
        {
            // The time it waited for its lot or the repository, which its limit did not judge, is no time of its own.
            // default: a round that waited for neither has no time kept of a wait.
            let waited = work.waited.get(&key).copied().unwrap_or(0);
            self.act_rounds.push(ActRound {
                cell: now(cell),
                ms: ms.saturating_sub(waited),
            });
        }
        let Some(cell) = cell else {
            // default: a round of a run that never started has no cell, so no line and no session it tells.
            return;
        };
        let line = self.line_of_round(run, number).map(str::to_string);
        let guarded = matches!(
            back,
            Some(Back::Failed {
                failure: Failure::Guarded,
                ..
            })
        );
        // Its measures and its try are read by their positions, one entry each.
        let measures = (self.measures.get(&key)).map(|&j| {
            count_read(1);
            &work.measured[j].measures
        });
        if let (Some(spent), Some(measures)) = (work.spent.get(&key), measures)
            // A round past the lines of a signal that stops a round, stopped or let run, is no measure of what is usual.
            && !(guarded || measures.crossed || measures.model_calls == 0)
        {
            let model = (self.tries.get(&key)).map(|&j| {
                count_read(1);
                model_of(&work.ran[j].on.program, &work.ran[j].on.model)
            });
            let before = line.as_deref().and_then(|line| self.prompt_before(line, began));
            self.samples.push(Sample {
                at: ended,
                ended: to,
                cell: now(&cell),
                line: line.clone(),
                measures: measures.clone(),
                spent: *spent,
                model,
                ms,
                before,
            });
        }
        let Some(line) = line else {
            // default: a round of a cell on no line runs in no session.
            return;
        };
        let session = self.number_at(&line, began);
        let spent = work.spent.get(&key);
        // Whether it put its message into its session, as `work::sessions::wrote_into` says, of a round that came back
        // with a spend or with what came back of it.
        let wrote = (spent.is_some() || back.is_some())
            && (spent.is_some_and(|s| s.took.uncached_tokens + s.took.cached_tokens + s.took.output_tokens > 0)
                || measures.is_some_and(|measures| measures.received));
        // A round that failed so that its line begins a new session at once, after which no such session began.
        let anew = match back {
            Some(Back::Failed { failure, why, .. }) => match failure {
                Failure::Guarded => Some(Why::Guarded),
                Failure::PromptTooLong => Some(Why::TooLong),
                _ if decide::run::refused_for_safety(*failure, why) => Some(Why::Flagged),
                _ => None,
            },
            _ => None,
        };
        let begun_since = (self.own.get(&line)).is_some_and(|own| own.last().is_some_and(|last| *last > began));
        if let Some(why) = anew.filter(|_| !begun_since) {
            self.anew
                .entry(line.clone())
                .or_default()
                .push((run, number, began, why));
        }
        let contexts = self.contexts.entry((line, session)).or_default();
        if wrote && contexts.first_writer.is_none_or(|first| began < first) {
            contexts.first_writer = Some(began);
        }
        if wrote {
            let at = contexts.writers.partition_point(|&(was, ..)| was <= ended);
            contexts.writers.insert(at, (ended, began, run, number));
        }
        if spent.is_some_and(|s| s.took.unpriced || s.took.cached_tokens + s.took.uncached_tokens > 0) {
            let at = contexts.callers.partition_point(|&(was, ..)| was <= ended);
            contexts.callers.insert(at, (ended, run, number));
        }
        if let Some(context) = spent.and_then(|s| s.context_tokens) {
            let at = (contexts.rounds).partition_point(|&(was, held, _)| (was, held) <= (ended, context));
            contexts.rounds.insert(at, (ended, context, began));
        }
    }

    /// Checks the starts, calls, results, finishes and abandonments read now as the work's page reads its runs: each has
    /// a time; each call is held; each version a start's causes and basis name was written, as the index the deciding
    /// code keeps of the records finds it; and each version a finish wrote has its content. Each fault is kept where the
    /// page would meet it first ([`Tally::run_fault`]). The rounds and their returns are checked as they are read.
    #[allow(clippy::type_complexity)]
    fn check(
        &mut self,
        work: &Work,
        (started, halted, done, finished, abandoned): (
            &[decide::Started],
            &[decide::Halted],
            &[decide::Done],
            &[decide::Finished],
            &[decide::Abandoned],
        ),
    ) {
        let r = &work.records;
        for s in started {
            if work.time_of(s.at).is_none() {
                self.run_fault(s.run, RunPart::Start, 0, 0, no_time(s.at));
            }
            for (i, cause) in s.because.iter().enumerate() {
                if let decide::Cause::Changed { block, was, worked, .. } = cause
                    && let Some(at) = worked.or(*was)
                    && decide::version_number(r, block, at).is_none()
                {
                    self.run_fault(s.run, RunPart::Cause, i as u64, 0, unwritten(block, at));
                }
            }
            for (i, (block, version)) in s.basis.iter().enumerate() {
                if let Some(at) = *version
                    && decide::version_number(r, block, at).is_none()
                {
                    self.run_fault(s.run, RunPart::Basis, i as u64, 0, unwritten(block, at));
                }
            }
        }
        for h in halted {
            if !work.halts.contains_key(&h.halt) {
                let words = format!("halt {} is not held", h.halt.0);
                self.run_fault(h.run, RunPart::Call, h.at.0, 0, words);
            }
            if work.time_of(h.at).is_none() {
                self.run_fault(h.run, RunPart::Call, h.at.0, 1, no_time(h.at));
            }
        }
        for d in done {
            if work.time_of(d.at).is_none()
                && let Some(&(run, made)) = self.ran.made.get(&d.halt)
            {
                self.run_fault(run, RunPart::Call, made.0, 2, no_time(d.at));
            }
        }
        for f in finished {
            if work.time_of(f.at).is_none() {
                self.run_fault(f.run, RunPart::End, 0, 0, no_time(f.at));
            }
            for (i, write) in f.writes.iter().enumerate() {
                if !work.contents.contains_key(&(write.block.clone(), f.at)) {
                    let words = format!("the version of {} at {} has no content", write.block, f.at.0);
                    self.run_fault(f.run, RunPart::End, 0, 1 + i as u64, words);
                }
            }
        }
        for a in abandoned {
            if work.time_of(a.at).is_none() {
                self.run_fault(a.run, RunPart::End, 0, 0, no_time(a.at));
            }
        }
    }

    /// Checks a round as it begins, as the work's page reads it: it has a time, and was given something, whose reasons
    /// for being sent back name versions that were written; and counts it where it was sent back.
    fn check_round(&mut self, work: &Work, run: RunId, number: usize, at: decide::Seq) {
        let n = number as u64;
        if work.time_of(at).is_none() {
            self.run_fault(run, RunPart::Round, n, 0, no_time(at));
        }
        match work.given.get(&(run, number)) {
            Some(work::Given::SentBack(unmet)) => {
                self.sent_back += 1;
                for (_, recorded) in unmet.iter().flat_map(|unmet| unmet.values()) {
                    if let decide::run::Recorded::Version { block, at } = recorded
                        && decide::version_number(&work.records, &block, at).is_none()
                    {
                        self.run_fault(run, RunPart::Round, n, 2, unwritten(&block, at));
                    }
                }
            }
            Some(work::Given::Task | work::Given::Results(_)) => {}
            None => {
                let words = format!("round {number} of run {} was given nothing", run.0);
                self.run_fault(run, RunPart::Round, n, 2, words);
            }
        }
    }

    /// Where each run's entries are in the lists of the work's records ([`Detail`]).
    pub fn detail(&self) -> &Detail {
        &self.detail
    }

    /// Where each round of the run began, and where each that came back came back, in order.
    pub fn rounds_of(&self, run: RunId) -> (Vec<decide::Seq>, Vec<decide::Seq>) {
        // default: a run whose rounds were not read began none and none came back.
        let began = (self.began.get(&run)).map_or_else(Vec::new, |began| began.iter().map(|(_, at)| *at).collect());
        // default: a run none of whose rounds came back has no return.
        let ended = self.returns.get(&run).cloned().unwrap_or_default();
        (began, ended)
    }

    /// The position of the latest measures of the round of this number of the run, in the list of measures.
    pub fn measured_of(&self, run: RunId, number: usize) -> Option<usize> {
        self.measures.get(&(run, number)).copied()
    }

    /// The places of the line's sessions with an id of their own, in order.
    pub fn own_of(&self, line: &str) -> &[decide::Seq] {
        // default: a line that began no session of an id of its own has none.
        self.own.get(line).map_or(&[][..], Vec::as_slice)
    }

    /// Keeps a fault of an entry of the run, where the work's page reads the run's entries, as it does of a run that
    /// started, and where the page meets it before the fault kept ([`FaultAt`]).
    fn run_fault(&mut self, run: RunId, part: RunPart, n: u64, step: u64, words: String) {
        if self.cells.contains_key(&run) {
            self.fault_at(FaultAt::Run(run, part, n, step), words);
        }
    }

    /// Keeps this fault where the work's page meets it before the fault kept, or none is kept.
    fn fault_at(&mut self, at: FaultAt, words: String) {
        if self.fault.as_ref().is_none_or(|(kept, _)| at < *kept) {
            self.fault = Some((at, words));
        }
    }

    /// The number of the run's rounds that came back.
    pub fn returned(&self, run: RunId) -> usize {
        // default: a run none of whose rounds came back has none.
        self.returns.get(&run).map_or(0, Vec::len)
    }

    /// Which of the line's sessions a round that began at this place runs in, as [`work::sessions::number_at`] counts
    /// it, of the sessions read.
    pub fn number_at(&self, line: &str, at: decide::Seq) -> u32 {
        // default: a line with no session of an id of its own runs in its first, the nought.
        let own = self.own.get(line).map_or(0, |own| own.partition_point(|s| *s < at));
        // default: the u32 clamp only meets a count of sessions beyond four billion, which cannot happen.
        u32::try_from(own).unwrap_or(u32::MAX)
    }

    /// The prompt the line's session had last before a round of it that began at this place, as [`last_prompt_by`]
    /// reads it: none where the round begins its session, no earlier round of it having put its message into it, or
    /// where nothing before it in the session tells its context.
    pub fn prompt_before(&self, line: &str, at: decide::Seq) -> Option<u64> {
        let session = self.number_at(line, at);
        self.went_on(line, session, at)?;
        self.context_before(line, session, at)
    }

    /// The contexts of the line's session of this number, where a round of it that began before the place `at` put its
    /// message into it: a round beginning at `at` goes on in the session, and does not begin it
    /// ([`work::sessions::of_round`]).
    fn went_on(&self, line: &str, session: u32, at: decide::Seq) -> Option<&SessionContexts> {
        let contexts = self.contexts.get(&(line.to_string(), session))?;
        contexts.first_writer.filter(|first| *first < at)?;
        Some(contexts)
    }

    /// The context of the line's session of this number as it last told one before the place `at`, in tokens, as
    /// [`context_before`] reads it: that of the latest of its rounds that began and came back before it, and of its
    /// pings before it, that tells one; none where none does.
    pub fn context_before(&self, line: &str, session: u32, at: decide::Seq) -> Option<u64> {
        let contexts = self.contexts.get(&(line.to_string(), session))?;
        // The latest round that came back before it began, and began before it: the rounds of a work come back in the
        // order they began, so this is the last that came back before it, read alone.
        let ended_before = contexts.rounds.partition_point(|(ended, ..)| *ended < at);
        let round = (contexts.rounds[..ended_before].iter().rev())
            .inspect(|_| count_read(1))
            .find(|(.., began)| *began < at)
            .map(|&(ended, context, _)| (ended, context));
        let pinged_before = contexts.pings.partition_point(|(pinged, _)| *pinged < at);
        let ping = contexts.pings[..pinged_before].last().copied();
        round.max(ping).map(|(_, context)| context)
    }

    /// What the line's session of this number was begun on, as [`work::sessions::began_on`] reads it: what the first try
    /// of the earliest of its rounds that has a try recorded ran on; none where none has.
    pub fn began_on<'w>(&self, work: &'w Work, line: &str, session: u32) -> Option<&'w RanOn> {
        let (_, first_try) = self.contexts.get(&(line.to_string(), session))?.began_on?;
        count_read(1);
        Some(&work.ran[first_try].on)
    }

    /// The place of the session's last call before the round of the line that begins at the place `at`, and what came
    /// before the messages in the prompt of the latest of its rounds before it, where its measures say, as
    /// [`crate::cache`] reads them: the end of the latest round of the session that put its message into it and began
    /// and came back before it, or of its latest ping since that did not fail. None where the round begins its session.
    pub fn last_call<'w>(
        &self,
        work: &'w Work,
        line: &str,
        at: decide::Seq,
    ) -> Option<(decide::Seq, Option<&'w BTreeMap<String, String>>)> {
        let contexts = self.went_on(line, self.number_at(line, at), at)?;
        let ended_before = contexts.writers.partition_point(|&(ended, ..)| ended < at);
        let &(ended, _, run, number) = (contexts.writers[..ended_before].iter().rev())
            .inspect(|_| count_read(1))
            .find(|&&(_, began, ..)| began < at)?;
        let called_before = contexts.called.partition_point(|called| *called < at);
        let pinged = contexts.called[..called_before]
            .last()
            .copied()
            .filter(|pinged| *pinged > ended);
        let before = self.measures(work, run, number).map(|measures| &measures.before);
        // default: a session with no call since its last round's end last called the model at that end.
        Some((pinged.unwrap_or(ended), before))
    }

    /// The latest round of the line's session of this number that called the model, as its spend says, a round whose
    /// cost is not known among them: where it came back, its run and its number; none where none did. What the session's
    /// pings are counted from, and its last call read from ([`crate::warm`]).
    pub fn last_called(&self, line: &str, session: u32) -> Option<(decide::Seq, RunId, usize)> {
        let contexts = self.contexts.get(&(line.to_string(), session))?;
        contexts.callers.last().copied()
    }

    /// The round's latest try, where it has one.
    pub fn last_try<'w>(&self, work: &'w Work, run: RunId, number: usize) -> Option<&'w work::Ran> {
        let &j = self.tries.get(&(run, number))?;
        count_read(1);
        Some(&work.ran[j])
    }

    /// The round's latest measures, where it has any.
    pub fn measures<'w>(&self, work: &'w Work, run: RunId, number: usize) -> Option<&'w Measures> {
        let &j = self.measures.get(&(run, number))?;
        count_read(1);
        Some(&work.measured[j].measures)
    }

    /// Where the first try of the round began, where it has one recorded: what the prompt cache is asked about
    /// ([`work::sessions::first_try_at`]).
    pub fn first_try(&self, work: &Work, run: RunId, number: usize) -> Option<decide::Seq> {
        let &j = self.first_tries.get(&(run, number))?;
        count_read(1);
        Some(work.ran[j].at)
    }

    /// Where the round of this number of the run began, where it began ([`work::sessions::began_at`]).
    pub fn began_at(&self, run: RunId, number: usize) -> Option<decide::Seq> {
        let began = self.began.get(&run)?.get(number.checked_sub(1)?)?;
        Some(began.1)
    }

    /// The number in its run of the run's round that began at this place, where one began there.
    pub fn number_began_at(&self, run: RunId, at: decide::Seq) -> Option<usize> {
        let began = self.began.get(&run)?;
        let i = began.partition_point(|&(_, b)| b < at);
        (began.get(i)?.1 == at).then_some(i + 1)
    }

    /// Where the run's latest round began, where one began.
    pub fn last_began(&self, run: RunId) -> Option<decide::Seq> {
        self.began.get(&run)?.last().map(|began| began.1)
    }

    /// How many rounds of the run came back.
    pub fn returns_of(&self, run: RunId) -> usize {
        // default: a run none of whose rounds came back has none.
        self.returns.get(&run).map_or(0, Vec::len)
    }

    /// The cell of the run, by its first start.
    pub fn cell_of(&self, run: RunId) -> Option<&CellId> {
        self.cells.get(&run)
    }

    /// The line the round of this number of the run ran in, as the version the work was on as the round began puts its
    /// cell; none for a round of a run that never started.
    pub fn round_line(&self, run: RunId, number: usize) -> Option<&RoundLine> {
        self.lines.get(&(run, number))
    }

    /// The line of the round of this number of the run, where its cell is an agent's, as [`Tally::round_line`] reads it.
    pub fn line_of_round(&self, run: RunId, number: usize) -> Option<&str> {
        self.round_line(run, number)?.line()
    }

    /// The first round whose line the version the work was on cannot say ([`RoundLine::Unreadable`]), by its run, its
    /// number and its cell. The driver reports it and holds the work at fault if the work has not ended.
    pub fn first_unreadable(&self) -> Option<(RunId, usize, &CellId)> {
        let (run, number) = self.first_unreadable?;
        Some((run, number, self.cells.get(&run)?))
    }

    /// The line's latest round that came back, in the order of the list of returns: its run and where it came back.
    pub fn last_return(&self, line: &str) -> Option<(RunId, decide::Seq)> {
        self.last_returns.get(line).copied()
    }

    /// Why the line begins a new session at once, where a round of it failed so, stopped by the run guard, too long
    /// for the model or flagged by the service's safety check, and no session of it with an id of its own began since:
    /// of such rounds, the first by run and number, as the driver's sessions read them ([`crate::sessions`]).
    pub fn tried_anew(&self, line: &str) -> Option<Why> {
        let anew = self.anew.get(line)?;
        count_read(anew.len());
        let last = self.own.get(line).and_then(|own| own.last().copied());
        (anew.iter())
            .filter(|&&(.., began, _)| last.is_none_or(|last| last < began))
            .min_by_key(|&&(run, number, ..)| (run, number))
            .map(|(.., why)| why.clone())
    }
}

/// The page's words for an entry at this place that has no time.
fn no_time(at: decide::Seq) -> String {
    format!("the entry at {} has no time", at.0)
}

/// The page's words for a version of the block at this place that was never written.
fn unwritten(block: &decide::BlockId, at: decide::Seq) -> String {
    format!("the work has no version of {block} at {}", at.0)
}

/// Keeps a run abandoned for the guard in the order of the times, after those of its time.
fn keep_guarded(guarded: &mut Vec<Guarded>, one: Guarded) {
    let at = guarded.partition_point(|was| was.at <= one.at);
    guarded.insert(at, one);
}

/// Keeps what a call cost, at the time it ended, in the order of the times: one whose time the records do not tell
/// is in no stretch of time.
fn keep_spend(spends: &mut Vec<Spend>, ended: Option<work::Time>, took: &work::Took) {
    let Some(ended) = ended else {
        // default: a spend with no time is counted in the work's whole spend alone, in no stretch of time.
        return;
    };
    let spend = Spend {
        ended: ended.0,
        usd_micros: took.usd_micros,
        unpriced: took.unpriced,
    };
    let at = spends.partition_point(|was| was.ended <= spend.ended);
    spends.insert(at, spend);
}

/// A row of runs of a cell that each asked for calls and dealt with nothing, ended by a run that was not such a run:
/// one value of the history of the limit of such rows ([`calls_line`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Streaked {
    /// The place where the run that ended the row finished, in its work's order.
    pub at: decide::Seq,
    /// Its cell, as `now` reads it on the flow installed: none where it has no id there, which makes the row history of
    /// the flow's alone.
    pub cell: Option<CellId>,
    /// How many runs it had.
    pub runs: u32,
}

/// The rows of runs of a work that are history, as the limit of calls counts them ([`decide::streaks`]), each row's
/// cell as `now` reads it on the flow installed, read from the whole of its records. The driver reads them from its
/// [`Tally`] of the work; this reading of the whole is what the tests hold the tally to.
#[cfg(test)]
pub(crate) fn streaks_read(work: &Work, now: &dyn Fn(&CellId) -> Option<CellId>) -> Vec<Streaked> {
    (decide::streaks(&work.records).into_iter())
        .map(|streak| Streaked {
            at: streak.at,
            cell: now(&streak.cell),
            runs: streak.runs,
        })
        .collect()
}

/// A round that came back, of a cell that is an engine act: how long it took, in milliseconds, one value of the history
/// of the line a round of the cell's act is stopped at ([`act_line`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ActRound {
    /// Its cell, as `now` reads it on the flow installed: none where it has no id there, which keeps the round out of
    /// the history of every cell.
    pub cell: Option<CellId>,
    pub ms: u64,
}

/// The rounds of a work that came back, each with how long it took as the work's moments tell, less the time it waited
/// for its lot or the repository, which its limit did not judge either, and its cell as `now` reads it on the flow
/// installed, read from the whole of its records. A round that failed or was dropped with its run, as one stopped at
/// the line, is no measure of what is usual. The driver reads them from its [`Tally`] of the work; this reading of the
/// whole is what the tests hold the tally to.
#[cfg(test)]
pub(crate) fn act_rounds_read(work: &Work, now: &dyn Fn(&CellId) -> Option<CellId>) -> Vec<ActRound> {
    let r = &work.records;
    // How many rounds of each run began so far, which is the number of the round being read.
    let mut counted: std::collections::BTreeMap<RunId, usize> = std::collections::BTreeMap::new();
    let mut cells: std::collections::BTreeMap<RunId, &CellId> = std::collections::BTreeMap::new();
    for started in &r.started {
        cells.entry(started.run).or_insert(&started.cell);
    }
    // The returns of each run, in order, so that the nth round of a run is paired with its nth return.
    let mut returns: std::collections::BTreeMap<RunId, Vec<decide::Seq>> = std::collections::BTreeMap::new();
    for ended in &r.returned {
        returns.entry(ended.run).or_default().push(ended.at);
    }
    let mut out = Vec::new();
    for round in &r.rounds {
        let number = {
            let n = counted.entry(round.run).or_default();
            *n += 1;
            *n
        };
        // A round dropped with its run has nothing kept of what came back, and a failed one is no measure either.
        if matches!(
            work.back.get(&(round.run, number)).map(|back| &**back),
            None | Some(Back::Failed { .. })
        ) {
            continue;
        }
        let (Some(cell), Some(ended)) = (
            cells.get(&round.run),
            returns.get(&round.run).and_then(|e| e.get(number - 1)),
        ) else {
            continue;
        };
        let (Some(from), Some(to)) = (work.time_of(round.at), work.time_of(*ended)) else {
            continue;
        };
        // default: a round that waited for neither has no time kept of a wait.
        let waited = work.waited.get(&(round.run, number)).copied().unwrap_or(0);
        out.push(ActRound {
            cell: now(cell),
            ms: to.0.saturating_sub(from.0).saturating_sub(waited),
        });
    }
    out
}

/// The line a round of the cell's act is stopped at, in milliseconds: the line of the history of the cell's own rounds
/// ([`line`]), where at least `least` of them are history and their median is above nothing; none otherwise, so that a
/// cell with too short a history has no limit.
pub fn act_line(history: &[&ActRound], cell: &CellId, least: usize) -> Option<f64> {
    let own: Vec<f64> = (history.iter())
        .filter(|round| round.cell.as_ref() == Some(cell))
        .map(|round| round.ms as f64)
        .collect();
    judged(&own, &[], least, Scope::Cell, Scope::Flow).map(|line| line.value)
}

/// The most runs in a row of the cell, each dealing with nothing and asking for calls with no request new to its row
/// among them, that the history of such rows holds as usual: the whole number the line of the cell's own rows reaches
/// where at least `least` of them are history, else that of every row of the flow, at least one; none where fewer than
/// `least` of those are.
pub fn calls_line(history: &[&Streaked], cell: &CellId, least: usize) -> Option<decide::CallsLine> {
    let own: Vec<f64> = (history.iter())
        .filter(|s| s.cell.as_ref() == Some(cell))
        .map(|s| f64::from(s.runs))
        .collect();
    let every: Vec<f64> = history.iter().map(|s| f64::from(s.runs)).collect();
    let line = judged(&own, &every, least, Scope::Cell, Scope::Flow)?;
    Some(decide::CallsLine {
        allowed: line.value.floor().max(1.0) as u32,
        samples: line.samples as u32,
        whole_flow: line.scope == Scope::Flow,
    })
}

/// The lines a round of a cell is judged by, each none where too few rounds tell it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Lines {
    /// The rise of its first call's prompt over the session's last before the round.
    pub jump: Option<Line>,
    /// That rise for each character of the message the round was given.
    pub jump_per_char: Option<Line>,
    /// What it costs, in millionths of a dollar, among rounds on the same model.
    pub cost: Option<Line>,
    /// How long it takes, in milliseconds.
    pub time: Option<Line>,
    /// For the engine's own rounds: how long one test of the project's CI may run before it is stopped, in
    /// milliseconds, as the history of the project's merged checks says it ([`crate::timed::History::test_time`]).
    pub test_time: Option<f64>,
    /// For the engine's own rounds of an act that waits for no CI run: how long the round may run before it is stopped,
    /// in milliseconds, as the history of the cell's own rounds says it ([`act_line`]).
    pub act_time: Option<f64>,
    /// For the engine's own rounds: the merged checks of the project by machine, which the check before a merge judges
    /// the tests' times in by ([`crate::timed::slower`]).
    pub suites: Suites,
    /// For the engine's own rounds: what the readings on the heads of main say of each test and each named check of the
    /// project, which the check before a merge reads before it runs anything on main ([`crate::red_main::Known`]).
    pub on_main: Vec<crate::red_main::Known>,
    /// For the engine's own rounds: the machine the work's latest run of the fast or the full workflows was placed on,
    /// where the work's checkout and build are kept if it is the owner's ([`crate::Driver::built_on`]), which the check
    /// before a merge is placed by; none where the work has had no such run.
    pub built_on: Option<String>,
}

impl Lines {
    /// The lines of a round of the cell on the model, by the name of the model its program gives it
    /// ([`crate::Policy::model_of`]), from the history, a cell's own where at least `least` of its rounds tell it, else
    /// the flow's.
    pub fn of(history: &[Sample], cell: &CellId, model: &str, least: usize) -> Lines {
        Lines::of_refs(&history.iter().collect::<Vec<_>>(), cell, model, least)
    }

    /// [`Lines::of`] a history held by reference.
    pub fn of_refs(history: &[&Sample], cell: &CellId, model: &str, least: usize) -> Lines {
        let own: Vec<&Sample> = history
            .iter()
            .copied()
            .filter(|s| s.cell.as_ref() == Some(cell))
            .collect();
        let every: Vec<&Sample> = history.to_vec();
        let values = |of: &[&Sample], f: &dyn Fn(&Sample) -> Option<f64>| -> Vec<f64> {
            of.iter().filter_map(|s| f(s)).collect()
        };
        let whole = |f: &dyn Fn(&Sample) -> Option<f64>| {
            judged(&values(&own, f), &values(&every, f), least, Scope::Cell, Scope::Flow)
        };
        // A round some of whose cost is not known tells no cost.
        let on_model = |of: &[&Sample]| -> Vec<f64> {
            (of.iter())
                .filter(|s| s.model.as_deref() == Some(model))
                .filter(|s| !s.spent.took.unpriced)
                .map(|s| s.spent.took.usd_micros as f64)
                .collect()
        };
        Lines {
            jump: whole(&|s| s.jump().map(|j| j as f64)),
            jump_per_char: whole(&Sample::jump_per_char),
            cost: judged(&on_model(&own), &on_model(&every), least, Scope::Cell, Scope::Flow),
            time: whole(&|s| s.ms.map(|ms| ms as f64)),
            test_time: None,
            act_time: None,
            suites: Suites::default(),
            on_main: Vec::new(),
            built_on: None,
        }
    }
}

/// Values smallest first, each put in its place as it comes, so that a line reads them with no sort ([`Sorted`]).
#[derive(Clone, Debug, Default)]
struct Ranked(Vec<f64>);

impl Ranked {
    /// The value, put after every smaller one.
    fn add(&mut self, value: f64) {
        let place = self.0.partition_point(|v| v.total_cmp(&value).is_lt());
        self.0.insert(place, value);
    }
}

/// One kind of value of the rounds, or rows of runs, of a flow's history, smallest first: every one's, and each cell's
/// apart.
#[derive(Clone, Debug, Default)]
struct OfKind {
    every: Ranked,
    cells: BTreeMap<CellId, Ranked>,
}

impl OfKind {
    /// The value of a round or row of the cell, where it has one: none where the round does not tell it.
    fn add(&mut self, cell: Option<&CellId>, value: Option<f64>) {
        let Some(value) = value else {
            return;
        };
        self.every.add(value);
        if let Some(cell) = cell {
            self.cells.entry(cell.clone()).or_default().add(value);
        }
    }

    /// The line of the cell's own values, or of every one's ([`judged`]).
    fn judged(&self, cell: &CellId, least: usize) -> Option<Line> {
        // default: a cell with no value of this kind has none of its own, and is judged by every one's.
        let own = self.cells.get(cell).map_or(&[][..], |own| own.0.as_slice());
        judged_sorted(own, self.every.0.as_slice(), least, Scope::Cell, Scope::Flow)
    }
}

/// A flow's history kept in order as the rounds and rows of runs of its works end: each kind of value the lines of a
/// round are read from ([`Lines::of`]), how long each round that came back took ([`act_line`]) and how many runs each row
/// had ([`calls_line`]), smallest first, so that a line reads its places with no sort, and one more round adds its own
/// values alone. The driver keeps one for each flow, caught up with the tallies of the works on it.
#[derive(Clone, Debug, Default)]
pub struct InOrder {
    jump: OfKind,
    jump_per_char: OfKind,
    time: OfKind,
    /// What its rounds cost, of the rounds whose whole cost is known, by the model each ran on.
    cost: BTreeMap<String, OfKind>,
    /// How long each round that came back took, by its cell.
    acts: BTreeMap<CellId, Ranked>,
    /// How many runs each row of runs that asked for calls and dealt with nothing had.
    runs: OfKind,
}

impl InOrder {
    /// The rounds that are history, of a work's tally ([`Tally::samples`]), each value put in its place.
    pub fn add_samples(&mut self, samples: &[Sample]) {
        count_in_order(samples.len());
        for s in samples {
            let cell = s.cell.as_ref();
            self.jump.add(cell, s.jump().map(|j| j as f64));
            self.jump_per_char.add(cell, s.jump_per_char());
            self.time.add(cell, s.ms.map(|ms| ms as f64));
            // A round some of whose cost is not known tells no cost.
            if let Some(model) = s.model.as_ref().filter(|_| !s.spent.took.unpriced) {
                let cost = self.cost.entry(model.clone()).or_default();
                cost.add(cell, Some(s.spent.took.usd_micros as f64));
            }
        }
    }

    /// The rounds that came back, of a work's tally ([`Tally::act_rounds`]), each of a cell put in its place.
    pub fn add_act_rounds(&mut self, rounds: &[ActRound]) {
        count_in_order(rounds.len());
        for round in rounds {
            if let Some(cell) = &round.cell {
                self.acts.entry(cell.clone()).or_default().add(round.ms as f64);
            }
        }
    }

    /// The rows of runs, of a work's tally ([`Tally::streaks`]), each put in its place.
    pub fn add_streaks(&mut self, streaks: &[Streaked]) {
        count_in_order(streaks.len());
        for streak in streaks {
            self.runs.add(streak.cell.as_ref(), Some(f64::from(streak.runs)));
        }
    }

    /// The lines of a round of the cell on the model, as [`Lines::of`] draws them from the same rounds.
    pub fn lines(&self, cell: &CellId, model: &str, least: usize) -> Lines {
        Lines {
            jump: self.jump.judged(cell, least),
            jump_per_char: self.jump_per_char.judged(cell, least),
            cost: (self.cost.get(model)).and_then(|cost| cost.judged(cell, least)),
            time: self.time.judged(cell, least),
            ..Lines::default()
        }
    }

    /// The line a round of the cell's act is stopped at, as [`act_line`] draws it from the same rounds.
    pub fn act_line(&self, cell: &CellId, least: usize) -> Option<f64> {
        // default: a cell with no round that came back has no history, and so no line, as [`act_line`] gives.
        let own = self.acts.get(cell).map_or(&[][..], |own| own.0.as_slice());
        let none: &[f64] = &[];
        judged_sorted(own, none, least, Scope::Cell, Scope::Flow).map(|line| line.value)
    }

    /// The most runs in a row of the cell that ask for calls and deal with nothing, as [`calls_line`] draws it from the
    /// same rows.
    pub fn calls_line(&self, cell: &CellId, least: usize) -> Option<decide::CallsLine> {
        let line = self.runs.judged(cell, least)?;
        Some(decide::CallsLine {
            allowed: line.value.floor().max(1.0) as u32,
            samples: line.samples as u32,
            whole_flow: line.scope == Scope::Flow,
        })
    }
}

/// How many of the work's rounds that began were given what the round before handed in, sent back, as
/// [`Tally::sent_back`] gives it, read from the whole of the records.
#[cfg(test)]
pub(crate) fn sent_back_read(work: &Work) -> usize {
    let mut counted: BTreeMap<RunId, usize> = BTreeMap::new();
    (work.records.rounds.iter())
        .filter(|round| {
            let number = counted.entry(round.run).or_default();
            *number += 1;
            matches!(work.given.get(&(round.run, *number)), Some(work::Given::SentBack(_)))
        })
        .count()
}

/// Where each run's entries are in the lists of the work's records, as [`Tally::detail`] gives them, read from the whole
/// of the records, each run's line as `line_of` reads it of the cell of the run's first start, and each block's source
/// as `from` reads it; with the entries of the item's record found as a reading of the whole finds them: every write,
/// pause, letting go, cancel, end outside the engine and reopen by the rule of each, then sorted.
#[cfg(test)]
pub(crate) fn detail_read(
    work: &Work,
    line_of: &dyn Fn(&CellId) -> Option<String>,
    from: &dyn Fn(&decide::BlockId) -> Option<String>,
) -> Detail {
    let r = &work.records;
    let mut detail = Detail::default();
    let mut cells: BTreeMap<RunId, &CellId> = BTreeMap::new();
    for (j, s) in r.started.iter().enumerate() {
        detail.started.entry(s.run).or_insert(j);
        cells.entry(s.run).or_insert(&s.cell);
        detail.cell_starts.entry(s.cell.clone()).or_default().push(s.at);
    }
    for starts in detail.cell_starts.values_mut() {
        starts.sort();
    }
    for f in &r.finished {
        for write in f.writes.iter().filter(|write| !write.empty) {
            detail.take_writer(&write.block, cells.get(&f.run).copied());
        }
    }
    for w in r.written.iter().filter(|w| !w.empty) {
        let cell = asking_cell(work, w, from, &|run| cells.get(&run).copied());
        detail.take_writer(&w.block, cell.as_ref());
    }
    for (j, h) in r.halted.iter().enumerate() {
        detail.calls.entry(h.run).or_default().push(j);
    }
    for (j, d) in r.done.iter().enumerate() {
        detail.done.entry(d.halt).or_insert(j);
    }
    for (j, f) in r.finished.iter().enumerate() {
        detail.finished.entry(f.run).or_insert(j);
    }
    for (j, a) in r.abandoned.iter().enumerate() {
        detail.abandoned.entry(a.run).or_insert(j);
    }
    for (j, t) in work.ran.iter().enumerate() {
        detail.tries.entry((t.run, t.round)).or_default().push(j);
    }
    for (j, f) in work.filled.iter().enumerate() {
        detail.fills.entry((f.run, f.round, f.attempt)).or_default().push(j);
        for fill in &f.fills {
            if let work::Fill::Results(given) = fill {
                for halt in given {
                    detail.sent.entry(*halt).or_insert((f.run, f.round, f.attempt));
                }
            }
        }
    }
    for round in &r.rounds {
        if let Some(line) = cells.get(&round.run).and_then(|cell| line_of(cell)) {
            detail.line_rounds.entry(line).or_default().push((round.at, round.run));
        }
    }
    for (j, s) in work.sessions.iter().enumerate() {
        detail.line_sessions.entry(s.line.clone()).or_default().push((s.at, j));
    }
    for sessions in detail.line_sessions.values_mut() {
        sessions.sort_by_key(|(at, _)| *at);
    }
    for (j, w) in r.written.iter().enumerate() {
        match w.by {
            decide::Outsider::Person => detail.people.push((w.at, j)),
            decide::Outsider::Outside => detail.outside.entry(w.block.clone()).or_default().push((w.at, j)),
        }
    }
    detail.people.sort_by_key(|(at, _)| *at);
    for writes in detail.outside.values_mut() {
        writes.sort_by_key(|(at, _)| *at);
    }
    let ends: Vec<(decide::Seq, RunId)> = (r.finished.iter().map(|f| (f.at, f.run)))
        .chain(r.abandoned.iter().map(|a| (a.at, a.run)))
        .collect();
    detail.take_doings(doings_of(work, &r.halted, &r.finished), &ends);
    let reopened: BTreeSet<decide::Seq> = r.reopens.iter().copied().collect();
    let mut record: Vec<(decide::Seq, ByAPerson)> = Vec::new();
    for (j, written) in r.written.iter().enumerate() {
        if written_by_a_person(work, written, from) {
            record.push((written.at, ByAPerson::Wrote(j)));
        }
    }
    for (j, pause) in r.pauses.iter().enumerate() {
        if pause_by_a_person(pause, &|at| reopened.contains(&at)) {
            record.push((pause.at, ByAPerson::Pause(j)));
        } else if let (true, Some(time)) = (
            pause.paused && pause.by == decide::Pauser::Engine,
            work.time_of(pause.at),
        ) {
            detail.engine_pauses.push((time.0, pause.at, j));
        }
    }
    record.extend(
        r.owner_wait_withdrawals
            .iter()
            .enumerate()
            .map(|(j, e)| (e.at, ByAPerson::OwnerWaitWithdrawal(j))),
    );
    record.extend((r.let_go.iter().enumerate()).map(|(j, e)| (e.at, ByAPerson::LetGo(j))));
    record.extend((r.exchange_releases.iter().enumerate()).map(|(j, e)| (e.at, ByAPerson::ReleaseExchange(j))));
    record.extend((r.cancels.iter().enumerate()).map(|(j, at)| (*at, ByAPerson::Cancel(j))));
    record.extend((r.outside_merges.iter().enumerate()).map(|(j, e)| (e.at, ByAPerson::MergedOutside(j))));
    record.extend((r.reopens.iter().enumerate()).map(|(j, at)| (*at, ByAPerson::Reopen(j))));
    record.extend(
        work.sessions
            .iter()
            .enumerate()
            .filter(|(_, s)| s.why == Why::Architect)
            .map(|(j, s)| (s.at, ByAPerson::Session(j))),
    );
    for (at, by) in record {
        match work.time_of(at) {
            Some(time) => detail.record.push((time.0, at, by)),
            // default: the first fault by its place is kept, as the tally keeps it.
            None => detail.record_fault = Some(detail.record_fault.map_or(at, |was| was.min(at))),
        }
    }
    detail.record.sort_unstable();
    detail.engine_pauses.sort_unstable();
    detail
}

/// Each cell's runs that finished, as [`Tally::finished`] gives them, read from the whole of the records.
#[cfg(test)]
pub(crate) fn finished_read(work: &Work) -> BTreeMap<CellId, Finished> {
    let mut cells: BTreeMap<RunId, &CellId> = BTreeMap::new();
    for started in &work.records.started {
        cells.entry(started.run).or_insert(&started.cell);
    }
    let mut runs: BTreeSet<RunId> = BTreeSet::new();
    let mut finished: BTreeMap<CellId, Finished> = BTreeMap::new();
    for f in &work.records.finished {
        if let (true, Some(cell)) = (runs.insert(f.run), cells.get(&f.run)) {
            let kept = (finished.entry((*cell).clone())).or_insert(Finished {
                count: 0,
                latest: f.run,
            });
            kept.count += 1;
            kept.latest = kept.latest.max(f.run);
        }
    }
    finished
}

/// What a work has spent in all, in millionths of a dollar, its keep-warm pings and its forks with its rounds, and how
/// long its rounds have taken in all, in milliseconds, as its records say, read from the whole of them. A call whose
/// cost is not known counts as what is known of it. The driver reads them from its [`Tally`] of a work it holds
/// ([`Tally::totals`]).
pub fn totals(work: &Work) -> (f64, f64) {
    let beside: u64 = (work.spent_beside_rounds().iter())
        .map(|call| call.spent.took.usd_micros)
        .sum();
    let spent: u64 = work.spent.values().map(|s| s.took.usd_micros).sum::<u64>() + beside;
    let r = &work.records;
    let mut ms = 0u64;
    let mut counted: Vec<RunId> = Vec::new();
    for round in &r.rounds {
        counted.push(round.run);
        let k = counted.iter().filter(|x| **x == round.run).count();
        let ended = (r.returned.iter()).filter(|e| e.run == round.run).nth(k - 1);
        if let Some(ended) = ended
            && let (Some(from), Some(to)) = (work.time_of(round.at), work.time_of(ended.at))
        {
            ms += to.0.saturating_sub(from.0);
        }
    }
    (spent as f64, ms as f64)
}

impl Sample {
    /// How far its first call's prompt rose over the session's last before the round, where the records tell; none for
    /// a round that began its session.
    fn jump(&self) -> Option<u64> {
        Some(self.measures.first_context?.saturating_sub(self.before?))
    }

    /// The rise for each character of its message.
    fn jump_per_char(&self) -> Option<f64> {
        let jump = self.jump()? as f64;
        (self.measures.given > 0).then_some(jump / self.measures.given as f64)
    }
}

/// The prompt the session that the round of this number of the run, on the line, runs in had last before the round,
/// in tokens: the context of the latest of the session's earlier rounds and keep-warm pings that tells one. None where
/// the round begins its session, or nothing before it in the session tells its context.
pub fn last_prompt(flow: &Compiled, work: &Work, line: &str, run: RunId, number: usize) -> Option<u64> {
    let line_of = |cell: &CellId| (flow.cells.iter()).find(|c| c.id == *cell).and_then(|c| c.line.clone());
    last_prompt_by(&line_of, work, line, run, number)
}

/// The prompt the session of the round had last before it ([`last_prompt`]), the line of each run's cell as `line_of`
/// tells it, of the version the work ran on.
pub(crate) fn last_prompt_by(
    line_of: &dyn Fn(&CellId) -> Option<String>,
    work: &Work,
    line: &str,
    run: RunId,
    number: usize,
) -> Option<u64> {
    let on_line = |r: RunId, _: usize| {
        let cell = work.records.started.iter().find(|s| s.run == r).map(|s| &s.cell);
        cell.and_then(line_of).as_deref() == Some(line)
    };
    let (session, begins) = work::sessions::of_round(work, line, on_line, run, number);
    if begins {
        return None;
    }
    context_before(line_of, work, line, session, work::sessions::start(work, run, number))
}

/// The context of the line's session of this number as it last told one before this place, in tokens: that of the
/// latest of its rounds begun and ended before it, and of its keep-warm pings before it, that tells one, the line of
/// each run's cell as `line_of` tells it. None where none does.
pub fn context_before(
    line_of: &dyn Fn(&CellId) -> Option<String>,
    work: &Work,
    line: &str,
    session: u32,
    at: decide::Seq,
) -> Option<u64> {
    let on_line = |r: RunId| {
        let cell = work.records.started.iter().find(|s| s.run == r).map(|s| &s.cell);
        cell.and_then(line_of).as_deref() == Some(line)
    };
    let r = &work.records;
    let mut latest: Option<(decide::Seq, u64)> = None;
    let mut counted: Vec<RunId> = Vec::new();
    for round in &r.rounds {
        counted.push(round.run);
        let k = counted.iter().filter(|x| **x == round.run).count();
        if !on_line(round.run) {
            continue;
        }
        let began = work::sessions::start(work, round.run, k);
        let ended = (r.returned.iter()).filter(|e| e.run == round.run).nth(k - 1);
        let (Some(ended), Some(context)) = (ended, work.spent.get(&(round.run, k)).and_then(|s| s.context_tokens))
        else {
            continue;
        };
        if began < at && ended.at < at && work::sessions::number_at(work, line, began) == session {
            latest = latest.max(Some((ended.at, context)));
        }
    }
    for ping in work
        .pinged
        .iter()
        .filter(|p| p.line == line && p.session == session && p.at < at)
    {
        if let Some(context) = ping.spent.context_tokens {
            latest = latest.max(Some((ping.at, context)));
        }
    }
    latest.map(|(_, context)| context)
}

/// What the latest of the earlier rounds of the session that the round of this number of the run, on the line, runs
/// in came back with, where one came back with anything: the session has held it only since that round, and the round
/// is given it beside its message. None where the round begins its session.
pub fn last_return<'a>(flow: &Compiled, work: &'a Work, line: &str, run: RunId, number: usize) -> Option<&'a Back> {
    let on_line = |r: RunId, _: usize| line_of_run(flow, work, r) == Some(line);
    let (session, begins) = work::sessions::of_round(work, line, on_line, run, number);
    if begins {
        return None;
    }
    let at = work::sessions::start(work, run, number);
    let r = &work.records;
    let mut latest: Option<(decide::Seq, &Back)> = None;
    let mut counted: Vec<RunId> = Vec::new();
    for round in &r.rounds {
        counted.push(round.run);
        let k = counted.iter().filter(|x| **x == round.run).count();
        if !on_line(round.run, k) {
            continue;
        }
        let began = work::sessions::start(work, round.run, k);
        let ended = (r.returned.iter()).filter(|e| e.run == round.run).nth(k - 1);
        let (Some(ended), Some(back)) = (ended, work.back.get(&(round.run, k)).map(|back| &**back)) else {
            continue;
        };
        if matches!(back, Back::Failed { .. }) {
            continue;
        }
        if began < at
            && ended.at < at
            && work::sessions::number_at(work, line, began) == session
            && latest.is_none_or(|(was, _)| was < ended.at)
        {
            latest = Some((ended.at, back));
        }
    }
    latest.map(|(_, back)| back)
}

/// The line of the run's cell.
fn line_of_run<'a>(flow: &'a Compiled, work: &Work, run: RunId) -> Option<&'a str> {
    let started = work.records.started.iter().find(|s| s.run == run)?;
    (flow.cells.iter())
        .find(|c| c.id == started.cell)
        .and_then(|c| c.line.as_deref())
}

#[cfg(test)]
mod tests {
    use work::Took;

    use super::*;

    #[test]
    fn what_a_work_has_spent_in_all_counts_its_rounds_its_pings_and_its_forks() {
        let mut work = Work::default();
        let cost = |usd_micros| work::Spent {
            took: work::Took {
                usd_micros,
                ..work::Took::NOTHING
            },
            ..work::Spent::NOTHING
        };
        work.spent.insert((decide::RunId(1), 1), cost(1_000_000));
        work.pinged.push(work::Pinged {
            at: decide::Seq(5),
            line: "engineer".to_string(),
            session: 0,
            spent: cost(20_000),
            failed: None,
        });
        assert_eq!(totals(&work).0, 1_020_000.0);
        work.forked.push(work::Forked {
            reading: None,
            at: decide::Seq(6),
            run: decide::RunId(1),
            round: 1,
            took: work::Took {
                usd_micros: 300_000,
                ..work::Took::NOTHING
            },
        });
        assert_eq!(totals(&work).0, 1_320_000.0, "a fork counts in what the work spent");
    }

    #[test]
    fn a_line_stands_past_what_is_left_of_the_history_by_as_much_as_that_is_past_the_median() {
        assert_eq!(
            line(&[1.0, 2.0, 3.0, 10.0]),
            Some(3.5),
            "the largest of four is set aside"
        );
        assert_eq!(line(&[4.0]), Some(4.0));
        assert_eq!(line(&[]), None);
        let twenty_one: Vec<f64> = (1..=21).map(f64::from).collect();
        assert_eq!(line(&twenty_one), Some(2.0 * 19.0 - 11.0), "two of 21 are set aside");
    }

    #[test]
    fn no_one_extreme_value_moves_a_line() {
        let usual: Vec<f64> = (1..=19).map(f64::from).collect();
        let with = |extreme: f64| {
            let mut values = usual.clone();
            values.push(extreme);
            line(&values)
        };
        assert_eq!(with(10_000.0), with(10_000_000.0));
        assert_eq!(with(10_000.0), Some(2.0 * 19.0 - 10.5));
    }

    #[test]
    fn a_cells_own_rounds_give_its_line_once_there_are_enough_of_them_with_a_scale() {
        let own = [1.0, 2.0, 3.0];
        let any = [1.0, 2.0, 3.0, 50.0];
        let line = judged(&own, &any, 3, Scope::Cell, Scope::Flow).unwrap();
        assert_eq!((line.value, line.samples, line.scope), (2.0, 3, Scope::Cell));
        let line = judged(&own[..2], &any, 3, Scope::Cell, Scope::Flow).unwrap();
        assert_eq!(line.scope, Scope::Flow, "too few of its own");
        let nothing = [0.0, 0.0, 0.0];
        let line = judged(&nothing, &any, 3, Scope::Cell, Scope::Flow).unwrap();
        assert_eq!(line.scope, Scope::Flow, "its own have no scale");
        assert!(judged(&own[..2], &any[..2], 3, Scope::Cell, Scope::Flow).is_none());
        assert!(
            judged(&[], &nothing, 3, Scope::Cell, Scope::Flow).is_none(),
            "nothing at all"
        );
    }

    /// A round of the cell on the model, whose context grew by `added` over `calls` calls, which cost `usd` millionths
    /// of a dollar and began with a prompt `before` past the session's last.
    fn sample(cell: &str, model: &str, calls: u32, added: u64, usd: u64) -> Sample {
        Sample {
            at: decide::Seq(1),
            ended: Some(work::Time(1)),
            cell: Some(CellId::from(cell)),
            line: Some("engineer".to_string()),
            measures: Measures {
                model_calls: calls,
                added,
                first_context: Some(1_100),
                given: 50,
                ..Measures::default()
            },
            spent: Spent {
                took: Took {
                    usd_micros: usd,
                    ..Took::NOTHING
                },
                context_tokens: Some(added + 1_000),
                ..Spent::NOTHING
            },
            model: Some(model.to_string()),
            ms: Some(60_000),
            before: Some(1_000),
        }
    }

    fn streaked(cell: &str, runs: u32) -> Streaked {
        Streaked {
            at: decide::Seq(1),
            cell: Some(CellId::from(cell)),
            runs,
        }
    }

    #[test]
    fn the_limit_of_calls_is_the_line_of_the_cells_own_rows_else_the_flows_and_none_for_too_few() {
        // 19 rows of the cell `build`: one run to a row, 18 times, and one row of 900 that no line follows.
        let mut rows: Vec<Streaked> = (0..18).map(|_| streaked("build", 1)).collect();
        rows.push(streaked("build", 900));
        let refs: Vec<&Streaked> = rows.iter().collect();
        let line = calls_line(&refs, &CellId::from("build"), 19).expect("a line of its own rows");
        assert_eq!(
            (line.allowed, line.samples, line.whole_flow),
            (1, 19, false),
            "the largest of the 19 is set aside, and the line stands at one"
        );
        // Another cell has too few of its own rows, and is judged by the flow's.
        let line = calls_line(&refs, &CellId::from("plan"), 19).expect("a line of the flow's rows");
        assert_eq!((line.allowed, line.samples, line.whole_flow), (1, 19, true));
        assert_eq!(
            calls_line(&refs[..18], &CellId::from("plan"), 19),
            None,
            "fewer rows than are needed"
        );
    }

    /// What came back of a round: a return, or a failure in passing.
    fn back_of(returned: bool) -> Back {
        if returned {
            Back::Returned {
                dealt_with: Vec::new(),
                handed: Vec::new(),
                asks: Vec::new(),
                found: Vec::new(),
                said: Default::default(),
                engine: Vec::new(),
                waits_for: None,
                read: Vec::new(),
                seen: Vec::new(),
                protected: Default::default(),
                expected: Default::default(),
                protected_reasons: Default::default(),
            }
        } else {
            Back::Failed {
                why: "the host did not answer".to_string(),
                failure: Failure::Passing,
                resets: None,
                hindrance: None,
            }
        }
    }

    /// A work whose runs each began one round at the places and times given, and whose round came back as it says:
    /// `Some(true)` returned, `Some(false)` failed, none still under way. Each entry is a run of the cell, the time the
    /// round began, and how many milliseconds it took.
    fn rounds_of(cell: &str, rounds: &[(u64, u64, Option<bool>)]) -> Work {
        let mut work = Work::default();
        let mut place = 1u64;
        for (n, (began, took, back)) in rounds.iter().enumerate() {
            let run = RunId(n as u64 + 1);
            let mut moment = |place: u64, time: u64| {
                work.moments.push(work::Moment {
                    from: decide::Seq(place),
                    at: work::Time(time),
                    launch: None,
                    applied: None,
                })
            };
            work.records.push_started(decide::Started {
                run,
                cell: CellId::from(cell),
                at: decide::Seq(place),
                because: Vec::new(),
                basis: Default::default(),
            });
            work.records.push_rounds(decide::Round {
                run,
                at: decide::Seq(place + 1),
            });
            moment(place, *began);
            if let Some(returned) = back {
                work.records.push_returned(decide::Returned {
                    run,
                    at: decide::Seq(place + 2),
                    ended: decide::Ending::CameBack,
                    calls_line: None,
                });
                moment(place + 2, began + took);
                let kept = back_of(*returned);
                work.back.insert((run, 1), kept.into());
            }
            place += 3;
        }
        work
    }

    #[test]
    fn a_round_of_an_act_is_history_by_how_long_it_took_only_where_it_came_back() {
        let work = rounds_of(
            "merge",
            &[
                (1_000, 40, Some(true)),
                (2_000, 70, Some(false)),
                (3_000, 90, None),
                (4_000, 55, Some(true)),
            ],
        );
        let read = act_rounds_read(&work, &|cell| Some(cell.clone()));
        let merge = Some(CellId::from("merge"));
        assert_eq!(
            read,
            vec![
                ActRound {
                    cell: merge.clone(),
                    ms: 40
                },
                ActRound { cell: merge, ms: 55 },
            ],
            "a round that failed, as one stopped at the line does, and one under way are no measure of what is usual"
        );
        let gone = act_rounds_read(&work, &|_| None);
        assert!(
            gone.iter().all(|round| round.cell.is_none()),
            "a cell the flow installed lacks is the flow's alone"
        );
    }

    // A run whose first round failed and whose second, tried again, came back: each round is measured by its own return,
    // and only the second is history. Fails where a round is paired with the first return of its run, or with the wrong
    // one.
    #[test]
    fn the_second_round_of_a_run_is_measured_by_its_own_return_and_a_failed_first_round_is_no_history() {
        let mut work = Work::default();
        let run = RunId(1);
        let at = |n: u64| decide::Seq(n);
        work.records.push_started(decide::Started {
            run,
            cell: CellId::from("merge"),
            at: at(1),
            because: Vec::new(),
            basis: Default::default(),
        });
        // The first round began at 1,000 ms and failed at 1,040; the second began at 2,000 and came back at 2,090.
        for (round, returned, began, ended) in [(2, 3, 1_000, 1_040), (5, 6, 2_000, 2_090)] {
            work.records.push_rounds(decide::Round { run, at: at(round) });
            work.records.push_returned(decide::Returned {
                run,
                at: at(returned),
                ended: decide::Ending::CameBack,
                calls_line: None,
            });
            for (place, time) in [(round, began), (returned, ended)] {
                work.moments.push(work::Moment {
                    from: at(place),
                    at: work::Time(time),
                    launch: None,
                    applied: None,
                });
            }
        }
        work.back.insert((run, 1), back_of(false).into());
        work.back.insert((run, 2), back_of(true).into());
        let read = act_rounds_read(&work, &|cell| Some(cell.clone()));
        assert_eq!(
            read,
            vec![ActRound {
                cell: Some(CellId::from("merge")),
                ms: 90
            }]
        );
    }

    // A round of the merge that waited for the other works of its lot is history by its own time alone, the time its
    // limit judged: the wait kept with its return is taken out, and a round that waited for none is as long as it took.
    // Fails where the history takes a round's wait for its lot as its own time, which would draw the line of the act
    // from what the limit does not judge.
    #[test]
    fn a_round_that_waited_for_its_lot_is_history_by_its_time_without_the_wait() {
        let mut work = rounds_of("merge", &[(1_000, 9_040, Some(true)), (20_000, 55, Some(true))]);
        work.waited.insert((RunId(1), 1), 9_000);
        let read = act_rounds_read(&work, &|cell| Some(cell.clone()));
        let ms: Vec<u64> = read.iter().map(|round| round.ms).collect();
        assert_eq!(ms, [40, 55]);
        let mut tally = Tally::default();
        agrees(
            &mut tally,
            &work,
            "1",
            &|cell| Some(cell.clone()),
            "a round that waited for its lot",
        );
    }

    #[test]
    fn the_line_a_round_of_an_act_is_stopped_at_is_the_line_of_its_cells_own_rounds_and_none_for_too_few() {
        let round = |cell: &str, ms| ActRound {
            cell: Some(CellId::from(cell)),
            ms,
        };
        // 19 rounds of the cell `merge`: 18 that took 100 milliseconds and one that took 900,000, which no line follows.
        let mut rounds: Vec<ActRound> = (0..18).map(|_| round("merge", 100)).collect();
        rounds.push(round("merge", 900_000));
        rounds.push(round("deliver", 50_000));
        let refs: Vec<&ActRound> = rounds.iter().collect();
        let merge = CellId::from("merge");
        assert_eq!(
            act_line(&refs, &merge, 19),
            Some(100.0),
            "the largest of the 19 is set aside"
        );
        assert_eq!(
            act_line(&refs[..18], &merge, 19),
            None,
            "18 rounds are fewer than a line is drawn from"
        );
        assert_eq!(
            act_line(&refs, &CellId::from("deliver"), 19),
            None,
            "a cell's line is drawn from its own rounds, never from another cell's"
        );
        let instant: Vec<ActRound> = (0..19).map(|_| round("merge", 0)).collect();
        let refs: Vec<&ActRound> = instant.iter().collect();
        assert_eq!(
            act_line(&refs, &merge, 19),
            None,
            "rounds that took no time give no scale to a line"
        );
    }

    // A cell that got slower raises its line only once its slow rounds are more than the top one in twenty of its whole
    // history and the one value past it: with so many fast rounds already, that takes more slow rounds than a short
    // history needs. The limit of a round of an act grows with its tries meanwhile, so that a slow round succeeds.
    #[test]
    fn a_cells_line_rises_after_so_many_slow_rounds_as_the_size_of_its_history_makes_it() {
        let rounds = |fast: usize, slow: usize| -> Vec<ActRound> {
            let round = |ms| ActRound {
                cell: Some(CellId::from("merge")),
                ms,
            };
            (0..fast)
                .map(|_| round(100))
                .chain((0..slow).map(|_| round(250)))
                .collect()
        };
        let merge = CellId::from("merge");
        let line = |fast, slow| {
            let rounds = rounds(fast, slow);
            let refs: Vec<&ActRound> = rounds.iter().collect();
            act_line(&refs, &merge, 19)
        };
        assert_eq!(
            line(400, 22),
            Some(100.0),
            "22 of 422: the 22nd largest is still a fast round"
        );
        assert_eq!(
            line(400, 23),
            Some(400.0),
            "23 of 423: twice the slow one, past the median"
        );
        assert_eq!(line(20, 2), Some(100.0), "2 of 22");
        assert_eq!(line(20, 3), Some(400.0), "3 of 23");
    }

    // A round given no message has no jump for each character, so it gives no value to that line.
    #[test]
    fn a_round_given_no_message_gives_no_jump_per_character() {
        let mut none = sample("plan", "opus", 3, 100, 10);
        none.measures.given = 0;
        assert_eq!(none.jump_per_char(), None);
        let history: Vec<Sample> = (0..19).map(|_| none.clone()).collect();
        let lines = Lines::of(&history, &CellId::from("plan"), "opus", 19);
        assert!(lines.jump.is_some(), "the line of the jump stands");
        assert_eq!(lines.jump_per_char, None);
    }

    #[test]
    fn a_rounds_lines_are_its_cells_and_its_cost_is_judged_among_rounds_on_its_model() {
        let history = vec![
            sample("plan", "opus", 3, 100, 10),
            sample("plan", "opus", 5, 200, 20),
            sample("plan", "sonnet", 4, 300, 1),
            sample("build", "opus", 9, 9_000, 90),
        ];
        let lines = Lines::of(&history, &CellId::from("plan"), "opus", 3);
        let cost = lines.cost.expect("a line of cost");
        assert_eq!(
            (cost.samples, cost.scope),
            (3, Scope::Flow),
            "two of its own on the model are too few"
        );
        let jump = lines.jump.expect("a line of the jump");
        assert_eq!((jump.value, jump.samples, jump.scope), (100.0, 3, Scope::Cell));
        assert_eq!(
            lines.jump_per_char.expect("a line of the jump per character").value,
            2.0
        );
        // A cell with too few rounds of its own is judged by the flow's.
        let build = Lines::of(&history, &CellId::from("build"), "opus", 3);
        assert_eq!(build.jump.expect("the flow's line").scope, Scope::Flow);
    }

    /// The runs abandoned for the guard, as the tally keeps them, read from the whole of the records: each with its time,
    /// in the order of the times, its last round the count of its rounds begun.
    fn guarded_read(work: &Work) -> Vec<Guarded> {
        let mut all: Vec<Guarded> = (work.records.abandoned.iter())
            .filter(|a| a.guarded)
            .filter_map(|a| {
                let at = work.time_of(a.at)?;
                let round = (work.records.rounds.iter()).filter(|r| r.run == a.run).count();
                Some(Guarded {
                    at: at.0,
                    run: a.run,
                    round,
                })
            })
            .collect();
        all.sort_by_key(|g| g.at);
        all
    }

    /// What each of the work's rounds that came back, keep-warm pings and forks cost, with when it ended, read from the
    /// whole of its records, in the order of their times and costs: what the tally's spends are held to.
    fn spends_read(work: &Work) -> Vec<Spend> {
        let mut all = Vec::new();
        let mut add = |ended: Option<work::Time>, took: &Took| {
            if let Some(ended) = ended {
                all.push(Spend {
                    ended: ended.0,
                    usd_micros: took.usd_micros,
                    unpriced: took.unpriced,
                });
            }
        };
        let mut returns: BTreeMap<RunId, usize> = BTreeMap::new();
        for ended in &work.records.returned {
            let number = returns.entry(ended.run).or_default();
            *number += 1;
            if let Some(spent) = work.spent.get(&(ended.run, *number)) {
                add(work.time_of(ended.at), &spent.took);
            }
        }
        for ping in &work.pinged {
            add(work.time_of(ping.at), &ping.spent.took);
        }
        for fork in &work.forked {
            add(work.time_of(fork.at), &fork.took);
        }
        all.sort_by_key(|spend| (spend.ended, spend.usd_micros, spend.unpriced));
        all
    }

    // What a work spent over the last 24 hours is read from the spends of those hours alone, and judged by the line of
    // its own past days, back four weeks, each a whole day since the work was added: fails where a spend at a day's edge
    // is counted in both days, a day before the work was added is judged by, or too few days give a line.
    #[test]
    fn what_a_work_spent_over_the_last_24_hours_is_judged_by_its_own_past_days() {
        let now = work::Time(100 * DAY_MS);
        let took = |usd_micros: u64, unpriced: bool| Took {
            usd_micros,
            unpriced,
            ..Took::NOTHING
        };
        let mut tally = Tally::default();
        // A dollar in the middle of each of the forty days before the last 24 hours, and two dollars in them.
        for k in 1..=40 {
            keep_spend(
                &mut tally.spends,
                Some(work::Time(now.0 - k * DAY_MS - DAY_MS / 2)),
                &took(1_000_000, false),
            );
        }
        keep_spend(
            &mut tally.spends,
            Some(work::Time(now.0 - DAY_MS / 2)),
            &took(2_000_000, false),
        );
        // Fifty cents at the very start of the last 24 hours, which is the end of the day before them.
        keep_spend(
            &mut tally.spends,
            Some(work::Time(now.0 - DAY_MS)),
            &took(500_000, false),
        );
        let lately = tally.lately(now, work::Time(0), Some(HISTORY_SAMPLES));
        assert_eq!((lately.usd_micros, lately.unpriced), (2_000_000, false));
        let line = lately.line.expect("four weeks of past days give a line");
        // 27 days of a dollar and one of a dollar fifty: two set aside, the line stands at a dollar.
        assert_eq!((line.value, line.samples, line.scope), (1_000_000.0, 28, Scope::Days));
        assert!(lately.past(), "two dollars is past the line of a dollar");
        assert_eq!(lately.days, 28);
        // It next changes with nothing recorded as the two dollars leave the last 24 hours, half a day on, and the
        // dollars of the past days each leave theirs then too; not before.
        assert_eq!(lately.until, Some(work::Time(now.0 + DAY_MS / 2)));
        let until = work::Time(now.0 + DAY_MS / 2);
        let just_before = tally.lately(work::Time(until.0 - 1), work::Time(0), Some(HISTORY_SAMPLES));
        assert_eq!(
            (just_before.usd_micros, just_before.line),
            (lately.usd_micros, lately.line),
            "nothing changes before it"
        );
        let then = tally.lately(until, work::Time(0), Some(HISTORY_SAMPLES));
        assert_eq!(then.usd_micros, 0, "at it, the two dollars have left the last 24 hours");
        // With no policy nothing judges it.
        let unjudged = tally.lately(now, work::Time(0), None);
        assert_eq!((unjudged.line, unjudged.least, unjudged.days), (None, None, 28));
        // Ten days after the work was added, nine whole past days are too few to judge by.
        let young = tally.lately(now, work::Time(now.0 - 10 * DAY_MS), Some(HISTORY_SAMPLES));
        assert_eq!((young.usd_micros, young.line, young.days), (2_000_000, None, 9));
        assert!(!young.past(), "with no line, nothing is far above it");
        // Its tenth past day becomes whole eleven days after it was added, a day from now; a spend crosses an edge first.
        assert_eq!(young.until, Some(work::Time(now.0 + DAY_MS / 2)));
        // A cost not known in the last 24 hours says so.
        keep_spend(&mut tally.spends, Some(work::Time(now.0 - 10)), &took(0, true));
        assert!(tally.lately(now, work::Time(0), Some(HISTORY_SAMPLES)).unpriced);
        // Days of nothing give no line.
        let mut idle = Tally::default();
        keep_spend(&mut idle.spends, Some(work::Time(now.0 - 5)), &took(3_000_000, false));
        assert_eq!(idle.lately(now, work::Time(0), Some(HISTORY_SAMPLES)).line, None);
        // Idle on most days, it is judged by the days it spent on all the same: five days of a dollar among 28 give a
        // line of two dollars, which three dollars is past.
        for k in 1..=5 {
            keep_spend(
                &mut idle.spends,
                Some(work::Time(now.0 - k * DAY_MS - DAY_MS / 2)),
                &took(1_000_000, false),
            );
        }
        let rare = idle.lately(now, work::Time(0), Some(HISTORY_SAMPLES));
        assert_eq!(
            rare.line.map(|line| (line.value, line.scope)),
            Some((2_000_000.0, Scope::Days))
        );
        assert!(rare.past());
    }

    // The runs abandoned for the guard over the last 24 hours are counted, the latest three given, the latest first, and
    // the next time it changes with nothing recorded is when the earliest of them leaves the 24 hours: fails where one
    // from before the 24 hours is counted, or the time it changes at misses one leaving.
    #[test]
    fn the_runs_abandoned_for_the_guard_over_the_last_24_hours_are_counted_and_the_latest_three_given() {
        let now = work::Time(10 * DAY_MS);
        let mut tally = Tally::default();
        for (k, at) in [
            now.0 - DAY_MS - 1,
            now.0 - DAY_MS + 5,
            now.0 - 300,
            now.0 - 200,
            now.0 - 100,
        ]
        .into_iter()
        .enumerate()
        {
            let one = Guarded {
                at,
                run: RunId(k as u64 + 1),
                round: 2,
            };
            keep_guarded(&mut tally.guarded, one);
        }
        let lately = tally.lately(now, work::Time(0), None);
        assert_eq!(lately.guarded, 4, "the one from before the 24 hours is not counted");
        let runs: Vec<u64> = lately.latest_guarded.iter().map(|g| g.run.0).collect();
        assert_eq!(runs, [5, 4, 3]);
        assert_eq!(
            lately.until,
            Some(work::Time(now.0 + 5)),
            "when run 2 leaves the 24 hours"
        );
        let later = tally.lately(work::Time(now.0 + 5), work::Time(0), None);
        assert_eq!(later.guarded, 3);
        assert_eq!(Tally::default().lately(now, work::Time(0), None).guarded, 0);
    }

    /// The line of each cell of the works the tally's tests build: `plan` and `build` run on the line `engineer`,
    /// `review` on `reviewer`, and `merge`, an act of the engine, on none.
    fn line_of_cell(cell: &CellId) -> Option<String> {
        match cell.as_str() {
            "plan" | "build" => Some("engineer".to_string()),
            "review" => Some("reviewer".to_string()),
            _ => None,
        }
    }

    /// The model a try ran on, by the name it recorded.
    fn as_named(_: &str, model: &str) -> String {
        model.to_string()
    }

    /// The source each block of the works the tally's tests build is written from outside by: `words` the owner's
    /// words, `answers` a cell's questions and the owner's answers; `main` and `plan_words` other sources.
    fn from_of_block(block: &decide::BlockId) -> Option<String> {
        match block.as_str() {
            "words" => Some(flow::WORDS.to_string()),
            "answers" => Some(flow::ANSWER.to_string()),
            "main" | "plan_words" => Some("main".to_string()),
            _ => None,
        }
    }

    /// A work built one entry at a time, each at the next place and its own moment, a second after the one before.
    #[derive(Default)]
    struct Grown {
        work: Work,
        place: u64,
    }

    impl Grown {
        /// The next place, in the moment of the place before it: an entry the same step added.
        fn in_step(&mut self) -> decide::Seq {
            self.place += 1;
            decide::Seq(self.place)
        }

        /// The next place, with a moment of its own.
        fn next(&mut self) -> decide::Seq {
            self.place += 1;
            self.work.moments.push(work::Moment {
                from: decide::Seq(self.place),
                at: work::Time(1_000 * self.place),
                launch: None,
                applied: None,
            });
            decide::Seq(self.place)
        }

        fn start(&mut self, run: u64, cell: &str) {
            let at = self.next();
            self.work.records.push_started(decide::Started {
                run: RunId(run),
                cell: CellId::from(cell),
                at,
                because: Vec::new(),
                basis: Default::default(),
            });
        }

        /// A round of the run begins, its try on the model, with these measures where it was measured.
        fn round(&mut self, run: u64, model: &str, measures: Option<Measures>) {
            let at = self.next();
            let run = RunId(run);
            self.work.records.push_rounds(decide::Round { run, at });
            let number = self.work.records.rounds.iter().filter(|r| r.run == run).count();
            // A run's first round is given its task, and each after it what the round before handed in, sent back.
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
            if let Some(measures) = measures {
                let at = self.next();
                self.work.measured.push(work::Measured {
                    at,
                    run,
                    round: number,
                    attempt: 1,
                    measures,
                });
            }
        }

        /// The run's latest round comes back, having spent this, with what came back of it, as the engine records them
        /// together.
        fn back(&mut self, run: u64, spent: Option<Spent>, back: Option<Back>) {
            let at = self.next();
            let run = RunId(run);
            self.work.records.push_returned(decide::Returned {
                run,
                at,
                ended: decide::Ending::CameBack,
                calls_line: None,
            });
            let number = self.work.records.returned.iter().filter(|r| r.run == run).count();
            if let Some(spent) = spent {
                self.work.spent.insert((run, number), spent);
            }
            if let Some(back) = back {
                self.work.back.insert((run, number), back.into());
            }
        }

        /// The run asks for a call, as its round comes back.
        fn call(&mut self, run: u64) {
            let at = self.next();
            self.work.records.push_halted(decide::Halted {
                halt: decide::HaltId(self.place),
                run: RunId(run),
                on: None,
                at,
            });
        }

        /// The latest call made has its result.
        fn done_last(&mut self) {
            let halt = (self.work.records.halted.last()).expect("a call was made").halt;
            let at = self.next();
            self.work.records.push_done(decide::Done { halt, at });
        }

        /// The latest call's result is filled into the first try of the run's latest round.
        fn filled_last(&mut self, run: u64) {
            let halt = (self.work.records.halted.last()).expect("a call was made").halt;
            let round = (self.work.records.rounds.iter())
                .filter(|r| r.run == RunId(run))
                .count();
            let at = self.next();
            self.work.filled.push(work::Filled {
                at,
                run: RunId(run),
                round,
                attempt: 1,
                fills: vec![work::Fill::Results(vec![halt])],
            });
        }

        /// The run is abandoned.
        fn abandon(&mut self, run: u64) {
            self.abandon_for(run, false);
        }

        /// The run is abandoned, for the run guard where `guarded` says.
        fn abandon_for(&mut self, run: u64, guarded: bool) {
            let at = self.next();
            self.work.records.push_abandoned(decide::Abandoned {
                run: RunId(run),
                at,
                guarded,
                why: None,
            });
        }

        /// The run finishes, having dealt with nothing, or with everything it began from.
        fn finish(&mut self, run: u64, nothing: bool) {
            let at = self.next();
            self.work.records.push_finished(decide::Finished {
                run: RunId(run),
                at,
                writes: Vec::new(),
                dealt_with: nothing.then(Vec::new),
                waits_for: None,
            });
        }

        /// The owner lets the cell go on.
        fn let_go(&mut self, cell: &str) {
            let at = self.next();
            self.work.records.push_let_go(decide::LetGo {
                cell: CellId::from(cell),
                at,
            });
        }

        /// The block is written by a person or from outside the work.
        fn wrote(&mut self, block: &str, by: decide::Outsider) {
            let at = self.next();
            self.work.records.push_written(decide::Written {
                block: block.into(),
                by,
                matters: true,
                value: None,
                empty: false,
                said_to: None,
                exchange: None,
                at,
            });
        }

        fn session(&mut self, line: &str, why: work::Why) {
            let at = self.next();
            self.work.sessions.push(work::Session {
                at,
                line: line.to_string(),
                why,
            });
        }

        fn ping(&mut self, line: &str, session: u32, spent: Spent) {
            let at = self.next();
            self.work.pinged.push(work::Pinged {
                at,
                line: line.to_string(),
                session,
                spent,
                failed: None,
            });
        }

        /// A ping of the line's session that failed: it read nothing of the session's cache.
        fn ping_failed(&mut self, line: &str, session: u32) {
            let at = self.next();
            self.work.pinged.push(work::Pinged {
                at,
                line: line.to_string(),
                session,
                spent: spent_of(100, None),
                failed: Some("the cache was not read".to_string()),
            });
        }

        fn fork(&mut self, run: u64, usd_micros: u64) {
            let at = self.next();
            self.work.forked.push(work::Forked {
                reading: None,
                at,
                run: RunId(run),
                round: 1,
                took: Took {
                    usd_micros,
                    ..Took::NOTHING
                },
            });
        }
    }

    /// Measures of a round that made `calls` calls, its context growing by `added`, its first prompt `first`.
    fn measures(calls: u32, added: u64, first: u64) -> Measures {
        Measures {
            model_calls: calls,
            added,
            first_context: Some(first),
            given: 40,
            received: true,
            ..Measures::default()
        }
    }

    /// Measures of a round as [`measures`] gives them, whose first call read `read` tokens of its session's cache.
    fn read_measures(calls: u32, added: u64, first: u64, read: u64) -> Measures {
        Measures {
            first_read: Some(read),
            ..measures(calls, added, first)
        }
    }

    /// How long the tests' prompt cache keeps a session after its last call, in milliseconds.
    const LIFE_MS: u64 = 3_600_000;

    /// Holds what the tally reads of the work's sessions, its rounds and their misses to the same readings of the whole
    /// records: what each line's sessions were begun on and the context each last told, the line's last return and the
    /// round it tries again; of each round, the prompt its session had before it, the session's last call before it, its
    /// first try and its measures, and its miss.
    fn sessions_agree(tally: &Tally, work: &Work, what: &str) {
        let first_cell = |run: RunId| (work.records.started.iter()).find(|s| s.run == run).map(|s| &s.cell);
        let line_of_run = |run: RunId| first_cell(run).and_then(line_of_cell);
        for line in ["engineer", "reviewer"] {
            let on_line = |run: RunId| line_of_run(run).as_deref() == Some(line);
            assert_eq!(
                tally.tried_anew(line),
                crate::sessions::tried_anew_read(&line_of_cell, work, line),
                "the round {line} tries again, {what}"
            );
            let last = (work.records.returned.iter().rev()).find(|r| on_line(r.run));
            assert_eq!(
                tally.last_return(line),
                last.map(|r| (r.run, r.at)),
                "the last return of {line}, {what}"
            );
            let now = work.tick();
            for session in 0..=tally.number_at(line, now) {
                assert_eq!(
                    tally.number_at(line, now),
                    work::sessions::number_at(work, line, now),
                    "the session of {line} now, {what}"
                );
                assert_eq!(
                    tally.began_on(work, line, session),
                    work::sessions::began_on(work, line, |run, _| on_line(run), session),
                    "what session {session} of {line} began on, {what}"
                );
                assert_eq!(
                    tally.context_before(line, session, now),
                    context_before(&line_of_cell, work, line, session, now),
                    "the context session {session} of {line} last told, {what}"
                );
            }
        }
        let r = &work.records;
        let ended = |run: RunId| r.finished.iter().any(|f| f.run == run) || r.abandoned.iter().any(|a| a.run == run);
        let mut open: Vec<RunId> = (r.started.iter()).filter(|s| !ended(s.run)).map(|s| s.run).collect();
        open.sort();
        open.dedup();
        assert_eq!(r.open_runs(), open, "the runs open, {what}");
        for run in r.started.iter().map(|s| s.run) {
            assert_eq!(
                tally.returns_of(run),
                r.returned.iter().filter(|e| e.run == run).count(),
                "the returns of {run:?}, {what}"
            );
            assert_eq!(
                tally.last_began(run),
                r.rounds.iter().filter(|e| e.run == run).map(|e| e.at).max(),
                "where the last round of {run:?} began, {what}"
            );
        }
        let mut counted: BTreeMap<RunId, usize> = BTreeMap::new();
        for round in &work.records.rounds {
            let number = counted.entry(round.run).or_default();
            *number += 1;
            let (run, number) = (round.run, *number);
            let start = work::sessions::start(work, run, number);
            assert_eq!(
                tally.first_try(work, run, number).unwrap_or(start),
                work::sessions::first_try_at(work, run, number),
                "the first try of round {number} of {run:?}, {what}"
            );
            assert_eq!(
                tally.measures(work, run, number),
                work::measured::of_round(&work.measured, run, number),
                "the measures of round {number} of {run:?}, {what}"
            );
            let Some(line) = line_of_run(run) else {
                continue;
            };
            assert_eq!(
                tally.prompt_before(&line, start),
                last_prompt_by(&line_of_cell, work, &line, run, number),
                "the prompt before round {number} of {run:?}, {what}"
            );
            assert_eq!(
                tally
                    .last_call(work, &line, start)
                    .map(|(at, before)| (at, before.cloned())),
                crate::cache::last_call_read(&line_of_cell, work, &line, run, number),
                "the last call before round {number} of {run:?}, {what}"
            );
        }
        for (&run, &rounds) in &counted {
            let read: Vec<crate::cache::Miss> = (1..=rounds)
                .filter_map(|number| crate::cache::miss_read(&line_of_cell, work, LIFE_MS, run, number))
                .collect();
            assert_eq!(
                crate::cache::misses_of(work, tally, LIFE_MS, &[(run, rounds)]),
                read,
                "the misses of {run:?}, {what}"
            );
        }
    }

    /// What a round spent: `usd` millionths of a dollar, ending with a context of `context` tokens.
    fn spent_of(usd: u64, context: Option<u64>) -> Spent {
        Spent {
            took: Took {
                usd_micros: usd,
                uncached_tokens: 100,
                cache_written_tokens: Some(40),
                ..Took::NOTHING
            },
            context_tokens: context,
            ..Spent::NOTHING
        }
    }

    /// Catches the tally up with the work on the version of the flow named `version`, cells read as `now` reads them.
    fn catches_up(tally: &mut Tally, work: &Work, version: &str, now: &dyn Fn(&CellId) -> Option<CellId>) {
        tally.catch_up(
            (Some(version), work.readings.len()),
            work,
            (&from_of_block, &crate::history::line_now(&line_of_cell)),
            now,
            &as_named,
        );
    }

    /// Catches the tally up with the work on the version of the flow named `version`, cells read as `now` reads them,
    /// and holds it to the reading of the whole.
    fn agrees(tally: &mut Tally, work: &Work, version: &str, now: &dyn Fn(&CellId) -> Option<CellId>, what: &str) {
        catches_up(tally, work, version, now);
        let samples = samples_read(work, &line_of_cell, now, &as_named);
        assert_eq!(tally.samples(), samples.as_slice(), "the samples, {what}");
        assert_eq!(
            tally.moment_times(),
            crate::time::distinct_times(&work.moments).as_slice(),
            "the distinct times of the moments, {what}"
        );
        assert_eq!(
            tally.act_rounds(),
            act_rounds_read(work, now).as_slice(),
            "the act rounds, {what}"
        );
        assert_eq!(tally.totals(), totals(work), "the totals, {what}");
        assert_eq!(
            tally.streaks(),
            streaks_read(work, now).as_slice(),
            "the rows of runs that only ask for calls, {what}"
        );
        let mut spends = tally.spends.clone();
        spends.sort_by_key(|spend| (spend.ended, spend.usd_micros, spend.unpriced));
        assert_eq!(spends, spends_read(work), "the spends with their times, {what}");
        assert_eq!(
            tally.guarded,
            guarded_read(work),
            "the runs abandoned for the guard, {what}"
        );
        // What the calls took in all is held to the page's reading of every run by the web's tests.
        assert_eq!(tally.sent_back(), sent_back_read(work), "the rounds sent back, {what}");
        assert_eq!(
            tally.finished,
            finished_read(work),
            "each cell's runs that finished, {what}"
        );
        sessions_agree(tally, work, what);
        assert_eq!(
            tally.detail,
            detail_read(work, &line_of_cell, &from_of_block),
            "where each run's entries are, {what}"
        );
    }

    /// One step of a work the tests build: what it adds to the work.
    type Step = Box<dyn Fn(&mut Grown)>;

    /// A work of two lines, built entry by entry as the engine records it: rounds that are history, one failed, one the
    /// run guard stopped, one dropped with its run, one of an act, sessions begun again under an id of their own and
    /// not, pings, a fork and a cost not known.
    fn grown_steps() -> Vec<Step> {
        let failed = || Back::Failed {
            why: "the host did not answer".to_string(),
            failure: Failure::Passing,
            resets: None,
            hindrance: None,
        };
        let guarded = || Back::Failed {
            why: "its context grew past its lines".to_string(),
            failure: Failure::Guarded,
            resets: None,
            hindrance: None,
        };
        let flagged = || Back::Failed {
            why: "the safety check flagged it".to_string(),
            failure: Failure::Flagged,
            resets: None,
            hindrance: None,
        };
        let too_long = || Back::Failed {
            why: "the prompt is too long".to_string(),
            failure: Failure::PromptTooLong,
            resets: None,
            hindrance: None,
        };
        vec![
            Box::new(|g: &mut Grown| g.wrote("request", decide::Outsider::Person)),
            Box::new(|g: &mut Grown| g.start(1, "plan")),
            Box::new(|g: &mut Grown| g.round(1, "opus", Some(measures(3, 500, 2_000)))),
            Box::new(|g: &mut Grown| g.back(1, Some(spent_of(10_000, Some(2_500))), Some(back_of(true)))),
            Box::new(|g: &mut Grown| g.round(1, "opus", Some(measures(2, 300, 2_600)))),
            Box::new(move |g: &mut Grown| g.back(1, Some(spent_of(8_000, Some(2_900))), Some(failed()))),
            Box::new(|g: &mut Grown| g.round(1, "sonnet", Some(measures(4, 700, 3_000)))),
            Box::new(|g: &mut Grown| g.back(1, Some(spent_of(9_000, Some(3_700))), Some(back_of(true)))),
            Box::new(|g: &mut Grown| g.wrote("main", decide::Outsider::Outside)),
            Box::new(|g: &mut Grown| g.start(2, "review")),
            Box::new(|g: &mut Grown| g.round(2, "opus", Some(measures(5, 900, 1_500)))),
            Box::new(|g: &mut Grown| g.ping("engineer", 0, spent_of(500, Some(3_800)))),
            Box::new(move |g: &mut Grown| g.back(2, Some(spent_of(20_000, Some(2_400))), Some(guarded()))),
            Box::new(|g: &mut Grown| g.session("engineer", work::Why::Lost)),
            Box::new(|g: &mut Grown| g.start(3, "build")),
            Box::new(|g: &mut Grown| g.round(3, "opus", Some(measures(6, 1_200, 4_000)))),
            Box::new(|g: &mut Grown| g.back(3, Some(spent_of(30_000, Some(5_200))), Some(back_of(true)))),
            Box::new(|g: &mut Grown| g.session("engineer", work::Why::Guarded)),
            Box::new(|g: &mut Grown| g.start(4, "build")),
            Box::new(|g: &mut Grown| g.round(4, "opus", Some(measures(2, 200, 1_000)))),
            Box::new(|g: &mut Grown| g.back(4, Some(spent_of(5_000, Some(1_200))), Some(back_of(true)))),
            Box::new(|g: &mut Grown| g.round(4, "opus", None)),
            // Dropped with its run: what it took is kept, nothing of what came back.
            Box::new(|g: &mut Grown| g.back(4, Some(spent_of(1_000, None)), None)),
            Box::new(|g: &mut Grown| g.wrote("plan_words", decide::Outsider::Outside)),
            Box::new(|g: &mut Grown| g.wrote("main", decide::Outsider::Outside)),
            Box::new(|g: &mut Grown| g.start(5, "merge")),
            Box::new(|g: &mut Grown| g.round(5, "none", None)),
            Box::new(|g: &mut Grown| g.back(5, Some(Spent::NOTHING), Some(back_of(true)))),
            Box::new(|g: &mut Grown| g.fork(3, 700)),
            Box::new(|g: &mut Grown| g.start(6, "plan")),
            Box::new(|g: &mut Grown| g.round(6, "opus", Some(measures(3, 400, 1_300)))),
            Box::new(|g: &mut Grown| g.back(6, Some(Spent::not_known()), Some(back_of(true)))),
            Box::new(|g: &mut Grown| g.ping("engineer", 1, spent_of(400, Some(1_700)))),
            Box::new(|g: &mut Grown| g.round(6, "opus", Some(measures(3, 400, 1_900)))),
            Box::new(|g: &mut Grown| g.back(6, Some(spent_of(6_000, Some(2_300))), Some(back_of(true)))),
            // A failed ping, then a round whose first call read little of what its session held: a miss.
            Box::new(|g: &mut Grown| g.ping_failed("engineer", 1)),
            Box::new(|g: &mut Grown| g.round(6, "opus", Some(read_measures(3, 400, 2_400, 100)))),
            Box::new(|g: &mut Grown| g.back(6, Some(spent_of(6_000, Some(2_700))), Some(back_of(true)))),
            // A round flagged, followed by the session begun for it, and one too long for the model, which no session
            // followed yet.
            Box::new(|g: &mut Grown| g.start(7, "build")),
            Box::new(|g: &mut Grown| g.round(7, "opus", Some(measures(2, 300, 2_800)))),
            Box::new(move |g: &mut Grown| g.back(7, Some(spent_of(4_000, Some(3_000))), Some(flagged()))),
            Box::new(|g: &mut Grown| g.session("engineer", work::Why::Flagged)),
            Box::new(|g: &mut Grown| g.round(7, "opus", Some(measures(2, 300, 900)))),
            Box::new(move |g: &mut Grown| g.back(7, Some(spent_of(4_000, Some(1_100))), Some(too_long()))),
            Box::new(|g: &mut Grown| g.round(2, "opus", Some(read_measures(5, 900, 1_400, 1_400)))),
            Box::new(|g: &mut Grown| g.back(2, Some(spent_of(2_000, Some(1_600))), Some(back_of(true)))),
            // A run that asks for a call, has its result, is given it in its next round's try, and is abandoned.
            Box::new(|g: &mut Grown| g.start(8, "review")),
            Box::new(|g: &mut Grown| g.round(8, "opus", Some(measures(2, 200, 1_000)))),
            Box::new(|g: &mut Grown| g.back(8, Some(spent_of(1_000, Some(1_200))), Some(back_of(true)))),
            Box::new(|g: &mut Grown| g.call(8)),
            Box::new(|g: &mut Grown| g.done_last()),
            Box::new(|g: &mut Grown| g.round(8, "opus", Some(measures(2, 200, 1_300)))),
            Box::new(|g: &mut Grown| g.filled_last(8)),
            Box::new(|g: &mut Grown| g.back(8, Some(spent_of(1_000, Some(1_500))), Some(back_of(true)))),
            Box::new(|g: &mut Grown| g.abandon(8)),
            // A run whose round the guard stopped twice is abandoned for it, after its second round.
            Box::new(|g: &mut Grown| g.start(9, "build")),
            Box::new(|g: &mut Grown| g.round(9, "opus", Some(measures(2, 200, 1_000)))),
            Box::new(move |g: &mut Grown| g.back(9, Some(spent_of(1_000, Some(1_200))), Some(guarded()))),
            Box::new(|g: &mut Grown| g.round(9, "opus", Some(measures(2, 200, 1_100)))),
            Box::new(move |g: &mut Grown| g.back(9, Some(spent_of(1_000, Some(1_300))), Some(guarded()))),
            Box::new(|g: &mut Grown| g.abandon_for(9, true)),
        ]
    }

    /// Builds the work of [`grown_steps`] step by step, catching a tally up after each step, and holds the tally to the
    /// reading of the whole after the steps of `compared` alone: the work and the tally after the last step. Each
    /// comparison reads the whole work, so the tests below deal the steps out among them, each catching up at every step.
    fn grown_comparing(compared: std::ops::Range<usize>) -> (Grown, Tally) {
        let now = |cell: &CellId| Some(cell.clone());
        let mut grown = Grown::default();
        let mut tally = Tally::default();
        for (n, step) in grown_steps().iter().enumerate() {
            step(&mut grown);
            if compared.contains(&n) {
                agrees(&mut tally, &grown.work, "1", &now, &format!("after step {n}"));
            } else {
                catches_up(&mut tally, &grown.work, "1", &now);
            }
        }
        (grown, tally)
    }

    // A tally caught up after each entry the engine records gives what reading the whole records gives then, after each
    // of the first 40 steps: fails where a round is worked out with something it lacks, or a later round is told the
    // wrong context before it.
    #[test]
    fn the_tally_caught_up_after_each_entry_is_the_reading_of_the_whole_over_the_first_steps() {
        grown_comparing(0..40);
    }

    // As the test above, after each of the steps from the 41st to the 55th.
    #[test]
    fn the_tally_caught_up_after_each_entry_is_the_reading_of_the_whole_over_the_middle_steps() {
        grown_comparing(40..55);
    }

    // As the test above, after each step from the 56th on, and on another version and through a reading after the
    // last.
    #[test]
    fn the_tally_caught_up_after_each_entry_is_the_reading_of_the_whole_over_the_last_steps() {
        let (mut grown, mut tally) = grown_comparing(55..usize::MAX);
        assert_eq!(grown_steps().len(), 61, "the steps the three tests deal out");
        // Where a call had its result, the try its result was given to and the run abandoned were compared at each step.
        let detail = tally.detail();
        assert!(!detail.done.is_empty() && !detail.fills.is_empty() && !detail.sent.is_empty());
        assert!(detail.abandoned.contains_key(&RunId(8)) && !grown.work.records.open_runs().contains(&RunId(8)));
        assert!(!detail.people.is_empty() && detail.outside.len() == 2, "{detail:?}");
        assert!(
            tally.samples().iter().filter_map(|s| s.before).count() >= 3,
            "rounds that went on in their session are told the context before them: {:?}",
            tally.samples()
        );
        assert!(
            !crate::cache::misses(&grown.work, &tally, LIFE_MS).is_empty(),
            "a round that missed its session's cache"
        );
        assert_eq!(
            tally.tried_anew("engineer"),
            Some(work::Why::TooLong),
            "the round too long for the model, which no session followed yet, is tried again"
        );
        // On another version a cell the flow installed lacks is the flow's alone: the tally starts over.
        let renamed = |cell: &CellId| (cell.as_str() != "plan").then(|| cell.clone());
        agrees(&mut tally, &grown.work, "2", &renamed, "on another version");
        // The records read through a reading that renames a cell before a place: the tally starts over.
        let reading = decide::Reading {
            cells: BTreeMap::from([(CellId::from("plan"), CellId::from("review"))]),
            blocks: BTreeMap::new(),
        };
        grown.work.read(decide::Seq(grown.place + 1), reading);
        assert_eq!(grown.work.readings.len(), 1, "a reading that renames is kept");
        agrees(&mut tally, &grown.work, "2", &renamed, "read through a reading");
    }

    // A step whose moment is recorded before its entries are read, as the engine records it before what follows from
    // outside reads the work, and whose later entries come after that reading in the same moment: the tally caught up
    // between them reads the step's entries at the step's time and goes on with the later ones, reading each entry once,
    // and gives the reading of the whole each time. Fails where a catch-up inside a step makes the next start over, or
    // reads a time of the step's entries from the moment before.
    #[test]
    fn a_tally_caught_up_inside_a_step_goes_on_with_the_steps_later_entries() {
        let now = |cell: &CellId| Some(cell.clone());
        let mut grown = Grown::default();
        let mut tally = Tally::default();
        for step in grown_steps() {
            step(&mut grown);
        }
        agrees(&mut tally, &grown.work, "1", &now, "before the step");
        // The step: its moment first, then the round's return and a new run's start and round, each at the next place
        // with no moment of its own.
        grown.place += 1;
        let from = decide::Seq(grown.place);
        grown.work.moments.push(work::Moment {
            from,
            at: work::Time(1_000 * grown.place),
            launch: None,
            applied: None,
        });
        grown.work.records.push_rounds(decide::Round {
            run: RunId(7),
            at: from,
        });
        let back = grown.in_step();
        grown.work.records.push_returned(decide::Returned {
            run: RunId(7),
            at: back,
            ended: decide::Ending::CameBack,
            calls_line: None,
        });
        grown.work.spent.insert((RunId(7), 3), spent_of(3_000, Some(1_300)));
        grown.work.back.insert((RunId(7), 3), back_of(true).into());
        let inside = caught_up(&mut tally, &grown.work, &now);
        agrees(&mut tally, &grown.work, "1", &now, "inside the step");
        assert!(
            tally.spends.iter().any(|spend| spend.ended == 1_000 * from.0),
            "the round's spend is at the step's time"
        );
        // What follows from outside and the walk add more of the step, in the same moment.
        let start = grown.in_step();
        grown.work.records.push_started(decide::Started {
            run: RunId(8),
            cell: CellId::from("plan"),
            at: start,
            because: Vec::new(),
            basis: Default::default(),
        });
        let round = grown.in_step();
        grown.work.records.push_rounds(decide::Round {
            run: RunId(8),
            at: round,
        });
        let after = caught_up(&mut tally, &grown.work, &now);
        agrees(&mut tally, &grown.work, "1", &now, "after the step");
        assert_eq!(
            (inside, after),
            (2, 2),
            "each catch-up reads what the step added, a round and its return, then a start and a round, not the work again"
        );
    }

    /// How many entries the tally read as it caught up with the work, on the version `1`.
    fn caught_up(tally: &mut Tally, work: &Work, now: &dyn Fn(&CellId) -> Option<CellId>) -> usize {
        let read = TALLY_READ.with(std::cell::Cell::get);
        tally.catch_up(
            (Some("1"), work.readings.len()),
            work,
            (&from_of_block, &crate::history::line_now(&line_of_cell)),
            now,
            &as_named,
        );
        TALLY_READ.with(std::cell::Cell::get) - read
    }

    // Records the engine does not write, and records the walk holds at fault, are read as the reading of the whole reads
    // them: an entry placed before one read, a round of a run that never started, a return with no round, a round
    // that came back after a round that began after it, and a list read anew.
    #[test]
    fn the_tally_of_records_out_of_order_or_at_fault_is_the_reading_of_the_whole() {
        let now = |cell: &CellId| Some(cell.clone());
        let mut grown = Grown::default();
        let mut tally = Tally::default();
        let mut check = |grown: &Grown, what: &str| agrees(&mut tally, &grown.work, "1", &now, what);
        grown.start(1, "plan");
        grown.round(1, "opus", Some(measures(3, 500, 2_000)));
        grown.back(1, Some(spent_of(10_000, Some(2_500))), Some(back_of(true)));
        check(&grown, "one round");
        // A session of the line placed before the round read: the round now begins no session.
        grown.work.sessions.insert(
            0,
            work::Session {
                at: decide::Seq(1),
                line: "engineer".to_string(),
                why: work::Why::Guarded,
            },
        );
        check(&grown, "a session placed before");
        // Two sessions added at once, the later of them first in the list, then a round of the line.
        let earlier = grown.next();
        let later = grown.next();
        for (at, why) in [(later, work::Why::Flagged), (earlier, work::Why::Guarded)] {
            grown.work.sessions.push(work::Session {
                at,
                line: "engineer".to_string(),
                why,
            });
        }
        grown.ping("engineer", 2, spent_of(10, Some(2_700)));
        grown.round(1, "opus", Some(measures(3, 500, 2_000)));
        grown.back(1, Some(spent_of(10_000, Some(2_900))), Some(back_of(true)));
        grown.round(1, "opus", Some(measures(3, 500, 2_000)));
        grown.back(1, Some(spent_of(10_000, Some(3_100))), Some(back_of(true)));
        check(&grown, "sessions out of order in one step");
        // A round of a run that never started, and a return of a run with no round.
        grown.round(9, "opus", Some(measures(3, 500, 2_000)));
        grown.back(9, Some(spent_of(1_000, Some(900))), Some(back_of(true)));
        grown.back(8, Some(spent_of(2_000, Some(900))), Some(back_of(true)));
        check(&grown, "at fault");
        grown.round(8, "opus", Some(measures(3, 500, 2_000)));
        check(&grown, "a round after its return");
        // Two rounds under way at once, the later coming back first.
        grown.start(2, "build");
        grown.round(2, "opus", Some(measures(3, 500, 2_600)));
        grown.start(3, "plan");
        grown.round(3, "opus", Some(measures(3, 500, 2_700)));
        grown.back(3, Some(spent_of(3_000, Some(3_100))), Some(back_of(true)));
        check(&grown, "the later round back");
        grown.back(2, Some(spent_of(4_000, Some(3_200))), Some(back_of(true)));
        check(&grown, "the earlier round back after it");
        // A list read anew, shorter than read, and one whose last entry read is now at another place.
        grown.work.ran.truncate(2);
        check(&grown, "a list shorter than read");
        grown.work.records.change_in_place(|r| {
            if let Some(last) = r.rounds.last_mut() {
                last.at = decide::Seq(last.at.0 + 100);
            }
        });
        check(&grown, "a list whose last entry read moved");
    }

    // The runs that did something are kept in the order of each one's latest doing, a call of the tool `act` or a finish
    // that wrote a version holding something: a run that only read, one that wrote an empty version, one abandoned
    // having done nothing and a call of another tool are no doings; a run under way that acts again moves to the end;
    // and the latest change moves with each doing and with the end of a run that did something, never with the end of
    // one that did nothing. Caught up entry by entry, the tally equals the reading of the
    // whole at every step, and so does a tally caught up once, as when the driver holds the work anew. Fails where the
    // list is ordered by the order the catch-up reads its lists in, a run stands twice, or an end is missed.
    #[test]
    fn the_runs_that_did_something_stand_in_the_order_of_their_latest_doing_however_the_tally_catches_up() {
        let now = |cell: &CellId| Some(cell.clone());
        let mut grown = Grown::default();
        let mut tally = Tally::default();
        let calls = |grown: &mut Grown, run: u64, tool: &str| {
            grown.call(run);
            let halt = (grown.work.records.halted.last()).expect("a call was made").halt;
            let ask = work::Ask::Tool {
                name: tool.to_string(),
                input: "{}".to_string(),
            };
            grown.work.halts.insert(halt, work::Halt::Asked(ask));
        };
        let writes = |grown: &mut Grown, run: u64, empty: bool| {
            grown.finish(run, false);
            grown.work.records.change_in_place(|r| {
                let last = (r.finished.last_mut()).expect("a run finished");
                last.writes.push(decide::Write {
                    block: "notes".into(),
                    meaning_unchanged: false,
                    value: None,
                    empty,
                });
            });
        };
        // Run 1 acts and finishes writing nothing; run 2 only reads; run 3 writes an empty version.
        grown.start(1, "keep");
        calls(&mut grown, 1, crate::batch::ACT);
        grown.finish(1, false);
        grown.start(2, "keep");
        calls(&mut grown, 2, "look");
        grown.finish(2, false);
        grown.start(3, "keep");
        writes(&mut grown, 3, true);
        agrees(
            &mut tally,
            &grown.work,
            "1",
            &now,
            "after runs that did something and nothing",
        );
        assert_eq!(tally.detail().did, [(decide::Seq(2), RunId(1))]);
        // Run 1's finish moved the latest change, and the ends of runs 2 and 3, which did nothing, did not.
        let finished = |grown: &Grown, run: u64| {
            (grown.work.records.finished.iter())
                .find(|finish| finish.run == RunId(run))
                .expect("the run finished")
                .at
        };
        assert_eq!(tally.detail().did_changed, Some(finished(&grown, 1)));
        // Run 4 acts, run 5 writes something, then run 4 acts again and is abandoned.
        grown.start(4, "keep");
        calls(&mut grown, 4, crate::batch::ACT);
        grown.start(5, "adopt");
        writes(&mut grown, 5, false);
        agrees(&mut tally, &grown.work, "1", &now, "after a run under way acted");
        calls(&mut grown, 4, crate::batch::ACT);
        grown.abandon(4);
        agrees(
            &mut tally,
            &grown.work,
            "1",
            &now,
            "after it acted again and was abandoned",
        );
        let did: Vec<RunId> = tally.detail().did.iter().map(|(_, run)| *run).collect();
        assert_eq!(did, [RunId(1), RunId(5), RunId(4)]);
        let abandoned = (grown.work.records.abandoned.last()).expect("run 4 was abandoned").at;
        assert_eq!(tally.detail().did_changed, Some(abandoned));
        // Run 6 is abandoned having done nothing: it is in no list, and moves nothing.
        grown.start(6, "keep");
        grown.abandon(6);
        agrees(
            &mut tally,
            &grown.work,
            "1",
            &now,
            "after a run that did nothing was abandoned",
        );
        let did: Vec<RunId> = tally.detail().did.iter().map(|(_, run)| *run).collect();
        assert_eq!(did, [RunId(1), RunId(5), RunId(4)]);
        assert_eq!(tally.detail().did_changed, Some(abandoned));
        // Caught up once, as when the driver holds the work anew, it reads the same.
        let mut once = Tally::default();
        agrees(&mut once, &grown.work, "1", &now, "caught up once");
        assert_eq!(once.detail(), tally.detail());
    }

    // The rows of runs of a cell that each asked for calls and dealt with nothing are read from the runs that finished
    // since, the row a finish ends counted back through the runs before it: fails where a row is counted only from the
    // runs that finished in the same step, or a letting go does not part the runs before it from those after.
    #[test]
    fn the_rows_of_runs_that_only_ask_for_calls_are_read_as_their_runs_finish() {
        let now = |cell: &CellId| Some(cell.clone());
        let mut grown = Grown::default();
        let mut tally = Tally::default();
        let mut run = 0;
        let mut next_run = |grown: &mut Grown, asks: bool| {
            run += 1;
            grown.start(run, "build");
            grown.round(run, "opus", Some(measures(3, 500, 2_000)));
            grown.back(run, Some(spent_of(1_000, Some(2_500))), Some(back_of(true)));
            if asks {
                grown.call(run);
            }
            grown.finish(run, asks);
        };
        let steps: [&[bool]; 4] = [&[true, true], &[true, false], &[false, true, true, true], &[false]];
        for (n, step) in steps.iter().enumerate() {
            for asks in *step {
                next_run(&mut grown, *asks);
            }
            agrees(&mut tally, &grown.work, "1", &now, &format!("after step {n}"));
        }
        assert_eq!(
            tally.streaks().iter().map(|s| s.runs).collect::<Vec<_>>(),
            vec![3, 3],
            "a row of three ended by the run that dealt with something in step 1, and one of three in step 3"
        );
        // A letting go parts the rows: the runs after it are counted apart.
        next_run(&mut grown, true);
        grown.let_go("build");
        next_run(&mut grown, true);
        next_run(&mut grown, false);
        agrees(&mut tally, &grown.work, "1", &now, "after a letting go");
    }

    // Each entry the work's page could not read the work's runs by is kept as the tally's fault as it arrives, in the
    // page's words, so that the work's summary is refused as its page is: a round given nothing, a round that came back
    // and took nothing, a record that wrote more to the cache than it sent and did not read from it, a call not held,
    // and an entry with no time. A work with none of them is no fault. Fails where the summary of such a work is given
    // as if it could be read.
    #[test]
    fn the_tally_keeps_the_first_entry_the_page_cannot_read_the_runs_by_as_it_arrives() {
        let caught = |grown: &Grown| {
            let mut tally = Tally::default();
            let now = |cell: &CellId| Some(cell.clone());
            tally.catch_up(
                (Some("1"), 0),
                &grown.work,
                (&from_of_block, &crate::history::line_now(&line_of_cell)),
                &now,
                &as_named,
            );
            tally.took().map(|_| ()).map_err(str::to_string)
        };
        let begun = || {
            let mut grown = Grown::default();
            grown.start(1, "plan");
            grown.round(1, "opus", Some(measures(3, 500, 2_000)));
            grown
        };
        let mut sound = begun();
        sound.back(1, Some(spent_of(1_000, Some(2_500))), Some(back_of(true)));
        assert_eq!(caught(&sound), Ok(()));
        let mut given_nothing = begun();
        given_nothing.work.given.clear();
        assert_eq!(
            caught(&given_nothing),
            Err("round 1 of run 1 was given nothing".to_string())
        );
        let mut took_nothing = begun();
        took_nothing.back(1, None, Some(back_of(true)));
        assert_eq!(
            caught(&took_nothing),
            Err("round 1 of run 1 ended and took nothing".to_string())
        );
        let mut broken = begun();
        let mut spent = spent_of(1_000, None);
        spent.took.cache_written_tokens = Some(150);
        broken.back(1, Some(spent), Some(back_of(true)));
        assert_eq!(
            caught(&broken),
            Err("a record says 150 tokens were written to the cache of the 100 sent and not read from it".to_string())
        );
        let mut not_held = begun();
        not_held.call(1);
        let call = not_held.place;
        assert_eq!(caught(&not_held), Err(format!("halt {call} is not held")));
        let mut untimed = begun();
        untimed.work.moments.remove(0);
        assert_eq!(caught(&untimed), Err("the entry at 1 has no time".to_string()));
    }

    /// A tally of the work, its rounds' lines as `line_was` places them.
    fn caught_with(work: &Work, line_was: &dyn Fn(&CellId, decide::Seq) -> RoundLine) -> Tally {
        let mut tally = Tally::default();
        tally.catch_up(
            (Some("2"), 0),
            work,
            (&from_of_block, line_was),
            &|cell: &CellId| Some(cell.clone()),
            &as_named,
        );
        tally
    }

    #[test]
    fn fork_origin_seeks_in_a_growing_session_and_only_the_result_reads_its_suffix() {
        let outline = outline_with_agent();
        let cell = &outline.cells[0];
        for length in [4, 64] {
            let mut grown = Grown::default();
            for run in 1..=length {
                grown.start(run, cell.id.as_str());
                grown.round(run, "sonnet", None);
                grown.back(run, Some(Spent::NOTHING), Some(back_of(true)));
            }
            let tally = Tally::of_outline(&outline, &grown.work, &as_named);
            let work = &grown.work;
            let first_later = work.ran[1].at;
            for run in [RunId(1), RunId(length)] {
                let before = decide::entries_read();
                let copied = decide::entries_copied();
                let (origin, later) = tally.fork_origin(work, run, 1).expect("the fork origin");
                let read = decide::entries_read() - before;
                // A search among the attempts, one or two searches for cache times, and fixed source reads.
                let clock_searches = if run == RunId(1) { 2 } else { 1 };
                let cache_probes = u64::from(work.moments.len().ilog2() + 1) * clock_searches;
                let bound = 12 + u64::from(length.ilog2()) + cache_probes;
                assert!(read <= bound, "read {read} of {length} rounds");
                assert_eq!(decide::entries_copied() - copied, 0);
                let before = decide::entries_read();
                let later: Vec<_> = later.iter().collect();
                let expected: Vec<_> = (run.0 + 1..=length).map(|n| (RunId(n), 1)).collect();
                assert_eq!(later, expected);
                assert_eq!(decide::entries_read() - before, later.len() as u64);
                assert_eq!(origin.first_later, (run == RunId(1)).then_some(first_later));
            }
        }
    }

    #[test]
    fn a_fork_origin_counts_the_probes_that_find_cache_times() {
        let outline = outline_with_agent();
        let mut grown = Grown::default();
        for run in 1..=4 {
            grown.start(run, outline.cells[0].id.as_str());
            grown.round(run, "sonnet", None);
            grown.back(run, Some(Spent::NOTHING), Some(back_of(true)));
        }
        let mut tally = Tally::of_outline(&outline, &grown.work, &as_named);
        let read = |tally: &Tally, work: &Work, run, expected| {
            let before = decide::entries_read();
            let (origin, _) = tally.fork_origin(work, run, 1).expect("the fork origin");
            let reads = decide::entries_read() - before;
            assert_eq!((origin.cache_end, origin.cache_next), expected);
            reads
        };
        let cases = [
            (RunId(1), (Some(work::Time(4_000)), Some(work::Time(7_000))), 2),
            (RunId(4), (Some(work::Time(16_000)), None), 1),
        ];
        let short = cases.map(|(run, expected, _)| read(&tally, &grown.work, run, expected));
        for n in 1..=240 {
            let at = grown.next();
            grown.work.talked.push(work::Talked {
                at,
                n,
                to: work::talk::Who::Architect,
                who: work::talk::Who::Owner,
                after: 0,
                text: "A message.".to_string(),
                question: None,
            });
        }
        tally.catch_up_outline(&outline, &grown.work, &as_named);
        for (short, (run, expected, searches)) in short.into_iter().zip(cases) {
            let long = read(&tally, &grown.work, run, expected);
            // Sixteen moments became 256 without more rounds or cache references. Each search gains four levels,
            // with a variation of one probe if its path changes. Two searches gain at least six probes, while
            // one can gain at most five.
            let expected = short + 3 * searches..=short + 5 * searches;
            assert!(
                expected.contains(&long),
                "run {} grew from {short} reads to {long}, expected {expected:?} with {searches} cache searches",
                run.0
            );
        }
    }

    #[test]
    fn a_tally_reads_earlier_attempts_when_it_begins_keeping_the_fork_index() {
        let mut flow = repo_flows::deliver();
        flow.cells[0].line = Some("engineer".to_string());
        let outline = flow::Outline::of(&flow);
        let cell = &outline.cells[0];
        let mut grown = Grown::default();
        for run in [1, 2] {
            grown.start(run, cell.id.as_str());
            grown.round(run, "sonnet", None);
            grown.back(run, Some(Spent::NOTHING), Some(back_of(true)));
        }
        let work = &grown.work;
        let mut tally = Tally::of_installed(&flow, work);
        let installed = tally.id();
        tally.catch_up_outline(&outline, work, &as_named);
        let origin = |tally: &Tally| tally.fork_origin(work, RunId(1), 1).expect("the fork origin");
        let (fork, later) = origin(&tally);
        assert_eq!(fork.first_later, Some(work.ran[1].at));
        assert_eq!(later.iter().collect::<Vec<_>>(), [(RunId(2), 1)]);
        assert_ne!(tally.id(), installed);

        let outlined = tally.id();
        let line_of = |cell: &CellId| outline.cell(cell)?.line.clone();
        tally.catch_up(
            (None, work.readings.len()),
            work,
            (&from_of_block, &line_now(&line_of)),
            &|cell| Some(cell.clone()),
            &as_named,
        );
        assert_ne!(tally.id(), outlined);
        assert_eq!(origin(&tally).0.first_later, None);
    }

    #[test]
    fn a_fork_reads_the_tree_held_by_each_attempt_in_its_own_session() {
        let outline = outline_with_agent();
        let cell = &outline.cells[0];
        let mut grown = Grown::default();
        let tree = decide::BlockId::from("tree");
        grown.wrote("tree", decide::Outsider::Outside);
        let first = decide::Seq(grown.place);
        grown.work.contents.insert((tree.clone(), first), "first".into());
        grown.start(1, cell.id.as_str());
        grown.round(1, "sonnet", None);
        let mut earlier = grown.work.ran[0].clone();
        let at = grown.next();
        grown.work.filled.push(work::Filled {
            at,
            run: earlier.run,
            round: 1,
            attempt: 1,
            fills: vec![work::Fill::Whole {
                block: tree.clone(),
                version: first,
            }],
        });
        grown.wrote("tree", decide::Outsider::Outside);
        let next = decide::Seq(grown.place);
        grown.work.contents.insert((tree.clone(), next), "next".into());
        earlier.at = grown.next();
        earlier.attempt = 2;
        earlier.on.model = "opus".into();
        earlier.on.effort = Some("high".into());
        grown.work.ran.push(earlier.clone());
        let at = grown.next();
        grown.work.filled.push(work::Filled {
            at,
            run: earlier.run,
            round: 1,
            attempt: 2,
            fills: vec![work::Fill::Change {
                block: tree.clone(),
                version: next,
                since: first,
            }],
        });
        grown.back(1, None, None);
        grown.round(1, "other", None);
        grown.back(1, None, None);
        let mut incremental = Tally::of_outline(&outline, &grown.work, &as_named);

        grown.session(cell.line.as_deref().expect("an agent line"), work::Why::Lost);
        grown.start(2, cell.id.as_str());
        grown.round(2, "sonnet", None);
        let mut name = tree.clone();
        for number in 0..64 {
            let renamed = decide::BlockId::from(format!("tree-{number}").as_str());
            let at = grown.next();
            grown.work.read(
                at,
                decide::Reading {
                    blocks: [(name, renamed.clone())].into(),
                    ..Default::default()
                },
            );
            name = renamed;
        }
        incremental.catch_up_outline(&outline, &grown.work, &as_named);
        let rebuilt = Tally::of_outline(&outline, &grown.work, &as_named);
        for tally in [&incremental, &rebuilt] {
            let read = decide::entries_read();
            let original = tally.fork_tries(&grown.work, (RunId(1), 1), &tree).unwrap();
            assert!(
                decide::entries_read() - read < 32,
                "the lookup must not read the later moves"
            );
            let [first, second] = original.as_slice() else {
                panic!("two attempts")
            };
            assert_eq!(first.tree.as_deref(), Some("first"));
            assert_eq!(first.ran.on.model, "sonnet");
            assert_eq!(second.tree.as_deref(), Some("next"));
            assert_eq!(second.ran.on.model, "opus");
            assert_eq!(second.ran.on.effort.as_deref(), Some("high"));
            assert_eq!(
                tally.fork_tries(&grown.work, (RunId(1), 2), &tree).unwrap()[0]
                    .tree
                    .as_deref(),
                Some("next")
            );
            assert!(
                tally.fork_tries(&grown.work, (RunId(2), 1), &tree).unwrap()[0]
                    .tree
                    .is_none()
            );
        }
    }

    #[test]
    fn a_fork_reads_a_tree_version_a_run_committed_through_a_flow_move() {
        let outline = outline_with_agent();
        let cell = &outline.cells[0];
        let mut grown = Grown::default();
        let tree = decide::BlockId::from("tree");
        // A run's commit is a write of that run, at the run's own place, with no written entry.
        let committed = grown.next();
        grown
            .work
            .contents
            .insert((tree.clone(), committed), "committed".into());
        grown.start(1, cell.id.as_str());
        grown.round(1, "sonnet", None);
        let at = grown.next();
        grown.work.filled.push(work::Filled {
            at,
            run: RunId(1),
            round: 1,
            attempt: 1,
            fills: vec![work::Fill::Whole {
                block: tree.clone(),
                version: committed,
            }],
        });
        grown.back(1, None, None);
        let found = |grown: &Grown| {
            let tally = Tally::of_outline(&outline, &grown.work, &as_named);
            tally.fork_tries(&grown.work, (RunId(1), 1), &tree).unwrap()[0]
                .tree
                .clone()
        };
        assert_eq!(found(&grown).as_deref(), Some("committed"));
        let at = grown.next();
        grown.work.read(
            at,
            decide::Reading {
                blocks: [(tree.clone(), decide::BlockId::from("design"))].into(),
                ..Default::default()
            },
        );
        assert_eq!(found(&grown).as_deref(), Some("committed"));
    }

    #[test]
    fn an_isolated_fork_completion_is_indexed_by_the_asking_work_and_call() {
        let outline = outline_with_agent();
        let mut grown = Grown::default();
        grown.start(1, outline.cells[0].id.as_str());
        grown.round(1, "sonnet", None);
        grown.back(1, None, None);
        let add = |grown: &mut Grown, caller, charge| {
            grown.fork(1, charge);
            let fork = grown.work.forked.last_mut().unwrap();
            fork.reading = Some(Box::new(work::fork_tree::Reading {
                caller,
                call: decide::HaltId(5),
                target: 3,
                project: "project".into(),
                run: RunId(1),
                round: 1,
                attempt: 1,
                message: "original-message".into(),
                program: "claude".into(),
                model: "sonnet".into(),
                effort: None,
                commit: "commit".into(),
                tree: "tree".into(),
                fork: fork.at.0 as usize,
                into: "found".into(),
                form_digest: "form".into(),
                starts: Vec::new(),
            }));
        };
        add(&mut grown, 4, 100);
        let mut tally = Tally::of_outline(&outline, &grown.work, &as_named);
        for caller in 5..1_029 {
            add(&mut grown, caller, caller);
        }
        add(&mut grown, 4, 200);
        tally.catch_up_outline(&outline, &grown.work, &as_named);
        let rebuilt = Tally::of_outline(&outline, &grown.work, &as_named);
        for tally in [&tally, &rebuilt] {
            let read = |caller| tally.fork_trial(&grown.work, caller, decide::HaltId(5));
            let before = decide::entries_read();
            assert_eq!(read(4).unwrap().took.usd_micros, 200);
            assert_eq!(read(17).unwrap().took.usd_micros, 17);
            assert!(read(2).is_none());
            assert!(decide::entries_read() - before <= 4);
        }
    }

    #[test]
    fn a_fork_reads_attempts_cache_and_ping_prices_by_the_rounds_line_after_a_flow_move() {
        let mut outline = outline_with_agent();
        let mut still_old = outline.cells[0].clone();
        still_old.id = CellId::from("old-cell");
        still_old.line = Some("old".to_string());
        outline.cells.push(still_old);
        let cell = &outline.cells[0];
        let line_of = |id: &CellId| outline.cell(id)?.line.clone();
        let line = cell.line.as_deref().expect("the current line");
        let spend = |usd_micros, uncached_tokens, cached_tokens| Spent {
            took: work::Took {
                usd_micros,
                uncached_tokens,
                cached_tokens,
                cache_written_tokens: Some(0),
                ..work::Took::NOTHING
            },
            ..Spent::NOTHING
        };
        let mut grown = Grown::default();
        grown.start(1, cell.id.as_str());
        grown.round(1, "sonnet", Some(Measures::default()));
        grown.back(
            1,
            Some(Spent {
                context_tokens: Some(2_000),
                ..spend(3_000, 1_000, 0)
            }),
            Some(back_of(true)),
        );
        let moved = grown.place;
        grown.ping(line, 0, spend(30_000, 0, 100_000));
        grown.ping("old", 0, spend(90_000, 0, 100_000));
        grown.start(2, cell.id.as_str());
        grown.round(2, "opus", None);
        grown.back(2, Some(Spent::NOTHING), Some(back_of(true)));
        grown.session("old", Why::Lost);
        grown.start(3, "old-cell");
        grown.round(3, "sonnet", None);
        grown.back(3, Some(Spent::NOTHING), Some(back_of(true)));
        let line_was = |id: &CellId, at: decide::Seq| {
            if at.0 <= moved {
                RoundLine::of(Some("old".to_string()))
            } else {
                RoundLine::of(line_of(id))
            }
        };
        let work = &grown.work;
        let mut tally = Tally::default();
        tally.catch_up_on(
            (Some("moved"), 1),
            work,
            (&from_of_block, &line_was),
            true,
            &|cell: &CellId| Some(cell.clone()),
            &as_named,
        );
        assert_eq!(tally.line_of_round(RunId(1), 1), Some("old"));
        let (origin, later) = tally.fork_origin(work, RunId(1), 1).expect("the source round");
        assert_eq!(origin.line, "old");
        assert_eq!(origin.first_later, Some(work.ran[2].at));
        assert_eq!(later.iter().collect::<Vec<_>>(), [(RunId(3), 1)]);
        assert_eq!(origin.held, Some(2_000));
        assert!(origin.lost);
        let (new, _) = tally.fork_origin(work, RunId(2), 1).expect("the intervening round");
        assert_eq!(new.line, line);
        assert_eq!((origin.session, new.session), (0, 0));
        assert!(!new.lost, "the lost session belongs to the old line");
        assert_eq!(origin.cache_end, work.time_of(work.records.returned[0].at));
        assert_eq!(origin.cache_next, work.time_of(work.pinged[1].at));
        let shape = crate::prices::Shape {
            written: 1.25,
            output: Some(5.0),
            read_most: 0.1,
        };
        let prices = tally.fork_prices("claude").learned_for("claude", ["sonnet"], &shape);
        let price = &prices[&("claude".to_string(), "sonnet".to_string())];
        assert!((price.input - 3.0).abs() < 1e-12);
        assert!((price.read - 0.9).abs() < 1e-12, "the old line's ping sets the price");
    }

    fn outline_with_agent() -> flow::Outline {
        let mut outline = flow::Outline::of(&repo_flows::deliver());
        outline.cells[0].line = Some("engineer".to_string());
        outline.cells[0].agent = true;
        outline
    }

    #[test]
    fn fork_rounding_boundaries_match_across_record_batches_and_reconstruction() {
        let outline = outline_with_agent();
        let shape = crate::prices::Shape {
            written: 2.0,
            output: Some(5.0),
            read_most: 0.1,
        };
        let rates = |tally: &Tally| {
            tally
                .fork_prices("claude")
                .learned_for("claude", ["sonnet"], &shape)
                .into_values()
                .next()
        };
        for (rows, _, expected) in crate::prices::tests::fork_rounding_cases() {
            let [first, later_round, ping] = rows;
            let spent = |took| Spent { took, ..Spent::NOTHING };
            let mut grown = Grown::default();
            let round = |grown: &mut Grown, run, took| {
                grown.start(run, outline.cells[0].id.as_str());
                grown.round(run, "sonnet", Some(Measures::default()));
                grown.back(run, Some(spent(took)), Some(back_of(true)));
            };
            round(&mut grown, 1, first);
            let mut together = Tally::of_outline(&outline, &grown.work, &as_named);
            let mut separate = together.clone();
            grown.ping("engineer", 0, spent(ping));
            separate.catch_up_outline(&outline, &grown.work, &as_named);
            round(&mut grown, 2, later_round);
            separate.catch_up_outline(&outline, &grown.work, &as_named);
            together.catch_up_outline(&outline, &grown.work, &as_named);
            let rebuilt = Tally::of_outline(&outline, &grown.work, &as_named);
            let fitted = rates(&separate);
            assert_eq!(rates(&together), fitted, "combined appends for {rows:?}");
            assert_eq!(rates(&rebuilt), fitted, "reconstruction for {rows:?}");
            assert_eq!(fitted.map(|p| p.input.round() as u64), expected, "charge for {rows:?}");
        }
    }

    #[test]
    fn fork_prices_use_only_reported_cost_for_the_program_and_normalized_model() {
        let outline = outline_with_agent();
        let cell = outline.cells[0].id.as_str();
        let mut grown = Grown::default();
        let report = |usd_micros, uncached_tokens, cached_tokens| work::Took {
            usd_micros,
            uncached_tokens,
            cache_written_tokens: Some(0),
            cached_tokens,
            ..work::Took::NOTHING
        };
        let spent = |took| Spent { took, ..Spent::NOTHING };
        let round = |grown: &mut Grown, run, program: &str, model, took, priced| {
            grown.start(run, cell);
            grown.round(
                run,
                model,
                Some(Measures {
                    priced,
                    ..Measures::default()
                }),
            );
            let last = grown.work.ran.len() - 1;
            grown.work.ran[last].on.program = program.to_string();
            grown.back(run, Some(spent(took)), Some(back_of(true)));
        };
        let named = |_: &str, model: &str| model.split_once('/').map_or(model, |(name, _)| name).to_string();
        round(&mut grown, 2, "claude", "sonnet/fast", report(64, 16, 0), false);
        let mut incremental = Tally::of_outline(&outline, &grown.work, &named);
        grown.ping("engineer", 0, spent(report(16, 0, 16)));
        incremental.catch_up_outline(&outline, &grown.work, &named);
        let early = incremental.fork_prices("claude");
        // A lower-numbered run reports later and uses another spelling of the same model.
        round(&mut grown, 1, "claude", "sonnet/slow", report(128, 32, 0), false);
        round(&mut grown, 3, "claude", "sonnet", report(64, 0, 16), true);
        round(&mut grown, 4, "claude", "haiku", report(96, 16, 0), false);
        round(&mut grown, 5, "claude", "haiku", report(48, 0, 16), false);
        round(&mut grown, 6, "other", "sonnet", report(128, 16, 0), false);
        round(&mut grown, 7, "other", "sonnet", report(32, 0, 16), false);
        for took in [
            report(0, 0, 16),
            work::Took {
                unpriced: true,
                ..report(64, 0, 16)
            },
            work::Took {
                cache_written_tokens: None,
                ..report(64, 0, 16)
            },
        ] {
            grown.ping("engineer", 0, spent(took));
        }
        let at = grown.next();
        grown.work.pinged.push(work::Pinged {
            at,
            line: "engineer".to_string(),
            session: 0,
            spent: spent(report(64, 0, 16)),
            failed: Some("no result".to_string()),
        });
        incremental.catch_up_outline(&outline, &grown.work, &named);
        let rebuilt = Tally::of_outline(&outline, &grown.work, &named);
        let shape = crate::prices::Shape {
            written: 2.0,
            output: Some(5.0),
            read_most: 0.1,
        };
        let rates = |view: &crate::prices::ForkPrices, program, model| {
            view.learned_for(program, [model], &shape)
                .values()
                .next()
                .map(|rates| (rates.input, rates.read))
        };
        assert_eq!(rates(&early, "claude", "sonnet"), Some((4.0, 1.0)));
        for (program, model, input, read) in [
            ("claude", "sonnet", 4.0, 1.0),
            ("claude", "haiku", 6.0, 3.0),
            ("other", "sonnet", 8.0, 2.0),
        ] {
            let got = rates(&incremental.fork_prices(program), program, model);
            assert_eq!(got, rates(&rebuilt.fork_prices(program), program, model));
            let (actual_input, actual_read) = got.expect("the model has a fit");
            assert!((actual_input - input).abs() < 1e-12 && (actual_read - read).abs() < 1e-12);
        }
        assert!(rates(&incremental.fork_prices("other"), "other", "haiku").is_none());
    }

    #[test]
    fn a_fork_prices_a_deferred_ping_when_the_tally_reads_the_sessions_opening_try() {
        let mut outline = outline_with_agent();
        let mut incoming = outline.cells[0].clone();
        incoming.id = CellId::from("R2");
        outline.cells[0].line = Some("old".to_string());
        outline.cells.push(incoming);
        let report = |usd_micros, uncached_tokens, cached_tokens| Spent {
            took: work::Took {
                usd_micros,
                uncached_tokens,
                cached_tokens,
                cache_written_tokens: Some(0),
                ..work::Took::NOTHING
            },
            ..Spent::NOTHING
        };
        let shape = crate::prices::Shape {
            written: 1.25,
            output: Some(5.0),
            read_most: 0.1,
        };
        let prices =
            |view: &crate::prices::ForkPrices| view.learned_for("claude", ["sonnet"], &shape).into_values().next();
        let reads = |history, backlog| {
            let mut grown = Grown::default();
            for run in 1..=history {
                grown.start(run, outline.cells[0].id.as_str());
                grown.round(run, "sonnet", Some(Measures::default()));
                grown.back(run, Some(report(64, 16, 0)), Some(back_of(true)));
            }
            for _ in 0..backlog {
                grown.ping("engineer", 0, report(16, 0, 16));
            }
            let mut tally = Tally::of_outline(&outline, &grown.work, &as_named);
            let held = tally.fork_prices("claude");

            let early = grown.next();
            grown.work.fork_began.push(work::ForkBegan {
                reading: None,
                at: early,
                run: RunId(1),
                round: 1,
                n: 1,
            });
            let run = history + 1;
            grown.start(run, outline.cells[1].id.as_str());
            grown.round(run, "sonnet", Some(Measures::default()));
            let catch_up = |tally: &mut Tally, work: &Work| {
                let before = decide::entries_read();
                let ((), reads) = crate::fork_reads::count(|| tally.catch_up_outline(&outline, work, &as_named));
                (decide::entries_read() - before, reads.price_summaries)
            };
            let association = catch_up(&mut tally, &grown.work);
            let associated = prices(&tally.fork_prices("claude")).expect("the deferred pings give a read rate");
            assert_eq!((associated.input, associated.read), (4.0, 1.0));

            grown.back(run, Some(report(32, 16, 0)), Some(back_of(true)));
            let round = catch_up(&mut tally, &grown.work);
            let with_round = prices(&tally.fork_prices("claude")).expect("the reports still give a fit");
            let expected_input = (history as f64 + 2.0) / (history as f64 / 4.0 + 1.0);
            assert!((with_round.input - expected_input).abs() < 1e-12);
            assert_eq!(with_round.read, 1.0);

            grown.ping("engineer", 0, report(32, 0, 16));
            let ping = catch_up(&mut tally, &grown.work);
            let current = prices(&tally.fork_prices("claude")).expect("the reports still give a fit");
            let expected_read = (backlog as f64 + 0.5) / (backlog as f64 + 0.25);
            assert!((current.input - expected_input).abs() < 1e-12);
            assert!((current.read - expected_read).abs() < 1e-12);
            assert!(prices(&held).is_none(), "the held view predates the association");

            let late = grown.next();
            grown.work.fork_began.push(work::ForkBegan {
                reading: None,
                at: late,
                run: RunId(1),
                round: 1,
                n: 2,
            });
            let mut snapshots = ForkRecovery::of_work(store::WorkNumber(1), &grown.work);
            let mut rebuilt = Tally::default();
            let line = |id: &CellId, _: decide::Seq| match outline.cell(id) {
                Some(cell) => RoundLine::in_outline(cell, &outline),
                None => RoundLine::Unreadable,
            };
            rebuilt.catch_up_with_fork_starts(
                (None, grown.work.readings.len()),
                &grown.work,
                (&from_of_block, &line),
                (true, &mut snapshots),
                &|id: &CellId| Some(id.clone()),
                &as_named,
            );
            assert!(
                prices(&snapshots[0].prices).is_none(),
                "the opening try is still in the future"
            );
            assert_eq!(prices(&snapshots[1].prices), Some(current));
            assert_eq!(prices(&rebuilt.fork_prices("claude")), Some(current));
            [association, round, ping]
        };
        let short = reads(4, 4);
        for (history, backlog) in [(128, 4), (4, 128)] {
            let long = reads(history, backlog);
            for (((small, small_summaries), (large, large_summaries)), (action, summaries)) in short
                .into_iter()
                .zip(long)
                .zip([("association", 2), ("round", 1), ("ping", 1)])
            {
                assert_eq!((small_summaries, large_summaries), (summaries, summaries), "{action}");
                // Only index probes can increase as the history grows.
                assert!(
                    large <= small + 12,
                    "{action} grew from {small} reads to {large} with {history} rounds and {backlog} pings"
                );
            }
        }
    }

    #[test]
    fn fork_session_membership_follows_round_start_and_only_a_later_rounds_first_try() {
        let outline = outline_with_agent();
        let cell = &outline.cells[0];
        let line = cell.line.as_deref().expect("the line");
        let line_of = |id: &CellId| outline.cell(id)?.line.clone();
        let catch_up = |tally: &mut Tally, work: &Work| {
            tally.catch_up_on(
                (Some("version"), 0),
                work,
                (&from_of_block, &line_now(&line_of)),
                true,
                &|id: &CellId| Some(id.clone()),
                &as_named,
            );
        };
        let mut tally = Tally::default();
        let mut grown = Grown::default();
        grown.start(1, cell.id.as_str());
        grown.round(1, "sonnet", None);
        let mut retry = grown.work.ran[0].clone();
        retry.at = grown.next();
        retry.attempt = 2;
        grown.work.ran.push(retry.clone());
        grown.back(1, Some(Spent::NOTHING), Some(back_of(true)));
        catch_up(&mut tally, &grown.work);
        let asked = |tally: &Tally, work: &Work| tally.fork_origin(work, RunId(1), 1).expect("the origin");
        assert_eq!(
            asked(&tally, &grown.work).0.first_later,
            None,
            "a retry of the source round is not later"
        );

        let run = RunId(2);
        grown.start(run.0, cell.id.as_str());
        let at = grown.next();
        grown.work.records.push_rounds(decide::Round { run, at });
        grown.work.given.insert((run, 1), work::Given::Task);
        grown.session(line, Why::Owner);
        catch_up(&mut tally, &grown.work);
        assert_eq!(
            asked(&tally, &grown.work).0.first_later,
            None,
            "the later round has no recorded attempt yet"
        );
        let first_later = grown.next();
        grown.work.ran.push(work::Ran {
            at: first_later,
            run,
            round: 1,
            attempt: 1,
            on: retry.on,
        });
        grown.back(run.0, Some(Spent::NOTHING), Some(back_of(true)));
        grown.start(3, cell.id.as_str());
        grown.round(3, "sonnet", None);
        grown.back(3, Some(Spent::NOTHING), Some(back_of(true)));
        catch_up(&mut tally, &grown.work);
        let rebuilt = Tally::of_outline(&outline, &grown.work, &as_named);
        for current in [&tally, &rebuilt] {
            let (origin, later) = asked(current, &grown.work);
            assert_eq!(origin.first_later, Some(first_later));
            assert_eq!(later.iter().collect::<Vec<_>>(), [(run, 1)]);
            assert_eq!(origin.cache_next, grown.work.time_of(first_later));
            let (last, later) = current
                .fork_origin(&grown.work, run, 1)
                .expect("the old session's last round");
            assert_eq!(last.first_later, None);
            assert!(later.is_empty());
        }
    }

    // A version that moves a cell to another line moves none of the rounds that ran before it: the cell `plan` ran on
    // the line `old` until the place `moved`, and runs on `engineer` after it. Every reading of a round's line, which
    // rounds a line has, its last return, the lines of the samples and the session each line's rounds count, gives the
    // round the line it began on. Fails where a round is read on the line the version the work is on now gives its cell.
    #[test]
    fn a_round_is_on_the_line_the_version_the_work_was_on_as_it_began_gives_its_cell() {
        let mut grown = Grown::default();
        grown.start(1, "plan");
        grown.session("old", Why::Owner);
        grown.round(1, "haiku", Some(measures(3, 500, 2_000)));
        grown.back(1, Some(spent_of(1_000, Some(2_500))), Some(back_of(true)));
        let moved = grown.place;
        grown.session("engineer", Why::Owner);
        grown.round(1, "opus", Some(measures(3, 500, 2_000)));
        grown.back(1, Some(spent_of(1_000, Some(3_000))), Some(back_of(true)));
        let line_was = |cell: &CellId, at: decide::Seq| match cell.as_str() {
            "plan" if at.0 <= moved => RoundLine::of(Some("old".to_string())),
            "plan" => RoundLine::of(Some("engineer".to_string())),
            _ => RoundLine::Engine,
        };
        let tally = caught_with(&grown.work, &line_was);
        let run = RunId(1);
        assert_eq!(tally.line_of_round(run, 1), Some("old"));
        assert_eq!(tally.line_of_round(run, 2), Some("engineer"));
        let [first, second] = [0, 1].map(|i| grown.work.records.rounds[i].at);
        let lines = &tally.detail().line_rounds;
        assert_eq!(lines.get("old"), Some(&vec![(first, run)]));
        assert_eq!(lines.get("engineer"), Some(&vec![(second, run)]));
        let returned = |i: usize| grown.work.records.returned[i].at;
        assert_eq!(tally.last_return("old"), Some((run, returned(0))));
        assert_eq!(tally.last_return("engineer"), Some((run, returned(1))));
        let sampled: Vec<Option<&str>> = tally.samples().iter().map(|sample| sample.line.as_deref()).collect();
        assert_eq!(sampled, [Some("old"), Some("engineer")]);
        assert_eq!(tally.first_unreadable(), None);
        // The sessions each line's rounds count: the session of `old` began before the first round and the one of
        // `engineer` between the two rounds, so the first round is in the first session of `old` and in no session of
        // `engineer`; what each session was begun on, and the context each last told, is that of the round of its line.
        let work = &grown.work;
        assert_eq!(tally.number_at("old", first), 1);
        assert_eq!(tally.number_at("engineer", first), 0);
        assert_eq!(tally.number_at("engineer", second), 1);
        let began_on = |line: &str, session: u32| tally.began_on(work, line, session).map(|on| on.model.as_str());
        assert_eq!(began_on("old", 1), Some("haiku"));
        assert_eq!(began_on("engineer", 1), Some("opus"));
        assert_eq!(
            began_on("engineer", 0),
            None,
            "no round of `engineer` ran before its first session"
        );
        let now = work.tick();
        assert_eq!(tally.context_before("old", 1, now), Some(2_500));
        assert_eq!(tally.context_before("engineer", 1, now), Some(3_000));
        assert_eq!(tally.context_before("engineer", 0, now), None);
    }

    #[test]
    fn a_fork_page_keeps_its_rounds_when_a_later_flow_moves_the_cell_to_another_line() {
        let before = outline_with_agent();
        let cell = &before.cells[0];
        let original_line = cell.line.as_deref().expect("the original line");
        let mut grown = Grown::default();
        let ran = |grown: &mut Grown, n| {
            grown.start(n, cell.id.as_str());
            grown.round(n, "sonnet", None);
            grown.back(n, Some(Spent::NOTHING), Some(back_of(true)));
        };
        for n in 1..=43 {
            if n == 22 {
                grown.session("later", Why::Owner);
            }
            ran(&mut grown, n);
        }
        let target = (RunId(1), 1);
        let initial = Tally::of_outline(&before, &grown.work, &as_named);
        let (_, skipped) = initial
            .fork_origin(&grown.work, target.0, target.1)
            .expect("the session");
        let first = skipped.first_page();
        assert_eq!(first.remaining, 22);
        assert_eq!(first.rounds.len(), 20);

        let moved = grown.place;
        let mut after = before.clone();
        after.cells[0].line = Some("later".to_string());
        ran(&mut grown, 44);
        let line_of = |cell: &CellId| after.cell(cell)?.line.clone();
        let line_was = |cell: &CellId, at: decide::Seq| {
            if at.0 <= moved {
                RoundLine::of(Some(original_line.to_string()))
            } else {
                RoundLine::of(line_of(cell))
            }
        };
        let mut resumed = Tally::default();
        resumed.catch_up_on(
            (Some("moved"), 1),
            &grown.work,
            (&from_of_block, &line_was),
            true,
            &|cell: &CellId| Some(cell.clone()),
            &as_named,
        );
        let second = resumed
            .fork_later_page(&grown.work, target, skipped.through().expect("the cut"), 20)
            .expect("the original page is still available");
        assert_eq!(second.rounds, (22..=41).map(|n| (RunId(n), 1)).collect::<Vec<_>>());
        assert_eq!(second.remaining, 2);
    }

    // A round of an engine's act is on no line, and a work kept before versions has none to read: neither is a fault.
    // A round whose cell the version has none of is the engine's fault, found by its run, number and cell. Fails where
    // either is taken for the other.
    #[test]
    fn a_round_on_no_line_is_no_fault_and_one_whose_cell_its_version_lacks_is() {
        let mut grown = Grown::default();
        grown.start(1, "merge");
        grown.round(1, "opus", None);
        grown.start(2, "plan");
        grown.round(2, "opus", None);
        let kind = |cell: &CellId, _: decide::Seq| match cell.as_str() {
            "merge" => RoundLine::Engine,
            _ => RoundLine::BeforeVersions,
        };
        let tally = caught_with(&grown.work, &kind);
        assert_eq!(tally.round_line(RunId(1), 1), Some(&RoundLine::Engine));
        assert_eq!(tally.round_line(RunId(2), 1), Some(&RoundLine::BeforeVersions));
        assert_eq!(tally.line_of_round(RunId(1), 1), None);
        assert_eq!(tally.first_unreadable(), None);
        let lacks = |cell: &CellId, _: decide::Seq| match cell.as_str() {
            "plan" => RoundLine::Unreadable,
            _ => RoundLine::Engine,
        };
        let tally = caught_with(&grown.work, &lacks);
        assert_eq!(tally.first_unreadable(), Some((RunId(2), 1, &CellId::from("plan"))));
        assert_eq!(tally.line_of_round(RunId(2), 1), None);
    }

    // One more round reads the entries it adds and no others, however many rounds came before: fails where catching
    // up reads the starts, rounds, returns, tries or pings of the work again through the tally. What it counts is what
    // the tally counts it read; a plain scan of a list of the work, as of the tries or the measures in `work_out`, is
    // counted by nothing, and this test does not see one until the lists of the work count what is read through them,
    // as is planned, with a test of every kind of event the engine takes that covers `work_out`.
    #[test]
    fn one_more_round_reads_as_many_entries_on_a_long_history_as_on_a_short_one() {
        let read_for_one_more = |rounds: u64| {
            let mut grown = Grown::default();
            let mut tally = Tally::default();
            let now = |cell: &CellId| Some(cell.clone());
            let round = |grown: &mut Grown, run: u64| {
                grown.start(run, "build");
                grown.round(run, "opus", Some(measures(3, 500, 2_000)));
                grown.back(run, Some(spent_of(1_000, Some(2_500))), Some(back_of(true)));
            };
            for run in 1..=rounds {
                round(&mut grown, run);
                grown.ping("engineer", 0, spent_of(10, Some(2_600)));
            }
            tally.catch_up(
                (Some("1"), 0),
                &grown.work,
                (&from_of_block, &crate::history::line_now(&line_of_cell)),
                &now,
                &as_named,
            );
            round(&mut grown, rounds + 1);
            let before = TALLY_READ.with(std::cell::Cell::get);
            tally.catch_up(
                (Some("1"), 0),
                &grown.work,
                (&from_of_block, &crate::history::line_now(&line_of_cell)),
                &now,
                &as_named,
            );
            let read = TALLY_READ.with(std::cell::Cell::get) - before;
            assert_eq!(tally.samples().len() as u64, rounds + 1);
            read
        };
        assert_eq!(read_for_one_more(10), read_for_one_more(1_000));
        assert_eq!(
            read_for_one_more(10),
            8,
            "a start, a round, a try and a return as it catches up; the measures, the try and the context before it as \
             the round is worked out; and the try again as the work's usage counts the round"
        );
    }

    impl Grown {
        /// The block written by a person or from outside the work, holding nothing where `empty` says: a clear.
        fn wrote_empty(&mut self, block: &str, by: decide::Outsider, empty: bool) {
            let at = self.next();
            self.work.records.push_written(decide::Written {
                block: block.into(),
                by,
                matters: true,
                value: None,
                empty,
                said_to: None,
                exchange: None,
                at,
            });
        }

        /// A question asked by the run, or by the engine where `engine` says, then the version of the cell's questions
        /// written from outside the work in the same act.
        fn asked(&mut self, run: u64, engine: bool) {
            let at = self.next();
            self.work.records.push_questions(decide::Questioned {
                name: "scope".to_string(),
                cell: CellId::from("plan"),
                run: RunId(run),
                engine,
                waits: false,
                withdrawn: false,
                at,
            });
            self.written_in_step("answers");
        }

        /// The owner's answer, then the version of the cell's questions written from outside the work in the same act.
        fn answered(&mut self) {
            let version = (self.work.records.questions.last()).map_or(decide::Seq(1), |asked| asked.at);
            let at = self.next();
            self.work.records.push_answers(decide::Answered {
                question: "scope".to_string(),
                version,
                option: 1,
                why: None,
                at,
            });
            self.written_in_step("answers");
        }

        /// A write of the block from outside the work at the next place, in the moment of the place before it.
        fn written_in_step(&mut self, block: &str) {
            let at = self.in_step();
            self.work.records.push_written(decide::Written {
                block: block.into(),
                by: decide::Outsider::Outside,
                matters: true,
                value: None,
                empty: false,
                said_to: None,
                exchange: None,
                at,
            });
        }

        /// The work paused, or let on, by a person or by the engine.
        fn paused(&mut self, paused: bool, by: decide::Pauser) {
            let at = self.next();
            self.work.records.push_pauses(decide::Pause {
                paused,
                at,
                by,
                why: paused.then(|| "it waits".to_string()),
                waits_for: Vec::new(),
                batch: None,
                waits_on_owner: false,
            });
        }

        /// The work reopened, with the pause the reopen makes in the moment of it, one place after it.
        fn reopened(&mut self) {
            let at = self.next();
            self.work.records.push_reopens(at);
            let pause = self.in_step();
            self.work.records.push_pauses(decide::Pause {
                paused: true,
                at: pause,
                by: decide::Pauser::Person,
                why: None,
                waits_for: Vec::new(),
                batch: None,
                waits_on_owner: false,
            });
        }

        /// The work cancelled.
        fn cancelled(&mut self) {
            let at = self.next();
            self.work.records.push_cancels(at);
        }

        /// The work ended as merged outside the engine.
        fn merged_outside(&mut self) {
            let at = self.next();
            self.work
                .records
                .push_outside_merges(decide::OutsideMerge { at, pull: 7, why: None });
        }

        /// A person's write at the next place, in a moment whose time is `time`: of a clock that went back where it is
        /// before the times of the moments before it.
        fn wrote_at_time(&mut self, block: &str, time: u64) {
            self.place += 1;
            let at = decide::Seq(self.place);
            self.work.moments.push(work::Moment {
                from: at,
                at: work::Time(time),
                launch: None,
                applied: None,
            });
            self.work.records.push_written(decide::Written {
                block: block.into(),
                by: decide::Outsider::Person,
                matters: true,
                value: None,
                empty: false,
                said_to: None,
                exchange: None,
                at,
            });
        }
    }

    /// Catches the tally up with the work on the version of the flow named `version`, each block's source as `from`
    /// reads it, and holds where each run's entries are, and the item's record with them, to the reading of the whole.
    fn record_agrees(
        tally: &mut Tally,
        work: &Work,
        version: &str,
        from: &dyn Fn(&decide::BlockId) -> Option<String>,
        what: &str,
    ) {
        let now = |cell: &CellId| Some(cell.clone());
        tally.catch_up(
            (Some(version), work.readings.len()),
            work,
            (from, &crate::history::line_now(&line_of_cell)),
            &now,
            &as_named,
        );
        assert_eq!(
            tally.detail,
            detail_read(work, &line_of_cell, from),
            "the item's record, {what}"
        );
    }

    /// The steps of a work whose item's record holds every kind of entry, each step with the entries of the record the
    /// rule of who did it gives (`by_a_person`), and the engine's pauses, it adds: a person's write and a clear by the
    /// owner; the owner's words; a write from outside that is no one's; a question of a run and of the engine, each
    /// answered by no one's version, and the owner's answer; a pause by a person, a letting on and a pause by the
    /// engine; a cell let go on; a cancel; a reopen with its own pause, which is the reopen's; an end outside the
    /// engine; and a person's write in a moment the clock went back to.
    fn record_steps() -> Vec<(Step, usize, usize)> {
        let step = |f: fn(&mut Grown)| -> Step { Box::new(f) };
        vec![
            (step(|g| g.wrote("request", decide::Outsider::Person)), 1, 0),
            (step(|g| g.wrote_empty("request", decide::Outsider::Person, true)), 1, 0),
            (step(|g| g.wrote("words", decide::Outsider::Outside)), 1, 0),
            (step(|g| g.wrote("main", decide::Outsider::Outside)), 0, 0),
            (step(|g| g.start(1, "plan")), 0, 0),
            (step(|g| g.asked(1, false)), 0, 0),
            (step(|g| g.answered()), 1, 0),
            (step(|g| g.asked(1, true)), 0, 0),
            (step(|g| g.paused(true, decide::Pauser::Person)), 1, 0),
            (step(|g| g.paused(false, decide::Pauser::Person)), 1, 0),
            (step(|g| g.paused(true, decide::Pauser::Engine)), 0, 1),
            (step(|g| g.let_go("plan")), 1, 0),
            (step(|g| g.cancelled()), 1, 0),
            (step(|g| g.reopened()), 1, 0),
            (step(|g| g.paused(false, decide::Pauser::Engine)), 1, 0),
            (step(|g| g.merged_outside()), 1, 0),
            (step(|g| g.wrote_at_time("request", 500)), 1, 0),
        ]
    }

    // The entries of the item's record and the engine's pauses, caught up after each entry, are those the reading of the
    // whole finds by the rule of each kind, in the order of their times and then of their places: a person's write and a
    // clear; the owner's words and the owner's answer from outside, and no write of another source, nor the version of
    // a run's question or of the engine's own; a pause by a person and a letting on, but the pause a reopen makes; each
    // let go, cancel, reopen and end outside the engine; the engine's pauses apart; and a write in a moment the clock
    // went back to, before those of later times. Caught up once, the tally is the same. Fails where a kind is missed or
    // taken by the wrong rule, or the entries keep the order they were read in.
    #[test]
    fn the_items_record_caught_up_after_each_entry_is_the_reading_of_the_whole() {
        let mut grown = Grown::default();
        let mut tally = Tally::default();
        let (mut entries, mut engine) = (0, 0);
        for (n, (step, record, pauses)) in record_steps().into_iter().enumerate() {
            step(&mut grown);
            (entries, engine) = (entries + record, engine + pauses);
            record_agrees(&mut tally, &grown.work, "1", &from_of_block, &format!("after step {n}"));
            assert_eq!(
                (tally.detail.record.len(), tally.detail.engine_pauses.len()),
                (entries, engine),
                "the entries of the record and the engine's pauses after step {n}: {:?}",
                tally.detail.record
            );
        }
        let earliest = (tally.detail.record.first()).map(|(_, at, _)| *at);
        assert_eq!(
            earliest,
            Some(decide::Seq(grown.place)),
            "the write in a moment the clock went back to stands first, by its time: {:?}",
            tally.detail.record
        );
        assert_eq!(tally.detail.record_fault, None);
        let mut once = Tally::default();
        record_agrees(&mut once, &grown.work, "1", &from_of_block, "caught up once");
        assert_eq!(once.detail, tally.detail, "caught up once and entry by entry");
    }

    // Of each block, the one cell whose runs wrote every version of it that holds something is kept as the work grows,
    // and each cell's starts in the order of their places, caught up after each entry as reading every entry gives them:
    // `text` written by `plan` alone, `notes` by `plan` and then by `build`, `merged` by `build` and by a person, and
    // `review` by `plan` and by `build` with a version that holds nothing; `plan` started three times and `build` once.
    // Fails where a version that holds nothing, a person's write or a second cell is not taken in, or where a cell's
    // starts are lost or kept out of the order of their places.
    #[test]
    fn the_one_writer_of_each_block_and_each_cells_starts_are_kept_as_every_entry_gives_them() {
        fn finish(grown: &mut Grown, run: u64, writes: &[(&str, bool)]) {
            let at = grown.next();
            grown.work.records.push_finished(decide::Finished {
                run: RunId(run),
                at,
                writes: (writes.iter())
                    .map(|&(block, empty)| decide::Write {
                        block: block.into(),
                        meaning_unchanged: false,
                        value: None,
                        empty,
                    })
                    .collect(),
                dealt_with: None,
                waits_for: None,
            });
        }
        let steps: Vec<Step> = vec![
            Box::new(|g: &mut Grown| g.start(1, "plan")),
            Box::new(|g: &mut Grown| finish(g, 1, &[("text", false), ("notes", false), ("review", false)])),
            Box::new(|g: &mut Grown| g.start(2, "build")),
            Box::new(|g: &mut Grown| finish(g, 2, &[("notes", false), ("merged", false), ("review", true)])),
            Box::new(|g: &mut Grown| g.wrote("merged", decide::Outsider::Person)),
            Box::new(|g: &mut Grown| g.start(3, "plan")),
            Box::new(|g: &mut Grown| finish(g, 3, &[("text", false)])),
            Box::new(|g: &mut Grown| g.start(4, "plan")),
        ];
        let mut grown = Grown::default();
        let mut tally = Tally::default();
        for (n, step) in steps.iter().enumerate() {
            step(&mut grown);
            record_agrees(&mut tally, &grown.work, "1", &from_of_block, &format!("after step {n}"));
        }
        let writer = |block: &str| tally.detail.writer(&decide::BlockId::from(block)).map(CellId::as_str);
        assert_eq!(
            [writer("text"), writer("notes"), writer("merged"), writer("review")],
            [Some("plan"), None, None, Some("plan")]
        );
        let starts = |cell: &str| tally.detail.cell_starts.get(&CellId::from(cell)).cloned();
        let plan = starts("plan").expect("the starts of plan");
        assert!(plan.is_sorted() && plan.len() == 3, "{plan:?}");
        assert_eq!(starts("build").map(|starts| starts.len()), Some(1));
    }

    // What starts the tally over starts the item's record over with it: on a version where the block `notes` comes from
    // the owner's words, the writes of it made before are entries from the first; and records thrown away after a store
    // refused their step, as a reload reads them, keep none of the step's entries. An entry whose time the records do not
    // keep is the record's fault. Fails where the record keeps what was read on the version before, or the thrown-away
    // writes.
    #[test]
    fn the_items_record_starts_over_with_the_tally() {
        let mut grown = Grown::default();
        let mut tally = Tally::default();
        grown.wrote("notes", decide::Outsider::Outside);
        grown.wrote("request", decide::Outsider::Person);
        record_agrees(&mut tally, &grown.work, "1", &from_of_block, "on the first version");
        assert_eq!(tally.detail.record.len(), 1, "{:?}", tally.detail.record);
        let notes_are_words = |block: &decide::BlockId| match block.as_str() {
            "notes" => Some(flow::WORDS.to_string()),
            _ => from_of_block(block),
        };
        record_agrees(
            &mut tally,
            &grown.work,
            "2",
            &notes_are_words,
            "on a version where notes are words",
        );
        assert_eq!(tally.detail.record.len(), 2, "{:?}", tally.detail.record);
        // A step whose save the store refused: its writes are thrown away, as a reload reads the records again.
        let kept = grown.work.clone();
        grown.wrote("request", decide::Outsider::Person);
        record_agrees(&mut tally, &grown.work, "2", &notes_are_words, "with the step");
        assert_eq!(tally.detail.record.len(), 3);
        record_agrees(&mut tally, &kept, "2", &notes_are_words, "the step thrown away");
        assert_eq!(tally.detail.record.len(), 2, "{:?}", tally.detail.record);
        // An entry before the first moment has no time.
        let mut untimed = Grown::default();
        untimed.place += 1;
        untimed.work.records.push_cancels(decide::Seq(untimed.place));
        untimed.wrote("request", decide::Outsider::Person);
        let mut tally = Tally::default();
        record_agrees(
            &mut tally,
            &untimed.work,
            "1",
            &from_of_block,
            "with an entry of no time",
        );
        assert_eq!(tally.detail.record_fault, Some(decide::Seq(1)));
    }

    // One more entry of the item's record reads that entry and no others, however long the record: fails where the
    // catch-up reads the writes, the pauses or any list of the record again, or sorts what it kept.
    #[test]
    fn one_more_entry_of_the_record_reads_as_many_entries_on_a_long_record_as_on_a_short_one() {
        let read_for_one_more = |entries: usize| {
            let mut grown = Grown::default();
            let mut tally = Tally::default();
            let now = |cell: &CellId| Some(cell.clone());
            for n in 0..entries {
                match n % 10 {
                    0 => grown.paused(true, decide::Pauser::Engine),
                    5 => grown.paused(n % 20 == 5, decide::Pauser::Person),
                    _ => grown.wrote("request", decide::Outsider::Person),
                }
            }
            tally.catch_up(
                (Some("1"), 0),
                &grown.work,
                (&from_of_block, &crate::history::line_now(&line_of_cell)),
                &now,
                &as_named,
            );
            grown.wrote("request", decide::Outsider::Person);
            let before = TALLY_READ.with(std::cell::Cell::get);
            tally.catch_up(
                (Some("1"), 0),
                &grown.work,
                (&from_of_block, &crate::history::line_now(&line_of_cell)),
                &now,
                &as_named,
            );
            let read = TALLY_READ.with(std::cell::Cell::get) - before;
            assert_eq!(
                tally.detail.record.len() + tally.detail.engine_pauses.len(),
                entries + 1
            );
            read
        };
        assert_eq!(read_for_one_more(50), read_for_one_more(5_000));
        assert_eq!(read_for_one_more(50), 1, "the one write");
    }
}
