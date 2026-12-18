//! Opening the driver on works going on: it pauses each work that is going on, in one batch, before it looks at any
//! work, and keeps that it did, so that after a stop nothing begins a round the owner has not let on since they could
//! see how things stand (principle no-unseen-spending-loop). What was to be done is given all the same, a round under
//! way at the stop among it; each pause holds back exactly what the owner's pause of a work holds back, a run that
//! answers a note having its rounds; the owner lets them on with Start all, or one by one as they let on their own.
//! With no work going on, or every one under a pause already, the driver pauses nothing. A pause of everything that
//! the installation kept before the batches, standing as it opens, is turned into such a batch.

use decide::Holder;
use driver::{NewItem, PausedTogether, Span};
use engine::Work;
use engine::spoken::To;

use super::*;

/// A writer that reads a request and a note to it, both of which people write, and the merge.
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
        ("blocks/merged.toml", "shown = true\n"),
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
        watches = ["text"]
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
        ("blocks/merged.toml", "shown = true\n"),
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
        watches = ["text"]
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

/// What the driver's pause of the works going on as it opened is, made at the harness's clock: this many works paused by
/// the engine, in one batch.
fn the_starts(h: &H, works: usize) -> PausedTogether {
    PausedTogether {
        by_owner: 0,
        by_engine: works,
        owner_since: None,
        engine_since: Some(Time(h.clock)),
    }
}

/// How many rounds the work has begun.
fn begun(work: &Work) -> usize {
    work.records.rounds.len()
}

#[test]
fn opened_on_works_going_on_it_pauses_each_in_one_batch_and_begins_nothing_until_the_owner_lets_them_on() {
    let mut h = H::new();
    // A work with a round under way; one waiting for a tool's result; one never let on.
    let (_, under_way) = h.add_let_on(new_item("under way", &[], "judged"));
    let (_, at_call) = h.add_let_on(new_item("at a call", &[], "judged"));
    h.returns(at_call, Came::asks(vec![tool("search")]));
    let (_, never) = h.add(new_item("never let on", &[], "plain"));
    let never_paused = pause_of(&h, never);
    let pending = h.d().pending();

    let todos = h.reopen();
    assert_eq!(todos, pending, "opening gives what was to be done, and nothing more");
    assert_eq!(h.d().paused_together(), the_starts(&h, 2));
    assert!(h.ops().contains(&Op::PauseBatch));
    assert_eq!(pause_of(&h, under_way), Some((Pauser::Engine, Some(1))));
    assert_eq!(
        pause_of(&h, at_call),
        Some((Pauser::Engine, Some(1))),
        "in the same batch"
    );
    assert_eq!(
        pause_of(&h, never),
        never_paused,
        "the work never let on is paused already, and left as it is"
    );
    assert_eq!(h.d().held(never), None, "never started, it would begin no round");

    // The round under way ends and the call has its result: neither work begins its next round.
    assert_eq!(rounds(&h.hands_in(under_way, &[("text", None)])), []);
    assert_eq!(h.d().held(under_way), Some(Holder::Pause));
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
    assert_eq!(h.d().held(at_call), Some(Holder::Pause));

    // The owner lets them on with Start all: the works let on go on, and the one never let on does not.
    let todos = h.start_all();
    assert_eq!(
        rounds(&todos),
        [(under_way, "judge".to_string(), 1), (at_call, "write".to_string(), 1)]
    );
    assert_eq!(h.d().paused_together(), PausedTogether::default());
    // Never started by the owner, it has nothing new to run its first cell.
    assert!(
        matches!(h.decision(never), Decision::Stalled { .. }),
        "{:?}",
        h.decision(never)
    );
}

#[test]
fn opened_with_no_work_going_on_it_pauses_nothing() {
    let mut h = H::new();
    assert_eq!(h.reopen(), []);
    assert_eq!(h.d().paused_together(), PausedTogether::default(), "on an empty store");
    // A work never let on, one the owner paused with its round under way, and one merged.
    h.add(new_item("never let on", &[], "plain"));
    let (_, paused) = h.add_let_on(new_item("paused", &[], "plain"));
    h.on(
        paused,
        Event::Paused {
            by: Pauser::Person,
            why: None,
            waits_for: Vec::new(),
            batch: None,
            waits_on_owner: false,
        },
    );
    let (_, merged) = h.add_let_on(new_item("merged", &[], "plain"));
    h.through(merged);
    let pending = h.d().pending();
    assert_eq!(h.reopen(), pending);
    assert_eq!(
        h.d().paused_together(),
        PausedTogether::default(),
        "with no work going on"
    );
    assert!(!h.ops().contains(&Op::PauseBatch), "no batch is written for no work");
    assert_eq!(
        pause_of(&h, paused),
        Some((Pauser::Person, None)),
        "the owner's pause is as it was"
    );
}

