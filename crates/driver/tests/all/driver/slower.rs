//! How long the tests of a check before a merge took, judged by the history of the machine they ran on: the sum of the
//! tests a check shares with each of the machine's last merged checks, against 1.7 times the median of those checks'
//! sums. The expectations come from the rule as the item states it (the machine's last 20 checks, the tests every one of
//! them has, 19 checks to judge, a strict line of 1.7 times the median) and from the definition of a median, never from
//! the code's own output.

use std::collections::BTreeMap;

use driver::timed::{self, Judged, Merge};
use store::WorkNumber;
use work::timed::{MachineName, NamedTest};

/// A merged check whose tests, each given as its name, the machine it ran on and its time, all passed.
fn check(work: u64, rows: &[(&str, Option<&str>, u64)]) -> Merge {
    let mut tests = BTreeMap::new();
    let mut machines = BTreeMap::new();
    for (name, machine, millis) in rows {
        let key = NamedTest::of("unit", name);
        tests.insert(key, *millis);
        if let Some(machine) = machine {
            machines.insert(key, MachineName::of(machine));
        }
    }
    Merge {
        work: WorkNumber(work),
        time: None,
        jobs: BTreeMap::new(),
        workflows: BTreeMap::new(),
        tests,
        machines,
    }
}

/// The checks of machine `m`, each with the one test `t` at the given time, the earliest first.
fn of_t(times: &[u64]) -> Vec<Merge> {
    (times.iter().enumerate())
        .map(|(i, millis)| check(i as u64 + 1, &[("t", Some("m"), *millis)]))
        .collect()
}

fn judge(history: &[Merge], now: &Merge) -> Judged {
    timed::slower(&timed::suites(history, 19), now)
}

// Reference: the item's rule: the median is of the machine's last 20 merged checks, so a check older than those twenty
// does not move it. Forty checks, the first twenty very slow: judged by all forty the median would be about 5,100 ms and
// a sum of 180 ms would pass; judged by the last twenty it is 100 ms, whose line is 170 ms.
#[test]
fn only_the_last_twenty_checks_of_a_machine_set_the_median() {
    let mut times = vec![5000; 20];
    times.extend([100; 20]);
    let history = of_t(&times);
    let judged = judge(&history, &check(99, &[("t", Some("m"), 180)]));
    assert_eq!(judged.slower.len(), 1, "{judged:?}");
    let slower = &judged.slower[0];
    assert_eq!((slower.median, slower.line, slower.checks), (100, 170, 20));
}

// Reference: the definition of a median: of an even count, the mean of the two middle values. Twenty checks of 100 and
// 200 ms in halves have the median 150 ms, so the line is 255 ms, and a check is past it only above 255 ms, not at it.
#[test]
fn the_median_of_an_even_count_is_the_mean_of_the_middle_two_and_the_line_is_strict() {
    let mut times = vec![100; 10];
    times.extend([200; 10]);
    let history = of_t(&times);
    assert_eq!(judge(&history, &check(99, &[("t", Some("m"), 255)])), Judged::default());
    let judged = judge(&history, &check(99, &[("t", Some("m"), 256)]));
    assert_eq!(judged.slower.len(), 1, "{judged:?}");
    assert_eq!((judged.slower[0].median, judged.slower[0].line), (150, 255));
}

// Reference: the item: a machine is judged from 19 merged checks of its own, and by as many as it has up to 20. Nineteen
// are judged, by all nineteen; eighteen are not.
#[test]
fn a_machine_is_judged_from_nineteen_checks_by_all_it_has() {
    let slow = check(99, &[("t", Some("m"), 500)]);
    let judged = judge(&of_t(&[100; 19]), &slow);
    assert_eq!(judged.slower.len(), 1, "{judged:?}");
    assert_eq!(judged.slower[0].checks, 19);
    let judged = judge(&of_t(&[100; 18]), &slow);
    assert!(judged.slower.is_empty(), "{judged:?}");
    assert_eq!(judged.unjudged.len(), 1, "{judged:?}");
    assert_eq!(judged.unjudged[0].checks, 18);
}

// Reference: the item: the history is of the machine the tests ran on, and nothing of another's is in it, even for a test
// of the same name. The same test is 100 ms on machine `a` and 5,000 ms on machine `b`; 100 ms on `b` is far under its
// own history and passes, 180 ms on `a` is over its own and does not, and the other machine's history changes neither.
#[test]
fn the_same_test_is_judged_by_the_history_of_its_own_machine_only() {
    let mut history: Vec<Merge> = (1..=20).map(|n| check(n, &[("t", Some("a"), 100)])).collect();
    history.extend((21..=40).map(|n| check(n, &[("t", Some("b"), 5000)])));
    let on_a = judge(&history, &check(99, &[("t", Some("a"), 180)]));
    assert_eq!(on_a.slower.len(), 1, "{on_a:?}");
    assert_eq!(on_a.slower[0].machine, "a");
    let on_b = judge(&history, &check(99, &[("t", Some("b"), 100)]));
    assert_eq!(on_b, Judged::default());
    let mixed = judge(&history, &check(99, &[("t", Some("b"), 5000), ("u", Some("a"), 100)]));
    assert!(
        mixed.slower.is_empty(),
        "a test of `b` at its usual time is not slower for `a`'s history: {mixed:?}"
    );
}

