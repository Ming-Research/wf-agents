//! What a round of a line that may change the work leaves in the worktree: as it ends, with a return that asks for calls
//! as with one that hands in, the return is sent back while the worktree holds anything not committed that git does not
//! ignore, or a merge begun and not committed, so that its agent puts it right while it is there and no other cell that
//! runs while this one waits finds it. An ignored file holds nothing back, and neither does a round of a line that only
//! reads.

use std::time::Duration;

use decide::records::CallEvidence;
use decide::run::Unmet;
use decide::{Decision, End, RunId};
use engine::Event;
use service::{Act, Message};
use store::WorkNumber;
use work::{Back, Given, Question};

use crate::real::{Call, EXPECTED_FILE, Fake, On, Real, ended, git_in};

/// The message of each round of the build, in the order the fake was run.
fn builds(real: &Real) -> Vec<String> {
    let calls = real.calls();
    (calls.iter().filter(|call| call.of("Build")))
        .map(|call| call.stdin.clone())
        .collect()
}

#[tokio::test]
async fn a_build_that_leaves_a_tracked_file_changed_and_not_committed_is_sent_back_until_it_takes_the_change_back() {
    let fake = Fake {
        build_leaves_an_edit: true,
        ..Fake::default()
    };
    let mut real = Real::trial(fake);
    let work = real.add().await;
    real.let_on(work);
    real.until(|real| ended(&real.decision(work))).await;
    let kept = real.work(work);
    let build = real.run_of(work, "build");
    let left = Unmet::Uncommitted {
        changes: " M greeting.txt".to_string(),
    };
    assert_eq!(kept.given.get(&(build, 2)), Some(&Given::SentBack(vec![left])));
    assert_eq!(kept.given.get(&(build, 3)), None, "the second round left nothing");
    let sent_back = "- The worktree holds what is not committed, untracked files included:";
    let builds = builds(&real);
    assert_eq!(builds.len(), 2, "the build ran twice: its return was sent back once");
    assert!(builds[1].contains(sent_back), "{}", builds[1]);
    assert!(builds[1].contains(" M greeting.txt"), "{}", builds[1]);
}

// A file the build left that git neither tracks nor ignores would be taken into the commit of the next cell that adds
// everything, so the build, which is there, commits or deletes it. Fails where the return is taken with it left.
#[tokio::test]
async fn a_build_that_leaves_a_file_git_does_not_track_is_sent_back_until_it_is_gone() {
    let fake = Fake {
        build_leaves_a_file: true,
        ..Fake::default()
    };
    let mut real = Real::trial(fake);
    let work = real.add().await;
    real.let_on(work);
    real.until(|real| ended(&real.decision(work))).await;
    let kept = real.work(work);
    let build = real.run_of(work, "build");
    let left = Unmet::Uncommitted {
        changes: "?? cache.txt".to_string(),
    };
    assert_eq!(kept.given.get(&(build, 2)), Some(&Given::SentBack(vec![left])));
    assert_eq!(kept.given.get(&(build, 3)), None, "the second round left nothing");
    assert!(builds(&real)[1].contains("?? cache.txt"), "{}", builds(&real)[1]);
}

// What git ignores is in no commit of any cell: a file the project's own list leaves out holds nothing back.
#[tokio::test]
async fn a_build_that_leaves_an_ignored_file_is_not_sent_back() {
    let fake = Fake {
        build_leaves_a_file: true,
        ..Fake::default()
    };
    let mut real = Real::trial(fake);
    std::fs::create_dir_all(real.repo.join(".git/info")).unwrap();
    std::fs::write(real.repo.join(".git/info/exclude"), "cache.txt\n").unwrap();
    let work = real.add().await;
    real.let_on(work);
    real.until(|real| ended(&real.decision(work))).await;
    let kept = real.work(work);
    let build = real.run_of(work, "build");
    assert_eq!(
        kept.given.get(&(build, 2)),
        None,
        "the build's return was taken as it was"
    );
    assert_eq!(builds(&real).len(), 1);
}

