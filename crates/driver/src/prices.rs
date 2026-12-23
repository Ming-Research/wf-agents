//! What a model's tokens cost, as the agents' program's own reports of a work's calls show it, and how many keep-warm
//! pings a wait of a session on the model is worth. No model is named here, and the engine keeps no table of prices: a
//! model released tomorrow is priced and kept warm from what the program reports of it, as one released before is.
//!
//! The service a program calls prices every model in one shape, which the program says ([`Shape`]), from what a token
//! sent fresh costs: a write to the prompt cache and a token that comes back each cost a number of those; a read from
//! the cache costs a share of it that differs from model to model. So two prices make a model's: a token sent fresh,
//! and a token read from the cache. What the program reports a round or a keep-warm ping cost is its tokens at those two
//! prices, and the reports of the work's rounds and pings on a model, which mix reading, writing and answering in
//! different measure, tell the two prices that fit them best ([`learned`]). A cost the engine worked out itself, its
//! program having printed no result to say it, is no report and is left out. A model is known by the name its program
//! gives it without what it writes beside it for how it runs it, as the program says ([`crate::Policy::model_of`]).
//!
//! A ping is worth sending while what it costs, reading the session once, is less than what it saves: the session
//! written to the cache again at the next round, beyond reading it then. Both are the session's tokens at the model's
//! prices, so the number of pings a wait is worth is the ratio of the two prices less one, whatever the session's size
//! ([`Prices::pings_worth`]). Where the work's reports do not tell a model's prices, as before its second report, a wait
//! is worth what it is at the dearest a read is on any of the service's models ([`Shape::unmeasured_pings`]), so that
//! many pings are worth sending whatever the model.

use std::collections::{BTreeMap, BTreeSet};

use decide::{CellId, RunId, SharedMap, count_read};
use flow::Compiled;
use work::{Spent, Took, Work};

use crate::history::Tally;

/// How the service the agents' program calls prices a model's tokens, each as a number of tokens sent fresh: a write
/// to the prompt cache, kept as long as the program keeps its sessions there, and a token that comes back, where that
/// is the same share on every model, none where it is not; and the most a token read from the cache costs on any of
/// its models. The program says it; none is written here.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shape {
    pub written: f64,
    pub output: Option<f64>,
    pub read_most: f64,
}

impl Shape {
    /// How many pings one wait of a session is worth where nothing tells its model's prices: as many as at the dearest
    /// a read is on any of the service's models, so that none is sent that is not worth it whatever the model.
    pub fn unmeasured_pings(&self) -> u32 {
        Prices {
            input: 1.0,
            read: self.read_most,
            output: None,
        }
        .pings_worth(self)
    }
}

/// What a model's tokens cost, in millionths of a dollar a token, which is dollars a million tokens: one sent fresh,
/// neither read from the cache nor written to it, one read from the cache, and one that comes back where it is given.
/// What a write costs follows from the first in the service's shape ([`Shape`]), and so does what a token that comes
/// back costs where it is not given: the work's reports tell only the first two.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Prices {
    pub input: f64,
    pub read: f64,
    pub output: Option<f64>,
}

impl Prices {
    /// How many keep-warm pings one wait of a session on the model is worth, in the service's shape: as many as cost,
    /// each reading the session, no more than writing it to the cache again would beyond reading it, which a ping saves
    /// where the session's next round comes before the cache lets it go.
    pub fn pings_worth(&self, shape: &Shape) -> u32 {
        // The small margin keeps a ratio such as 16.0 / 0.2, which floating point may make 79.99..., at 80.
        let pings = shape.written * self.input / self.read - 1.0 + 1e-9;
        // A float past what a u32 holds is cast to the most it holds, and one that is no number to none.
        pings.max(0.0).floor() as u32
    }
}

/// The model a try ran on, by the name of the model it names whatever its program writes beside it ([`model_of`]).
pub type ModelOf<'a> = &'a dyn Fn(&str, &str) -> String;

/// A model as the prices know it: the name of the program it ran under and the model's name by [`ModelOf`]. Two
/// programs may name a model alike, and each is priced from its own reports.
pub type Priced = (String, String);

