//! What a measured quantity is judged by: the history of its own kind, never a number set by hand (principle
//! `judged-by-own-history`). The driver alone sees every work, so it gathers the history from the records of every
//! work on a flow of the same name, and gives each judgment its line.
//!
//! A line stands past the largest value of the history by as much as that is past its median: `2 × largest − median`,
//! in the quantity's own units, so that it reaches as far out as the history itself does. A round is judged against
//! the rounds of its own cell where at least [`HISTORY_SAMPLES`] of them tell the quantity,
//! with a median above nothing, since a history with no scale gives no line; otherwise against every round of the
//! flow, where a median of nothing is usual and only a history of nothing at all gives no line; and with fewer there
//! too, it is not judged. A round that went past the lines of a signal that stops a round, stopped or let run, never
//! enters the history: what nothing explained never becomes the measure of what is usual, which it would raise for
//! good.

use decide::run::Failure;
use decide::{CellId, RunId};
use flow::Compiled;
use work::{Back, Measures, Spent, Work};

use crate::prices::ModelOf;
use crate::timed::Suites;

/// How many values a history needs at least before it gives a line: 19, of which a value of the same kind is the largest
/// one time in twenty, so that a line from fewer would stand on too little. It is the same for every installation, and
/// the policy a judgment is made under carries it ([`crate::Policy`]).
pub const HISTORY_SAMPLES: usize = 19;

/// The line of a history: past its largest value by as much as that is past its median. None for an empty one.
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

/// The line of a history whose values are sorted, the smallest first.
fn line_of_sorted<S: Sorted + ?Sized>(sorted: &S) -> Option<f64> {
    let last = sorted.count().checked_sub(1)?;
    Some(2.0 * sorted.nth(last) - median_of_sorted(sorted)?)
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
    /// The other works of the flow.
    Works,
    /// The rounds of the line.
    Line,
    /// The calls of the tool.
    Tool,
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

/// The rounds of a work that are history: those that ended and whose carrier said what their calls came to, at least
/// one, but for those the run guard stopped; each one's model by the name `model_of` gives it.
pub fn samples(flow: &Compiled, work: &Work, model_of: ModelOf<'_>) -> Vec<Sample> {
    let line_of = |cell: &CellId| (flow.cells.iter()).find(|c| c.id == *cell).and_then(|c| c.line.clone());
    samples_read(work, &line_of, &|cell| Some(cell.clone()), model_of)
}

/// The rounds of a work that are history ([`samples`]), the line of each round's cell as `line_of` tells it, of the
/// version the work ran on, its cell as `now` reads it on the flow installed, and its model by the name `model_of`
/// gives it.
pub fn samples_read(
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
            work.back.get(&key),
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
        if guarded || measures.crossed || measures.calls == 0 {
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

/// The lines a round of a cell is judged by, each none where too few rounds tell it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Lines {
    /// The tokens its context grows by over the round.
    pub added: Option<Line>,
    /// The tokens its context grows by for each call after the first.
    pub rate: Option<Line>,
    /// The rise of its first call's prompt over the session's last before the round.
    pub jump: Option<Line>,
    /// That rise for each character of the message the round was given.
    pub ratio: Option<Line>,
    /// What it costs, in millionths of a dollar, among rounds on the same model.
    pub cost: Option<Line>,
    /// How long it takes, in milliseconds.
    pub time: Option<Line>,
    /// What a work of the flow spends in all, in millionths of a dollar, as the flow's other works have.
    pub work_spent: Option<Line>,
    /// How long the rounds of a work of the flow take in all, in milliseconds, as the flow's other works' have.
    pub work_time: Option<Line>,
    /// For the engine's own rounds: how long one test of the project's CI may run before it is stopped, in
    /// milliseconds, as the history of the project's merged checks says it ([`crate::timed::test_time`]).
    pub test_time: Option<f64>,
    /// For the engine's own rounds: the merged checks of the project by machine, which the check before a merge judges
    /// the tests' times in by ([`crate::timed::slower`]).
    pub suites: Suites,
    /// For the engine's own rounds: what the readings on the heads of main say of each test and each named check of the
    /// project, which the check before a merge reads before it runs anything on main ([`crate::red_main::Known`]).
    pub on_main: Vec<crate::red_main::Known>,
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
                .filter(|s| !s.spent.unpriced)
                .map(|s| s.spent.usd_micros as f64)
                .collect()
        };
        Lines {
            added: whole(&|s| Some(s.measures.added as f64)),
            rate: whole(&|s| s.measures.rate().map(|r| r as f64)),
            jump: whole(&|s| s.jump().map(|j| j as f64)),
            ratio: whole(&Sample::ratio),
            cost: judged(&on_model(&own), &on_model(&every), least, Scope::Cell, Scope::Flow),
            time: whole(&|s| s.ms.map(|ms| ms as f64)),
            work_spent: None,
            work_time: None,
            test_time: None,
            suites: Suites::default(),
            on_main: Vec::new(),
        }
    }
}

