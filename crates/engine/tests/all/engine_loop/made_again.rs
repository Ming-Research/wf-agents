//! A call made again: the store keeps no text of a result of a tool whose file says its results are not kept, so a work
//! read from the store again, as when the engine starts again, holds none of it. A round given such a result does not
//! begin, nor is it given again, until the call is made again and has its result; the records keep that it was made
//! again, and no answer of it is taken for a fault.

use decide::records::{CallEvidence, WaitDisposition};

use super::*;

/// The owner's pause of the work, which holds back every round that would begin.
fn pause() -> Event {
    Event::Paused {
        by: Pauser::Engine,
        why: None,
        waits_for: Vec::new(),
        batch: None,
    }
}

// A query answered while the work was paused, its result lost as the engine read the work from the store again, is made
// again once the work is let on, by the run that asked for it, and the run entered for its result begins no round until
// it has the result again; then its first round is given the new result. The records keep the call answered once, and
// made again at the place its new answer was taken. Fails where a round is given a result the work does not hold, where
// the call is not made again, or where its new answer is refused or kept as a second answer.
#[test]
fn a_query_whose_result_a_stop_lost_before_the_next_round_is_made_again_and_its_new_result_given() {
    let (mut w, write, _) = W::requested();
    let call = calls_of(&w.returns(write, Came::asks(vec![tool("query")])))[0].0;
    w.on(pause());
    assert_eq!(w.done(call), vec![]);
    // The engine starts again: the store kept that the call was answered, and no text of what it came to.
    w.work.results.remove(&call);
    let made = Effect::Halt {
        halt: call,
        run: write,
        what: Halt::Asked(tool("query")),
    };
    assert_eq!(w.on(Event::Resumed), vec![made]);
    let again = w.work.records.started.last().expect("a run").run;
    assert_ne!(again, write);
    assert!(
        w.work.records.rounds.iter().all(|r| r.run != again),
        "no round of the run began"
    );
    let effects = w.on(Event::Done {
        halt: call,
        result: "the rows as they are now".into(),
    });
    assert_eq!(
        effects,
        vec![round_effect(again, "write", 1, Given::Results(vec![call]))]
    );
    assert_eq!(
        w.work
            .results
            .get(&call)
            .map(|r| r.read().expect("the text is held"))
            .as_deref(),
        Some("the rows as they are now")
    );
    assert_eq!(w.work.records.done.iter().filter(|d| d.halt == call).count(), 1);
    let made: Vec<HaltId> = w.work.made_again.iter().map(|m| m.halt).collect();
    assert_eq!(made, [call]);
    assert!(w.work.untimed().is_none(), "the call made again has a time");
}

// A round under way whose result the engine lost as it started again is not given again at once: the driver that starts
// anew is given the call made again in its place, and the round once the call has its result. Fails where the round is
// given with a result the work does not hold.
#[test]
fn a_round_under_way_whose_result_a_stop_lost_is_given_again_once_the_call_is_made_again() {
    let (mut w, write, _) = W::requested();
    let call = calls_of(&w.returns(write, Came::asks(vec![tool("query")])))[0].0;
    let given = w.done(call);
    assert_eq!(round(&given).3, Given::Results(vec![call]));
    w.work.results.remove(&call);
    let made = Effect::Halt {
        halt: call,
        run: write,
        what: Halt::Asked(tool("query")),
    };
    assert_eq!(pending(&w.flow, &w.work), vec![made]);
    let effects = w.on(Event::Done {
        halt: call,
        result: "the rows as they are now".into(),
    });
    assert_eq!(effects, given);
    assert_eq!(pending(&w.flow, &w.work), given);
}

