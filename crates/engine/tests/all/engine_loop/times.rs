//! When each thing happened, and what each round took: the work keeps both, the time as the driver gives it.

use super::*;

/// Every place the records hold, in no order.
fn places(work: &Work) -> Vec<Seq> {
    let r = &work.records;
    (r.started.iter().map(|e| e.at))
        .chain(r.rounds.iter().map(|e| e.at))
        .chain(r.returned.iter().map(|e| e.at))
        .chain(r.halted.iter().map(|e| e.at))
        .chain(r.done.iter().map(|e| e.at))
        .chain(r.finished.iter().map(|e| e.at))
        .chain(r.abandoned.iter().map(|e| e.at))
        .chain(r.written.iter().map(|e| e.at))
        .chain(r.let_go.iter().map(|e| e.at))
        .chain(r.pauses.iter().map(|e| e.at))
        .chain(r.cancels.iter().copied())
        .collect()
}

#[test]
fn every_entry_one_event_adds_has_that_events_time_and_a_later_events_entries_the_later_time() {
    let mut w = W::new();
    let mut seen: Vec<Seq> = Vec::new();
    let events = vec![
        wrote("request", Outsider::Person, true, None),
        Event::Returned {
            run: RunId(1),
            came: hands_in(&[("text", None)]),
            spent: spent(1),
        },
        wrote("opinions", Outsider::Person, true, None),
    ];
    for event in events {
        let now = Time(w.clock);
        w.on(event);
        let added: Vec<Seq> = places(&w.work).into_iter().filter(|p| !seen.contains(p)).collect();
        assert!(!added.is_empty(), "the event added no entry");
        for place in &added {
            assert_eq!(w.work.time_of(*place), Some(now), "the entry at {place:?}");
        }
        seen.extend(added);
    }
    assert_eq!(w.work.moments.len(), 3);
}

// The moment an event takes carries the launch its `Taken` names, and the launch of each entry is that of the latest
// moment at or before its place; an event given `Taken::from(time)`, as a test or a simulation gives it, names none.
// Fails where the launch is dropped, kept for the wrong moment or read from a later one.
#[test]
fn the_moment_of_an_event_names_the_launch_its_taken_names_and_each_entry_reads_the_latest_before_it() {
    let mut w = W::new();
    let events = vec![
        wrote("request", Outsider::Person, true, None),
        Event::Returned {
            run: RunId(1),
            came: hands_in(&[("text", None)]),
            spent: spent(1),
        },
        wrote("opinions", Outsider::Person, true, None),
    ];
    let launches = [Some(LaunchId(4)), Some(LaunchId(5)), None];
    let mut seen: Vec<Seq> = Vec::new();
    for (event, launch) in events.into_iter().zip(launches) {
        let at = w.tick();
        let taken = Taken {
            at,
            launch,
            applied: None,
            round: None,
        };
        let taken_by = match launch {
            Some(_) => handle(&w.flow, &mut w.work, taken, event),
            None => handle(&w.flow, &mut w.work, at.into(), event),
        };
        taken_by.expect("the event is taken");
        let added: Vec<Seq> = places(&w.work).into_iter().filter(|p| !seen.contains(p)).collect();
        assert!(!added.is_empty(), "the event added no entry");
        for place in &added {
            assert_eq!(w.work.launch_of(*place), launch, "the entry at {place:?}");
        }
        seen.extend(added);
    }
    let named: Vec<Option<LaunchId>> = w.work.moments.iter().map(|m| m.launch).collect();
    assert_eq!(named, launches);
}