/// What a token sent fresh costs, in millionths of a dollar, as these reports of one model tell it, in the program's
/// shape; none where they cannot tell it ([`Reports::prices`]).
pub fn fit_input<'a>(took: impl IntoIterator<Item = &'a Took>, shape: &Shape) -> Option<f64> {
    let mut reports = Reports::default();
    for took in took {
        reports.add_took(took, shape);
    }
    reports.prices().map(|prices| prices.input)
}

/// What a fork of a session that holds `held` tokens may cost, in millionths of a dollar, where the program sends
/// `messages` messages: the lowest reads the whole session from the cache each time, the highest writes it there anew
/// first. What the fork writes back is left out, being small beside what it reads.
pub fn fork_estimate(prices: Prices, shape: &Shape, held: u64, messages: usize) -> (u64, u64) {
    let held = held as f64;
    let messages = messages.max(1) as f64;
    let low = messages * held * prices.read;
    let high = held * shape.written * prices.input + (messages - 1.0) * held * prices.read;
    (low.round() as u64, high.round() as u64)
}

/// The reports for one program as of a fork's recorded start. Copies share the map until a model's summary changes.
#[derive(Clone, Debug, Default)]
pub struct ForkPrices(SharedMap<String, ModelReports>);

pub(crate) fn count_summary_read() {
    count_read(1);
    crate::fork_reads::record(|reads| reads.price_summaries += 1);
}

impl ForkPrices {
    pub(crate) fn report(&mut self, model: String, took: &Took) {
        count_summary_read();
        self.0.get_or_default(model).add(took);
    }

    pub(crate) fn merge(&mut self, model: String, pending: ModelReports) {
        count_summary_read();
        self.0.get_or_default(model).merge(pending);
    }

    /// Fits prices only for the named models of the fork's program.
    pub fn learned_for<'a>(
        &self,
        program: &str,
        models: impl IntoIterator<Item = &'a str>,
        shape: &Shape,
    ) -> BTreeMap<Priced, Prices> {
        models
            .into_iter()
            .filter_map(|model| {
                count_summary_read();
                let prices = self.0.get(model)?.fit(shape)?;
                Some(((program.to_string(), model.to_string()), prices))
            })
            .collect()
    }
}

/// Four token counts divided by price, and the ten distinct products of those counts. A pending ping can
/// contribute before its program is known. The program's multipliers enter only when the prices are fitted.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct ModelReports([Compensated; 14]);

impl ModelReports {
    /// Adds a report with a positive known cost and a known cache write count.
    pub(crate) fn add(&mut self, took: &Took) {
        let written = took
            .cache_written_tokens
            .expect("an eligible report splits cache writes");
        let cost = took.usd_micros as f64;
        let x = took.uncached_tokens.saturating_sub(written) as f64 / cost;
        let y = written as f64 / cost;
        let z = took.output_tokens as f64 / cost;
        let b = took.cached_tokens as f64 / cost;
        let terms = [
            x,
            y,
            z,
            b,
            x * x,
            x * y,
            x * z,
            x * b,
            y * y,
            y * z,
            y * b,
            z * z,
            z * b,
            b * b,
        ];
        for (sum, term) in self.0.iter_mut().zip(terms) {
            sum.add(term);
        }
    }

    pub(crate) fn merge(&mut self, pending: Self) {
        for (sum, other) in self.0.iter_mut().zip(pending.0) {
            sum.add(other.sum);
            sum.correction += other.correction;
        }
    }

    fn fit(&self, shape: &Shape) -> Option<Prices> {
        let [x, y, z, b, xx, xy, xz, xb, yy, yz, yb, zz, zb, bb] = self.0.map(|s| s.sum + s.correction);
        let w = shape.written;
        let o = shape.output?;
        Reports {
            aa: xx + 2.0 * w * xy + 2.0 * o * xz + w * w * yy + 2.0 * w * o * yz + o * o * zz,
            ab: xb + w * yb + o * zb,
            bb,
            a: x + w * y + o * z,
            b,
        }
        .prices()
    }
}

#[derive(Clone, Copy, Debug, Default)]
struct Compensated {
    sum: f64,
    correction: f64,
}

