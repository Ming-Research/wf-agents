//! A round that fails is handled as the kind of its cause says. In passing it waits, as a call the engine makes whose
//! time the clock gives, before it is tried again, and so many in a row pause the work; what could not be read is sent
//! back; a provider refusal pauses the work on the first failure; a cause every work shares pauses
//! nothing, and holds the agents' rounds only through the gate whatever drives the engine gives it.

use decide::run::{FIRST_WAIT, Failure, PASSING};
use decide::{Hindrance, Obstacle, Retry};
use engine::{Back, Gate, handle_with};
use work::Fill;

use engine::spoken::To;

use super::questions::{asked, researching};
use super::*;

/// The round under way of the run fails for a cause of this kind.
fn failed_as(run: RunId, failure: Failure) -> Event {
    Event::Failed {
        run,
        why: format!("it failed: {failure:?}"),
        failure,
        resets: None,
        hindrance: None,
        outside: Vec::new(),
        spent: spent(1),
        stopped_after_ms: None,
    }
}

/// The one call given to be made, the engine's wait, with when it is over.
fn wait_of(effects: &[Effect]) -> (HaltId, Time, u32) {
    match calls_of(effects)[..] {
        [(call, _, Halt::Wait { until, failed })] => (call, until, failed),
        ref other => panic!("not one wait: {other:?}"),
    }
}

#[test]
fn a_round_that_failed_in_passing_waits_from_its_end_and_is_then_given_again() {
    let (mut w, write, _) = W::requested();
    let failed_at = w.clock;
    let effects = w.on(failed_as(write, Failure::Passing));
    assert!(!decide::paused(&w.work.records), "a failure in passing pauses nothing");
    let (call, until, failed) = wait_of(&effects);
    assert_eq!((until, failed), (Time(failed_at + FIRST_WAIT), 1));
    assert_eq!(
        w.work.back.get(&(write, 1)).map(|b| &**b),
        Some(&Back::Failed {
            why: "it failed: Passing".to_string(),
            failure: Failure::Passing,
            resets: None,
            hindrance: None,
            outside: Vec::new(),
        })
    );
    // The work waits for the engine's call, which is pending until its time has come.
    assert!(matches!(w.decision(), decide::Decision::Wait { .. }));
    assert_eq!(pending(&w.flow, &w.work), effects);
    assert_eq!(w.done(call), vec![round_effect(write, "write", 2, Given::Task)]);
    // The second in a row waits twice as long.
    let failed_at = w.clock;
    let (_, until, failed) = wait_of(&w.on(failed_as(write, Failure::Passing)));
    assert_eq!((until, failed), (Time(failed_at + 2 * FIRST_WAIT), 2));
}

#[test]
fn so_many_failures_in_passing_in_a_row_pause_the_work_and_once_let_on_it_is_tried_at_once() {
    let (mut w, write, _) = W::requested();
    for n in 1..=PASSING as usize {
        let (call, ..) = wait_of(&w.on(failed_as(write, Failure::Passing)));
        assert_eq!(w.done(call), vec![round_effect(write, "write", n + 1, Given::Task)]);
    }
    assert_eq!(w.on(failed_as(write, Failure::Passing)), vec![]);
    let pause = decide::pause(&w.work.records).expect("the work is paused");
    assert_eq!(pause.by, Pauser::Engine);
    let why = pause.why.clone().unwrap_or_default();
    assert!(why.contains(&format!("{} times in a row", PASSING + 1)), "{why}");
    let next = PASSING as usize + 2;
    assert_eq!(
        w.on(Event::Resumed),
        vec![round_effect(write, "write", next, Given::Task)]
    );
    // Counted anew from there: the next failure waits as the first did.
    let (_, _, failed) = wait_of(&w.on(failed_as(write, Failure::Passing)));
    assert_eq!(failed, 1);
}

