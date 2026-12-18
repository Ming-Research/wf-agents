//! A cell that gathers what runs it (decision a-cell-may-gather-what-runs-it): the driver asks to be told the time at
//! which the engine will find its gathering long enough, worked out from the work's records, and so again once it has
//! opened anew; told that time, it looks at the work, and the engine records the finding and begins the cell's round.

use flow::Compiled;

use super::*;

/// How long the writer of [`gathering`] gathers at most: ten minutes.
const WAIT: u64 = 600_000;

/// A writer that the owner's start and the head of main run, gathering the head of main until twenty versions are new
/// or the earliest has waited ten minutes; no cell ends the work.
fn gathering() -> Compiled {
    let flow = r#"
        name = "gathering"
        order = ["write"]
        [limits]
        runs = 3
        returns = 2
        calls = 3
        leaves = 3
    "#;
    let parts = [
        ("lines/main.toml", ""),
        ("blocks/main.toml", "from = \"main\"\n"),
        ("blocks/text.toml", "shown = true\n"),
        START_BLOCK,
        RUNNING_BLOCK,
    ];
    let write = r#"
        title = "Write"
        kind = "agent"
        effort = "high"
        line = "main"
        task = "Write what main is at."
        watches = ["start", "main"]
        outputs = ["text"]

        [kinds]
        start = "last_and_latest"
        main = "last_and_latest"

        [gathers]
        data = ["main"]
        wait = "10m"
        versions = 20
    "#;
    compiled(flow, &parts, &[("write", write)])
}

/// The cells the engine found the work's gathering long enough for, in order.
fn found(h: &H, work: WorkNumber) -> Vec<String> {
    let kept = h.d().work(work).expect("the work is held");
    kept.work.records.gathered.iter().map(|g| g.cell.to_string()).collect()
}

// The start runs the writer at once and its round hands in; a head of main then waits, and the driver's wake is the
// time of that head and ten minutes, also once the driver has opened anew. Told that time, the driver looks at the work:
// the engine records the finding once and the writer's round begins. Fails where the driver is not woken for the
// gathering, is woken at another time, loses the time as it opens anew, or begins nothing when told it.
#[test]
fn the_driver_wakes_at_the_time_a_cell_has_gathered_long_enough_and_the_cell_then_runs() {
    let mut h = H::with(vec![gathering()]);
    let (_, work) = h.add_let_on(new_item("keep", &[], "gathering"));
    h.hands_in(work, &[("text", None)]);
    h.outside("main", "Main is at 1.");
    let came = h.clock;
    let due = Time(came + WAIT);
    let wake = |h: &H| h.d().wake().map(|wake| (wake.at, wake.check, wake.look_at_host));
    assert_eq!(wake(&h), Some((due, false, false)));
    assert!(found(&h, work).is_empty());

    h.restart();
    assert_eq!(
        wake(&h),
        Some((due, false, false)),
        "the time is worked out again as the driver opens"
    );

    h.tick(due, None);
    assert_eq!(found(&h, work), vec!["write".to_string()]);
    let (_, cell, ..) = h.round(work);
    assert_eq!(cell, "write");
    assert_eq!(wake(&h), None);
}

// Two works gather, the second's earliest version later than the first's: the driver wakes at the sooner time, and
// once told it, at the later (the driver's wake: "the soonest time a work's cell has gathered long enough"). Fails where
// the first work's finding leaves the second's time out of the wake, or the wake reads one work alone.
#[test]
fn of_two_works_that_gather_the_driver_wakes_at_the_sooner_time_and_then_at_the_later() {
    let mut h = H::with(vec![gathering()]);
    let (_, first) = h.add_let_on(new_item("keep", &[], "gathering"));
    h.hands_in(first, &[("text", None)]);
    h.outside("main", "Main is at 1.");
    let sooner = Time(h.clock + WAIT);
    let (_, second) = h.add_let_on(new_item("also keep", &[], "gathering"));
    h.hands_in(second, &[("text", None)]);
    h.outside("main", "Main is at 2.");
    let later = Time(h.clock + WAIT);
    let wake = |h: &H| h.d().wake().map(|wake| wake.at);
    assert_eq!(wake(&h), Some(sooner));

    h.tick(sooner, None);
    assert_eq!(found(&h, first), vec!["write".to_string()]);
    assert!(found(&h, second).is_empty());
    assert_eq!(wake(&h), Some(later));

    h.tick(later, None);
    assert_eq!(found(&h, second), vec!["write".to_string()]);
    let (_, cell, ..) = h.round(second);
    assert_eq!(cell, "write");
}

// A version that comes while the cell's round, run by a finding, is under way is not told to that round, and once the
// round hands in it is gathered anew from its own time (design document `data-and-context`, 6: the earliest new
// version waits as long as the file says). Fails where the earlier finding runs the cell for it at once, or the wake
// is worked out from the version gathered before.
#[test]
fn a_version_that_comes_while_the_cell_runs_is_gathered_anew_from_its_own_time() {
    let mut h = H::with(vec![gathering()]);
    let (_, work) = h.add_let_on(new_item("keep", &[], "gathering"));
    h.hands_in(work, &[("text", None)]);
    h.outside("main", "Main is at 1.");
    let due = Time(h.clock + WAIT);
    h.tick(due, None);
    let (_, cell, ..) = h.round(work);
    assert_eq!(cell, "write");

    h.outside("main", "Main is at 2.");
    let came = h.clock;
    h.hands_in(work, &[("text", None)]);
    assert_eq!(h.d().wake().map(|wake| wake.at), Some(Time(came + WAIT)));
    assert_eq!(found(&h, work), vec!["write".to_string()]);
}

// The driver was stopped over the gathering's time, and opens after it: the work's step as it is let on finds the
// gathering long enough from its records and begins the writer's round (principle effects-known-as-done: the engine
// may stop at any step and goes on from the records). Fails where the time passed while the driver was stopped is lost,
// or found twice.
#[test]
fn a_driver_that_opens_after_the_gathering_s_time_runs_the_cell_as_it_lets_the_work_on() {
    let mut h = H::with(vec![gathering()]);
    let (_, work) = h.add_let_on(new_item("keep", &[], "gathering"));
    h.hands_in(work, &[("text", None)]);
    h.outside("main", "Main is at 1.");
    let due = h.clock + WAIT;
    assert!(found(&h, work).is_empty());

    h.clock = due + 60_000;
    h.restart();
    assert_eq!(found(&h, work), vec!["write".to_string()]);
    let (_, cell, ..) = h.round(work);
    assert_eq!(cell, "write");
}
