//! Kept before given: after every call a store opened apart on the file holds of each work what the driver shows,
//! what the driver gives to be done that store already says is to be done, and the records it holds walk to the
//! decision the driver shows. The harness checks all of it after every call; the history here leaves an entry of every
//! kind, so that each is checked.

use super::*;

/// Whether the work waits at its writer for the owner past the writer's limit.
fn writer_at_its_limit(h: &H, work: WorkNumber) -> bool {
    match h.decision(work) {
        Decision::Wait { at, on } => {
            at.as_str() == "write" && (on.iter()).any(|w| matches!(w, Waited::Limit { .. } | Waited::Calls { .. }))
        }
        _ => false,
    }
}

/// The calls given, of those given.
fn calls_of(todos: &[Todo]) -> Vec<HaltId> {
    (todos.iter())
        .filter_map(|todo| match &todo.effect {
            Effect::Halt { halt: call, .. } => Some(*call),
            _ => None,
        })
        .collect()
}

#[test]
fn after_every_call_the_store_holds_what_the_driver_shows() {
    let mut h = H::new();
    let (a, wa) = h.add(new_item("a", &[], "judged"));
    let (_, wb) = h.add(new_item("b", &[a], "judged"));
    h.on(wb, wrote("request", Outsider::Person, None));
    h.on(wa, wrote("request", Outsider::Person, None));
    h.let_on(wa);
    // Sent back twice, then the owner is called at the limit of returns and lets the run go on: what it returned is
    // sent back once more.
    for number in [2, 3] {
        let todos = h.hands_in(wa, &[("verdict", Some("yes"))]);
        assert_eq!(rounds(&todos), [(wa, "write".to_string(), number)]);
    }
    let todos = h.hands_in(wa, &[("verdict", Some("yes"))]);
    let limit = calls_of(&todos);
    assert_eq!(limit.len(), 1, "the limit of returns was not reached: {todos:?}");
    let todos = h.answer(wa, limit[0]);
    assert_eq!(rounds(&todos), [(wa, "write".to_string(), 4)]);
    // Two tools.
    let todos = h.returns(wa, Came::asks(vec![tool("a"), tool("c")]));
    let asked = calls_of(&todos);
    assert_eq!(asked.len(), 2);
    for call in asked {
        h.answer(wa, call);
    }
    // Entered again for their results, the writer asks for a tool and deals with nothing, run after run, until it has
    // done so in as many runs in a row as its limit allows: the work waits at it until the owner lets it go on.
    for name in ["e", "f", "g"] {
        if writer_at_its_limit(&h, wa) {
            break;
        }
        let todos = h.returns(wa, Came::asks(vec![tool(name)]));
        h.answer(wa, calls_of(&todos)[0]);
    }
    assert!(
        writer_at_its_limit(&h, wa),
        "the writer never reached its limit of calls"
    );
    let todos = h.on(wa, Event::LetGo { cell: "write".into() });
    assert_eq!(rounds(&todos), [(wa, "write".to_string(), 1)]);
    let todos = h.hands_in(wa, &[("text", None)]);
    assert_eq!(rounds(&todos), [(wa, "judge".to_string(), 1)]);
    // The judge's round is under way when the work is paused; the tool it asks for is made and its result taken.
    h.on(
        wa,
        Event::Paused {
            by: Pauser::Person,
            why: None,
            waits_for: Vec::new(),
            batch: None,
        },
    );
    let todos = h.returns(wa, Came::asks(vec![tool("b")]));
    h.answer(wa, calls_of(&todos)[0]);
    h.let_on(wa);
    // The judge asks for a tool, and while it waits a person writes the opinions it may write: the writer runs again for
    // them, and the call stays made.
    let todos = h.returns(wa, Came::asks(vec![tool("d")]));
    let asked = calls_of(&todos)[0];
    let todos = h.on(wa, wrote("opinions", Outsider::Person, None));
    assert_eq!(rounds(&todos), [(wa, "write".to_string(), 1)]);
    let todos = h.hands_in(wa, &[("text", None)]);
    assert_eq!(rounds(&todos), []);
    // Once the tool has its result, the judge is entered again, for the result and the new text.
    let todos = h.answer(wa, asked);
    assert_eq!(rounds(&todos), [(wa, "judge".to_string(), 1)]);
    // The judge writes opinions: the writer runs again for them, and the work is cancelled with its round under way.
    let todos = h.hands_in(wa, &[("opinions", None), ("verdict", Some("no"))]);
    assert_eq!(rounds(&todos), [(wa, "write".to_string(), 1)]);
    let (run, ..) = h.round(wa);
    let todos = h.on(wa, Event::Cancelled { why: None });
    assert_eq!(
        todos,
        vec![Todo {
            work: wa,
            effect: Effect::Stop { run },
        }]
    );
    let spent = h.spent();
    let came = hands_in(&[("text", None)]);
    let todos = h.on(wa, Event::Returned { run, came, spent });
    h.released(todos);
    // The other work, let on, begins: the cancelled item it depends on holds it no more. Nothing of the cancelled
    // work is left to be done.
    let todos = h.let_on(wb);
    assert_eq!(rounds(&todos), [(wb, "write".to_string(), 1)]);
    assert_eq!(h.d().pending(), todos);
    let kept = h.d().work(wa).expect("the work is there");
    let r = &kept.work.records;
    let kinds = [
        r.started.len(),
        r.rounds.len(),
        r.returned.len(),
        r.halted.len(),
        r.done.len(),
        r.finished.len(),
        r.abandoned.len(),
        r.written.len(),
        r.let_go.len(),
        r.pauses.len(),
    ];
    assert!(kinds.iter().all(|n| *n > 0), "an entry of a kind is missing: {kinds:?}");
    assert!(r.cancelled().is_some());
}

