//! One thing at a time: what `happened` gives for the work it is told of, what it refuses leaving the driver and the
//! store as they were, a work that is not there, a round under way that what arrives meanwhile does not interrupt, and
//! a pause that holds back only what would begin a round.

use decide::run::Unmet;

use super::*;

fn round_todo(work: WorkNumber, run: RunId, cell: &str, number: usize, given: Given) -> Todo {
    Todo {
        work,
        effect: Effect::Round {
            run,
            cell: cell.into(),
            number,
            given,
        },
    }
}

/// The one call given, and its run.
fn one_call(todos: &[Todo]) -> (HaltId, RunId) {
    match todos {
        [
            Todo {
                effect: Effect::Halt { halt: call, run, .. },
                ..
            },
        ] => (*call, *run),
        other => panic!("not one call: {other:?}"),
    }
}

/// A work of the judged flow, let on, its writer's first round under way.
fn started() -> (H, WorkNumber) {
    let mut h = H::new();
    let (_, w) = h.add(new_item("a", &[], "judged"));
    h.let_on(w);
    (h, w)
}

#[test]
fn what_happened_to_a_work_gives_what_is_to_be_done_for_it_next() {
    let mut h = H::new();
    let (_, w) = h.add(new_item("a", &[], "judged"));
    let todos = h.let_on(w);
    let (write, ..) = h.round(w);
    assert_eq!(todos, vec![round_todo(w, write, "write", 1, Given::Task)]);
    // The writer asks for a tool: the call is made, and the work waits for the engine.
    let todos = h.returns(w, Came::asks(vec![tool("search")]));
    let (call, run) = one_call(&todos);
    assert_eq!(run, write);
    assert_eq!(
        todos,
        vec![Todo {
            work: w,
            effect: Effect::Halt {
                halt: call,
                run: write,
                what: Halt::Asked(tool("search")),
            },
        }]
    );
    assert_eq!(
        h.decision(w),
        Decision::Wait {
            at: "write".into(),
            on: vec![Waited::Halt { halt: call, on: None }],
        }
    );
    // The call has its result: the writer is entered again, as a new run given it.
    let todos = h.answer(w, call);
    let (write, ..) = h.round(w);
    assert_eq!(
        todos,
        vec![round_todo(w, write, "write", 1, Given::Results(vec![call]))]
    );
    // It hands in what it may not write: it is sent back, saying why.
    let todos = h.hands_in(w, &[("verdict", Some("yes"))]);
    let unmet = vec![Unmet::NotAnOutput {
        block: block("verdict"),
    }];
    assert_eq!(todos, vec![round_todo(w, write, "write", 2, Given::SentBack(unmet))]);
    // It hands in what the flow asks: it finishes, and the judge runs.
    let todos = h.hands_in(w, &[("text", None)]);
    let (judge, ..) = h.round(w);
    assert_ne!(judge, write);
    assert_eq!(todos, vec![round_todo(w, judge, "judge", 1, Given::Task)]);
    // The judge asks for a tool: the work waits for its result.
    let todos = h.returns(w, Came::asks(vec![tool("search")]));
    let (call, _) = one_call(&todos);
    assert_eq!(
        h.decision(w),
        Decision::Wait {
            at: "judge".into(),
            on: vec![Waited::Halt { halt: call, on: None }],
        }
    );
    let todos = h.answer(w, call);
    let (judge, ..) = h.round(w);
    assert_eq!(
        todos,
        vec![round_todo(w, judge, "judge", 1, Given::Results(vec![call]))]
    );
    let todos = h.hands_in(w, &[("verdict", Some("yes"))]);
    let (merge, ..) = h.round(w);
    assert_eq!(todos, vec![round_todo(w, merge, "merge", 1, Given::Task)]);
    // The merge's act is done: the work has merged, and nothing more is to be done.
    let todos = h.hands_in(w, &[("merged", None)]);
    let release = vec![Todo {
        work: w,
        effect: Effect::Release { end: End::Merged },
    }];
    assert_eq!(todos, release);
    assert_eq!(h.decision(w), Decision::Ended(End::Merged));
    // What it held is to be let go until it is said to be.
    assert_eq!(h.d().pending(), release);
    assert_eq!(h.on(w, Event::Released), vec![]);
    assert_eq!(h.d().pending(), vec![]);
    // A look at a work that has ended gives nothing.
    assert_eq!(h.on(w, Event::Look), vec![]);
}

