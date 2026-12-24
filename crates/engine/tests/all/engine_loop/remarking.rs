//! The architect's remarks on the questions put to the owner, as the loop keeps them (module `work::remark`): each is
//! an entry of its own on the latest version of a question that stands unanswered, and nothing the work does, and
//! nothing a cell is given, changes by it.

use engine::Question;
use engine::remark::NoRemark;

use super::questions::{asked, researching};
use super::*;

/// The architect remarks this on the version of the question.
fn remarks(question: &str, version: u64, text: &str) -> Event {
    Event::Remarked {
        reservation: None,
        awaits: None,
        question: question.to_string(),
        version,
        text: text.to_string(),
    }
}

/// A work whose research has handed in its plan and asked this question, which its cell waits for or not.
fn asking(name: &str, waits: bool) -> W {
    let (mut w, run) = researching();
    let mut came = hands_in(&[("plan", None)]);
    came.said.questions = vec![asked(name, waits)];
    w.returns(run, came);
    w
}

/// The research runs again for a new request and returns these questions, the round of the cell after it being let end.
fn again(w: &mut W, questions: Vec<Question>) {
    let under_way: Vec<RunId> = (pending(&w.flow, &w.work).iter())
        .filter_map(|effect| match effect {
            Effect::Round { run, .. } => Some(*run),
            _ => None,
        })
        .collect();
    w.on(wrote("request", Outsider::Person, true, None));
    for run in under_way {
        w.returns(run, hands_in(&[("code", None)]));
    }
    let research = (w.work.records.started.iter())
        .rfind(|s| s.cell.as_str() == "research")
        .expect("the research runs again")
        .run;
    let mut came = Came::works(vec!["request".into()], Vec::new());
    came.said.questions = questions;
    w.returns(research, came);
}

// Reference: the meaning of a remark in db/schema.sql and crate `work`, module `remark`: an entry at a place of its own
// on the version of the question, and the last on a version stands. That it runs no cell and no agent is given it: the
// records the deciding code decides from and the contents a message is filled from are as they were, nothing is to be
// done for it, and what the cells have new to them is the same. Fails where a remark writes a version of a datum,
// begins a round, answers the question or changes what the work waits for.
#[test]
fn a_remark_is_an_entry_on_the_version_of_the_question_and_changes_nothing_the_work_does_or_a_cell_is_given() {
    for waits in [true, false] {
        let mut w = asking("which", waits);
        let version = w.version("which");
        let before = w.work.clone();
        let decided = w.decision();
        let place = w.work.tick();
        assert_eq!(w.on(remarks("which", version, "Take 1: it is short.")), []);
        assert_eq!(w.on(remarks("which", version, "Take 2: it is safe.")), []);
        let on = w.work.records.questions.last().expect("the question").at;
        let kept: Vec<(Seq, &str, Seq, &str)> = (w.work.remarks.iter())
            .map(|r| (r.at, r.question.as_str(), r.version, r.text.as_str()))
            .collect();
        assert_eq!(
            kept,
            [
                (place, "which", on, "Take 1: it is short."),
                (Seq(place.0 + 1), "which", on, "Take 2: it is safe."),
            ]
        );
        assert_eq!(
            work::remark::on_version(&w.work, on).map(|r| r.text.as_str()),
            Some("Take 2: it is safe."),
            "the last on a version stands"
        );
        assert!(
            w.work.time_of(place) < w.work.time_of(Seq(place.0 + 1)),
            "each was written at its own time"
        );
        // All that is else of the work is as it was, but the times of the two.
        let mut without = w.work.clone();
        without.remarks.clear();
        without.moments.truncate(before.moments.len());
        assert_eq!(without, before, "waits: {waits}");
        assert_eq!(w.decision(), decided);
        // The question stands unanswered: the owner's answer to it is taken, and does what it would have done.
        assert_eq!(
            w.asked().map(|(value, _)| value),
            Some("waiting".to_string()),
            "a remark answers nothing"
        );
        let effects = w.answers("which", version, 2);
        match waits {
            true => assert_eq!(round(&effects).1, "research"),
            false => assert!(matches!(effects.as_slice(), [Effect::Tell { .. }]), "{effects:?}"),
        }
    }
}

