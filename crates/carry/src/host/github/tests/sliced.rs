//! A measurement run in slices on the GitHub host: the next slice runs the rounds after the last for the pieces still
//! measured, may take what the slices before it left of the measurement's time, and asks for its turn on the machine
//! anew; a slice that fails ends the measurement as the slices before it left it; a request given again reads each
//! slice's run and asks for none; and the result says why it stopped, the resolution each deciding metric was judged
//! by, and why a comparison has no interval.

use std::collections::BTreeMap;
use std::ops::RangeInclusive;

use driver::load::Seen;
use store::{HoldEnd, MachineHold};

use super::fast::{FASTER, TWIN, hosted, measured, measuring, timings, uploaded};
use super::*;
use crate::host::Named;

/// A head whose requests a second are 3 in a hundred off the base's at most and 1 in a hundred off in four rounds of
/// six: its interval of 6 rounds holds 1 and reaches past 2 in a hundred, and that of 12 lies within it.
const WIDE: [f64; 6] = [145500.0, 154500.0, 148500.0, 151500.0, 150000.0, 150000.0];

/// What `bench.csv` of a slice holds for these rounds: of each piece, a row of each side, the base's requests a second
/// 150,000, the twin's about it, and the head's as the piece gives them in each round of 6 running; the 99th
/// percentile 0.31 ms and the head's 0.29; every run a tenth of a second.
fn bench(rounds: RangeInclusive<u32>, pieces: &[(&str, [f64; 6])]) -> String {
    let mut text = "side,round,piece,took,rps,p99_ms\n".to_string();
    for round in rounds {
        let at = ((round - 1) % 6) as usize;
        for (piece, head) in pieces {
            text.push_str(&format!("base,{round},{piece},0.1,150000,0.31\n"));
            text.push_str(&format!("twin,{round},{piece},0.1,{},0.31\n", TWIN[at]));
            text.push_str(&format!("head,{round},{piece},0.1,{},0.29\n", head[at]));
        }
    }
    text
}

/// `compare` with an hour for all its slices together.
pub(super) fn for_an_hour(config: &mut Config) {
    measuring(config);
    let ci = config.ci.as_mut().expect("a declaration");
    ci.measure.get_mut("compare").expect("declared").too_long = "1h".to_string();
}

/// Has the runs of `compare` on the commit measure in two slices: the first, whose job passed in 4 seconds, six rounds
/// of `set`, whose head is told apart at once, and of `get`, which goes on; the second, whose jobs are `second`, rounds
/// 7 to 12 of `get`, within the resolution after them.
pub(super) fn in_two_slices(hub: &Hub, head: &str, second: Vec<Check>) {
    let first = bench(1..=6, &[("set", FASTER), ("get", WIDE)]);
    hub.github().of_workflow_in_turn(
        "measure.yml",
        head,
        vec![
            (
                vec![Check {
                    took: Some(4),
                    ..passed("bench")
                }],
                Some(("measurement", uploaded(&first))),
            ),
            (
                second,
                Some(("measurement", uploaded(&bench(7..=12, &[("get", WIDE)])))),
            ),
        ],
    );
}

/// The slice each run asked for was given, in the order asked: the input `slice` of `compare`, `{first} {rounds}
/// {pieces}`.
fn slices_asked(hub: &Hub) -> Vec<String> {
    (hub.dispatched().into_iter())
        .filter_map(|asked| match asked {
            Asked::Dispatch { inputs, .. } => inputs.into_iter().find(|(name, _)| name == "slice"),
            _ => None,
        })
        .map(|(_, value)| value)
        .collect()
}

/// What was said through the channel: the readings of the runs, and the turns on the machine as each ended.
fn readings_and_turns(
    heard: &mut tokio::sync::mpsc::UnboundedReceiver<service::Message>,
) -> (Vec<work::Reading>, Vec<MachineHold>) {
    let (mut readings, mut turns) = (Vec::new(), Vec::new());
    while let Ok(message) = heard.try_recv() {
        match message {
            service::Message::Happened {
                event: engine::Event::Timed { reading },
                ..
            } => readings.push(reading),
            service::Message::Machine {
                seen: Seen::Held(hold), ..
            } => turns.push(hold),
            _ => {}
        }
    }
    (readings, turns)
}

