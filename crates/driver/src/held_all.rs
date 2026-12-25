//! What holds every work at once, copied whole ([`HeldAll`]), and how two copies differ: the earliest time each part of
//! it differs, the part that holds every work alike and the turns of each project ([`HeldChanged`]). The driver keeps
//! the same times as what holds every work changes, from what each change reworked alone, so that a reader that carries
//! a work's waits on from an earlier reading learns where to read them again from without keeping a copy of its own
//! ([`crate::Driver::take_held_changed`]); the copy and its comparing are the whole reading the tests hold that to.

use std::collections::BTreeMap;

use store::WorkNumber;
use work::{Time, TurnSpan};

use crate::{Driver, OutsideSpan, Span, StopSpan};

/// The earliest time what holds every work at once changed, of each part of it: none where it did not.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct HeldChanged {
    /// Of what holds every work alike: the retired pause of everything, the stops of the engine and the stretches a
    /// cause every work shares held a service's rounds.
    pub every: Option<Time>,
    /// Of the stretches the works of each project held or wanted the turn, by the project's name.
    pub projects: BTreeMap<Option<String>, Time>,
}

impl HeldChanged {
    /// The earliest time what holds a work of the project changed: what holds every work alike, or the project's turns.
    pub fn of_project(&self, project: Option<&str>) -> Option<Time> {
        let turns = self.projects.get(&project.map(str::to_string)).copied();
        [self.every, turns].into_iter().flatten().min()
    }

    /// Whether nothing changed.
    pub fn is_empty(&self) -> bool {
        self.every.is_none() && self.projects.is_empty()
    }

    /// Whether each time this says is no later than the one `whole` says of the same part, and one is said wherever
    /// `whole` says one, as a reader reads them ([`HeldChanged::of_project`]): a reading again from this time misses
    /// nothing `whole` says changed.
    pub fn reaches(&self, whole: &HeldChanged) -> bool {
        let no_later =
            |kept: Option<Time>, whole: Option<Time>| whole.is_none_or(|whole| kept.is_some_and(|k| k <= whole));
        no_later(self.every, whole.every)
            && (whole.projects.keys()).all(|project| {
                let project = project.as_deref();
                no_later(self.of_project(project), whole.of_project(project))
            })
    }

    /// Takes in a change of what holds every work alike at this time, where there was one.
    pub(crate) fn every_at(&mut self, at: Option<Time>) {
        self.every = earlier(self.every, at);
    }

    /// Takes in a change of the turns of the project at this time, where there was one.
    pub(crate) fn project_at(&mut self, project: Option<&str>, at: Option<Time>) {
        if let Some(at) = at {
            let kept = self.projects.entry(project.map(str::to_string)).or_insert(at);
            *kept = (*kept).min(at);
        }
    }
}

/// The earlier of two times, either of which may be none.
fn earlier(a: Option<Time>, b: Option<Time>) -> Option<Time> {
    a.into_iter().chain(b).min()
}

/// A copy of what holds every work at once: each stretch the retired pause of everything held; each stretch a stop of
/// the engine stood; each stretch a cause every work shares held the rounds of a service; and each stretch each work of
/// a project held or wanted the turn to check and merge, by the project and the work.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct HeldAll {
    pub retired: Vec<Span>,
    pub stops: Vec<StopSpan>,
    pub outside: Vec<OutsideSpan>,
    pub turns: Vec<(Option<String>, WorkNumber, Vec<TurnSpan>)>,
}

impl HeldAll {
    /// A copy of what holds every work at once as the driver keeps it.
    pub fn of(driver: &Driver) -> HeldAll {
        HeldAll {
            retired: driver.retired_spans().to_vec(),
            stops: driver.stop_spans().to_vec(),
            outside: driver.outside_spans().to_vec(),
            turns: driver.turn_spans(),
        }
    }

    /// The earliest time at which what this holds a work of `project` by differs from what `other` holds it by, none
    /// where the two are the same: before it, the two hold such a work alike. Of the turns, only those of the works of
    /// `project` are compared, as a work of it reads only those.
    pub fn differs_from(&self, other: &HeldAll, project: Option<&str>) -> Option<Time> {
        if self == other {
            return None;
        }
        earlier(
            self.every_differs_from(other),
            project_turns_differ(&self.turns, &other.turns, project),
        )
    }

