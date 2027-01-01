//! The engine's measure of its own load: how long the loop was busy is told by a stopwatch that does not jump and is
//! summed in nanoseconds, a stretch is said to the loop with the processor the process used, and what is said is kept
//! with the time the loop's clock gives and the launch it runs for.

use std::collections::{BTreeSet, VecDeque};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use engine::Event;
use rusqlite::Connection;
use service::sampling::{self, Cpu, Stretch};
use service::{Message, Script, Scripted, Stopwatch, TokioClock};
use store::RouteSample;
use work::Time;

use crate::works::measured_turns::calls_of;
use crate::works::{Forks, START, Trial, open, trial_script};

/// A stopwatch that says what it is given, one reading at each read, and the last again where it has no more.
struct Moments(Vec<u64>, AtomicUsize);

impl Stopwatch for Moments {
    fn nanos(&self) -> u64 {
        let at = self.1.fetch_add(1, Ordering::SeqCst);
        self.0[at.min(self.0.len() - 1)]
    }
}

/// A processor that says what it is given, one reading at each read.
struct Readings(VecDeque<Result<u64, String>>);

impl Cpu for Readings {
    fn used_ms(&mut self) -> Result<u64, String> {
        self.0.pop_front().expect("a reading is given")
    }
}

/// What one route was asked, as a stretch says it.
fn asked(requests: u64) -> RouteSample {
    RouteSample {
        method: "GET".to_string(),
        route: "/api/v1/items".to_string(),
        requests,
        failures: 0,
        aborted: 0,
        total_ms: requests * 10,
        max_ms: 10,
    }
}

/// The samples the store holds: when each ended, the launch, how long it covers, the processor, the loop's busy and
/// longest milliseconds, and the requests of its routes in all.
fn kept(path: &std::path::Path) -> Vec<(u64, u64, u64, u64, u64, u64, u64)> {
    let db = Connection::open(path).expect("the database opens");
    let mut query = db
        .prepare(
            "SELECT l.time, l.launch, l.span_ms, l.cpu_ms, l.loop_busy_ms, l.loop_longest_ms, \
             coalesce((SELECT sum(requests) FROM request_samples WHERE time = l.time), 0) \
             FROM load_samples l ORDER BY l.time",
        )
        .expect("the query is made");
    query
        .query_map([], |row| {
            Ok((
                row.get(0)?,
                row.get(1)?,
                row.get(2)?,
                row.get(3)?,
                row.get(4)?,
                row.get(5)?,
                row.get(6)?,
            ))
        })
        .expect("the rows are read")
        .collect::<Result<_, _>>()
        .expect("the rows are read")
}

// What the loop took is timed one thing at a time by the stopwatch, in nanoseconds, and summed before it is made
// milliseconds: three things that took 0.7, 5 and 1.9 ms were busy for 7 ms (7.6), where each made milliseconds alone
// gives 6 rounded down and 8 rounded to the nearest, and the longest of them, the middle one, is 5 ms. The sample is
// kept with the time of the loop's clock, the launch the loop runs for, the stretch and the processor it was given, and
// the requests of its routes. Fails where each thing's time is made milliseconds first, where the longest is the
// first, the last or the shortest of them (0, 1 or 0), or where the sample is kept with the wrong launch or without
// its routes.
#[test]
fn a_sample_is_kept_with_how_long_the_loop_was_busy_summed_from_each_thing_it_took() {
    let mut trial = Trial::open();
    // Each thing the loop takes is read before and after: 0.7 ms, then 5 ms, then 1.9 ms, with the gaps between them
    // not counted; the last pair is of the sample's own turn.
    trial.service.set_stopwatch(Arc::new(Moments(
        vec![
            0, 700_000, 2_000_000, 7_000_000, 9_000_000, 10_900_000, 12_000_000, 12_000_001,
        ],
        AtomicUsize::new(0),
    )));
    for _ in 0..3 {
        trial
            .service
            .take(Message::MainUnreadable {
                project: "trial".to_string(),
                why: "no".to_string(),
            })
            .expect("the loop takes it");
    }
    trial
        .service
        .take(Message::Sampled {
            stretch: Stretch {
                span_ms: 60_000,
                cpu_ms: 1_500,
                routes: vec![asked(4)],
            },
        })
        .expect("the loop takes it");
    let held = kept(&trial.path);
    assert_eq!(held.len(), 1, "{held:?}");
    let (time, launch, span, cpu, busy, longest, requests) = held[0];
    assert!(time >= START.0, "{time}");
    assert_eq!(
        (launch, span, cpu, busy, longest, requests),
        (1, 60_000, 1_500, 7, 5, 4)
    );
}