// What the carrier of an engine's act reads to give a round its limit: the failures in passing before the round under
// way, as the work's records say them, in a row from the one before it and from the owner's last letting-on. Fails
// where the round under way is in the row, which has returned nothing and ends it at none.
#[test]
fn the_failures_in_passing_before_the_round_under_way_are_read_from_the_works_records() {
    let (mut w, write, _) = W::requested();
    assert_eq!(engine::passing_before(&w.flow, &w.work, write, 1).expect("held"), 0);
    for n in 1..=PASSING as usize {
        let (call, ..) = wait_of(&w.on(failed_as(write, Failure::Passing)));
        w.done(call);
        assert_eq!(
            engine::passing_before(&w.flow, &w.work, write, n + 1).expect("held"),
            n as u32,
            "round {}",
            n + 1
        );
    }
    // The ninth failure pauses the work, and the round the owner lets it go on with counts them anew.
    w.on(failed_as(write, Failure::Passing));
    w.on(Event::Resumed);
    let next = PASSING as usize + 2;
    assert_eq!(engine::passing_before(&w.flow, &w.work, write, next).expect("held"), 0);
}

// The failures in a row are counted from the owner's last letting-on of a pause of the work's own: a pause of every work
// written in a batch and let on again, as records kept from a restart and Start all hold, leaves them counted. Fails
// where such a letting-on counts: the next failure then waits as the first of a row, and the work is not paused.
#[test]
fn a_pause_written_in_a_batch_and_let_on_leaves_the_failures_in_passing_counted() {
    let (mut w, write, _) = W::requested();
    for n in 1..=PASSING as usize {
        let (call, ..) = wait_of(&w.on(failed_as(write, Failure::Passing)));
        assert_eq!(w.done(call), vec![round_effect(write, "write", n + 1, Given::Task)]);
    }
    // A pause of a batch holds nothing now, so the engine takes no letting on of it: both are written as kept.
    for (paused, by, batch) in [(true, Pauser::Engine, Some(1)), (false, Pauser::Person, None)] {
        let at = w.work.tick();
        w.work.records.push_pauses(decide::Pause {
            paused,
            at,
            by,
            why: paused.then(|| "The engine paused every work.".to_string()),
            waits_for: Vec::new(),
            batch,
            waits_on_owner: false,
        });
    }
    assert_eq!(w.on(failed_as(write, Failure::Passing)), vec![]);
    let pause = decide::pause(&w.work.records).expect("the work is paused");
    assert!(pause.batch.is_none(), "{pause:?}");
    assert!(
        pause
            .why
            .clone()
            .unwrap_or_default()
            .contains(&format!("{} times in a row", PASSING + 1)),
        "{pause:?}"
    );
}

#[test]
fn a_return_that_could_not_be_read_is_sent_back_in_its_session_without_a_pause() {
    let (mut w, write, _) = W::requested();
    let effects = w.on(failed_as(write, Failure::Unreadable));
    assert!(!decide::paused(&w.work.records));
    let unmet = vec![Unmet::Unreadable {
        why: "it failed: Unreadable".to_string(),
    }];
    assert_eq!(effects, vec![round_effect(write, "write", 2, Given::SentBack(unmet))]);
}

#[test]
fn a_provider_safety_refusal_pauses_the_work_without_giving_another_round_until_it_is_let_on() {
    let (mut w, write, _) = W::requested();
    assert_eq!(w.on(failed_as(write, Failure::Flagged)), vec![]);
    assert!(decide::paused(&w.work.records));
    assert_eq!(w.on(Event::Look), vec![]);
    // Nothing holds the work beside the pause: letting it on gives the round again, as for any failed round.
    assert_eq!(w.on(Event::Resumed), vec![round_effect(write, "write", 2, Given::Task)]);
}

