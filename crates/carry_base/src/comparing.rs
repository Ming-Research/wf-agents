//! What a measurement's rows are judged by: for each piece, metric and side, the ratios of the side's value over the
//! reference's, round by round, and the distribution-free interval of at least 95 in a hundred for their median; when
//! each piece is told apart or known to its resolution; which rounds and pieces the next slice runs; and where the
//! measurement stops for its time. It takes numbers and gives numbers: no clock, no host and no words, which the
//! carrier that runs the measurement puts on what it gives.
//!
//! The rule is the one `research/measurement-rounds-by-data.md` took, whose script is a second implementation of the
//! looks, the twin's rule and the estimate: its output, `crates/carry/tests/fixtures/comparing/vectors.csv`, is what
//! the tests hold this one to.
//!
//! - A comparison is one piece, one metric and one side that is neither the reference nor the twin. The twin's ratios
//!   of the same piece and metric are its control: the twin is a second copy of the reference, so its interval should
//!   hold 1.
//! - A metric with a resolution decides: its comparisons end, and a piece is measured while one of them goes on. A
//!   metric with none is reported: its interval is of every round its piece ran, and it keeps no piece measured.
//! - A twin whose interval holds no 1 shows a bias: the distance from 1 of its interval's farther end is the margin
//!   every comparison of its piece and metric must clear at that look. Where that interval also reaches beyond `1 - r`
//!   to `1 + r`, the bias is more than the measurement is asked to tell, and there is no verdict.
//! - A look comes after 6, 12, 24, 48, ... rounds: the first takes 6 rounds, the fewest an interval at 95 in a hundred
//!   needs, and each later one as many rounds as all before it. A slice is one run: it runs all the rounds its look
//!   still owes, or at most `slice_rounds` of them where the declaration says, so that a look takes several slices. A
//!   look is judged once its slices have run all its rounds, never on a part of them. Looking after every 6 rounds would
//!   stop 13.8 comparisons in a hundred with no change as changed where the noise is large, over the 10 the research
//!   allowed, and the doubling looks 9.8 (its question 2).
//! - At a look, for each deciding comparison that goes on, with `b` the margin of its twin, 0 where the twin holds 1:
//!   where the twin gives no verdict there is none, and where it gave none at the look before either the comparison ends
//!   `Biased`; where the interval lies wholly above `1 + b` or below `1 - b` it ends `Higher` or `Lower`; where it lies
//!   within `1 - r + b` to `1 + r - b` it ends `Within`; otherwise it goes on. Ending a comparison at the first look its twin holds no 1 would end 3.0 to 12.3 in a hundred with no conclusion
//!   by chance alone (question 2). Each comparison is judged at 95 in a hundred: one level for all of a run's 72
//!   comparisons would take 2.04 times the rounds (question 3), so the result says instead how many ended as changed
//!   and how many chance gives.
//! - The time: the pieces still measured are taken by the rounds they need, the largest estimate of their deciding
//!   comparisons that go on, the fewest first. Each is judged by the last look the time left allows it together with
//!   the pieces before it that go on: it ends `Beyond` where 0.4 of its need is over that look, `Unresolved` where no
//!   slice of them fits, and goes on otherwise; the pieces that go on are the next look. A look costs the part of its
//!   slices that is not rounds, such as their preparation, once for each slice. Within a look, the first included, where
//!   the slices it still owes, costed by those it has run, would not end in the time left, no further slice is asked
//!   for, and what goes on ends `Unresolved` on the last look. So no piece ends that would
//!   run beside the pieces that go on: ending the pieces that need the most first, or the pieces left in a step of
//!   their own where their slice does not fit, ended pieces for the time of a piece that ended (the note's last
//!   section). The estimate is rough: the rounds a comparison really needed were under half of it for up to 12.7 in a
//!   hundred of the simulated comparisons, and 0.4 is the least 5th value in a hundred of what they needed over it
//!   (question 4).

use std::collections::{BTreeMap, BTreeSet};

