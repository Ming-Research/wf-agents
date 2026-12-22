//! A change of a file the project protects, made by a round of the build: its return is sent back where it says not
//! why, and the engine asks the owner once it does, with the reason above the change, in a question the work does not
//! wait for; once the owner answers it, nothing is asked again of the change as it is, to the work's end.

use decide::run::Unmet;
use work::{Given, Question};

use crate::real::{Fake, Real, ended};

#[tokio::test]
async fn a_build_that_changes_the_guide_is_sent_back_until_it_says_why_and_the_owner_is_asked_with_the_reason() {
    let fake = Fake {
        build_changes_guide: true,
        ..Fake::default()
    };
    let mut real = Real::trial(fake);
    let work = real.add().await;
    real.let_on(work);
    real.until(|real| real.unanswered_question(work).is_some()).await;
    let kept = real.work(work);
    let build = real.run_of(work, "build");
    // The build's first return left the guide changed and said not why: it was sent back for it, naming the file.
    let unexplained = Unmet::Unexplained {
        path: "AGENTS.md".to_string(),
    };
    assert_eq!(kept.given.get(&(build, 2)), Some(&Given::SentBack(vec![unexplained])));
    let calls = real.calls();
    let builds: Vec<_> = calls.iter().filter(|call| call.of("Build")).collect();
    let sent_back = "- `AGENTS.md` is a file the project protects. The work's branch changes it, and nothing says why: \
                     say in `protected_changes` why the change is needed, or take it back.";
    assert!(builds[1].stdin.contains(sent_back), "{}", builds[1].stdin);
    // The engine asked nothing of the change before the build said why, and then the question, with the reason.
    let (name, _) = real.unanswered_question(work).expect("the owner is asked");
    assert_eq!(name, "protected_files");
    // Asked as the build's round ends, it is a question the work does not wait for.
    assert!(
        real.waited_question(work).is_none(),
        "the work waits for the question asked as the build's round ends"
    );
    let asked: Vec<_> = (kept.records.questions.iter()).filter(|q| q.name == name).collect();
    assert_eq!(asked.len(), 1, "asked once");
    assert_eq!((asked[0].run, asked[0].engine), (build, true));
    let Some(Question::Asked { ask, reasons, .. }) = kept.question(asked[0]) else {
        panic!("the question is not asked: {:?}", kept.question(asked[0]));
    };
    let said = "`AGENTS.md` (+5 −0 words): The build needs the line.\n\n```diff\n";
    let (why, line) = (
        ask.find(said).expect(ask),
        ask.find("+A line the build added.").expect(ask),
    );
    assert!(why < line, "the reason stands above the change: {ask}");
    assert_eq!(
        reasons.get("AGENTS.md").map(String::as_str),
        Some("The build needs the line.")
    );
    // The owner answers with its first option, and the work ends with nothing asked again of the change as it is.
    real.answer(work);
    real.until(|real| ended(&real.decision(work))).await;
    let kept = real.work(work);
    let asked = (kept.records.questions.iter())
        .filter(|q| q.name == "protected_files")
        .count();
    assert_eq!(asked, 1, "nothing is asked again");
}

// A return sent back for something else completes with what the one before said and was not told was wrong, the reason
// for the guide included: the next says only what was wrong, and is not sent back again for the guide.
#[tokio::test]
async fn a_return_sent_back_for_another_fault_keeps_the_reason_it_gave_for_the_guide_and_is_not_sent_back_for_it() {
    let fake = Fake {
        build_changes_guide: true,
        build_explains_the_guide: true,
        build_leaves_an_edit: true,
        ..Fake::default()
    };
    let mut real = Real::trial(fake);
    let work = real.add().await;
    real.let_on(work);
    real.until(|real| real.unanswered_question(work).is_some()).await;
    real.answer(work);
    real.until(|real| ended(&real.decision(work))).await;
    let kept = real.work(work);
    let build = real.run_of(work, "build");
    // The first return said why and left an edit uncommitted: it was sent back for the edit alone.
    let left = Unmet::Uncommitted {
        changes: " M greeting.txt".to_string(),
    };
    assert_eq!(kept.given.get(&(build, 2)), Some(&Given::SentBack(vec![left])));
    // The second said nothing of the guide, and its reason stood: it was taken.
    assert_eq!(
        kept.given.get(&(build, 3)),
        None,
        "the second return was sent back again"
    );
    let asked = (kept.records.questions.iter())
        .filter(|q| q.name == "protected_files")
        .count();
    assert_eq!(asked, 1, "asked once");
}

// A reason is for the change it was given with. The build says why it changes the guide, is sent back for an edit it
// left, and changes the guide again saying nothing: it is sent back until it says why of the guide as it now is. Fails
// where the earlier reason is taken for the later change.
#[tokio::test]
async fn a_reason_given_for_a_guide_that_changed_since_is_asked_for_again() {
    let fake = Fake {
        build_changes_guide: true,
        build_explains_the_guide: true,
        build_leaves_an_edit: true,
        build_rewrites_guide_once_sent_back: true,
        ..Fake::default()
    };
    let mut real = Real::trial(fake);
    let work = real.add().await;
    real.let_on(work);
    // The first return asks the owner as it ends, sent back as it is: the wait is for the round that changed the guide
    // again to have ended, by the round after it or by the run's end.
    let judged = |real: &Real| {
        let kept = real.work(work);
        (kept.records.started.iter())
            .find(|run| run.cell.0 == "build")
            .is_some_and(|run| {
                kept.given.contains_key(&(run.run, 3)) || kept.records.finished.iter().any(|f| f.run == run.run)
            })
    };
    real.until(judged).await;
    let kept = real.work(work);
    let build = real.run_of(work, "build");
    let unsaid = Unmet::Unexplained {
        path: "AGENTS.md".to_string(),
    };
    assert_eq!(
        kept.given.get(&(build, 3)),
        Some(&Given::SentBack(vec![unsaid])),
        "{:?}",
        kept.given
    );
}
