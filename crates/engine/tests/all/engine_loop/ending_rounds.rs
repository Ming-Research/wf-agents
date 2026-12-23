//! A round ended by hand: its program is stopped, it fails as ended and the run has its next round at once; a return
//! that came before the stop is taken as any return is.

use decide::run::Failure;

use super::*;

#[test]
fn a_round_asked_to_end_is_stopped_until_it_comes_back_and_then_fails_and_is_given_again() {
    let (mut w, write, _) = W::requested();
    let stop = vec![Effect::Stop { run: write }];
    assert_eq!(w.on(Event::EndRound { run: write }), stop);
    // Until it comes back, the stop is what is to be done, after the engine starts again as much as now.
    assert_eq!(pending(&w.flow, &w.work), stop);
    assert_eq!(w.on(Event::EndRound { run: write }), stop);
    assert_eq!(w.work.end_asked.len(), 1);
    let effects = w.returns(write, Came::stopped());
    let (run, _, number, _) = round(&effects);
    assert_eq!((run, number), (write, 2));
    let failed = w.work.records.returned.last().and_then(|r| r.failed).map(|f| f.failure);
    assert_eq!(failed, Some(Failure::Ended));
    assert!(w.work.records.pauses.is_empty(), "{:?}", w.work.records.pauses);
    // The round given again is not stopped.
    assert!(matches!(
        pending(&w.flow, &w.work).as_slice(),
        [Effect::Round { number: 2, .. }]
    ));
}

#[test]
fn a_return_that_came_before_the_stop_is_taken() {
    let (mut w, write, _) = W::requested();
    w.on(Event::EndRound { run: write });
    let effects = w.returns(write, hands_in(&[("text", None)]));
    let (next, ..) = round(&effects);
    assert_ne!(next, write);
    assert_eq!(w.work.records.returned.last().and_then(|r| r.failed), None);
    assert!(w.work.records.finished.iter().any(|f| f.run == write));
}

#[test]
fn a_run_with_no_round_under_way_has_none_to_end() {
    let (mut w, write, _) = W::requested();
    w.returns(write, hands_in(&[("text", None)]));
    assert_eq!(
        w.refused(Event::EndRound { run: write }),
        Refused::NoRoundUnderWay(write)
    );
}
