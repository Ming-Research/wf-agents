//! The records of entries the driver keeps for the architect of a project ([`driver::entries`]): what in the project
//! needs the architect, the owner's words in the talks of the project's items, and what the architects of other
//! projects said to it. Each is written into the work of the project's root, whose flow keeps it, one entry beside
//! those before it, though it reads as one before it does; the owner's message and its entry are kept together or not
//! at all.

use driver::NewItem;
use driver::entries::{ARCHITECTS, HAPPENED, Sayer, TALKS};
use flow::{Compiled, Has, Source, compile};
use store::Storage;
use work::talk::Who as Side;

use super::acting::start_choice;
use super::*;

/// The flow of a project's architect, as far as these tests need it: its items stand at a root, and its one cell, an
/// agent's, watches the three records the engine keeps for the architect, each defined by the repository's file beside
/// the flows, and the head of main, which is no record of entries. It runs while its root is open in the running scope,
/// which no test here opens: the entries are added to its records whether or not it runs.
pub(super) fn keeper() -> Compiled {
    let flow = r#"
        name = "keeper"
        root = true
        order = ["keep"]
        data = ["happened", "talks", "architects", "main"]
        [limits]
        runs = 3
        returns = 2
        calls = 3
        leaves = 3
    "#;
    let parts = [
        ("lines/main.toml", ""),
        ("blocks/kept.toml", "shown = true\n"),
        (
            "../data/happened.toml",
            include_str!("../../../../../flow/data/happened.toml"),
        ),
        (
            "../data/talks.toml",
            include_str!("../../../../../flow/data/talks.toml"),
        ),
        (
            "../data/architects.toml",
            include_str!("../../../../../flow/data/architects.toml"),
        ),
        ("../data/main.toml", include_str!("../../../../../flow/data/main.toml")),
        RUNNING_BLOCK,
    ];
    let keep = r#"
        title = "Keep the items"
        kind = "agent"
        line = "main"
        task = "Keep the items."
        watches = ["happened", "talks", "architects", "main"]
        outputs = ["kept"]

        [kinds]
        happened = { latest_entries = 20 }
        talks = { latest_entries = 20 }
        architects = { latest_entries = 20 }
        main = "latest"
    "#;
    let source = Source {
        flow: flow.to_string(),
        cells: test_support::texts(&[("keep", keep)]),
        files: test_support::texts(&parts),
    };
    let has = Has {
        sources: [HAPPENED, TALKS, ARCHITECTS, "main", driver::RUNNING]
            .map(str::to_string)
            .into(),
        texts: driver::texts(),
        ..Default::default()
    };
    compile(&source, &has).expect("the flow of the architect compiles")
}

/// The root of the project of this name, on the flow of its architect.
pub(super) fn root(project: &str) -> NewItem {
    NewItem {
        root: true,
        project: project.to_string(),
        ..new_item("the architect", &[], "keeper")
    }
}

/// The text of each version of the work's block, in order.
pub(super) fn entries(h: &H, work: WorkNumber, block: &str) -> Vec<String> {
    let kept = h.d().work(work).expect("the work is there");
    let versions = decide::versions(&kept.work.records);
    (versions.get(&block.into()).into_iter().flatten())
        .map(|v| {
            (kept.work.contents.get(&(block.into(), v.at)))
                .map(|c| c.read().expect("the text is held").to_string())
                .expect("each version has its text")
        })
        .collect()
}

/// The owner, or the architect, says this in the item's talk, having read it up to the message numbered `after`.
fn said(who: Side, after: u64, text: &str) -> Event {
    Event::Talked {
        to: if who == work::talk::Who::Owner {
            work::talk::Who::Architect
        } else {
            work::talk::Who::Owner
        },
        who,
        after,
        text: text.to_string(),
    }
}

/// The entry that tells the architect of the owner's message of this number in the item's talk, in the words of the
/// repository's file of the record (`flow/data/talks.toml`).
fn told(message: u64, item: ItemNumber) -> String {
    format!("The owner wrote message {message} in the talk of {item}.")
}

