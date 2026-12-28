//! The line a history gives, drawn as `2 × x − median`, x the largest value left once the top one in twenty of the
//! values (at least one) is set aside; and the line of the slowest test of each merged check. The expected values come
//! from the formula as the owner's answer to the question `the-formula` states it and from the decision
//! `a-line-comes-from-the-history-of-its-kind` (too few values, none), worked out here in another way than the
//! crate's: values sorted largest first, the top ones dropped by count.

use std::collections::BTreeMap;

use driver::history::line;
use driver::timed::{History, Merge};
use store::WorkNumber;

/// `n` values, none negative, the same each time they are asked for: from a fixed linear congruential generator.
fn values(n: usize, seed: u64) -> Vec<f64> {
    let mut state = seed;
    (0..n)
        .map(|_| {
            state = state
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            ((state >> 33) % 997 + 1) as f64
        })
        .collect()
}

fn median(values: &[f64]) -> f64 {
    let mut up = values.to_vec();
    up.sort_by(|a, b| a.partial_cmp(b).expect("no value is not a number"));
    let n = up.len();
    if n % 2 == 1 {
        up[n / 2]
    } else {
        (up[n / 2 - 1] + up[n / 2]) / 2.0
    }
}

/// How many of `n` values are set aside: one in twenty, rounded up, and never the only value of a history of one.
fn set_aside(n: usize) -> usize {
    n.div_ceil(20).max(1).min(n.saturating_sub(1))
}

/// The line as the formula says it, the values taken largest first.
fn reference(values: &[f64]) -> f64 {
    let mut down = values.to_vec();
    down.sort_by(|a, b| b.partial_cmp(a).expect("no value is not a number"));
    2.0 * down[set_aside(values.len())] - median(values)
}

#[test]
fn a_line_is_twice_the_largest_value_left_of_the_history_less_its_median_for_every_length_of_history() {
    for n in 1..=130 {
        for seed in [1, 7, 99] {
            let history = values(n, seed);
            assert_eq!(
                line(&history),
                Some(reference(&history)),
                "{n} values, seed {seed}: {history:?}"
            );
        }
    }
}

#[test]
fn the_values_set_aside_move_no_line_however_far_out_they_are_and_the_next_one_moves_it() {
    for n in 20..=130 {
        let history = values(n, 3);
        let line_of_it = line(&history).expect("a line");
        let aside = set_aside(n);
        // Make the largest `aside` values extreme, whichever they are.
        let mut order: Vec<usize> = (0..n).collect();
        order.sort_by(|a, b| history[*b].partial_cmp(&history[*a]).expect("numbers"));
        let mut raised = history.clone();
        for place in &order[..aside] {
            raised[*place] = 1.0e9;
        }
        assert_eq!(
            line(&raised),
            Some(line_of_it),
            "{n} values, the top {aside} made extreme"
        );
        // The one after them is not set aside: made extreme, it lifts the line.
        raised[order[aside]] = 1.0e9;
        assert!(
            line(&raised).expect("a line") > line_of_it,
            "{n} values: the value after the top {aside} is part of the line"
        );
    }
}

#[test]
fn a_line_of_three_values_or_more_stands_at_the_median_or_past_it() {
    for n in 3..=130 {
        for seed in [2, 11, 41] {
            let history = values(n, seed);
            let line = line(&history).expect("a line");
            assert!(
                line >= median(&history),
                "{n} values, seed {seed}: the line {line} is under their median"
            );
        }
    }
}

/// The line of the slowest test of each of the latest `samples` of these merged checks.
fn test_time(checks: &[Merge], samples: usize) -> Option<f64> {
    History::of(samples, checks.to_vec()).test_time()
}

fn merge(work: u64, tests: &[u64]) -> Merge {
    Merge {
        work: WorkNumber(work),
        time: Some(work::Time(work)),
        jobs: BTreeMap::new(),
        workflows: BTreeMap::new(),
        tests: (tests.iter().enumerate())
            .map(|(n, millis)| (work::timed::NamedTest::of("unit", &format!("t{n}")), *millis))
            .collect(),
        machines: BTreeMap::new(),
    }
}

#[test]
fn a_tests_stop_is_not_drawn_from_fewer_values_than_it_asks_for_where_a_check_read_no_test() {
    // Nineteen merged checks, one value to each, but one check read no test's time: eighteen values, which the
    // decision says give no line where nineteen are asked for.
    let mut checks: Vec<Merge> = (1..=19).map(|n| merge(n, &[100 * n, 50])).collect();
    assert!(test_time(&checks, 19).is_some(), "nineteen values give a line");
    checks[9].tests.clear();
    assert_eq!(
        test_time(&checks, 19),
        None,
        "too few values, none: only eighteen checks have a slowest test"
    );
}

#[test]
fn a_tests_stop_is_the_same_whichever_checks_before_the_latest_ones_were_slow() {
    // Only the latest `samples` checks are the history: a slow check before them is no part of the line.
    let mut checks: Vec<Merge> = (1..=24).map(|n| merge(n, &[100 * (n % 5 + 1), 50])).collect();
    let line_of_latest = test_time(&checks, 19);
    assert!(line_of_latest.is_some());
    checks[2]
        .tests
        .insert(work::timed::NamedTest::of("unit", "slow"), 9_000_000);
    assert_eq!(test_time(&checks, 19), line_of_latest);
}