#[tokio::test]
async fn a_build_that_leaves_a_merge_not_committed_is_sent_back_until_it_finishes_or_takes_it_back() {
    let fake = Fake {
        build_leaves_a_merge: true,
        ..Fake::default()
    };
    let mut real = Real::trial(fake);
    let work = real.add().await;
    real.let_on(work);
    real.until(|real| ended(&real.decision(work))).await;
    let kept = real.work(work);
    let build = real.run_of(work, "build");
    let left = Unmet::Merging { changes: String::new() };
    assert_eq!(kept.given.get(&(build, 2)), Some(&Given::SentBack(vec![left])));
    assert_eq!(
        kept.given.get(&(build, 3)),
        None,
        "the second round took the merge back"
    );
    let sent_back = "- A merge is under way in the worktree and is not committed:";
    let builds = builds(&real);
    assert!(builds[1].contains(sent_back), "{}", builds[1]);
}

// The run entered for the results goes on in the same worktree, and another cell may run in it while the calls are out:
// what the asking build left is put right before its call runs. Fails where the return is taken with the change left, or
// the call runs before it is put right.
#[tokio::test]
async fn a_build_that_asks_for_a_call_with_a_file_git_does_not_track_is_sent_back_before_its_call_runs() {
    sent_back_before_its_call(
        Fake {
            build_then_asks: true,
            build_leaves_a_file: true,
            ..Fake::default()
        },
        "?? cache.txt",
    )
    .await;
}

/// The build's first run is sent back once for `changes`, then asks and ends, and only that run's call is made.
async fn sent_back_before_its_call(fake: Fake, changes: &str) {
    let mut real = Real::trial(fake);
    let work = real.add().await;
    real.let_on(work);
    real.until(|real| ended(&real.decision(work))).await;
    let kept = real.work(work);
    let runs: Vec<RunId> = (kept.records.started.iter())
        .filter(|started| started.cell.as_str() == "build")
        .map(|started| started.run)
        .collect();
    let [asked, results] = runs[..] else {
        panic!("the build ran twice: {runs:?}");
    };
    let left = Unmet::Uncommitted {
        changes: changes.to_string(),
    };
    assert_eq!(kept.given.get(&(asked, 2)), Some(&Given::SentBack(vec![left])));
    assert_eq!(kept.given.get(&(asked, 3)), None, "the second round left nothing");
    assert!(
        matches!(kept.given.get(&(results, 1)), Some(Given::Results(_))),
        "{:?}",
        kept.given.get(&(results, 1))
    );
    assert_eq!(
        kept.given.get(&(results, 2)),
        None,
        "the return that handed in left nothing"
    );
    assert_eq!(kept.records.halted.len(), 1, "one call ran, after the send-back");
}

// A reason given by a return that was sent back counts for the return of the same run that asks for a call: it is not
// asked for again. Fails where the asking return is sent back for the guide's reason once more.
#[tokio::test]
async fn a_reason_given_before_a_send_back_still_counts_for_the_return_that_asks() {
    let fake = Fake {
        build_changes_guide: true,
        build_explains_the_guide: true,
        build_changes_expected_values: true,
        build_asks_once_sent_back: true,
        ..Fake::default()
    };
    let mut real = Real::open(On::Expected, fake, None, "true");
    let work = real.add().await;
    real.let_on(work);
    real.until(|real| !real.work(work).records.halted.is_empty() || real.failures > 0 || real.holds > 0)
        .await;
    let kept = real.work(work);
    let build = real.run_of(work, "build");
    let missing = Unmet::UnexplainedExpected {
        path: EXPECTED_FILE.to_string(),
    };
    assert_eq!(kept.given.get(&(build, 2)), Some(&Given::SentBack(vec![missing])));
    assert_eq!(
        kept.given.get(&(build, 3)),
        None,
        "the guide's reason is not asked for again"
    );
    assert_eq!(kept.records.halted.len(), 1);
}