/// The trial's script, the first round of the plan asking the CI, so that a call is made after one round.
fn plan_asking_the_ci() -> Script {
    let mut script = trial_script();
    let rounds = &mut script.flows.get_mut("trial").expect("the trial's flow").rounds;
    let asks = (rounds.iter_mut().find(|round| round.cell == "build"))
        .expect("the build's round")
        .asks
        .take();
    let plan = (rounds.iter_mut().find(|round| round.cell == "plan")).expect("the plan's round");
    plan.hands_in = None;
    plan.dealt_with = None;
    plan.asks = asks;
    script
}

/// Two functions that read the works, which the loop counts apart.
fn one(_: &driver::Driver) {}

fn other(_: &driver::Driver) {}

/// The rows by kind of each sample, the earliest sample first: the kind, how many things, the milliseconds in all and
/// the longest.
fn kinds(path: &std::path::Path) -> Vec<Vec<(String, u64, u64, u64)>> {
    let db = Connection::open(path).expect("the database opens");
    let mut query = db
        .prepare(
            "SELECT s.time, k.kind, s.things, s.total_ms, s.max_ms FROM loop_samples s \
             JOIN loop_kinds k ON k.id = s.kind ORDER BY s.time, k.kind",
        )
        .expect("the query is made");
    let rows: Vec<(u64, (String, u64, u64, u64))> = query
        .query_map([], |row| {
            Ok((row.get(0)?, (row.get(1)?, row.get(2)?, row.get(3)?, row.get(4)?)))
        })
        .expect("the rows are read")
        .collect::<Result<_, _>>()
        .expect("the rows are read");
    (rows.chunk_by(|a, b| a.0 == b.0))
        .map(|sample| sample.iter().map(|(_, row)| row.clone()).collect())
        .collect()
}

// Each sample keeps, for each kind of thing the loop took in its stretch, how many there were, how long they took in all
// and the longest: two reads of one function and one of another, told apart by the function, and the result of a call,
// named by its tool. The nanoseconds are summed before they are made milliseconds, the kinds add to the loop's busy time
// but for what each row loses to whole milliseconds, the largest of their longest is the loop's longest, and the next
// stretch starts over, with the sample that ended the one before. Fails where reads are not told apart, a result is not
// named by its tool, a count or a sum is lost, or a stretch keeps what an earlier one had.
#[tokio::test(start_paused = true)]
async fn a_sample_keeps_what_the_loop_spent_on_each_kind_of_thing_in_its_stretch() {
    let mut trial = Trial::with_script_and_halts(plan_asking_the_ci(), Scripted::halts());
    let (_, work) = trial.add("Greet the user", &[]);
    trial.let_on(work);
    while calls_of(&trial, work, "ci").is_empty() {
        trial.step().await.expect("the plan asks the CI");
    }
    let call = calls_of(&trial, work, "ci")[0].call;
    // Before and after each thing: the sample that ends the stretch of the setup, two reads of one function (3 and 5 ms),
    // one of the other (1.6 ms), the result of the call (2.5 ms) and the two samples after them.
    let ms = [0, 0, 100, 130, 200, 250, 300, 316, 400, 425, 500, 500, 600, 600];
    trial.service.set_stopwatch(Arc::new(Moments(
        ms.map(|tenth: u64| tenth * 100_000).to_vec(),
        AtomicUsize::new(0),
    )));
    let sampled = || Message::Sampled {
        stretch: Stretch {
            span_ms: 60_000,
            cpu_ms: 1,
            routes: Vec::new(),
        },
    };
    trial.service.take(sampled()).expect("the loop takes it");
    tokio::time::advance(std::time::Duration::from_secs(60)).await;
    for at in 0..3 {
        let handle = trial.service.handle();
        tokio::spawn(async move {
            // Each call names its function, so that the loop is told which reads.
            match at {
                2 => handle.read(other).await,
                _ => handle.read(one).await,
            }
        });
        let read = loop {
            match trial.inbox.recv().await.expect("the loop's channel is open") {
                read @ Message::Read(_) => break read,
                _ => continue,
            }
        };
        trial.service.take(read).expect("the loop takes it");
    }
    trial
        .service
        .take(Message::Happened {
            work,
            event: Event::Done {
                halt: call,
                result: "passed".to_string(),
            },
        })
        .expect("the loop takes it");
    trial.service.take(sampled()).expect("the loop takes it");
    tokio::time::advance(std::time::Duration::from_secs(60)).await;
    trial.service.take(sampled()).expect("the loop takes it");

    let held = kinds(&trial.path);
    assert_eq!(held.len(), 3, "{held:?}");
    let named = |suffix: &str| format!("{}::{suffix}", module_path!());
    let row = |kind: &str, things, total, longest| (kind.to_string(), things, total, longest);
    assert_eq!(
        held[1],
        [
            row("Done ci", 1, 2, 2),
            row("Sampled", 1, 0, 0),
            row(&named("one"), 2, 8, 5),
            row(&named("other"), 1, 1, 1),
        ]
    );
    let of_stretch = &kept(&trial.path)[1];
    assert_eq!((of_stretch.4, of_stretch.5), (12, 5));
    assert_eq!(held[2], [row("Sampled", 1, 0, 0)]);
}

