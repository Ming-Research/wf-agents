//! Which ended rounds went past their lines, kept as the works grow: each flow's history in order, taken in a changed
//! work at a time, and each ended round judged once, against the values that had ended as it began, as [`super::judged`]
//! judges it. A judgment of an ended round reads only what had ended by then, so it stands.

use std::collections::{BTreeMap, BTreeSet};

use decide::{CellId, RunId, Seq};
use store::WorkNumber;
use work::Time;

use super::{Against, Kind, Of, Part, What};

/// A list of a flow's history, as [`super::History`] makes them.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
enum List {
    /// How long every agent's round took.
    Time,
    TimeOf(CellId),
    CostOf(CellId, String),
    Cost(String),
    Act(CellId),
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
        Kind::Act(cell, ms) => vec![(List::Act(cell.clone()), *ms)],
        // Only rounds are judged here, and no round is judged by a call.
        Kind::Tool(..) => Vec::new(),
    }
}

/// Where a value ended: when, in which work, and where in its order.
type Ended = (u64, WorkNumber, Seq);

/// One flow's history: its values in the order they ended, and each list of them smallest first.
#[derive(Default)]
struct Flow {
    ended: BTreeMap<Ended, Vec<(List, f64)>>,
    lists: BTreeMap<List, Vec<f64>>,
}

impl Flow {
    fn join(&mut self, counted: &[(List, f64)]) {
        for (list, value) in counted {
            let values = self.lists.entry(list.clone()).or_default();
            let place = values.partition_point(|v| v.total_cmp(value).is_lt());
            values.insert(place, *value);
        }
    }

    fn leave(&mut self, counted: &[(List, f64)]) {
        for (list, value) in counted {
            let Some(values) = self.lists.get_mut(list) else {
                continue;
            };
            // default: only values that joined a list leave it, so each is found.
            if let Ok(place) = values.binary_search_by(|v| v.total_cmp(value)) {
                values.remove(place);
            }
        }
    }

    fn list(&self, list: &List) -> &[f64] {
        // default: a kind of value the history has none of is an empty list, which gives no line.
        self.lists.get(list).map_or(&[], Vec::as_slice)
    }
}

/// What has been taken in and judged.
#[derive(Default)]
pub(crate) struct Judgments {
    /// The place in the works' changes up to which they have been taken in.
    pub(crate) seen: u64,
    /// How many values a line is worked out from, and the settings in force, as they were when this was made.
    pub(crate) of: (usize, Option<u64>),
    /// The flows whose works have been taken in: those of the works asked of so far.
    pub(crate) taken: BTreeSet<String>,
    flows: BTreeMap<String, Flow>,
    /// The flow each work's values were put in, and where each ended.
    works: BTreeMap<WorkNumber, (String, Vec<Ended>)>,
    /// How many values of the histories have been taken in or set aside to judge a round, which the test of what a
    /// returned round costs reads.
    pub(crate) read: usize,
    /// Each ended round judged: whether its cost, and whether its time, went past its line.
    done: BTreeMap<(WorkNumber, RunId, usize), (bool, bool)>,
}

impl Judgments {
    /// Takes in what the work adds, in place of what it added before.
    pub(crate) fn put(&mut self, number: WorkNumber, flow: &str, part: &Part) {
        if let Some((was, ended)) = self.works.remove(&number)
            && let Some(history) = self.flows.get_mut(&was)
        {
            for at in ended {
                if let Some(counted) = history.ended.remove(&at) {
                    history.leave(&counted);
                }
            }
        }
        let history = self.flows.entry(flow.to_string()).or_default();
        let mut ended = Vec::new();
        for value in &part.values {
            let counted = counts(&value.kind);
            if counted.is_empty() {
                continue;
            }
            let at = (value.ended, number, value.at);
            history.join(&counted);
            history.ended.insert(at, counted);
            ended.push(at);
        }
        self.read += ended.len();
        self.works.insert(number, (flow.to_string(), ended));
    }

