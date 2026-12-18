//! A stop of the engine, as for installing a new build: from when it is asked for, no new agent round begins, a round
//! under way goes on to its end, which is kept, and the engine may end once nothing is under way; asked at once, it
//! may end at once. It is kept, and the next start ends it, keeping that too, so that the stretch it stood is known.

use store::{OnRestart, StopAct, StopRecord, Storage};

use super::*;

/// The rounds given among these.
fn begun(todos: &[Todo]) -> Vec<(WorkNumber, String, usize)> {
    (todos.iter())
        .filter_map(|t| match &t.effect {
            Effect::Round { cell, number, .. } => Some((t.work, cell.to_string(), *number)),
            _ => None,
        })
        .collect()
}

// A stop waits for the round under way: the work's next round, its merge, does not begin as the round ends, nor does
// the round of a work let on meanwhile, nor a run a person's write starts; once the round under way has ended and its
// end is kept, the engine may end, and not before. Fails where a round begins under the stop, or where the engine may
// end with a round under way or not once none is. A few milliseconds; no other test holds rounds under a stop.
#[test]
fn a_stop_waits_for_the_round_under_way_and_begins_no_other() {
    let mut h = H::new();
    h.checking_held = true;
    let (_, a) = h.add(new_item("a", &[], "plain"));
    let (_, b) = h.add(new_item("b", &[], "plain"));
    assert_eq!(begun(&h.let_on(a)), vec![(a, "write".to_string(), 1)]);
    assert!(!h.d().may_end(), "no stop stands");
    let now = h.now();
    h.dm()
        .ask_to_stop(now, false, OnRestart::Held)
        .expect("the stop is kept");
    assert_eq!(h.d().stopping().map(|s| (s.since, s.at_once)), Some((now, false)));
    assert!(!h.d().may_end(), "a round is under way");

    assert_eq!(begun(&h.let_on(b)), vec![], "a work let on begins no round");
    assert!(matches!(h.decision(b), Decision::Run { .. }), "{:?}", h.decision(b));
    let todos = h.hands_in(a, &[("text", None)]);
    assert_eq!(begun(&todos), vec![], "the merge does not begin");
    assert!(h.d().may_end(), "nothing is under way, and the round's end is kept");
    let records = &h.d().work(a).unwrap().work.records;
    assert_eq!(records.rounds.len(), records.returned.len());
    let wrote = Event::Wrote {
        block: "request".into(),
        by: Outsider::Person,
        content: "Write it again.".to_string(),
        matters: true,
        value: None,
    };
    assert_eq!(begun(&h.on(a, wrote)), vec![], "a person's write begins no run's round");
    assert!(h.d().may_end());
}

// A stop asked at once lets the engine end with a round under way, which it cuts off; one asked once what is under
// way has ended, then at once, stands at once from then, since the first was asked, and a stop asked again changes
// nothing. Each is kept as it was asked. Fails where a stop at once waits, or where one asked again is kept again.
// Milliseconds.
#[test]
fn a_stop_at_once_lets_the_engine_end_with_a_round_under_way() {
    let mut h = H::new();
    h.checking_held = true;
    let (_, a) = h.add(new_item("a", &[], "plain"));
    h.let_on(a);
    let asked = h.now();
    h.dm().ask_to_stop(asked, false, OnRestart::Held).expect("kept");
    let again = Time(h.clock);
    h.dm()
        .ask_to_stop(again, false, OnRestart::Held)
        .expect("changes nothing");
    assert!(!h.d().may_end());
    let at_once = h.now();
    h.dm().ask_to_stop(at_once, true, OnRestart::Held).expect("kept");
    let again = Time(h.clock);
    h.dm()
        .ask_to_stop(again, true, OnRestart::Held)
        .expect("changes nothing");
    assert_eq!(h.d().stopping().map(|s| (s.since, s.at_once)), Some((asked, true)));
    assert!(h.d().may_end(), "a round is under way, and the stop is at once");
    let kept = h.reader.stops().expect("read");
    let record = |what, at| StopRecord {
        what,
        at,
        works: OnRestart::Held,
    };
    assert_eq!(kept, [record(StopAct::Asked, asked), record(StopAct::Now, at_once)]);
}