#[test]
fn what_cannot_have_happened_to_a_work_is_refused_and_leaves_the_driver_and_the_store_as_they_were() {
    let (mut h, w) = started();
    let (write, ..) = h.round(w);
    let refusals: Vec<(Event, engine::Refused)> = vec![
        (
            wrote("nowhere", Outsider::Person, None),
            engine::Refused::NoSuchBlock(block("nowhere")),
        ),
        (
            wrote("text", Outsider::Person, None),
            engine::Refused::NotTheirs {
                block: block("text"),
                by: Outsider::Person,
            },
        ),
        (
            wrote("verdict", Outsider::Person, Some("maybe")),
            engine::Refused::NotAValue {
                block: block("verdict"),
                value: "maybe".into(),
            },
        ),
        (
            Event::LetGo { cell: "nowhere".into() },
            engine::Refused::NoSuchCell("nowhere".into()),
        ),
        (
            Event::Done {
                halt: HaltId(99),
                result: "late".into(),
            },
            engine::Refused::NoSuchHalt(HaltId(99)),
        ),
        (
            Event::Returned {
                run: RunId(99),
                came: Came::asks(vec![]),
                spent: Spent::NOTHING,
            },
            engine::Refused::NoRoundUnderWay(RunId(99)),
        ),
    ];
    for (event, why) in refusals {
        let got = h.refused(|d, now| d.happened(now, w, event).map(drop));
        assert_eq!(refusal(got), why);
    }
    // A call that has its result already.
    let todos = h.returns(w, Came::asks(vec![tool("search")]));
    let (call, _) = one_call(&todos);
    h.answer(w, call);
    let again = h.round(w).0;
    let got = h.refused(|d, now| {
        let result = "again".to_string();
        d.happened(now, w, Event::Done { halt: call, result }).map(drop)
    });
    assert_eq!(refusal(got), engine::Refused::AlreadyDone(call));
    // The work goes on as it was: the writer, entered again for the result.
    assert_ne!(again, write);
    assert_eq!(h.round(w).0, again);
}

// A refusal that leaves the work as it was reads nothing of the store (the document of `step` in the crate's root): with
// the store failing at every call, what cannot have happened is refused all the same, the driver does not stop, and the
// round under way goes on once the store works again. Fails where a refusal reads the work back from the store, whose
// failure then stops the driver, which the harness's refusal finds as a fault where there was none.
#[test]
fn a_refusal_that_leaves_the_work_as_it_was_reads_nothing_of_the_store() {
    let (mut h, w) = started();
    let (write, ..) = h.round(w);
    h.arm(Plan::Fail {
        op: None,
        n: 1,
        on: true,
    });
    let returned = Event::Returned {
        run: RunId(99),
        came: Came::asks(vec![]),
        spent: Spent::NOTHING,
    };
    let got = h.refused(|d, now| d.happened(now, w, returned).map(drop));
    assert_eq!(refusal(got), engine::Refused::NoRoundUnderWay(RunId(99)));
    assert_eq!(h.ops(), Vec::<Op>::new(), "the refusal called the store");
    h.arm(Plan::Never);
    assert_eq!(h.round(w).0, write);
    h.hands_in(w, &[("text", None)]);
}

#[test]
fn what_happened_to_a_work_that_is_not_there_is_refused_and_changes_nothing() {
    let (mut h, _) = started();
    let none = WorkNumber(9);
    let got = h.refused(|d, now| d.happened(now, none, Event::Look).map(drop));
    assert_eq!(got, Failed::NoSuchWork(none));
    let got = h.refused(|d, now| d.happened(now, none, Event::Cancelled { why: None }).map(drop));
    assert_eq!(got, Failed::NoSuchWork(none));
}

#[test]
fn a_round_under_way_is_not_interrupted_and_what_arrived_meanwhile_decides_as_it_ends() {
    let (mut h, w) = started();
    let (first, ..) = h.round(w);
    // A person writes the request the writer reads while its round is under way: nothing is decided.
    let todos = h.on(w, wrote("request", Outsider::Person, None));
    assert_eq!(todos, vec![]);
    let request = last_written(&h, w);
    assert_eq!(h.round(w).0, first);
    // As the round ends its return is taken, having dealt with what it was told of; the request it was not told of is
    // new to the writer, which runs again for it.
    let todos = h.hands_in(w, &[("text", None)]);
    let (second, ..) = h.round(w);
    assert_ne!(second, first);
    assert_eq!(todos, vec![round_todo(w, second, "write", 1, Given::Task)]);
    let kept = h.d().work(w).expect("the work is there");
    let records = &kept.work.records;
    assert!(
        records.finished.iter().any(|f| f.run == first),
        "the run's return was not taken"
    );
    let started = (records.started.iter()).find(|s| s.run == second).expect("started");
    assert_eq!(started.basis.get(&block("request")), Some(&Some(request)));
}