/// How many rounds the first look takes: the fewest of which an interval at 95 in a hundred is had.
pub const FIRST: u32 = 6;

/// What part of its estimate a piece must need beyond what the time left allows for it to end before that time: the
/// least 5th value in a hundred of the rounds the research's simulated comparisons needed over the rounds estimated
/// (`research/measurement-rounds-by-data.md`, question 4).
pub const EARLY: f64 = 0.4;

/// The most rounds an estimate counts to: an estimate that reaches no count under it is this many. Past it, 0.4 of the
/// estimate is 2,400 rounds, more than any measurement in an hour of rounds that take a second.
pub const CAP: u32 = 6000;

/// The chance that a comparison with no change ends as changed at the first look: the six ratios all on one side of 1,
/// two tails of 1/64.
pub const CHANCE: f64 = 2.0 / 64.0;

/// One row of a measurement's file: one side's run of one piece in one round, how long it took by the clock and the
/// value of each metric, in the order of [`Declared::metrics`].
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub side: String,
    pub round: u32,
    pub piece: String,
    /// The seconds the run took by the clock.
    pub took: f64,
    pub values: Vec<f64>,
}

/// A metric of a measurement: its name, and the part of the reference's value its comparisons tell, above 0 and under
/// 1; none for a metric that is reported and decides nothing.
#[derive(Clone, Debug, PartialEq)]
pub struct Metric {
    pub name: String,
    pub resolution: Option<f64>,
}

/// What the rule reads of a measurement's declaration: the reference side, the twin, the other sides in their order,
/// and the metrics in the order of each row's values, each with the resolution in force for the request.
#[derive(Clone, Debug, PartialEq)]
pub struct Declared {
    pub reference: String,
    pub twin: String,
    pub others: Vec<String>,
    pub metrics: Vec<Metric>,
    /// The most rounds one slice runs, at least 1; none lets a slice run all the rounds of its look.
    pub slice_rounds: Option<u32>,
}

/// What a slice's run gave: its rows, and how long its run took, in seconds.
#[derive(Clone, Debug, PartialEq)]
pub struct Slice {
    pub rows: Vec<Row>,
    pub seconds: f64,
}

/// What a comparison came to, or the twin's line beside it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    /// Its interval lies wholly above 1.
    Higher,
    /// Its interval lies wholly below 1.
    Lower,
    /// Its interval lies within the resolution of 1.
    Within,
    /// Its twin's interval held no 1 at two looks running: the measurement shows a difference where there is none.
    Biased,
    /// It ended for time: 0.4 of its piece's estimate is more rounds than the last look the time left allows.
    Beyond,
    /// It ended for time: no slice of its piece, with the pieces before it that go on, would end in the time left.
    Unresolved,
    /// It goes on.
    Going,
    /// Its metric decides nothing: it has an interval, and no verdict.
    Reported,
    /// The twin's line: whether its interval held 1 at its piece's last look; none where it has no interval.
    Twin(Option<bool>),
}

/// What the estimate of a comparison that has not ended says: the rounds it needs, and the seconds the rounds still to
/// run would take at its piece's time a round.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Estimate {
    pub rounds: u32,
    pub seconds: f64,
}

/// One comparison, or one twin's line, as it stands: the rounds it was judged on, the medians of the reference's
/// values and the side's over those rounds, the interval of its ratios, how many of those rounds gave no ratio (the
/// reference's value not above zero), what it came to, and its estimate where it has not ended or ended for time.
#[derive(Clone, Debug, PartialEq)]
pub struct Comparison {
    pub piece: String,
    pub metric: String,
    pub side: String,
    pub rounds: u32,
    pub medians: (f64, f64),
    pub interval: Option<(f64, f64)>,
    pub unratioed: u32,
    pub state: State,
    pub estimate: Option<Estimate>,
}

/// The next slice: its first round, how many rounds it runs, the pieces it measures, and the seconds it is expected to
/// take.
#[derive(Clone, Debug, PartialEq)]
pub struct Next {
    pub first: u32,
    pub rounds: u32,
    pub pieces: Vec<String>,
    pub seconds: f64,
}