// The engine started again after a stop keeps that the stop is over, at its start, before it looks at any work: no
// stop stands then, every work goes on as any start lets it, and the stretch the stop stood ends there. A start with
// no stop standing keeps nothing. Fails where a stop outlasts the start, or where a start keeps an end of no stop.
// Milliseconds.
#[test]
fn the_start_after_a_stop_ends_it_and_keeps_where_it_ended() {
    let mut h = H::new();
    h.checking_held = true;
    let (_, a) = h.add(new_item("a", &[], "plain"));
    h.let_on(a);
    let asked = h.now();
    h.dm().ask_to_stop(asked, false, OnRestart::Held).expect("kept");
    h.hands_in(a, &[("text", None)]);
    assert!(h.d().may_end());
    let todos = h.restart();
    assert_eq!(h.d().stopping(), None);
    let started = Time(h.clock);
    let kept = h.reader.stops().expect("read");
    assert_eq!(
        kept.last(),
        Some(&StopRecord {
            what: StopAct::Over,
            at: started,
            works: OnRestart::Held,
        })
    );
    assert_eq!(
        h.d().stop_spans(),
        [driver::StopSpan {
            from: asked,
            until: Some(started)
        }]
    );
    assert_eq!(
        begun(&todos),
        vec![(a, "merge".to_string(), 1)],
        "the merge begins once let on"
    );
    h.reopen();
    assert_eq!(
        h.reader.stops().expect("read").len(),
        2,
        "a start after none keeps nothing"
    );
}

// What the owner chose for the running scope, kept with the stop, decides the next start alone: after a stop that chose
// `GoOn` the scope stands as it was as the driver opens, a start that follows that start closes it, and after a stop
// that chose `Held` it is closed. One driver takes the three starts, the item opened again before the last stop. Fails
// where a choice outlasts the start that read it, or where `Held` leaves the scope open. Milliseconds.
#[test]
fn the_running_scope_is_closed_at_a_start_unless_the_stop_before_it_chose_that_the_works_go_on() {
    let mut h = H::new();
    h.checking_held = true;
    let (item, a) = h.add(new_item("a", &[], "plain"));
    h.let_on(a);
    let asked = h.now();
    h.dm().ask_to_stop(asked, false, OnRestart::GoOn).expect("kept");
    h.hands_in(a, &[("text", None)]);
    h.reopen_with_the_works_going_on();
    assert_eq!(
        h.d().scope(),
        &std::collections::BTreeSet::from([item]),
        "after a stop that chose to go on"
    );
    h.reopen();
    assert!(h.d().scope().is_empty(), "a start after a start closes the scope");
    h.let_on(a);
    assert_eq!(h.d().scope(), &std::collections::BTreeSet::from([item]));
    let asked = h.now();
    h.dm().ask_to_stop(asked, false, OnRestart::Held).expect("kept");
    h.reopen();
    assert!(h.d().scope().is_empty(), "after a stop that chose to hold the works");
}

// A request to stop never makes a stop that stands weaker, and the choice of the latest request is the one kept: a stop
// at once with `Held`, then one waiting for what is under way with `GoOn`, stands at once, since when the first was
// asked, and chooses `GoOn`; asked again the same it keeps nothing, and a choice back to `Held` is kept. Fails where the
// later request lowers the stop, or where the choice does not follow the latest request. Milliseconds.
#[test]
fn a_later_request_never_lowers_a_stop_and_its_choice_for_the_works_is_the_one_kept() {
    let mut h = H::new();
    h.checking_held = true;
    let (_, a) = h.add(new_item("a", &[], "plain"));
    h.let_on(a);
    let first = h.now();
    h.dm().ask_to_stop(first, true, OnRestart::Held).expect("kept");
    let second = h.now();
    h.dm().ask_to_stop(second, false, OnRestart::GoOn).expect("kept");
    let stands = h.d().stopping().expect("a stop stands");
    assert_eq!(
        (stands.since, stands.at_once, stands.works),
        (first, true, OnRestart::GoOn)
    );
    let third = h.now();
    h.dm()
        .ask_to_stop(third, false, OnRestart::GoOn)
        .expect("changes nothing");
    let fourth = h.now();
    h.dm().ask_to_stop(fourth, true, OnRestart::Held).expect("kept");
    assert_eq!(
        h.d().stopping().map(|s| (s.at_once, s.works)),
        Some((true, OnRestart::Held))
    );
    let kept: Vec<(StopAct, OnRestart)> = (h.reader.stops().expect("read").iter())
        .map(|record| (record.what, record.works))
        .collect();
    assert_eq!(
        kept,
        [
            (StopAct::Now, OnRestart::Held),
            (StopAct::Now, OnRestart::GoOn),
            (StopAct::Now, OnRestart::Held)
        ]
    );
}

