//! What the calls of an agent's round have come to so far is told to the loop while the round runs, and let go of when
//! it ends.

use crate::real::{Fake, Real, ended};

// The fake's plan makes one call to Opus 5.5 of 100 tokens sent and 1,000 read from the cache, prints its result, and
// holds until the test lets it end: while the round runs, the loop holds that call's prompt as the round's context
// and what the call costs, which is known once the program has printed its result (the
// call's own line names a model no earlier report of the work prices); once the work has ended it holds nothing.
#[tokio::test]
async fn what_the_calls_of_a_round_have_come_to_is_told_while_it_runs_and_let_go_of_when_it_ends() {
    let fake = Fake {
        plan_holds_once_returned: true,
        ..Fake::default()
    };
    let mut real = Real::trial(fake);
    let work = real.add().await;
    real.let_on(work);
    real.until(|real| {
        (real.service.driver().rounds_come_to().iter())
            .any(|(_, _, _, going)| going.cost.is_some_and(|cost| cost.value > 0.0))
    })
    .await;
    let held = real.service.driver().rounds_come_to();
    assert_eq!(held.len(), 1, "{held:?}");
    let (held_work, run, round, ref going) = held[0];
    assert_eq!((held_work, run, round), (work, real.run_of(work, "plan"), 1));
    assert_eq!(going.context, Some(1_100), "100 sent and 1,000 read from the cache");
    let cost = going.cost.expect("what the call costs").value;
    assert!(cost > 0.0, "the call is priced at its model's: {cost}");

    real.let_the_plan_go();
    real.until(|real| ended(&real.decision(work))).await;
    assert!(real.service.driver().rounds_come_to().is_empty());
}

// The fake's plan says twice that a call is tried again, then begins another call: while it does, the loop holds the
// program's latest error and when it first said one since it last went on, and nothing once the model goes on; the
// round is not stopped. Fails where the error is not told, a second notice moves the time, it is kept after the model
// goes on, or the round ends.
#[tokio::test]
async fn an_error_the_program_tries_again_is_told_with_when_it_began_until_the_model_goes_on() {
    let fake = Fake {
        plan_retries_once_begun: true,
        ..Fake::default()
    };
    let mut real = Real::trial(fake);
    let work = real.add().await;
    real.let_on(work);
    let reported =
        |real: &Real| (real.service.driver().rounds_come_to().into_iter()).find_map(|(_, _, _, going)| going.reported);
    real.until(|real| reported(real).is_some_and(|r| r.message.contains("attempt 1 of 9")))
        .await;
    let first = reported(&real).expect("an error is held");
    real.until(|real| reported(real).is_some_and(|r| r.message.contains("attempt 2 of 9")))
        .await;
    let second = reported(&real).expect("an error is held");
    assert_eq!(second.since, first.since, "{second:?}");

    real.let_the_model_go_on();
    real.until(|real| reported(real).is_none()).await;
    assert_eq!(real.service.driver().rounds_come_to().len(), 1, "the round goes on");

    // The program is let end, so that the test leaves none running.
    let plan = real.run_of(work, "plan");
    real.let_the_plan_go();
    real.until(|real| real.work(work).spent.contains_key(&(plan, 1))).await;
}

// The owner ends the agent's round under way with the real carriers: the program is stopped, the round comes back as
// ended with what its calls took. It was cut off before the program said what it cost, and no earlier report of the work
// prices its model, so what it cost is not known and the work waits for the owner; let on, the run is given it again.
// Fails where the stopped round is read as a return, its calls are not counted, its cost passes for known, the work does
// not wait, or no further round is given.
#[tokio::test]
async fn a_round_ended_by_hand_stops_its_program_and_is_given_again_with_what_it_took() {
    for restarts in [false, true] {
        let fake = Fake {
            plan_sleeps_once_begun: 30,
            ..Fake::default()
        };
        let mut real = Real::trial(fake);
        let work = real.add().await;
        real.let_on(work);
        real.wait(|real| real.calls().len() == 1).await;
        let plan = real.run_of(work, "plan");
        let stream = real.data.join(format!("rounds/{}/{}-1.stream.jsonl", work.0, plan.0));
        real.wait(|_| std::fs::read_to_string(&stream).is_ok_and(|s| s.contains(r#""type":"assistant""#)))
            .await;
        let began = std::time::Instant::now();
        real.act(
            work,
            service::Act::EndRound {
                why: "It hangs.".to_string(),
            },
        );
        if restarts {
            // The process that asked for the end is gone before the round came back; the next one still stops it.
            real.restart();
        }
        real.until(|real| real.work(work).spent.contains_key(&(plan, 1))).await;
        assert!(
            began.elapsed() < std::time::Duration::from_secs(20),
            "the program was stopped"
        );
        let kept = real.work(work);
        let spent = kept.spent[&(plan, 1)];
        assert_eq!(
            (spent.took.uncached_tokens, spent.took.cached_tokens),
            (100, 1_000),
            "restarts: {restarts}"
        );
        assert!(spent.took.unpriced, "restarts: {restarts}");
        let back = (kept.records.returned.iter())
            .find(|r| r.run == plan)
            .and_then(|r| r.failed)
            .map(|f| f.failure);
        assert_eq!(back, Some(decide::run::Failure::Ended), "restarts: {restarts}");
        assert!(real.paused(work), "restarts: {restarts}");
        real.let_on(work);
        // The round given again is waited for to its end, so that the test leaves no program running.
        real.until(|real| real.work(work).spent.contains_key(&(plan, 2))).await;
    }
}
