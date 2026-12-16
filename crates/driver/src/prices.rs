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

use decide::{CellId, RunId, Seq, SharedMap};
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

/// The reports for one program at the time a fork was asked. Feeding rounds in key order followed by pings gives
/// the same floating point fit, and hence the same charge at a rounding boundary, as the whole-record reader.
#[derive(Clone, Debug, Default)]
pub struct ForkPrices(SharedMap<String, ModelReports>);

#[derive(Clone, Debug, Default)]
struct ModelReports {
    rounds: SharedMap<(RunId, usize), Took>,
    pings: SharedMap<Seq, Took>,
}

impl ForkPrices {
    pub(crate) fn round(&mut self, model: String, round: (RunId, usize), took: Took) {
        self.0.get_or_default(model).rounds.insert(round, took);
    }

    pub(crate) fn ping(&mut self, model: String, at: Seq, took: Took) {
        self.0.get_or_default(model).pings.insert(at, took);
    }

    /// Fits prices from the reports of the program the fork uses, when its program needs prices.
    pub fn learned_for<'a>(
        &self,
        program: &str,
        models: impl IntoIterator<Item = &'a str>,
        shape: &Shape,
    ) -> BTreeMap<Priced, Prices> {
        models
            .into_iter()
            .filter_map(|model| {
                let reports = self.0.get(model)?;
                let mut fit = Reports::default();
                let rounds = reports.rounds.iter().map(|(_, took)| took);
                let pings = reports.pings.iter().map(|(_, took)| took);
                for took in rounds.chain(pings) {
                    decide::count_read(1);
                    fit.add_took(took, shape);
                }
                Some(((program.to_string(), model.to_string()), fit.prices()?))
            })
            .collect()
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
        if took.usd_micros == 0 || took.unpriced {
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
mod tests {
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
    fn a_forks_round_reports_keep_the_price_at_a_charge_rounding_boundary() {
        let reports =
            [(1_000, 0, 2_500), (22, 10, 58), (40, 10, 103)].map(|(uncached_tokens, cached_tokens, usd_micros)| Took {
                uncached_tokens,
                cached_tokens,
                usd_micros,
                cache_written_tokens: Some(0),
                ..Took::NOTHING
            });
        let mut fork = ForkPrices::default();
        let mut arrival_order = Reports::default();
        for index in [0, 2, 1] {
            let took = reports[index];
            fork.round("model".to_string(), (RunId(index as u64 + 1), 1), took);
            arrival_order.add_took(&took, &SHAPE);
        }
        // The cost of one fresh token is the fitted input price rounded to millionths of a dollar.
        let priced = fork.learned_for("program", ["model"], &SHAPE);
        let input = priced[&("program".to_string(), "model".to_string())].input;
        assert_eq!(input.round() as u64, 3);
        assert_eq!(arrival_order.prices().expect("a fit").input.round() as u64, 2);
        let mut delayed = ForkPrices::default();
        delayed.round("model".to_string(), (RunId(1), 1), reports[0]);
        delayed.ping("model".to_string(), Seq(3), reports[2]);
        delayed.ping("model".to_string(), Seq(2), reports[1]);
        assert_eq!(delayed.learned_for("program", ["model"], &SHAPE), priced);

        // Combining separate running totals for rounds and pings also changes the charge for this history.
        let mut rounds = Reports::default();
        rounds.add_took(&reports[0], &SHAPE);
        let mut pings = Reports::default();
        pings.add_took(&reports[1], &SHAPE);
        pings.add_took(&reports[2], &SHAPE);
        let combined = Reports {
            aa: rounds.aa + pings.aa,
            ab: rounds.ab + pings.ab,
            bb: rounds.bb + pings.bb,
            a: rounds.a + pings.a,
            b: rounds.b + pings.b,
        };
        assert_eq!(combined.prices().expect("a fit").input.round() as u64, 2);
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
