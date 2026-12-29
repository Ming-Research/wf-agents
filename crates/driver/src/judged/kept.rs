//! Which ended rounds of agents went past their lines, kept as the works grow, for what the architect is told: each
//! flow's history in order, taken in a changed work at a time, and each ended round judged once, against the values
//! that had ended as it began, as [`super::judged`] judges it. A judgment of an ended round reads only what had ended
//! by then, so it stands. A round of an act of the engine's own is not judged here (decision
//! the-architect-is-told-only-of-agents-rounds-past-their-lines).
//!
//! The lists of a flow hold the values that had ended by one moment, and the rounds to judge are gone through in the
//! order they began, the lists moved from one's beginning to the next's. So each value joins and leaves them once
//! however many rounds are judged together: the first time every round of the flow, later the one that ended, or all
//! the old rounds of a work not judged before.

use std::collections::{BTreeMap, BTreeSet};

use decide::{CellId, RunId, Seq};
use store::WorkNumber;
use work::Time;

use super::{Against, Judging, Kind, Of, Part, What};
use crate::history::Sorted;

/// A list of a flow's history, as [`super::History`] makes them.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
enum List {
    /// How long every agent's round took.
    Time,
    TimeOf(CellId),
    CostOf(CellId, String),
    Cost(String),
}

/// The values a value of the history counts in.
fn counts(kind: &Kind) -> Vec<(List, f64)> {
    match kind {
        Kind::Agent { cell, ms, cost } => {
            let mut counted = Vec::new();
            if let Some(ms) = *ms {
                counted.push((List::Time, ms));
                counted.extend(cell.iter().map(|cell| (List::TimeOf(cell.clone()), ms)));
            }
            if let Some((model, usd)) = cost {
                counted.push((List::Cost(model.clone()), *usd));
                counted.extend(
                    cell.iter()
                        .map(|cell| (List::CostOf(cell.clone(), model.clone()), *usd)),
                );
            }
            counted
        }
        // Only agents' rounds are judged here, and none is judged by a round of an act or by a call.
        Kind::Act(..) | Kind::Tool(..) => Vec::new(),
    }
}

/// Where a value ended: when, in which work, and where in its order.
type Ended = (u64, WorkNumber, Seq);

/// What a value of the history counts in: the place of each list ([`Lists::held`]), with what it counts there.
type Counted = Vec<(usize, f64)>;

/// The most values a stretch of a list holds before it is cut in two ([`Ranked`]): so a value that joins or leaves moves
/// at most 4 KB, and a list of a hundred thousand rounds has only some hundreds of stretches to go over.
const STRETCH: usize = 512;

/// The values of a list, smallest first, in stretches of at most [`STRETCH`]: so a value joins or leaves it, and the
/// value at a place is read, without moving or reading all of them. Unlike [`super::Ordered`] it need not know
/// beforehand which values it may come to hold. No stretch is empty.
#[derive(Default)]
struct Ranked {
    stretches: Vec<Vec<f64>>,
    count: usize,
}

impl Ranked {
    /// The first stretch that ends at the value or past it, where the value is if the list holds it.
    fn stretch_of(&self, value: f64) -> usize {
        (self.stretches).partition_point(|stretch| stretch.last().is_some_and(|last| last.total_cmp(&value).is_lt()))
    }

    fn join(&mut self, value: f64) {
        self.count += 1;
        // A value past every other joins the last stretch.
        let at = self.stretch_of(value).min(self.stretches.len().saturating_sub(1));
        let Some(stretch) = self.stretches.get_mut(at) else {
            self.stretches.push(vec![value]);
            return;
        };
        let place = stretch.partition_point(|v| v.total_cmp(&value).is_lt());
        stretch.insert(place, value);
        if stretch.len() > STRETCH {
            let rest = stretch.split_off(STRETCH / 2);
            self.stretches.insert(at + 1, rest);
        }
    }

    fn leave(&mut self, value: f64) {
        let at = self.stretch_of(value);
        if let Some(stretch) = self.stretches.get_mut(at)
            // default: only values that joined a list leave it, so each is found.
            && let Ok(place) = stretch.binary_search_by(|v| v.total_cmp(&value))
        {
            stretch.remove(place);
            self.count -= 1;
            if stretch.is_empty() {
                self.stretches.remove(at);
            }
        }
    }
}

impl Sorted for Ranked {
    fn count(&self) -> usize {
        self.count
    }

