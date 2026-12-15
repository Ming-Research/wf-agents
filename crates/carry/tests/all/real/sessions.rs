//! Rounds use the compaction override unless a line starts fresh at its own limit.
//! A compaction is counted and adds only the tools' reminder.

use service::Act;

use crate::real::levels::{kept, kept_of, on, runs_of};
use crate::real::{Call, Fake, On, Real, ended};

#[tokio::test]
async fn a_round_ending_with_more_context_than_the_installations_number_has_its_line_go_on_in_its_session() {
    let fake = Fake {
        context: Some(600_000),
        ..Fake::default()
    };
    let mut real = Real::trial(fake);
    let work = real.add().await;
    real.act(work, Act::Resume { why: None });
    real.until(|real| ended(&real.decision(work))).await;
    let calls = real.calls();
    assert_eq!(calls.len(), 3);
    let (plan, build) = (calls[0].session(), calls[1].session());
    assert_eq!(plan.0, "--session-id");
    assert_eq!(
        build,
        ("--resume", plan.1),
        "the build goes on in the session the plan began"
    );
    // Every round gives the program the installation's number as the context at which it compacts the session.
    for call in &calls {
        let at = (call.args.iter()).position(|a| a == "--autocompact");
        let given = at.map(|i| call.args[i + 1].as_str());
        assert_eq!(given, Some("500000"), "{:?}", call.args);
    }
    let kept = real.work(work);
    assert!(
        (kept.sessions.iter()).all(|s| s.line != "engineer"),
        "the engineer's line began no new session: {:?}",
        kept.sessions
    );
    assert!(
        (kept.spent.values().filter(|spent| spent.took.uncached_tokens > 0))
            .all(|spent| spent.context_tokens == Some(600_000)),
        "each agent's round's context is recorded"
    );
}

// A line can opt into fresh sessions in the flow while the level leaves the limit unset.
#[tokio::test]
async fn a_line_without_a_session_limit_keeps_its_session_and_the_model_default() {
    let fake = Fake {
        context: Some(600_000),
        ..Fake::default()
    };
    let mut real = Real::open_as(On::AnewAtLimit, fake, None, "true", |before| {
        for table in before.settings.agents.programs.values_mut() {
            table.new_session_at.clear();
            table.compact_at.clear();
        }
    });
    let work = real.add().await;
    real.act(work, Act::Resume { why: None });
    real.until(|real| ended(&real.decision(work))).await;
    let calls = real.calls();
    assert_eq!(calls.len(), 3);
    assert_eq!(calls[1].session().0, "--resume");
    assert_eq!(calls[1].session().1, calls[0].session().1);
    assert!(
        calls
            .iter()
            .all(|call| !call.args.iter().any(|arg| arg == "--autocompact"))
    );
    assert!(real.work(work).sessions.iter().all(|s| s.line != "engineer"));
}

// Claude delays compaction on a line that starts fresh. Its next run starts at the session
// limit, while the reviewer's ordinary session gets the separate compaction override.
#[tokio::test]
async fn a_line_that_starts_fresh_defers_compaction_and_uses_its_own_limit() {
    let fake = Fake {
        context: Some(600_000),
        ..Fake::default()
    };
    let mut real = Real::open_as(On::AnewAtLimit, fake, None, "true", |before| {
        for table in before.settings.agents.programs.values_mut() {
            for limit in table.new_session_at.values_mut() {
                *limit = 550_000;
            }
        }
    });
    let work = real.add().await;
    real.act(work, Act::Resume { why: None });
    real.until(|real| ended(&real.decision(work))).await;
    let calls = real.calls();
    assert_eq!(calls.len(), 3);
    let (plan, build, review) = (&calls[0], &calls[1], &calls[2]);
    assert!(plan.of("Plan") && build.of("Build") && review.of("Review"));
    let compact_at = |call: &Call| {
        let at = (call.args.iter()).position(|a| a == "--autocompact");
        at.map(|i| call.args[i + 1].clone())
    };
    for call in [plan, build] {
        assert_eq!(compact_at(call).as_deref(), Some("1000000"), "{:?}", call.args);
    }
    assert_eq!(compact_at(review).as_deref(), Some("500000"), "{:?}", review.args);
    assert_eq!(build.session().0, "--session-id", "the build begins a new session");
    assert_ne!(build.session().1, plan.session().1);
    let kept = real.work(work);
    let limit = work::Why::Limit {
        context: 600_000,
        limit: 550_000,
    };
    let engineer: Vec<&work::Why> = (kept.sessions.iter())
        .filter(|s| s.line == "engineer")
        .map(|s| &s.why)
        .collect();
    assert!(
        !engineer.is_empty() && engineer.iter().all(|why| **why == limit),
        "{:?}",
        kept.sessions
    );
}

