//! What is said to a line (design document `data-and-context`, 35, 45): the owner speaks to a line, or to a cell, whose
//! line takes it; the message is the next version of the line's owner messages, given with the header that says what to
//! do with it, and put into the line's round under way. Of a cell after the line's, a round under way is told to hand in
//! what it has; another agent's message to the line is put in alike, and tells no other round anything.

use engine::spoken::{NoOne, To};

use super::questions::{asked, researching};
use super::*;

impl W {
    /// The owner says these words.
    fn says(&mut self, to: To, words: &str) -> Vec<Effect> {
        self.on(Event::Said {
            to,
            words: words.to_string(),
        })
    }
}

/// The versions of the block, each with who wrote it, whether it changes the meaning, and its content.
fn versions(w: &W, block: &str) -> Vec<(Outsider, bool, String)> {
    (w.work.records.written.iter())
        .filter(|v| v.block.as_str() == block)
        .map(|v| {
            (
                v.by,
                v.matters,
                w.work.contents[&(BlockId::from(block), v.at)]
                    .read()
                    .expect("the text is held")
                    .to_string(),
            )
        })
        .collect()
}

/// The one thing told to a round, of these effects.
fn told(effects: &[Effect]) -> (RunId, &engine::spoken::Telling) {
    let [Effect::Tell { run, telling }] = effects else {
        panic!("one round is told: {effects:?}");
    };
    (*run, telling)
}

// A message said to a cell is the owner's message to its line: the line's round under way, the implementation's, is
// given it whole, the header that says what to do with it under its title, and is not told to hand in what it has.
// Fails where the message is written to a block of the cell's own, where the round is hurried, or where the text given
// is other than the title, the header and the body.
#[test]
fn a_message_said_to_a_cell_is_its_lines_and_is_put_into_the_lines_round_under_way() {
    let (mut w, run) = researching();
    let effects = w.returns(run, Came::hands_in(vec![handed("plan", None)]));
    let (implementing, cell, ..) = round(&effects);
    assert_eq!(cell, "implement");
    let effects = w.says(To::Cell("research".into()), "Keep it short.");
    let (to, telling) = told(&effects);
    assert_eq!(to, implementing);
    assert!(!telling.hurry);
    assert_eq!((telling.block.as_str(), telling.number), ("main_owner_messages", 1));
    assert_eq!(
        telling.entry,
        "Message 1, from owner to main. Reply now with `conversation`. If it asks for work, do it, then \
         report the result.\n\nKeep it short."
    );
    let heard = telling.versions.clone();
    assert_eq!(w.work.records.hurried.len(), 0);
    assert_eq!(
        versions(&w, "main_owner_messages"),
        [(Outsider::Outside, true, "message/1".to_string())]
    );
    // Its carrier gave it the text: the version is put into the run, and the return that deals with it consumes it.
    w.on(Event::SaidToRound {
        run: implementing,
        versions: heard,
    });
    assert_eq!(w.work.records.put_in.len(), 1);
    let effects = w.returns(
        implementing,
        Came::works(
            vec!["plan".into(), "main_owner_messages".into()],
            vec![handed("code", None)],
        ),
    );
    assert_eq!(round(&effects).1, "merge");
}

#[test]
fn a_message_said_to_a_line_reaches_the_cell_it_has_reached() {
    let (mut w, run) = researching();
    let implementing = round(&w.returns(run, Came::hands_in(vec![handed("plan", None)]))).0;
    assert_eq!(
        engine::spoken::receiver(&w.flow, &w.work, &To::Line("main".into())),
        Ok("implement".into()),
        "the line stands at the implementation"
    );
    let effects = w.says(To::Line("main".into()), "Use one table.");
    assert_eq!(told(&effects).0, implementing);
    assert_eq!(versions(&w, "main_owner_messages").len(), 1);
}

#[test]
fn a_line_refuses_words_while_the_round_that_ends_the_work_is_under_way() {
    let (mut w, research) = researching();
    let implement = round(&w.returns(research, hands_in(&[("plan", None)]))).0;
    let (merge, cell, ..) = round(&w.returns(implement, hands_in(&[("code", None)])));
    assert_eq!(cell, "merge");
    w.on(Event::MergeSent {
        pull: 1,
        checked: "c0ffee".into(),
    });

    let before = w.work.clone();
    let now = w.tick();
    let said = Event::Said {
        to: To::Line("main".into()),
        words: "Please check the result.".into(),
    };
    match handle(&w.flow, &mut w.work, now.into(), said) {
        Ok(effects) => {
            let landed = w.on(Event::MergeSettled {
                pull: 1,
                checked: "c0ffee".into(),
                landed: true,
            });
            let ended = w.returns(merge, hands_in(&[("merged", None)]));
            panic!("accepted words during merge: {effects:?}, landed: {landed:?}, after merge: {ended:?}");
        }
        Err(Refused::NoOneSpokenTo(_)) => assert_eq!(w.work, before),
        Err(other) => panic!("expected a refusal naming why the line cannot receive words: {other:?}"),
    }
}

