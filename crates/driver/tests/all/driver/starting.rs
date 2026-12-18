//! Opening the driver on works going on: after a stop it closes every item of the running scope before it looks at any
//! work, unless the stop chose to leave the scope as it stood, so that after a stop nothing begins a round the owner has
//! not opened since they could see how things stand (principle no-unseen-spending-loop). What was to be done is given
//! all the same, a round under way at the stop among it; a work outside the scope begins no new round of an agent, but a
//! run that answers a note, or the owner's words to a cell that ran, has its rounds. A run for the owner's words only
//! replies, as it does while the item is on hold or the engine's own pause holds the work. A pause of everything that
//! the installation kept before the running scope, standing as it opens, is turned off.

use decide::Holder;
use driver::{NewItem, Span};
use engine::Work;
use engine::spoken::To;

use super::*;

/// The owner's word that the merge may go: no until they write yes.
const GO: &str = "values = [\"no\", \"yes\"]\ndefault = \"no\"\nfrom = \"owner\"\n";

/// A writer that reads a request and a note to it, both of which people write, and the merge, once the owner says to.
fn noted() -> flow::Compiled {
    let flow = r#"
        name = "noted"
        order = ["write", "merge"]
        [limits]
        runs = 2
        returns = 2
        calls = 3
        leaves = 3
    "#;
    let parts = [
        ("lines/main.toml", ""),
        ("blocks/request.toml", "from = \"owner\"\n"),
        ("blocks/note.toml", "from = \"owner\"\nnote = true\n"),
        ("blocks/text.toml", ""),
        ("blocks/go.toml", GO),
        ("blocks/merged.toml", "shown = true\n"),
        RUNNING_BLOCK,
    ];
    let write = r#"
        title = "Write"
        kind = "agent"
        effort = "high"
        line = "main"
        task = "Write the text the request asks for."
        watches = ["request", "note"]
        outputs = ["text"]

        [kinds]
        request = "last_and_latest"
        note = "last_and_latest"
    "#;
    let merge = r#"
        title = "Merge"
        kind = "engine"
        act = "merge"
        requires = { go = "yes" }
        watches = ["text", "go"]
        outputs = ["merged"]
    "#;
    compiled(flow, &parts, &[("write", write), ("merge", merge)])
}

/// A writer that has the questions it asks the owner and the owner's words to it in data of its own, as each agent's cell
/// of the repository's flows has, beside a request that people write, and the merge. The two data are made from the
/// files `flow/data/of_a_cell/` holds, which every flow of the repository takes them from.
fn spoken_to() -> flow::Compiled {
    speaking(false)
}

pub(super) fn speaking(by_line: bool) -> flow::Compiled {
    let flow = r#"
        name = "spoken"
        order = ["write", "merge"]
        [limits]
        runs = 2
        returns = 2
        calls = 3
        leaves = 3
    "#;
    let mut parts = vec![
        ("lines/main.toml", ""),
        ("blocks/request.toml", "from = \"owner\"\n"),
        ("blocks/text.toml", ""),
        ("blocks/go.toml", GO),
        ("blocks/merged.toml", "shown = true\n"),
        RUNNING_BLOCK,
    ];
    // Of a version kept before the owner spoke to a line, the writer's own words, as the engine wrote them then.
    let words = (
        "../data/of_a_cell/words.toml",
        "name = \"{cell}_words\"\nfrom = \"words\"\nrecords_entries = true\ninterrupts = true\nshown = true\n\n\
         [writes]\nowner = \"The owner:\\n\\n{words}\"\nreply = \"An agent:\\n\\n{reply}\"\n",
    );
    let write = r#"
        title = "Write"
        kind = "agent"
        effort = "high"
        line = "main"
        task = "Write the text the request asks for."
        watches = ["request", "write_words"]
        outputs = ["text", "write_words"]

        [kinds]
        request = "last_and_latest"
        write_words = "all"
    "#;
    let merge = r#"
        title = "Merge"
        kind = "engine"
        act = "merge"
        requires = { go = "yes" }
        watches = ["text", "go"]
        outputs = ["merged"]
    "#;
    let mut writer = write.to_string();
    if by_line {
        parts.push((
            "../data/of_a_cell/questions.toml",
            include_str!("../../../../../flow/data/of_a_cell/questions.toml"),
        ));
        parts.push((
            "../data/of_a_line/owner_messages.toml",
            include_str!("../../../../../flow/data/of_a_line/owner_messages.toml"),
        ));
        parts.push((
            "../data/of_a_line/agent_messages.toml",
            include_str!("../../../../../flow/data/of_a_line/agent_messages.toml"),
        ));
        // As in the repository's flows, the writer asks in its questions and is spoken to through its line's messages,
        // and answers the owner by `conversation`.
        writer = writer.replace(
            r#"watches = ["request", "write_words"]"#,
            r#"watches = ["request", "write_questions", "main_owner_messages", "main_agent_messages"]"#,
        );
        writer = writer.replace(
            r#"outputs = ["text", "write_words"]"#,
            r#"outputs = ["text", "write_questions"]"#,
        );
        writer = writer.replace("        write_words = \"all\"\n", "        write_questions = \"all\"\n");
        writer.push_str("main_agent_messages = { new_entries = 3 }\n");
        writer.push_str("main_owner_messages = { new_entries = 3 }\n");
    } else {
        parts.push(words);
    }
    compiled(flow, &parts, &[("write", &writer), ("merge", merge)])
}