// A reason said with a change not committed yet counts once the change is committed: the send-back says that what was
// not listed stands. Fails where the reason is asked for again.
#[tokio::test]
async fn a_reason_given_with_a_change_not_committed_yet_still_counts_once_it_is_committed() {
    let fake = Fake {
        build_holds_back_the_guide: true,
        ..Fake::default()
    };
    let mut real = Real::trial(fake);
    let work = real.add().await;
    real.let_on(work);
    real.until(|real| ended(&real.decision(work)) || real.failures > 0 || real.holds > 0)
        .await;
    let kept = real.work(work);
    let build = real.run_of(work, "build");
    let left = Unmet::Uncommitted {
        changes: " M AGENTS.md".to_string(),
    };
    assert_eq!(kept.given.get(&(build, 2)), Some(&Given::SentBack(vec![left])));
    assert_eq!(kept.given.get(&(build, 3)), None, "the reason is not asked for again");
}

/// Enter the plan again and keep the build's result out of the loop until the plan hands in. A reply with
/// `conversation` takes a second run of the plan, given the result of the call: gives the run that hands in.
pub(crate) async fn plan_while_waiting(real: &mut Real, work: WorkNumber, act: Act) -> (RunId, Message) {
    let original_plan = real.run_of(work, "plan");
    let halt = real
        .work(work)
        .records
        .halted
        .last()
        .expect("the build's tool call")
        .halt;
    real.act(work, act);
    assert_ne!(real.run_of(work, "plan"), original_plan, "the owner ran the plan again");
    let result = tokio::time::timeout(Duration::from_secs(30), async {
        loop {
            let message = real.inbox.recv().await.expect("the loop's channel is open");
            if matches!(&message, Message::Happened { work: number, event: Event::Done { halt: done, .. } }
                if *number == work && *done == halt)
            {
                break message;
            }
            real.take(message);
        }
    })
    .await
    .expect("the tool's result arrived");
    // The plan's runs since the act, which what one asks for or deals with and what one writes tell apart.
    let plans = |real: &Real| -> Vec<RunId> {
        (real.work(work).records.started.iter())
            .filter(|s| s.cell.as_str() == "plan" && s.run != original_plan)
            .map(|s| s.run)
            .collect()
    };
    let sent_back = |real: &Real| {
        (real.work(work).given.iter())
            .find(|((run, _), given)| plans(real).contains(run) && matches!(given, Given::SentBack(_)))
            .map(|(_, given)| given.clone())
    };
    let handed_in = |real: &Real| {
        (real.work(work).records.finished.iter())
            .find(|finished| {
                plans(real).contains(&finished.run)
                    && (!finished.writes.is_empty() || finished.dealt_with.iter().flatten().next().is_some())
            })
            .map(|finished| finished.run)
    };
    real.until(|real| handed_in(real).is_some() || sent_back(real).is_some() || real.failures > 0 || real.holds > 0)
        .await;
    let back = sent_back(real);
    assert!(
        back.is_none(),
        "the plan must not be sent back for the build's change: {back:?}"
    );
    let reply = handed_in(real).expect("the plan handed in");
    assert!(!real.work(work).records.done.iter().any(|done| done.halt == halt));
    (reply, result)
}