#[test]
fn opened_again_with_every_work_paused_it_keeps_the_first_batch_and_writes_nothing() {
    let mut h = H::new();
    h.add_let_on(new_item("going", &[], "plain"));
    h.reopen();
    let first = h.d().paused_together();
    assert_eq!(first, the_starts(&h, 1));
    h.now();
    h.reopen();
    assert_eq!(h.d().paused_together(), first);
    assert!(!h.ops().contains(&Op::PauseBatch));
}

#[test]
fn pause_all_over_the_works_the_driver_paused_as_it_opened_leaves_them_the_drivers() {
    let mut h = H::new();
    let (_, work) = h.add_let_on(new_item("going", &[], "plain"));
    h.reopen();
    let first = h.d().paused_together();
    // The calls the store is asked are counted from the press.
    let plan = h.plan();
    h.arm(plan);
    assert_eq!(h.pause_all(), []);
    assert_eq!(
        h.d().paused_together(),
        first,
        "the work is paused already, so the press writes nothing"
    );
    assert!(!h.ops().contains(&Op::PauseBatch));
    // Opened again, the pause is the driver's still.
    h.reopen();
    assert_eq!(h.d().paused_together(), first);
    h.hands_in(work, &[("text", None)]);
    assert_eq!(h.start_all().len(), 1, "the merge is carried out once they are let on");
}

#[test]
fn every_stretch_a_standing_pause_of_everything_held_is_kept_by_whom_and_read_back_whole_as_the_driver_opens_again() {
    let mut h = H::new();
    let (_, work) = h.add_let_on(new_item("going", &[], "plain"));
    // An installation older than the batches kept a pause of everything, set by the owner, which stands as the engine
    // starts again.
    let set = h.now();
    h.keep_retired_pause(true, Pauser::Person, set.0);
    h.now();
    h.reopen();
    let opened = Time(h.clock);
    // The standing pause is a batch of the owner's now, and the work holds it as its own.
    assert_eq!(
        h.d().paused_together(),
        PausedTogether {
            by_owner: 1,
            by_engine: 0,
            owner_since: Some(set),
            engine_since: None
        }
    );
    assert_eq!(pause_of(&h, work), Some((Pauser::Person, Some(1))));
    let d = h.d();
    assert_eq!(
        d.installation_waits(&d.at_once()),
        [],
        "the owner's own pause is no wait of the engine's"
    );
    let spans = vec![Span {
        from: set,
        until: Some(opened),
    }];
    assert_eq!(h.d().retired_spans(), spans.as_slice());
    // The pause is off for good: opened again, the stretch is read back from the store as it was, and no other begins.
    h.now();
    h.reopen();
    assert_eq!(h.d().retired_spans(), spans.as_slice());
    assert_eq!(h.d().paused_together().by_owner, 1);
}