    fn nth(&self, place: usize) -> f64 {
        let mut left = place;
        for stretch in &self.stretches {
            if let Some(value) = stretch.get(left) {
                return *value;
            }
            left -= stretch.len();
        }
        panic!(
            "the list holds {} values and was asked for the one at {place}",
            self.count
        )
    }
}

/// The lists of one flow's history.
#[derive(Default)]
struct Lists {
    /// The place of each list in `held`.
    places: BTreeMap<List, usize>,
    held: Vec<Ranked>,
    /// A list that holds nothing, for a kind of value the history has none of.
    empty: Ranked,
    /// How many times a value of the history joined or left its lists, since last taken.
    moved: usize,
}

impl Lists {
    /// What a value of this kind counts in, each list made where there is none yet.
    fn counted(&mut self, kind: &Kind) -> Counted {
        (counts(kind).into_iter())
            .map(|(list, value)| {
                let place = *self.places.entry(list).or_insert_with(|| {
                    self.held.push(Ranked::default());
                    self.held.len() - 1
                });
                (place, value)
            })
            .collect()
    }

    fn join(&mut self, counted: &[(usize, f64)]) {
        self.moved += 1;
        for &(list, value) in counted {
            self.held[list].join(value);
        }
    }

    fn leave(&mut self, counted: &[(usize, f64)]) {
        self.moved += 1;
        for &(list, value) in counted {
            self.held[list].leave(value);
        }
    }

    fn list(&self, list: &List) -> &Ranked {
        // default: a kind of value the history has none of is an empty list, which gives no line.
        self.places.get(list).map_or(&self.empty, |place| &self.held[*place])
    }
}

/// The moment the lists stand at between judgings: every value had ended before it.
const END: u64 = u64::MAX;

/// One flow's history: its values in the order they ended, and its lists as they stood at a moment.
#[derive(Default)]
struct Flow {
    ended: BTreeMap<Ended, Counted>,
    lists: Lists,
    /// The lists hold the values that ended before this moment, and no other: none of a history not judged by yet.
    stands: u64,
}

impl Flow {
    /// The value ended then joins the history.
    fn put(&mut self, at: Ended, counted: Counted) {
        if at.0 < self.stands {
            self.lists.join(&counted);
        }
        self.ended.insert(at, counted);
    }

    /// The value ended then leaves the history.
    fn take(&mut self, at: Ended) {
        if let Some(counted) = self.ended.remove(&at)
            && at.0 < self.stands
        {
            self.lists.leave(&counted);
        }
    }

    /// Has the lists hold what ended before the moment: each value that ended between where they stood and it joins or
    /// leaves them.
    fn stand_at(&mut self, moment: u64) {
        let first = |moment: u64| (moment, WorkNumber(0), Seq(0));
        let between = first(self.stands.min(moment))..first(self.stands.max(moment));
        for counted in self.ended.range(between).map(|(_, counted)| counted) {
            if moment > self.stands {
                self.lists.join(counted);
            } else {
                self.lists.leave(counted);
            }
        }
        self.stands = moment;
    }
}

/// What has been taken in and judged.
#[derive(Default)]
pub(crate) struct Judgments {
    /// The place in the works' changes up to which they have been taken in.
    pub(crate) seen: u64,
    /// How many values a line is worked out from, as it was when this was made: of the policy, all a judgment reads
    /// beside what the works add.
    pub(crate) samples: usize,
    /// The flows whose works have been taken in: those of the works asked of so far.
    pub(crate) taken: BTreeSet<String>,
    flows: BTreeMap<String, Flow>,
    /// The flow each work's values were put in, and where each ended.
    works: BTreeMap<WorkNumber, (String, Vec<Ended>)>,
    /// How many times a value joined or left the lists of its history, as it was taken in or to judge a round, which
    /// the tests of what judging costs read.
    pub(crate) read: usize,
    /// Each ended round of an agent judged: whether its cost, and whether its time, went past its line.
    done: BTreeMap<(WorkNumber, RunId, usize), (bool, bool)>,
}

impl Judgments {
    /// Judgments with nothing taken in or judged yet, by lines worked out from this many values. The count of values
    /// read goes on, so that what judging anew costs is seen.
    pub(crate) fn anew(&self, samples: usize) -> Judgments {
        Judgments {
            samples,
            read: self.read,
            ..Judgments::default()
        }
    }