#[tokio::test]
async fn the_plan_can_reply_to_the_owner_while_the_build_waits_for_a_tool_with_a_tracked_edit() {
    let fake = Fake {
        build_then_asks: true,
        build_leaves_an_edit: true,
        ..Fake::default()
    };
    let mut real = Real::open(On::PlanWords, fake, None, "true");
    let work = real.add().await;
    real.let_on(work);
    real.until(|real| !real.work(work).records.halted.is_empty()).await;
    let waiting = real.run_of(work, "build");
    let dir = real.place(work).dir;
    let head = git_in(&dir, &["rev-parse", "HEAD"]);
    let left = Unmet::Uncommitted {
        changes: " M greeting.txt".to_string(),
    };
    assert_eq!(
        real.work(work).given.get(&(waiting, 2)),
        Some(&Given::SentBack(vec![left])),
        "the build put its change right before it asked"
    );
    assert!(git_in(&dir, &["status", "--porcelain"]).is_empty());
    assert_eq!(
        real.work(work).records.halted.len(),
        1,
        "one call ran, after the send-back"
    );

    let say = Act::Say {
        to: engine::spoken::To::Cell("plan".into()),
        words: "Does the plan still hold?".to_string(),
    };
    let (reply, result) = plan_while_waiting(&mut real, work, say).await;
    let kept = real.work(work);
    assert!(kept.records.finished.iter().any(|finished| {
        finished.run == reply
            && (finished.dealt_with.iter().flatten()).any(|block| block.as_str() == "planner_owner_messages")
    }));
    assert_eq!(git_in(&dir, &["rev-parse", "HEAD"]), head);

    real.take(result);
    real.until(|real| ended(&real.decision(work)) || real.failures > 0 || real.holds > 0)
        .await;
    assert!(ended(&real.decision(work)));
    let kept = real.work(work);
    let results = real.run_of(work, "build");
    assert_ne!(results, waiting);
    assert!(
        matches!(kept.given.get(&(results, 1)), Some(Given::Results(_))),
        "{:?}",
        kept.given.get(&(results, 1))
    );
    assert_eq!(
        kept.given.get(&(results, 2)),
        None,
        "the return that handed in left nothing"
    );
}

// The build said why it changed the guide before its call. The plan changes the same file again while the build waits,
// so that change is the plan's to explain: its return is sent back until it does. Fails where the build's reason covers
// the plan's change, or the build is asked for it.
#[tokio::test]
async fn a_file_the_plan_changes_again_while_the_build_waits_is_explained_by_the_plan() {
    let fake = Fake {
        build_then_asks: true,
        build_changes_guide: true,
        plan_rewrites_guide: true,
        ..Fake::default()
    };
    let mut real = Real::open(On::PlanWords, fake, None, "true");
    let work = real.add().await;
    real.let_on(work);
    real.until(|real| !real.work(work).records.halted.is_empty()).await;
    let build = real.run_of(work, "build");
    let say = Act::Say {
        to: engine::spoken::To::Cell("plan".into()),
        words: "Does the plan still hold?".to_string(),
    };
    real.act(work, say);
    let unexplained = Given::SentBack(vec![Unmet::Unexplained {
        path: "AGENTS.md".to_string(),
    }]);
    let sent_back = |real: &Real| {
        (real.work(work).given.iter())
            .find(|((run, _), given)| *run != build && **given == unexplained)
            .map(|(&(run, round), _)| (run, round))
    };
    real.until(|real| sent_back(real).is_some() || real.failures > 0 || real.holds > 0)
        .await;
    let (plan, round) = sent_back(&real).expect("the plan is sent back for its own change");
    let explained = |real: &Real| match real.work(work).back.get(&(plan, round)).map(|b| &**b) {
        Some(Back::Returned { protected_reasons, .. }) => {
            (protected_reasons.get("AGENTS.md")).and_then(|reason| reason.why.clone())
        }
        _ => None,
    };
    real.until(|real| explained(real).is_some() || real.failures > 0 || real.holds > 0)
        .await;
    assert_eq!(explained(&real).as_deref(), Some("The plan needs the line."));
    let kept = real.work(work);
    let plans = (kept.records.started.iter()).any(|s| s.run == plan && s.cell.as_str() == "plan");
    assert!(plans, "the run sent back is the plan's");
    assert_eq!(kept.given.get(&(plan, round + 1)), None, "its reason was enough");
}