// Reference: the item: "the tests it shares" with the machine's checks: a test the work's check does not have is not in
// the comparison, so a slow test the work removed does not hide the others getting slower. `big` takes 1,000 ms in each of
// twenty checks and `small` 100 ms; a check without `big` and with `small` at 200 ms is twice its median.
#[test]
fn a_test_the_work_removed_does_not_hide_the_others_getting_slower() {
    let history: Vec<Merge> = (1..=20)
        .map(|n| check(n, &[("big", Some("m"), 1000), ("small", Some("m"), 100)]))
        .collect();
    let judged = judge(&history, &check(99, &[("small", Some("m"), 200)]));
    assert_eq!(judged.slower.len(), 1, "{judged:?}");
    assert_eq!(
        (judged.slower[0].sum, judged.slower[0].median, judged.slower[0].tests),
        (200, 100, 1)
    );
}

// Reference: the item: a test is in the sum only if every one of the machine's last checks has it, from that machine. `t`
// ran on `m` in nineteen of the twenty checks and on `n` in one, so it is not in the sum on `m`: its 9,000 ms now does
// not make the check slower, and `steady` at its usual time does not either.
#[test]
fn a_test_that_ran_on_another_machine_in_one_of_the_last_checks_is_left_out() {
    let mut history: Vec<Merge> = (1..=20)
        .map(|n| check(n, &[("t", Some("m"), 100), ("steady", Some("m"), 100)]))
        .collect();
    history[7] = check(8, &[("t", Some("n"), 100), ("steady", Some("m"), 100)]);
    let judged = judge(
        &history,
        &check(99, &[("t", Some("m"), 9000), ("steady", Some("m"), 100)]),
    );
    assert!(judged.slower.is_empty(), "{judged:?}");
}

// Reference: principle nothing-passes-for-normal (what is unknown is said, never taken as normal): a machine with
// enough merged checks whose tests the check shares with none of them cannot be judged, and the check does not pass it
// in silence. Twenty checks of `old`, and a check of only `renamed`, which none of them has.
#[test]
fn a_machine_whose_checks_share_no_test_with_the_check_is_not_passed_in_silence() {
    let history: Vec<Merge> = (1..=20).map(|n| check(n, &[("old", Some("m"), 100)])).collect();
    let judged = judge(&history, &check(99, &[("renamed", Some("m"), 100_000)]));
    assert_ne!(
        judged,
        Judged::default(),
        "nothing is said of tests that were compared with nothing"
    );
}

// Reference: the item: tests that said no machine are not judged and are counted, and they take no part in the sum of a
// machine's tests. The named test is at its usual time, the unnamed one is far over anything.
#[test]
fn a_test_with_no_machine_is_counted_and_adds_nothing_to_a_machines_sum() {
    let history = of_t(&[100; 20]);
    let judged = judge(
        &history,
        &check(99, &[("t", Some("m"), 100), ("loose", None, 1_000_000)]),
    );
    assert!(judged.slower.is_empty(), "{judged:?}");
    assert_eq!(judged.unnamed, 1);
    assert!(judged.unjudged.is_empty(), "{judged:?}");
}

// Reference: the item: nothing is judged where no history is asked for (samples 0), and an empty history judges no
// machine, saying each one it had tests on has none.
#[test]
fn a_history_judged_by_no_number_of_values_judges_nothing_and_an_empty_one_says_so() {
    let now = check(99, &[("t", Some("m"), 100_000)]);
    assert_eq!(
        timed::slower(&timed::suites(&of_t(&[100; 30]), 0), &now),
        Judged::default()
    );
    let judged = judge(&[], &now);
    assert!(judged.slower.is_empty(), "{judged:?}");
    assert_eq!(judged.unjudged.len(), 1, "{judged:?}");
    assert_eq!(
        (judged.unjudged[0].machine.as_str(), judged.unjudged[0].checks),
        ("m", 0)
    );
}

// Reference: the item: the tests listed are those furthest above their own median, with the machine's other tests only in
// the sum. Ten tests of 100 ms each, one of which takes 1,000 ms now: it is the one listed first with its own median.
#[test]
fn the_test_that_got_slower_is_the_one_listed_first_with_its_own_median() {
    let names: Vec<String> = (0..10).map(|i| format!("t{i:02}")).collect();
    let rows = |slow: u64| -> Vec<(&str, Option<&str>, u64)> {
        names
            .iter()
            .enumerate()
            .map(|(i, n)| (n.as_str(), Some("m"), if i == 7 { slow } else { 100 }))
            .collect()
    };
    let history: Vec<Merge> = (1..=20).map(|n| check(n, &rows(100))).collect();
    let judged = judge(&history, &check(99, &rows(1000)));
    assert_eq!(judged.slower.len(), 1, "{judged:?}");
    let slower = &judged.slower[0];
    assert_eq!(
        (slower.sum, slower.median, slower.line, slower.tests),
        (1900, 1000, 1700, 10)
    );
    let first = &slower.slowest[0];
    assert_eq!((first.name.as_str(), first.millis, first.median), ("t07", 1000, 100));
}