impl Compensated {
    fn add(&mut self, term: f64) {
        let next = self.sum + term;
        self.correction += (self.sum.max(term) - next) + self.sum.min(term);
        self.sum = next;
    }
}

/// What the tokens of the model `model` of the program `program` cost, in the service's shape, as the work's own
/// reports show them: the rounds of the work on the model whose cost the program reported, and the pings that read the
/// sessions of its lines on the model, each try's model known by the name `model_of` gives it of its program's, and
/// only of the program's own tries. None where they do not tell both prices: where fewer than two of them report a
/// cost, where they all mix their tokens in one measure, or where a price comes out at nothing or below.
pub fn learned(
    flow: &Compiled,
    work: &Work,
    program: &str,
    model: &str,
    model_of: ModelOf<'_>,
    shape: &Shape,
) -> Option<Prices> {
    learned_by(&line_of_flow(flow), work, program, model, model_of, shape)
}

/// [`learned`], with the line of a cell as `line_of` tells it, so that a work is read by the version of the flow it is
/// on whichever is installed: an outline of that version tells it where the compiled flow of it is not held.
pub fn learned_by(
    line_of: &dyn Fn(&CellId) -> Option<String>,
    work: &Work,
    program: &str,
    model: &str,
    model_of: ModelOf<'_>,
    shape: &Shape,
) -> Option<Prices> {
    let of_it = |on: &work::RanOn| on.program == program && model_of(&on.program, &on.model) == model;
    let mut reports = Reports::default();
    for (&(run, round), spent) in &work.spent {
        let told = work::measured::of_round(&work.measured, run, round).is_some_and(|m| !m.priced);
        if told && on_of(work, run, round).is_some_and(of_it) {
            reports.add(spent, shape);
        }
    }
    for ping in work.pinged.iter().filter(|p| p.failed.is_none()) {
        let on_line = |run: RunId, _: usize| {
            let started = work.records.started.iter().find(|s| s.run == run);
            started.and_then(|s| line_of(&s.cell)).as_deref() == Some(ping.line.as_str())
        };
        let began = work::sessions::began_on(work, &ping.line, on_line, ping.session);
        if began.is_some_and(of_it) {
            reports.add(&ping.spent, shape);
        }
    }
    reports.prices()
}

/// What the reports of a work's rounds and pings tell of each model's prices, as [`learned_by`] reads them, caught up as
/// the work grows ([`Learned::catch_up`]): each round's report once, as it comes back, and each ping's once, as it is
/// recorded, so that a step reads only what was added since. A round's model and measures, and what a ping's session was
/// begun on, are read where the work's tally keeps them.
#[derive(Clone, Debug, Default)]
pub struct Learned {
    /// The key of the last round read, in the order the rounds came back with what they took ([`work::Keyed`]); none
    /// where none was read.
    rounds: Option<(RunId, usize)>,
    /// How many pings were read.
    pings: usize,
    /// The reports of each model.
    reports: BTreeMap<Priced, Reports>,
}

impl Learned {
    /// Reads the reports the work added since it was last caught up, each in the shape of the service of the program
    /// it ran with as `shape_of` gives it, one of a program it gives none for read as no report, each round's model by
    /// the name `model_of` gives, as the work's tally, caught up with it first, keeps them; reads them all anew where
    /// the last round read is no longer the work's.
    pub fn catch_up(
        &mut self,
        work: &Work,
        tally: &Tally,
        model_of: ModelOf<'_>,
        shape_of: &dyn Fn(&str) -> Option<Shape>,
    ) {
        let rounds: Vec<(&(RunId, usize), &Spent)> = match self.rounds {
            None => work.spent.in_order().collect(),
            Some(last) => match work.spent.after(&last) {
                Some(after) => after.collect(),
                None => {
                    *self = Learned::default();
                    work.spent.in_order().collect()
                }
            },
        };
        for (&(run, round), spent) in rounds {
            self.rounds = Some((run, round));
            // A round whose cost its program did not report is no report.
            if !(tally.measures(work, run, round)).is_some_and(|m| !m.priced) {
                continue;
            }
            if let Some(ran) = tally.last_try(work, run, round)
                && let Some(shape) = shape_of(&ran.on.program)
            {
                let priced = (ran.on.program.clone(), model_of(&ran.on.program, &ran.on.model));
                self.reports.entry(priced).or_default().add(spent, &shape);
            }
        }
        for ping in work.pinged.after(self.pings) {
            self.pings += 1;
            if ping.failed.is_some() {
                continue;
            }
            if let Some(on) = tally.began_on(work, &ping.line, ping.session)
                && let Some(shape) = shape_of(&on.program)
            {
                let priced = (on.program.clone(), model_of(&on.program, &on.model));
                self.reports.entry(priced).or_default().add(&ping.spent, &shape);
            }
        }
    }