// The round can still push before the request is recorded. After a failed round the request itself can still
// land, even with no round running. A definite refusal removes that obstacle.
#[test]
fn a_line_closes_before_the_push_and_reopens_only_after_a_definite_refusal() {
    let (mut w, research) = researching();
    let implement = round(&w.returns(research, hands_in(&[("plan", None)]))).0;
    let line = To::Line("main".into());
    let cell = To::Cell("implement".into());
    assert_eq!(
        engine::spoken::receiver(&w.flow, &w.work, &line),
        Ok("implement".into())
    );
    let merge = round(&w.returns(implement, hands_in(&[("code", None)]))).0;
    let closed = |w: &mut W| {
        for to in [&line, &cell] {
            let why = engine::spoken::receiver(&w.flow, &w.work, to).expect_err("the line is closing");
            assert_eq!(
                w.refused(Event::Said {
                    to: to.clone(),
                    words: "Please check the result.".into(),
                }),
                Refused::NoOneSpokenTo(why)
            );
        }
    };
    closed(&mut w);
    w.on(Event::MergeSent {
        pull: 1,
        checked: "c0ffee".into(),
    });
    w.on(Event::Failed {
        run: merge,
        why: "The host did not answer.".into(),
        failure: decide::run::Failure::Other,
        resets: None,
        hindrance: None,
        spent: spent(1),
        stopped_after_ms: None,
    });
    assert!(w.work.run_under_way(&"merge".into()).is_none());
    closed(&mut w);
    w.on(Event::MergeSettled {
        pull: 1,
        checked: "c0ffee".into(),
        landed: false,
    });
    assert_eq!(
        engine::spoken::receiver(&w.flow, &w.work, &line),
        Ok("implement".into())
    );
    w.says(line, "Please check the result.");
    assert_eq!(versions(&w, "main_owner_messages").len(), 1);
}

#[test]
fn a_stopping_work_refuses_line_messages_but_still_takes_an_owner_message_for_the_architect() {
    let (mut w, _) = researching();
    w.on(Event::Cancelled { why: None });
    assert!(decide::stopping(&w.work.records).is_some());
    assert!(matches!(
        w.refused(Event::Said {
            to: To::Line("main".into()),
            words: "Please check the result.".into(),
        }),
        Refused::NoOneSpokenTo(_)
    ));
    w.on(Event::Talked {
        to: work::talk::Who::Architect,
        who: work::talk::Who::Owner,
        after: 0,
        text: "What remains to do?".into(),
    });
    assert_eq!(w.work.talked.len(), 1);
}

// While the work is paused the owner's message is still put into the line's round under way. A round whose run began
// before the pause is given the header of a work going on, so that it finishes the work it began; a round whose run
// began during the pause is given the header that says the work is held back (decision
// a-held-back-work-holds-an-answer-and-answers-messages). Fails where a pause holds the owner's message back, where the
// header follows whether the work is paused now rather than when the run began, or where the text given is other than
// the title, the header and the body.
#[test]
fn a_message_said_to_a_paused_works_line_is_put_into_its_round_with_the_header_of_when_the_run_began() {
    let (mut w, run) = researching();
    w.on(Event::Paused {
        by: Pauser::Engine,
        why: None,
        waits_for: Vec::new(),
        batch: None,
    });
    let effects = w.says(To::Line("main".into()), "Mind the cost.");
    let (to, telling) = told(&effects);
    assert_eq!(to, run);
    let at = w.last_written();
    assert_eq!(telling.versions, [(BlockId::from("main_owner_messages"), at)]);
    assert_eq!(
        telling.entry,
        "Message 1, from owner to main. Reply now with `conversation`. If it asks for work, do it, then \
         report the result.\n\nMind the cost."
    );
    let heard = telling.versions.clone();
    w.on(Event::SaidToRound { run, versions: heard });
    // The round finishes its work and leaves the message to the next: the run begun during the pause replies to it.
    let effects = w.returns(run, Came::works(vec!["request".into()], vec![handed("plan", None)]));
    let (replying, cell, ..) = round(&effects);
    assert_eq!(cell, "research");
    assert_ne!(replying, run);
    let effects = w.says(To::Line("main".into()), "Mind the tests.");
    let (to, telling) = told(&effects);
    assert_eq!(to, replying);
    assert_eq!(
        telling.entry,
        "Message 2, from owner to main. Reply now with `conversation`. The work is held back: change \
         nothing.\n\nMind the tests."
    );
}

#[test]
fn a_message_goes_to_no_cell_whose_line_takes_none_nor_to_one_the_flow_does_not_have() {
    let (mut w, _) = researching();
    assert_eq!(
        w.refused(Event::Said {
            to: To::Cell("merge".into()),
            words: "Wait.".to_string()
        }),
        Refused::NoOneSpokenTo(NoOne::NotSpokenTo("merge".into()))
    );
    assert_eq!(
        w.refused(Event::Said {
            to: To::Cell("nowhere".into()),
            words: "Wait.".to_string()
        }),
        Refused::NoOneSpokenTo(NoOne::NoSuchCell("nowhere".into()))
    );
    assert_eq!(
        w.refused(Event::Said {
            to: To::Line("nowhere".to_string()),
            words: "Wait.".to_string()
        }),
        Refused::NoOneSpokenTo(NoOne::NoSuchLine("nowhere".to_string()))
    );
}

// The reply to the owner's message in a paused work calls tools, and goes on with their results to its end; nothing
// else begins until the work is let on. Fails where the pause holds back a call of that run or the round after it.
#[test]
fn a_run_for_the_owners_message_has_its_calls_and_finishes_while_the_work_stays_paused() {
    let (mut w, run) = researching();
    let mut came = Came::hands_in(vec![handed("plan", None)]);
    came.said.questions = vec![asked("which", true)];
    assert_eq!(w.returns(run, came), []);
    w.on(Event::Paused {
        by: Pauser::Engine,
        why: None,
        waits_for: Vec::new(),
        batch: None,
    });
    let (replying, cell, ..) = round(&w.says(To::Line("main".into()), "What is the state?"));
    let calls = calls_of(&w.returns(replying, Came::asks(vec![tool("a")])));
    let effects = w.done(calls[0].0);
    let (next, next_cell, number, given) = round(&effects);
    assert_eq!((next_cell, number), (cell, 1));
    assert_eq!(given, Given::Results(vec![calls[0].0]));
    assert_eq!(
        w.returns(next, Came::works(vec!["main_owner_messages".into()], Vec::new())),
        []
    );
    assert!(w.work.records.finished.iter().any(|finished| finished.run == next));
    assert!(decide::paused(&w.work.records));
}