/// What the slices run so far come to: every comparison, each followed by the twin's line of its piece and metric; the
/// rounds of the last look and the rounds that ran, more where a look is not complete; the next slice, none where every
/// piece has ended or the time ran out; whether the time ran out, so that no slice runs on and the last look, or the
/// look under way, ended a piece `Unresolved`, as what it still needs does not fit in the time left (a piece ended
/// `Unresolved` at an earlier look does not count: the pieces that went on then ended by their own end); and how many
/// deciding comparisons there are, with how many of them chance alone ends as changed at the first look.
#[derive(Clone, Debug, PartialEq)]
pub struct Judged {
    pub comparisons: Vec<Comparison>,
    pub rounds: u32,
    pub ran: u32,
    pub next: Option<Next>,
    pub time_ran_out: bool,
    pub deciding: usize,
    pub chance: f64,
}

impl Judged {
    /// How many deciding comparisons of the sides other than the twin ended higher or lower.
    pub fn changed(&self) -> usize {
        (self.comparisons.iter())
            .filter(|c| matches!(c.state, State::Higher | State::Lower))
            .count()
    }

    /// How many of the twin's lines of a deciding metric held no 1 at their piece's last look.
    pub fn twins_off(&self, declared: &Declared) -> usize {
        (self.comparisons.iter())
            .filter(|c| c.state == State::Twin(Some(false)))
            .filter(|c| (declared.metrics.iter()).any(|m| m.name == c.metric && m.resolution.is_some()))
            .count()
    }
}

/// The rank `k` of the interval of `n` values: the largest for which twice the chance that a binomial of `n` trials at
/// one half falls below `k` is at most 5 in a hundred; none where no rank is, as for fewer than 6 values. Worked out in
/// whole numbers to 120 values, where `2^n` fits in 128 bits, and in floating point above.
pub fn rank(n: u32) -> Option<u32> {
    let mut k = 0;
    if n <= 120 {
        // 2 * tail / 2^n <= 1/20 is 40 * tail <= 2^n.
        let whole = 1u128 << n;
        let (mut tail, mut term) = (0u128, 1u128);
        while 40 * (tail + term) <= whole {
            tail += term;
            // C(n, k + 1) = C(n, k) * (n - k) / (k + 1), exact at each step.
            term = term * u128::from(n - k) / u128::from(k + 1);
            k += 1;
        }
    } else {
        let (mut tail, mut log_term) = (0.0f64, -f64::from(n) * std::f64::consts::LN_2);
        while 2.0 * (tail + log_term.exp()) <= 0.05 {
            tail += log_term.exp();
            log_term += f64::from(n - k).ln() - f64::from(k + 1).ln();
            k += 1;
        }
    }
    (k > 0).then_some(k)
}

/// The interval of the values, given in order: the order statistics of rank `k` and `n + 1 - k`; none for too few.
pub fn interval(ordered: &[f64]) -> Option<(f64, f64)> {
    // default: more values than a u32 counts are more than any measurement runs, and are given no interval.
    let n = u32::try_from(ordered.len()).ok().filter(|n| *n > 0)?;
    let k = rank(n)? as usize;
    Some((ordered[k - 1], ordered[ordered.len() - k]))
}

/// The median of the values, the mean of the two in the middle of an even count; none of no value.
pub fn median(values: &[f64]) -> Option<f64> {
    let mut ordered = values.to_vec();
    ordered.sort_by(f64::total_cmp);
    let n = ordered.len();
    match n {
        0 => None,
        _ if n % 2 == 1 => Some(ordered[n / 2]),
        _ => Some((ordered[n / 2 - 1] + ordered[n / 2]) / 2.0),
    }
}