    /// The prices of the model `model` of the program `program`, as the reports read tell them ([`learned_by`]).
    pub fn prices(&self, program: &str, model: &str) -> Option<Prices> {
        self.reports.get(&(program.to_string(), model.to_string()))?.prices()
    }
}

/// The line of a cell of the compiled flow.
fn line_of_flow(flow: &Compiled) -> impl Fn(&CellId) -> Option<String> + '_ {
    |cell| (flow.cells.iter()).find(|c| c.id == *cell).and_then(|c| c.line.clone())
}

/// What the tokens of each model the work's rounds ran on cost, as the work's own reports show them ([`learned`]), by
/// the program and the name of the model `model_of` gives; a model they do not tell is not there.
pub fn learned_all(flow: &Compiled, work: &Work, model_of: ModelOf<'_>, shape: &Shape) -> BTreeMap<Priced, Prices> {
    learned_all_by(&line_of_flow(flow), work, model_of, shape)
}

/// [`learned_all`], with the line of a cell as `line_of` tells it ([`learned_by`]).
pub fn learned_all_by(
    line_of: &dyn Fn(&CellId) -> Option<String>,
    work: &Work,
    model_of: ModelOf<'_>,
    shape: &Shape,
) -> BTreeMap<Priced, Prices> {
    let models: BTreeSet<Priced> = (work.ran.iter())
        .map(|ran| (ran.on.program.clone(), model_of(&ran.on.program, &ran.on.model)))
        .collect();
    (models.into_iter())
        .filter_map(|(program, model)| {
            let prices = learned_by(line_of, work, &program, &model, model_of, shape)?;
            Some(((program, model), prices))
        })
        .collect()
}

/// What the round of this number of the run ran on: its last try's.
fn on_of(work: &Work, run: RunId, round: usize) -> Option<&work::RanOn> {
    (work.ran.iter().rev())
        .find(|ran| ran.run == run && ran.round == round)
        .map(|ran| &ran.on)
}

/// Reports of what calls cost, by which the prices that fit them best are worked out: each report is its tokens sent
/// fresh, written and come back, at what each costs as a number of tokens sent fresh, `a`, and its tokens read from the
/// cache, `b`, both over its cost, so that every report weighs alike, small or large; these are the sums the least
/// squares of `input × a + read × b − 1` are found from.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Reports {
    aa: f64,
    ab: f64,
    bb: f64,
    a: f64,
    b: f64,
}

impl Reports {
    /// Adds what a round or a ping took, in the service's shape. One that cost nothing reports no price, one whose cost
    /// was not all known reports a part of it, and one kept before what was written to the cache was kept apart cannot
    /// be split: each of them is left out; and so is every report, where the shape does not say what a token that
    /// comes back costs, since its cost cannot then be split into the two prices.
    fn add(&mut self, spent: &Spent, shape: &Shape) {
        self.add_took(&spent.took, shape);
    }

    fn add_took(&mut self, took: &Took, shape: &Shape) {
        let (Some(written), Some(output)) = (took.cache_written_tokens, shape.output) else {
            return;
        };
        if took.usd_micros == 0 || took.unpriced || took.uncounted {
            return;
        }
        let cost = took.usd_micros as f64;
        let sent = took.uncached_tokens.saturating_sub(written) as f64;
        let a = (sent + shape.written * written as f64 + output * took.output_tokens as f64) / cost;
        let b = took.cached_tokens as f64 / cost;
        self.aa += a * a;
        self.ab += a * b;
        self.bb += b * b;
        self.a += a;
        self.b += b;
    }

