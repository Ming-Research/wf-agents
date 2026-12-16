//! Opening the driver: on an empty store there is nothing to do; what it cannot go on from is refused with the fault
//! its documentation names; and a store that holds works gives exactly what was to be done and is not known as done.

use engine::Ask;
use rusqlite::{Connection, params};
use store::Storage;

use super::*;

/// Opens a driver on the file with these flows, through a store that does not fail.
fn open_with(db: &Db, flows: Vec<flow::Compiled>) -> Opened {
    let (store, _) = Failing::new(db.open());
    Driver::open(
        Box::new(store),
        flows,
        slots_of(SLOTS),
        None,
        driver::ToolWords::default(),
        Time(START),
        driver::Launch::new("test", &["claude"]),
    )
}

#[test]
fn an_empty_store_gives_nothing_to_do() {
    let db = Db::new();
    let (driver, todos) = open_with(&db, flows()).expect("the driver opens");
    assert_eq!(todos, vec![]);
    assert_eq!(driver.pending(), vec![]);
    assert_eq!(driver.works().count(), 0);
    assert_eq!(driver.fault(), None);
    // The flows it was given, in the order of their names.
    let names: Vec<&str> = driver.flows().map(|flow| flow.name.as_str()).collect();
    assert_eq!(names, ["judged", "plain", "short"]);
}

#[test]
fn two_flows_of_one_name_are_refused() {
    let db = Db::new();
    let opened = open_with(&db, vec![judged(), short(), judged()]);
    assert_eq!(opened.err(), Some(Fault::FlowTwice("judged".into())));
}

#[test]
fn a_block_the_driver_writes_that_is_no_choice_of_waiting_and_merged_is_refused() {
    for (values, is) in [("[\"yes\", \"no\"]", "yes"), ("[\"waiting\", \"done\"]", "done")] {
        let flow = r#"
            name = "odd"
            order = ["write", "merge"]
            [limits]
            runs = 2
            returns = 2
            calls = 3
            leaves = 3
            "#;
        let deps = format!("values = {values}\nfrom = \"dependencies\"\n");
        let ready = format!("says = \"Ready\"\nkind = \"all\"\nreads = [\"deps\"]\nis = \"{is}\"\n");
        let parts = [
            ("lines/main.toml", ""),
            ("blocks/deps.toml", deps.as_str()),
            ("blocks/text.toml", ""),
            ("tests/ready.toml", ready.as_str()),
        ];
        let write = "title = \"Write\"\nkind = \"agent\"\neffort = \"high\"\nline = \"main\"\ntask = \"Write the text.\"\n\
                     requires = { test = \"ready\" }\nwatches = [\"deps\"]\noutputs = [\"text\"]\nkinds = { deps = \"latest\" }\n";
        let merge = "title = \"Merge\"\nkind = \"engine\"\nact = \"merge\"\nwatches = [\"text\"]\n";
        let odd = compiled(flow, &parts, &[("write", write), ("merge", merge)]);
        let db = Db::new();
        let opened = open_with(&db, vec![judged(), odd]);
        let fault = Fault::NotDependencies {
            flow: "odd".into(),
            block: block("deps"),
        };
        assert_eq!(opened.err(), Some(fault), "the values {values}");
    }
}

#[test]
fn a_stored_work_whose_flow_was_not_given_is_refused() {
    let mut h = H::new();
    let (_, work) = h.add(new_item("the item", &[], "short"));
    let opened = open_with(&h.db, support::with_homes(vec![judged(), plain()]));
    let fault = Fault::NoSuchFlow {
        work,
        flow: "short".into(),
    };
    assert_eq!(opened.err(), Some(fault));
}

#[test]
fn a_store_holding_an_item_with_no_work_is_refused() {
    let mut h = H::new();
    h.add(new_item("a", &[], "judged"));
    let db = Connection::open(&h.db.path).expect("the database opens");
    db.execute("INSERT INTO items (title, added) VALUES ('b', ?1)", params![START])
        .expect("an item is added behind the driver's back");
    let opened = open_with(&h.db, support::with_homes(flows()));
    // The root of the project is the first item, the home of a the second, a the third.
    assert_eq!(opened.err(), Some(Fault::NotOneWork(ItemNumber(4))));
}

#[test]
fn a_store_holding_an_item_with_two_works_is_refused() {
    let mut h = H::new();
    h.add(new_item("a", &[], "judged"));
    h.add(new_item("b", &[], "judged"));
    let db = Connection::open(&h.db.path).expect("the database opens");
    db.execute(
        "INSERT INTO works (item, flow, added) VALUES (3, 'plain', ?1)",
        params![START],
    )
    .expect("a work is added behind the driver's back");
    let opened = open_with(&h.db, support::with_homes(flows()));
    assert_eq!(opened.err(), Some(Fault::NotOneWork(ItemNumber(3))));
}