/// The coefficients of AS 241 (PPND16), each polynomial's from its highest power down: the numerator and the
/// denominator near the middle (`|p - 1/2| <= 0.425`), between it and the tails' far end, and in the far tails. Each is
/// the shortest decimal that reads back as the same number as the twenty digits the algorithm gives.
const MIDDLE: [[f64; 8]; 2] = [
    [
        2509.0809287301227,
        33430.57558358813,
        67265.7709270087,
        45921.95393154987,
        13731.69376550946,
        1971.5909503065513,
        133.14166789178438,
        3.3871328727963665,
    ],
    [
        5226.495278852854,
        28729.085735721943,
        39307.89580009271,
        21213.794301586597,
        5394.196021424751,
        687.1870074920579,
        42.31333070160091,
        1.0,
    ],
];
const NEAR: [[f64; 8]; 2] = [
    [
        0.0007745450142783414,
        0.022723844989269184,
        0.2417807251774506,
        1.2704582524523684,
        3.6478483247632045,
        5.769497221460691,
        4.630337846156546,
        1.4234371107496835,
    ],
    [
        1.0507500716444169e-9,
        0.0005475938084995345,
        0.015198666563616457,
        0.14810397642748008,
        0.6897673349851,
        1.6763848301838038,
        2.053191626637759,
        1.0,
    ],
];
const FAR: [[f64; 8]; 2] = [
    [
        2.0103343992922881e-7,
        2.7115555687434876e-5,
        0.0012426609473880784,
        0.026532189526576124,
        0.29656057182850487,
        1.7848265399172913,
        5.463784911164114,
        6.657904643501103,
    ],
    [
        2.0442631033899397e-15,
        1.421511758316446e-7,
        1.8463183175100548e-5,
        0.0007868691311456133,
        0.014875361290850615,
        0.1369298809227358,
        0.599832206555888,
        1.0,
    ],
];

/// The polynomial of these coefficients at `x`, by Horner's rule, each product and sum rounded on its own.
fn horner(coefficients: &[f64; 8], x: f64) -> f64 {
    (coefficients[1..].iter()).fold(coefficients[0], |sum, c| sum * x + c)
}

/// The quantile of the standard normal distribution at `p`, for `p` above 0 and under 1: algorithm AS 241 (PPND16) of
/// M. J. Wichura, "The Percentage Points of the Normal Distribution", Applied Statistics 37 (1988), good to about 1 in
/// 10^16, as Python's `statistics.NormalDist.inv_cdf` computes it and the research's script writes it.
pub fn quantile(p: f64) -> f64 {
    let q = p - 0.5;
    if q.abs() <= 0.425 {
        let r = 0.180625 - q * q;
        return horner(&MIDDLE[0], r) * q / horner(&MIDDLE[1], r);
    }
    let r = if q <= 0.0 { p } else { 1.0 - p };
    let r = (-r.ln()).sqrt();
    let x = if r <= 5.0 {
        let r = r - 1.6;
        horner(&NEAR[0], r) / horner(&NEAR[1], r)
    } else {
        let r = r - 5.0;
        horner(&FAR[0], r) / horner(&FAR[1], r)
    };
    if q < 0.0 { -x } else { x }
}

/// The rounds a comparison needs, estimated from the logarithms of its ratios, in order (at least 6): their spread,
/// 1.4826 times their median distance from their median, gives the half-width of the interval of `N` rounds as the
/// spread times the normal quantile of the rank's place; the estimate is the first of `n`, `n + 6`, `n + 12`, ... whose
/// half-width is at most the target, the larger of the interval's centre's distance from 0 and the resolution's
/// logarithm less that distance; [`CAP`] where none under it is. The research's estimate E2, which its factor 0.4 was
/// measured for. It takes no margin of a twin: one look's twin would end a piece for time.
pub fn estimate(logs: &[f64], resolution: f64) -> u32 {
    let Some((low, high)) = interval(logs) else {
        // default: too few values for an interval give no spread to work from, so the estimate is the most it counts.
        return CAP;
    };
    let Some(middle) = median(logs) else {
        // default: as above, no value gives no spread.
        return CAP;
    };
    let distances: Vec<f64> = logs.iter().map(|value| (value - middle).abs()).collect();
    let Some(distance) = median(&distances) else {
        // default: as above, no value gives no spread.
        return CAP;
    };
    let spread = 1.4826 * distance;
    let centre = ((low + high) / 2.0).abs();
    let target = centre.max((1.0 + resolution).ln() - centre);
    let mut n = logs.len() as u32;
    while n <= CAP {
        if let Some(k) = rank(n) {
            let place = (f64::from(n - k + 1) - 0.375) / (f64::from(n) + 0.25);
            if spread * quantile(place) <= target {
                return n;
            }
        }
        n += FIRST;
    }
    CAP
}

