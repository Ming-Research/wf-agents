//! Messages that ask for nothing (`fyi`): a line's cells are only given them, so one starts no round, holds no merge
//! and is counted toward no limit, while a message not marked so does all three as it did (decision
//! a-message-that-asks-for-nothing-is-read-and-not-watched).

use decide::{Decision, End, Waited};
use engine::spoken::NoOne;
use engine::{Effect, Event, Refused, Time, handle_in};
use work::talk::Who;

use super::asking::choice;
use super::single::W;
use super::{compiled, engineer_source};

fn line(name: &str) -> Who {
    Who::Line(name.to_string())
}

fn fyi(from: Who, to: Who) -> Event {
    Event::Fyi {
        who: from,
        to,
        after: 0,
        text: "The release moved to Friday.".to_string(),
    }
}

fn asks(from: Who, to: &str) -> Event {
    Event::Talked {
        who: from,
        to: line(to),
        after: 0,
        text: "Rename it before it merges.".to_string(),
    }
}

/// The work with the reviews' yes on its change: the check before the merge is under way.
fn checking() -> W {
    let w = W::reviewed();
    assert_eq!(w.round().1, "M5");
    w
}

/// Keeps the verdict of the check's round under way, a pass, as the engine does before the round hands in: a request
/// sent from then on leaves the round to end.
fn judged(w: &mut W, commit: &str) {
    let (run, cell) = w.round();
    assert_eq!(cell, "M5");
    w.on(Event::LotChecked {
        check: work::LotCheck {
            run,
            works: vec![1],
            commit: commit.into(),
            judged: commit.into(),
            outcome: work::LotOutcome::Passed,
            steps: 1,
        },
    });
}

fn holds_the_turn(w: &W) -> bool {
    decide::keeps_turn(&w.flow.flow, &w.work.records)
}

// Fails where the message takes the work back to a cell before its merge, which lets the project's turn and the lot's
// passed check go.
#[test]
fn a_message_that_asks_for_nothing_leaves_a_checked_work_to_its_merge() {
    let mut w = checking();
    w.on(fyi(Who::Architect, line("engineer")));
    w.hands_in("M5", &[("checked", Some("yes"))], Vec::new());
    assert!(holds_the_turn(&w), "{:?}", w.decision());
    assert_eq!(w.round().1, "M6");
    w.hands_in("M6", &[], Vec::new());
    assert_eq!(w.round().1, "M7");
    w.hands_in("M7", &[("merged", None)], Vec::new());
    assert_eq!(w.decision(), Decision::Ended(End::Merged));
}

#[test]
fn a_message_not_marked_is_still_taken_before_the_merge() {
    let mut w = checking();
    judged(&mut w, "c0ffee");
    w.on(asks(Who::Architect, "engineer"));
    w.hands_in("M5", &[("checked", Some("yes"))], Vec::new());
    assert_eq!(w.round().1, "I1", "{:?}", w.decision());
}

/// An architect's request to `to`, sent while the check's round runs, its verdict kept, is given to the run of `cell` with what passed. The work
/// has the testing its test review asks for where `tested`.
fn a_request_after_a_prefix_pass_says_what_passed(to: &str, cell_given: &str, tested: bool) {
    let mut w = W::planned();
    w.hands_in("I1", &[("code", None), ("title", None), ("evidence", None)], Vec::new());
    w.on(Event::Wrote {
        block: "lot".into(),
        by: decide::Outsider::Outside,
        content: "Checked and merged together, in this order: W1, W2.".into(),
        matters: true,
        value: None,
    });
    if tested {
        w.hands_in("T1", &[("review_ok", Some("yes"))], Vec::new());
        w.hands_in(
            "T2",
            &[("test_ok", Some("yes")), ("needs_testing", Some("yes"))],
            Vec::new(),
        );
        w.hands_in("T3", &[("design_ok", Some("yes"))], Vec::new());
        w.hands_in("T4", &[("tests", None), ("testing_ok", Some("yes"))], Vec::new());
        // The tester's tests are a change, which the reviews read before the check.
        w.hands_in("T1", &[("review_ok", Some("yes"))], Vec::new());
        w.hands_in(
            "T2",
            &[("test_ok", Some("yes")), ("needs_testing", Some("yes"))],
            Vec::new(),
        );
        w.hands_in("T3", &[("design_ok", Some("yes"))], Vec::new());
    } else {
        w.reviews_pass();
    }
    judged(&mut w, "passing-prefix");
    w.on(asks(Who::Architect, to));
    w.hands_in("M5", &[("checked", Some("yes"))], Vec::new());
    let (editor, cell) = w.round();
    assert_eq!(cell, cell_given);
    let started = w.work.records.started_of(editor).unwrap();
    let block = format!("{to}_agent_messages").as_str().into();
    let message = started.basis[&block].unwrap();
    let rendered = engine::spoken::render(&w.flow, &w.work, &block, message, Some(started.at)).unwrap();
    assert!(
        rendered.contains("Merge check passed. Request blocks merge. Edits need rechecking."),
        "{rendered}"
    );
    assert!(rendered.ends_with("Rename it before it merges."), "{rendered}");
}

