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
    let flow = r#"
        name = "spoken"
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
        ("blocks/text.toml", ""),
        ("blocks/merged.toml", "shown = true\n"),
        (
            "../data/of_a_cell/questions.toml",
            include_str!("../../../../../flow/data/of_a_cell/questions.toml"),
        ),
        (
            "../data/of_a_cell/words.toml",
            include_str!("../../../../../flow/data/of_a_cell/words.toml"),
        ),
    ];
    let write = r#"
        title = "Write"
        kind = "agent"
        effort = "high"
        line = "main"
        task = "Write the text the request asks for."
        watches = ["request", "write_questions", "write_words"]
        outputs = ["text", "write_questions", "write_words"]

        [kinds]
        request = "last_and_latest"
        write_questions = "all"
        write_words = "all"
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

#[test]
fn the_owners_words_to_a_cell_are_answered_under_the_drivers_own_pause_as_a_note_is() {
    let mut h = H::with(vec![spoken_to()]);
    let (_, work) = h.add_let_on(NewItem {
        writes: vec![first_write("request", None)],
        ..new_item("spoken", &[], "spoken")
    });
    h.reopen();
    assert_eq!(h.d().paused_together(), the_starts(&h, 1));
    // The writer's round ends; the merge waits for the pause to be lifted.
    assert_eq!(rounds(&h.hands_in(work, &[("text", None)])), []);
    let before = begun(h.d().work(work).expect("the work").work);
    // The owner speaks to the writer: the engine writes the words as it does for a person, and they are answered under
    // the pause.
    let todos = h.on(
        work,
        Event::Said {
            to: To::Cell("write".into()),
            words: "Look at it again.".to_string(),
        },
    );
    assert_eq!(rounds(&todos), [(work, "write".to_string(), 1)]);
    assert_eq!(begun(h.d().work(work).expect("the work").work), before + 1);
}