// An entry is added each time one is told, though it reads as the one before it does: two things that happened may be
// told in the same words. Only the works of the project whose flow keeps the record get it: a work whose flow has no
// block of the source is written nothing, nor is the root of another project; and a block of the source that is no
// record of entries, as main's, is written nothing by an entry. The project has no slot, so that the item added, which
// could start, adds no entry of a slot come free beside those the test adds. Fails where an entry equal to the last is
// dropped, or written where no record of it is kept.
#[test]
fn each_entry_is_added_though_it_reads_as_the_last_and_only_to_the_projects_record_of_it() {
    let mut h = H::with_slots(vec![keeper(), short()], 0);
    let (_, ours) = h.add(root(PROJECT));
    let (_, theirs) = h.add(root("two"));
    let (_, other) = h.add(new_item("a", &[], "short"));
    let before = h.d().work(other).expect("the work is there").work.records.clone();
    h.append(PROJECT, HAPPENED, "A work merged.");
    h.append(PROJECT, HAPPENED, "A work merged.");
    let added = [
        "#3 \"home\" was added by the owner.",
        "#4 \"a\" was added by the owner.",
    ];
    assert_eq!(
        entries(&h, ours, "happened"),
        [added[0], added[1], "A work merged.", "A work merged."]
    );
    assert_eq!(entries(&h, theirs, "happened"), Vec::<String>::new());
    assert_eq!(h.d().work(other).expect("the work is there").work.records, before);
    h.append(PROJECT, "main", "Main is at 1.");
    assert_eq!(entries(&h, ours, "main"), Vec::<String>::new());
    // What the outside says now of the same block is written once, however often it is said.
    h.outside("main", "Main is at 1.");
    h.outside("main", "Main is at 1.");
    assert_eq!(entries(&h, ours, "main"), ["Main is at 1."]);
}

// What the architect of another project says is added to the record of what other architects said, in the words of the
// repository's file of it, naming the project whose architect said it; said twice, it is there twice. Fails where the
// words or the project are not in the entry, or a second saying is dropped.
#[test]
fn what_another_projects_architect_says_is_added_to_the_architects_record_with_its_project() {
    let mut h = H::with(vec![keeper()]);
    let (_, ours) = h.add(root(PROJECT));
    let words = "Our item that adds the page waits for one of yours.";
    h.tell(PROJECT, "two", words);
    h.tell(PROJECT, "two", words);
    let entry = format!("The architect of two:\n\n{words}");
    assert_eq!(entries(&h, ours, "architects"), [entry.clone(), entry]);
}

/// The overseer's words to the project's architect, said by the session `overseer` as having read the project's
/// messages with the overseer up to `after`: what came of them.
fn overseer_tells(h: &mut H, project: &str, after: u64, words: &str) -> Result<driver::entries::Told, Failed> {
    let by = work::Actor::Session("overseer".to_string());
    h.told(project, Sayer::Overseer { by: &by, after }, words)
}

/// The project's messages between the overseer and its architect, the latest first, as the store keeps them.
fn overseer_messages(h: &H, project: &str) -> store::OverseerPage {
    let messages = store::OverseerMessages::open(&h.db.path).expect("the overseer's messages open");
    messages
        .page(project, u64::MAX, 10)
        .expect("the overseer's messages are read")
}

// The overseer's words are added to the project's root as an entry of what its architect is told, in the words of the
// repository's file for the overseer, and kept among the overseer's messages with the project's architect in the same
// scope, with the number they took and how far the overseer had read; said twice, they are there twice. Fails where the
// entry or the message is missing, the number or what was read is wrong, or a second saying is dropped.
#[test]
fn the_overseers_words_are_an_entry_of_what_the_architect_is_told_and_a_message_kept_with_it() {
    let mut h = H::with(vec![keeper()]);
    let (_, ours) = h.add(root(PROJECT));
    let told = overseer_tells(&mut h, PROJECT, 0, "The engine starts again at noon.").expect("the words are told");
    assert_eq!(told.message, Some(1));
    let again = overseer_tells(&mut h, PROJECT, 1, "It has started.").expect("the words are told");
    assert_eq!(again.message, Some(2));
    assert_eq!(
        entries(&h, ours, ARCHITECTS),
        [
            "The overseer:\n\nThe engine starts again at noon.",
            "The overseer:\n\nIt has started."
        ]
    );
    let page = overseer_messages(&h, PROJECT);
    assert_eq!((page.count, page.read), (2, 1));
    let said: Vec<(u64, Option<u64>, &str)> = (page.messages.iter())
        .map(|message| (message.n, message.after, message.text.as_str()))
        .collect();
    assert_eq!(
        said,
        [
            (2, Some(1), "It has started."),
            (1, Some(0), "The engine starts again at noon.")
        ]
    );
}