impl Hub {
    /// What the call of `run_tests` says, these measurements named.
    async fn asked_as(&self, named: &Named, call: Asking, stop: &mut Stop) -> String {
        let place = self.place();
        (self
            .host
            .run_tests(&branch(&place), named, call, &Mutex::new(()), stop)
            .await)
            .map_err(|failed| failed.why)
            .expect("the call ran")
            .expect("nothing stopped it")
    }
}

// After the first slice, a piece told apart is measured no more and one that goes on is measured alone in rounds 7 to
// 12, by a run of its own asked for with a call of its own; its comparison is then judged on 12 rounds and the other's
// keeps the 6 of the look that ended it. Each slice is a reading of its own, told apart by its number, and takes a turn
// of its own on the machine. Fails where the second run measures every piece again, starts from round 1, is not asked
// for, or is kept as the first. Milliseconds alone; the one test of a second slice that runs.
#[tokio::test]
async fn a_piece_that_goes_on_after_the_first_slice_is_measured_alone_in_the_next_rounds_by_a_run_of_its_own() {
    let hub = Hub::new().with(for_an_hour);
    let head = hub.committed().await;
    in_two_slices(&hub, &head, vec![passed("bench")]);
    let call = hub.call();
    let (mut stop, mut heard) = hosted(call, &[]);
    let said = hub.asked_as(&measured(&["compare"]), call, &mut stop).await;
    assert_eq!(slices_asked(&hub), ["1 6 ", "7 6 get"]);
    let calls: Vec<String> = (hub.dispatched().into_iter())
        .filter_map(|asked| match asked {
            Asked::Dispatch { inputs, .. } => inputs.into_iter().find(|(name, _)| name == "call"),
            _ => None,
        })
        .map(|(_, value)| value)
        .collect();
    assert_ne!(calls[0], calls[1], "each slice is a run of its own");
    assert!(
        said.contains("in 2 slice(s), to 12 rounds: every job of every slice passed."),
        "{said}"
    );
    assert!(said.contains("It held the machine 14900k in 2 turn(s), "), "{said}");
    assert!(said.contains("It stopped because every piece ended."), "{said}");
    assert!(
        said.contains(
            "- set, `rps`, head over base, 6 rounds: medians 161000.5 over 150000 requests/s; +7.33 to +7.33; higher\n"
        ),
        "{said}"
    );
    assert!(
        said.contains(
            "- get, `rps`, head over base, 12 rounds: medians 150000 over 150000 requests/s; -1.00 to +1.00; within 2 \
             in a hundred\n"
        ),
        "{said}"
    );
    assert!(
        said.contains(
            "- get, `rps`, twin over base, 12 rounds: medians 150000 over 150000 requests/s; -0.03 to +0.03; the twin: \
             its interval holds 1\n"
        ),
        "{said}"
    );
    assert!(
        said.contains(
            "The jobs of slice 2, rounds 7 to 12 of get (https://github.example/actions/runs/1001):\n- bench: passed"
        ),
        "{said}"
    );
    assert!(said.contains("Slice 1, 36 rows:"), "{said}");
    assert!(said.contains("Slice 2, 18 rows:"), "{said}");
    let (readings, turns) = readings_and_turns(&mut heard);
    let slices: Vec<(&str, u32)> = (readings.iter())
        .map(|reading| (reading.measure.as_str(), reading.slice))
        .collect();
    assert_eq!(slices, [("compare", 0), ("compare", 1)]);
    assert_eq!(turns.len(), 2, "{turns:?}");
    assert!(
        (turns.iter()).all(|turn| turn.began.is_some() && turn.how == HoldEnd::Finished),
        "{turns:?}"
    );
}

