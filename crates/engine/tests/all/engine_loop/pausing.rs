//! A pause holds back only what would begin a round: what a round returns is taken, the calls it asks for are made,
//! and the owner is asked at a limit, while no round begins until the work is let on but one of a run that answers a
//! note (`paused_answers`). A request a person writes is no note.

use super::*;

#[test]
fn a_return_handed_in_during_a_pause_finishes_the_run_and_the_next_cells_round_waits_for_the_work_to_be_let_on() {
    let (mut w, write, _) = W::requested();
    assert_eq!(
        w.on(Event::Paused {
            by: Pauser::Person,
            why: None,
            waits_for: Vec::new(),
            batch: None,
            waits_on_owner: false,
        }),
        vec![]
    );
    assert_eq!(w.returns(write, hands_in(&[("text", None)])), vec![]);
    let text = w.last_finished();
    assert_eq!(
        w.work.records.finished.iter().map(|f| f.run).collect::<Vec<_>>(),
        vec![write]
    );
    let effects = w.on(Event::Resumed);
    let judge = w.work.records.started.last().expect("a run").run;
    let start = started_with(
        vec![changed("text", None, false)],
        &[("text", Some(text)), ("opinions", None), ("verdict", None)],
    );
    assert_eq!(effects, vec![round_effect(judge, "judge", 1, Given::Task)]);
    assert_eq!(start_of(&w, judge), start);
}

#[test]
fn a_judge_whose_round_ends_during_a_pause_finishes_and_once_let_on_the_writer_runs_for_both_changes() {
    let (mut w, write, r1) = W::requested();
    let judge = round(&w.returns(write, hands_in(&[("text", None)]))).0;
    let text = w.last_finished();
    w.on(Event::Paused {
        by: Pauser::Person,
        why: None,
        waits_for: Vec::new(),
        batch: None,
        waits_on_owner: false,
    });
    let (effects, r2) = w.person_writes("request");
    assert_eq!(effects, vec![]);
    assert_eq!(w.returns(judge, hands_in(&[("opinions", None)])), vec![]);
    let opinions = w.last_finished();
    assert!(w.work.records.finished.iter().any(|f| f.run == judge));
    let effects = w.on(Event::Resumed);
    let again = w.work.records.started.last().expect("a run").run;
    let start = started_with(
        vec![changed("request", Some(r1), false), changed("opinions", None, true)],
        &[
            ("request", Some(r2)),
            ("opinions", Some(opinions)),
            ("main", None),
            ("text", Some(text)),
        ],
    );
    assert_eq!(effects, vec![round_effect(again, "write", 1, Given::Task)]);
    assert_eq!(start_of(&w, again), start);
}

#[test]
fn calls_asked_for_during_a_pause_are_made_and_the_round_given_their_results_waits_for_the_work_to_be_let_on() {
    let (mut w, write, _) = W::requested();
    w.on(Event::Paused {
        by: Pauser::Person,
        why: None,
        waits_for: Vec::new(),
        batch: None,
        waits_on_owner: false,
    });
    let calls = calls_of(&w.returns(write, Came::asks(vec![tool("a")])));
    assert_eq!(
        calls.iter().map(|(_, r, what)| (*r, what.clone())).collect::<Vec<_>>(),
        vec![(write, Halt::Asked(tool("a")))]
    );
    assert_eq!(w.done(calls[0].0), vec![]);
    let effects = w.on(Event::Resumed);
    let again = w.work.records.started.last().expect("a run").run;
    assert_eq!(
        effects,
        vec![round_effect(again, "write", 1, Given::Results(vec![calls[0].0]))]
    );
}

#[test]
fn a_return_sent_back_during_a_pause_is_given_back_once_the_work_is_let_on() {
    let (mut w, write, _) = W::requested();
    w.on(Event::Paused {
        by: Pauser::Person,
        why: None,
        waits_for: Vec::new(),
        batch: None,
        waits_on_owner: false,
    });
    assert_eq!(w.returns(write, wanting()), vec![]);
    assert_eq!(
        w.on(Event::Resumed),
        vec![round_effect(write, "write", 2, Given::SentBack(wanting_unmet()))]
    );
}

// What the engine decided for the run, to send back what it returned, does not depend on the pause that holds the round
// it would be given in: the pause holds the round, not what is decided.
#[test]
fn the_engine_says_it_would_send_back_a_return_the_pause_holds_back_and_not_one_that_asked_for_calls() {
    let (mut w, write, _) = W::requested();
    w.on(Event::Paused {
        by: Pauser::Person,
        why: None,
        waits_for: Vec::new(),
        batch: None,
        waits_on_owner: false,
    });
    // A round under way returned nothing yet.
    assert!(!engine::sends_back(&w.flow, &w.work, write));
    assert_eq!(w.returns(write, wanting()), vec![]);
    assert!(engine::sends_back(&w.flow, &w.work, write));
    assert_eq!(
        engine::held(&w.flow, &w.work, decide::Room::FREE),
        Some(decide::Holder::Pause)
    );
    // Let on, the round is begun again and the run is under way: nothing to send back.
    w.on(Event::Resumed);
    assert!(!engine::sends_back(&w.flow, &w.work, write));

    let (mut w, write, _) = W::requested();
    w.on(Event::Paused {
        by: Pauser::Person,
        why: None,
        waits_for: Vec::new(),
        batch: None,
        waits_on_owner: false,
    });
    let calls = calls_of(&w.returns(write, Came::asks(vec![tool("a")])));
    assert_eq!(w.done(calls[0].0), vec![]);
    // A run that asked for calls is given their results, not sent back.
    assert!(!engine::sends_back(&w.flow, &w.work, write));
}