// The overseer's words reach no one where no work of the project keeps what its architect is told, and cannot say they
// read past the project's latest message: each is refused, and neither an entry nor a message is kept. Fails where
// such words are kept anywhere, or refused for another reason.
#[test]
fn the_overseers_words_to_no_architect_or_past_the_latest_message_are_refused_and_keep_nothing() {
    let mut h = H::with(vec![keeper()]);
    let (_, ours) = h.add(root(PROJECT));
    let none = overseer_tells(&mut h, "two", 0, "Hello.");
    assert!(
        matches!(&none, Err(Failed::NoArchitect(project)) if project == "two"),
        "{none:?}"
    );
    let past = overseer_tells(&mut h, PROJECT, 3, "Done.");
    assert!(matches!(past, Err(Failed::NotRead { after: 3, latest: 0 })), "{past:?}");
    assert_eq!(entries(&h, ours, ARCHITECTS), Vec::<String>::new());
    assert_eq!(overseer_messages(&h, PROJECT).count, 0);
    assert_eq!(overseer_messages(&h, "two").count, 0);
}

// A stop as the entry that carries the overseer's words is written keeps neither the entry nor the words: the store
// fails as it saves the root's work, after the words were kept in the same scope, and the driver stops having kept
// nothing; read again from the store, the root has no entry and the project no message. Fails where the words outlive
// the stop without their entry, where the entry is kept, or where the driver says it kept anything.
#[test]
fn a_stop_as_the_overseers_entry_is_written_keeps_neither_it_nor_the_words() {
    let mut h = H::with(vec![keeper()]);
    let (_, ours) = h.add(root(PROJECT));
    h.arm(Plan::Fail {
        op: Some(Op::Save),
        n: 1,
        on: false,
    });
    let by = work::Actor::Session("overseer".to_string());
    let now = h.now();
    let told = (h.dm()).tell(now, PROJECT, Sayer::Overseer { by: &by, after: 0 }, "Started again.");
    assert!(
        matches!(told, Err(Failed::Stopped { kept: false, .. })),
        "the driver did not stop having kept nothing: {told:?}"
    );
    assert_eq!(
        h.ops(),
        [Op::OverseerWords, Op::Save],
        "the words were not kept before the entry"
    );
    assert_eq!(
        overseer_messages(&h, PROJECT).count,
        0,
        "the words were kept without their entry"
    );
    h.arm(Plan::Never);
    h.restart();
    assert_eq!(entries(&h, ours, ARCHITECTS), Vec::<String>::new());
}

// The owner's message in the talk of an item of the project, the root's included, adds one entry to the root's record
// of the talks, pointing to the item and the message; the architect's own message adds none, and nor does the owner's
// message in the talk of another project's item. Fails where an entry is missing, added twice, or added for the
// architect's words.
#[test]
fn the_owners_message_in_a_talk_adds_one_entry_to_its_projects_root_and_the_architects_none() {
    let mut h = H::with(vec![keeper(), short()]);
    let (top, architect) = h.add(root(PROJECT));
    let (a, wa) = h.add(new_item("a", &[], "short"));
    let (_, wb) = h.add(NewItem {
        project: "two".to_string(),
        ..new_item("b", &[], "short")
    });
    h.on(wa, said(Side::Owner, 0, "Why is it paused?"));
    assert_eq!(entries(&h, architect, "talks"), [told(1, a)]);
    h.on(wa, said(Side::Architect, 1, "It waits for the item it depends on."));
    assert_eq!(entries(&h, architect, "talks"), [told(1, a)]);
    h.on(wa, said(Side::Owner, 2, "Then let it on."));
    h.on(architect, said(Side::Owner, 0, "What goes first?"));
    h.on(wb, said(Side::Owner, 0, "And this one?"));
    assert_eq!(entries(&h, architect, "talks"), [told(1, a), told(3, a), told(1, top)]);
    let talk = &h.d().work(wa).expect("the work is there").work.talked;
    assert_eq!(talk.len(), 3, "the messages are kept with the item's talk");
}