#[test]
fn a_pause_of_everything_the_owner_lifted_before_is_a_stretch_and_the_one_that_stands_is_the_batch() {
    let mut h = H::new();
    let (_, work) = h.add_let_on(new_item("going", &[], "plain"));
    // Set by the owner and lifted, then set by the engine as it started, which stands as the engine starts again.
    let (first, lifted, second) = (Time(h.clock + 1000), Time(h.clock + 2000), Time(h.clock + 3000));
    h.keep_retired_pause(true, Pauser::Person, first.0);
    h.keep_retired_pause(false, Pauser::Person, lifted.0);
    h.keep_retired_pause(true, Pauser::Engine, second.0);
    h.clock += 4000;
    h.reopen();
    let opened = Time(h.clock);
    assert_eq!(pause_of(&h, work), Some((Pauser::Engine, Some(1))));
    assert_eq!(
        h.d().paused_together(),
        PausedTogether {
            by_owner: 0,
            by_engine: 1,
            owner_since: None,
            engine_since: Some(second)
        }
    );
    let d = h.d();
    let waits = d.installation_waits(&d.at_once());
    assert_eq!(
        waits.len(),
        1,
        "the engine's pause that stood is its one wait: {waits:?}"
    );
    assert_eq!(waits[0].since, second);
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
fn a_standing_pause_of_everything_with_no_work_going_on_is_turned_off_and_writes_no_batch() {
    let mut h = H::new();
    let (_, merged) = h.add_let_on(new_item("merged", &[], "plain"));
    h.through(merged);
    let set = h.now();
    h.keep_retired_pause(true, Pauser::Person, set.0);
    h.now();
    h.reopen();
    assert!(!h.ops().contains(&Op::PauseBatch));
    assert_eq!(h.d().paused_together(), PausedTogether::default());
    assert_eq!(
        h.d().retired_spans(),
        [Span {
            from: set,
            until: Some(Time(h.clock))
        }]
    );
}

#[test]
fn a_note_written_while_the_drivers_own_pause_holds_has_its_round() {
    let mut h = H::with(vec![noted()]);
    let (_, work) = h.add_let_on(NewItem {
        writes: vec![first_write("request", None)],
        ..new_item("noted", &[], "noted")
    });
    h.reopen();
    assert_eq!(h.d().paused_together(), the_starts(&h, 1));
    // The writer's round ends; the merge waits for the pause to be lifted.
    assert_eq!(rounds(&h.hands_in(work, &[("text", None)])), []);
    let before = begun(h.d().work(work).expect("the work").work);
    // A person's note to the writer is answered under the pause.
    let todos = h.on(work, wrote("note", Outsider::Person, None));
    assert_eq!(rounds(&todos), [(work, "write".to_string(), 1)]);
    assert_eq!(begun(h.d().work(work).expect("the work").work), before + 1);
}

/// A work under the driver's own pause whose writer's line the owner speaks to: the engine writes the message as it
/// does for a person's note, and a round of the writer, begun under the pause to reply, is under way.
fn spoken_to_under_the_drivers_own_pause(h: &mut H) -> WorkNumber {
    let (_, work) = h.add_let_on(NewItem {
        writes: vec![first_write("request", None)],
        ..new_item("spoken", &[], "spoken")
    });
    h.reopen();
    assert_eq!(h.d().paused_together(), the_starts(h, 1));
    // The writer's round ends; the merge waits for the pause to be lifted.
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
    work
}

/// The round under way is there to reply (decision a-paused-work-holds-an-answer-and-answers-messages): a return before
/// the line's reply is sent back for it though it names nothing, and one after it that names nothing is taken. The
/// message then runs no cell while the pause stands.
fn replies_under_the_pause(h: &mut H, work: WorkNumber) {
    h.returns(work, Came::works(vec![], vec![]));
    let (.., given) = h.round(work);
    let unreplied = |unmet: &decide::run::Unmet| matches!(unmet, decide::run::Unmet::NotReplied { block, .. } if block.as_str() == "main_owner_messages");
    assert!(
        matches!(&given, work::Given::SentBack(unmet) if unmet.iter().any(unreplied)),
        "{given:?}"
    );
    h.sends(work, work::talk::Who::Owner, "I will look again once the work goes on.");
    h.returns(work, Came::works(vec![], vec![]));
    let rounds_left = (h.d().pending().into_iter())
        .filter(|todo| todo.work == work && matches!(todo.effect, Effect::Round { .. }))
        .count();
    assert_eq!(rounds_left, 0, "the message ran a cell again under the pause");
}

#[test]
fn the_owners_messages_to_a_line_are_answered_under_the_drivers_own_pause_as_a_note_is() {
    let mut h = H::with(vec![speaking(true)]);
    let work = spoken_to_under_the_drivers_own_pause(&mut h);
    replies_under_the_pause(&mut h, work);
}

// A person pauses the work again while the round is under way and the work stays paused, as a pause that gives a new
// reason does: the round still began while the pause that stands was made, so it still owes its reply, and once it has
// replied the message runs no cell again. Fails where the later pause makes the round count as begun before it.
#[test]
fn a_round_begun_under_the_pause_owes_its_reply_after_the_pause_is_made_again() {
    let mut h = H::with(vec![speaking(true)]);
    let work = spoken_to_under_the_drivers_own_pause(&mut h);
    h.on(
        work,
        Event::Paused {
            by: decide::Pauser::Person,
            why: Some("Waiting for the owner's look.".to_string()),
            waits_for: Vec::new(),
            batch: None,
            waits_on_owner: false,
        },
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
    replies_under_the_pause(&mut h, work);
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
    // before it deals with them (decision a-paused-work-holds-an-answer-and-answers-messages), and the run the call's
    // result begins goes on with them: each start that names them, with whether it goes on from a call.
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
        writes: vec![first_write("request", None)],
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
        writes: vec![first_write("request", None)],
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