/// How many rounds the work has begun.
fn begun(work: &Work) -> usize {
    work.records.rounds.len()
}

#[test]
fn opened_on_works_going_on_it_closes_the_scope_and_begins_nothing_until_the_owner_opens_it() {
    let mut h = H::new();
    // A work with a round under way, and one waiting for a tool's result.
    let (under_way_item, under_way) = h.add_let_on(new_item("under way", &[], "judged"));
    let (at_call_item, at_call) = h.add_let_on(new_item("at a call", &[], "judged"));
    h.returns(at_call, Came::asks(vec![tool("search")]));
    let pending = h.d().pending();

    let todos = h.reopen();
    assert_eq!(todos, pending, "opening gives what was to be done, and nothing more");
    assert!(h.d().scope().is_empty());
    assert_eq!(pause_of(&h, under_way), None, "no work is paused as the driver opens");

    // The round under way ends and the call has its result: neither work begins its next round.
    assert_eq!(rounds(&h.hands_in(under_way, &[("text", None)])), []);
    assert_eq!(h.d().held(under_way), Some(Holder::Stopped));
    let call = match &h.d().pending()[..] {
        [
            Todo {
                effect: Effect::Halt { halt: call, .. },
                ..
            },
        ] => *call,
        other => panic!("only the tool's call is to be done: {other:?}"),
    };
    assert_eq!(rounds(&h.answer(at_call, call)), []);
    assert_eq!(h.d().held(at_call), Some(Holder::Stopped));

    // The owner opens each item again: each work goes on where it stood.
    assert_eq!(rounds(&h.open(under_way_item)), [(under_way, "judge".to_string(), 1)]);
    assert_eq!(rounds(&h.open(at_call_item)), [(at_call, "write".to_string(), 1)]);
}

#[test]
fn opened_after_a_stop_that_leaves_the_works_going_on_it_keeps_the_scope_as_it_stood() {
    let mut h = H::new();
    let (item, work) = h.add_let_on(new_item("going", &[], "judged"));
    let now = h.now();
    (h.dm().ask_to_stop(now, false, store::OnRestart::GoOn)).expect("the next start lets works go on");
    h.reopen_with_the_works_going_on();
    assert_eq!(h.d().scope(), &std::collections::BTreeSet::from([item]));
    assert_eq!(
        rounds(&h.hands_in(work, &[("text", None)])),
        [(work, "judge".to_string(), 1)]
    );
}

#[test]
fn every_stretch_a_standing_pause_of_everything_held_is_kept_by_whom_and_read_back_whole_as_the_driver_opens_again() {
    let mut h = H::new();
    let (_, work) = h.add_let_on(new_item("going", &[], "plain"));
    // An installation older than the running scope kept a pause of everything, set by the owner, which stands as the
    // engine starts again.
    let set = h.now();
    h.keep_retired_pause(true, Pauser::Person, set.0);
    h.now();
    h.reopen();
    let opened = Time(h.clock);
    assert_eq!(pause_of(&h, work), None, "the pause of everything pauses no work");
    let spans = vec![Span {
        from: set,
        until: Some(opened),
    }];
    assert_eq!(h.d().retired_spans(), spans.as_slice());
    // The pause is off for good: opened again, the stretch is read back from the store as it was, and no other begins.
    h.now();
    h.reopen();
    assert_eq!(h.d().retired_spans(), spans.as_slice());
}