#[test]
fn an_architects_request_delivered_after_a_prefix_pass_tells_the_editor_what_passed() {
    a_request_after_a_prefix_pass_says_what_passed("engineer", "I1", false);
}

// The tester's line changes the project's tests, so its commit needs a new check too.
#[test]
fn an_architects_request_to_the_tester_after_a_pass_tells_it_what_passed() {
    a_request_after_a_prefix_pass_says_what_passed("tester", "T4", true);
}

// Fails where a commit made after the check passed lands on that pass, or the pass is still noticed for it.
#[test]
fn a_new_commit_after_the_check_passed_is_reviewed_again_before_any_merge() {
    let mut w = W::planned();
    w.hands_in("I1", &[("code", None), ("title", None), ("evidence", None)], Vec::new());
    w.on(Event::Wrote {
        block: "lot".into(),
        by: decide::Outsider::Outside,
        content: "Checked and merged together, in this order: W1.".into(),
        matters: true,
        value: None,
    });
    w.reviews_pass();
    let (run, cell) = w.round();
    assert_eq!(cell, "M5");
    w.on(Event::LotChecked {
        check: work::LotCheck {
            run,
            works: vec![1],
            commit: "c0ffee".into(),
            judged: "c0ffee".into(),
            outcome: work::LotOutcome::Passed,
            steps: 1,
        },
    });
    w.hands_in("M5", &[("checked", Some("yes"))], Vec::new());
    assert_eq!(w.round().1, "M6");
    w.on(Event::Wrote {
        block: "head".into(),
        by: decide::Outsider::Outside,
        content: "A new commit.".into(),
        matters: true,
        value: None,
    });
    let notice = engine::merge_check::current(&w.flow, &w.work, &w.decision()).expect("the records are read");
    assert_eq!(notice, None);
    w.hands_in("M6", &[], Vec::new());
    // The new commit is looked over as any change is: whether it merges, then its reviews.
    w.looks();
    assert_eq!(w.round().1, "T1", "{:?}", w.decision());
}

// Fails where a pass is still noticed once the list of the works checked together has changed since.
#[test]
fn a_new_list_after_the_pass_leaves_no_merge_notice() {
    let mut w = W::planned();
    w.hands_in("I1", &[("code", None), ("title", None), ("evidence", None)], Vec::new());
    let list = |works: &str| Event::Wrote {
        block: "lot".into(),
        by: decide::Outsider::Outside,
        content: format!("Checked and merged together, in this order: {works}."),
        matters: true,
        value: None,
    };
    w.on(list("W1"));
    w.reviews_pass();
    let (run, cell) = w.round();
    assert_eq!(cell, "M5");
    w.on(Event::LotChecked {
        check: work::LotCheck {
            run,
            works: vec![1],
            commit: "c0ffee".into(),
            judged: "c0ffee".into(),
            outcome: work::LotOutcome::Passed,
            steps: 1,
        },
    });
    w.hands_in("M5", &[("checked", Some("yes"))], Vec::new());
    let notice = |w: &W| engine::merge_check::current(&w.flow, &w.work, &w.decision()).expect("the records are read");
    assert_eq!(notice(&w), Some(engine::merge_check::Status::Passed));
    w.on(list("W1, W2"));
    assert_eq!(notice(&w), None, "{:?}", w.decision());
}