fn reader(takes_slot: bool) -> H {
    let flow = compiled(
        "name = 'reader'\norder = ['read']\n[limits]\nruns = 2\nreturns = 2\ncalls = 3\nleaves = 3",
        &[("lines/main.toml", ""), START_BLOCK],
        &[(
            "read",
            &format!(
                r#"
                title = "Read"
                kind = "agent"
                line = "main"
                effort = "high"
                task = "Read."
                takes_slot = {takes_slot}
                watches = ["start"]
                kinds = {{ start = "latest" }}
                "#
            ),
        )],
    );
    let mut db = Db::new();
    db.results_not_kept.extend(["look".into(), "query".into()]);
    H::with_db(db, vec![flow], slots_of(SLOTS), None)
}

fn paused_with_read_results(takes_slot: bool) -> (H, WorkNumber, Vec<Todo>) {
    let mut h = reader(takes_slot);
    let (_, work) = h.add(new_item("two reads", &[], "reader"));
    h.let_on(work);
    let calls = h.returns(work, Came::asks(vec![tool("look"), tool("query")]));
    h.on(
        work,
        Event::Paused {
            by: Pauser::Person,
            why: None,
            waits_for: Vec::new(),
            batch: None,
            waits_on_owner: false,
        },
    );

    assert!(h.answer(work, read_halt(&calls[0])).is_empty());
    assert!(h.answer(work, read_halt(&calls[1])).is_empty());
    (h, work, calls)
}

fn recorded_round_with_read_results(takes_slot: bool) -> (H, WorkNumber, Vec<Todo>, Vec<Todo>) {
    let mut h = reader(takes_slot);
    let (_, work) = h.add_let_on(new_item("two reads", &[], "reader"));
    let reads = h.returns(work, Came::asks(vec![tool("look"), tool("query")]));
    assert!(h.answer(work, read_halt(&reads[0])).is_empty());
    let round = h.answer(work, read_halt(&reads[1]));
    assert_eq!(rounds(&round), [(work, "read".into(), 1)]);
    (h, work, reads, round)
}

fn read_halt(todo: &Todo) -> HaltId {
    match todo.effect {
        Effect::Halt { halt, .. } => halt,
        ref other => panic!("a read was expected: {other:?}"),
    }
}

#[test]
fn a_resumed_run_reissues_each_read_whose_result_is_still_missing() {
    let (mut h, work, calls) = paused_with_read_results(false);
    let [first, second] = calls.as_slice() else {
        panic!("the work asked for two reads: {calls:?}");
    };
    let (first_halt, second_halt) = (read_halt(first), read_halt(second));
    assert!(h.reopen().is_empty());
    let stored = h.reader.load(work).expect("the work loads after opening");
    for halt in [first_halt, second_halt] {
        assert!(stored.records.done_at(halt).is_some());
        assert!(!stored.results.contains_key(&halt));
    }

    assert_check_fails("given before the store holds", || h.given(std::slice::from_ref(first)));
    assert_eq!(h.let_on(work), calls);
    for omitted in &calls {
        let at = h
            .outstanding
            .iter()
            .position(|todo| todo == omitted)
            .expect("the read is outstanding");
        h.outstanding.remove(at);
        assert_check_fails("what is pending is not what was given", || h.check());
        h.outstanding.insert(at, omitted.clone());
    }
    // Test a duplicate in a fresh batch without using the already outstanding dispatch to establish it.
    h.outstanding.retain(|todo| todo != second);
    assert_check_fails("given twice in one batch", || {
        h.given(&[second.clone(), second.clone()])
    });
    let Effect::Halt {
        run,
        what: Halt::Asked(Ask::Tool { name, input }),
        ..
    } = &second.effect
    else {
        panic!("the second read was expected");
    };
    for (halt, run, name, input) in [
        (first_halt, *run, name.as_str(), input.as_str()),
        (second_halt, RunId(0), name.as_str(), input.as_str()),
        (second_halt, *run, "wrong tool", input.as_str()),
        (second_halt, *run, name.as_str(), "wrong input"),
    ] {
        let wrong = Todo {
            work,
            effect: Effect::Halt {
                halt,
                run,
                what: Halt::Asked(Ask::Tool {
                    name: name.into(),
                    input: input.into(),
                }),
            },
        };
        assert_check_fails("given before the store holds", || h.given(&[wrong]));
    }

    let after_first = h.on(
        work,
        Event::Done {
            halt: first_halt,
            result: "first read after opening".into(),
        },
    );
    assert_eq!(
        after_first.as_slice(),
        std::slice::from_ref(second),
        "only the still-missing read is given again"
    );
    let waiting = h.reader.load(work).expect("the waiting work loads");
    let run = waiting.records.started.last().expect("the run was started").run;
    assert_eq!(waiting.records.rounds_of(run).0, 0, "the first round still waits");
    assert_check_fails("given before the store holds", || h.given(std::slice::from_ref(first)));

    let ready = h.on(
        work,
        Event::Done {
            halt: second_halt,
            result: "second read after opening".into(),
        },
    );
    assert_eq!(rounds(&ready), [(work, "read".into(), 1)]);
    assert_eq!(h.round(work).3, Given::Results(vec![first_halt, second_halt]));
    assert!(
        h.on(
            work,
            Event::Done {
                halt: second_halt,
                result: "a later answer to the second read".into(),
            },
        )
        .is_empty()
    );
    let restored = h.d().work(work).expect("the work is held");
    assert_eq!(
        restored.work.result_text(first_halt).as_deref(),
        Some("first read after opening")
    );
    assert_eq!(
        restored.work.result_text(second_halt).as_deref(),
        Some("second read after opening")
    );
}