#[test]
fn a_pause_of_everything_the_owner_lifted_before_is_a_stretch_and_the_one_that_stands_ends_as_the_driver_opens() {
    let mut h = H::new();
    h.add_let_on(new_item("going", &[], "plain"));
    // Set by the owner and lifted, then set by the engine as it started, which stands as the engine starts again.
    let (first, lifted, second) = (Time(h.clock + 1000), Time(h.clock + 2000), Time(h.clock + 3000));
    h.keep_retired_pause(true, Pauser::Person, first.0);
    h.keep_retired_pause(false, Pauser::Person, lifted.0);
    h.keep_retired_pause(true, Pauser::Engine, second.0);
    h.clock += 4000;
    h.reopen();
    let opened = Time(h.clock);
    let spans = vec![
        Span {
            from: first,
            until: Some(lifted),
        },
        Span {
            from: second,
            until: Some(opened),
        },
    ];
    assert_eq!(h.d().retired_spans(), spans.as_slice());
    h.now();
    h.reopen();
    assert_eq!(
        h.d().retired_spans(),
        spans.as_slice(),
        "read back from the store as they were"
    );
}

#[test]
fn a_note_written_while_the_item_is_outside_the_scope_has_its_round() {
    let mut h = H::with(vec![noted()]);
    let (_, work) = h.add_let_on(NewItem {
        writes: vec![first_write("request", None)],
        ..new_item("noted", &[], "noted")
    });
    h.reopen();
    // The writer's round ends; nothing begins while the item is outside the scope.
    assert_eq!(rounds(&h.hands_in(work, &[("text", None)])), []);
    let before = begun(h.d().work(work).expect("the work").work);
    // A person's note to the writer is answered all the same.
    let todos = h.on(work, wrote("note", Outsider::Person, None));
    assert_eq!(rounds(&todos), [(work, "write".to_string(), 1)]);
    assert_eq!(begun(h.d().work(work).expect("the work").work), before + 1);
}

/// The owner speaks to the writer's line of a work held back after its writer's round ended: the engine writes the
/// message as it does for a person's note, and a round of the writer, begun to reply, is under way.
fn spoken_to_while_held_back(h: &mut H, work: WorkNumber) {
    // The writer's round ends; nothing begins while the work is held back.
    assert_eq!(rounds(&h.hands_in(work, &[("text", None)])), []);
    let before = begun(h.d().work(work).expect("the work").work);
    let todos = h.on(
        work,
        Event::Said {
            to: To::Line("main".into()),
            words: "Look at it again.".to_string(),
        },
    );
    assert_eq!(rounds(&todos), [(work, "write".to_string(), 1)]);
    assert_eq!(begun(h.d().work(work).expect("the work").work), before + 1);
}

// A work outside the running scope answers the owner's messages to a line as it answers a note, and the round only
// replies, as under the engine's own pause. Fails where the round may change what its cell writes, or is taken before
// it replies.
#[test]
fn the_owners_messages_to_a_line_are_answered_while_the_item_is_outside_the_scope_as_a_note_is() {
    let mut h = H::with(vec![speaking(true)]);
    let (_, work) = h.add_let_on(NewItem {
        writes: vec![first_write("request", None)],
        ..new_item("spoken", &[], "spoken")
    });
    h.reopen();
    spoken_to_while_held_back(&mut h, work);
    only_replies_while_held_back(&mut h, work);
}

// A work whose item is on hold answers the owner's messages to a line as it answers a note, and the round only replies,
// as under the engine's own pause: a hold says the work is not done now. Fails where the round may change what its cell
// writes, or is taken before it replies.
#[test]
fn the_owners_messages_to_a_line_are_answered_while_the_item_is_on_hold_and_the_round_only_replies() {
    let mut h = H::with(vec![speaking(true)]);
    let (item, work) = h.add_let_on(NewItem {
        writes: vec![first_write("request", None)],
        ..new_item("spoken", &[], "spoken")
    });
    assert!(h.change(item, store::ItemChange::Hold(Some("Not yet.".to_string()))).0);
    spoken_to_while_held_back(&mut h, work);
    only_replies_while_held_back(&mut h, work);
}

/// The engine's own pause of a work, as it pauses one after a fault, for this reason.
fn the_engines_pause(why: &str) -> Event {
    Event::Paused {
        by: Pauser::Engine,
        why: Some(why.to_string()),
        waits_for: Vec::new(),
        batch: None,
    }
}

