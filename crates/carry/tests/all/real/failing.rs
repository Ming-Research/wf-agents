//! A round that fails for a cause running it again cannot help pauses its work with the reason, its end kept in the
//! records with its kind; once the owner lets the work on, the run's next round is given what the failed one was, in a
//! session of its own when the prompt was too long or the service's safety check flagged the round. A return the
//! command line gave up on is rebuilt from its stream and taken, and one that cannot be read is sent back, in the
//! session. A session the command line no longer has is begun again, and its round told everything a run's first round
//! is.

use decide::Pauser;
use decide::run::{Failure, Unmet};
use service::Act;
use work::{Back, Given, Why};

use crate::real::levels::{kept, on};
use crate::real::{Fake, Real, ended, rows};

#[tokio::test]
async fn a_failed_round_pauses_the_work_with_the_reason_and_the_next_round_runs_on_resume() {
    let fake = Fake {
        fail_first: true,
        ..Fake::default()
    };
    let mut real = Real::trial(fake);
    let work = real.add().await;
    real.act(work, Act::Resume { why: None });
    real.until(|real| real.failures == 1).await;
    let kept = real.work(work);
    let pause = decide::pause(&kept.records).expect("the work is paused");
    assert_eq!(pause.by, Pauser::Engine);
    let why = pause.why.clone().expect("a reason");
    assert!(
        why.contains("Prompt is too long: the fake fails its first call."),
        "{why}"
    );
    // What the program said says that the prompt is too long; the engine adds only that running it again cannot help.
    assert!(why.contains("Running the round again cannot help."), "{why}");
    let plan_run = kept.records.started[0].run;
    assert_eq!(kept.records.rounds.len(), 1);
    assert_eq!(kept.records.returned.len(), 1, "the plan's round has ended");
    let Some(Back::Failed { why, failure, .. }) = kept.back.get(&(plan_run, 1)).map(|b| &**b) else {
        panic!("the plan's round did not fail: {:?}", kept.back);
    };
    assert_eq!(*failure, Failure::PromptTooLong);
    assert!(
        why.contains("Prompt is too long: the fake fails its first call."),
        "{why}"
    );

    real.act(work, Act::Resume { why: None });
    real.until(|real| ended(&real.decision(work))).await;
    assert_eq!(real.finished(work), ["plan", "build", "review", "merge"]);
    let calls = real.calls();
    assert_eq!(calls.len(), 4, "the plan's program was run twice");
    // The round after the one whose prompt was too long is given the same, and begins a session of its own, recorded
    // with why.
    let kept = real.work(work);
    assert_eq!(kept.given.get(&(plan_run, 2)), Some(&Given::Task));
    assert_eq!(kept.given.get(&(plan_run, 1)), Some(&Given::Task));
    assert_eq!(calls[0].session().0, "--session-id");
    assert_eq!(calls[1].session().0, "--session-id");
    assert_ne!(calls[0].session().1, calls[1].session().1);
    assert!(calls[1].stdin.contains("## Your task"), "{}", calls[1].stdin);
    let too_long = (kept.sessions.iter()).filter(|s| s.why == Why::TooLong).count();
    assert_eq!(too_long, 1, "{:?}", kept.sessions);
    // Each round is kept.
    for n in [1, 2] {
        let base = real.data.join(format!("rounds/{}/{}-{n}", work.0, plan_run.0));
        assert!(base.with_extension("message.md").is_file(), "{}", base.display());
        assert!(base.with_extension("stream.jsonl").is_file(), "{}", base.display());
    }
}