#[test]
fn a_pause_holds_back_only_what_would_begin_a_round() {
    let (mut h, w) = started();
    let (write, ..) = h.round(w);
    assert_eq!(
        h.on(
            w,
            Event::Paused {
                by: Pauser::Person,
                why: None,
                waits_for: Vec::new(),
                batch: None,
                waits_on_owner: false,
            }
        ),
        vec![]
    );
    // What the round asks for while the work is paused is still taken, and the call is made.
    let todos = h.returns(w, Came::asks(vec![tool("search")]));
    let (call, run) = one_call(&todos);
    assert_eq!(run, write);
    // Its result is taken; entering the writer again waits for the work to be let on.
    assert_eq!(h.answer(w, call), vec![]);
    let todos = h.let_on(w);
    let (again, ..) = h.round(w);
    assert_ne!(again, write);
    assert_eq!(
        todos,
        vec![round_todo(w, again, "write", 1, Given::Results(vec![call]))]
    );
    // What the round hands in while the work is paused is taken: the run finishes, and the next cell waits.
    assert_eq!(
        h.on(
            w,
            Event::Paused {
                by: Pauser::Person,
                why: None,
                waits_for: Vec::new(),
                batch: None,
                waits_on_owner: false,
            }
        ),
        vec![]
    );
    assert_eq!(h.hands_in(w, &[("text", None)]), vec![]);
    let kept = h.d().work(w).expect("the work is there");
    assert!(
        kept.work.records.finished.iter().any(|f| f.run == again),
        "the run did not finish"
    );
    assert!(matches!(h.decision(w), Decision::Paused { .. }));
    let todos = h.let_on(w);
    assert_eq!(rounds(&todos), [(w, "judge".to_string(), 1)]);
}

#[test]
fn a_cancel_stops_the_round_under_way_and_nothing_of_the_work_goes_on() {
    let (mut h, w) = started();
    let (run, ..) = h.round(w);
    let todos = h.on(w, Event::Cancelled { why: None });
    assert_eq!(
        todos,
        vec![Todo {
            work: w,
            effect: Effect::Stop { run },
        }]
    );
    // It has not ended while the round it is stopped of has not.
    assert!(matches!(h.decision(w), Decision::Busy { .. }), "{:?}", h.decision(w));
    // The end of the stopped round gives nothing more, and nor does a person's write.
    let spent = h.spent();
    let came = Came::asks(vec![]);
    // Nothing of it is under way then: it has ended, and what it held is let go.
    let release = vec![Todo {
        work: w,
        effect: Effect::Release { end: End::Cancelled },
    }];
    assert_eq!(h.on(w, Event::Returned { run, came, spent }), release);
    assert_eq!(h.decision(w), Decision::Ended(End::Cancelled));
    assert_eq!(h.on(w, wrote("request", Outsider::Person, None)), vec![]);
    assert_eq!(h.d().pending(), release);
}

// A return that would leave the work stalled is sent back (the engine's loop), and where the work is paused the round
// that takes it back is held by the pause: the work goes on at its cell, what holds it back is the pause, as the loop
// itself would hold that round, and once let on the round is given, saying what the return left out. Fails where what
// holds a work back is read without the loop's check of a stalled work: the work then goes on with nothing holding it
// and no round given.
#[test]
fn a_round_sent_back_for_leaving_the_work_stalled_is_held_by_the_pause() {
    let mut h = H::new();
    let (_, w) = h.add_let_on(new_item("a", &[], "plain"));
    let (write, ..) = h.round(w);
    let paused = Event::Paused {
        by: Pauser::Person,
        why: None,
        waits_for: Vec::new(),
        batch: None,
        waits_on_owner: false,
    };
    assert_eq!(h.on(w, paused), vec![]);
    // The writer hands in no text: the merge would never run.
    assert_eq!(h.returns(w, hands_in(&[])), vec![]);
    assert!(matches!(h.decision(w), Decision::GoOn { .. }), "{:?}", h.decision(w));
    assert_eq!(h.d().held(w), Some(decide::Holder::Pause));
    let todos = h.let_on(w);
    let stalls = Given::SentBack(vec![Unmet::WouldStall {
        blocks: vec!["text".into()],
    }]);
    assert_eq!(todos, vec![round_todo(w, write, "write", 2, stalls)]);
}
