//! When a line goes on in its session and when it begins a new one, with the command line: a round ending with more
//! context than the installation's number has the line go on in its session, which every round's command line gives
//! the program that number to compact, unless the line is not compacted and begins a new session there instead; a
//! compaction is counted and given the round's whole message again; and the sessions are recorded with why they began.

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

// A line whose file says `anew_at_limit` is not compacted: each round of it gives the program the most it takes as
// where it compacts the session, `claude`'s 1,000,000 tokens, and the engine begins a new session of the line once a
// run of it ends with the context at the installation's number, so that the build begins a session of its own. The
// reviewer's line, which says nothing of it, gives the installation's number. Fails where a line that is not compacted
// is given the installation's number, or where no new session begins at that number.
#[tokio::test]
async fn a_line_that_is_not_compacted_gives_the_program_the_most_it_takes_and_begins_a_new_session_at_the_number() {
    let fake = Fake {
        context: Some(600_000),
        ..Fake::default()
    };
    let mut real = Real::open(On::AnewAtLimit, fake, None, "true");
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
        limit: 500_000,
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
async fn a_compaction_within_a_round_is_counted_and_given_the_rounds_whole_message_again() {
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
    // What the hook gave the build's session again is the whole message, as a session that begins is told it.
    let again = std::fs::read_to_string(real.calls_dir().join("2.again")).expect("the hook ran");
    assert!(
        again.starts_with("Your session was compacted during this round."),
        "{again}"
    );
    for part in ["\n# Build\n", "## Your task\n\nBuild", "## What this cell returns"] {
        assert!(again.contains(part), "{part} is missing from:\n{again}");
    }
    let kept = real.work(work);
    assert!(
        (kept.spent.values().filter(|spent| spent.took.uncached_tokens > 0)).all(|spent| spent.compactions == 1),
        "{:?}",
        kept.spent
    );
    // Each compaction is recorded as the session reopened, which the loop is told while the round is under way.
    let compactions: u32 = kept.spent.values().map(|spent| spent.compactions).sum();
    let reopened = (kept.sessions.iter()).filter(|s| s.why == work::Why::Compacted).count();
    assert!(compactions > 0);
    assert_eq!(reopened, compactions as usize, "{:?}", kept.sessions);
    let build = real.run_of(work, "build");
    let base = real.data.join(format!("rounds/{}/{}-1", work.0, build.0));
    assert!(
        !base.with_extension("again.md").exists(),
        "what was given again is not kept beside the round"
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