#[test]
fn a_message_to_a_line_whose_cell_waits_for_its_question_enters_it() {
    let (mut w, run) = researching();
    let mut came = Came::hands_in(vec![handed("plan", None)]);
    came.said.questions = vec![asked("which", true)];
    assert_eq!(w.returns(run, came), []);
    let effects = w.says(To::Line("main".into()), "Take your time.");
    let (run, cell, ..) = round(&effects);
    assert_eq!(cell, "research");
    let (because, _) = start_of(&w, run);
    assert_eq!(because, vec![changed("main_owner_messages", None, false)]);
}

/// A writer on the line `main`, spoken to by the owner's messages and other agents' to its line, and a check on the line
/// `other` that reads what it wrote; the merge after them.
fn two_lines() -> Compiled {
    let flow = "name = \"two\"\norder = [\"write\", \"check\", \"merge\"]\n\
                [limits]\nruns = 3\nreturns = 2\ncalls = 3\nleaves = 3\n";
    let write = "title = \"Write\"\nkind = \"agent\"\nline = \"main\"\ntask = \"Write.\"\n\
                 watches = [\"request\", \"main_owner_messages\", \"main_agent_messages\"]\noutputs = [\"text\"]\n\
                 [kinds]\nrequest = \"latest\"\nmain_owner_messages = { new_entries = 3 }\n\
                 main_agent_messages = { new_entries = 3 }\n";
    let check = "title = \"Check\"\nkind = \"agent\"\nline = \"other\"\ntask = \"Check.\"\n\
                 watches = [\"text\"]\noutputs = [\"checked\"]\n[kinds]\ntext = \"latest\"\n";
    let merge = "title = \"Merge\"\nkind = \"engine\"\nact = \"merge\"\nwatches = [\"checked\"]\n";
    let files = [
        ("lines/main.toml", ""),
        ("lines/other.toml", ""),
        ("blocks/request.toml", "from = \"owner\"\n"),
        ("blocks/text.toml", ""),
        ("blocks/checked.toml", "shown = true\n"),
        (
            "../data/of_a_line/owner_messages.toml",
            include_str!("../../../../../flow/data/of_a_line/owner_messages.toml"),
        ),
        (
            "../data/of_a_line/agent_messages.toml",
            include_str!("../../../../../flow/data/of_a_line/agent_messages.toml"),
        ),
        ("../agents/acts/merge.toml", "ends_work = true\n"),
    ];
    let source = Source {
        flow: flow.to_string(),
        cells: test_support::texts(&[("write", write), ("check", check), ("merge", merge)]),
        files: test_support::texts(&files),
    };
    compile(&source, &has(&["conversation"]))
        .unwrap_or_else(|faults| panic!("the flow does not compile: {}", test_support::short(&faults)))
}

/// The work of [`two_lines`], begun, with the writer's round under way.
fn writing() -> (W, RunId) {
    let mut w = W {
        flow: two_lines(),
        work: Work::default(),
        clock: START,
    };
    let (effects, _) = w.person_writes("request");
    let (run, cell, ..) = round(&effects);
    assert_eq!(cell, "write");
    (w, run)
}

/// A message of the line `other` to the line `main`.
fn from_other(text: &str) -> Event {
    Event::Talked {
        who: work::talk::Who::Line("other".into()),
        to: work::talk::Who::Line("main".into()),
        after: 0,
        text: text.to_string(),
    }
}

// Design document `data-and-context`, 45: another agent's message to a line is put into the line's round under way, with
// the header of an agent's message, as soon as the round uses a tool. Fails where agent messages reach only the line's
// next round, or are given another text.
#[test]
fn an_agent_message_to_a_line_is_put_into_its_round_under_way() {
    let (mut w, run) = writing();
    let effects = w.on(from_other("Name the table."));
    let (to, telling) = told(&effects);
    assert_eq!(to, run);
    assert!(!telling.hurry);
    assert_eq!(telling.block.as_str(), "main_agent_messages");
    assert_eq!(
        telling.entry,
        "Message 1, from other to main. Act on it. Reply only if it asks for an answer, or you object \
         or cannot.\n\nName the table."
    );
}

// An agent's message waits while the work is paused: it is put into no round under way, and is given at the line's next
// round once the work is let on. Fails where the pause does not hold it back.
#[test]
fn an_agent_message_is_put_into_no_round_while_the_work_is_paused() {
    let (mut w, _) = writing();
    w.on(Event::Paused {
        by: Pauser::Engine,
        why: None,
        waits_for: Vec::new(),
        batch: None,
    });
    assert_eq!(w.on(from_other("Name the table.")), []);
    assert_eq!(versions(&w, "main_agent_messages").len(), 1);
}