/// Whether any call of the work, a round, a keep-warm ping or a fork, has a cost that is not known: what [`totals`]
/// gives of the work is then no more than what is known of it.
pub fn has_unpriced(work: &Work) -> bool {
    work.spent.values().any(|s| s.unpriced) || (work.spent_beside_rounds().iter()).any(|call| call.spent.unpriced)
}

/// What a work has spent in all, in millionths of a dollar, its keep-warm pings and its forks with its rounds, and how long its rounds
/// have taken in all, in milliseconds, as its records say. A call whose cost is not known counts as what is known of
/// it ([`has_unpriced`]).
pub fn totals(work: &Work) -> (f64, f64) {
    let beside: u64 = (work.spent_beside_rounds().iter())
        .map(|call| call.spent.usd_micros)
        .sum();
    let spent: u64 = work.spent.values().map(|s| s.usd_micros).sum::<u64>() + beside;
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
    fn ratio(&self) -> Option<f64> {
        let jump = self.jump()? as f64;
        (self.measures.given > 0).then(|| jump / self.measures.given as f64)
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
    let on_line = |r: RunId| {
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
    let on_line = |r: RunId| line_of_run(flow, work, r) == Some(line);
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
        if !on_line(round.run) {
            continue;
        }
        let began = work::sessions::start(work, round.run, k);
        let ended = (r.returned.iter()).filter(|e| e.run == round.run).nth(k - 1);
        let (Some(ended), Some(back)) = (ended, work.back.get(&(round.run, k))) else {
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

/// The line of what works of a flow come to, from what each of the others came to: none where fewer than `least`
/// tell it.
pub fn works_line(others: &[f64], least: usize) -> Option<Line> {
    judged(others, &[], least, Scope::Works, Scope::Works)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_a_work_has_spent_in_all_counts_its_rounds_its_pings_and_its_forks() {
        let mut work = Work::default();
        let cost = |usd_micros| work::Spent {
            usd_micros,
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
            at: decide::Seq(6),
            run: decide::RunId(1),
            round: 1,
            usd_micros: 300_000,
            unpriced: false,
            uncached_tokens: 0,
            cache_written_tokens: None,
            cached_tokens: 0,
            output_tokens: 0,
        });
        assert_eq!(totals(&work).0, 1_320_000.0, "a fork counts in what the work spent");
        assert!(!has_unpriced(&work), "every cost is known");
        work.spent.insert((decide::RunId(1), 2), work::Spent::not_known());
        assert!(has_unpriced(&work), "a round whose cost is not known");
        work.spent.remove(&(decide::RunId(1), 2));
        work.pinged.push(work::Pinged {
            at: decide::Seq(7),
            line: "engineer".to_string(),
            session: 0,
            spent: work::Spent::not_known(),
            failed: None,
        });
        assert!(has_unpriced(&work), "a ping whose cost is not known");
    }

    #[test]
    fn a_line_stands_past_the_largest_value_by_as_much_as_that_is_past_the_median() {
        assert_eq!(line(&[1.0, 2.0, 3.0, 10.0]), Some(17.5));
        assert_eq!(line(&[4.0]), Some(4.0));
        assert_eq!(line(&[]), None);
    }

    #[test]
    fn a_cells_own_rounds_give_its_line_once_there_are_enough_of_them_with_a_scale() {
        let own = [1.0, 2.0, 3.0];
        let any = [1.0, 2.0, 3.0, 50.0];
        let line = judged(&own, &any, 3, Scope::Cell, Scope::Flow).unwrap();
        assert_eq!((line.value, line.samples, line.scope), (4.0, 3, Scope::Cell));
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
                calls,
                added,
                first_context: Some(1_100),
                given: 50,
                ..Measures::default()
            },
            spent: Spent {
                usd_micros: usd,
                context_tokens: Some(added + 1_000),
                ..Spent::NOTHING
            },
            model: Some(model.to_string()),
            ms: Some(60_000),
            before: Some(1_000),
        }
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
        let added = lines.added.expect("a line of growth");
        assert_eq!((added.value, added.samples, added.scope), (400.0, 3, Scope::Cell));
        let cost = lines.cost.expect("a line of cost");
        assert_eq!(
            (cost.samples, cost.scope),
            (3, Scope::Flow),
            "two of its own on the model are too few"
        );
        let jump = lines.jump.expect("a line of the jump");
        assert_eq!(jump.value, 100.0);
        assert_eq!(lines.ratio.expect("a line of the jump per character").value, 2.0);
        // A cell with too few rounds of its own is judged by the flow's.
        let build = Lines::of(&history, &CellId::from("build"), "opus", 3);
        assert_eq!(build.added.expect("the flow's line").scope, Scope::Flow);
    }
}
