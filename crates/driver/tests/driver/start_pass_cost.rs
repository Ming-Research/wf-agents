//! Measures what the start's added pass takes, against what the start spends reading the same work from the store
//! (research/flow-versions/start-pass-cost.md). Kept for one run, which reports the numbers by failing, and then reverted.

use std::hint::black_box;
use std::time::Instant;

use decide::run::Failure;
use store::Storage;

use super::outage::fails;
use super::*;

/// The median, the lowest and the highest of these times, in milliseconds.
fn spread(mut times: Vec<f64>) -> String {
    times.sort_by(|a, b| a.partial_cmp(b).expect("times are numbers"));
    format!(
        "{:.3} ms ({:.3}, {:.3})",
        times[times.len() / 2],
        times[0],
        times[times.len() - 1]
    )
}

#[test]
fn measure_the_start_pass() {
    let mut report = String::new();
    for n in [20_usize, 100, 200] {
        let mut h = H::new();
        h.checking = false;
        let (_, a) = h.add_let_on(new_item("a", &[], "plain"));
        for _ in 0..n {
            fails(&mut h, a, Failure::Other, None);
            h.let_on(a);
        }
        h.through(a);
        let d = h.d();
        let kept = d.work(a).expect("the work is there");
        let (everything, stops) = (d.everything_spans().to_vec(), d.stop_spans());
        let clock = Time(h.clock);
        let mut spans_time = Vec::new();
        let mut outside = Vec::new();
        for _ in 0..9 {
            let begun = Instant::now();
            outside = d.outside_spans();
            spans_time.push(begun.elapsed().as_secs_f64() * 1000.0);
        }
        let latest = kept.work.kept_time.last().expect("the work kept its time");
        let (mut pass, mut load) = (Vec::new(), Vec::new());
        for _ in 0..9 {
            let begun = Instant::now();
            let stretches = driver::time::stretches(&kept, &everything, &stops, &outside, Vec::new(), clock);
            black_box(stretches == latest.stretches);
            pass.push(begun.elapsed().as_secs_f64() * 1000.0);
            let begun = Instant::now();
            black_box(h.reader.load(a).expect("the work loads"));
            load.push(begun.elapsed().as_secs_f64() * 1000.0);
        }
        report += &format!(
            "n={n}: moments {}, stretches {}; pass {}; load {}; shared spans of all works (once a start) {}\n",
            kept.work.moments.len(),
            latest.stretches.len(),
            spread(pass),
            spread(load),
            spread(spans_time),
        );
    }
    panic!("measured:\n{report}");
}