// The build gives its reasons before its call runs, so no other cell that runs while it waits is asked for them, and the
// owner is asked once, with them.
#[tokio::test]
async fn the_build_owes_the_reasons_for_what_it_committed_before_asking_even_if_the_plan_replies_first() {
    let fake = Fake {
        build_then_asks: true,
        build_changes_guide: true,
        build_changes_expected_values: true,
        ..Fake::default()
    };
    let mut real = Real::open(On::PlanWords, fake, None, "true");
    let work = real.add().await;
    real.let_on(work);
    real.until(|real| !real.work(work).records.halted.is_empty()).await;
    let build = real.run_of(work, "build");
    // A new process of the engine, between the call and its result, reads the same from the records.
    real.restart();
    let say = Act::Say {
        to: engine::spoken::To::Cell("plan".into()),
        words: "Does the plan still hold?".to_string(),
    };
    let (_, result) = plan_while_waiting(&mut real, work, say).await;
    real.take(result);
    real.until(|real| ended(&real.decision(work)) || real.failures > 0 || real.holds > 0)
        .await;
    let kept = real.work(work);
    let Some(Given::SentBack(missing)) = kept.given.get(&(build, 2)) else {
        panic!("the build owes both reasons: {:?}", kept.given);
    };
    assert_eq!(missing.len(), 2, "{missing:?}");
    assert!(missing.contains(&Unmet::Unexplained {
        path: "AGENTS.md".to_string()
    }));
    assert!(missing.contains(&Unmet::UnexplainedExpected {
        path: EXPECTED_FILE.to_string()
    }));
    let asked: Vec<_> = (kept.records.questions.iter())
        .filter(|q| q.name == "protected_files")
        .collect();
    let [asked] = asked[..] else {
        panic!("the owner is asked once: {asked:?}");
    };
    assert_eq!(asked.run, build);
    let Some(Question::Asked { reasons, .. }) = kept.question(asked) else {
        panic!("the owner is asked about the guide");
    };
    assert_eq!(reasons["AGENTS.md"], "The build needs the line.");
    let Some(Back::Returned { expected, .. }) = kept.back.get(&(build, 2)).map(|b| &**b) else {
        panic!("the build explained the new value");
    };
    assert_eq!(expected[EXPECTED_FILE].why, "The plan says the new value.");
}

// The owner's answer changes the plan's choice. Even adding all files must commit only the plan's change.
#[tokio::test]
async fn the_plan_commits_its_answer_without_the_edit_the_build_left_when_it_asked_for_a_tool() {
    let fake = Fake {
        plan_asks: true,
        build_then_asks: true,
        build_leaves_an_edit: true,
        ..Fake::default()
    };
    let mut real = Real::open(On::PlanWords, fake, None, "true");
    let work = real.add().await;
    real.let_on(work);
    real.until(|real| !real.work(work).records.halted.is_empty()).await;
    let place = real.place(work);
    let head = git_in(&place.dir, &["rev-parse", "HEAD"]);
    let (question, version) = real
        .unanswered_question(work)
        .expect("the plan went on with the full name");
    let answer = Act::Answer {
        question,
        version,
        option: 1,
        why: None,
    };
    let (_, _result) = plan_while_waiting(&mut real, work, answer).await;
    assert_eq!(
        git_in(&place.dir, &["diff", "--name-only", &head, &place.reference()]),
        "plan.txt",
        "the plan committed only its own file"
    );
    assert!(git_in(&place.dir, &["status", "--porcelain"]).is_empty());
}

// An empty status can still mean the writer has to finish a merge. Only the build can do that here.
#[tokio::test]
async fn a_merge_with_no_changed_files_stays_with_the_build_while_the_plan_replies() {
    let fake = Fake {
        build_then_asks: true,
        build_leaves_a_merge: true,
        ..Fake::default()
    };
    let mut real = Real::open(On::PlanWords, fake, None, "true");
    let work = real.add().await;
    real.let_on(work);
    real.until(|real| !real.work(work).records.halted.is_empty()).await;
    let dir = real.place(work).dir;
    let waiting = real.run_of(work, "build");
    let left = Unmet::Merging { changes: String::new() };
    assert_eq!(
        real.work(work).given.get(&(waiting, 2)),
        Some(&Given::SentBack(vec![left])),
        "the build finished its merge before it asked"
    );
    assert!(!git_in(&dir, &["status"]).contains("merging"));
    let say = Act::Say {
        to: engine::spoken::To::Cell("plan".into()),
        words: "Does the plan still hold?".to_string(),
    };
    let (_, result) = plan_while_waiting(&mut real, work, say).await;
    real.take(result);
    real.until(|real| ended(&real.decision(work)) || real.failures > 0 || real.holds > 0)
        .await;
    assert!(ended(&real.decision(work)));
}