// What a round's carrier reports of the round is taken under the application of settings the round was given under,
// where that is not the one in force, and what the walk adds in the same step under the one in force: the step has a
// moment for each. Where the two are the same, or the event is no round's report, the step has the one moment it always
// had. Fails where the whole step is taken under one application, or where a step splits though both are the same.
#[test]
fn a_rounds_report_is_taken_under_the_application_its_round_was_given_under_and_what_follows_under_the_one_in_force() {
    let report = |given: Option<Option<u64>>, event: &dyn Fn(RunId) -> Event| {
        let (mut w, write, _) = W::requested();
        let before = w.work.moments.len();
        let taken = Taken {
            at: w.tick(),
            launch: Some(LaunchId(4)),
            applied: Some(2),
            round: given,
        };
        handle(&w.flow, &mut w.work, taken, event(write)).expect("the event is taken");
        let applied: Vec<Option<u64>> = w.work.moments.iter().skip(before).map(|m| m.applied).collect();
        (w, applied)
    };
    let returned = |run| Event::Returned {
        run,
        came: hands_in(&[("text", None)]),
        spent: spent(1),
    };
    let (w, applied) = report(Some(Some(1)), &returned);
    assert_eq!(applied, [Some(1), Some(2)]);
    let judge = w.work.records.started[1].at;
    assert_eq!(w.work.applied_of(w.work.records.returned[0].at), Some(1), "the return");
    assert_eq!(w.work.applied_of(judge), Some(2), "the run the walk started");
    let (w, applied) = report(Some(None), &returned);
    assert_eq!(
        applied,
        [None, Some(2)],
        "the settings the launch read are an application too"
    );
    assert_eq!(w.work.applied_of(w.work.records.returned[0].at), None);
    assert_eq!(report(Some(Some(2)), &returned).1, [Some(2)], "the same application");
    assert_eq!(
        report(None, &returned).1,
        [Some(2)],
        "no application known for the round"
    );
}

#[test]
fn a_refused_event_adds_no_moment_and_leaves_the_work_as_it_was() {
    let (mut w, ..) = W::requested();
    let moments = w.work.moments.clone();
    w.refused(wrote("text", Outsider::Person, true, None));
    assert_eq!(w.work.moments, moments);
}

#[test]
fn an_event_that_adds_no_entry_adds_no_moment() {
    let (mut w, ..) = W::requested();
    w.on(Event::Cancelled { why: None });
    let before = w.work.clone();
    // A second cancel, and a look at a work that has ended, add nothing.
    w.on(Event::Cancelled { why: None });
    w.on(Event::Look);
    assert_eq!(w.work, before);
}

#[test]
fn the_time_of_a_place_is_that_of_the_event_whose_entries_it_is_among() {
    let mut w = W::new();
    let first = Time(w.clock);
    w.on(wrote("request", Outsider::Person, true, None));
    let second = Time(w.clock);
    let write = w.work.records.started[0].run;
    w.returns(write, hands_in(&[("text", None)]));
    let finished = w.last_finished();
    let judge = w.work.records.started[1].at;
    assert_eq!(w.work.time_of(Seq(0)), None);
    assert_eq!(w.work.time_of(Seq(1)), Some(first));
    // The finish and the judge's start are among the second event's entries.
    assert_eq!(w.work.time_of(finished), Some(second));
    assert_eq!(w.work.time_of(judge), Some(second));
    assert_eq!(w.work.time_of(w.work.records.written[0].at), Some(first));
}

#[test]
fn what_each_round_took_is_kept_under_its_run_and_number() {
    let (mut w, write, _) = W::requested();
    // Is sent back twice, then hands in.
    w.returns_spending(write, wanting(), spent(1));
    w.returns_spending(write, wanting(), spent(2));
    w.returns_spending(write, hands_in(&[("text", None)]), spent(3));
    let kept: Vec<_> = (w.work.spent.iter())
        .filter(|((run, _), _)| *run == write)
        .map(|(k, v)| (*k, *v))
        .collect();
    assert_eq!(
        kept,
        vec![((write, 1), spent(1)), ((write, 2), spent(2)), ((write, 3), spent(3))]
    );
}

#[test]
fn what_the_stopped_round_of_an_abandoned_run_took_is_kept() {
    let (mut w, write, _) = W::requested();
    w.on(Event::Cancelled { why: None });
    w.returns_spending(write, hands_in(&[("text", None)]), spent(5));
    assert_eq!(w.work.spent.get(&(write, 1)), Some(&spent(5)));
}