#[tokio::test]
async fn a_round_the_safety_check_flagged_pauses_the_work_and_its_line_begins_a_new_session_for_the_next_round() {
    let fake = Fake {
        flag_first: true,
        ..Fake::default()
    };
    let mut real = Real::trial(fake);
    let work = real.add().await;
    real.act(work, Act::Resume { why: None });
    real.until(|real| real.failures == 1).await;
    let kept = real.work(work);
    let plan_run = kept.records.started[0].run;
    assert!(matches!(
        kept.back.get(&(plan_run, 1)).map(|b| &**b),
        Some(Back::Failed {
            failure: Failure::Flagged,
            ..
        })
    ));
    let pause = decide::pause(&kept.records).expect("the work is paused");
    assert_eq!(pause.by, Pauser::Engine);
    let why = pause.why.clone().expect("a reason");
    assert!(why.contains("safety check flagged the round"), "{why}");
    assert!(why.contains("the safeguards flagged this message"), "{why}");
    assert_eq!(
        real.calls().len(),
        1,
        "the flagged round is not given again before the work is let on"
    );
    let flagged = (kept.sessions.iter()).filter(|s| s.why == Why::Flagged).count();
    assert_eq!(flagged, 1, "{:?}", kept.sessions);

    real.act(work, Act::Resume { why: None });
    real.until(|real| ended(&real.decision(work))).await;
    assert_eq!(real.finished(work), ["plan", "build", "review", "merge"]);
    // The round after the flagged one is given the same, in a session of its own: what the service refused stays in the
    // session that held it.
    let calls = real.calls();
    assert_eq!(calls[0].session().0, "--session-id");
    assert_eq!(calls[1].session().0, "--session-id");
    assert_ne!(calls[0].session().1, calls[1].session().1);
    let kept = real.work(work);
    let flagged = (kept.sessions.iter()).filter(|s| s.why == Why::Flagged).count();
    assert_eq!(
        flagged, 1,
        "no second session is begun for the same round: {:?}",
        kept.sessions
    );
}

#[tokio::test]
async fn a_session_not_found_is_begun_again_with_the_task_and_the_list() {
    let fake = Fake {
        lose_session: true,
        ..Fake::default()
    };
    begun_again(fake).await;
}

// The command line says that the session is not found in a result, the one line it prints, as version 2.1.327 does,
// and nothing on its standard error: the round's next try begins the session under the same id, records it as lost,
// and the round succeeds, as where the command line says it on its standard error. Under a second alone in CI, as the
// test above; no other test holds that form of the command line's refusal.
#[tokio::test]
async fn a_session_a_result_says_is_not_found_is_begun_again_with_the_task_and_the_list() {
    let fake = Fake {
        lose_session: true,
        lose_in_result: true,
        ..Fake::default()
    };
    begun_again(fake).await;
}

/// Runs a work with the fake, whose build's run entered for the check's result is told once that its session is not
/// found, and checks that the round begins the session again under its id, told everything a run's first round is,
/// records it once as lost, that each of its two tries keeps what it ran on, and that nothing failed.
async fn begun_again(fake: Fake) {
    let mut real = Real::trial(fake);
    let work = real.add().await;
    real.act(work, Act::Resume { why: None });
    real.until(|real| ended(&real.decision(work))).await;
    assert_eq!(real.failures, 0);
    let calls = real.calls();
    // The plan, the build's first run, the run entered for the check's result refused and begun again, the review.
    assert_eq!(calls.len(), 5);
    let (refused, again) = (&calls[2], &calls[3]);
    assert_eq!(refused.session().0, "--resume");
    assert!(
        refused.stdin.contains("As given before in this session"),
        "a round that goes on is told its task by its held line: {}",
        refused.stdin
    );
    assert_eq!(again.session(), ("--session-id", refused.session().1));
    let lost = (real.work(work).sessions.iter())
        .filter(|s| s.line == "engineer" && s.why == Why::Lost)
        .count();
    assert_eq!(lost, 1, "the session begun again is recorded once, with why");
    for part in [
        "## Your task\n\nBuild",
        "## What this cell returns",
        "## The results of what you asked for",
    ] {
        assert!(again.stdin.contains(part), "{part} is missing from:\n{}", again.stdin);
    }
    let build = real.run_of(work, "build");
    let base = real.data.join(format!("rounds/{}/{}-1", work.0, build.0));
    assert_eq!(
        std::fs::read_to_string(base.with_extension("message.2.md")).unwrap(),
        again.stdin
    );
    // The round tried again keeps what each of its tries ran on.
    assert_eq!(kept(&real, work, "build", 1, 1), on(&real, "1", "claude-haiku-5-5"));
    assert_eq!(kept(&real, work, "build", 1, 2), on(&real, "1", "claude-haiku-5-5"));
}