/// A work under the engine's own pause whose writer's line the owner speaks to: the engine writes the message as it
/// does for a person's note, and a round of the writer, begun under the pause to reply, is under way.
fn spoken_to_under_the_engines_own_pause(h: &mut H) -> WorkNumber {
    let (_, work) = h.add_let_on(NewItem {
        writes: vec![first_write("request", None)],
        ..new_item("spoken", &[], "spoken")
    });
    h.on(work, the_engines_pause("The engine paused the work after a fault."));
    spoken_to_while_held_back(h, work);
    work
}

/// The round under way is there to reply (decision a-held-back-work-holds-an-answer-and-answers-messages): a return
/// before the line's reply that writes what its cell writes is sent back both for the reply and for the change, and
/// one after the reply that names nothing and writes nothing is taken. The message then runs no cell while the work
/// stays held back.
fn only_replies_while_held_back(h: &mut H, work: WorkNumber) {
    let changed = engine::Handed {
        block: "text".into(),
        content: "the text, written again".to_string(),
        matters: true,
        value: None,
    };
    h.returns(work, Came::works(vec![], vec![changed]));
    let (.., given) = h.round(work);
    let unreplied = |unmet: &decide::run::Unmet| matches!(unmet, decide::run::Unmet::NotReplied { block, .. } if block.as_str() == "main_owner_messages");
    let text = decide::run::Unmet::ChangedWhileHeldBack {
        blocks: vec!["text".into()],
    };
    assert!(
        matches!(&given, work::Given::SentBack(unmet) if unmet.iter().any(unreplied) && unmet.contains(&text)),
        "{given:?}"
    );
    h.sends(work, work::talk::Who::Owner, "I will look again once the work goes on.");
    h.returns(work, Came::works(vec![], vec![]));
    let rounds_left = (h.d().pending().into_iter())
        .filter(|todo| todo.work == work && matches!(todo.effect, Effect::Round { .. }))
        .count();
    assert_eq!(
        rounds_left, 0,
        "the message ran a cell again while the work is held back"
    );
}

#[test]
fn the_owners_messages_to_a_line_are_answered_under_the_engines_own_pause_as_a_note_is() {
    let mut h = H::with(vec![speaking(true)]);
    let work = spoken_to_under_the_engines_own_pause(&mut h);
    only_replies_while_held_back(&mut h, work);
}

// The engine pauses the work again while the round is under way and the work stays paused, as a pause that gives a new
// reason does: the round still began while the pause that stands was made, so it still owes its reply, and once it has
// replied the message runs no cell again. Fails where the later pause makes the round count as begun before it.
#[test]
fn a_round_begun_under_the_pause_owes_its_reply_after_the_pause_is_made_again() {
    let mut h = H::with(vec![speaking(true)]);
    let work = spoken_to_under_the_engines_own_pause(&mut h);
    h.on(
        work,
        the_engines_pause("The engine paused the work after another fault."),
    );
    {
        let kept = h.d().work(work).expect("the work");
        let records = &kept.work.records;
        let latest = decide::pause(records).map(|p| p.at);
        assert!(
            records.paused_since() < latest,
            "the work stays paused, the later pause over the first"
        );
    }
    only_replies_while_held_back(&mut h, work);
}

// The owner's words to the writer of a version kept before the owner spoke to a line, as the engine wrote them then:
// put into its round under way where `heard`, and else written for its next round.
fn say_in_round(h: &mut H, work: WorkNumber, text: &str, heard: bool) {
    let block: decide::BlockId = "write_words".into();
    let content = format!("The owner:\n\n{text}");
    let event = match heard {
        true => Event::WroteForRound {
            run: h.round(work).0,
            block,
            content,
        },
        false => Event::Wrote {
            block,
            by: Outsider::Outside,
            content,
            matters: true,
            value: None,
        },
    };
    h.on(work, event);
}

fn outstanding_owner_messages(h: &H, work: WorkNumber) {
    let kept = h.d().work(work).expect("the moved work");
    let owner_messages = "main_owner_messages".into();
    let r = &kept.work.records;
    assert_eq!(
        r.next_number(&owner_messages),
        3,
        "one reference per unanswered owner message"
    );
    for (n, expected) in [(1, "On the abandoned run"), (2, "Still in transit")] {
        let at = r.place(&owner_messages, n).expect("the imported version");
        let text =
            engine::spoken::render(kept.flow, kept.work, &owner_messages, at, None).expect("the old words resolve");
        assert!(text.contains(expected), "{text}");
        assert!(
            !kept
                .work
                .contents
                .get(&(owner_messages.clone(), at))
                .expect("a reference")
                .contains(expected)
        );
    }
}