    /// The two prices that fit the reports best: none where they cannot tell them apart, too few, or all mixing their
    /// tokens in one measure, or where a price comes out at nothing or below.
    fn prices(&self) -> Option<Prices> {
        let d = self.aa * self.bb - self.ab * self.ab;
        if d <= 1e-9 * self.aa * self.bb {
            return None;
        }
        let input = (self.a * self.bb - self.b * self.ab) / d;
        let read = (self.aa * self.b - self.ab * self.a) / d;
        (input.is_finite() && read.is_finite() && input > 0.0 && read > 0.0).then_some(Prices {
            input,
            read,
            output: None,
        })
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use work::Took;

    use super::*;

    /// A service's shape: a write to the cache at twice a token sent fresh, a token that comes back at five times, and
    /// a read at a tenth at the dearest.
    const SHAPE: Shape = Shape {
        written: 2.0,
        output: Some(5.0),
        read_most: 0.1,
    };

    #[test]
    fn a_fork_pricing_one_model_reads_a_bounded_part_of_its_reports() {
        let mut fork = ForkPrices::default();
        let add_reports = |fork: &mut ForkPrices, pairs| {
            for _ in 0..pairs {
                fork.report("model".to_string(), &spent(p(4.0, 1.0), 16, 0, 0, 0).took);
                fork.report("model".to_string(), &spent(p(4.0, 1.0), 0, 0, 16, 0).took);
            }
        };
        let read = |fork: &ForkPrices| {
            let before = decide::entries_read();
            let prices = fork.learned_for("program", ["model"], &SHAPE);
            let reads = decide::entries_read() - before;
            assert_eq!(prices[&("program".to_string(), "model".to_string())], p(4.0, 1.0));
            reads
        };

        add_reports(&mut fork, 4);
        let short = read(&fork);
        add_reports(&mut fork, 60);
        let long = read(&fork);
        // A lookup may probe an index. It must not read each historical report of the model.
        assert!(long <= short + 6, "pricing grew from {short} reads to {long}");

        let held = fork.clone();
        let report = spent(p(2.0, 1.0), 16, 0, 0, 0).took;
        let before = decide::entries_read();
        fork.report("model".to_string(), &report);
        assert_eq!(decide::entries_read() - before, 1, "one update reads one summary");
        let mut pending = ModelReports::default();
        for _ in 0..128 {
            pending.add(&report);
        }
        let before = decide::entries_read();
        fork.merge("model".to_string(), pending);
        assert_eq!(
            decide::entries_read() - before,
            1,
            "a deferred subtotal also reads one summary"
        );
        assert_eq!(
            read(&held),
            long,
            "updates leave the earlier view available at the same cost"
        );
    }

    /// Inputs and charges from research/fork-price-sums.md, in the original report order.
    pub(crate) fn fork_rounding_cases() -> [([Took; 3], Option<u64>, Option<u64>); 7] {
        [
            ([(1000, 0, 2500), (22, 10, 58), (40, 10, 103)], Some(3), Some(3)),
            ([(1000, 0, 2500), (4, 10, 13), (14, 10, 38)], Some(2), Some(3)),
            ([(1000, 0, 2500), (6, 10, 18), (46, 10, 118)], Some(3), Some(2)),
            ([(1, 2, 3), (1, 1, 3), (4, 2, 12)], Some(3), None),
            ([(1, 3, 3), (4, 1, 12), (8, 2, 24)], None, Some(3)),
            (
                [
                    (2176307, 5077853, 7254160),
                    (2176189, 5077971, 7254160),
                    (2176248, 5077912, 7254160),
                ],
                Some(1),
                None,
            ),
            (
                [
                    (2868977, 25819793, 28688770),
                    (2868777, 25819993, 28688770),
                    (2868877, 25819893, 28688770),
                ],
                None,
                Some(1),
            ),
        ]
        .map(|(rows, previous, compensated)| {
            let reports = rows.map(|(uncached_tokens, cached_tokens, usd_micros)| Took {
                uncached_tokens,
                cached_tokens,
                usd_micros,
                cache_written_tokens: Some(0),
                ..Took::NOTHING
            });
            (reports, previous, compensated)
        })
    }

    #[test]
    fn a_forks_round_reports_keep_the_price_at_a_charge_rounding_boundary() {
        let charge = |prices: Option<Prices>| prices.map(|p| p.input.round() as u64);
        for (rows, previous, compensated) in fork_rounding_cases() {
            let [a, b, c] = rows;
            let mut legacy = Reports::default();
            for row in [a, b, c] {
                legacy.add_took(&row, &SHAPE);
            }
            assert_eq!(charge(legacy.prices()), previous, "original order for {rows:?}");

            let price =
                |fork: &ForkPrices| charge(fork.learned_for("program", ["model"], &SHAPE).values().next().copied());
            let mut fork = ForkPrices::default();
            for row in [a, c, b] {
                fork.report("model".to_string(), &row);
            }
            assert_eq!(price(&fork), compensated, "record order for {rows:?}");

            let mut fork = ForkPrices::default();
            fork.report("model".to_string(), &a);
            let mut pending = ModelReports::default();
            for row in [c, b] {
                pending.add(&row);
            }
            fork.merge("model".to_string(), pending);
            assert_eq!(price(&fork), compensated, "deferred association for {rows:?}");
        }
    }

    #[test]
    fn fork_price_summaries_apply_the_programs_token_multipliers() {
        let shape = Shape {
            written: 3.0,
            output: Some(7.0),
            ..SHAPE
        };
        let mut fork = ForkPrices::default();
        // At input 4 and read 1, 8 fresh + 4 written + 2 output + 24 read costs 160.
        for (uncached_tokens, written, output_tokens, cached_tokens, usd_micros) in
            [(12, 4, 2, 24, 160), (8, 0, 0, 32, 64)]
        {
            fork.report(
                "model".to_string(),
                &Took {
                    uncached_tokens,
                    cache_written_tokens: Some(written),
                    output_tokens,
                    cached_tokens,
                    usd_micros,
                    ..Took::NOTHING
                },
            );
        }
        let rates = fork.learned_for("program", ["model"], &shape);
        let rates = rates.values().next().expect("two independent reports");
        assert!((rates.input - 4.0).abs() < 1e-12);
        assert!((rates.read - 1.0).abs() < 1e-12);
        let unknown = Shape { output: None, ..shape };
        assert!(fork.learned_for("program", ["model"], &unknown).is_empty());
    }

    /// What these prices of a token sent fresh and one read from the cache are, a token that comes back following.
    const fn p(input: f64, read: f64) -> Prices {
        Prices {
            input,
            read,
            output: None,
        }
    }

    /// What a call of these tokens took at these prices: its cost in millionths of a dollar, and its tokens sent fresh,
    /// written to the cache, read from it and come back.
    fn spent(p: Prices, fresh: u64, written: u64, read: u64, output: u64) -> Spent {
        let usd =
            p.input * (fresh as f64 + SHAPE.written * written as f64 + 5.0 * output as f64) + p.read * read as f64;
        Spent {
            took: Took {
                usd_micros: usd.round() as u64,
                uncached_tokens: fresh + written,
                cache_written_tokens: Some(written),
                cached_tokens: read,
                output_tokens: output,
                ..Took::NOTHING
            },
            ..Spent::NOTHING
        }
    }

    impl Reports {
        /// Adds what a call took in the tests' shape.
        fn add_in(&mut self, spent: &Spent) {
            self.add(spent, &SHAPE);
        }
    }

    /// Two pings, almost all reading, and a round that also wrote and answered.
    fn reports(p: Prices) -> Reports {
        let mut reports = Reports::default();
        reports.add_in(&spent(p, 10, 60, 400_000, 20));
        reports.add_in(&spent(p, 0, 40, 420_000, 12));
        reports.add_in(&spent(p, 5_000, 50_000, 3_000_000, 20_000));
        reports
    }

    // Of a model whose prices the code has never been told, the reports of a few calls tell both prices, and a ping on
    // it is worth as many times as they make it worth; the same reports of a dearer read are worth fewer. Fails where
    // the prices come from a model's name.
    #[test]
    fn a_few_reports_tell_a_models_prices_and_the_pings_a_wait_is_worth() {
        for (prices, worth) in [
            (p(8.0, 0.2), 79),
            (p(4.0, 0.2), 39),
            (p(0.1, 0.01), 19),
            (p(3.0, 0.3), 19),
        ] {
            let learned = reports(prices).prices().expect("three reports tell two prices");
            assert!(
                (learned.input - prices.input).abs() < prices.input * 1e-9,
                "{learned:?}"
            );
            assert!((learned.read - prices.read).abs() < prices.read * 1e-9, "{learned:?}");
            assert_eq!(learned.pings_worth(&SHAPE), worth, "{prices:?}");
        }
        // Two rounds alone tell them too, where they mix their tokens in different measure.
        let p = p(8.0, 0.2);
        let mut rounds = Reports::default();
        rounds.add_in(&spent(p, 5_000, 50_000, 3_000_000, 20_000));
        rounds.add_in(&spent(p, 20_000, 300_000, 100_000, 5_000));
        assert_eq!(rounds.prices().map(|p| p.pings_worth(&SHAPE)), Some(79));
    }

    // Nothing to tell the prices by gives none, never a price of nothing: no report, one report, one report twice, a
    // report of nothing spent beside one other, a report whose cost was not all known, and one kept before what it
    // wrote was kept apart.
    #[test]
    fn reports_that_cannot_tell_the_prices_give_none() {
        let p = p(8.0, 0.2);
        let round = spent(p, 5_000, 50_000, 3_000_000, 20_000);
        let of = |spents: &[Spent]| {
            let mut reports = Reports::default();
            for spent in spents {
                reports.add_in(spent);
            }
            reports.prices()
        };
        assert_eq!(of(&[]), None, "no report");
        assert_eq!(of(&[round]), None, "one report");
        assert_eq!(of(&[round, round]), None, "one report twice");
        let nothing = Spent {
            took: Took {
                usd_micros: 0,
                ..spent(p, 3, 60, 400_000, 25).took
            },
            ..spent(p, 3, 60, 400_000, 25)
        };
        assert_eq!(of(&[nothing, round]), None, "a ping the program said cost nothing");
        let unpriced = Spent {
            took: Took {
                unpriced: true,
                ..spent(p, 3, 60, 400_000, 25).took
            },
            ..spent(p, 3, 60, 400_000, 25)
        };
        assert_eq!(of(&[unpriced, round]), None, "a ping whose cost was not all known");
        let uncounted = Spent {
            took: Took {
                uncounted: true,
                ..spent(p, 3, 60, 400_000, 25).took
            },
            ..spent(p, 3, 60, 400_000, 25)
        };
        assert_eq!(of(&[uncounted, round]), None, "a ping whose tokens were not all known");
        let old = Spent {
            took: Took {
                cache_written_tokens: None,
                ..spent(p, 3, 60, 400_000, 25).took
            },
            ..spent(p, 3, 60, 400_000, 25)
        };
        assert_eq!(
            of(&[old, round]),
            None,
            "what was written cannot be told from what was sent"
        );
    }

    // Where nothing tells the prices, a wait is worth as many pings as at the dearest read any model of the service
    // has, here a tenth of a token sent fresh, so that no ping is sent that is not worth it whatever the model; never
    // none.
    #[test]
    fn a_wait_whose_prices_are_not_known_is_worth_the_pings_of_the_dearest_read() {
        assert_eq!(SHAPE.unmeasured_pings(), 19);
        let dearer = Shape {
            read_most: 0.25,
            ..SHAPE
        };
        assert_eq!(dearer.unmeasured_pings(), 7);
    }
}

#[cfg(test)]
mod estimate_tests {
    use super::*;

    // The lowest a fork may cost reads the session once for each message; the highest writes it anew first.
    #[test]
    fn a_forks_estimate_reads_the_session_for_each_message_at_the_least_and_writes_it_first_at_the_most() {
        let prices = Prices {
            input: 4.0,
            read: 0.4,
            output: None,
        };
        let shape = Shape {
            written: 1.25,
            output: None,
            read_most: 0.1,
        };
        assert_eq!(fork_estimate(prices, &shape, 1_000, 2), (800, 5_400));
        assert_eq!(fork_estimate(prices, &shape, 1_000, 1), (400, 5_000));
    }
}