// A piece that ended unresolved at a look before the last does not make the measurement stop for time: after the first
// slice the costly piece, whose rounds take 3 seconds against the cheap one's 0.3, ends unresolved, as no slice of it
// fits; the cheap one runs on alone and ends within its resolution after 12 rounds; and the measurement stopped
// because every piece ended. Fails where any piece that ended unresolved is taken for why it stopped. Milliseconds
// alone; the one test of why a measurement stopped where a piece ended for time before its last look.
#[tokio::test]
async fn a_piece_ended_unresolved_before_the_last_look_leaves_the_measurement_stopped_because_every_piece_ended() {
    let hub = Hub::new().with(measuring);
    let head = hub.committed().await;
    // The first slice's job took 35 seconds of the minute its slices may take: 19.8 of its rounds and 15.2 beside them.
    // Of the 25 left, a slice of the cheap piece alone, 15.2 + 6 * 0.3 = 17, fits, and one of the costly piece,
    // 15.2 + 6 * 3 = 33.2, does not. The second slice's job takes the 17.
    let first = bench(1..=6, &[("cheap", WIDE), ("costly", WIDE)]).replace(",costly,0.1,", ",costly,1,");
    let second = bench(7..=12, &[("cheap", WIDE)]);
    hub.github().of_workflow_in_turn(
        "measure.yml",
        &head,
        vec![
            (
                vec![Check {
                    took: Some(35),
                    ..passed("bench")
                }],
                Some(("measurement", uploaded(&first))),
            ),
            (
                vec![Check {
                    took: Some(17),
                    ..passed("bench")
                }],
                Some(("measurement", uploaded(&second))),
            ),
        ],
    );
    let call = hub.call();
    let (mut stop, _heard) = hosted(call, &[]);
    let said = hub.asked_as(&measured(&["compare"]), call, &mut stop).await;
    assert_eq!(slices_asked(&hub), ["1 6 ", "7 6 cheap"]);
    let costly = (said.lines())
        .find(|line| line.starts_with("- costly, `rps`, head over base, "))
        .expect("the costly piece's line");
    assert!(
        costly.contains(", 6 rounds: ") && costly.contains("not told apart when the time ran out"),
        "{costly}"
    );
    assert!(
        said.contains(
            "- cheap, `rps`, head over base, 12 rounds: medians 150000 over 150000 requests/s; -1.00 to +1.00; within \
             2 in a hundred\n"
        ),
        "{said}"
    );
    assert!(said.contains("It stopped because every piece ended."), "{said}");
}

// The second slice may take only what the first left of the time the declaration gives the slices together: with 7
// seconds for all and 4 taken by the first slice's job, its run is cancelled after 3 seconds, not 7, and said so, and
// the measurement ends with the comparisons as the first slice left them. Fails where each slice is given the whole
// time. The 3 seconds pass on the stopped clock, which the wait looks at each millisecond of, so they are kept as few
// as let the second slice, of about 2.2 seconds, begin; the one test of the time a later slice may take.
#[tokio::test]
async fn a_later_slice_may_take_only_what_the_slices_before_it_left_of_the_measurements_time() {
    let hub = Hub::new().with(measuring).with(|config| {
        let ci = config.ci.as_mut().expect("a declaration");
        ci.measure.get_mut("compare").expect("declared").too_long = "7s".to_string();
    });
    let head = hub.committed().await;
    in_two_slices(&hub, &head, vec![check("bench", Outcome::Pending)]);
    hub.github().runs_go_on_after(1);
    let asked = measured(&["compare"]);
    let (said, ()) = tokio::join!(hub.named_check(&asked), stopped_once_asked(&hub, 2));
    tokio::time::resume();
    let said = said.expect("said").expect("run");
    assert!(
        said.contains(
            "What slice 2 measured is not known, and the engine reads no log to guess it: the run did not complete \
             within 3 seconds, the time it may take, and the engine cancelled it."
        ),
        "{said}"
    );
    assert!(
        said.contains(
            "It stopped because the run of slice 2 was cancelled by the engine for taking longer than what was left \
             of the time its slices may take together."
        ),
        "{said}"
    );
    assert!(
        said.contains(
            "- get, `rps`, head over base, 6 rounds: medians 150000 over 150000 requests/s; -3.00 to +3.00; not yet \
             told apart when the measurement stopped\n"
        ),
        "{said}"
    );
    assert!(said.contains("in 2 slice(s), to 6 rounds"), "{said}");
    assert!(hub.github().asked().contains(&Asked::Cancel(1001)));
}