#[test]
fn a_restart_holds_outstanding_reads_until_the_work_is_let_on() {
    let (mut h, work, reads) = paused_with_read_results(false);
    assert!(h.reopen().is_empty());
    assert_eq!(h.let_on(work), reads);
    assert!(h.reopen().is_empty(), "the new process pauses the work");
    assert!(h.outstanding.is_empty(), "the old dispatches ended with the process");
    assert_check_fails("the store does not justify reissuing", || h.given_at_opening(&reads));
    assert_eq!(h.let_on(work), reads);

    let now = h.now();
    h.dm()
        .ask_to_stop(now, true, store::OnRestart::GoOn)
        .expect("the next start lets works go on");
    let reopened = h.reopen_with_the_works_going_on();
    assert_eq!(reopened, reads);
    assert_eq!(h.outstanding, reads, "only the new dispatches are outstanding");
    h.given_at_opening(&reopened[..1]);
    assert_check_fails("what is pending is not what was given", || h.check());
    h.given_at_opening(&reopened);
    h.check();
}

#[test]
fn a_pause_does_not_hide_a_missing_outstanding_read() {
    let (mut h, work, reads) = paused_with_read_results(false);
    assert!(h.reopen().is_empty());
    assert_eq!(h.let_on(work), reads);
    assert!(
        h.on(
            work,
            Event::Paused {
                by: Pauser::Person,
                why: None,
                waits_for: Vec::new(),
                batch: None,
                waits_on_owner: false,
            },
        )
        .is_empty()
    );
    assert_eq!(h.outstanding, reads);
    assert!(h.d().pending().is_empty(), "no recorded round needs redelivery");

    h.outstanding.remove(0);
    assert_check_fails("what is pending is not what was given", || h.check());
}

#[test]
fn opening_reissues_reads_before_the_first_round_takes_a_slot() {
    let (mut h, work, reads) = paused_with_read_results(true);
    assert!(h.set_slots(0).is_empty());
    assert!(h.reopen().is_empty());
    assert!(h.let_on(work).is_empty(), "the work has no slot");

    let now = h.now();
    h.dm()
        .ask_to_stop(now, true, store::OnRestart::GoOn)
        .expect("the next start lets works go on");
    h.slots.insert(PROJECT.into(), 1);
    assert_eq!(h.reopen_with_the_works_going_on(), reads);
    assert_eq!(h.outstanding, reads);
    let stored = h.reader.load(work).expect("the work loads after opening");
    let run = stored
        .records
        .started
        .last()
        .expect("the receiving run was started")
        .run;
    assert_eq!(stored.records.rounds_of(run).0, 0);
    assert_eq!(h.d().slots()[PROJECT].taken, 0, "no round has taken a slot yet");
}