// Design document `data-and-context`, 45: the owner's message to a line tells a round under way of a cell after the
// line's to hand in what it has; another agent's message tells it nothing. Fails where an agent's message hurries a
// round, or where the owner's no longer does.
#[test]
fn only_the_owners_message_to_a_line_tells_a_later_cells_round_to_hand_in_what_it_has() {
    let (mut w, run) = writing();
    let checking = round(&w.returns(run, Came::hands_in(vec![handed("text", None)]))).0;
    assert_eq!(w.on(from_other("Name the table.")), []);
    let effects = w.says(To::Line("main".into()), "Shorter, please.");
    let (to, telling) = told(&effects);
    assert_eq!(to, checking);
    assert!(telling.hurry);
    assert_eq!(telling.block.as_str(), "main_owner_messages");
}

/// [`two_lines`] with the checker and the merge held until the owner writes `go`, so that nothing runs after the writer
/// and the work waits where the writer's exchange with the line `other` stops it.
fn held_after_writing() -> Compiled {
    let flow = "name = \"held\"\norder = [\"write\", \"check\", \"merge\"]\n\
                [limits]\nruns = 3\nreturns = 2\ncalls = 3\nleaves = 3\n";
    let write = "title = \"Write\"\nkind = \"agent\"\nline = \"main\"\ntask = \"Write.\"\n\
                 watches = [\"request\", \"main_owner_messages\", \"main_agent_messages\"]\noutputs = [\"text\"]\n\
                 [kinds]\nrequest = \"latest\"\nmain_owner_messages = { new_entries = 3 }\n\
                 main_agent_messages = { new_entries = 3 }\n";
    let check = "title = \"Check\"\nkind = \"agent\"\nline = \"other\"\ntask = \"Check.\"\n\
                 requires = { go = \"yes\" }\nwatches = [\"text\"]\noutputs = [\"checked\"]\n[kinds]\ntext = \"latest\"\n";
    let merge = "title = \"Merge\"\nkind = \"engine\"\nact = \"merge\"\nwatches = [\"checked\"]\n";
    let files = [
        ("lines/main.toml", ""),
        ("lines/other.toml", ""),
        ("blocks/request.toml", "from = \"owner\"\n"),
        ("blocks/go.toml", "values = [\"yes\", \"no\"]\nfrom = \"owner\"\n"),
        ("blocks/text.toml", ""),
        ("blocks/checked.toml", "shown = true\n"),
        (
            "../data/of_a_line/owner_messages.toml",
            include_str!("../../../../../flow/data/of_a_line/owner_messages.toml"),
        ),
        (
            "../data/of_a_line/agent_messages.toml",
            include_str!("../../../../../flow/data/of_a_line/agent_messages.toml"),
        ),
        ("../agents/acts/merge.toml", "ends_work = true\n"),
    ];
    let source = Source {
        flow: flow.to_string(),
        cells: test_support::texts(&[("write", write), ("check", check), ("merge", merge)]),
        files: test_support::texts(&files),
    };
    compile(&source, &has(&["conversation"]))
        .unwrap_or_else(|faults| panic!("the flow does not compile: {}", test_support::short(&faults)))
}

/// The round of the writer the effects begin, where they begin one.
fn writer_begun(effects: &[Effect]) -> Option<RunId> {
    effects.iter().find_map(|e| match e {
        Effect::Round { run, cell, .. } if cell.as_str() == "write" => Some(*run),
        _ => None,
    })
}

/// The line `other` sends this to `main` while the writer's round of this run is under way, and the round is told it.
fn put_into(w: &mut W, run: RunId, text: &str) {
    let effects = w.on(from_other(text));
    let (to, telling) = told(&effects);
    assert_eq!(to, run, "{text}");
    let versions = telling.versions.clone();
    w.on(Event::SaidToRound { run, versions });
}

// The words of `dealt_with` (flow/agents/return/fields/dealt_with.toml): a round lists what was said to it while it ran
// as it lists what ran it. A message put into the writer's round and named in its return is dealt with, and the writer
// runs no more for it; left out of the return, the message runs the writer again. Fails where a message put in cannot
// be named dealt with, and the writer runs again for it.
#[test]
fn a_message_put_into_a_round_and_named_dealt_with_runs_its_cell_no_more() {
    for (named, again) in [(true, false), (false, true)] {
        let mut w = W {
            flow: held_after_writing(),
            work: Work::default(),
            clock: START,
        };
        let (effects, _) = w.person_writes("request");
        let run = writer_begun(&effects).expect("the request begins the writer");
        put_into(&mut w, run, "One.");
        let mut dealt = vec![BlockId::from("request")];
        if named {
            dealt.push("main_agent_messages".into());
        }
        let effects = w.returns(run, Came::works(dealt, vec![handed("text", None)]));
        let next = writer_begun(&effects);
        assert_eq!(next.is_some(), again, "named {named}: {effects:?}");
        assert!(
            next.is_none_or(|next| next != run),
            "named {named}: the return was sent back"
        );
    }
}

/// The writer of [`held_after_writing`] in an exchange with the line `other` as long as its limit of three runs: its
/// first run, begun from the request, is put the first message into, and each of the next two begins from a message
/// and is put the one after into; each deals with what it was given and hands in the text. The work, waiting for
/// nothing else.
fn three_runs_of_an_exchange() -> W {
    let mut w = W {
        flow: held_after_writing(),
        work: Work::default(),
        clock: START,
    };
    let (effects, _) = w.person_writes("request");
    let mut run = writer_begun(&effects).expect("the request begins the writer");
    let mut dealt = vec![BlockId::from("request"), "main_agent_messages".into()];
    for (n, (put, next)) in [("One.", "Two."), ("Three.", "Four."), ("Five.", "")]
        .into_iter()
        .enumerate()
    {
        put_into(&mut w, run, put);
        let effects = w.returns(run, Came::works(std::mem::take(&mut dealt), vec![handed("text", None)]));
        assert_eq!(writer_begun(&effects), None, "run {n} of the exchange");
        dealt = vec!["main_agent_messages".into()];
        if !next.is_empty() {
            run = writer_begun(&w.on(from_other(next))).unwrap_or_else(|| panic!("{next} begins no run"));
        }
    }
    w
}