// A slice whose job failed ends the measurement: no further slice is asked for, the comparisons are those the slices
// before it judged, and the result names the slice and how it ended. Fails where the failed slice's rows are judged or
// another slice is asked for. Milliseconds alone; the one test of a later slice that failed.
#[tokio::test]
async fn a_slice_whose_job_failed_ends_the_measurement_as_the_slices_before_it_left_it() {
    let hub = Hub::new().with(for_an_hour);
    let head = hub.committed().await;
    in_two_slices(
        &hub,
        &head,
        vec![check("bench", Outcome::Failed("failure".to_string()))],
    );
    let said = hub.named_check(&measured(&["compare"])).await.unwrap().expect("run");
    assert_eq!(hub.dispatched().len(), 2);
    assert!(said.contains("not every job passed, as the jobs below say"), "{said}");
    assert!(
        said.contains("It stopped because the run of slice 2 finished and a job of it did not pass."),
        "{said}"
    );
    assert!(
        said.contains(
            "- get, `rps`, head over base, 6 rounds: medians 150000 over 150000 requests/s; -3.00 to +3.00; not yet \
             told apart when the measurement stopped\n"
        ),
        "{said}"
    );
    assert!(said.contains("Slice 2, 18 rows:"), "what it wrote is given: {said}");
}

// While one measurement is between two slices, another work's measurement that waited for the machine takes it before
// the first's second slice: the turn goes to the first in line, and a slice asks for its turn anew. Fails where a
// measurement keeps its turn from one slice to the next. The second request is let go on once it says it waits for
// the machine; the one test of the turns between slices.
#[tokio::test]
async fn a_measurement_that_waits_for_the_machine_takes_it_between_two_slices_of_another() {
    let machines = super::machines();
    let shared = |config: &mut Config| config.machines = machines.clone();
    let firn = Hub::new().with(for_an_hour).with(shared).sharing();
    let whitefoot = Hub::new().with(measuring).with(shared).sharing();
    let firn_head = firn.committed().await;
    let whitefoot_head = whitefoot.committed().await;
    in_two_slices(&firn, &firn_head, vec![passed("bench")]);
    whitefoot.github().of_workflow(
        "measure.yml",
        &whitefoot_head,
        vec![passed("bench")],
        Some(("measurement", timings())),
    );
    firn.github().runs_go_on();
    whitefoot.github().runs_go_on();
    let asked = measured(&["compare"]);
    let (to, mut came) = tokio::sync::mpsc::unbounded_channel();
    let reply = service::CallReply::new(WORK, HaltId(77), to);
    let saying = reply.saying();
    let held: Held<u8, service::CallReply> = Held::new();
    let mut stop = held.hold(1, reply).expect("held").saying(saying);
    let place = whitefoot.place();
    let on = branch(&place);
    let repository = Mutex::new(());
    let whitefoot_asks = whitefoot
        .host
        .run_tests(&on, &asked, whitefoot.call(), &repository, &mut stop);
    let (firn_said, whitefoot_said) = tokio::join!(firn.named_check(&asked), async {
        until("firn's first slice", || firn.dispatched().len() == 1).await;
        tokio::pin!(whitefoot_asks);
        let waits = async {
            loop {
                match came.recv().await {
                    Some(service::Message::Along {
                        along: Some(service::Along::WaitsForMachine { .. }),
                        ..
                    }) => break,
                    Some(_) => {}
                    None => panic!("whitefoot's request said nothing more"),
                }
            }
        };
        tokio::select! {
            _ = &mut whitefoot_asks => panic!("whitefoot measured beside firn"),
            () = waits => {}
        }
        firn.github().finish_runs();
        tokio::select! {
            _ = &mut whitefoot_asks => panic!("whitefoot's run goes on"),
            () = until("whitefoot's run", || whitefoot.dispatched().len() == 1) => {}
        }
        assert_eq!(
            firn.dispatched().len(),
            1,
            "firn's second slice waits for the turn whitefoot took first"
        );
        whitefoot.github().finish_runs();
        let said = whitefoot_asks.await;
        until("firn's second slice", || firn.dispatched().len() == 2).await;
        firn.github().finish_runs();
        said
    });
    let firn_said = firn_said.unwrap().expect("read");
    assert!(firn_said.contains("in 2 turn(s)"), "{firn_said}");
    assert!(
        firn_said.contains("It stopped because every piece ended."),
        "{firn_said}"
    );
    let whitefoot_said = whitefoot_said.unwrap().expect("read");
    assert!(whitefoot_said.contains("Slice 1, 18 rows:"), "{whitefoot_said}");
}