// A review before the waiting writer can run on a new reason alone. Its diff must show the file the reason explains.
#[tokio::test]
async fn the_review_gets_the_reason_for_an_expected_value_with_the_head_that_shows_it() {
    let fake = Fake {
        plan_changes_expected: true,
        build_then_asks: true,
        ..Fake::default()
    };
    let mut real = Real::open(On::PlanExpected, fake, None, "true");
    let work = real.add().await;
    real.let_on(work);
    real.until(|real| !real.work(work).records.halted.is_empty()).await;
    let say = Act::Say {
        to: engine::spoken::To::Cell("plan".into()),
        words: "Update the expected greeting.".to_string(),
    };
    let (reply, result) = plan_while_waiting(&mut real, work, say).await;
    let place = real.place(work);
    let head = git_in(&place.dir, &["rev-parse", &place.reference()]);
    let main = git_in(&real.repo, &["rev-parse", "main"]);
    let changed = git_in(&place.dir, &["diff", "--name-only", &main, &head]);
    assert!(changed.lines().any(|p| p == EXPECTED_FILE), "{changed}");
    let held = real.work(work);
    let Some(Back::Returned { expected, .. }) = held.back.get(&(reply, 1)).map(|b| &**b) else {
        panic!("the plan gave its reason");
    };
    let reason = "The plan says the new value.";
    assert_eq!(expected[EXPECTED_FILE].why, reason);
    real.take(result);
    real.until(|real| real.calls().iter().any(|c| c.of("Review"))).await;
    let review = real
        .calls()
        .into_iter()
        .find(|c| c.of("Review"))
        .expect("the review ran");
    assert!(review.stdin.contains(reason), "{}", review.stdin);
    let command = format!("git diff {main} {head}");
    assert!(
        review.stdin.contains(&command),
        "the reason needs its head: {}",
        review.stdin
    );
    assert!(!held.records.started.iter().any(|s| s.cell.as_str() == "review"));
    assert!(!held.contents.keys().any(|(b, _)| b.as_str() == "expected_files"));
}

// The owner lets the change of a protected file merge, and a later round of the plan changes only why it is made. The
// return keeps the new reason, and the review is given the list that says it.
#[tokio::test]
async fn a_corrected_reason_of_a_protected_file_is_kept_with_its_return_and_given_to_the_review() {
    let fake = Fake {
        plan_edits_guide: true,
        plan_corrects_guide: true,
        build_then_asks: true,
        ..Fake::default()
    };
    let mut real = Real::open(On::PlanProtected, fake, None, "true");
    let work = real.add().await;
    real.let_on(work);
    real.until(|real| !real.work(work).records.halted.is_empty()).await;
    real.answer(work);
    let say = Act::Say {
        to: engine::spoken::To::Cell("plan".into()),
        words: "The reason for the guide is wrong.".to_string(),
    };
    let (reply, result) = plan_while_waiting(&mut real, work, say).await;
    let held = real.work(work);
    let Some(Back::Returned { protected_reasons, .. }) = held.back.get(&(reply, 1)).map(|b| &**b) else {
        panic!("the plan's return is kept");
    };
    assert_eq!(
        protected_reasons["AGENTS.md"].why.as_deref(),
        Some("The corrected reason.")
    );
    real.take(result);
    let said = "`AGENTS.md` (+5 −0 words): The corrected reason.";
    let shows = |c: &Call| c.of("Review") && c.stdin.contains(said);
    real.until(|real| real.calls().iter().any(shows) || real.failures > 0 || real.holds > 0)
        .await;
    assert!(
        real.calls().iter().any(shows),
        "the review is given the corrected reason"
    );
}