// A start after a stop that chose `GoOn` leaves the running scope and every pause as they stood: the engine's pause of
// a work stands, and a work that went on is given its round again. The reference is the choice's meaning in the
// schema's comment of `stops.works`: `GoOn` "leaves the scope as it stood". Fails where a go-on start lifts a pause, or
// closes an item. Milliseconds.
#[test]
fn a_start_after_a_stop_that_chose_go_on_lifts_no_pause_and_keeps_the_scope() {
    let mut h = H::new();
    h.checking_held = true;
    let (ia, a) = h.add(new_item("a", &[], "plain"));
    let (ib, b) = h.add(new_item("b", &[], "plain"));
    h.let_on(a);
    h.let_on(b);
    h.on(
        a,
        Event::Paused {
            by: Pauser::Engine,
            why: Some("a round of it failed".to_string()),
            waits_for: Vec::new(),
            batch: None,
        },
    );
    let held = |h: &H, work| pause_of(h, work).map(|(by, _)| by);
    let asked = h.now();
    h.dm().ask_to_stop(asked, true, OnRestart::GoOn).expect("kept");
    let todos = h.reopen_with_the_works_going_on();
    assert_eq!(
        (held(&h, a), held(&h, b)),
        (Some(Pauser::Engine), None),
        "a go-on start lifts no pause that stood and pauses no work that went on"
    );
    assert_eq!(h.d().scope(), &std::collections::BTreeSet::from([ia, ib]));
    let given: Vec<WorkNumber> = begun(&todos).into_iter().map(|(work, ..)| work).collect();
    assert!(
        given.contains(&b),
        "the work that went on is given its round again: {given:?}"
    );
}

// What the owner chose is the latest request's, from whoever asks: the owner's restart that chose `GoOn`, then a stop as
// the command line asks it (an install's), which closes the running scope as every start does, leaves the next start
// closing it. The reference is the doc of `Driver::ask_to_stop` ("the latest request's choice is the one that holds")
// and of `EngineAct::Stop` ("closes the running scope as every start does"). Fails where a later stop keeps the earlier
// `GoOn`, so that an install's stop would let the works go on unseen. Milliseconds.
#[test]
fn a_stop_asked_for_with_the_works_held_after_one_that_chose_go_on_holds_them_at_the_next_start() {
    let mut h = H::new();
    h.checking_held = true;
    let (_, a) = h.add(new_item("a", &[], "plain"));
    h.let_on(a);
    let first = h.now();
    h.dm().ask_to_stop(first, false, OnRestart::GoOn).expect("kept");
    assert_eq!(h.d().stopping().map(|s| s.works), Some(OnRestart::GoOn));
    let second = h.now();
    h.dm().ask_to_stop(second, false, OnRestart::Held).expect("kept");
    assert_eq!(
        h.d().stopping().map(|s| (s.since, s.at_once, s.works)),
        Some((first, false, OnRestart::Held))
    );
    h.reopen();
    assert!(h.d().scope().is_empty(), "the scope is closed");
}

// The end of a stop that chose `GoOn` is kept as `Over` with the works held, and no stop stands after it: the next start
// reads the latest row, so a start after the one that let the works go on holds them again (the reference is the
// schema's comment of `stops`: the latest row's choice is the one the next start reads). Fails where the end of the stop
// keeps the choice. Milliseconds.
#[test]
fn the_end_of_a_stop_that_chose_go_on_keeps_no_choice_for_the_start_after_it() {
    let mut h = H::new();
    h.checking_held = true;
    let (_, a) = h.add(new_item("a", &[], "plain"));
    h.let_on(a);
    let asked = h.now();
    h.dm().ask_to_stop(asked, false, OnRestart::GoOn).expect("kept");
    h.reopen_with_the_works_going_on();
    let kept = h.reader.stops().expect("read");
    let last = kept.last().expect("the end of the stop is kept");
    assert_eq!((last.what, last.works), (StopAct::Over, OnRestart::Held));
    assert_eq!(h.d().stopping(), None);
}