// A call of run_tests whose tests the fast workflow's budget kept from their end is kept with the work once, said again
// after the engine started again or not; and only of a call the work made that has no result yet.
#[test]
fn a_call_short_of_time_is_kept_once_and_only_of_a_call_with_no_result_yet() {
    let (mut w, write, _) = W::requested();
    let call = calls_of(&w.returns(write, Came::asks(vec![tool("run_tests")])))[0].0;
    let tests = vec![
        work::Short {
            name: "slow".to_string(),
            how: work::ShortHow::Stopped,
            millis: Some(59_000),
        },
        work::Short {
            name: "later".to_string(),
            how: work::ShortHow::NotStarted,
            millis: None,
        },
    ];
    let short = |call: HaltId| Event::ShortOfTime {
        call,
        budget: 60,
        tests: tests.clone(),
    };
    assert_eq!(w.refused(short(HaltId(99))), Refused::NoSuchHalt(HaltId(99)));
    w.on(short(call));
    w.on(short(call));
    assert_eq!(w.work.short_of_time.len(), 1, "said twice, kept once");
    let kept = &w.work.short_of_time[0];
    assert_eq!((kept.call, kept.budget, &kept.tests), (call, 60, &tests));
    assert!(w.work.tick() > kept.at, "it has a place of its own");
    // Another call, once it has its result, is too late to be said short of time.
    let (mut w, write, _) = W::requested();
    let call = calls_of(&w.returns(write, Came::asks(vec![tool("run_tests")])))[0].0;
    w.done(call);
    assert_eq!(w.refused(short(call)), Refused::AlreadyDone(call));
}

// A thing that happens at a time earlier than the latest the work holds is taken at that latest time: the moments keep
// the order of their times, and the entries of the thing read that time. Here the clock is set back an hour before the
// third thing. Fails where the moment of the third thing is at the time given, before that of the second.
#[test]
fn a_thing_taken_at_a_time_set_back_is_taken_at_the_latest_time_the_work_holds() {
    let mut w = W::new();
    w.on(wrote("request", Outsider::Person, true, None));
    w.on(Event::Returned {
        run: RunId(1),
        came: hands_in(&[("text", None)]),
        spent: spent(1),
    });
    let second = w.work.moments.last().expect("a moment").at;
    w.clock = second.0 - 3_600_000;
    let before: Vec<Seq> = places(&w.work);
    w.on(wrote("opinions", Outsider::Person, true, None));
    let moments: Vec<Time> = w.work.moments.iter().map(|m| m.at).collect();
    assert_eq!(moments.len(), 3);
    assert!(moments.windows(2).all(|pair| pair[0] <= pair[1]), "{moments:?}");
    let added: Vec<Seq> = places(&w.work).into_iter().filter(|p| !before.contains(p)).collect();
    assert!(!added.is_empty(), "the event added no entry");
    for place in &added {
        assert_eq!(w.work.time_of(*place), Some(second), "the entry at {place:?}");
    }
}

// The same for a work that has ended, which no flow decides: what is added to it is added at the latest time it holds.
// Fails where the moment of the thing added after the end is at the time given.
#[test]
fn a_thing_taken_at_a_time_set_back_by_a_work_that_has_ended_is_taken_at_the_latest_time_it_holds() {
    let mut w = W::new();
    w.on(wrote("request", Outsider::Person, true, None));
    let latest = w.work.moments.last().expect("a moment").at;
    let followed = Event::Followed { added: true, why: None };
    let back = Taken::from(Time(latest.0 - 3_600_000));
    engine::handle_ended(decide::End::Cancelled, "", &mut w.work, back, followed).expect("the thing is taken");
    let moments: Vec<Time> = w.work.moments.iter().map(|m| m.at).collect();
    assert_eq!(moments, [latest, latest]);
}
