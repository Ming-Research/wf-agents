//! A change of a file the project protects, made by a round of the build: its return is sent back where it says not
//! why, and the engine asks the owner once it does, with the reason above the change, in a question the work does not
//! wait for; once the owner answers it, nothing is asked again of the change as it is, to the work's end.

use decide::run::Unmet;
use service::Act;
use work::{Given, Question};

use crate::{Fake, On, Real, ended, git_in};

#[tokio::test]
async fn a_build_that_changes_the_guide_is_sent_back_until_it_says_why_and_the_owner_is_asked_with_the_reason() {
    let fake = Fake {
        build_changes_guide: true,
        ..Fake::default()
    };
    let mut real = Real::trial(fake);
    let work = real.add().await;
    real.act(work, Act::Resume);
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
    let said = "`AGENTS.md`: The build needs the line.\n\n```diff\n";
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
    real.act(work, Act::Resume);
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

/// A check that fails the first time, moving main as it does by a line put first in the guide, away from where the work
/// changes it, and passes after.
const PUTS_A_LINE_FIRST_IN_THE_GUIDE_ONCE: &str = "test -f ../moved || { touch ../moved; \
    r=$(dirname \"$(git rev-parse --path-format=absolute --git-common-dir)\"); \
    { printf 'A line main put first.\\n'; cat \"$r/AGENTS.md\"; } > \"$r/AGENTS.md.first\"; \
    mv \"$r/AGENTS.md.first\" \"$r/AGENTS.md\"; git -C \"$r\" add AGENTS.md; \
    git -C \"$r\" -c user.name=Tester -c user.email=tester@example.com commit -q -m 'Main put a line first'; exit 1; }";

// The owner let the work's change to the guide merge; main then edited the same file away from that change and the
// work took main in. The change is the same, so the engine asks nothing again, and the work merges. Reference: git
// itself: the diff of the work's line against where it left main, before and after, is the same added line with the
// same lines around it (`git diff -U3`).
#[tokio::test]
async fn main_editing_the_guide_away_from_the_works_change_after_the_owner_let_it_merge_asks_nothing_again() {
    let fake = Fake {
        build_changes_guide: true,
        ..Fake::default()
    };
    let mut real = Real::open(On::Asking, fake, None, PUTS_A_LINE_FIRST_IN_THE_GUIDE_ONCE);
    let work = real.add().await;
    real.act(work, Act::Resume);
    real.until(|real| real.unanswered_question(work).is_some()).await;
    let (name, _) = real.unanswered_question(work).expect("the owner is asked");
    assert_eq!(name, "protected_files");
    real.answer(work);
    real.until(|real| ended(&real.decision(work))).await;
    let kept = real.work(work);
    // The check failed for main's move, and for nothing else: what it said of each failure is shown with the cells.
    let said: Vec<&String> = kept
        .contents
        .iter()
        .filter(|((block, _), _)| block.as_str() == "failures")
        .map(|(_, text)| text)
        .collect();
    assert_eq!(
        real.finished(work),
        ["start", "build", "check", "build", "check", "merge"],
        "{said:#?}"
    );
    let asked = (kept.records.questions.iter())
        .filter(|q| q.name == "protected_files")
        .count();
    assert_eq!(asked, 1, "the change is asked once, whatever main did to the file");
    // Both lines are in the guide on main: the work's, and main's own.
    let guide = git_in(&real.repo, &["show", "main:AGENTS.md"]);
    assert!(guide.contains("A line the build added."), "{guide}");
    assert!(guide.contains("A line main put first."), "{guide}");
}