// The reason says what the flagged round's message was made of, as the records say what was filled into its session for
// its latest try, so that whoever reads it can tell the message that was refused from a later one. Fails where the
// reason is the plain one of a failed round, or names the parts of an earlier try or another round.
#[test]
fn a_flagged_round_pauses_the_work_saying_what_its_message_was_made_of() {
    let (mut w, write, _) = W::requested();
    let fill = |part: &str| Fill::Part {
        part: part.to_string(),
        digest: "d".to_string(),
    };
    w.on(Event::Filled {
        run: write,
        attempt: 1,
        fills: vec![fill("earlier")],
    });
    w.on(Event::Filled {
        run: write,
        attempt: 2,
        fills: vec![
            fill("task"),
            Fill::Whole {
                block: BlockId::from("request"),
                version: Seq(1),
            },
            Fill::Results(vec![HaltId(1)]),
            Fill::SentBack { round: 1 },
        ],
    });
    w.on(failed_as(write, Failure::Flagged));
    let pause = decide::pause(&w.work.records).expect("the work is paused");
    assert_eq!(
        pause.why.as_deref(),
        Some(
            "The model service's safety check flagged the round. Its message was made of: task, request, results, \
             sent-back reason. The cause: it failed: Flagged."
        )
    );
}

#[test]
fn a_prompt_too_long_pauses_the_work_saying_so() {
    let (mut w, write, _) = W::requested();
    assert_eq!(w.on(failed_as(write, Failure::PromptTooLong)), vec![]);
    let pause = decide::pause(&w.work.records).expect("the work is paused");
    // What the round's program said says that the prompt is too long, and the engine adds only what follows.
    let why = pause.why.as_deref().unwrap_or_default();
    assert!(
        why.contains("cannot help") && why.contains("it failed: PromptTooLong"),
        "{pause:?}"
    );
}

// The reason the engine stores is a sentence of the words beside the flows with the cause, whoever wrote it and however
// it begins, after a colon: the owner's card says "The engine paused the work." before it.
#[test]
fn a_round_that_failed_for_another_cause_pauses_the_work_with_a_sentence_and_the_cause_after_a_colon() {
    let (mut w, write, _) = W::requested();
    let cause = "the command line's result holds no structured return";
    w.on(Event::Failed {
        run: write,
        why: cause.to_string(),
        failure: Failure::Other,
        resets: None,
        hindrance: None,
        outside: Vec::new(),
        spent: spent(1),
        stopped_after_ms: None,
    });
    let pause = decide::pause(&w.work.records).expect("the work is paused");
    let said = format!("The round failed. The cause: {cause}.");
    assert_eq!(pause.why.as_deref(), Some(said.as_str()));
}

// Every reason the engine stores as it pauses a work for a failed round is a sentence of the words beside the flows,
// the cause after a colon, whatever the cause is. The sentences are written here as they stand in `waits.toml`, and the
// cause as the round's carrier gave it, with a full stop added, so that a reason that is only the cause, or the cause
// before a sentence, or a sentence with no colon, fails. All four are compared at once, so that one failing shows each
// that does.
#[test]
fn each_reason_a_failed_round_pauses_the_work_with_is_a_sentence_and_its_cause_after_a_colon() {
    let paused = |w: &W| match decide::pause(&w.work.records) {
        Some(pause) => pause.why.clone().unwrap_or_default(),
        None => "the work is not paused".to_string(),
    };
    let failed = PASSING + 1;
    let mut got = Vec::new();

    let (mut w, write, _) = W::requested();
    w.on(failed_as(write, Failure::PromptTooLong));
    got.push(("too long", paused(&w)));

    let (mut w, write, _) = W::requested();
    for _ in 0..PASSING {
        let (call, ..) = wait_of(&w.on(failed_as(write, Failure::Passing)));
        w.done(call);
    }
    w.on(failed_as(write, Failure::Passing));
    got.push(("in passing", paused(&w)));

    let (mut w, write, _) = W::requested();
    w.on(failed_as(write, Failure::Flagged));
    got.push(("provider refusal", paused(&w)));

    let (mut w, write, _) = W::requested();
    for _ in 0..=PASSING {
        w.on(failed_as(write, Failure::Offline));
        w.on(Event::Look);
    }
    got.push(("outside every work", paused(&w)));

    let want = [
        (
            "too long",
            "Running the round again cannot help. The cause: it failed: PromptTooLong.".to_string(),
        ),
        (
            "in passing",
            format!(
                "The round failed in passing {failed} times in a row, and running it again has not helped. The cause: \
                 it failed: Passing."
            ),
        ),
        (
            "provider refusal",
            "The model service's safety check flagged the round. Its message was made of: not known. The cause: it \
             failed: Flagged."
                .to_string(),
        ),
        (
            "outside every work",
            format!(
                "The round failed {failed} times in a row for a cause outside every work. It was tried again each \
                 time the engine's check found the outside working. The cause: it failed: Offline."
            ),
        ),
    ];
    assert_eq!(got, want);
}