// The writer whose call held the head stops applying, and a round that only reads tells the head next. The reason the
// plan gave has to reach the review with that head.
#[tokio::test]
async fn the_reason_reaches_the_review_where_the_waiting_writer_stops_applying() {
    let fake = Fake {
        plan_changes_expected: true,
        build_then_asks: true,
        ..Fake::default()
    };
    let mut real = Real::open(On::PlanExpectedSkipping, fake, None, "true");
    let work = real.add().await;
    real.let_on(work);
    real.until(|real| !real.work(work).records.halted.is_empty()).await;
    let say = Act::Say {
        to: engine::spoken::To::Cell("plan".into()),
        words: "Update the expected greeting.".to_string(),
    };
    let (_, result) = plan_while_waiting(&mut real, work, say).await;
    let place = real.place(work);
    let head = git_in(&place.dir, &["rev-parse", &place.reference()]);
    let main = git_in(&real.repo, &["rev-parse", "main"]);
    real.act(
        work,
        Act::Write {
            block: "go".into(),
            content: "no".to_string(),
            value: Some("no".to_string()),
            why: None,
        },
    );
    real.take(result);
    let command = format!("git diff {main} {head}");
    let shows_head = |c: &Call| c.of("Review") && c.stdin.contains(&command);
    real.until(|real| real.calls().iter().any(shows_head) || real.failures > 0 || real.holds > 0)
        .await;
    let review = (real.calls().into_iter().find(shows_head)).expect("the review is given the head");
    assert!(
        review.stdin.contains("The plan says the new value."),
        "the head needs its reason: {}",
        review.stdin
    );
}

// The build that asked stops applying: nothing is left for the cell that writes next to explain, and the review is
// given the build's reason with the file.
#[tokio::test]
async fn a_skipped_waiting_build_leaves_no_reason_owed_and_the_review_gets_its_reason() {
    let fake = Fake {
        build_then_asks: true,
        build_changes_expected_values: true,
        build_explains_the_expected_values: true,
        ..Fake::default()
    };
    let mut real = Real::open(On::PlanExpectedSkipping, fake, None, "true");
    let work = real.add().await;
    real.let_on(work);
    real.until(|real| !real.work(work).records.halted.is_empty()).await;
    let say = Act::Say {
        to: engine::spoken::To::Cell("plan".into()),
        words: "Does the plan still hold?".to_string(),
    };
    let (_, result) = plan_while_waiting(&mut real, work, say).await;
    real.act(
        work,
        Act::Write {
            block: "go".into(),
            content: "no".to_string(),
            value: Some("no".to_string()),
            why: None,
        },
    );
    real.take(result);
    let shows = |c: &Call| c.of("Review") && c.stdin.contains("The plan says the new value.");
    real.until(|real| real.calls().iter().any(shows) || real.failures > 0 || real.holds > 0)
        .await;
    assert!(real.calls().iter().any(shows), "the review is given the build's reason");
}

// A line that only reads changes nothing of the work, and a file its round touched is the outside's.
#[tokio::test]
async fn a_review_that_leaves_a_tracked_file_changed_is_not_sent_back() {
    let fake = Fake {
        review_leaves_an_edit: true,
        ..Fake::default()
    };
    let mut real = Real::trial(fake);
    let work = real.add().await;
    real.let_on(work);
    real.until(|real| ended(&real.decision(work))).await;
    let kept = real.work(work);
    let review = real.run_of(work, "review");
    assert_eq!(
        kept.given.get(&(review, 2)),
        None,
        "the review's return was taken as it was"
    );
}