#[test]
fn a_recorded_round_recovers_all_lost_reads_after_each_restart() {
    let (mut h, work, reads, round) = recorded_round_with_read_results(false);
    let (_, other) = h.add_let_on(new_item("an unrelated call", &[], "reader"));
    let other_calls = h.returns(other, Came::asks(vec![tool("search")]));
    assert_eq!(other_calls.len(), 1);
    let mut opening = reads.clone();
    opening.extend(other_calls.iter().cloned());
    let [first, second] = reads.as_slice() else {
        panic!("the round has results of two reads: {reads:?}");
    };
    let (first, second) = (read_halt(first), read_halt(second));
    let before = h.reader.load(work).expect("the work loads before opening");
    for halt in [first, second] {
        assert!(before.records.done_at(halt).is_some());
        assert!(!before.results.contains_key(&halt));
    }
    assert_eq!(h.reopen(), opening);

    // Feed altered copies of the opening batch to the shared checks.
    for omit in [0, reads.len()] {
        let mut incomplete = opening.clone();
        incomplete.remove(omit);
        h.given_at_opening(&incomplete);
        assert_check_fails("what is pending is not what was given", || h.check());
        h.given_at_opening(&opening);
    }
    let mut duplicate = opening.clone();
    duplicate.insert(1, reads[0].clone());
    assert_check_fails("given twice in one batch", || h.given_at_opening(&duplicate));
    h.given_at_opening(&opening);

    let mut premature = opening.clone();
    premature.extend(round.iter().cloned());
    h.given_at_opening(&premature);
    assert_check_fails("what is pending is not what was given", || h.check());
    h.given_at_opening(&opening);
    h.check();

    let answer = |h: &mut H, halt, result: &str| {
        h.on(
            work,
            Event::Done {
                halt,
                result: result.into(),
            },
        )
    };
    assert!(answer(&mut h, first, "first answer after opening").is_empty());
    assert_eq!(h.outstanding, opening[1..]);
    assert_check_fails("given before the store holds", || h.given(&reads[..1]));
    assert_eq!(h.reopen(), opening, "the first result was lost again");
    assert!(answer(&mut h, first, "first answer after reopening").is_empty());
    assert_eq!(answer(&mut h, second, "second answer after reopening"), round);
    let restored = h.d().work(work).expect("the work is held");
    assert_eq!(
        restored.work.result_text(first).as_deref(),
        Some("first answer after reopening")
    );
    assert_eq!(
        restored.work.result_text(second).as_deref(),
        Some("second answer after reopening")
    );
    let after = h.reader.load(work).expect("the work loads after recovery");
    assert_eq!(after.records.started, before.records.started);
    assert_eq!(after.records.rounds, before.records.rounds);
    assert_eq!(after.records.done, before.records.done);
    assert_eq!(after.given, before.given);
    assert_eq!(
        after.made_again.iter().map(|made| made.halt).collect::<Vec<_>>(),
        [first, first, second]
    );
    for halt in [first, second] {
        assert!(!after.results.contains_key(&halt), "the result stays in memory");
    }
    let mut pending = round.clone();
    pending.extend(other_calls);
    assert_eq!(sorted(&h.outstanding), sorted(&pending));
    assert_check_fails("given twice", || h.given(&round));
}

#[test]
fn stopping_a_round_waiting_for_reads_keeps_its_slot_until_it_ends() {
    let (mut h, work, reads, _) = recorded_round_with_read_results(true);
    let run = h.round(work).0;
    assert_eq!(h.reopen(), reads);
    assert_eq!(h.d().slots()[PROJECT].taken, 1);
    assert_eq!(
        h.on(work, Event::Cancelled { why: None }),
        [Todo {
            work,
            effect: Effect::Stop { run }
        }]
    );
    assert_eq!(h.d().slots()[PROJECT].taken, 1);
    let stopped = h.stops(work);
    assert!(h.released(stopped).is_empty());
    assert_eq!(h.d().slots()[PROJECT].taken, 0);
}

#[test]
fn cancelling_a_work_retires_its_reissued_reads() {
    let (mut h, work, reads) = paused_with_read_results(false);
    assert!(h.reopen().is_empty());
    assert_eq!(h.let_on(work), reads);
    let todos = h.on(work, Event::Cancelled { why: None });
    assert!(h.released(todos).is_empty());
    assert!(h.outstanding.is_empty());
    assert_check_fails("given before the store holds", || h.given(&reads));
}

#[test]
fn a_missing_or_changed_saved_result_fails_the_store_check() {
    let mut db = Db::new();
    db.results_not_kept.insert("look".into());
    let mut h = H::with_db(db, vec![plain()], slots_of(SLOTS), None);
    let (_, work) = h.add_let_on(new_item("read from outside", &[], "plain"));
    let calls = h.returns(work, Came::asks(vec![tool("look"), tool("search")]));
    let [look, search] = calls.as_slice() else {
        panic!("the work asked for two reads: {calls:?}");
    };
    let (halt, search) = (read_halt(look), read_halt(search));
    let result = "the result from outside";
    h.on(
        work,
        Event::Brought {
            halt,
            result: result.into(),
        },
    );
    h.answer(work, search);

    let db = Connection::open(&h.db.path).expect("the database opens");
    let changed = db
        .execute(
            "UPDATE results SET result = 'changed' WHERE work = ?1 AND halt = ?2",
            params![work.0, halt.0],
        )
        .expect("the saved result is changed");
    assert_eq!(changed, 1);
    h.verified.borrow_mut().remove(&work);
    assert_check_fails("the store holds otherwise than the driver of work", || h.check());
    let deleted = db
        .execute(
            "DELETE FROM results WHERE work = ?1 AND halt = ?2",
            params![work.0, halt.0],
        )
        .expect("the saved result is removed");
    assert_eq!(deleted, 1);
    assert_check_fails("the store holds otherwise than the driver of work", || h.check());
    db.execute(
        "INSERT INTO results (work, halt, result) VALUES (?1, ?2, ?3)",
        params![work.0, halt.0, result],
    )
    .expect("the saved result is restored");
    h.check();

    let ordinary = h.reader.load(work).expect("the work loads");
    let text = ordinary.result_text(search).expect("the search result is kept");
    let deleted = db
        .execute(
            "DELETE FROM results WHERE work = ?1 AND halt = ?2",
            params![work.0, search.0],
        )
        .expect("the saved search result is removed");
    assert_eq!(deleted, 1);
    h.verified.borrow_mut().remove(&work);
    assert_check_fails("the store holds otherwise than the driver of work", || h.check());
    db.execute(
        "INSERT INTO results (work, halt, result) VALUES (?1, ?2, ?3)",
        params![work.0, search.0, text.as_ref()],
    )
    .expect("the saved search result is restored");
    h.check();
}