    /// The earliest time each part of what this holds differs from what `before` holds ([`HeldAll::differs_from`]):
    /// what the driver keeps as what holds every work changes is no later than this.
    pub fn changed_from(&self, before: &HeldAll) -> HeldChanged {
        let mut changed = HeldChanged::default();
        if self == before {
            return changed;
        }
        changed.every = self.every_differs_from(before);
        let projects: std::collections::BTreeSet<Option<&str>> = (self.turns.iter().chain(&before.turns))
            .map(|(project, _, _)| project.as_deref())
            .collect();
        for project in projects {
            changed.project_at(project, project_turns_differ(&self.turns, &before.turns, project));
        }
        changed
    }

    /// The earliest time what holds every work alike differs: of a stretch in one and not in the other, its start; of a
    /// stretch in both that ends otherwise, the earlier of its two ends, an open one having none; of a stretch a
    /// service was held in whose causes differ, the time of the first cause that differs.
    fn every_differs_from(&self, other: &HeldAll) -> Option<Time> {
        let retired = first_difference(
            &self.retired,
            &other.retired,
            |x| (x.from, 0),
            |x, y| ended(x.until, y.until),
        );
        let stops = first_difference(
            &self.stops,
            &other.stops,
            |x| (x.from, 0),
            |x, y| ended(x.until, y.until),
        );
        [retired, stops, outside_differ(&self.outside, &other.outside)]
            .into_iter()
            .flatten()
            .min()
    }
}

/// Of the same stretch, ending at `a` in one and at `b` in the other, the earlier of the two ends where they differ, an
/// open one having none.
fn ended(a: Option<Time>, b: Option<Time>) -> Option<Time> {
    (a != b).then(|| earlier(a, b)).flatten()
}

/// The earliest time the stretches a cause every work shares held a service's rounds differ ([`first_difference`]).
pub(crate) fn outside_differ(a: &[OutsideSpan], b: &[OutsideSpan]) -> Option<Time> {
    first_difference(
        a,
        b,
        |x| (x.from, (x.service, x.account.as_deref())),
        |x, y| {
            let (a, b) = (&x.failures, &y.failures);
            let differing = (0..a.len().max(b.len())).find(|&i| a.get(i) != b.get(i)).and_then(|i| {
                [a.get(i), b.get(i)]
                    .into_iter()
                    .flatten()
                    .map(|failed| failed.time)
                    .min()
            });
            earlier(ended(x.until, y.until), differing)
        },
    )
}

/// The earliest time the stretches of the turn of one work differ ([`first_difference`]): of one that stands
/// otherwise, its start.
pub(crate) fn turns_differ(a: &[TurnSpan], b: &[TurnSpan]) -> Option<Time> {
    first_difference(a, b, |x| (x.from, 0), turn_differ)
}

/// Of the same stretch of the turn in two copies, the earlier of its ends where it stands alike and ends otherwise;
/// none where it stands otherwise, which differs from its start.
fn turn_differ(x: &TurnSpan, y: &TurnSpan) -> Option<Time> {
    ((x.stand, x.first, x.leads_since) == (y.stand, y.first, y.leads_since))
        .then(|| ended(x.until, y.until))
        .flatten()
}

/// The earliest time the stretches of the turn of the works of `project` differ between two copies.
fn project_turns_differ(
    a: &[(Option<String>, WorkNumber, Vec<TurnSpan>)],
    b: &[(Option<String>, WorkNumber, Vec<TurnSpan>)],
    project: Option<&str>,
) -> Option<Time> {
    let turns_of = |all: &[(Option<String>, WorkNumber, Vec<TurnSpan>)]| -> Vec<(WorkNumber, TurnSpan)> {
        (all.iter())
            .filter(|(of, _, _)| of.as_deref() == project)
            .flat_map(|(_, work, spans)| spans.iter().map(|span| (*work, *span)))
            .collect()
    };
    first_difference(
        &turns_of(a),
        &turns_of(b),
        |x| (x.1.from, x.0.0),
        |x, y| turn_differ(&x.1, &y.1),
    )
}