#[test]
fn a_reopened_work_answers_only_the_old_owner_messages_left_unanswered_even_after_two_restarts() {
    let mut h = H::with(vec![spoken_to()]);
    let (item, work) = h.add_let_on(NewItem {
        writes: vec![first_write("request", None)],
        ..new_item("spoken", &[], "spoken")
    });
    say_in_round(&mut h, work, "Already answered", true);
    h.returns(
        work,
        Came::works(vec!["write_words".into()], vec![handed("write_words", None)]),
    );
    say_in_round(&mut h, work, "On the abandoned run", true);
    say_in_round(&mut h, work, "Still in transit", false);
    h.changes(vec![(item, driver::Asked::Cancel)])
        .expect("cancel the writer");
    let todos = h.stops(work);
    h.released(todos);
    h.install(vec![speaking(true)]);
    let ended = h.d().work(work).unwrap();
    assert!(!ended.on.installed());
    assert_eq!(ended.work.records.next_number(&"main_owner_messages".into()), 1);
    let history = |h: &H| {
        driver::conversation::page(h.d().work(work).unwrap(), h.d().words(work).unwrap(), None, 10)
            .unwrap()
            .into_iter()
            .map(|e| (e.at, e.text.to_string()))
            .collect::<Vec<_>>()
    };
    let old = history(&h);
    assert_eq!(old.len(), 4);
    h.changes(vec![(item, driver::Asked::Reopen)])
        .expect("reopen on the new flow");
    for _ in 0..2 {
        h.restart();
        outstanding_owner_messages(&h, work);
        assert_eq!(history(&h), old);
        let indexed = h.d().words(work).unwrap();
        let block = "write_words".into();
        assert!(indexed.answered_words(&block, old[0].0));
        assert!(!indexed.answered_words(&block, old[2].0));
        assert!(!indexed.answered_words(&block, old[3].0));
    }
    assert_eq!(h.round(work).1, "write");
    h.sends(work, work::talk::Who::Owner, "Answered.");
    h.returns(work, Came::works(vec!["main_owner_messages".into()], vec![]));
    h.restart();
    let all = history(&h);
    assert_eq!(&all[..4], old.as_slice());
    assert_eq!(all.len(), 5);
    assert_eq!(all[4].1, "Answered.");
    for i in [0, 2, 3] {
        assert!(
            h.d()
                .words(work)
                .unwrap()
                .answered_words(&"write_words".into(), old[i].0)
        );
    }
    // The old messages begin one run of the writer however often the driver opens again. The reply's call ends that run
    // before it deals with them (decision a-held-back-work-holds-an-answer-and-answers-messages), and the run the
    // call's result begins goes on with them: each start that names them, with whether it goes on from a call.
    let kept = h.d().work(work).unwrap();
    let for_messages: Vec<(decide::RunId, bool)> = (kept.work.records.started.iter())
        .filter(|s| {
            (s.because.iter()).any(
                |why| matches!(why, decide::Cause::Changed { block, .. } if block.as_str() == "main_owner_messages"),
            )
        })
        .map(|s| {
            let goes_on = (s.because.iter()).any(|why| matches!(why, decide::Cause::Results { .. }));
            (s.run, goes_on)
        })
        .collect();
    assert_eq!(
        for_messages.iter().filter(|(_, goes_on)| !goes_on).count(),
        1,
        "{for_messages:?}"
    );
}