#[test]
fn a_store_holding_works_gives_exactly_what_was_to_be_done_and_is_not_known_as_done() {
    let mut h = H::new();
    // These cases have no dependencies on each other, so they can share one paused parent.
    let (root, _) = h.add(H::root_new(support::PROJECT));
    let (parent, _) = h.add(H::home_new(support::PROJECT, root));
    let item = |title, flow| driver::NewItem {
        under: vec![parent],
        ..new_item(title, &[], flow)
    };
    // A work with a round under way.
    let (_, a) = h.add(item("a", "judged"));
    h.let_on(a);
    // A work resting at a call.
    let (_, b) = h.add(item("b", "judged"));
    h.let_on(b);
    let todos = h.returns(b, Came::asks(vec![tool("search")]));
    assert_eq!(todos.len(), 1);
    // A cancelled work whose round is still to be stopped.
    let (_, c) = h.add(item("c", "short"));
    h.let_on(c);
    h.on(c, Event::Cancelled { why: None });
    // A work whose cell waits for a tool's result, though a person wrote what runs it since.
    let (_, d) = h.add(item("d", "plain"));
    h.let_on(d);
    h.returns(d, Came::asks(vec![tool("search")]));
    h.on(d, wrote("request", Outsider::Person, None));
    // A work never let on, and a merged one.
    let (_, e) = h.add(item("e", "short"));
    let (_, f) = h.add(item("f", "plain"));
    h.let_on(f);
    h.through(f);
    let before = h.state();
    let pending = h.d().pending();
    let kinds: Vec<(WorkNumber, &str)> = (pending.iter())
        .map(|t| {
            let kind = match t.effect {
                Effect::Round { .. } => "round",
                Effect::Halt { .. } => "call",
                Effect::Stop { .. } => "stop",
                Effect::Withdraw { .. } => "withdraw",
                Effect::Release { .. } => "release",
                Effect::Ping { .. } => "ping",
                Effect::Tell { .. } => "tell",
            };
            (t.work, kind)
        })
        .collect();
    // The merged work's release is answered as it merges.
    let mut expected = vec![(a, "round"), (b, "call"), (c, "stop"), (d, "call")];
    expected.sort();
    let mut got = kinds.clone();
    got.sort();
    assert_eq!(got, expected, "{pending:?}");
    let todos = h.reopen();
    assert_eq!(todos, pending);
    // Works were going on: the driver paused each as it opened, in one batch, and holds otherwise nothing: of the
    // works, the three going on grew by their pauses, and the file by those, the batch, the moments of the works and the
    // launch of the engine that opened. The cancelled work, whose round is being stopped, has nothing to hold back and
    // is not paused.
    assert_eq!(h.d().paused_together().by_engine, 3);
    assert_eq!(h.d().paused_together().engine_since, Some(Time(h.clock)));
    let after = h.state();
    assert_eq!(after.items, before.items);
    assert_eq!(after.pending, before.pending);
    assert_eq!(after.fault, before.fault);
    for ((head, was), (_, now)) in before.works.iter().zip(&after.works) {
        let paused = [a, b, d].contains(&head.number);
        let pauses = was.records.pauses.len() + usize::from(paused);
        assert_eq!(
            now.records.pauses.len(),
            pauses,
            "work {} is paused once",
            head.number.0
        );
    }
    let more = appended(&before.file, &after.file);
    assert_eq!(
        more.keys().map(String::as_str).collect::<Vec<_>>(),
        ["launch_flows", "launches", "moments", "pause_batches", "pauses"],
        "{more:?}"
    );
    assert_eq!(more["launches"].len(), 1, "one launch for the opening");
    assert_eq!(
        more["pause_batches"].len(),
        1,
        "one batch for the works paused together"
    );
    assert_eq!(more["pauses"].len(), 3, "one pause for each work going on");
    // Never started by the owner, it has nothing new to run its first cell.
    assert!(matches!(h.decision(e), Decision::Stalled { .. }), "{:?}", h.decision(e));
    assert_eq!(h.decision(f), Decision::Ended(End::Merged));
    // Once the round of the cancelled work has stopped it has ended, and what it held is let go.
    assert!(matches!(h.decision(c), Decision::Busy { .. }), "{:?}", h.decision(c));
    let todos = h.stops(c);
    assert!(
        todos.iter().any(|t| matches!(t.effect, Effect::Release { .. })),
        "{todos:?}"
    );
    h.released(todos);
    assert_eq!(h.decision(c), Decision::Ended(End::Cancelled));
    assert_eq!(h.d().paused_together().by_engine, 3);
}