/// The exchange the work waits for to be let go on, where it waits for one.
fn exchange_waited(w: &W) -> Option<(u32, decide::ExchangeWait)> {
    match w.decision() {
        decide::Decision::Wait { on, .. } => on.into_iter().find_map(|waited| match waited {
            decide::Waited::Exchange { runs, wait } => Some((runs, wait)),
            _ => None,
        }),
        _ => None,
    }
}

// Decision every-way-round-has-a-limit, and design document `data-and-context`, 45: a message of an exchange put into
// a round under way reached the line as one its run began from did, so three runs whose messages were each put in
// reach the limit of three, and the next message begins no run: the work waits for that exchange to be let go on, a
// release of another message is refused, and the release of this one gives it to a new run of the writer. Fails where a
// message put in is not counted, and the fourth run begins.
#[test]
fn messages_put_into_rounds_under_way_count_toward_the_exchanges_limit_and_only_its_release_lets_it_on() {
    let mut w = three_runs_of_an_exchange();
    let (effects, six) = w.on_and_place(from_other("Six."));
    assert_eq!(writer_begun(&effects), None, "a fourth run of the exchange began");
    let (runs, wait) = exchange_waited(&w).unwrap_or_else(|| panic!("no exchange is waited for: {:?}", w.decision()));
    assert_eq!((runs, wait.version), (3, six));
    let other = decide::ExchangeWait {
        pair: wait.pair.clone(),
        version: Seq(six.0 - 1),
    };
    assert_eq!(
        w.refused(Event::ReleaseExchange { wait: other }),
        Refused::NotAtExchange
    );
    let effects = w.on(Event::ReleaseExchange { wait });
    let run = writer_begun(&effects).expect("the release begins the writer");
    let started = w.work.records.started_of(run).expect("the run began");
    assert_eq!(started.basis[&BlockId::from("main_agent_messages")], Some(six));
}

// Design document `data-and-context`, 45: the limit holds back only a run for messages alone, so a round under way
// that a new request paid for is told a message of an exchange at its limit. Fails where the message waits for another
// round.
#[test]
fn a_message_at_its_limit_is_put_into_a_round_paid_for_by_other_work() {
    let mut w = three_runs_of_an_exchange();
    let (effects, _) = w.person_writes("request");
    let run = writer_begun(&effects).expect("the request begins the writer");
    let (to, _) = told(&w.on(from_other("Six.")));
    assert_eq!(to, run);
}

// Decision a-message-at-its-limit-starts-no-round-of-its-own: a message of another sender, under its limit, begins a
// run, which is given the message at its limit queued before it too. Fails where the first blocks the second, or is
// left out of the run.
#[test]
fn a_message_at_its_limit_rides_on_the_run_another_senders_message_begins() {
    let mut w = three_runs_of_an_exchange();
    assert_eq!(writer_begun(&w.on(from_other("Six."))), None);
    let (effects, seven) = w.on_and_place(Event::Talked {
        who: work::talk::Who::Architect,
        to: work::talk::Who::Line("main".into()),
        after: 0,
        text: "Seven.".to_string(),
    });
    let run = writer_begun(&effects).expect("the architect's message begins the writer");
    let started = w.work.records.started_of(run).expect("the run began");
    assert_eq!(started.basis[&BlockId::from("main_agent_messages")], Some(seven));
}

/// [`held_after_writing`] with no held checker: a later cell, `check` on the line `other`, hands in `review`, which the
/// writer watches, so that it can send the writer back.
fn reviewed() -> Compiled {
    let flow = "name = \"reviewed\"\norder = [\"write\", \"check\", \"merge\"]\n\
                [limits]\nruns = 3\nreturns = 2\ncalls = 3\nleaves = 3\n";
    let write = "title = \"Write\"\nkind = \"agent\"\nline = \"main\"\ntask = \"Write.\"\n\
                 watches = [\"request\", \"review\", \"main_owner_messages\", \"main_agent_messages\"]\n\
                 outputs = [\"text\"]\n[kinds]\nrequest = \"latest\"\nreview = \"latest\"\n\
                 main_owner_messages = { new_entries = 3 }\nmain_agent_messages = { new_entries = 3 }\n";
    let check = "title = \"Check\"\nkind = \"agent\"\nline = \"other\"\ntask = \"Check.\"\n\
                 watches = [\"text\"]\noutputs = [\"review\"]\n[kinds]\ntext = \"latest\"\n";
    let merge = "title = \"Merge\"\nkind = \"engine\"\nact = \"merge\"\nwatches = [\"go\"]\n";
    let files = [
        ("lines/main.toml", ""),
        ("lines/other.toml", ""),
        ("blocks/request.toml", "from = \"owner\"\n"),
        ("blocks/go.toml", "from = \"owner\"\n"),
        ("blocks/text.toml", ""),
        ("blocks/review.toml", "shown = true\n"),
        (
            "../data/of_a_line/owner_messages.toml",
            include_str!("../../../../../flow/data/of_a_line/owner_messages.toml"),
        ),
        (
            "../data/of_a_line/agent_messages.toml",
            include_str!("../../../../../flow/data/of_a_line/agent_messages.toml"),
        ),
        ("../agents/acts/merge.toml", "ends_work = true\n"),
    ];
    let source = Source {
        flow: flow.to_string(),
        cells: test_support::texts(&[("write", write), ("check", check), ("merge", merge)]),
        files: test_support::texts(&files),
    };
    compile(&source, &has(&["conversation"]))
        .unwrap_or_else(|faults| panic!("the flow does not compile: {}", test_support::short(&faults)))
}