// Reference: the event's own words: a remark is on the latest version of a question, so one asked anew has none of its
// own until one is written on the new version, and the remark on the version before stays on that one. Fails where the
// new version is taken for remarked on, or where a remark on the old one is taken.
#[test]
fn a_question_asked_anew_has_no_remark_until_one_is_written_on_its_new_version() {
    let mut w = asking("which", false);
    let first = w.version("which");
    w.on(remarks("which", first, "Take 1."));
    again(&mut w, vec![asked("which", false)]);
    let second = w.version("which");
    assert!(second > first);
    let latest = w.work.records.questions.last().expect("the question").at;
    assert_eq!(work::remark::on_version(&w.work, latest), None);
    assert_eq!(
        work::remark::latest(&w.work, "which").map(|r| r.text.as_str()),
        Some("Take 1.")
    );
    assert_eq!(
        w.refused(remarks("which", first, "Take 1 still.")),
        Refused::NoRemark(NoRemark::NotTheLatest {
            question: "which".to_string(),
            version: first,
            latest: Some(second),
        })
    );
    w.on(remarks("which", second, "Take 2 now."));
    assert_eq!(
        work::remark::on_version(&w.work, latest).map(|r| r.text.as_str()),
        Some("Take 2 now.")
    );
}

// Reference: the refusals as `NoRemark` documents them. Each leaves the work as it was (`W::refused` compares it).
// Fails where a remark is taken on a question the work has not, on one withdrawn or answered, or with nothing said.
#[test]
fn a_remark_on_no_question_on_one_withdrawn_or_answered_or_that_says_nothing_is_refused() {
    let mut w = asking("which", false);
    let version = w.version("which");
    let refused = |why| Refused::NoRemark(why);
    assert_eq!(
        w.refused(remarks("other", version, "Take 1.")),
        refused(NoRemark::NoSuchQuestion("other".to_string()))
    );
    assert_eq!(w.refused(remarks("which", version, " \n\t")), refused(NoRemark::Empty));
    assert_eq!(
        w.refused(remarks("which", version + 1, "Take 1.")),
        refused(NoRemark::NotTheLatest {
            question: "which".to_string(),
            version: version + 1,
            latest: Some(version),
        }),
        "a version there is none of yet"
    );
    w.answers("which", version, 2);
    assert_eq!(
        w.refused(remarks("which", version, "Take 1.")),
        refused(NoRemark::Answered {
            question: "which".to_string(),
            option: 2,
        })
    );

    let mut w = asking("which", false);
    let version = w.version("which");
    again(
        &mut w,
        vec![Question::Withdrawn {
            name: "which".to_string(),
            why: "The request settles it.".to_string(),
        }],
    );
    for version in [version, version + 1] {
        assert_eq!(
            w.refused(remarks("which", version, "Take 1.")),
            refused(NoRemark::Withdrawn("which".to_string()))
        );
    }
}

// Reference: the refusals as `NoRemark` documents them: a work that has ended takes no remark, whatever is said of
// which question, and neither does one that ended on a version of its flow that is not installed, which no flow numbers
// the versions of. Fails where either takes it or is refused for another reason.
#[test]
fn a_work_that_has_ended_takes_no_remark() {
    let mut w = asking("which", false);
    let version = w.version("which");
    // It has ended once the rounds it is being stopped of have come back.
    for effect in w.on(Event::Cancelled { why: None }) {
        if let Effect::Stop { run } = effect {
            w.returns(run, Came::asks(vec![]));
        }
    }
    let ended = Refused::NoRemark(NoRemark::Ended);
    assert_eq!(w.refused(remarks("which", version, "Take 1.")), ended);
    assert_eq!(w.refused(remarks("other", 9, "")), ended);
    let before = w.work.clone();
    let kept = engine::handle_ended(
        decide::End::Cancelled,
        "",
        &mut w.work,
        Time(START).into(),
        remarks("which", version, "Take 1."),
    );
    assert_eq!(kept, Err(ended));
    assert_eq!(w.work, before);
}
