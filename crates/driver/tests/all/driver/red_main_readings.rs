//! What `driver::red_main` says of one test on main, from random runs of readings (decision
//! `a-red-of-a-test-for-its-time-ends-only-by-a-reading-within-the-limit`): the check's readings on several heads of
//! main, in several works, and the passes of merges. `of_project`, `known_of_project` and `came_of_project` read the same
//! readings, so for every run they must agree with one another and with a plain model of the rule written here: a
//! failure makes a test red, a judgment of three readings makes it red for its time, a pass ends a red by failure, and a
//! pass ends a red for time only where it took the limit or less (and always where the project declares no limit); the
//! latest reading on a head main has decides; a merge's pass is read where the test is red when the merge is made, or
//! where the merge landed a head main has.

use std::collections::{BTreeMap, BTreeSet};

use decide::{BlockId, Seq};
use driver::red_main::{Failing, Member, came_of_project, known_of_project, of_project};
use store::WorkNumber;
use work::timed::{Reading, Source, Test, Timed};
use work::{Merged, Moment, Time, Work};

/// The project's limit for one test, in milliseconds, in these tests.
const LIMIT: u64 = 200;

/// The times a reading may give, with the edges of the limit among them.
const TIMES: [Option<u64>; 8] = [
    None,
    Some(0),
    Some(150),
    Some(199),
    Some(200),
    Some(201),
    Some(260),
    Some(300),
];

/// How many random runs each test tries. The time of the test is mostly the building of the works.
const RUNS: u64 = 400;

/// What one reading of the test said.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Read {
    Failed,
    /// Passed, and the check judged it over the limit in three readings with this one.
    Marked(u64),
    Passed(Option<u64>),
}

/// What one run of a merge's full workflows read of the test.
#[derive(Clone, Copy, Debug)]
enum Run {
    Failed,
    Passed(Option<u64>),
    Absent,
}

/// What happened, in the order of the times: a check's reading on a head of main, kept in a work of the project, or a
/// merge that landed a head, made of the runs of the commit it checked. Heads are numbered from one.
#[derive(Clone, Debug)]
enum Event {
    Check { head: usize, read: Read, by: usize },
    Merge { head: usize, runs: Vec<Run> },
}

#[derive(Clone, Debug)]
struct Scenario {
    events: Vec<Event>,
    /// The works that hold the checks, each whether it has ended and the head of main it was told.
    finders: Vec<(bool, Option<usize>)>,
    limit: Option<u64>,
}

/// What the three functions say of the test, as far as it is compared.
#[derive(Debug, PartialEq, Eq)]
struct Shown {
    /// The head it is red on and what the reading that judged it took, where it is red only for its time.
    red: Option<(String, Option<u64>)>,
    /// The head of the reading before the red that goes on, and the head of its first reading.
    came: Option<(Option<String>, String)>,
    /// For each head main has, the test as known there: whether its latest reading passed and was not judged, and
    /// whether it is red for its time there. Only the heads that say anything of it.
    known: BTreeMap<String, (Option<bool>, bool)>,
}

struct Dice(u64);