/// A function that reads the works at the loop's time.
fn at_the_time(_: &driver::Driver, _: Time) {}

/// Another one.
fn at_the_time_too(_: &driver::Driver, _: Time) {}

/// A run of the CI that the host read for the work: what a loaded engine spends its longest time on is told apart from
/// the other runs by its source.
fn run_read(asking: &str, source: work::Source) -> Event {
    Event::Timed {
        reading: work::timed::Reading {
            asking: asking.to_string(),
            source,
            commit: "c0ffee".to_string(),
            workflow: "ci.yml".to_string(),
            again: 0,
            slice: 0,
            measure: String::new(),
            base: None,
            steps: Vec::new(),
            run: None,
            picked: None,
            jobs: Vec::new(),
            tests: Vec::new(),
            measured_slice: None,
        },
    }
}

// Reference: the schema's words on `loop_kinds`: a record of the CI is counted under the kind of run it is of
// (`Timed Fast`), and a read of the works by the name of the function that read, whether it asked for the time of the
// loop's clock too. Fails where the runs of different sources are counted together, or a read at a time is named by what
// wraps it, so that every such read is one kind.
#[tokio::test(start_paused = true)]
async fn the_records_of_the_ci_are_told_apart_by_their_source_and_reads_at_a_time_by_their_function() {
    let mut trial = Trial::open();
    let (_, work) = trial.add("Greet the user", &[]);
    // The stretch before ends here, so that what is counted after is this test's.
    let sampled = || Message::Sampled {
        stretch: Stretch {
            span_ms: 60_000,
            cpu_ms: 1,
            routes: Vec::new(),
        },
    };
    trial.service.take(sampled()).expect("the loop takes it");
    tokio::time::advance(std::time::Duration::from_secs(60)).await;
    for event in [
        run_read("run/1/round/1", work::Source::Full),
        run_read("call/1", work::Source::Fast),
        run_read("run/2/round/1", work::Source::Full),
    ] {
        trial
            .service
            .take(Message::Happened { work, event })
            .expect("the loop takes it");
    }
    for at in 0..3 {
        let handle = trial.service.handle();
        tokio::spawn(async move {
            match at {
                2 => handle.read_at(at_the_time_too).await,
                _ => handle.read_at(at_the_time).await,
            }
        });
        let read = loop {
            match trial.inbox.recv().await.expect("the loop's channel is open") {
                read @ Message::Read(_) => break read,
                _ => continue,
            }
        };
        trial.service.take(read).expect("the loop takes it");
    }
    trial.service.take(sampled()).expect("the loop takes it");

    let held = kinds(&trial.path);
    let counted: Vec<(&str, u64)> = (held.last().expect("the sample").iter())
        .map(|(kind, things, _, _)| (kind.as_str(), *things))
        .filter(|(kind, _)| kind.starts_with("Timed") || kind.starts_with(module_path!()))
        .collect();
    let named = |suffix: &str| format!("{}::{suffix}", module_path!());
    assert_eq!(
        counted,
        [
            ("Timed Fast", 1),
            ("Timed Full", 2),
            (named("at_the_time").as_str(), 2),
            (named("at_the_time_too").as_str(), 1),
        ]
    );
}