#[test]
fn a_cause_every_work_shares_pauses_nothing_and_the_shut_gate_holds_only_agents_rounds() {
    let (mut w, write, _) = W::requested();
    let now = w.tick();
    let shut =
        |w: &mut W, now: Time, event| handle_with(&w.flow, &mut w.work, now.into(), event, Gate::Agents).unwrap();
    assert_eq!(shut(&mut w, now, failed_as(write, Failure::UsageLimit)), vec![]);
    assert!(!decide::paused(&w.work.records), "the limit is no pause of the work");
    // While the gate is shut, the round is not given again, and nothing is started: an agent's run waits.
    let now = w.tick();
    assert_eq!(shut(&mut w, now, Event::Look), vec![]);
    assert_eq!(w.work.records.rounds.len(), 1);
    // Once it opens, the round is given again, given what the failed one was.
    assert_eq!(w.on(Event::Look), vec![round_effect(write, "write", 2, Given::Task)]);
    // The judge, an agent's cell, is not started while it is shut; the merge, the engine's own act, is.
    let now = w.tick();
    let returned = Event::Returned {
        run: write,
        came: hands_in(&[("text", None)]),
        spent: spent(2),
    };
    assert_eq!(shut(&mut w, now, returned), vec![]);
    let judges = (w.work.records.started.iter())
        .filter(|s| s.cell.as_str() == "judge")
        .count();
    assert_eq!(judges, 0, "an agent's cell started while the gate was shut");
    let (judge, ..) = round(&w.on(Event::Look));
    let effects = w.returns(judge, hands_in(&[("verdict", Some("yes"))]));
    assert_eq!(effects, vec![]);
    let now = w.tick();
    let go = wrote("go", Outsider::Person, true, Some("yes"));
    let (_, cell, ..) = round(&shut(&mut w, now, go));
    assert_eq!(cell, "merge");
}

/// What keeps the host from the round's act: the network failed.
fn network() -> Hindrance {
    Hindrance {
        obstacle: Obstacle::Network,
        retry: None,
    }
}

// A network that comes and goes: the engine's act is held while the look at the host reaches it, and waited out with
// every work while it does not. Rounds of the engine's own cell spend nothing, so however many of them met the network
// out of reach, in a row with the held ones between, the work is not paused; the same count of an agent's rounds
// pauses it, as the test above shows. The flow, not the failure, says which cell is the engine's.
#[test]
fn a_network_out_of_reach_at_a_cell_of_the_engine_pauses_nothing_however_often_it_comes_and_goes() {
    let (mut w, write, _) = W::requested();
    w.lets_merge();
    let judge = round(&w.returns(write, hands_in(&[("text", None)]))).0;
    let merge = round(&w.returns(judge, hands_in(&[("verdict", Some("yes"))]))).0;
    for i in 0..2 * (PASSING as usize + 1) + 2 {
        let effects = if i % 2 == 0 {
            w.on(failed_as(merge, Failure::Offline))
        } else {
            let (call, ..) = wait_of(&w.on(kept_as(merge, network())));
            w.done(call)
        };
        assert!(!decide::paused(&w.work.records), "{} rounds met the network", i + 1);
        assert_eq!(round(&effects).1, "merge", "{} rounds met the network", i + 1);
    }
}