#[cfg(test)]
thread_local! {
    /// How many stretches comparing what holds every work at once looked at on this thread ([`first_difference`]): what
    /// the test of that comparing counts.
    pub(crate) static DIFFERS_READ: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// Counts stretches the comparing of what holds every work looked at ([`DIFFERS_READ`]).
#[cfg(test)]
fn count_differs_read(stretches: usize) {
    DIFFERS_READ.with(|read| read.set(read.get() + stretches));
}

/// Counts nothing outside the tests.
#[cfg(not(test))]
fn count_differs_read(_: usize) {}

/// The earliest time at which the stretches `a` and `b` differ, none where they are the same: each in the order of
/// `key`, a stretch's start and what tells two stretches of one start apart, and compared in one pass, two of one key
/// being the same stretch. Of the same stretch otherwise in each, the time `differ` gives, or else its start; of a
/// stretch only one has, its start. The pass stops once every stretch left starts at or after the earliest time found,
/// and counts each stretch it looks at ([`DIFFERS_READ`]).
pub(crate) fn first_difference<'a, T: PartialEq, K: Ord + Copy>(
    a: &'a [T],
    b: &'a [T],
    key: impl Fn(&'a T) -> (Time, K),
    differ: impl Fn(&T, &T) -> Option<Time>,
) -> Option<Time> {
    if a == b {
        return None;
    }
    let ordered = |list: &'a [T]| -> Vec<usize> {
        let mut order: Vec<usize> = (0..list.len()).collect();
        if !list.windows(2).all(|pair| key(&pair[0]) <= key(&pair[1])) {
            order.sort_by_key(|&i| key(&list[i]));
        }
        order
    };
    let (in_a, in_b) = (ordered(a), ordered(b));
    let (mut i, mut j) = (0, 0);
    let mut earliest: Option<Time> = None;
    loop {
        let (x, y) = (in_a.get(i).map(|&k| &a[k]), in_b.get(j).map(|&k| &b[k]));
        let Some(next) = [x, y].into_iter().flatten().map(|s| key(s).0).min() else {
            break;
        };
        if earliest.is_some_and(|at| next >= at) {
            break;
        }
        count_differs_read(1);
        let found = match (x, y) {
            (Some(x), Some(y)) if key(x) == key(y) => {
                i += 1;
                j += 1;
                // default: the same stretch that differs in no way `differ` reads differs from its start.
                (x != y).then(|| differ(x, y).unwrap_or(key(x).0))
            }
            (Some(x), Some(y)) if key(x) < key(y) => {
                i += 1;
                Some(key(x).0)
            }
            (Some(x), None) => {
                i += 1;
                Some(key(x).0)
            }
            (_, Some(y)) => {
                j += 1;
                Some(key(y).0)
            }
            (None, None) => None,
        };
        earliest = earlier(earliest, found);
    }
    earliest
}

#[cfg(test)]
mod tests {
    use work::Stand;

    use super::*;
    use crate::{OutsideFailure, Service};

    // A past time is read by when a stretch's work came to lead. Fails where two copies that differ in that alone are
    // taken for the same, so that what waited behind the work is not worked out again.
    #[test]
    fn stretches_that_differ_only_in_when_the_work_led_differ_from_their_start() {
        let span = TurnSpan {
            from: Time(5),
            until: Some(Time(9)),
            stand: Stand::Holds,
            first: false,
            leads_since: None,
        };
        let led = TurnSpan {
            until: Some(Time(12)),
            leads_since: Some(Time(3)),
            ..span
        };
        assert_eq!(turns_differ(&[span], &[led]), Some(Time(5)));
    }