// The sampler says a stretch a minute with the processor the process used in it, from where it began. A stretch whose
// processor cannot be read is not said, and what was asked of the routes is not taken for it: the next stretch covers
// it, with the routes, so that nothing is said as zero that is not known and nothing asked is lost. Fails where a
// stretch that cannot be read is said as no processor, takes the routes, or leaves the next one covering only its own
// minute.
#[tokio::test(start_paused = true)]
async fn a_stretch_whose_processor_cannot_be_read_is_covered_by_the_next_with_what_was_asked_in_both() {
    let dir = tempfile::tempdir().expect("a directory for the store");
    let path = dir.path().join("store.sqlite");
    let (mut service, mut inbox) = open(
        &path,
        &trial_script(),
        &Arc::new(TokioClock::new(START)),
        &Arc::new(Mutex::new(BTreeSet::new())),
        (None, None, &Forks::default()),
        &Scripted::halts(),
    );
    let cpu = Readings(VecDeque::from([
        Ok(1_000),
        Ok(1_600),
        Err("no reading".to_string()),
        Ok(3_000),
    ]));
    let giving = Mutex::new(VecDeque::from([vec![asked(1)], vec![asked(2)]]));
    let handle = service.handle();
    tokio::spawn(sampling::run(
        handle,
        Box::new(cpu),
        Box::new(move || giving.lock().expect("the routes").pop_front().unwrap_or_default()),
        sampling::EVERY,
    ));
    let mut said = 0;
    while said < 2 {
        let message = inbox.recv().await.expect("the loop's channel is open");
        said += usize::from(matches!(message, Message::Sampled { .. }));
        service.take(message).expect("the loop takes it");
    }
    let begun = START.0;
    assert_eq!(
        kept(&path),
        [
            (begun + 60_000, 1, 60_000, 600, 0, 0, 1),
            (begun + 180_000, 1, 120_000, 1_400, 0, 0, 2)
        ]
    );
}

// A processor that cannot be read as the sampling begins ends it, and nothing is said: there is no reading to count
// from. The task ends at once; where it went on it would read the processor again at the next minute and fail on the
// readings it was not given.
#[tokio::test(start_paused = true)]
async fn sampling_does_not_begin_where_the_processor_cannot_be_read_at_the_start() {
    let dir = tempfile::tempdir().expect("a directory for the store");
    let (service, _inbox) = open(
        &dir.path().join("store.sqlite"),
        &trial_script(),
        &Arc::new(TokioClock::new(START)),
        &Arc::new(Mutex::new(BTreeSet::new())),
        (None, None, &Forks::default()),
        &Scripted::halts(),
    );
    let cpu = Readings(VecDeque::from([Err("no reading".to_string())]));
    sampling::run(service.handle(), Box::new(cpu), Box::new(Vec::new), sampling::EVERY).await;
}

#[tokio::test(start_paused = true)]
async fn a_stop_loses_only_the_unfinished_machine_minute_and_silence_is_not_zero() {
    let mut trial = Trial::open();
    let names = BTreeSet::from(["builder".to_string()]);
    trial.service.builders.configure(&names);
    let sample = |cpu| service::machine::Sample {
        cpu,
        threads: 8,
        load: u32::from(cpu),
        used: u64::from(cpu),
        total: 10000,
        stalled: cpu == 8000,
        wait: cpu / 2,
        read: u64::from(cpu),
        written: 2,
        free: 3,
    };
    let tick = || Message::Sampled {
        stretch: Stretch {
            span_ms: 60_000,
            cpu_ms: 1,
            routes: vec![],
        },
    };
    trial.service.builders.sample("builder", sample(8000));
    trial.service.builders.sample("builder", sample(2000));
    tokio::time::advance(std::time::Duration::from_secs(60)).await;
    trial.service.take(tick()).unwrap();
    trial.service.builders.sample("builder", sample(9000));
    tokio::time::advance(std::time::Duration::from_secs(30)).await;
    trial.restart();
    trial.service.builders.configure(&names);
    tokio::time::advance(std::time::Duration::from_secs(60)).await;
    trial.service.take(tick()).unwrap();
    let samples = store::Samples::open(&trial.path).unwrap();
    let (load, machines) = samples.minutes(0, i64::MAX as u64).unwrap();
    assert_eq!(load.len(), 2);
    let row = [
        load[0][0], 5000, 8000, 5000, 8, 8000, 10000, 1, 2500, 4000, 5000, 2, 3, 2,
    ];
    assert_eq!(machines[0].rows, [row]);
}