// Fails where a request is taken while the work's merge is under way or may have landed.
#[test]
fn an_ending_or_unsettled_merge_refuses_a_request_to_a_line() {
    let mut w = checking();
    w.hands_in("M5", &[("checked", Some("yes"))], Vec::new());
    w.hands_in("M6", &[], Vec::new());
    assert_eq!(w.round().1, "M7");
    assert_eq!(
        refused(&mut w, asks(Who::Architect, "engineer")),
        Refused::NoOneSpokenTo(NoOne::Ending)
    );
    w.on(Event::MergeSent {
        pull: 7,
        checked: "c0ffee".to_string(),
    });
    assert_eq!(
        refused(&mut w, asks(Who::Architect, "engineer")),
        Refused::NoOneSpokenTo(NoOne::MergeInDoubt)
    );
}

// Fails where a flow installed before the notice, which has no words for it, can no longer give a request sent during
// a check.
#[test]
fn a_flow_with_no_words_for_the_merge_check_gives_a_request_as_it_did() {
    let mut source = engineer_source();
    for text in source.files.values_mut() {
        *text = (text.lines())
            .filter(|line| !line.starts_with("merge_check"))
            .map(|line| format!("{line}\n"))
            .collect();
    }
    let mut w = W::planned_on(compiled(&source));
    w.hands_in("I1", &[("code", None), ("title", None), ("evidence", None)], Vec::new());
    w.reviews_pass();
    judged(&mut w, "c0ffee");
    w.on(asks(Who::Architect, "engineer"));
    w.hands_in("M5", &[("checked", Some("yes"))], Vec::new());
    let (editor, cell) = w.round();
    assert_eq!(cell, "I1");
    let started = w.work.records.started_of(editor).unwrap();
    let block = "engineer_agent_messages".into();
    let message = started.basis[&block].unwrap();
    let rendered = engine::spoken::render(&w.flow, &w.work, &block, message, Some(started.at)).unwrap();
    assert!(rendered.contains("Act on it."), "{rendered}");
    assert!(!rendered.contains("Merge check"), "{rendered}");
}

/// The work waiting at I1 for the answer to its question `naming`, the test review having failed the change.
fn waiting() -> W {
    let mut w = W::passed_plan();
    w.asks("Q1", &[], vec![choice("naming", false)]);
    w.hands_in("I1", &[("code", None), ("title", None), ("evidence", None)], Vec::new());
    w.hands_in("T1", &[("review_ok", Some("yes"))], Vec::new());
    let failed = [
        ("test_ok", Some("no")),
        ("test_review", None),
        ("needs_testing", Some("no")),
    ];
    w.hands_in("T2", &failed, Vec::new());
    names_the_question(&mut w, &[]);
    w
}

/// I1 returns, naming these as dealt with and its question as waited for.
fn names_the_question(w: &mut W, dealt_with: &[&str]) {
    let (run, cell) = w.round();
    assert_eq!(cell, "I1");
    let mut came = w.read("I1", dealt_with, &[]);
    came.said.waits_for_questions = Some(vec!["naming".into()]);
    w.on(Event::Returned {
        run,
        came,
        spent: engine::Spent::NOTHING,
    });
    assert!(
        matches!(&w.decision(), Decision::Wait { at, on }
            if at.as_str() == "I1" && matches!(on.as_slice(), [Waited::Answer { .. }])),
        "{:?}",
        w.decision()
    );
}

// Fails where the message releases the cell that waits or starts a cell of the line it is told to, the deep
// researcher's and the tester's among them, whose lines have a cell that only takes messages.
#[test]
fn a_message_that_asks_for_nothing_starts_no_cell_and_ends_no_wait() {
    let mut w = waiting();
    let before = w.decision();
    for to in [
        "engineer",
        "plan_reviewer",
        "code_reviewer",
        "deep_researcher",
        "tester",
    ] {
        let effects = w.on(fyi(Who::Architect, line(to)));
        assert_eq!(effects, [], "{to}");
        assert_eq!(w.decision(), before, "{to}");
    }
}