/// The rounds that look `k` (from 0) takes in all, after which it is judged: 6, 12, 24, ...
pub fn look(k: usize) -> u32 {
    FIRST << k.min(20)
}

/// How long the runs of these slices took, and of that, how long their rows did.
fn spent(slices: &[&Slice]) -> (f64, f64) {
    let seconds = slices.iter().map(|slice| slice.seconds).sum();
    let took = slices.iter().flat_map(|slice| &slice.rows).map(|row| row.took).sum();
    (seconds, took)
}

/// The values of one piece: for each side, each round's time and metric values.
type Runs<'a> = BTreeMap<&'a str, BTreeMap<u32, &'a Row>>;

/// One piece's runs and the rounds it ran in every side, in order.
struct Piece<'a> {
    runs: Runs<'a>,
}

impl Piece<'_> {
    /// The rounds to `upto` in which the reference and the side both ran.
    fn rounds(&self, side: &str, reference: &str, upto: u32) -> Vec<u32> {
        let (Some(of), Some(base)) = (self.runs.get(side), self.runs.get(reference)) else {
            // default: a side the piece never ran in has no round to compare, which the reader of the file refuses.
            return Vec::new();
        };
        (of.keys().copied())
            .filter(|round| *round <= upto && base.contains_key(round))
            .collect()
    }

    /// The side's value of the metric in the round, over the reference's: none where the reference's is not above zero.
    fn ratio(&self, side: &str, reference: &str, round: u32, metric: usize) -> Option<f64> {
        let base = self.runs.get(reference)?.get(&round)?.values[metric];
        let of = self.runs.get(side)?.get(&round)?.values[metric];
        if base > 0.0 { Some(of / base) } else { None }
    }

    fn value(&self, side: &str, round: u32, metric: usize) -> Option<f64> {
        Some(self.runs.get(side)?.get(&round)?.values[metric])
    }

    /// The median over its rounds to `upto` of the time a round took, its sides' runs together.
    fn round_time(&self, upto: u32) -> f64 {
        let mut by_round: BTreeMap<u32, f64> = BTreeMap::new();
        for of in self.runs.values() {
            for (round, row) in of.range(..=upto) {
                *by_round.entry(*round).or_default() += row.took;
            }
        }
        let times: Vec<f64> = by_round.into_values().collect();
        // default: a piece with no round has no time a round, which adds nothing to a slice's time.
        median(&times).unwrap_or(0.0)
    }
}

/// What one comparison or twin's line is: its ratios, in order, and what is said of them, over the rounds to `upto`.
fn compared(piece: &Piece<'_>, side: &str, reference: &str, metric: usize, upto: u32) -> (Vec<f64>, Snapshot) {
    let rounds = piece.rounds(side, reference, upto);
    let mut ratios: Vec<f64> = (rounds.iter())
        .filter_map(|round| piece.ratio(side, reference, *round, metric))
        .collect();
    ratios.sort_by(f64::total_cmp);
    let values = |of: &str| -> Vec<f64> {
        (rounds.iter())
            .filter_map(|round| piece.value(of, *round, metric))
            .collect()
    };
    // default: a piece with no round has no median, said as 0 beside its rounds of 0.
    let base = median(&values(reference)).unwrap_or(0.0);
    // default: as above.
    let of = median(&values(side)).unwrap_or(0.0);
    let snapshot = Snapshot {
        rounds: rounds.len() as u32,
        medians: (base, of),
        interval: interval(&ratios),
        unratioed: (rounds.len() - ratios.len()) as u32,
    };
    (ratios, snapshot)
}