// A request given again after two slices ran reads each slice's run by its call and asks for none: the same rows give
// the same next slice, so its comparisons, how each ended and why it stopped are as before, and it says of the slices
// read again that their runs were on the machine already, which they took no turn for. Fails where a slice is asked for
// again or judged otherwise. Milliseconds alone; the one test of a measurement of several slices given again.
#[tokio::test]
async fn a_request_given_again_after_two_slices_ran_asks_for_no_run_and_judges_them_as_before() {
    let hub = Hub::new().with(for_an_hour).sharing();
    let head = hub.committed().await;
    in_two_slices(&hub, &head, vec![passed("bench")]);
    let asked = measured(&["compare"]);
    let call = hub.call();
    let said = hub.asked_as(&asked, call, &mut Stop::never()).await;
    assert_eq!(hub.dispatched().len(), 2);
    let again = hub.asked_as(&asked, call, &mut Stop::never()).await;
    assert_eq!(hub.dispatched().len(), 2, "no run is asked for again");
    let judged = |said: &str| -> String {
        let from = said.find("It stopped because").expect("why it stopped");
        let to = said.find("The jobs of slice 1").expect("the jobs");
        said[from..to].to_string()
    };
    assert_eq!(judged(&again), judged(&said));
    assert!(
        judged(&said).contains("get, `rps`, head over base, 12 rounds"),
        "{said}"
    );
    assert!(said.contains("in 2 turn(s)"), "{said}");
    assert!(
        again.contains(
            "The runs of slice(s) 1, 2 were on the machine 14900k already when they were asked for, so they took no \
             turn, and how long they held it is not known. It stopped because every piece ended."
        ),
        "{again}"
    );
    assert!(!again.contains("turn(s)"), "{again}");
}

// The result says once for each metric that decides the resolution its comparisons were judged by, and where the
// request set it, that the request did and what the declaration gives: a request that sets none is judged by the
// declaration's; one that sets a coarser one for a metric the declaration gives one is judged by it; and one that sets
// one for a metric the declaration only reports has it decide, by the resolution set. Milliseconds alone; the one test
// of a resolution a request sets.
#[tokio::test]
async fn the_result_says_once_for_each_deciding_metric_the_resolution_it_was_judged_by_and_who_set_it() {
    let hub = Hub::new().with(measuring);
    let head = hub.committed().await;
    hub.github().of_workflow(
        "measure.yml",
        &head,
        vec![passed("bench")],
        Some(("measurement", timings())),
    );
    let set = |metric: &str, part: f64| {
        let mut asked = measured(&["compare"]);
        asked.measure[0].resolution = BTreeMap::from([(metric.to_string(), flow::agents::Resolution(part))]);
        asked
    };
    let declared = "`rps` is judged to 2 in a hundred of the reference's value, as the declaration gives it.";
    let said = hub.named_check(&measured(&["compare"])).await.unwrap().expect("run");
    assert!(said.contains(declared), "{said}");
    assert_eq!(said.matches("is judged to").count(), 1, "{said}");
    let said = hub.named_check(&set("rps", 0.05)).await.unwrap().expect("run");
    assert!(
        said.contains(
            "`rps` is judged to 5 in a hundred of the reference's value, as the request set it; the declaration gives \
             2."
        ),
        "{said}"
    );
    assert_eq!(said.matches("is judged to").count(), 1, "{said}");
    let said = hub.named_check(&set("p99_ms", 0.1)).await.unwrap().expect("run");
    assert!(said.contains(declared), "{said}");
    assert!(
        said.contains(
            "`p99_ms` is judged to 10 in a hundred of the reference's value, as the request set it; the declaration \
             gives it none, and reports it only."
        ),
        "{said}"
    );
    assert!(
        said.contains("- set, `p99_ms`, head over base, 6 rounds: medians 0.29 over 0.31 ms; -6.45 to -6.45; lower\n"),
        "{said}"
    );
    assert!(
        said.contains("2 of the 2 comparisons that decide ended higher or lower"),
        "{said}"
    );
}

