//! The limit of how often what a run returns is sent back.

use super::*;

#[test]
fn a_return_is_sent_back_as_often_as_the_limit_allows_and_the_next_unmet_one_reaches_it() {
    let s = spec();
    assert_eq!(step(vec![wanting()], &s), send_back(wanting_unmet()));
    assert_eq!(step(vec![wanting(), wanting()], &s), send_back(wanting_unmet()));
    assert_eq!(step(vec![wanting(), wanting(), wanting()], &s), returns_limit(2));
}

#[test]
fn a_return_that_meets_everything_finishes_the_run_though_the_limit_of_returns_is_reached() {
    let rounds = vec![wanting(), wanting(), handed_in(vec![prose("plan")])];
    assert_eq!(step(rounds, &spec()), finish(vec![prose("plan")]));
}

#[test]
fn rounds_that_failed_between_two_returns_are_not_counted_as_sent_back() {
    let failed = || failed_as(Failure::Flagged);
    let rounds = vec![wanting(), failed(), failed(), wanting()];
    assert_eq!(step(rounds, &spec()), send_back(wanting_unmet()));
    let rounds = vec![wanting(), failed(), wanting(), failed(), wanting()];
    assert_eq!(step(rounds, &spec()), returns_limit(2));
}

#[test]
fn returns_that_deal_with_nothing_and_write_a_new_version_are_sent_back_and_reach_the_limit_of_returns() {
    let s = spec();
    assert_eq!(
        step(vec![writes_unasked(), writes_unasked()], &s),
        send_back(vec![Unmet::DealtWithNothing])
    );
    assert_eq!(
        step(vec![writes_unasked(), writes_unasked(), writes_unasked()], &s),
        returns_limit(2)
    );
}

#[test]
fn a_return_dealing_with_nothing_that_wrote_and_one_handed_in_unmet_are_counted_together_as_sent_back() {
    let s = spec();
    // The return that gives only the plan completes the one before it, which dealt with nothing.
    assert_eq!(step(vec![writes_unasked(), wanting()], &s), send_back(wanting_unmet()));
    assert_eq!(step(vec![writes_unasked(), wanting(), wanting()], &s), returns_limit(2));
}

#[test]
fn a_limit_of_no_returns_sends_none_back() {
    let s = limited(0);
    assert_eq!(step(vec![wanting()], &s), returns_limit(0));
    assert_eq!(step(vec![writes_unasked()], &s), returns_limit(0));
}

#[test]
fn letting_the_run_go_on_at_its_limit_of_returns_sends_the_return_back_and_starts_the_count_anew() {
    let s = spec();
    // The owner lets it go on at the very return that reached the limit: three rounds had ended.
    let mut log = Log {
        rounds: vec![wanting(), wanting(), wanting()],
        let_go: 3,
        let_on: 0,
        engine_cell: false,
    };
    assert_eq!(next(&log, s.requires(), Hold::Nothing), send_back(wanting_unmet()));
    log.rounds.push(wanting());
    assert_eq!(next(&log, s.requires(), Hold::Nothing), send_back(wanting_unmet()));
    log.rounds.push(wanting());
    assert_eq!(next(&log, s.requires(), Hold::Nothing), send_back(wanting_unmet()));
    log.rounds.push(wanting());
    assert_eq!(next(&log, s.requires(), Hold::Nothing), returns_limit(2));
}

#[test]
fn letting_the_run_go_on_at_a_return_dealing_with_nothing_that_wrote_and_reached_the_limit_sends_it_back() {
    let rounds = vec![writes_unasked(), writes_unasked(), writes_unasked()];
    assert_eq!(
        step_let_go(rounds, 3, &spec()),
        send_back(vec![Unmet::DealtWithNothing])
    );
}