/// A stop between the owner's message being kept and its entry being kept, as `plan` puts it, the store having made the
/// calls `ops` by then, keeps neither. The driver says it kept nothing, as the store holds nothing of either; opened
/// again, the message said again is kept with one entry.
fn a_stop_between_the_owners_message_and_its_entry_keeps_nothing(plan: Plan, ops: Vec<Op>) {
    let mut h = H::with(vec![keeper(), short()]);
    let (_, architect) = h.add(root(PROJECT));
    let (a, wa) = h.add(new_item("a", &[], "short"));
    let message = said(Side::Owner, 0, "Why is it paused?");
    let held = |h: &H, work: WorkNumber| h.reader.load(work).expect("the work loads");
    let written = held(&h, architect).records.written.len();
    h.arm(plan);
    let now = h.now();
    let kept = match h.try_on(now, wa, message.clone()) {
        Outcome::Stopped { kept } => kept,
        Outcome::Done(_) => panic!("the driver did not stop as the plan of the store said"),
    };
    assert!(!kept, "the driver said it kept the message");
    assert_eq!(h.ops(), ops, "the cut is not between the message and its entry");
    assert_eq!(held(&h, wa).talked.len(), 0, "the message is kept");
    let entry = held(&h, architect).records.written.len();
    assert_eq!(entry, written, "the entry is kept");
    h.restart();
    h.on(wa, message);
    assert_eq!(entries(&h, architect, "talks"), [told(1, a)]);
    assert_eq!(h.d().work(wa).expect("the work is there").work.talked.len(), 1);
}

// The process stops right after the owner's message is written, before its entry is: neither is kept. Fails where the
// message is kept without its entry, or the driver says otherwise of what was kept.
#[test]
fn a_stop_after_the_owners_message_is_written_keeps_neither_it_nor_its_entry() {
    a_stop_between_the_owners_message_and_its_entry_keeps_nothing(Plan::DieAfter { n: 1 }, vec![Op::Save]);
}

// The store fails at the owner's message's entry, the message written: as above.
#[test]
fn a_store_failing_at_the_owners_messages_entry_keeps_neither_it_nor_the_message() {
    let plan = Plan::Fail {
        op: Some(Op::Save),
        n: 2,
        on: false,
    };
    a_stop_between_the_owners_message_and_its_entry_keeps_nothing(plan, vec![Op::Save, Op::Save]);
}

#[test]
fn a_line_message_only_notifies_the_architect_when_addressed_to_the_architect() {
    let mut h = H::with(vec![keeper(), short()]);
    let (_, architect) = h.add(root(PROJECT));
    let (item, work) = h.add(new_item("a", &[], "short"));
    let tell = |to| Event::Talked {
        who: Side::Line("engineer".into()),
        to,
        text: "Check the premises.".into(),
        after: 0,
    };
    h.on(work, tell(Side::Owner));
    assert!(entries(&h, architect, "talks").is_empty());
    h.on(work, tell(Side::Architect));
    let notes = entries(&h, architect, "talks");
    assert_eq!(notes.len(), 1);
    assert!(
        notes[0].contains("engineer") && notes[0].contains("message 2") && notes[0].contains(&item.to_string()),
        "{notes:?}"
    );
    assert!(!notes[0].contains("Check the premises."));
}

// The notice save fails after the item save. Reopening must show the open question, the pause and no cancel. One
// retry must commit the selected action and the notice. Reopening and repeating it must do nothing again.
#[test]
fn an_item_answer_action_and_notice_roll_back_together_and_are_retried_once() {
    answer_with_notice_failure(
        Plan::Fail {
            op: Some(Op::Save),
            n: 2,
            on: false,
        },
        &[Op::Save, Op::Save],
    );
}

#[test]
fn a_diverged_architect_notice_rolls_back_and_can_be_retried_without_restarting() {
    answer_with_notice_failure(Plan::Diverge { n: 2 }, &[Op::Save, Op::Save, Op::Load]);
}