    /// Judges the rounds of these works all at once, from everything the works of their flows add.
    pub(crate) fn seed(&mut self, of: &[Of<'_>], picked: &BTreeSet<WorkNumber>, now: Time) {
        let judged = super::judged(of, |number| picked.contains(&number), self.of.0, now);
        for work in of.iter().filter(|work| picked.contains(&work.number)) {
            for one in &work.part.judging {
                if let (What::Round { run, number, .. }, Some(_)) = (&one.what, one.ended) {
                    let past = judged.rounds.get(&(work.number, *run, *number)).map(|round| {
                        (
                            round.cost.is_some_and(|cost| cost.past()),
                            round.time.is_some_and(|time| time.past()),
                        )
                    });
                    // default: a round with too few values for a line went past none.
                    self.done.insert((work.number, *run, *number), past.unwrap_or_default());
                }
            }
        }
    }

    /// Judges the rounds of the work that ended and were not judged yet.
    pub(crate) fn judge(&mut self, number: WorkNumber, flow: &str, part: &Part, now: Time) {
        let least = self.of.0;
        let history = self.flows.entry(flow.to_string()).or_default();
        for one in &part.judging {
            let What::Round {
                run,
                number: round,
                cell,
                act,
                model,
                cost,
            } = &one.what
            else {
                continue;
            };
            if one.ended.is_none() || self.done.contains_key(&(number, *run, *round)) {
                continue;
            }
            // What had not ended as it began, and of its own work what did not end before it in the work's order,
            // leaves the lists while it is judged.
            let later: Vec<Vec<(List, f64)>> = (history.ended.range((one.began, WorkNumber(0), Seq(0))..))
                .filter(|((ended, work, at), _)| *ended > one.began || (*work == one.work && *at >= one.at))
                .map(|(_, counted)| counted.clone())
                .collect();
            self.read += later.len();
            for counted in &later {
                history.leave(counted);
            }
            let time = one.time(now);
            let costs = model.as_ref().filter(|_| !act).map(|model| {
                let own = history.list(&List::CostOf(cell.clone(), model.clone()));
                (own, history.list(&List::Cost(model.clone())))
            });
            let (own, every) = match act {
                true => (history.list(&List::Act(cell.clone())), &[][..]),
                false => (history.list(&List::TimeOf(cell.clone())), history.list(&List::Time)),
            };
            let (cost_line, time_line) = super::round_lines(*act, costs, own, every, least);
            let past = |value: f64, line: Option<crate::history::Line>| {
                line.is_some_and(|line| Against { value, line }.past())
            };
            let judged = (
                cost.zip(cost_line).is_some_and(|(cost, line)| past(cost, Some(line))),
                past(time, time_line),
            );
            for counted in &later {
                history.join(counted);
            }
            self.done.insert((number, *run, *round), judged);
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
mod tests {
    use super::super::{Judging, Value, judged};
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

    /// The rounds past a line that judging every round of the parts at once finds, by the work.
    fn afresh(parts: &[Part], least: usize, now: u64) -> BTreeSet<(WorkNumber, u64, bool, bool)> {
        let of: Vec<Of<'_>> = (parts.iter().enumerate())
            .map(|(n, part)| Of {
                number: WorkNumber(n as u64 + 1),
                flow: "f",
                part,
            })
            .collect();
        (judged(&of, |_| true, least, Time(now)).rounds.into_iter())
            .map(|((work, run, _), round)| {
                let cost = round.cost.is_some_and(|cost| cost.past());
                (work, run.0, cost, round.time.is_some_and(|time| time.past()))
            })
            .filter(|(.., cost, time)| *cost || *time)
            .collect()
    }

    // The rounds past their lines, judged one at a time as works grow, are those every round judged at once finds, with
    // rounds of one work and of others under way beside the one judged and ending at one moment. Fails where a value
    // that had not ended as a round began counts in its line, or one that had is left out.
    #[test]
    fn a_round_judged_as_its_work_grows_is_judged_as_all_judged_at_once() {
        let mut seed = 17;
        for run_of_test in 0..20 {
            let mut parts = vec![Part::default(), Part::default(), Part::default()];
            let mut free = [0_u64; 3];
            let mut kept = Judgments {
                of: (3, None),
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
                if step == 0 {
                    let of = [Of {
                        number,
                        flow: "f",
                        part: &parts[w],
                    }];
                    kept.seed(&of, &BTreeSet::from([number]), Time(now));
                } else {
                    kept.judge(number, "f", &parts[w], Time(now));
                }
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
}