// Design document `data-and-context`, 45: messages count against the exchange's limit only in a row, with no other work
// of the line between. Here the line does other work after each of three messages, a new request it asks a tool for
// before it deals with it, so a fourth message begins a run. Fails where work that used a tool ends no row.
#[test]
fn work_of_the_line_that_used_a_tool_ends_the_exchanges_row() {
    let mut w = W {
        flow: held_after_writing(),
        work: Work::default(),
        clock: START,
    };
    let (effects, _) = w.person_writes("request");
    let mut run = writer_begun(&effects).expect("the request begins the writer");
    w.returns(run, Came::works(vec!["request".into()], vec![handed("text", None)]));
    for text in ["One.", "Two.", "Three."] {
        run = writer_begun(&w.on(from_other(text))).unwrap_or_else(|| panic!("{text} begins no run"));
        w.returns(
            run,
            Came::works(vec!["main_agent_messages".into()], vec![handed("text", None)]),
        );
        let (effects, _) = w.person_writes("request");
        run = writer_begun(&effects).expect("the request begins the writer");
        let call = calls_of(&w.returns(run, Came::asks(vec![tool("search")])))[0].0;
        run = writer_begun(&w.done(call)).expect("the result goes on with the writer");
        w.returns(run, Came::works(vec!["request".into()], vec![handed("text", None)]));
    }
    let effects = w.on(from_other("Four."));
    assert!(writer_begun(&effects).is_some(), "{:?}", w.decision());
}

// As the test above, the line's other work being what a later cell sent it back for. Fails where answering a review ends
// no row.
#[test]
fn work_a_later_cell_sent_the_line_back_for_ends_the_exchanges_row() {
    let mut w = W {
        flow: reviewed(),
        work: Work::default(),
        clock: START,
    };
    let (effects, _) = w.person_writes("request");
    let run = round(&effects).0;
    let mut checking = round(&w.returns(run, Came::works(vec!["request".into()], vec![handed("text", None)]))).0;
    w.returns(checking, Came::works(vec!["text".into()], vec![]));
    for text in ["One.", "Two.", "Three."] {
        let run = writer_begun(&w.on(from_other(text))).unwrap_or_else(|| panic!("{text} begins no run"));
        let message = Came::works(vec!["main_agent_messages".into()], vec![handed("text", None)]);
        checking = round(&w.returns(run, message)).0;
        let fixing = round(&w.returns(checking, Came::works(vec!["text".into()], vec![handed("review", None)]))).0;
        checking = round(&w.returns(fixing, Came::works(vec!["review".into()], vec![handed("text", None)]))).0;
        w.returns(checking, Came::works(vec!["text".into()], vec![]));
    }
    let effects = w.on(from_other("Four."));
    assert!(writer_begun(&effects).is_some(), "{:?}", w.decision());
}

/// A writer on the line `main`, then two cells of the line `other`, `check`, whose `review` can send the writer back,
/// and `audit`, which runs on each text, and a merge that runs on what the audit hands in.
fn audited(audit_requires: &str) -> Compiled {
    let flow = "name = \"audited\"\norder = [\"write\", \"check\", \"audit\", \"merge\"]\n\
                [limits]\nruns = 3\nreturns = 2\ncalls = 3\nleaves = 3\n";
    let write = "title = \"Write\"\nkind = \"agent\"\nline = \"main\"\ntask = \"Write.\"\n\
                 watches = [\"request\", \"review\", \"main_owner_messages\", \"main_agent_messages\"]\n\
                 outputs = [\"text\"]\n[kinds]\nrequest = \"latest\"\nreview = \"latest\"\n\
                 main_owner_messages = { new_entries = 3 }\nmain_agent_messages = { new_entries = 3 }\n";
    let check = "title = \"Check\"\nkind = \"agent\"\nline = \"other\"\ntask = \"Check.\"\n\
                 watches = [\"text\"]\noutputs = [\"review\", \"passed\"]\n[kinds]\ntext = \"latest\"\n";
    let audit = format!(
        "title = \"Audit\"\nkind = \"agent\"\nline = \"other\"\ntask = \"Audit.\"\n{audit_requires}\
         watches = [\"text\"]\noutputs = [\"audited\"]\n[kinds]\ntext = \"latest\"\n"
    );
    // Until the owner writes `go`, the work rests at the merge, waiting for the owner, and does not stall there.
    let merge = "title = \"Merge\"\nkind = \"engine\"\nact = \"merge\"\nrequires = { go = \"yes\" }\n\
                 watches = [\"audited\"]\n";
    let files = [
        ("lines/main.toml", ""),
        ("lines/other.toml", ""),
        ("blocks/request.toml", "from = \"owner\"\n"),
        ("blocks/go.toml", "values = [\"yes\", \"no\"]\nfrom = \"owner\"\n"),
        ("blocks/text.toml", ""),
        ("blocks/review.toml", "shown = true\n"),
        ("blocks/passed.toml", "values = [\"yes\", \"no\"]\nshown = true\n"),
        ("blocks/audited.toml", "shown = true\n"),
        (
            "../data/of_a_line/owner_messages.toml",
            include_str!("../../../../../flow/data/of_a_line/owner_messages.toml"),
        ),
        (
            "../data/of_a_line/agent_messages.toml",
            include_str!("../../../../../flow/data/of_a_line/agent_messages.toml"),
        ),
        ("../agents/acts/merge.toml", "ends_work = true\n"),
    ];
    let source = Source {
        flow: flow.to_string(),
        cells: test_support::texts(&[("write", write), ("check", check), ("audit", &audit), ("merge", merge)]),
        files: test_support::texts(&files),
    };
    compile(&source, &has(&["conversation"]))
        .unwrap_or_else(|faults| panic!("the flow does not compile: {}", test_support::short(&faults)))
}