fn answer_with_notice_failure(plan: Plan, ops: &[Op]) {
    let mut h = H::with(vec![keeper(), short()]);
    let (root, architect) = h.add(root(PROJECT));
    let (item, work) = h.add(NewItem {
        under: vec![root],
        ..new_item("Study the cases", &[], "short")
    });
    h.on(
        work,
        Event::AskedInTalk {
            question: start_choice(),
        },
    );
    let choose = || Event::AnsweredInTalk {
        message: 1,
        version: 1,
        option: 3,
    };
    let before = h.reader.load(work).unwrap();
    h.arm(plan);
    let now = h.now();
    if matches!(plan, Plan::Diverge { .. }) {
        let refused = h.dm().happened(now, work, choose()).unwrap_err();
        assert!(
            matches!(refused, Failed::AnswerNoticeRefused { work, .. } if work == architect),
            "{refused:?}"
        );
        assert_eq!(h.d().work(work).unwrap().work, &before);
        assert!(h.d().fault().is_none());
    } else {
        assert!(matches!(
            h.try_on(now, work, choose()),
            Outcome::Stopped { kept: false }
        ));
    }
    assert_eq!(h.ops(), ops);
    assert_eq!(h.reader.load(work).unwrap(), before);

    if matches!(plan, Plan::Diverge { .. }) {
        h.arm(Plan::Never);
    } else {
        h.restart();
    }
    assert!(entries(&h, architect, TALKS).is_empty());
    assert_eq!(
        work::talk::pending(h.d().work(work).unwrap().work)
            .next()
            .map(|(message, _)| message),
        Some(1)
    );
    assert_eq!(
        h.on(work, choose()),
        [Todo {
            work,
            effect: Effect::Release { end: End::Cancelled }
        }]
    );
    let cancelled = h.reader.load(work).unwrap();
    assert_eq!(cancelled.records.cancels.len(), 1);
    assert!(cancelled.records.started.is_empty());
    assert!(cancelled.records.pauses.iter().all(|entry| entry.paused));
    assert_eq!(cancelled.item_answers.len(), 1);
    let notice = format!("The owner chose option 3 of version 1 of question 1 in the talk of {item}.");
    assert_eq!(entries(&h, architect, TALKS).as_slice(), std::slice::from_ref(&notice));

    h.restart();
    assert!(h.on(work, choose()).is_empty());
    let after = h.reader.load(work).unwrap();
    assert_eq!(after.records.cancels, cancelled.records.cancels);
    assert_eq!(after.item_answers, cancelled.item_answers);
    assert_eq!(entries(&h, architect, TALKS), [notice]);
}

#[test]
fn a_refused_architect_notice_keeps_the_question_open_and_other_projects_running() {
    let mut h = H::with(vec![keeper(), short()]);
    let (root, architect) = h.add(root(PROJECT));
    let (_, work) = h.add(NewItem {
        under: vec![root],
        ..new_item("Study the cases", &[], "short")
    });
    let (_, other) = h.add(NewItem {
        project: "two".to_string(),
        ..new_item("Keep another project going", &[], "short")
    });
    h.on(
        work,
        Event::AskedInTalk {
            question: start_choice(),
        },
    );
    let todos = h.on(architect, Event::MergedOutside { pull: 1, why: None });
    h.released(todos);
    assert_eq!(h.decision(architect), Decision::Ended(End::MergedOutside));
    let before = h.reader.load(work).unwrap();
    let now = h.now();
    let refused = h
        .dm()
        .happened(
            now,
            work,
            Event::AnsweredInTalk {
                message: 1,
                version: 1,
                option: 1,
            },
        )
        .expect_err("the answer is refused");
    assert!(
        matches!(refused, Failed::AnswerNoticeRefused { work, .. } if work == architect),
        "{refused:?}"
    );
    assert_eq!(h.reader.load(work).unwrap(), before);
    assert_eq!(h.d().work(work).unwrap().work, &before);
    assert_eq!(
        work::talk::pending(h.d().work(work).unwrap().work)
            .next()
            .map(|(message, _)| message),
        Some(1)
    );
    assert!(entries(&h, architect, TALKS).is_empty());
    h.on(other, said(Side::Owner, 0, "Continue the other project."));
    assert_eq!(h.d().work(other).unwrap().work.talked.len(), 1);
}