    /// Takes in what the work adds, in place of what it added before.
    pub(crate) fn put(&mut self, number: WorkNumber, flow: &str, part: &Part) {
        if let Some((was, ended)) = self.works.remove(&number)
            && let Some(history) = self.flows.get_mut(&was)
        {
            for at in ended {
                history.take(at);
            }
            self.read += std::mem::take(&mut history.lists.moved);
        }
        let history = self.flows.entry(flow.to_string()).or_default();
        let mut ended = Vec::new();
        for value in &part.values {
            let counted = history.lists.counted(&value.kind);
            if counted.is_empty() {
                continue;
            }
            let at = (value.ended, number, value.at);
            history.put(at, counted);
            ended.push(at);
        }
        self.read += std::mem::take(&mut history.lists.moved);
        self.works.insert(number, (flow.to_string(), ended));
    }

    /// Judges the agents' rounds of these works that ended and were not judged yet, those of a flow together.
    pub(crate) fn judge(&mut self, works: &[Of<'_>], now: Time) {
        let least = self.samples;
        let mut asked: BTreeMap<&str, Vec<(WorkNumber, &Judging)>> = BTreeMap::new();
        for of in works {
            let rounds = (of.part.judging.iter()).filter(|one| {
                one.ended.is_some()
                    && matches!(&one.what, What::Round { run, number, act: false, .. }
                        if !self.done.contains_key(&(of.number, *run, *number)))
            });
            (asked.entry(of.flow).or_default()).extend(rounds.map(|one| (of.number, one)));
        }
        for (flow, mut rounds) in asked {
            rounds.sort_by_key(|(_, one)| (one.began, one.work, one.at));
            let history = self.flows.entry(flow.to_string()).or_default();
            for (work, one) in rounds {
                let What::Round {
                    run,
                    number,
                    cell,
                    model,
                    cost,
                    ..
                } = &one.what
                else {
                    continue;
                };
                history.stand_at(one.began);
                // What ended as it began is history too, but of its own work only what did so before it in the work's
                // order.
                let from = (one.began, WorkNumber(0), Seq(0));
                let ties: Vec<Counted> = (history.ended.range(from..))
                    .take_while(|((ended, ..), _)| *ended == one.began)
                    .filter(|((_, work, at), _)| *work != one.work || *at < one.at)
                    .map(|(_, counted)| counted.clone())
                    .collect();
                for counted in &ties {
                    history.lists.join(counted);
                }
                let lists = &history.lists;
                let costs = model.as_ref().map(|model| {
                    let own = lists.list(&List::CostOf(cell.clone(), model.clone()));
                    (own, lists.list(&List::Cost(model.clone())))
                });
                let (own, every) = (lists.list(&List::TimeOf(cell.clone())), lists.list(&List::Time));
                let (cost_line, time_line) = super::round_lines(false, costs, own, every, least);
                let past = |value: f64, line: Option<crate::history::Line>| {
                    line.is_some_and(|line| Against { value, line }.past())
                };
                let judged = (
                    cost.is_some_and(|cost| past(cost, cost_line)),
                    past(one.time(now), time_line),
                );
                for counted in &ties {
                    history.lists.leave(counted);
                }
                self.done.insert((work, *run, *number), judged);
            }
            history.stand_at(END);
            self.read += std::mem::take(&mut history.lists.moved);
        }
    }

    /// The rounds of the work that went past a line, each with whether its cost and whether its time did.
    pub(crate) fn past(&self, number: WorkNumber) -> impl Iterator<Item = (RunId, usize, bool, bool)> + '_ {
        (self
            .done
            .range((number, RunId(0), 0)..=(number, RunId(u64::MAX), usize::MAX)))
        .filter(|(_, (cost, time))| *cost || *time)
        .map(|(&(_, run, round), &(cost, time))| (run, round, cost, time))
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::super::{Value, judged};
    use super::*;

    /// The next number of a sequence that is the same on every run.
    fn next(seed: &mut u64, below: u64) -> u64 {
        *seed = seed
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (*seed >> 33) % below
    }

    /// Adds to the part a round that began then and ended now, at the places of the work the run takes.
    fn round(part: &mut Part, work: WorkNumber, run: u64, began: u64, now: u64, seed: &mut u64) {
        let cell = CellId::from(["code", "review", "merge"][next(seed, 3) as usize]);
        let act = cell == CellId::from("merge");
        let (ms, usd) = ((now - began) as f64, next(seed, 50) as f64 * 100.0);
        let model = (!act && next(seed, 4) > 0).then(|| ["a", "b"][next(seed, 2) as usize].to_string());
        let kind = match act {
            true => Kind::Act(cell.clone(), ms),
            false => Kind::Agent {
                cell: Some(cell.clone()),
                ms: Some(ms),
                cost: model.clone().map(|model| (model, usd)),
            },
        };
        part.values.push(Value {
            ended: now,
            work,
            at: Seq(2 * run + 1),
            kind,
        });
        part.judging.push(Judging {
            began,
            work,
            at: Seq(2 * run),
            ended: Some(now),
            held: Vec::new(),
            waited: 0,
            what: What::Round {
                run: RunId(run),
                number: 1,
                cell,
                act,
                cost: model.is_some().then_some(usd),
                model,
            },
        });
    }

    /// The rounds of agents past a line that judging every round of the parts at once finds, by the work.
    fn afresh(parts: &[Part], least: usize, now: u64) -> BTreeSet<(WorkNumber, u64, bool, bool)> {
        let of: Vec<Of<'_>> = (parts.iter().enumerate())
            .map(|(n, part)| Of {
                number: WorkNumber(n as u64 + 1),
                flow: "f",
                part,
            })
            .collect();
        let acts: BTreeSet<(WorkNumber, RunId)> = (of.iter())
            .flat_map(|of| of.part.judging.iter().map(|one| (of.number, &one.what)))
            .filter_map(|(work, what)| match what {
                What::Round { run, act: true, .. } => Some((work, *run)),
                _ => None,
            })
            .collect();
        (judged(&of, |_| true, least, Time(now)).rounds.into_iter())
            .filter(|((work, run, _), _)| !acts.contains(&(*work, *run)))
            .map(|((work, run, _), round)| {
                let cost = round.cost.is_some_and(|cost| cost.past());
                (work, run.0, cost, round.time.is_some_and(|time| time.past()))
            })
            .filter(|(.., cost, time)| *cost || *time)
            .collect()
    }

    /// Adds to the part a round of the run, of an act or of an agent's cell, that began then and took so long.
    pub(crate) fn took(part: &mut Part, work: WorkNumber, run: u64, act: bool, began: u64, ms: u64) {
        let cell = CellId::from(if act { "merge" } else { "code" });
        let kind = match act {
            true => Kind::Act(cell.clone(), ms as f64),
            false => Kind::Agent {
                cell: Some(cell.clone()),
                ms: Some(ms as f64),
                cost: None,
            },
        };
        part.values.push(Value {
            ended: began + ms,
            work,
            at: Seq(2 * run + 1),
            kind,
        });
        part.judging.push(Judging {
            began,
            work,
            at: Seq(2 * run),
            ended: Some(began + ms),
            held: Vec::new(),
            waited: 0,
            what: What::Round {
                run: RunId(run),
                number: 1,
                cell,
                act,
                model: None,
                cost: None,
            },
        });
    }

    // The kept judgments are what the architect is told of, so they hold agents' rounds alone: a round of an act, which
    // mostly waits for CI, is past no line there, however long it took, while an agent's round as long is. Fails where
    // the judging of all of a work's rounds at first, or of a round as its work grows, judges a round of an act.
    #[test]
    fn a_round_of_an_act_is_found_past_no_line_while_an_agents_as_long_is() {
        let work = WorkNumber(1);
        // Three short rounds of each cell draw its line, then one long round of each.
        let mut part = Part::default();
        for run in 0..6 {
            took(&mut part, work, run, run % 2 == 0, 100 * run, 10);
        }
        let short = part.clone();
        took(&mut part, work, 6, true, 1_000, 1_000);
        took(&mut part, work, 7, false, 3_000, 1_000);
        fn of(part: &Part) -> [Of<'_>; 1] {
            [Of {
                number: WorkNumber(1),
                flow: "f",
                part,
            }]
        }
        let new = || Judgments {
            samples: 3,
            ..Judgments::default()
        };
        let past = |kept: &Judgments| kept.past(work).map(|(run, ..)| run.0).collect::<Vec<_>>();

        let mut at_first = new();
        at_first.put(work, "f", &part);
        at_first.judge(&of(&part), Time(5_000));
        assert_eq!(past(&at_first), [7], "judged all at once");

        let mut growing = new();
        growing.put(work, "f", &short);
        growing.judge(&of(&short), Time(700));
        growing.put(work, "f", &part);
        growing.judge(&of(&part), Time(5_000));
        assert_eq!(past(&growing), [7], "judged as the work grew");
    }

    // The agents' rounds past their lines, judged one at a time as works grow, are those every round judged at once
    // finds, with rounds of one work and of others under way beside the one judged and ending at one moment. Fails
    // where a value that had not ended as a round began counts in its line, or one that had is left out.
    #[test]
    fn a_round_judged_as_its_work_grows_is_judged_as_all_judged_at_once() {
        let mut seed = 17;
        for run_of_test in 0..20 {
            let mut parts = vec![Part::default(), Part::default(), Part::default()];
            let mut free = [0_u64; 3];
            let mut kept = Judgments {
                samples: 3,
                ..Judgments::default()
            };
            let mut now = 100;
            for step in 0..40 {
                now += next(&mut seed, 4) * 25;
                let w = next(&mut seed, 3) as usize;
                let number = WorkNumber(w as u64 + 1);
                let began = free[w] + next(&mut seed, now - free[w] + 1);
                round(&mut parts[w], number, step, began, now, &mut seed);
                free[w] = now;
                kept.put(number, "f", &parts[w]);
                let of = [Of {
                    number,
                    flow: "f",
                    part: &parts[w],
                }];
                kept.judge(&of, Time(now));
                let found: BTreeSet<(WorkNumber, u64, bool, bool)> = (1..=3)
                    .map(WorkNumber)
                    .flat_map(|work| {
                        kept.past(work)
                            .map(move |(run, _, cost, time)| (work, run.0, cost, time))
                    })
                    .collect();
                assert_eq!(found, afresh(&parts, 3, now), "run {run_of_test}, step {step}");
            }
        }
    }
    // The rounds of works whose histories had grown long before they were first asked of are judged as every round
    // judged at once: a work alone after another's were judged, and two works together. Fails where the lists are left
    // short of a value, or with one too many, as the rounds are gone through from the first again.
    #[test]
    fn old_rounds_judged_together_are_judged_as_all_judged_at_once() {
        let mut seed = 23;
        for run_of_test in 0..20 {
            let mut parts = vec![Part::default(), Part::default(), Part::default()];
            let mut free = [0_u64; 3];
            let mut now = 100;
            for step in 0..60 {
                now += next(&mut seed, 4) * 25;
                let w = next(&mut seed, 3) as usize;
                let began = free[w] + next(&mut seed, now - free[w] + 1);
                round(&mut parts[w], WorkNumber(w as u64 + 1), step, began, now, &mut seed);
                free[w] = now;
            }
            let of: Vec<Of<'_>> = (parts.iter().zip(1..))
                .map(|(part, n)| Of {
                    number: WorkNumber(n),
                    flow: "f",
                    part,
                })
                .collect();
            let mut kept = Judgments {
                samples: 3,
                ..Judgments::default()
            };
            for of in &of {
                kept.put(of.number, of.flow, of.part);
            }
            kept.judge(&of[2..], Time(now));
            kept.judge(&of[..2], Time(now));
            let found: BTreeSet<(WorkNumber, u64, bool, bool)> = (of.iter())
                .flat_map(|of| (kept.past(of.number)).map(|(run, _, cost, time)| (of.number, run.0, cost, time)))
                .collect();
            assert_eq!(found, afresh(&parts, 3, now), "run {run_of_test}");
        }
    }

    // A list long enough to be cut into stretches gives the value at each place as the same values sorted do, equal
    // values among them, as values join it and as they leave it until none is left. Fails where a value is put in or
    // looked for in the wrong stretch, or an empty stretch is left.
    #[test]
    fn a_list_in_stretches_reads_as_its_values_sorted() {
        let mut seed = 5;
        let mut list = Ranked::default();
        let mut values: Vec<f64> = (0..3 * STRETCH).map(|_| next(&mut seed, 400) as f64).collect();
        let reads_as = |list: &Ranked, values: &[f64]| {
            let mut sorted = values.to_vec();
            sorted.sort_by(f64::total_cmp);
            let read: Vec<f64> = (0..list.count()).map(|place| list.nth(place)).collect();
            assert_eq!(read, sorted);
        };
        for value in &values {
            list.join(*value);
        }
        assert!(list.stretches.len() > 1, "the list is cut");
        reads_as(&list, &values);
        while values.len() > STRETCH / 2 {
            let gone = values.swap_remove(next(&mut seed, values.len() as u64) as usize);
            list.leave(gone);
        }
        reads_as(&list, &values);
        for value in values.drain(..) {
            list.leave(value);
        }
        assert_eq!((list.count(), list.stretches.len()), (0, 0));
    }
}