fn a_message_run() -> Came {
    Came::works(vec!["main_agent_messages".into()], vec![handed("text", None)])
}

fn passes(passed: &str) -> Came {
    Came::works(vec!["text".into()], vec![handed("passed", Some(passed))])
}

fn sends_back() -> Came {
    Came::works(vec!["text".into()], vec![handed("review", None)])
}

/// The writer of [`audited`] after three runs for messages of the line `other`, each passed by both later cells but
/// the last, whose check's round, the run given, is under way.
fn three_message_runs_then_checking(audit_requires: &str) -> (W, RunId) {
    let mut w = W {
        flow: audited(audit_requires),
        work: Work::default(),
        clock: START,
    };
    let (effects, _) = w.person_writes("request");
    let run = round(&effects).0;
    let mut checking = round(&w.returns(run, Came::works(vec!["request".into()], vec![handed("text", None)]))).0;
    for text in ["One.", "Two.", "Three."] {
        let after = w.returns(checking, passes("yes"));
        // No round follows the check's where the audit waits for the owner.
        if !after.is_empty() {
            w.returns(round(&after).0, Came::works(vec!["text".into()], vec![]));
        }
        let run = writer_begun(&w.on(from_other(text))).unwrap_or_else(|| panic!("{text} begins no run"));
        checking = round(&w.returns(run, a_message_run())).0;
    }
    (w, checking)
}

// Decision a-message-at-its-limit-starts-no-round-of-its-own: the later cells with work to do run while a message
// waits, the cell that ends the work does not, and the work then waits for the exchange at the writer, whose release
// runs it. Fails where the work waits at the writer before the audit ran, or where the merge runs.
#[test]
fn a_message_at_its_limit_holds_the_work_only_before_it_would_end() {
    let (mut w, checking) = three_message_runs_then_checking("");
    w.on(from_other("Four."));
    w.on(wrote("go", Outsider::Person, true, Some("yes")));
    let auditing = round(&w.returns(checking, passes("yes")));
    assert_eq!(auditing.1, "audit");
    let audited = Came::works(vec!["text".into()], vec![handed("audited", None)]);
    assert_eq!(w.returns(auditing.0, audited), []);
    let decision = w.decision();
    let decide::Decision::Wait { at, on } = &decision else {
        panic!("the work does not wait: {decision:?}")
    };
    assert_eq!(at.as_str(), "write");
    let [decide::Waited::Exchange { runs: 3, wait }] = on.as_slice() else {
        panic!("{on:?}")
    };
    assert!(writer_begun(&w.on(Event::ReleaseExchange { wait: wait.clone() })).is_some());
}

// As the test above, where a later cell's precondition that only cells make hold would leave the work stalled: it
// waits for the exchange, and the release is taken. Fails where the decision is a stall, which refuses the release.
#[test]
fn a_message_at_its_limit_is_waited_for_where_the_work_would_stall() {
    let (mut w, checking) = three_message_runs_then_checking("requires = { passed = \"yes\" }\n");
    w.on(from_other("Four."));
    assert_eq!(w.returns(checking, passes("no")), []);
    let (_, wait) = exchange_waited(&w).unwrap_or_else(|| panic!("{:?}", w.decision()));
    assert!(writer_begun(&w.on(Event::ReleaseExchange { wait })).is_some());
}

// Decision a-message-at-its-limit-starts-no-round-of-its-own: the run a later cell's send-back begins is given the
// message at its limit. Fails where it is left for a run of its own.
#[test]
fn a_run_the_writer_is_sent_back_for_is_given_the_message_at_its_limit() {
    let (mut w, checking) = three_message_runs_then_checking("");
    let (_, four) = w.on_and_place(from_other("Four."));
    let run = writer_begun(&w.returns(checking, sends_back())).expect("the review runs the writer");
    let started = w.work.records.started_of(run).expect("the run began");
    assert_eq!(started.basis[&BlockId::from("main_agent_messages")], Some(four));
}

/// Sends the writer back from the check's round given until it waits at the send-back limit, another agent's message
/// delivered during each round of the check where `messages` says so.
fn sent_back_until_held(w: &mut W, mut checking: RunId, messages: bool) {
    for n in 1..3 {
        if messages {
            w.on(from_other(&format!("Again {n}.")));
        }
        let run = writer_begun(&w.returns(checking, sends_back())).unwrap_or_else(|| panic!("send-back {n}"));
        let dealt = vec!["review".into(), "main_agent_messages".into()];
        checking = round(&w.returns(run, Came::works(dealt, vec![handed("text", None)]))).0;
    }
    w.returns(checking, sends_back());
    let decision = w.decision();
    assert!(
        matches!(&decision, decide::Decision::Wait { on, .. }
            if on.iter().any(|w| matches!(w, decide::Waited::Limit { runs: 3, .. }))),
        "{decision:?}"
    );
}