// The item's own case, end to end on the flow with every act: a command left a file in the worktree after the build's
// return was taken. Reference: the item's background (a cache left by a local command, in no commit, held a work
// before its merge for good); a work is done when it merges, whatever such a file is. The project's check judges the
// commit that will merge, so a file in no commit is not there for it, and the merge carries none of it.
#[tokio::test]
async fn a_cache_left_in_the_worktree_stops_neither_the_check_nor_the_merge_and_is_in_neither() {
    let mut real = Real::open(
        On::Acts,
        Fake::default(),
        None,
        "test ! -e cache.txt && test -e greeting.txt",
    );
    let work = real.add().await;
    real.let_on(work);
    // The build's return was taken with its worktree clean: what a command leaves afterwards is in no commit.
    real.until(|real| real.finished(work).iter().any(|cell| cell == "build"))
        .await;
    std::fs::write(real.place(work).dir.join("cache.txt"), "a cache\n").unwrap();
    real.until(|real| ended(&real.decision(work)) || real.failures > 0 || real.holds > 0)
        .await;
    assert_eq!(real.decision(work), Decision::Ended(End::Merged));
    assert_eq!(real.finished(work), ["start", "build", "check", "merge"]);
    // What the work held is let go once it has ended, as the engine's own effect: the worktrees are looked at after.
    real.until(|real| real.work(work).records.released().is_some()).await;
    let tree = git_in(&real.repo, &["ls-tree", "-r", "--name-only", "main"]);
    assert!(!tree.lines().any(|line| line == "cache.txt"), "{tree}");
    let worktrees = git_in(&real.repo, &["worktree", "list", "--porcelain"]);
    assert_eq!(
        worktrees.lines().filter(|line| line.starts_with("worktree ")).count(),
        1,
        "no checkout of the work or of its check is left:\n{worktrees}"
    );
}

// Reference: git's `worktree remove --force` fails on a directory that has no write permission, which a command run
// by the check may leave (a cache made read-only is one). The item is that what a command left on the machine must
// not hold a work before its merge: the check's checkout is the engine's own and is taken away whatever the command
// left in it, and the work, which has nothing more to do to put it right, is not held by it.
#[tokio::test]
async fn a_directory_the_check_command_leaves_read_only_does_not_hold_the_work_before_its_merge() {
    let mut real = Real::open(
        On::Acts,
        Fake::default(),
        None,
        "mkdir sealed && touch sealed/entry && chmod a-w sealed",
    );
    let work = real.add().await;
    real.let_on(work);
    real.until(|real| ended(&real.decision(work)) || real.failures > 0 || real.holds > 0)
        .await;
    assert_eq!(real.decision(work), Decision::Ended(End::Merged));
}

/// The trees the work's records keep of the branch as the rounds that asked for calls ended, each with its run.
fn branch_trees(kept: &work::Work) -> Vec<(RunId, String)> {
    (kept.records.call_progress.iter())
        .filter_map(|entry| match &entry.evidence {
            CallEvidence::BranchTree { run, tree, .. } => Some((*run, tree.clone())),
            _ => None,
        })
        .collect()
}

// A round of a line that may change the work that asks for a call keeps the tree of all its branch holds, which the limit
// of calls judges progress by; what moves under a line that only reads is none of its doing, so its asking rounds keep
// none. Fails where the build's round keeps none, what is kept is not the tree of a commit of the work, or the review's
// round keeps one.
#[tokio::test]
async fn only_an_asking_round_of_a_line_that_may_change_the_work_keeps_the_tree_of_its_branch() {
    let fake = Fake {
        build_then_asks: true,
        review_then_asks: true,
        ..Fake::default()
    };
    let mut real = Real::open(On::ReviewAsks, fake, None, "true");
    let work = real.add().await;
    real.let_on(work);
    real.until(|real| ended(&real.decision(work)) || real.failures > 0 || real.holds > 0)
        .await;
    let kept = real.work(work);
    assert_eq!(kept.records.halted.len(), 2, "the build and the review each asked once");
    let trees = branch_trees(&kept);
    let [(run, tree)] = &trees[..] else {
        panic!("only the build's round keeps a tree: {trees:?}");
    };
    let build = kept
        .records
        .started
        .iter()
        .find(|started| started.cell.as_str() == "build");
    assert_eq!(build.map(|started| started.run), Some(*run));
    let commits = git_in(&real.repo, &["log", "--all", "--format=%T"]);
    assert!(
        commits.lines().any(|of| of == tree),
        "{tree} is no commit's tree: {commits}"
    );
    git_in(&real.repo, &["rev-parse", "--verify", &format!("{tree}:built.txt")]);
}
