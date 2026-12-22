//! What the driver's readings of the tests' times cost at the installed store's size: run as an example of the crate
//! `driver` (`research/engine-loop-stalls-measured.md`).
use std::hint::black_box;
use std::time::Instant;

use decide::Seq;
use driver::{load, requests, timed};
use store::WorkNumber;
use work::timed::{Base, Job, Reading, Source, Step, Test};
use work::{Timed, Work};

fn rss() -> u64 {
    let s = std::fs::read_to_string("/proc/self/status").unwrap();
    let line = s.lines().find(|l| l.starts_with("VmRSS")).unwrap();
    line.split_whitespace().nth(1).unwrap().parse::<u64>().unwrap() / 1024
}

fn time<T>(what: &str, mut f: impl FnMut() -> T) {
    let mut took = Vec::new();
    for _ in 0..5 {
        let at = Instant::now();
        let v = black_box(f());
        let ms = at.elapsed().as_secs_f64() * 1e3;
        let at = Instant::now();
        drop(v);
        took.push((ms, at.elapsed().as_secs_f64() * 1e3));
    }
    took.sort_by(|a, b| a.0.total_cmp(&b.0));
    println!(
        "TIME {what}: median {:.1} ms (least {:.1}, most {:.1}), drop {:.1} ms",
        took[2].0, took[0].0, took[4].0, took[2].1
    );
}

fn test(i: usize, millis: u64) -> Test {
    Test {
        unit: format!("unit-number-{:03}", i % 60),
        name: format!(
            "module_{:02}::tests::{:0>60}_{:05}",
            i % 97,
            "what_the_test_shows_in_words_as_long_as_ours",
            i
        ),
        passed: true,
        millis: Some(millis),
        over_line: false,
        machine: Some("github".to_string()),
    }
}

fn reading(n: u64, source: Source, tests: Vec<Test>) -> Reading {
    let machine = Some("github".to_string());
    Reading {
        asking: if source == Source::Full {
            format!("run/{n}/round/1")
        } else {
            format!("call/{n}")
        },
        source,
        commit: format!("{n:040x}"),
        workflow: if source == Source::Full { "ci.yml" } else { "fast.yml" }.to_string(),
        again: 0,
        measure: String::new(),
        slice: 0,
        jobs: (0..2)
            .map(|j| Job {
                name: format!("test {j}"),
                millis: Some(60_000 + n % 977 * 100),
                queued_millis: Some(n % 311 * 10),
                passed: Some(true),
                named_check: false,
                machine: machine.clone(),
                runner: Some("runner-1".to_string()),
                created_at: Some(1_795_000_000_000 + n * 140_000),
                failed_step: None,
            })
            .collect(),
        tests,
        base: Some(Base {
            commit: format!("{:040x}", n / 25),
            time: 1_795_000_000_000 + n / 25 * 3_500_000,
            work: None,
        }),
        steps: if source == Source::Full {
            Vec::new()
        } else {
            (0..7)
                .map(|s| Step {
                    command: "rust".to_string(),
                    step: "compile".to_string(),
                    unit: format!("crate-{s}"),
                    machine: machine.clone(),
                    millis: 1_000 + (n * 7 + s) % 500,
                    job: Some("test".to_string()),
                    job_passed: None,
                    status: None,
                })
                .collect()
        },
        picked: None,
        run: Some(n),
    }
}

/// The works of a project: `merged` works, `full` readings with tests that grow from `from` to `to`, `fast` readings.
fn project(
    first: u64,
    merged: usize,
    full: usize,
    from: usize,
    to: usize,
    fast: usize,
    runs: &mut u64,
) -> Vec<(WorkNumber, Work)> {
    let mut works: Vec<(WorkNumber, Work)> = (0..merged)
        .map(|i| (WorkNumber(first + i as u64), Work::default()))
        .collect();
    let mut at = vec![0u64; merged];
    for (count, source) in [(fast, Source::Fast), (full, Source::Full)] {
        for k in 0..count {
            let w = k * merged / count;
            let tests = if source == Source::Full {
                (0..from + (to - from) * k / count)
                    .map(|i| test(i, 5 + (i + k) as u64 % 400))
                    .collect()
            } else {
                (0..9).map(|i| test((k * 13 + i * 7) % from, 5 + i as u64)).collect()
            };
            *runs += 1;
            at[w] += 1;
            works[w].1.timed.push(Timed {
                at: Seq(at[w]),
                reading: reading(*runs, source, tests),
            });
        }
    }
    works
}