/// Changes in place, with a connection of its own and behind the driver, the first thing written for the work: a row
/// that a save does not read, as a save reads only where each table of the work ends.
fn change_the_first_thing_written(h: &H, work: WorkNumber) {
    let db = rusqlite::Connection::open(&h.db.path).expect("the database opens");
    let changed = db
        .execute(
            "UPDATE written SET matters = 1 - matters \
             WHERE work = ?1 AND at = (SELECT min(at) FROM written WHERE work = ?1)",
            [work.0],
        )
        .expect("the row is changed");
    assert_eq!(changed, 1, "the work has a thing written to change");
}

#[test]
#[should_panic(expected = "the store holds otherwise than the driver of work")]
fn a_work_changed_in_the_store_behind_the_driver_is_found_by_the_next_call_that_changes_it() {
    let mut h = H::new();
    let (_, work) = h.add(new_item("a", &[], "judged"));
    h.on(work, wrote("request", Outsider::Person, None));
    change_the_first_thing_written(&h, work);
    h.on(work, wrote("request", Outsider::Person, None));
}

#[test]
#[should_panic(expected = "the test ended with the store holding other than the driver of work")]
fn a_work_changed_in_the_store_behind_the_driver_that_no_call_touches_is_found_when_the_test_ends() {
    let mut h = H::new();
    let (_, changed) = h.add(new_item("a", &[], "judged"));
    let (_, other) = h.add(new_item("b", &[], "judged"));
    h.on(changed, wrote("request", Outsider::Person, None));
    change_the_first_thing_written(&h, changed);
    h.on(other, wrote("request", Outsider::Person, None));
}

/// How many works the driver goes over as a round of a running work is returned, where this many works ran a round and
/// ended between that work's first round and the returned one.
fn visits_where_ended(ended: usize) -> u64 {
    let mut h = H::new();
    h.checking = false;
    let (_, target) = h.add(new_item("target", &[], "judged"));
    h.on(target, wrote("request", Outsider::Person, None));
    h.let_on(target);
    h.hands_in(target, &[("verdict", Some("yes"))]);
    for n in 0..ended {
        // Under the home of the target, so that no home of its own, which never ends, is added beside it.
        let (_, w) = h.add(driver::NewItem {
            under: vec![ItemNumber(2)],
            ..new_item(&format!("ended {n}"), &[], "judged")
        });
        h.on(w, wrote("request", Outsider::Person, None));
        h.let_on(w);
        h.hands_in(w, &[("verdict", Some("yes"))]);
        h.on(w, Event::Cancelled { why: None });
        let todos = h.stops(w);
        h.released(todos);
    }
    // What the ended works changed is taken in once, by the first round returned after it, as much as they changed.
    h.hands_in(target, &[("verdict", Some("yes"))]);
    // The round is read before the count: the harness finds it by going over every work.
    let (run, ..) = h.round(target);
    let spent = h.spent();
    let came = support::hands_in(&[("verdict", Some("yes"))]);
    let before = h.d().works_visited();
    h.on(target, Event::Returned { run, came, spent });
    h.d().works_visited() - before
}

#[test]
fn a_returned_round_goes_over_no_work_that_has_ended() {
    // Under a second on a store on disk: two histories, the second with one work more; a count of the works gone over
    // does not grow with works held only if it is read from two histories.
    assert_eq!(visits_where_ended(1), visits_where_ended(0));
}