// Decision every-way-round-has-a-limit: another agent's message between a cell's send-backs starts their count no
// anew, so a review that never passes stops the work. Fails where the writer runs on.
#[test]
fn messages_between_send_backs_leave_the_send_back_limit_counting() {
    let mut w = W {
        flow: audited(""),
        work: Work::default(),
        clock: START,
    };
    let (effects, _) = w.person_writes("request");
    let run = round(&effects).0;
    let checking = round(&w.returns(run, Came::works(vec!["request".into()], vec![handed("text", None)]))).0;
    sent_back_until_held(&mut w, checking, true);
}

// As the test above, the first send-back's run also carrying a message at its limit. Fails where that run starts the
// send-backs' count anew.
#[test]
fn a_send_back_run_carrying_a_message_at_its_limit_counts_as_a_send_back() {
    let (mut w, checking) = three_message_runs_then_checking("");
    w.on(from_other("Four."));
    sent_back_until_held(&mut w, checking, false);
}

// Decision a-message-at-its-limit-starts-no-round-of-its-own: where a later cell waits for the owner, the work's wait
// names the exchange too, so that it can be let go on there. Fails where only what that cell waits for is named.
#[test]
fn a_later_wait_for_the_owner_names_the_exchange_at_its_limit_too() {
    let (mut w, checking) = three_message_runs_then_checking("requires = { go = \"yes\" }\n");
    w.on(from_other("Four."));
    assert_eq!(w.returns(checking, passes("yes")), []);
    let decision = w.decision();
    let decide::Decision::Wait { at, on } = &decision else {
        panic!("the work does not wait: {decision:?}")
    };
    assert_eq!(at.as_str(), "audit");
    let [
        decide::Waited::Precondition { .. },
        decide::Waited::Exchange { wait, .. },
    ] = on.as_slice()
    else {
        panic!("{on:?}")
    };
    assert!(writer_begun(&w.on(Event::ReleaseExchange { wait: wait.clone() })).is_some());
}

// As the test above, where the later cell waits only for the result of its call, which comes by itself: the wait names
// no exchange. Fails where every later wait names it.
#[test]
fn a_later_wait_for_a_result_names_no_exchange() {
    let (mut w, checking) = three_message_runs_then_checking("");
    w.on(from_other("Four."));
    let auditing = round(&w.returns(checking, passes("yes"))).0;
    w.returns(auditing, Came::asks(vec![tool("search")]));
    let decision = w.decision();
    assert!(
        matches!(&decision, decide::Decision::Wait { at, on }
            if at.as_str() == "audit" && matches!(on.as_slice(), [decide::Waited::Halt { .. }])),
        "{decision:?}"
    );
}

// Decision every-way-round-has-a-limit, and design document `data-and-context`, 45: a run that only asks for a tool is
// no other work of the line, so messages the writer each uses a tool for before it deals with them still reach the limit
// of three, a message put into the third's second round counting with it. Fails where the run a tool's result begins
// ends the row, and a fourth message begins a run.
#[test]
fn messages_the_line_uses_a_tool_for_still_reach_the_exchanges_limit() {
    let mut w = W {
        flow: held_after_writing(),
        work: Work::default(),
        clock: START,
    };
    let (effects, _) = w.person_writes("request");
    let run = writer_begun(&effects).expect("the request begins the writer");
    w.returns(run, Came::works(vec!["request".into()], vec![handed("text", None)]));
    for text in ["One.", "Two.", "Three."] {
        let run = writer_begun(&w.on(from_other(text))).unwrap_or_else(|| panic!("{text} begins no run"));
        let call = calls_of(&w.returns(run, Came::asks(vec![tool("search")])))[0].0;
        let run = writer_begun(&w.done(call)).expect("the result goes on with the writer");
        if text == "Three." {
            put_into(&mut w, run, "And.");
        }
        w.returns(run, a_message_run());
    }
    let effects = w.on(from_other("Four."));
    assert_eq!(writer_begun(&effects), None, "a fourth run of the exchange began");
    assert!(matches!(exchange_waited(&w), Some((3, _))), "{:?}", w.decision());
}

// Decision a-message-at-its-limit-starts-no-round-of-its-own: another sender's messages each begin a run, which carries
// what waits at its limit, but such a run is no other work of the line: the first sender stays at its limit after each,
// and the second reaches its own after three, so that two senders taking turns do not go on for ever. Fails where the
// first sender's messages block the second's, or where either sender begins a run past its limit.
#[test]
fn two_senders_taking_turns_each_stop_at_their_limit() {
    let mut w = three_runs_of_an_exchange();
    assert_eq!(writer_begun(&w.on(from_other("Six."))), None);
    let from_architect = |text: &str| Event::Talked {
        who: work::talk::Who::Architect,
        to: work::talk::Who::Line("main".into()),
        after: 0,
        text: text.to_string(),
    };
    for text in ["Seven.", "Eight.", "Nine."] {
        let run = writer_begun(&w.on(from_architect(text))).unwrap_or_else(|| panic!("{text} begins no run"));
        w.returns(run, a_message_run());
        assert_eq!(writer_begun(&w.on(from_other(text))), None, "after {text}");
    }
    let effects = w.on(from_architect("Ten."));
    assert_eq!(writer_begun(&effects), None, "a fourth run of the second sender began");
    assert!(matches!(exchange_waited(&w), Some((3, _))), "{:?}", w.decision());
}