fn main() {
    println!(
        "SIZE Test {} bytes, Key {} bytes",
        std::mem::size_of::<Test>(),
        std::mem::size_of::<timed::Key>()
    );
    let before = rss();
    let mut runs = 0;
    let a = project(1, 294, 605, 1_500, 9_365, 9_770, &mut runs);
    let b = project(1_001, 525, 656, 2_000, 4_185, 9_938, &mut runs);
    let count = |p: &[(WorkNumber, Work)]| {
        p.iter()
            .flat_map(|(_, w)| w.timed.iter())
            .map(|t| t.reading.tests.len())
            .sum::<usize>()
    };
    println!(
        "RSS works' readings: {} tests, {} MiB",
        count(&a) + count(&b),
        rss() - before
    );
    let of = |p: &'static [(WorkNumber, Work)]| p.iter().map(|(n, w)| (*n, w));
    let a: &'static [_] = a.leak();
    let b: &'static [_] = b.leak();
    let every = || a.iter().chain(b).flat_map(|(_, w)| w.timed.iter().map(|t| &t.reading));
    for (name, p) in [("A", a), ("B", b)] {
        let merged: Vec<&(WorkNumber, Work)> = p.iter().filter(|(n, w)| timed::Merge::of(*n, w).is_some()).collect();
        let (kept, after) = merged.split_at(merged.len() - 5);
        let checks = || {
            kept.iter()
                .filter_map(|(n, w)| timed::Merge::of(*n, w))
                .collect::<Vec<_>>()
        };
        time(
            &format!("{name} every merged check made (the first ask after a start)"),
            || timed::History::of(20, checks()),
        );
        let was = rss();
        let mut history = timed::History::of(20, checks());
        println!(
            "RSS merged checks of {name}: {} checks, {} MiB",
            history.len(),
            rss() - was
        );
        // A call under way holds the names, which the next check added then copies.
        let mut held = history.names().clone();
        let mut after = after.iter();
        time(
            &format!("{name} the first ask after a merge (the check added, suites)"),
            || {
                let (number, work) = after.next().expect("a check for each time");
                history.add(timed::Merge::of(*number, work).expect("a merged check"));
                let suites = history.suites();
                held = history.names().clone();
                suites
            },
        );
        let last = &p[p.len() - 1].1;
        time(&format!("{name} facts (each call of run_tests)"), || {
            timed::facts(last, &history)
        });
        time(&format!("{name} tested"), || history.tested(None));
        time(&format!("{name} test_time"), || history.test_time());
        let requests = requests::requests_of(of(p));
        time(&format!("{name} requests_of"), || requests::requests_of(of(p)));
        time(&format!("{name} usual"), || requests::usual(&requests));
        time(&format!("{name} fast_medians"), || {
            timed::fast_medians(p.iter().map(|(_, w)| w))
        });
        let only = last.timed.iter().find(|t| t.reading.source == Source::Fast).unwrap();
        time(&format!("{name} note_slow_steps"), || {
            let works = a
                .iter()
                .map(|(_, w)| (Some("A"), w))
                .chain(b.iter().map(|(_, w)| (Some("B"), w)));
            timed::steps_slower(
                timed::step_readings(works, std::iter::empty()),
                Some((Some(name), &only.reading)),
            )
        });
        time(&format!("{name} clone of its last work"), || last.clone());
        // Whether main is red, asked after every event a work grew by: the last 40 works going on, told the head the
        // last merged check ran on.
        let block = decide::BlockId("main".to_string());
        let mut p: Vec<(WorkNumber, Work)> = p.to_vec();
        let head = p[p.len() - 41].1.timed.last().unwrap().reading.commit.clone();
        let from = p.len() - 40;
        for (i, (_, work)) in p.iter_mut().enumerate() {
            let checked = work.timed.last().unwrap().reading.commit.clone();
            if i >= from {
                work.contents.insert((block.clone(), Seq(1)), head.as_str().into());
            } else {
                work.merges.push(work::Merged {
                    at: Seq(1_000),
                    commit: checked.clone(),
                    checked,
                });
            }
        }
        let members: Vec<driver::red_main::Member> = (p.iter().enumerate())
            .map(|(i, (number, work))| driver::red_main::Member {
                number: *number,
                work,
                main: Some(&block),
                ended: i < from,
            })
            .collect();
        time(&format!("{name} whether main is red (each event)"), || {
            driver::red_main::of_project("A", &members, None, |_| false)
        });
        time(&format!("{name} known_of_project"), || {
            driver::red_main::known_of_project(&members, None)
        });
    }
    time("queue_worst_waits, one machine", || {
        load::queue_worst_waits(every(), "github")
    });
    println!("RSS in all: {} MiB", rss());
}