#[tokio::test]
async fn a_compaction_within_a_round_is_counted_and_prints_only_the_tools_reminder() {
    let fake = Fake {
        compacts: true,
        ..Fake::default()
    };
    let mut real = Real::trial(fake);
    let work = real.add().await;
    real.act(work, Act::Resume { why: None });
    real.until(|real| ended(&real.decision(work))).await;
    let calls = real.calls();
    assert!(calls[1].of("Build"), "{}", calls[1].stdin);
    // Only the build can ask for a tool in this flow, and it can ask only for a query.
    let output = |n| std::fs::read_to_string(real.calls_dir().join(format!("{n}.again"))).expect("the hook ran");
    assert_eq!(output(1), "");
    assert_eq!(output(2), "`tools.query` runs read-only SQL.");
    let kept = real.work(work);
    assert!(
        (kept.spent.values().filter(|spent| spent.took.uncached_tokens > 0)).all(|spent| spent.compactions == 1),
        "{:?}",
        kept.spent
    );
    // The loop records each compaction while the round is under way.
    let compactions: u32 = kept.spent.values().map(|spent| spent.compactions).sum();
    let recorded = (kept.sessions.iter()).filter(|s| s.why == work::Why::Compacted).count();
    assert!(compactions > 0);
    assert_eq!(recorded, compactions as usize, "{:?}", kept.sessions);
    let build = real.run_of(work, "build");
    let base = real.data.join(format!("rounds/{}/{}-1", work.0, build.0));
    assert!(
        !base.with_extension("again.md").exists(),
        "no input for compaction belongs beside the round"
    );
}

// The same case holds what each try ran on as the settings changed under it: a try keeps the model it ran on.
#[tokio::test]
async fn a_run_waiting_as_its_line_begins_a_new_session_is_told_its_task_and_its_rounds_again_and_each_try_keeps_what_it_ran_on()
 {
    let fake = Fake {
        question_first: true,
        ..Fake::default()
    };
    let mut real = Real::trial(fake);
    let work = real.add().await;
    real.act(work, Act::Resume { why: None });
    real.until(|real| real.waited_question(work).is_some()).await;
    // The settings give level 1 another model while the build waits for the owner's answer: the engineer's line
    // begins a new session with its next round, and no cell runs for it.
    let models = &mut real
        .settings
        .agents
        .programs
        .get_mut(claude::NAME)
        .expect("claude")
        .models;
    models.insert("1".to_string(), "claude-opus-5-5".to_string());
    real.restart();
    let waits = |real: &Real| {
        let decision = real.decision(work);
        let on_the_owner = |on: &[decide::Waited]| on.iter().any(|w| matches!(w, decide::Waited::Answer { .. }));
        matches!(&decision, decide::Decision::Wait { at, on } if at.as_str() == "build" && on_the_owner(on))
    };
    // The engine started again holds the work at the build for the owner's answer to the question asked before it
    // stopped.
    assert!(waits(&real), "{:?}", real.decision(work));
    real.answer(work);
    real.until(|real| ended(&real.decision(work))).await;
    let calls = real.calls();
    assert_eq!(
        (calls.iter()).filter(|c| c.of("Plan")).count(),
        1,
        "the plan does not run again for the new session"
    );
    let builds: Vec<&Call> = (calls.iter()).filter(|c| c.of("Build")).collect();
    let (first, second) = (builds[0], builds[1]);
    // The build, entered again for the answer, begins the new session, which never saw the build: it is told its task
    // and what it reads, as a round that begins a session is, and that the answer runs it. The answer is in what it
    // reads, in the words of the block the answer writes.
    assert_eq!(second.session().0, "--session-id", "the build begins the new session");
    assert_ne!(second.session().1, first.session().1);
    for part in [
        "## Your task\n\nBuild",
        "## What this cell returns",
        "answered:\n- option 1, the first name",
    ] {
        assert!(second.stdin.contains(part), "{part} is missing from:\n{}", second.stdin);
    }
    // Entered again for the check, it goes on in the session it began, which saw its last run: it is told its task by
    // its held line.
    let third = builds[2];
    assert_eq!(third.session(), ("--resume", second.session().1));
    assert!(
        third.stdin.contains("As given before in this session"),
        "{}",
        third.stdin
    );
    // Each try keeps what it ran on: the plan and the build's first run on the model the settings gave level 1 then,
    // the build entered again for the answer on the one they give it now.
    assert_eq!(
        kept(&real, work, "plan", 1, 1),
        on(&real, "1", "claude-haiku-5-5"),
        "as it ran"
    );
    let runs = runs_of(&real, work, "build");
    assert_eq!(
        kept_of(&real, work, runs[0], 1, 1),
        on(&real, "1", "claude-haiku-5-5"),
        "as it ran"
    );
    assert_eq!(
        kept_of(&real, work, runs[1], 1, 1),
        on(&real, "1", "claude-opus-5-5"),
        "on the settings it ran on"
    );
}