#[test]
fn a_store_that_fails_as_the_driver_opens_is_the_fault_and_opening_again_gives_what_is_pending() {
    // Two works going on, the second depending on the first's item.
    let going = || {
        let mut h = H::new();
        let (a, wa) = h.add(new_item("a", &[], "short"));
        let (_, wb) = h.add(new_item("b", &[a], "judged"));
        h.let_on(wa);
        h.let_on(wb);
        (h, wa, wb)
    };
    let (mut h, ..) = going();
    // How many calls a store is asked as the driver opens, the keeping of a batch of pauses among them.
    let (opened, calls) = open_on(&h.db, Time(h.clock));
    assert!(opened.is_ok());
    let ops = calls.lock().expect("the calls are noted").ops.clone();
    assert!(
        ops.contains(&Op::PauseBatch),
        "opening on works going on paused nothing: {ops:?}"
    );
    let n = ops.len();
    assert!(n >= 3, "opening asked the store only {n} times");
    for at in 1..=n {
        // What a failed opening wrote stays: each opening is tried on a store of its own, with the same works going on.
        let (mut h, wa, wb) = going();
        let pending = h.d().pending();
        // The drivers opened on the store pause the works in it beside the harness's, which is not the one tested.
        h.checking = false;
        let (store, calls) = Failing::new(h.db.open());
        calls.lock().expect("the calls are noted").plan = Plan::Fail {
            op: None,
            n: at,
            on: false,
        };
        let opened = Driver::open(
            Box::new(store),
            support::with_homes(flows()),
            slots_of(SLOTS),
            None,
            driver::ToolWords::default(),
            Time(h.clock),
            driver::Launch::new("test", &["claude"]),
        );
        assert_eq!(opened.err(), Some(Fault::Store(failure())), "the call {at} failed");
        let (store, _) = Failing::new(h.db.open());
        let (driver, todos) = Driver::open(
            Box::new(store),
            support::with_homes(flows()),
            slots_of(SLOTS),
            None,
            driver::ToolWords::default(),
            Time(h.clock),
            driver::Launch::new("test", &["claude"]),
        )
        .expect("the driver opens");
        assert_eq!(todos, pending, "opened after the call {at} failed");
        // Each work going on is paused by the engine, in the batch of the failed opening where it got so far, or in the
        // one of this: none is left going on, none is paused twice.
        assert_eq!(
            driver.paused_together().by_engine,
            2,
            "opened after the call {at} failed"
        );
        for number in [wa, wb] {
            let records = &driver.work(number).expect("the work").work.records;
            assert_eq!(
                records
                    .pauses
                    .iter()
                    .filter(|pause| pause.paused && pause.batch.is_some())
                    .count(),
                1,
                "work {} was paused once, opened after the call {at} failed",
                number.0
            );
        }
    }
    h.reopen();
    h.check();
}

/// A flow of a writer and the merge with these files of blocks beside the writer's text, the writer waiting on the
/// named test `ready` where `tests` declares it, and writing these outputs.
fn with_blocks(blocks: &[(&str, &str)], tests: &[(&str, &str)], requires: &str, outputs: &str) -> flow::Compiled {
    let flow = r#"
        name = "odd"
        order = ["write", "merge"]
        [limits]
        runs = 2
        returns = 2
        calls = 3
        leaves = 3
        "#;
    let parts = [&[("lines/main.toml", ""), ("blocks/text.toml", "")][..], blocks, tests].concat();
    // The named test it waits on, where it waits on one.
    let requires = if requires.is_empty() {
        String::new()
    } else {
        format!("requires = {{ test = {requires} }}\n")
    };
    let write = format!(
        "title = \"Write\"\nkind = \"agent\"\neffort = \"high\"\nline = \"main\"\ntask = \"Write the text.\"\n\
         {requires}watches = [\"deps\"]\noutputs = [{outputs}]\n[kinds]\ndeps = \"last_and_latest\"\n"
    );
    let merge = "title = \"Merge\"\nkind = \"engine\"\nact = \"merge\"\nwatches = [\"text\"]\n";
    compiled(flow, &parts, &[("write", write.as_str()), ("merge", merge)])
}

/// The named test that every item the work's item depends on has merged.
const READY: (&str, &str) = (
    "tests/ready.toml",
    "says = \"Ready\"\nkind = \"all\"\nreads = [\"deps\"]\nis = \"merged\"\n",
);