impl Dice {
    fn roll(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn below(&mut self, n: usize) -> usize {
        (self.roll() % n as u64) as usize
    }

    fn chance(&mut self, percent: usize) -> bool {
        self.below(100) < percent
    }

    fn time(&mut self) -> Option<u64> {
        TIMES[self.below(TIMES.len())]
    }

    fn read(&mut self) -> Read {
        match self.below(100) {
            0..=24 => Read::Failed,
            25..=44 => Read::Marked([201, 260, 300, 500][self.below(4)]),
            _ => Read::Passed(self.time()),
        }
    }

    fn run(&mut self) -> Run {
        match self.below(100) {
            0..=11 => Run::Failed,
            12..=21 => Run::Absent,
            _ => Run::Passed(self.time()),
        }
    }

    fn scenario(&mut self) -> Scenario {
        let heads = 1 + self.below(4);
        let finders: Vec<(bool, Option<usize>)> = (0..1 + self.below(3))
            .map(|_| {
                let told = self.chance(85).then(|| 1 + self.below(heads));
                (self.chance(25), told)
            })
            .collect();
        let events = (0..1 + self.below(7))
            .map(|_| {
                let head = 1 + self.below(heads);
                match self.chance(65) {
                    true => Event::Check {
                        head,
                        read: self.read(),
                        by: self.below(finders.len()),
                    },
                    false => Event::Merge {
                        head,
                        runs: (0..1 + self.below(2)).map(|_| self.run()).collect(),
                    },
                }
            })
            .collect();
        let limit = self.chance(80).then_some(LIMIT);
        Scenario { events, finders, limit }
    }
}

fn test_of(read: Read, head: usize) -> Test {
    let (passed, millis, over_line) = match read {
        Read::Failed => (false, Some(10), head % 2 == 0),
        Read::Marked(millis) => (true, Some(millis), true),
        Read::Passed(millis) => (true, millis, false),
    };
    Test {
        unit: "unit".to_string(),
        name: "t".to_string(),
        passed,
        millis,
        over_line,
        machine: None,
    }
}

fn reading(asking: &str, source: Source, workflow: &str, commit: &str, tests: Vec<Test>) -> Reading {
    Reading {
        asking: asking.to_string(),
        source,
        commit: commit.to_string(),
        workflow: workflow.to_string(),
        again: 0,
        slice: 0,
        measure: String::new(),
        base: None,
        steps: Vec::new(),
        run: None,
        picked: None,
        jobs: Vec::new(),
        tests,
        measured_slice: None,
    }
}

fn block() -> BlockId {
    BlockId("main".to_string())
}

/// The works of a scenario, each with whether it has ended: the finders first, then one for each merge. Event `e` takes
/// the places `4e..4e+3` of the work that holds it, at the time `1000e`, so that no two readings or merges share a time.
/// With `noise`, what is no reading on main is kept as well: a run of the commit the check checked that failed, and a
/// call of `run_tests` that failed on the head, neither of which may change what is said.
fn build(scenario: &Scenario, noise: bool) -> Vec<(Work, bool)> {
    let mut works: Vec<(Work, bool)> = (scenario.finders.iter())
        .map(|(ended, told)| {
            let mut work = Work::default();
            if let Some(head) = told {
                let words = format!("main at H{head}");
                work.contents.insert((block(), Seq(1)), words.as_str().into());
            }
            (work, *ended)
        })
        .collect();
    let mut moments: Vec<Vec<Moment>> = (0..works.len()).map(|_| Vec::new()).collect();
    for (n, event) in scenario.events.iter().enumerate() {
        let e = n as u64 + 1;
        let base = 4 * e;
        let asking = format!("run/{e}/round/1");
        let push = |work: &mut Work, place: u64, reading: Reading| {
            work.timed.push(Timed {
                at: Seq(place),
                reading,
            })
        };
        let moment = Moment {
            from: Seq(base),
            at: Time(1000 * e),
            launch: None,
            applied: None,
        };
        match event {
            Event::Check { head, read, by } => {
                let work = &mut works[*by].0;
                let commit = format!("K{e}");
                let main = format!("H{head}");
                push(
                    work,
                    base,
                    reading(&asking, Source::Full, "ci.yml", &commit, Vec::new()),
                );
                if noise {
                    let failed = vec![test_of(Read::Failed, *head)];
                    push(
                        work,
                        base + 1,
                        reading(&asking, Source::Fast, "fast.yml", &commit, failed.clone()),
                    );
                    let call = format!("call/{e}");
                    push(work, base + 3, reading(&call, Source::Fast, "fast.yml", &main, failed));
                }
                let tests = vec![test_of(*read, *head)];
                push(work, base + 2, reading(&asking, Source::Fast, "fast.yml", &main, tests));
                moments[*by].push(moment);
            }
            Event::Merge { head, runs } => {
                let mut work = Work::default();
                let checked = format!("F{e}");
                for (i, run) in runs.iter().enumerate() {
                    let tests = match run {
                        Run::Failed => vec![test_of(Read::Failed, *head)],
                        Run::Passed(millis) => vec![test_of(Read::Passed(*millis), *head)],
                        Run::Absent => Vec::new(),
                    };
                    let workflow = format!("ci{i}.yml");
                    push(
                        &mut work,
                        base + i as u64,
                        reading(&asking, Source::Full, &workflow, &checked, tests),
                    );
                }
                work.merges.push(Merged {
                    at: Seq(base + 3),
                    checked,
                    commit: format!("H{head}"),
                });
                work.moments = vec![moment].into_iter().collect();
                works.push((work, true));
            }
        }
    }
    for (work, moments) in works.iter_mut().zip(moments) {
        work.0.moments = moments.into_iter().collect();
    }
    works
}

fn members<'a>(works: &'a [(Work, bool)], block: &'a BlockId) -> Vec<Member<'a>> {
    (works.iter().enumerate())
        .map(|(n, (work, ended))| Member {
            number: WorkNumber(n as u64 + 1),
            work,
            main: Some(block),
            ended: *ended,
        })
        .collect()
}

/// What the three functions say of the test `t` of the unit `unit`, which is all the project has.
fn shown(members: &[Member<'_>], limit: Option<u64>) -> Shown {
    let mut red = None;
    if let Some(found) = of_project("project", members, limit, |_| false) {
        assert!(found.checks.is_empty() && found.workflows.is_empty(), "{found:?}");
        assert_eq!(found.tests.len(), 1, "{found:?}");
        let test = &found.tests[0];
        let subject = Failing::Test {
            unit: test.unit.clone(),
            name: test.name.clone(),
        };
        assert!(
            found.occurrences.contains_key(&subject),
            "a red test has its occurrence: {found:?}"
        );
        red = Some((test.head.clone(), test.over_limit.as_ref().map(|over| over.millis)));
    }
    let came = came_of_project(members, limit);
    assert!(came.len() <= 1, "{came:?}");
    let came = came.into_iter().next().map(|came| (came.passed, came.failed));
    let mut known = BTreeMap::new();
    for at in known_of_project(members, limit) {
        let test = at.tests.get("t").copied();
        let over = at.over_limit.contains(&("unit".to_string(), "t".to_string()));
        if test.is_some() || over {
            known.insert(at.head.clone(), (test, over));
        }
    }
    Shown { red, came, known }
}

/// Where a test stands after some of its readings, as the rule says it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stand {
    Not,
    Failed,
    Time(u64),
}

impl Stand {
    fn after(self, read: Read, limit: Option<u64>) -> Stand {
        match (read, self) {
            (Read::Failed, _) => Stand::Failed,
            (Read::Marked(millis), _) => Stand::Time(millis),
            // A pass leaves a red for time only where the project has a limit and it took longer or gave no time.
            (Read::Passed(took), Stand::Time(millis)) => match (limit, took) {
                (Some(limit), Some(took)) if took > limit => Stand::Time(millis),
                (Some(_), None) => Stand::Time(millis),
                _ => Stand::Not,
            },
            (Read::Passed(_), _) => Stand::Not,
        }
    }
}

/// What the passes of a merge's runs say of the test: none where one failed or none passed, else the longest time.
fn merge_pass(runs: &[Run]) -> Option<Option<u64>> {
    if runs.iter().any(|run| matches!(run, Run::Failed)) {
        return None;
    }
    (runs.iter())
        .filter_map(|run| match run {
            Run::Passed(millis) => Some(*millis),
            Run::Failed | Run::Absent => None,
        })
        .max()
}

fn head_name(head: usize) -> String {
    format!("H{head}")
}

/// What the rule says of a scenario.
fn model(scenario: &Scenario) -> Shown {
    let told: BTreeSet<usize> = (scenario.finders.iter())
        .filter(|(ended, _)| !ended)
        .filter_map(|(_, told)| *told)
        .collect();
    // A test no check read as failed or judged has no red for a merge to end, so no merge is read for it.
    let has_red = (scenario.events.iter()).any(|event| {
        matches!(
            event,
            Event::Check {
                read: Read::Failed | Read::Marked(_),
                ..
            }
        )
    });
    let mut stand = Stand::Not;
    // The readings that count, in order: the head and where the test stood after each.
    let mut list: Vec<(usize, Stand)> = Vec::new();
    // The latest reading on each head, for the test as known there: a merge's pass on a head it landed counts always.
    let mut latest: BTreeMap<usize, Read> = BTreeMap::new();
    for event in &scenario.events {
        match event {
            Event::Check { head, read, .. } => {
                stand = stand.after(*read, scenario.limit);
                list.push((*head, stand));
                latest.insert(*head, *read);
            }
            Event::Merge { head, runs } => {
                let Some(took) = merge_pass(runs) else { continue };
                let read = Read::Passed(took);
                let lands = told.contains(head);
                if lands {
                    latest.insert(*head, read);
                }
                if has_red && (lands || stand != Stand::Not) {
                    stand = stand.after(read, scenario.limit);
                    list.push((*head, stand));
                }
            }
        }
    }
    let at = list.iter().rposition(|(head, _)| told.contains(head));
    let red = at.and_then(|at| match list[at].1 {
        Stand::Not => None,
        Stand::Failed => Some((head_name(list[at].0), None)),
        Stand::Time(millis) => Some((head_name(list[at].0), Some(millis))),
    });
    let came = at.and_then(|at| {
        let mut first: Option<usize> = None;
        for (n, (_, stand)) in list[..=at].iter().enumerate() {
            match (stand, first) {
                (Stand::Not, _) => first = None,
                (_, None) => first = Some(n),
                (_, Some(_)) => {}
            }
        }
        let first = first?;
        Some((
            first.checked_sub(1).map(|n| head_name(list[n].0)),
            head_name(list[first].0),
        ))
    });
    let mut known = BTreeMap::new();
    for head in &told {
        let test = latest.get(head).map(|read| matches!(read, Read::Passed(_)));
        let over = list
            .iter()
            .rposition(|(at, _)| at == head)
            .is_some_and(|n| matches!(list[n].1, Stand::Time(_)));
        if test.is_some() || over {
            known.insert(head_name(*head), (test, over));
        }
    }
    Shown { red, came, known }
}

// The three functions agree with the model on every run of readings: red or not, the head it is red on and what judged
// it, where it came to fail, and what each head main has knows of it, whichever work holds a reading, whatever order the
// works are given in, and with runs on the commit checked and calls of `run_tests` among the readings, which say nothing
// of main. Fails where a pass over the limit ends a red for time anywhere, where a merge's pass is read or not read
// against the rule, or where the functions read the same readings differently from one another.
#[test]
fn the_red_of_a_test_on_main_is_what_the_rule_says_of_any_run_of_readings() {
    for seed in 0..RUNS {
        let scenario = Dice(seed).scenario();
        let works = build(&scenario, true);
        let block = block();
        let mut members = members(&works, &block);
        let said = shown(&members, scenario.limit);
        assert_eq!(said, model(&scenario), "seed {seed}: {scenario:?}");
        // The red is the readings', not the order the works are listed in.
        members.reverse();
        assert_eq!(
            shown(&members, scenario.limit),
            said,
            "seed {seed} with the works reversed: {scenario:?}"
        );
        // `came` is given exactly where main is red.
        assert_eq!(said.came.is_some(), said.red.is_some(), "seed {seed}: {scenario:?}");
        // Where it is red for its time, the head it is red on knows it slow; where it is red by failure, it does not.
        if let Some((head, over)) = &said.red {
            let (test, slow) = said.known.get(head).copied().unwrap_or_default();
            assert_eq!(slow, over.is_some(), "seed {seed}: {scenario:?}");
            if over.is_none() {
                assert_eq!(test, Some(false), "seed {seed}: {scenario:?}");
            }
        }
    }
}