#[tokio::test]
async fn a_session_lost_on_a_later_run_is_begun_again_with_the_task_and_the_runs_own_results() {
    let fake = Fake {
        lose_session: true,
        question_first: true,
        ..Fake::default()
    };
    let mut real = Real::trial(fake);
    let work = real.add().await;
    real.act(work, Act::Resume { why: None });
    // The build's question waits for the owner: the work waits at the build until the owner answers.
    real.until(|real| real.waited_question(work).is_some()).await;
    real.answer(work);
    let answer = "answered:\n- option 1, the first name";
    real.until(|real| ended(&real.decision(work))).await;
    let calls = real.calls();
    // The plan, the build's question, its query of the check once the owner answered, the run entered for the check's
    // result refused and begun again, the review.
    assert_eq!(calls.len(), 6);
    let again = &calls[4];
    assert_eq!(again.session().0, "--session-id");
    assert!(again.stdin.starts_with("# Build\n"), "{}", again.stdin);
    let checked = rows(r#"{"sql":"select the check"}"#);
    for part in ["## Your task", "## The results of what you asked for", &checked] {
        assert!(again.stdin.contains(part), "{part} is missing from:\n{}", again.stdin);
    }
    // The session begun again is filled with what the build reads, the owner's answer among it, in the words of the
    // block the answer wrote.
    assert!(
        again.stdin.contains(answer),
        "the answer is missing from: {}",
        again.stdin
    );
}

/// The fake whose first call prints an error that cost eighty cents, every later call saying it spent five cents.
fn erring() -> Fake {
    Fake {
        error_first: true,
        cost: "0.05",
        ..Fake::default()
    }
}

#[tokio::test]
async fn a_failed_round_whose_result_says_what_it_cost_is_charged_it_and_the_next_round_only_its_own() {
    let mut real = Real::trial(erring());
    let work = real.add().await;
    real.act(work, Act::Resume { why: None });
    real.until(|real| real.failures == 1).await;
    let kept = real.work(work);
    let plan_run = kept.records.started[0].run;
    let Some(Back::Failed { why, failure, .. }) = kept.back.get(&(plan_run, 1)).map(|b| &**b) else {
        panic!("the plan's round did not fail: {:?}", kept.back);
    };
    assert!(why.contains(crate::real::GAVE_UP), "{why}");
    assert_eq!(*failure, Failure::Unreadable);
    assert!(decide::pause(&kept.records).is_none(), "the work is paused");
    let failed = kept.spent[&(plan_run, 1)];
    assert_eq!(
        (
            failed.took.usd_micros,
            failed.took.uncached_tokens,
            failed.took.output_tokens
        ),
        (800_000, 1000, 300)
    );

    // What could not be read is sent back, in the session, without the owner.
    real.until(|real| ended(&real.decision(work))).await;
    let kept = real.work(work);
    assert!(
        matches!(kept.given.get(&(plan_run, 2)), Some(Given::SentBack(unmet)) if matches!(unmet[..], [Unmet::Unreadable { .. }])),
        "{:?}",
        kept.given.get(&(plan_run, 2))
    );
    // The next round goes on in the session the failed one began, and is charged only what it cost more.
    let calls = real.calls();
    assert_eq!(calls[1].session().0, "--resume");
    assert_eq!(kept.spent[&(plan_run, 2)].took.usd_micros, 50_000);
    let total: u64 = kept.spent.values().map(|s| s.took.usd_micros).sum();
    assert!(
        total >= 850_000,
        "the work's total, {total}, leaves out the failed round"
    );
}

// A round whose program crashed before its result, the work's first, has no earlier report of its model to price its
// calls by: what it cost is not known, and is kept and said so, never as nothing, and the work waits for the owner, as
// what it spent cannot be held to its budget. Fails where a call is priced from a table of models by their names.
#[tokio::test]
async fn a_round_whose_program_crashed_before_its_result_has_a_cost_not_known_and_waits_for_the_owner() {
    let fake = Fake {
        crashes_first: true,
        ..Fake::default()
    };
    let mut real = Real::trial(fake);
    let work = real.add().await;
    real.act(work, Act::Resume { why: None });
    real.until(|real| real.failures == 1).await;
    let kept = real.work(work);
    let plan_run = kept.records.started[0].run;
    let spent = kept.spent[&(plan_run, 1)];
    assert_eq!(
        (spent.took.usd_micros, spent.took.unpriced),
        (0, true),
        "what it cost is not known"
    );
    let measures = work::measured::of_round(&kept.measured, plan_run, 1).expect("its calls are measured");
    assert!(measures.priced, "what it took is worked out from its calls");
    let why = decide::pause(&kept.records)
        .and_then(|p| p.why.clone())
        .expect("the work waits for the owner");
    assert!(why.contains("is not known"), "{why}");
}

#[tokio::test]
async fn a_return_the_command_line_gave_up_on_is_rebuilt_from_its_stream_and_taken() {
    let fake = Fake {
        refuses_first: true,
        ..Fake::default()
    };
    let mut real = Real::trial(fake);
    let work = real.add().await;
    real.act(work, Act::Resume { why: None });
    real.until(|real| ended(&real.decision(work))).await;
    assert_eq!(real.failures, 0, "no round failed");
    assert_eq!(real.calls().len(), 3, "the plan's program was run once");
    let kept = real.work(work);
    let plan_run = kept.records.started[0].run;
    let Some(Back::Returned { handed, .. }) = kept.back.get(&(plan_run, 1)).map(|b| &**b) else {
        panic!("the plan's round handed nothing in: {:?}", kept.back);
    };
    let handed: Vec<(&str, &str)> = (handed.iter())
        .map(|h| (h.block.0.as_str(), h.content.as_str()))
        .collect();
    assert_eq!(handed, [("plan", "Greet by name.")]);
    assert_eq!(
        kept.spent[&(plan_run, 1)].took.usd_micros,
        400_000,
        "what the call cost"
    );
    // What is kept of the stream holds the pieces the return was rebuilt from.
    let stream = real
        .data
        .join(format!("rounds/{}/{}-1.stream.jsonl", work.0, plan_run.0));
    let stream = std::fs::read_to_string(stream).expect("the stream is kept");
    assert_eq!(stream.matches("input_json_delta").count(), 4, "{stream}");
}

#[tokio::test]
async fn a_failed_round_that_takes_the_work_over_its_budget_says_both() {
    let mut real = Real::open(crate::real::On::Trial, erring(), Some(0.5), "true");
    let work = real.add().await;
    real.act(work, Act::Resume { why: None });
    real.until(|real| real.failures == 1).await;
    let kept = real.work(work);
    let why = decide::pause(&kept.records)
        .and_then(|p| p.why.clone())
        .expect("a reason");
    assert!(why.contains(crate::real::GAVE_UP), "{why}");
    assert!(why.contains("over its budget of $0.50"), "{why}");
    // The failure is said by a sentence of the words beside the flows with its cause after a colon, then the budget's
    // sentence follows, so that the reason reads as sentences through.
    assert!(why.starts_with("The round failed too. The cause: "), "{why}");
    assert!(why.contains(". It has spent $"), "{why}");
}

// A round of a line that may change the work, whose branch cannot be read as it ends (its worktree is gone, which no git
// command run in it can read, the flow having the work's head as a datum), fails and pauses its work, saying why, as a round of a line of tests does: its change is
// not taken for nothing committed, which the work would go on from as if the round had changed nothing. Well under a
// second alone, on the fake agent; it catches a branch read that fails being taken as an empty list of changes.
#[tokio::test]
async fn a_round_of_a_line_that_may_change_the_work_whose_branch_cannot_be_read_as_it_ends_fails_and_its_work_waits() {
    let fake = Fake {
        build_loses_its_worktree: true,
        ..Fake::default()
    };
    let mut real = Real::open(crate::real::On::Head, fake, None, "true");
    let work = real.add().await;
    real.act(work, Act::Resume { why: None });
    real.until(|real| real.failures == 1).await;
    let kept = real.work(work);
    let build = real.run_of(work, "build");
    let Some(Back::Failed { why, failure, .. }) = kept.back.get(&(build, 1)).map(|b| &**b) else {
        panic!("the build's round did not fail: {:?}", kept.back);
    };
    assert_eq!(*failure, Failure::Other);
    assert!(why.contains("the work's branch could not be read: "), "{why}");
    assert!(decide::pause(&kept.records).is_some(), "the work waits");
}

// A round of a line that may change the work, whose change under the protected paths cannot be looked at as it ends
// (the branch's reference is gone, though what it committed is kept), fails and pauses its work, saying why: it is not
// taken for a change that asks nothing. Well under a second alone, on the fake agent; it catches a failed look at the
// protected paths being taken as one that found nothing to ask.
#[tokio::test]
async fn a_round_of_a_line_that_may_change_the_work_whose_protected_paths_cannot_be_looked_at_as_it_ends_fails_and_its_work_waits()
 {
    let fake = Fake {
        build_loses_its_branch: true,
        ..Fake::default()
    };
    let mut real = Real::trial(fake);
    let work = real.add().await;
    real.act(work, Act::Resume { why: None });
    real.until(|real| real.failures == 1).await;
    let kept = real.work(work);
    let build = real.run_of(work, "build");
    let Some(Back::Failed { why, failure, .. }) = kept.back.get(&(build, 1)).map(|b| &**b) else {
        panic!("the build's round did not fail: {:?}", kept.back);
    };
    assert_eq!(*failure, Failure::Other);
    assert!(
        why.contains("the change under the protected paths could not be looked at: "),
        "{why}"
    );
    assert!(decide::pause(&kept.records).is_some(), "the work waits");
}