// Fails where the messages that ask for nothing fill the line's queue, so that the one behind them is not reached.
#[test]
fn a_message_behind_many_that_ask_for_nothing_releases_the_cell_that_waits() {
    let mut w = waiting();
    let before = w.decision();
    for _ in 0..5 {
        w.on(fyi(line("code_reviewer"), line("engineer")));
    }
    assert_eq!(w.decision(), before);
    w.on(asks(line("code_reviewer"), "engineer"));
    let (run, cell) = w.round();
    assert_eq!(cell, "I1");
    assert!(
        w.told(run, "I1").iter().any(|name| name == "engineer_agent_messages"),
        "{:?}",
        w.told(run, "I1")
    );
}

// Fails where messages that ask for nothing count toward the sender's exchange, holding the work sooner, or let one at
// its limit begin a round.
#[test]
fn messages_that_ask_for_nothing_are_counted_by_no_limit() {
    let mut w = waiting();
    for n in 0..3 {
        for _ in 0..4 {
            w.on(fyi(line("code_reviewer"), line("engineer")));
        }
        w.on(asks(line("code_reviewer"), "engineer"));
        assert_eq!(w.round().1, "I1", "message {n}: {:?}", w.decision());
        names_the_question(&mut w, &["engineer_agent_messages"]);
    }
    for _ in 0..4 {
        w.on(fyi(line("code_reviewer"), line("engineer")));
    }
    let effects = w.on(asks(line("code_reviewer"), "engineer"));
    assert!(
        !effects.iter().any(|effect| matches!(effect, Effect::Round { .. })),
        "{effects:?}"
    );
}

fn refused(w: &mut W, event: Event) -> Refused {
    let now = Time(w.clock + 1000);
    handle_in(&w.flow, &mut w.work, now.into(), event, w.room).expect_err("the message is refused")
}

#[test]
fn only_an_agents_message_to_a_line_that_takes_them_can_ask_for_nothing() {
    let mut w = checking();
    for (from, to) in [
        (Who::Owner, line("engineer")),
        (line("engineer"), Who::Owner),
        (line("engineer"), Who::Architect),
    ] {
        assert_eq!(refused(&mut w, fyi(from, to)), Refused::NoFyi);
    }
    assert_eq!(w.work.talked.len(), 0, "a refused message is not kept");

    // A flow whose engineer's line takes none, as a version installed before this kind of message.
    let mut source = engineer_source();
    for text in source.cells.values_mut() {
        *text = text
            .replace(", \"engineer_fyi_messages\"", "")
            .replace("  \"engineer_fyi_messages\",\n", "")
            .replace("engineer_fyi_messages = { latest_entries = 3 }\n", "");
    }
    let mut w = W::started_on(compiled(&source));
    assert_eq!(refused(&mut w, fyi(Who::Architect, line("engineer"))), Refused::NoFyi);
    assert_eq!(refused(&mut w, fyi(Who::Architect, line("nobody"))), Refused::NoFyi);
}

// Fails where a cell that takes agents' messages is not given those that ask for nothing, where it watches them, or
// where a cell that only takes messages is given them: it has nothing to do with one.
#[test]
fn every_cell_that_takes_agents_messages_reads_and_does_not_watch_those_that_ask_for_nothing() {
    let flow = super::engineer();
    for (cell, spec) in flow.flow.cells().iter().zip(&flow.cells) {
        let name = |suffix: &str| spec.line.as_ref().map(|line| format!("{line}_{suffix}"));
        let (agents, asks_nothing) = (name("agent_messages"), name("fyi_messages"));
        let takes =
            |blocks: &[decide::BlockId], name: &Option<String>| blocks.iter().any(|b| Some(&b.0) == name.as_ref());
        let given: Vec<decide::BlockId> = spec.given.iter().map(|g| g.block.clone()).collect();
        let expected = takes(&cell.runs_on, &agents) && !flow.flow.messages_only(&cell.id);
        assert_eq!(takes(&given, &asks_nothing), expected, "{}", cell.id.as_str());
        assert!(!takes(&cell.runs_on, &asks_nothing), "{}", cell.id.as_str());
    }
}

#[test]
fn a_work_that_has_ended_takes_no_message_that_asks_for_nothing() {
    let mut w = checking();
    w.hands_in("M5", &[("checked", Some("yes"))], Vec::new());
    w.hands_in("M6", &[], Vec::new());
    w.hands_in("M7", &[("merged", None)], Vec::new());
    assert_eq!(
        refused(&mut w, fyi(Who::Architect, line("engineer"))),
        Refused::NoOneSpokenTo(NoOne::Ended)
    );
}