// A piece ended for time says the rounds its estimate needs and the time they would take, in the words `state_beyond`
// and `state_unresolved` of `flow/agents/tools/run_tests.toml`, and the measurement says it stopped for time: the
// first slice's job takes the whole minute its slices may take, so no slice fits; `near`, whose estimate is 6 rounds,
// ends unresolved, and `far`, whose estimate is 762 rounds, ends beyond. The estimates are what the research's script
// gives these ratios (`e2` of `research/measurement-rounds-by-data.py`, run on them), and the time is the rounds still
// to run at 0.3 seconds a round, the three sides' tenths. Milliseconds alone; the one test that reads the two words of
// a piece ended for time whole.
#[tokio::test]
async fn a_piece_ended_for_time_says_the_rounds_its_estimate_needs_and_their_time() {
    let hub = Hub::new().with(measuring);
    let head = hub.committed().await;
    let far = [120000.0, 180000.0, 135000.0, 165000.0, 127500.0, 172500.0];
    hub.github().of_workflow(
        "measure.yml",
        &head,
        vec![passed("bench")],
        Some(("measurement", uploaded(&bench(1..=6, &[("far", far), ("near", WIDE)])))),
    );
    let said = hub.named_check(&measured(&["compare"])).await.unwrap().expect("run");
    assert!(
        said.contains(
            "- far, `rps`, head over base, 6 rounds: medians 150000 over 150000 requests/s; -20.00 to +20.00; ended for \
             time: it needs about 762 rounds, 226 seconds more, far more than the time left allows\n"
        ),
        "{said}"
    );
    assert!(
        said.contains(
            "- near, `rps`, head over base, 6 rounds: medians 150000 over 150000 requests/s; -3.00 to +3.00; not told \
             apart when the time ran out: it needs about 6 rounds, 0 seconds more\n"
        ),
        "{said}"
    );
    assert!(
        said.contains(
            "It stopped because a further slice would not end within the 0 seconds left of the 60 seconds its slices \
             may take together."
        ),
        "{said}"
    );
}

// A reported metric whose reference's value is not above zero in some rounds has no ratio of them: with the base's 99th
// percentile 0 in two of six rounds, its comparison gives its two medians and no interval, and says how many rounds gave
// a ratio and how many did not, while the deciding metric is judged as ever. Fails where a zero is divided by or the
// rounds without a ratio are not said. Milliseconds alone; the one test of the words of a comparison with no interval.
#[tokio::test]
async fn a_reported_comparison_with_rounds_of_no_ratio_gives_its_medians_and_why_it_has_no_interval() {
    let hub = Hub::new().with(measuring);
    let head = hub.committed().await;
    let rows = (bench(1..=6, &[("set", FASTER)]))
        .replacen("base,1,set,0.1,150000,0.31", "base,1,set,0.1,150000,0", 1)
        .replacen("base,2,set,0.1,150000,0.31", "base,2,set,0.1,150000,0", 1);
    hub.github().of_workflow(
        "measure.yml",
        &head,
        vec![passed("bench")],
        Some(("measurement", uploaded(&rows))),
    );
    let said = hub.named_check(&measured(&["compare"])).await.unwrap().expect("run");
    assert!(
        said.contains(
            "- set, `p99_ms`, head over base, 6 rounds: medians 0.29 over 0.31 ms; no interval, as 4 of its 6 rounds \
             gave a ratio, the reference's value not above zero in 2 and an interval needs 6; reported, deciding \
             nothing\n"
        ),
        "{said}"
    );
    assert!(
        said.contains(
            "- set, `rps`, head over base, 6 rounds: medians 161000.5 over 150000 requests/s; +7.33 to +7.33; higher\n"
        ),
        "{said}"
    );
}