    // The earliest time what holds every work at once differs is the start of a stretch one holds and the other does
    // not, the end of a stretch that ends otherwise, the first cause of a held service that differs, and the start of
    // a turn that stands otherwise; none where the two are the same. Fails where a change is read later than it is.
    #[test]
    fn what_holds_every_work_differs_from_the_earliest_time_one_stretch_differs() {
        let outside = |until: Option<u64>, failures: &[u64]| OutsideSpan {
            service: Service::Agents,
            account: None,
            from: Time(7_000),
            until: until.map(Time),
            failures: (failures.iter())
                .map(|at| OutsideFailure {
                    time: Time(*at),
                    failure: decide::run::Failure::UsageLimit,
                    why: String::new(),
                    tried: Time(*at),
                })
                .collect(),
        };
        let turn = |stand: Stand, until: Option<u64>| {
            let span = TurnSpan {
                from: Time(9_000),
                until: until.map(Time),
                stand,
                first: false,
                leads_since: None,
            };
            (None, WorkNumber(9), vec![span])
        };
        let base = HeldAll {
            retired: vec![Span {
                from: Time(1_000),
                until: Some(Time(2_000)),
            }],
            stops: vec![StopSpan {
                from: Time(5_000),
                until: None,
            }],
            outside: vec![outside(None, &[7_000])],
            turns: vec![turn(Stand::Holds, None)],
        };
        assert_eq!(base.differs_from(&base.clone(), None), None);
        assert!(base.changed_from(&base.clone()).is_empty());
        let changed = |change: &dyn Fn(&mut HeldAll)| {
            let mut other = base.clone();
            change(&mut other);
            (other.differs_from(&base, None), base.differs_from(&other, None))
        };
        let both = |at: u64| (Some(Time(at)), Some(Time(at)));
        assert_eq!(changed(&|h| h.retired.clear()), both(1_000), "a stretch one has");
        assert_eq!(
            changed(&|h| h.stops[0].until = Some(Time(5_600))),
            both(5_600),
            "a stop lifted"
        );
        assert_eq!(
            changed(&|h| h.stops.push(StopSpan {
                from: Time(8_000),
                until: None
            })),
            both(8_000),
            "a stop set"
        );
        assert_eq!(
            changed(&|h| h.outside[0] = outside(None, &[7_000, 7_400])),
            both(7_400),
            "a cause more"
        );
        assert_eq!(
            changed(&|h| h.outside[0] = outside(Some(7_900), &[7_000])),
            both(7_900),
            "a service let go"
        );
        assert_eq!(
            changed(&|h| h.turns[0] = turn(Stand::Holds, Some(9_300))),
            both(9_300),
            "a turn let go"
        );
        let wants = Stand::Wants {
            since: Time(9_000),
            passed_over: false,
        };
        assert_eq!(
            changed(&|h| h.turns[0] = turn(wants, None)),
            both(9_000),
            "a turn that stands otherwise"
        );
        // Taken apart, the turns' time is the project's alone, and what holds every work alike is every project's.
        let mut other = base.clone();
        other.turns[0] = turn(wants, None);
        other.stops[0].until = Some(Time(9_500));
        let apart = other.changed_from(&base);
        assert_eq!(apart.every, Some(Time(9_500)));
        assert_eq!(apart.projects, BTreeMap::from([(None, Time(9_000))]));
        assert_eq!(apart.of_project(None), Some(Time(9_000)));
        assert_eq!(apart.of_project(Some("other")), Some(Time(9_500)));
    }

    // Comparing what holds every work at once looks at each stretch once at most, in the order of their starts, and
    // stops once every stretch left starts at or after the earliest difference found: 2,000 turns, two of them each
    // work's, compare in a pass over them where the last differs, in a few looks where the first does, and in none where
    // the two are the same; a turn of another project is not compared. Fails where each stretch is looked for in the
    // whole other list, which costs the square of the turns.
    #[test]
    fn what_holds_every_work_is_compared_in_one_pass_over_the_stretches_by_their_starts() {
        let turn = |k: u64, until: u64| TurnSpan {
            from: Time(1_000 * k),
            until: Some(Time(until)),
            stand: Stand::Holds,
            first: false,
            leads_since: None,
        };
        let project = Some("trial".to_string());
        let base = HeldAll {
            turns: (0..1_000u64)
                .map(|w| {
                    let spans = vec![turn(2 * w, 2_000 * w + 500), turn(2 * w + 1, 2_000 * w + 1_500)];
                    (project.clone(), WorkNumber(w), spans)
                })
                .collect(),
            ..HeldAll::default()
        };
        let looked = |other: &HeldAll, project: Option<&str>| {
            let before = DIFFERS_READ.with(std::cell::Cell::get);
            let at = other.differs_from(&base, project);
            (at, DIFFERS_READ.with(std::cell::Cell::get) - before)
        };
        assert_eq!(looked(&base.clone(), project.as_deref()), (None, 0));
        let mut last = base.clone();
        last.turns[999].2[1].until = Some(Time(1_999_700));
        let (at, count) = looked(&last, project.as_deref());
        assert_eq!(at, Some(Time(1_999_500)));
        assert!(count <= 2_000, "{count} looks where the last differs");
        let mut first = base.clone();
        first.turns[0].2[0].until = Some(Time(300));
        let (at, count) = looked(&first, project.as_deref());
        assert_eq!(at, Some(Time(300)));
        assert!(count <= 3, "{count} looks where the first differs");
        let mut elsewhere = base.clone();
        elsewhere
            .turns
            .push((Some("other".to_string()), WorkNumber(5_000), vec![turn(7, 9_000)]));
        assert_eq!(
            looked(&elsewhere, project.as_deref()),
            (None, 0),
            "another project's turn"
        );
    }
}