#[test]
fn an_unfinished_work_moves_an_owner_message_that_never_reached_the_old_round_once() {
    let mut h = H::with(vec![spoken_to()]);
    let (_, work) = h.add_let_on(NewItem {
        // The owner says at once that the merge may go, so that the work ends with it.
        writes: vec![first_write("request", None), first_write("go", Some("yes"))],
        ..new_item("spoken", &[], "spoken")
    });
    say_in_round(&mut h, work, "A late question", false);
    let run = h.round(work).0;
    h.install(vec![speaking(true)]);
    let owner_messages = "main_owner_messages".into();
    let kept = h.d().work(work).unwrap();
    assert_eq!(kept.work.records.next_number(&owner_messages), 2);
    assert_eq!(h.round(work).0, run);
    h.returns(work, Came::works(vec!["request".into()], vec![handed("text", None)]));
    h.restart();
    let kept = h.d().work(work).unwrap();
    let source = kept
        .work
        .records
        .place(&owner_messages, 1)
        .expect("the owner's late owner message");
    let next = kept.work.records.started_of(h.round(work).0).expect("the answer run");
    assert_eq!(next.basis[&owner_messages], Some(source));
    assert_eq!(kept.work.records.next_number(&owner_messages), 2);
    h.sends(work, work::talk::Who::Owner, "Answered.");
    h.returns(work, Came::works(vec![owner_messages], vec![]));
    h.restart();
    assert_eq!(h.round(work).1, "merge");
    let page = driver::conversation::page(h.d().work(work).unwrap(), h.d().words(work).unwrap(), None, 10).unwrap();
    assert_eq!(page.len(), 2);
    assert_eq!(page[0].text, "A late question");
    assert_eq!(page[1].text, "Answered.");
}

#[test]
fn a_release_survives_restart_and_cannot_release_the_next_exchange_on_the_same_line() {
    let mut h = H::with(vec![speaking(true)]);
    // The architect's messages are of a kind other tests check after each; the stop, the releases and the restarts
    // after them are checked here after each, and the harness checks all the store holds as the test ends.
    h.checking = false;
    let (_, work) = h.add_let_on(NewItem {
        // The owner says at once that the merge may go, so that the work ends with it.
        writes: vec![first_write("request", None), first_write("go", Some("yes"))],
        ..new_item("spoken", &[], "spoken")
    });
    for n in 1..=13 {
        h.on(
            work,
            Event::Talked {
                who: work::talk::Who::Architect,
                to: work::talk::Who::Line("main".into()),
                after: 0,
                text: format!("Check {n}."),
            },
        );
    }
    h.returns(work, Came::works(vec!["request".into()], vec![handed("text", None)]));
    h.checking = true;
    // The stop is the same once the driver opens again; that is shown of the first stop alone.
    let take_two = |h: &mut H, restart: bool| {
        for _ in 0..2 {
            assert_eq!(h.round(work).1, "write");
            h.returns(work, Came::works(vec!["main_agent_messages".into()], vec![]));
        }
        let decision = h.decision(work);
        assert!(
            matches!(decision, Decision::Wait { .. }),
            "expected a stopped exchange, got {decision:?}"
        );
        assert!(driver::owner::limit_ends(h.d().work(work).unwrap().work, &decision).is_empty());
        if restart {
            h.restart();
            assert_eq!(decision, h.decision(work));
        }
        let Decision::Wait { on, .. } = decision else {
            unreachable!()
        };
        let [Waited::Exchange { runs: 2, wait }] = on.as_slice() else {
            panic!("one exchange stopped, got {on:?}")
        };
        assert_eq!(wait.pair.sender, "architect");
        assert_eq!(wait.pair.recipient, "main");
        wait.clone()
    };
    let first = take_two(&mut h, true);
    let release = |wait| Event::ReleaseExchange { wait };
    let refused = |h: &mut H, event, by| {
        let now = h.now();
        let acted = work::Acted::by(by);
        let before = h.decision(work);
        h.dm()
            .happened_by(now, work, Some(&acted), event)
            .expect_err("this release must not work");
        assert_eq!(before, h.decision(work));
    };
    // That a session other than the overseer's is refused is the route's test of the same check
    // (`routes::actors::an_exchange_release_checks_the_actor_and_the_exact_pending_input`).
    refused(&mut h, Event::LetGo { cell: "write".into() }, work::Actor::Owner);
    let mut wrong = first.clone();
    wrong.pair.sender = "another".into();
    refused(&mut h, release(wrong), work::Actor::Owner);
    h.on_by(work, release(first.clone()), &work::Actor::Owner);
    h.restart();
    let second = take_two(&mut h, false);
    assert!(second.version > first.version);
    refused(&mut h, release(first), work::Actor::Owner);
    h.on_by(work, release(second), &work::Actor::Session("overseer".into()));
    h.returns(work, Came::works(vec!["main_agent_messages".into()], vec![]));
    let kept = h.d().work(work).unwrap();
    assert_eq!(kept.work.records.exchange_releases.len(), 2);
    assert!(kept.work.records.let_go.is_empty());
    assert_eq!(h.round(work).1, "merge");
}