#[test]
fn a_flow_with_two_dependencies_blocks_is_refused() {
    let blocks = [
        (
            "blocks/deps.toml",
            "values = [\"waiting\", \"merged\"]\nfrom = \"dependencies\"\n",
        ),
        (
            "blocks/again.toml",
            "values = [\"waiting\", \"merged\"]\nfrom = \"dependencies\"\nshown = true\n",
        ),
    ];
    let odd = with_blocks(&blocks, &[READY], "\"ready\"", "\"text\"");
    let db = Db::new();
    let opened = open_with(&db, vec![judged(), odd]);
    assert_eq!(opened.err(), Some(Fault::DependenciesTwice { flow: "odd".into() }));
}

#[test]
fn a_dependencies_block_a_cell_may_write_or_that_lacks_a_value_is_refused() {
    let plain = [(
        "blocks/deps.toml",
        "values = [\"waiting\", \"merged\"]\nfrom = \"dependencies\"\n",
    )];
    let lacking = [(
        "blocks/deps.toml",
        "values = [\"waiting\", \"done\", \"merged-not\"]\nfrom = \"dependencies\"\n",
    )];
    let lacking_test = READY.1.replace("is = \"merged\"", "is = \"done\"");
    let none = [("blocks/deps.toml", "from = \"dependencies\"\n")];
    let cases = [
        (
            "a cell writes it",
            // A cell's precondition may not read what the cell writes: here the cell reads the block as an input.
            with_blocks(&plain, &[], "", "\"text\", \"deps\""),
        ),
        (
            "it lacks the value merged",
            with_blocks(
                &lacking,
                &[("tests/ready.toml", lacking_test.as_str())],
                "\"ready\"",
                "\"text\"",
            ),
        ),
        ("it is no choice", with_blocks(&none, &[], "", "\"text\"")),
    ];
    for (why, odd) in cases {
        let db = Db::new();
        let opened = open_with(&db, vec![judged(), odd]);
        let fault = Fault::NotDependencies {
            flow: "odd".into(),
            block: block("deps"),
        };
        assert_eq!(opened.err(), Some(fault), "{why}");
    }
}

/// Makes the records of the work faulty behind the driver's back: an entry at the place of its first, the pause.
fn fault_behind_the_back(db: &Db, work: WorkNumber, cell: &str) {
    let conn = Connection::open(&db.path).expect("the database opens");
    let changed = conn
        .execute(
            "INSERT INTO let_go (work, at, cell) VALUES (?1, 1, ?2)",
            params![work.0, cell],
        )
        .expect("an entry is added behind the driver's back");
    assert_eq!(changed, 1);
}

#[test]
fn a_work_whose_records_are_at_fault_is_written_nothing_and_given_nothing_while_the_others_go_on() {
    let mut h = H::new();
    let (a, wa) = h.add(new_item("a", &[], "plain"));
    let (_, wb) = h.add(new_item("b", &[a], "short"));
    h.let_on(wa);
    fault_behind_the_back(&h.db, wb, "draft");
    h.faulty.insert(wb);
    let stored = h.reader.load(wb).expect("the work loads");
    let todos = h.restart();
    // Opening wrote nothing to it and gives nothing for it; it shows that its records are at fault.
    assert_eq!(rounds(&todos), [(wa, "write".to_string(), 1)]);
    assert_eq!(h.reader.load(wb).expect("the work loads"), stored);
    assert!(matches!(h.decision(wb), Decision::Fault(_)), "{:?}", h.decision(wb));
    // The other work goes on to its merge; the item the faulty one depends on merging writes it nothing either.
    let todos = h.through(wa);
    assert_eq!(todos, vec![]);
    assert_eq!(h.reader.load(wb).expect("the work loads"), stored);
    assert_eq!(h.dependencies(wb).as_deref(), Some(driver::WAITING));
}

#[test]
fn a_work_at_fault_with_a_round_under_way_is_given_that_round_again_as_the_driver_opens() {
    // What the documentation leaves open, stated as the driver does it: a work whose records are at fault is not
    // looked at on opening, and what was to be done for it and is not known as done is still given, as it is worked
    // out from its records.
    let mut h = H::new();
    let (_, wa) = h.add(new_item("a", &[], "plain"));
    h.let_on(wa);
    let given = h.d().pending();
    fault_behind_the_back(&h.db, wa, "write");
    h.faulty.insert(wa);
    let todos = h.reopen();
    assert!(matches!(h.decision(wa), Decision::Fault(_)));
    assert_eq!(todos, given);
}