/// What is said of a comparison at a look.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Snapshot {
    rounds: u32,
    medians: (f64, f64),
    interval: Option<(f64, f64)>,
    unratioed: u32,
}

/// Where a deciding comparison stands, with what was said of it at the look that last judged it.
struct Standing {
    state: State,
    at: Snapshot,
    logs: Vec<f64>,
}

/// The largest estimate of the rounds the deciding comparisons of the piece that go on need; none where none goes on.
fn largest_estimate<'a>(
    standing: &BTreeMap<(&'a str, usize, &'a str), Standing>,
    piece: &'a str,
    deciding: &[(usize, f64)],
    others: &'a [String],
) -> Option<u32> {
    let mut largest = None;
    for &(metric, resolution) in deciding {
        for side in others {
            if let Some(s) = standing.get(&(piece, metric, side.as_str()))
                && s.state == State::Going
            {
                largest = largest.max(Some(estimate(&s.logs, resolution)));
            }
        }
    }
    largest
}

/// What the slices run so far come to, by the rule this module's opening states, for a measurement whose runs may take
/// `too_long` seconds together. The slices are given in the order they ran, the first holding every piece; a piece's
/// rows in a later look are read only where the look before left it going on. With no slice, the next is the first.
pub fn judge(declared: &Declared, slices: &[Slice], too_long: f64) -> Judged {
    let reference = declared.reference.as_str();
    let twin = declared.twin.as_str();
    let mut pieces: BTreeMap<&str, Piece<'_>> = BTreeMap::new();
    let mut measured: BTreeSet<&str> = BTreeSet::new();
    if let Some(first) = slices.first() {
        measured.extend(first.rows.iter().map(|row| row.piece.as_str()));
    }
    let deciding: Vec<(usize, f64)> = (declared.metrics.iter().enumerate())
        .filter_map(|(at, metric)| metric.resolution.map(|r| (at, r)))
        .collect();
    // Each deciding comparison by its piece, metric and side, and whether the twin of each piece and metric held no 1 at
    // the last look.
    let mut standing: BTreeMap<(&str, usize, &str), Standing> = BTreeMap::new();
    let mut twin_off: BTreeMap<(&str, usize), bool> = BTreeMap::new();
    // The rounds each piece ran to.
    let mut ran_to: BTreeMap<&str, u32> = BTreeMap::new();
    // default: a measurement that declares no bound runs each look in one slice; a bound of 0 is refused as the
    // declaration is read, and counts as 1 here.
    let most = declared.slice_rounds.map_or(u32::MAX, |most| most.max(1));
    let mut next = slices.is_empty().then(|| Next {
        first: 1,
        rounds: FIRST.min(most),
        pieces: Vec::new(),
        seconds: 0.0,
    });
    let mut time_ran_out = false;
    let mut used = 0.0;
    // The look under way, the slices of it that ran, and the last round any slice ran.
    let mut k = 0;
    let mut under_way: Vec<&Slice> = Vec::new();
    let mut ran = 0;
    for slice in slices {
        let upto = look(k);
        used += slice.seconds;
        under_way.push(slice);
        // default: a slice with no row ran no round.
        ran = ran.max(slice.rows.iter().map(|row| row.round).max().unwrap_or(0));
        if ran < upto {
            continue;
        }
        k += 1;
        let (seconds, took) = spent(&under_way);
        // The part of each slice that is not its rounds.
        let fixed = (seconds - took).max(0.0) / under_way.len() as f64;
        for row in under_way.drain(..).flat_map(|slice| &slice.rows) {
            if measured.contains(row.piece.as_str()) && row.round <= upto {
                let piece = pieces
                    .entry(row.piece.as_str())
                    .or_insert_with(|| Piece { runs: BTreeMap::new() });
                (piece.runs.entry(row.side.as_str()).or_default()).insert(row.round, row);
            }
        }
        for name in &measured {
            ran_to.insert(name, upto);
            let Some(piece) = pieces.get(name) else {
                continue;
            };
            for &(metric, resolution) in &deciding {
                let (_, control) = compared(piece, twin, reference, metric, upto);
                // default: a twin with no interval shows no bias.
                let shifted = control.interval.filter(|&(low, high)| low > 1.0 || high < 1.0);
                let off = shifted.is_some_and(|(low, high)| low < 1.0 - resolution || high > 1.0 + resolution);
                let biased = shifted.filter(|_| !off);
                // default: a twin that holds 1 leaves no margin, and one that gives no verdict none to judge by.
                let bias = biased.map_or(0.0, |(low, high)| (low - 1.0).abs().max((high - 1.0).abs()));
                // default: the first look has no look before it.
                let off_before = twin_off.get(&(*name, metric)).copied().unwrap_or(false);
                twin_off.insert((name, metric), off);
                for side in &declared.others {
                    let key = (*name, metric, side.as_str());
                    if standing.get(&key).is_some_and(|s| s.state != State::Going) {
                        continue;
                    }
                    let (ratios, at) = compared(piece, side, reference, metric, upto);
                    let mut logs: Vec<f64> = ratios.iter().map(|ratio| ratio.ln()).collect();
                    logs.sort_by(f64::total_cmp);
                    let state = match at.interval {
                        _ if off && off_before => State::Biased,
                        _ if off => State::Going,
                        Some((low, _)) if low > 1.0 + bias => State::Higher,
                        Some((_, high)) if high < 1.0 - bias => State::Lower,
                        Some((low, high)) if 1.0 - resolution + bias <= low && high <= 1.0 + resolution - bias => {
                            State::Within
                        }
                        _ => State::Going,
                    };
                    standing.insert(key, Standing { state, at, logs });
                }
            }
        }
        // The pieces with a deciding comparison that goes on.
        let going: BTreeSet<&str> = (measured.iter().copied())
            .filter(|name| (standing.iter()).any(|((piece, _, _), s)| piece == name && s.state == State::Going))
            .collect();
        measured = going;
        if measured.is_empty() {
            next = None;
            continue;
        }
        // The time: each slice's part that is not its rounds, and each piece's time a round.
        // default: a piece with no runs kept takes no time a round.
        let round_time = |name: &str| pieces.get(name).map_or(0.0, |piece| piece.round_time(upto));
        let left = too_long - used;
        // The last look the time left allows these pieces: the rounds that the slices of them that fit, one after
        // another, reach.
        let last_look = |measured: &BTreeSet<&str>| -> u32 {
            let per_round: f64 = measured.iter().map(|name| round_time(name)).sum();
            let (mut last, mut spent) = (upto, 0.0);
            while last <= CAP {
                let cost = f64::from(last.div_ceil(most)) * fixed + f64::from(last) * per_round;
                if spent + cost > left {
                    break;
                }
                spent += cost;
                last *= 2;
            }
            last
        };
        // The pieces are taken by the rounds they need, the fewest first, equal ones by name, each with the last look
        // the time left allows it together with the pieces before it that go on: it ends beyond where 0.4 of its need
        // is over that look, unresolved where no slice of them fits, and goes on otherwise. A piece that ends would so
        // not run beside the pieces that go on, which only add to its slices' time.
        let mut order: Vec<(u32, &str)> = (measured.iter().copied())
            .map(|name| {
                // default: a piece with no deciding comparison going on needs no more rounds than it ran.
                let needs = largest_estimate(&standing, name, &deciding, &declared.others).unwrap_or(upto);
                (needs, name)
            })
            .collect();
        order.sort();
        let mut going: BTreeSet<&str> = BTreeSet::new();
        let mut unresolved = false;
        for (needs, name) in order {
            let mut with = going.clone();
            with.insert(name);
            let last = last_look(&with);
            let end = match () {
                () if EARLY * f64::from(needs) > f64::from(last) => State::Beyond,
                () if last == upto => State::Unresolved,
                () => {
                    going.insert(name);
                    continue;
                }
            };
            unresolved |= end == State::Unresolved;
            for ((piece, _, _), s) in standing.iter_mut() {
                if *piece == name && s.state == State::Going {
                    s.state = end;
                }
            }
        }
        measured = going;
        let per_round: f64 = measured.iter().map(|name| round_time(name)).sum();
        let rounds = upto.min(most);
        next = (!measured.is_empty()).then(|| Next {
            first: upto + 1,
            rounds,
            pieces: measured.iter().map(|name| name.to_string()).collect(),
            seconds: fixed + f64::from(rounds) * per_round,
        });
        time_ran_out = next.is_none() && unresolved;
    }
    // A look not complete: the next slice goes on with it, where the slices it still owes, costed by those it has run,
    // end in the time left.
    if !under_way.is_empty() && !measured.is_empty() {
        // default: no look before the first, which starts at round 0.
        let before = k.checked_sub(1).map_or(0, look);
        let owed = look(k) - ran;
        let (seconds, took) = spent(&under_way);
        let fixed = (seconds - took).max(0.0) / under_way.len() as f64;
        // default: slices that ran no round of the look, as none does, would take no time a round.
        let per_round = took / f64::from((ran - before).max(1));
        let cost = f64::from(owed.div_ceil(most)) * fixed + f64::from(owed) * per_round;
        if cost > too_long - used {
            for s in standing.values_mut().filter(|s| s.state == State::Going) {
                s.state = State::Unresolved;
            }
            next = None;
            time_ran_out = true;
        } else {
            let rounds = owed.min(most);
            next = Some(Next {
                first: ran + 1,
                rounds,
                pieces: measured.iter().map(|name| name.to_string()).collect(),
                seconds: fixed + f64::from(rounds) * per_round,
            });
        }
    }
    let mut comparisons = Vec::new();
    for (name, piece) in &pieces {
        // default: every piece kept ran to a look, so 0 is never taken.
        let upto = ran_to.get(name).copied().unwrap_or(0);
        for (metric, of) in declared.metrics.iter().enumerate() {
            for side in &declared.others {
                let comparison = match standing.get(&(*name, metric, side.as_str())) {
                    Some(s) => {
                        let estimate = matches!(s.state, State::Going | State::Beyond | State::Unresolved).then(|| {
                            // default: only a deciding metric is standing, and it has a resolution.
                            let rounds = of.resolution.map_or(CAP, |r| estimate(&s.logs, r));
                            Estimate {
                                rounds,
                                seconds: f64::from(rounds.saturating_sub(upto)) * piece.round_time(upto),
                            }
                        });
                        Comparison {
                            piece: name.to_string(),
                            metric: of.name.clone(),
                            side: side.clone(),
                            rounds: s.at.rounds,
                            medians: s.at.medians,
                            interval: s.at.interval,
                            unratioed: s.at.unratioed,
                            state: s.state,
                            estimate,
                        }
                    }
                    None => {
                        let (_, at) = compared(piece, side, reference, metric, upto);
                        Comparison {
                            piece: name.to_string(),
                            metric: of.name.clone(),
                            side: side.clone(),
                            rounds: at.rounds,
                            medians: at.medians,
                            interval: at.interval,
                            unratioed: at.unratioed,
                            state: State::Reported,
                            estimate: None,
                        }
                    }
                };
                comparisons.push(comparison);
            }
            let (_, at) = compared(piece, twin, reference, metric, upto);
            comparisons.push(Comparison {
                piece: name.to_string(),
                metric: of.name.clone(),
                side: twin.to_string(),
                rounds: at.rounds,
                medians: at.medians,
                interval: at.interval,
                unratioed: at.unratioed,
                state: State::Twin(at.interval.map(|(low, high)| low <= 1.0 && 1.0 <= high)),
                estimate: None,
            });
        }
    }
    let deciding = pieces.len() * deciding.len() * declared.others.len();
    Judged {
        comparisons,
        // default: no look complete is no round judged.
        rounds: ran_to.values().copied().max().unwrap_or(0),
        ran,
        next,
        time_ran_out,
        deciding,
        chance: deciding as f64 * CHANCE,
    }
}

#[cfg(test)]
mod tests;
