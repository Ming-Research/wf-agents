//! What a person writes while a work is paused, other than the owner's words to a cell, waits for the work to be let
//! on.

use super::*;

/// A work whose writer and judge each ran once, the judge with a verdict and no opinions, resting at the merge for
/// the owner's word, then paused by the engine.
fn ran_and_paused() -> W {
    let (mut w, write, _) = W::requested();
    let judge = round(&w.returns(write, hands_in(&[("text", None)]))).0;
    assert_eq!(w.returns(judge, hands_in(&[("verdict", Some("yes"))])), vec![]);
    assert_eq!(
        w.on(Event::Paused {
            by: Pauser::Engine,
            why: None,
            waits_for: Vec::new(),
            batch: None,
        }),
        vec![]
    );
    w
}

#[test]
fn a_request_a_person_writes_during_a_pause_waits_for_the_work_to_be_let_on() {
    let mut w = ran_and_paused();
    let (effects, request) = w.person_writes("request");
    assert_eq!(effects, vec![]);
    assert!(matches!(w.decision(), decide::Decision::Paused { .. }));
    let effects = w.on(Event::Resumed);
    let again = w.work.records.started.last().expect("a run").run;
    assert_eq!(effects, vec![round_effect(again, "write", 1, Given::Task)]);
    assert_eq!(start_of(&w, again).1[&BlockId::from("request")], Some(request));
}

#[test]
fn a_cell_entered_for_its_results_is_held_while_a_later_cell_has_what_a_person_wrote() {
    let (mut w, write, _) = W::requested();
    let call = calls_of(&w.returns(write, Came::asks(vec![tool("a")])))[0].0;
    w.on(Event::Paused {
        by: Pauser::Engine,
        why: None,
        waits_for: Vec::new(),
        batch: None,
    });
    // The writer ran for the request; its run given the tool's result waits for the work to be let on, whatever a
    // person writes for a cell after it.
    assert_eq!(w.done(call), vec![]);
    assert_eq!(w.on(wrote("verdict", Outsider::Person, true, Some("no"))), vec![]);
    let effects = w.on(Event::Resumed);
    let results = w.work.records.started.last().expect("a run").run;
    assert_ne!(results, write);
    assert_eq!(
        effects,
        vec![round_effect(results, "write", 1, Given::Results(vec![call]))]
    );
}