#[test]
fn a_message_s_round_that_failed_in_passing_over_its_budget_waits_and_is_then_held_for_the_owner() {
    let (mut w, research) = researching();
    let mut came = Came::hands_in(vec![handed("plan", None)]);
    came.said.questions = vec![asked("which", true)];
    assert_eq!(w.returns(research, came), vec![]);
    w.on(Event::Paused {
        by: Pauser::Person,
        why: None,
        waits_for: Vec::new(),
        batch: None,
    });
    // The owner's message is answered while the work is paused.
    let effects = w.on(Event::Said {
        to: To::Line("main".into()),
        words: "Keep it short.".to_string(),
    });
    let (note, cell, ..) = round(&effects);
    // Its round takes the work over its budget, which its carrier says before the round's end, and fails in passing.
    w.on(Event::Paused {
        by: Pauser::Engine,
        why: Some("over its budget".to_string()),
        waits_for: Vec::new(),
        batch: None,
    });
    let (call, ..) = wait_of(&w.on(failed_as(note, Failure::Passing)));
    assert_eq!(
        w.done(call),
        vec![],
        "the round after it was given though the engine paused the work for it"
    );
    assert_eq!(w.on(Event::Resumed), vec![round_effect(note, &cell, 2, Given::Task)]);
}

/// The round under way of the run fails because the host only kept the engine's act from running for now, for this
/// reason.
fn kept_as(run: RunId, hindrance: Hindrance) -> Event {
    Event::Failed {
        run,
        why: format!("the host kept it from running: {hindrance:?}"),
        failure: Failure::Held,
        resets: None,
        hindrance: Some(hindrance),
        spent: spent(1),
        outside: Vec::new(),
        stopped_after_ms: None,
    }
}

/// What keeps the host from the round's act: its limit on requests, naming when it may be asked again as given.
fn limit(retry: Option<Retry>) -> Hindrance {
    Hindrance {
        obstacle: Obstacle::Limit,
        retry,
    }
}

#[test]
fn a_round_the_host_kept_from_running_waits_until_the_host_says_and_no_number_of_them_pauses_the_work() {
    let (mut w, write, _) = W::requested();
    let hour = limit(Some(Retry::In(3600)));
    for n in 1..=PASSING as usize + 12 {
        let failed_at = w.clock;
        let (call, until, failed) = wait_of(&w.on(kept_as(write, hour)));
        assert!(!decide::paused(&w.work.records), "{n} in a row pause nothing");
        assert_eq!(
            (until, failed),
            (Time(failed_at + 3_601_000), n as u32),
            "{n} in a row wait for the host's hour"
        );
        assert_eq!(w.done(call), vec![round_effect(write, "write", n + 1, Given::Task)]);
    }
    // What kept the host from running the act is kept with the round, beside its kind.
    assert!(matches!(
        w.work.back.get(&(write, 1)).map(|b| &**b),
        Some(Back::Failed { failure: Failure::Held, hindrance: Some(kept), .. }) if *kept == hour
    ));
    // The failures in passing that follow are counted from the first.
    let failed_at = w.clock;
    let (_, until, failed) = wait_of(&w.on(failed_as(write, Failure::Passing)));
    assert_eq!((until, failed), (Time(failed_at + FIRST_WAIT), 1));
    assert!(!decide::paused(&w.work.records));
}

#[test]
fn a_round_the_host_kept_from_running_until_a_time_waits_not_before_it_and_a_past_time_waits_the_backoff() {
    let (mut w, write, _) = W::requested();
    let failed_at = w.clock;
    let reset = (failed_at + 3_600_000) / 1000;
    let (call, until, _) = wait_of(&w.on(kept_as(write, limit(Some(Retry::At(reset))))));
    assert_eq!(until, Time(reset * 1000 + 1000));
    assert_eq!(w.done(call), vec![round_effect(write, "write", 2, Given::Task)]);
    // A reset that is long past is no wait in the past: the round waits the backoff of the second round so kept in a row.
    let failed_at = w.clock;
    let (call, until, _) = wait_of(&w.on(kept_as(write, limit(Some(Retry::At(0))))));
    assert_eq!(until, Time(failed_at + 2 * FIRST_WAIT));
    assert_eq!(w.done(call), vec![round_effect(write, "write", 3, Given::Task)]);
    // A word of forever does not overflow.
    let (_, until, _) = wait_of(&w.on(kept_as(write, limit(Some(Retry::In(u64::MAX))))));
    assert_eq!(until, Time(u64::MAX));
}