#[test]
fn the_owner_is_asked_at_a_limit_during_a_pause() {
    let (mut w, write, _) = W::requested();
    w.returns(write, wanting());
    w.returns(write, wanting());
    w.on(Event::Paused {
        by: Pauser::Person,
        why: None,
        waits_for: Vec::new(),
        batch: None,
        waits_on_owner: false,
    });
    let calls = calls_of(&w.returns(write, wanting()));
    assert_eq!(
        calls.iter().map(|(_, r, what)| (*r, what.clone())).collect::<Vec<_>>(),
        vec![(write, Halt::AtLimit(Limit::Returns { sent_back: 2 }))]
    );
}

#[test]
fn a_cell_that_waits_for_a_calls_result_during_a_pause_is_entered_for_it_and_what_came_since_once_let_on() {
    let (mut w, write, first) = W::requested();
    let call = calls_of(&w.returns(write, Came::asks(vec![tool("a")])))[0].0;
    w.on(Event::Paused {
        by: Pauser::Person,
        why: None,
        waits_for: Vec::new(),
        batch: None,
        waits_on_owner: false,
    });
    let (effects, request) = w.person_writes("request");
    assert_eq!(effects, vec![]);
    assert_eq!(w.done(call), vec![]);
    let effects = w.on(Event::Resumed);
    let again = w.work.records.started.last().expect("a run").run;
    let start = started_with(
        vec![changed("request", None, false), Cause::Results { halts: vec![call] }],
        &[
            ("request", Some(request)),
            ("opinions", None),
            ("main", None),
            ("text", None),
        ],
    );
    assert_eq!(
        effects,
        vec![round_effect(again, "write", 1, Given::Results(vec![call]))]
    );
    assert_eq!(start_of(&w, again), start);
    let _ = first;
}

#[test]
fn the_engine_pausing_a_work_with_a_reason_as_its_round_ends_lets_the_return_be_taken_and_holds_the_next_round() {
    let (mut w, write, _) = W::requested();
    let paused = Event::Paused {
        by: Pauser::Engine,
        why: Some("The work spent more than it may.".to_string()),
        waits_for: Vec::new(),
        batch: None,
        waits_on_owner: false,
    };
    assert_eq!(w.on(paused), vec![]);
    assert_eq!(w.returns(write, hands_in(&[("text", None)])), vec![]);
    assert!(w.work.records.finished.iter().any(|f| f.run == write));
    assert!(matches!(w.decision(), decide::Decision::Paused { .. }));
    let pause = decide::pause(&w.work.records).expect("the work is paused");
    assert_eq!(
        (pause.by, pause.why.as_deref()),
        (Pauser::Engine, Some("The work spent more than it may."))
    );
    // The owner lets it on as from any pause.
    let effects = w.on(Event::Resumed);
    let judge = w.work.records.started.last().expect("a run").run;
    assert_eq!(effects, vec![round_effect(judge, "judge", 1, Given::Task)]);
}

#[test]
fn the_engines_pause_of_a_work_that_has_ended_adds_nothing() {
    let (mut w, write, _) = W::requested();
    assert_eq!(w.on(Event::Cancelled { why: None }), vec![Effect::Stop { run: write }]);
    // The carrier ends the stopped round, asking that the work wait for the owner: the pause comes first.
    let paused = Event::Paused {
        by: Pauser::Engine,
        why: Some("The work spent more than it may.".to_string()),
        waits_for: Vec::new(),
        batch: None,
        waits_on_owner: false,
    };
    let before = w.work.records.clone();
    assert_eq!(w.on(paused), vec![]);
    assert_eq!(w.work.records, before);
    let release = vec![Effect::Release {
        end: decide::End::Cancelled,
    }];
    assert_eq!(w.returns(write, hands_in(&[("text", None)])), release);
    assert!(w.work.records.pauses.is_empty());
    assert!(!decide::paused(&w.work.records));
    assert_eq!(w.decision(), decide::Decision::Ended(decide::End::Cancelled));
}

fn waiting_on_the_owner(by: Pauser, why: Option<&str>) -> Event {
    Event::Paused {
        by,
        why: why.map(str::to_string),
        waits_for: Vec::new(),
        batch: None,
        waits_on_owner: true,
    }
}

#[test]
fn a_persons_pause_that_waits_on_the_owner_is_kept_as_one_with_its_reason() {
    let (mut w, _, _) = W::requested();
    w.on(waiting_on_the_owner(Pauser::Person, Some("Which account runs it?")));
    let held = decide::owner_hold(&w.work.records).expect("the pause waits on the owner");
    assert_eq!(held.why.as_deref(), Some("Which account runs it?"));
    assert_eq!(held.by, Pauser::Person);
    // Letting the work on lifts it with every other pause.
    w.on(Event::Resumed);
    assert!(decide::owner_hold(&w.work.records).is_none());
}

#[test]
fn a_pause_that_waits_on_the_owner_with_no_reason_or_the_engines_is_refused() {
    let (mut w, _, _) = W::requested();
    for event in [
        waiting_on_the_owner(Pauser::Person, None),
        waiting_on_the_owner(Pauser::Person, Some("  ")),
        waiting_on_the_owner(Pauser::Engine, Some("The work spent more than it may.")),
    ] {
        assert_eq!(w.refused(event), Refused::NoReasonForTheOwner);
    }
    assert!(w.work.records.pauses.is_empty(), "nothing was paused");
}
