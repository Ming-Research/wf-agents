//! The engine's measure of its own load: how long the loop was busy is told by a stopwatch that does not jump and is
//! summed in nanoseconds, a stretch is said to the loop with the processor the process used, and what is said is kept
//! with the time the loop's clock gives and the launch it runs for.

use std::collections::{BTreeSet, VecDeque};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use rusqlite::Connection;
use service::sampling::{self, Cpu, Stretch};
use service::{Message, Scripted, Stopwatch, TokioClock};
use store::RouteSample;

use crate::works::{Forks, START, Trial, open, trial_script};

/// A stopwatch that moves on by the same step each time it is read.
struct Stepping {
    step: u64,
    at: AtomicU64,
}

impl Stopwatch for Stepping {
    fn nanos(&self) -> u64 {
        self.at.fetch_add(self.step, Ordering::SeqCst)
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
// milliseconds: three things that took 0.7 ms each were busy for 2 ms (2.1), whichever way each was rounded; the longest
// of them is 0 ms. The sample is kept with the time of the loop's clock, the launch the loop runs for, the stretch and
// the processor it was given, and the requests of its routes. Fails where each thing's time is made milliseconds first
// (0 or 3 in all), or where the sample is kept with the wrong launch or without its routes.
#[test]
fn a_sample_is_kept_with_how_long_the_loop_was_busy_summed_from_each_thing_it_took() {
    let mut trial = Trial::open();
    trial.service.set_stopwatch(Arc::new(Stepping {
        step: 700_000,
        at: AtomicU64::new(0),
    }));
    for _ in 0..3 {
        trial
            .service
            .take(Message::MainUnread {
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
        (1, 60_000, 1_500, 2, 0, 4)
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
        &Scripted::calls(),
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
        &Scripted::calls(),
    );
    let cpu = Readings(VecDeque::from([Err("no reading".to_string())]));
    sampling::run(service.handle(), Box::new(cpu), Box::new(Vec::new), sampling::EVERY).await;
}