#[test]
fn a_round_that_takes_a_slot_reissues_each_missing_read_once_per_batch() {
    let mut db = Db::new();
    db.results_not_kept.insert("query".into());
    let mut h = H::with_db(db, vec![plain()], slots_of(SLOTS), None);
    let (_, work) = h.add(new_item("two queries", &[], "plain"));
    h.let_on(work);
    let calls = h.returns(
        work,
        Came::asks(vec![
            Ask::Tool {
                name: "query".into(),
                input: r#"{"sql":"SELECT 1"}"#.into(),
            },
            Ask::Tool {
                name: "query".into(),
                input: r#"{"sql":"SELECT 2"}"#.into(),
            },
        ]),
    );
    let [
        Todo {
            effect: Effect::Halt { halt: first, .. },
            ..
        },
        Todo {
            effect: Effect::Halt { halt: second, .. },
            ..
        },
    ] = calls.as_slice()
    else {
        panic!("the work asked for two queries: {calls:?}");
    };
    assert_ne!(first, second);
    h.on(
        work,
        Event::Paused {
            by: Pauser::Person,
            why: None,
            waits_for: Vec::new(),
            batch: None,
            waits_on_owner: false,
        },
    );

    // These results are held in memory, so compare the driver's batches and the saved work directly.
    h.checking = false;
    assert!(h.answer(work, *first).is_empty());
    assert!(h.answer(work, *second).is_empty());
    assert!(h.reopen().is_empty());
    let stored = h.reader.load(work).expect("the work loads after opening");
    for halt in [*first, *second] {
        assert!(stored.records.done_at(halt).is_some());
        assert!(!stored.results.contains_key(&halt));
    }
    let happened = |h: &mut H, event| {
        let now = h.now();
        h.dm().happened(now, work, event).expect("the driver takes the event")
    };
    let resumed = happened(&mut h, Event::Resumed);
    let after_first = happened(
        &mut h,
        Event::Done {
            halt: *first,
            result: "first query after opening".into(),
        },
    );
    assert_eq!(
        (resumed.as_slice(), after_first.as_slice()),
        (calls.as_slice(), &calls[1..]),
        "resume must give both queries once and the first answer must give only the second query once"
    );
    let now = h.now();
    let after_slots = h
        .dm()
        .set_slots(now, PROJECT, SLOTS + 1)
        .expect("the driver gives away the free slots");
    assert_eq!(
        after_slots.as_slice(),
        &calls[1..],
        "the scheduler can give the still-missing query on its own"
    );

    let ready = happened(
        &mut h,
        Event::Done {
            halt: *second,
            result: "second query after opening".into(),
        },
    );
    let [
        Todo {
            work: round_work,
            effect: Effect::Round {
                cell, number, given, ..
            },
        },
    ] = ready.as_slice()
    else {
        panic!("the last answer starts exactly one round: {ready:?}");
    };
    assert_eq!((*round_work, cell.as_str(), *number), (work, "write", 1));
    assert_eq!(given, &Given::Results(vec![*first, *second]));
    let restored = h.d().work(work).expect("the work is held");
    assert_eq!(
        restored.work.result_text(*first).as_deref(),
        Some("first query after opening")
    );
    assert_eq!(
        restored.work.result_text(*second).as_deref(),
        Some("second query after opening")
    );

    assert!(
        happened(
            &mut h,
            Event::Done {
                halt: *second,
                result: "a late answer to the second query".into(),
            },
        )
        .is_empty()
    );
    let restored = h.d().work(work).expect("the work is held");
    assert_eq!(
        restored.work.result_text(*second).as_deref(),
        Some("second query after opening")
    );
}

#[test]
fn resuming_two_works_reissues_both_reads_with_the_same_halt_id() {
    let mut db = Db::new();
    db.results_not_kept.insert("query".into());
    let mut h = H::with_db(db, vec![plain()], slots_of(2), None);
    let mut original = |title, input: &str| {
        let (_, work) = h.add(new_item(title, &[], "plain"));
        h.let_on(work);
        let calls = h.returns(
            work,
            Came::asks(vec![Ask::Tool {
                name: "query".into(),
                input: input.into(),
            }]),
        );
        let [
            call @ Todo {
                effect: Effect::Halt { halt, .. },
                ..
            },
        ] = calls.as_slice()
        else {
            panic!("{title} asked for one query: {calls:?}");
        };
        assert_eq!(call.work, work);
        h.on(
            work,
            Event::Paused {
                by: Pauser::Person,
                why: None,
                waits_for: Vec::new(),
                batch: None,
                waits_on_owner: false,
            },
        );
        (call.clone(), *halt)
    };
    let (first, halt) = original("first query", r#"{"sql":"SELECT 1"}"#);
    let (second, second_halt) = original("second query", r#"{"sql":"SELECT 2"}"#);
    assert_ne!(first.work, second.work);
    assert_eq!(halt, second_halt, "halt IDs are local to each work");

    // Work with the driver's batches directly while results are held only in memory.
    h.checking = false;
    for work in [first.work, second.work] {
        assert!(h.answer(work, halt).is_empty());
    }
    assert!(h.reopen().is_empty());

    let resume = |h: &mut H, work| {
        let now = h.now();
        h.dm().happened(now, work, Event::Resumed).expect("the work resumes")
    };
    let _ = resume(&mut h, first.work);
    let both = resume(&mut h, second.work);
    // The second work resumes while the first still needs its result. Keep the second work's
    // query from the resume and the first work's query from the scheduler, in that order.
    assert_eq!(
        both,
        [second, first],
        "both works need their original query once in this batch"
    );
}