// A call made again may be answered more than once, as when a round would begin twice before its answer came: the
// first answer is its result, and a later one changes nothing and is no fault. A call whose result the work holds, and
// that was never made again, answered a second time, is refused as before. Fails where a later answer of a call made
// again pauses the work, or where any second answer is taken.
#[test]
fn a_later_answer_of_a_call_made_again_is_dropped_and_a_second_answer_of_any_other_call_is_refused() {
    let (mut w, write, _) = W::requested();
    let calls = calls_of(&w.returns(write, Came::asks(vec![tool("query"), tool("run_tests")])));
    let (query, tests) = (calls[0].0, calls[1].0);
    w.done(query);
    w.done(tests);
    let again = Event::Done {
        halt: tests,
        result: "again".into(),
    };
    assert_eq!(w.refused(again), Refused::AlreadyDone(tests));
    w.work.results.remove(&query);
    w.on(Event::Done {
        halt: query,
        result: "the first answer".into(),
    });
    let before = w.work.clone();
    let later = Event::Done {
        halt: query,
        result: "a later answer".into(),
    };
    assert_eq!(w.on(later), vec![]);
    assert_eq!(w.work, before, "the later answer changed the work");
}

// What a call disposed of is kept with its first verified answer: the call made again and answered a second and a third
// time with the verified answer changes nothing, so that the evidence stays one entry. Fails where a later verified
// answer keeps the evidence again.
#[test]
fn a_later_verified_answer_of_a_call_made_again_keeps_no_second_evidence() {
    let (mut w, write, _) = W::requested();
    let call = calls_of(&w.returns(write, Came::asks(vec![tool("query")])))[0].0;
    let verified = |result: &str| Event::Verified {
        halt: call,
        result: result.into(),
        waits: vec![WaitDisposition {
            work: 1,
            reference: "#2/question/8".to_string(),
        }],
        brought: false,
    };
    let disposed = |w: &W| {
        (w.work.records.call_progress.iter())
            .filter(|entry| matches!(entry.evidence, CallEvidence::Disposed { .. }))
            .count()
    };
    w.on(verified("the first answer"));
    assert_eq!(disposed(&w), 1);
    // The engine starts again: the store kept that the call was answered, and no text of what it came to.
    w.work.results.remove(&call);
    w.on(verified("the answer again"));
    assert_eq!(
        disposed(&w),
        1,
        "the answer of the call made again kept the evidence again"
    );
    let before = w.work.clone();
    assert_eq!(w.on(verified("a later answer")), vec![]);
    assert_eq!(w.work, before, "the later answer changed the work");
}

// A result that brought in what the records hold nowhere else, answered with verified evidence, is kept as such: the
// text stays with the work as it does for a result with no evidence, and the evidence is kept once. Fails where the
// evidence drops the mark, so that a look of the host that also reports a wait gone loses its text at a restart.
#[test]
fn a_verified_result_that_brought_in_what_the_records_lack_is_marked_as_brought() {
    let (mut w, write, _) = W::requested();
    let call = calls_of(&w.returns(write, Came::asks(vec![tool("query")])))[0].0;
    w.on(Event::tool_result(
        call,
        "the pull requests".into(),
        vec![WaitDisposition {
            work: 1,
            reference: "#2/question/8".to_string(),
        }],
        true,
    ));
    assert!(
        w.work.brought.contains_key(&call),
        "the result is not marked as brought"
    );
    assert_eq!(
        w.work
            .results
            .get(&call)
            .map(|r| r.read().expect("the text is held"))
            .as_deref(),
        Some("the pull requests")
    );
    let disposed = (w.work.records.call_progress.iter())
        .filter(|entry| matches!(entry.evidence, CallEvidence::Disposed { .. }))
        .count();
    assert_eq!(disposed, 1);
}

// The same result with no evidence is kept as brought too, and a result with none of either is not.
#[test]
fn a_result_with_no_evidence_is_marked_as_brought_only_where_it_brought_something() {
    let (mut w, write, _) = W::requested();
    let calls = calls_of(&w.returns(write, Came::asks(vec![tool("query"), tool("run_tests")])));
    let (query, tests) = (calls[0].0, calls[1].0);
    w.on(Event::tool_result(query, "plain".into(), Vec::new(), false));
    w.on(Event::tool_result(tests, "host".into(), Vec::new(), true));
    assert!(!w.work.brought.contains_key(&query));
    assert!(w.work.brought.contains_key(&tests));
    assert!(
        w.work
            .records
            .call_progress
            .iter()
            .all(|entry| !matches!(entry.evidence, CallEvidence::Disposed { .. }))
    );
}
