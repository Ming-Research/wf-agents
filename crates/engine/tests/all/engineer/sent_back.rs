//! The limit of ways round on the engineer's flow as the repository defines it (`flow/engineer`): the work waits for
//! the owner at the implementation where one judge has sent it back as many times in a row as the flow's limit, and
//! never for sends back by different judges, each judge passing between its own. The reference is the design tree's
//! decision `every-way-round-has-a-limit`.

use decide::{Decision, Waited};

use super::single::W;

/// The judge's no, as it hands it in: its verdict and the points the implementation answers, by their blocks.
fn no(judge: &str) -> Vec<(&'static str, Option<&'static str>)> {
    match judge {
        "T1" => vec![("review_ok", Some("no")), ("review", None)],
        "T2" => vec![
            ("test_ok", Some("no")),
            ("test_review", None),
            ("needs_testing", Some("no")),
        ],
        "T3" => vec![("design_ok", Some("no")), ("design_review", None)],
        other => panic!("{other} is not a judge of the change"),
    }
}

/// The judge's yes: its verdict alone.
fn yes(judge: &str) -> Vec<(&'static str, Option<&'static str>)> {
    match judge {
        "T1" => vec![("review_ok", Some("yes"))],
        "T2" => vec![("test_ok", Some("yes")), ("needs_testing", Some("no"))],
        "T3" => vec![("design_ok", Some("yes"))],
        other => panic!("{other} is not a judge of the change"),
    }
}

/// The block a judge's points are in, which the implementation answers.
fn points(judge: &str) -> &'static str {
    match judge {
        "T1" => "review",
        "T2" => "test_review",
        _ => "design_review",
    }
}

/// A work whose implementation has handed in its first change.
fn implemented() -> W {
    let mut w = W::planned();
    w.commits(
        "I1",
        &[("code", None), ("title", None), ("evidence", None)],
        &[("head", "c0")],
    );
    w
}

/// The judges that run before this one pass, this one says no, and the implementation, if the work is not waiting,
/// answers.
fn sends_back(w: &mut W, judge: &str, head: &str) {
    loop {
        let (_, cell) = w.round();
        assert!(
            matches!(cell.as_str(), "T1" | "T2" | "T3"),
            "{cell} is under way where {judge} should be: {:?}",
            w.decision()
        );
        if cell == judge {
            w.hands_in(judge, &no(judge), Vec::new());
            break;
        }
        w.hands_in(&cell, &yes(&cell), Vec::new());
    }
    if limit_of(w).is_none() {
        assert_eq!(w.round().1, "I1", "the implementation answers the judge's points");
        w.commits("I1", &[("code", None), (points(judge), None)], &[("head", head)]);
    }
}

/// The wait at the implementation for its limit of ways round, as the runs of the sender in a row and its name.
fn limit_of(w: &W) -> Option<(u32, String)> {
    match w.decision() {
        Decision::Wait { at, on } if at.as_str() == "I1" => on.into_iter().find_map(|waited| match waited {
            Waited::Limit { runs, by } => Some((runs, by.0)),
            _ => None,
        }),
        _ => None,
    }
}

#[test]
fn one_judge_sending_the_implementation_back_three_times_in_a_row_stops_the_work_at_the_third() {
    let mut w = implemented();
    sends_back(&mut w, "T2", "c1");
    assert_eq!(limit_of(&w), None);
    sends_back(&mut w, "T2", "c2");
    assert_eq!(limit_of(&w), None, "two in a row is under the limit of three");
    sends_back(&mut w, "T2", "c3");
    assert_eq!(limit_of(&w), Some((3, "T2".to_string())));
}

#[test]
fn judges_that_each_send_back_once_and_pass_between_never_stop_the_work_however_many_times_in_all() {
    // Work 401: the implementation was sent back five times, by four different judges, each mended in a round.
    let mut w = implemented();
    for (n, judge) in ["T1", "T2", "T3", "T1", "T2", "T3", "T1"].into_iter().enumerate() {
        sends_back(&mut w, judge, &format!("c{}", n + 1));
        assert_eq!(limit_of(&w), None, "send back {} by {judge}", n + 1);
    }
    assert_eq!(w.round().1, "T1", "the judges look at the last fix");
}

#[test]
fn another_judges_send_back_between_one_judges_does_not_start_that_judges_count_anew() {
    // T2, T1, T2, T1, T2: the review's no sits between the test review's, each of the two passing in turn.
    let mut w = implemented();
    for (n, judge) in ["T2", "T1", "T2", "T1"].into_iter().enumerate() {
        sends_back(&mut w, judge, &format!("c{}", n + 1));
        assert_eq!(limit_of(&w), None, "send back {} by {judge}", n + 1);
    }
    sends_back(&mut w, "T2", "c5");
    assert_eq!(limit_of(&w), Some((3, "T2".to_string())));
}
