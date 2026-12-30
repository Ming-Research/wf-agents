//! A work saved after each thing that happens loads back, in a store opened anew on the same file, as it was.

use decide::Pauser;
use decide::run::Limit;
use engine::{Back, Given, Halt};

use super::*;

#[test]
fn a_work_saved_after_each_thing_that_happens_loads_back_as_it_was_with_an_entry_of_every_kind() {
    let mut d = Driver::saved();
    // The driver saves and loads back after each event, and compares.
    reopened_after(&mut d);
    // The owner and the architect say something in the item's talk.
    for (who, after, text) in [
        (store::Who::Owner, 0, "Why was it cancelled?"),
        (store::Who::Architect, 1, "It was joined into another."),
    ] {
        d.on(Event::Talked {
            to: if who == work::talk::Who::Owner {
                work::talk::Who::Architect
            } else {
                work::talk::Who::Owner
            },
            who,
            after,
            text: text.to_string(),
        });
    }
    let w = &d.work;
    let r = &w.records;

    let given: Vec<&Given> = w.given.values().collect();
    assert!(given.iter().any(|g| matches!(g, Given::Task)), "no task");
    assert!(given.iter().any(|g| matches!(g, Given::Results(_))), "no results");
    assert!(
        given.iter().any(|g| matches!(g, Given::SentBack(_))),
        "nothing sent back"
    );
    let back: Vec<&Back> = w.back.values().map(|b| &**b).collect();
    assert!(
        back.iter()
            .any(|b| matches!(b, Back::Returned { asks, .. } if !asks.is_empty())),
        "nothing asked"
    );
    assert!(
        back.iter()
            .any(|b| matches!(b, Back::Returned { handed, .. } if !handed.is_empty())),
        "nothing handed in"
    );
    assert!(back.iter().any(|b| matches!(b, Back::Failed { .. })), "nothing failed");
    assert!(
        (r.pauses.iter()).any(|p| p.by == Pauser::Engine && p.why.is_some()),
        "no pause of the engine's with its reason"
    );
    assert!(
        (r.pauses.iter()).any(|p| p.paused && p.by == Pauser::Person && !p.waits_for.is_empty()),
        "no person's pause with the items it waits for"
    );
    assert!((r.pauses.iter()).any(|p| !p.paused && p.why.is_none()), "no letting on");

    assert_eq!(w.sessions.len(), 2, "the sessions begun");
    let pulls: Vec<(u64, &str)> = w.pulls.iter().map(|p| (p.number, p.url.as_str())).collect();
    assert_eq!(
        pulls,
        [(41, "https://github.com/o/r/pull/41")],
        "the pull request found"
    );
    assert_eq!(
        w.timed.len(),
        2,
        "the run's times, read twice and kept once, and the same asking's other workflow beside it"
    );
    let reading = &w.timed[0].reading;
    assert_eq!(reading.source, work::Source::Full);
    assert_eq!(reading.workflow, "ci.yml");
    assert_eq!(
        (w.timed[1].reading.workflow.as_str(), w.timed[1].reading.asking.as_str()),
        ("slow.yml", "run/1/round/1"),
        "the other workflow's run, of the same asking"
    );
    let jobs: Vec<(&str, Option<u64>)> = reading.jobs.iter().map(|j| (j.name.as_str(), j.millis)).collect();
    assert_eq!(
        jobs,
        [("lint", Some(7_000)), ("test 1 of 3", Some(61_000))],
        "its jobs, by name"
    );
    let tests: Vec<(&str, bool, Option<u64>)> = (reading.tests.iter())
        .map(|t| (t.test.name, t.passed, t.millis))
        .collect();
    assert_eq!(
        tests,
        [
            ("tools::tests::a", true, Some(120)),
            ("tools::tests::b", false, Some(2_500))
        ],
        "its tests, by name"
    );
    assert_eq!(w.ran.len(), 2, "the tries and what they ran on");
    assert!(
        w.spent
            .values()
            .any(|s| s.context_tokens.is_some() && s.compactions > 0),
        "no context kept"
    );
    assert!(
        w.spent.values().any(|s| s.context_tokens.is_none()),
        "no round of no known context"
    );

    let calls: Vec<&Halt> = w.halts.values().collect();
    let kinds = [
        calls.iter().any(|c| matches!(c, Halt::Asked(Ask::Tool { .. }))),
        calls.iter().any(|c| matches!(c, Halt::Asked(Ask::Person { .. }))),
        calls.contains(&&Halt::AtLimit(Limit::Returns { sent_back: 2 })),
    ];
    assert_eq!(kinds, [true; 3], "a kind of call is missing: {calls:?}");
    assert!(r.halted.iter().any(|c| c.on.is_none()), "no call the engine makes");
    assert!(
        r.halted.iter().any(|c| c.on == Some(Who::Owner)),
        "no call on the owner"
    );
    assert_eq!(r.done.len(), w.results.len());
    assert!(
        w.results.values().any(|v| &*v.read().expect("held") == "withdrawn"),
        "no call withdrawn"
    );

    let every = [
        (Outsider::Person, false),
        (Outsider::Person, true),
        (Outsider::Outside, false),
        (Outsider::Outside, true),
    ];
    for (by, valued) in every {
        assert!(
            (r.written.iter()).any(|e| e.by == by && e.value.is_some() == valued),
            "no write by {by:?} with a value: {valued}"
        );
    }

    assert!(r.finished.len() >= 3, "too few runs finished: {:?}", r.finished);
    assert!(
        (r.finished.iter()).any(|f| f.writes.iter().any(|w| w.value.is_some())),
        "no run wrote a choice"
    );
    // A run is abandoned only as its cell is skipped, a round is stopped, or the work is cancelled: here once.
    assert!(!r.abandoned.is_empty(), "no run abandoned: {:?}", r.abandoned);
    assert_eq!(r.let_go.len(), 1);
    assert_eq!(
        (r.follows.len(), r.clears.len()),
        (1, 1),
        "the owner's follow and clear of the text"
    );
    assert_eq!(w.talked.len(), 2, "the owner's message and the architect's answer");
    // The engine's pause with a person's over it and its letting on, then the engine's pause for the round that failed
    // and its letting on: a work reopened is not paused.
    assert_eq!(
        r.pauses.iter().map(|p| p.paused).collect::<Vec<_>>(),
        [true, true, false, true, false]
    );
    assert!(r.cancelled().is_some());
    assert_eq!((r.cancels.len(), r.reopens.len(), r.releases.len()), (2, 1, 2));
    assert_eq!(
        (r.questions.len(), r.answers.len()),
        (1, 1),
        "the question and its answer"
    );
    assert_eq!(w.spent.len(), d.ended as usize, "a round's cost was not kept");
    assert_eq!(r.returned.len(), d.ended as usize);
    // Each round that began was given something, and each that ended came back with something: no round is under way
    // at the first cancel, a run that asks having ended with its round. The one under way at the second is stopped, and
    // what came back from it, its run abandoned, is dropped.
    assert_eq!(given.len(), r.rounds.len());
    assert_eq!(back.len() + 1, r.returned.len());
    // A content for each write, and for each finish that wrote something: a run that only asked writes nothing.
    let wrote = r.finished.iter().filter(|f| !f.writes.is_empty()).count();
    assert!(w.contents.len() >= r.written.len() + wrote);
    assert!(w.moments.len() > 20);
}

// What a try's program said its calls came to, with and without the tokens it thought, and a keep-warm ping of a line's
// session, one that ended and one that failed, are kept with the work and load back as they were, in a store opened
// anew after each. Fails where a field of them is not kept, or is kept of another try or ping. Milliseconds.
#[test]
fn what_a_try_measured_and_a_keep_warm_ping_load_back_as_they_were() {
    let mut d = Driver::saved();
    d.wrote("request", Outsider::Person, None);
    let (run, _) = d.under_way();
    for (attempt, thinking) in [(1, Some(13)), (2, None)] {
        let measures = work::Measures {
            input_tokens: 7 * attempt as u64,
            cache_read_tokens: 997,
            cache_written_tokens: 991,
            thinking_tokens: thinking,
            turns: 3,
            model_calls: 2,
            first_read: (attempt == 1).then_some(500),
            first_context: (attempt == 1).then_some(1_500),
            added: 89,
            compacted_first: attempt == 2,
            given: 83,
            before: [("model".to_string(), format!("m{attempt}"))].into(),
            received: attempt == 1,
            crossed: attempt == 2,
            priced: attempt == 1,
        };
        d.on(Event::Measured { run, attempt, measures });
    }
    for (session, failed) in [(0, None), (1, Some("the network".to_string()))] {
        let mut spent = d.spent();
        spent.took.uncounted = session == 1;
        d.on(Event::Pinged {
            line: "other".to_string(),
            session,
            spent,
            failed,
            on: None,
        });
    }
    // The round ends with tokens not all known, its cost told.
    let mut spent = d.spent();
    spent.took.uncounted = true;
    d.on(Event::Returned {
        run,
        came: hands_in(&[("text", None)]),
        spent,
    });
    let w = &d.work;
    assert_eq!(w.spent.values().map(|s| s.took.uncounted).collect::<Vec<_>>(), [true]);
    assert_eq!(
        w.pinged.iter().map(|p| p.spent.took.uncounted).collect::<Vec<_>>(),
        [false, true]
    );
    let tries: Vec<(usize, Option<u64>)> = (w.measured.iter())
        .map(|m| (m.attempt, m.measures.thinking_tokens))
        .collect();
    assert_eq!(tries, [(1, Some(13)), (2, None)]);
    let pings: Vec<(u32, Option<&str>)> = (w.pinged.iter()).map(|p| (p.session, p.failed.as_deref())).collect();
    assert_eq!(pings, [(0, None), (1, Some("the network"))]);
}

// Each try loads back with the agents' program it ran with, one try of another program beside one of `claude`, and the
// session id its program said loads back with the try that said it. Fails where the program or the id is not kept, or
// is kept of another try. Milliseconds, on a file of its own.
#[test]
fn a_try_loads_back_with_the_program_it_ran_with_and_the_session_id_its_program_said() {
    let mut d = Driver::saved();
    d.wrote("request", Outsider::Person, None);
    let (run, _) = d.under_way();
    for (attempt, program) in [(1, "claude"), (2, "another program")] {
        let on = engine::RanOn {
            program: program.to_string(),
            level: "2".to_string(),
            model: "a model".to_string(),
            effort: None,
            directory: None,
            account: None,
        };
        d.on(Event::Ran { run, attempt, on });
    }
    d.on(Event::SaidSession {
        run,
        attempt: 2,
        id: "the program's own id".to_string(),
    });
    let tries: Vec<(usize, &str)> = (d.work.ran.iter())
        .map(|r| (r.attempt, r.on.program.as_str()))
        .collect();
    assert_eq!(tries, [(1, "claude"), (2, "another program")]);
    let said: Vec<(RunId, usize, usize, &str)> = (d.work.said_sessions.iter())
        .map(|s| (s.run, s.round, s.attempt, s.id.as_str()))
        .collect();
    assert_eq!(said, [(run, 1, 2, "the program's own id")]);
}

#[test]
fn a_new_work_loads_with_nothing_kept_of_it() {
    let mut store = Store::in_memory().expect("the store opens");
    let work = first_work(&mut store);
    assert_eq!(store.load(work), Ok(Work::default()));
    store.save(work, &Work::default()).expect("nothing is saved");
    assert_eq!(store.load(work), Ok(Work::default()));
}

#[test]
fn a_write_said_to_a_cell_loads_back_said_to_it() {
    // As the owner's entry of the record of what is said is kept: with the cell the words were given to, beside a write
    // said to none.
    let mut store = Store::in_memory().expect("the store opens");
    let number = first_work(&mut store);
    let mut work = Work::default();
    for said_to in [Some("judge"), None] {
        let at = work.tick();
        (work.contents).insert(("discussion".into(), at), "The owner:\n\nShorter.".into());
        work.records.push_written(Written {
            block: "discussion".into(),
            by: Outsider::Outside,
            matters: true,
            value: None,
            said_to: said_to.map(Into::into),
            exchange: None,
            empty: false,
            at,
        });
        // Every entry has the time of the thing that happened it, as the engine keeps them.
        work.moments.push(Moment {
            from: at,
            at: Time(START),
            launch: None,
            applied: None,
        });
    }
    store.save(number, &work).expect("the work is saved");
    let loaded = store.load(number).expect("the work loads");
    let said: Vec<Option<&str>> = (loaded.records.written.iter())
        .map(|w| w.said_to.as_ref().map(|c| c.as_str()))
        .collect();
    assert_eq!(said, [Some("judge"), None]);
}

// A run that finished waiting for a block is kept with that block and loads back waiting for it. Well under a second
// alone, a store on disk; no other test holds the block a finished run waits for through the file.
#[test]
fn a_run_that_finished_waiting_for_a_block_loads_back_waiting_for_it() {
    let mut new = of_the_new_form();
    new.records.change_in_place(|r| {
        let last = r.finished.last_mut().expect("a finished run");
        last.waits_for = Some("main".into());
    });
    let db = Db::new();
    let mut store = db.open();
    first_work(&mut store);
    let (_, work) = store
        .add(
            &first("second", "2", &[]),
            "judged",
            Time(START),
            &Work::default(),
            Dependents::default(),
        )
        .expect("the item is added");
    store.save(work, &new).expect("the work is saved");
    let loaded = db.open().load(work).expect("it loads");
    let waits = loaded.records.finished.last().and_then(|f| f.waits_for.clone());
    assert_eq!(waits, Some("main".into()));
    assert_eq!(loaded, new);
}

// The names of the questions a finished run waits for load back as kept, left out, empty and named each as itself: what
// a wait that stands is read of. Well under a second alone, a store on disk.
#[test]
fn the_questions_a_finished_run_waits_for_load_back_left_out_empty_and_named_apart() {
    for names in [None, Some(Vec::new()), Some(vec!["way".to_string()])] {
        let mut new = of_the_new_form();
        new.records.change_in_place(|r| {
            let last = r.finished.last_mut().expect("a finished run");
            last.waits_for_questions = names.clone();
        });
        let db = Db::new();
        let mut store = db.open();
        first_work(&mut store);
        let (_, work) = store
            .add(
                &first("second", "2", &[]),
                "judged",
                Time(START),
                &Work::default(),
                Dependents::default(),
            )
            .expect("the item is added");
        store.save(work, &new).expect("the work is saved");
        let loaded = db.open().load(work).expect("it loads");
        let kept = (loaded.records.finished.last()).and_then(|f| f.waits_for_questions.clone());
        assert_eq!(kept, names);
    }
}

// A work loaded from the store has its records built whole from its rows, with no index kept, whatever index the work
// saved had: its first reading reads as records built whole from the same lists, building the whole index once and
// reading every entry. Fails where the load leaves the loaded records an index kept, of these records or of others,
// which their first reading would take again.
#[test]
fn a_work_loaded_is_read_first_as_records_with_no_index_kept() {
    let new = of_the_new_form();
    // The work saved is read, so that it has an index kept.
    new.records.open_runs();
    let db = Db::new();
    let mut store = db.open();
    first_work(&mut store);
    let (_, work) = store
        .add(
            &first("second", "2", &[]),
            "judged",
            Time(START),
            &Work::default(),
            Dependents::default(),
        )
        .expect("the item is added");
    store.save(work, &new).expect("the work is saved");
    let loaded = db.open().load(work).expect("it loads");
    let read_first = |records: &decide::Records| {
        let (built, read) = (decide::indexes_built(), decide::entries_read());
        let open = records.open_runs();
        (open, decide::indexes_built() - built, decide::entries_read() - read)
    };
    let built_whole = read_first(&decide::Records::from((*new.records).clone()));
    assert_eq!(built_whole.1, 1, "records built whole build their index once");
    assert_eq!(read_first(&loaded.records), built_whole);
}

// The reasons a return gave for the files of the project's expected values, each with the change it was given for, are
// kept with the return and load back as they were. Fails where the store drops them: a later return would then be sent
// back for a reason already given.
#[test]
fn the_reasons_a_return_gave_for_expected_files_are_kept_with_it_and_load_back() {
    let mut new = of_the_new_form();
    // What came back of the round is taken out and put in again otherwise: a key is inserted once.
    new.back.remove(&(RunId(1), 1));
    new.back.insert(
        (RunId(1), 1),
        std::sync::Arc::new(Back::Returned {
            dealt_with: vec![],
            handed: vec![],
            asks: vec![],
            found: vec![],
            said: Default::default(),
            engine: vec![],
            waits_for: None,
            read: vec![],
            seen: vec![],
            protected_reasons: Default::default(),
            expected: BTreeMap::from([(
                "data/a.txt".to_string(),
                work::Explained {
                    why: "The plan says two.".to_string(),
                    told: "{\"lines\":\"1\"}".to_string(),
                    worktree: None,
                },
            )]),
            branch_tree: None,
        }),
    );
    let db = Db::new();
    let mut store = db.open();
    first_work(&mut store);
    let (_, work) = store
        .add(
            &first("second", "2", &[]),
            "judged",
            Time(START),
            &Work::default(),
            Dependents::default(),
        )
        .expect("the item is added");
    store.save(work, &new).expect("the work is saved");
    let loaded = db.open().load(work).expect("it loads");
    assert_eq!(loaded, new);
}

// A question kept while questions said whether the option taken goes into the design tree holds that mark in its row,
// marked or not: it loads back as the question alone, and the work saved again leaves the row as it was kept. Well under
// a second alone, a store on disk; no other test reads a question that holds more than questions say now.
#[test]
fn a_question_kept_with_its_tree_mark_loads_back_without_it_and_its_row_stays_as_kept() {
    let asked = |name: &str| engine::Question::Asked {
        name: name.to_string(),
        waits: true,
        recommends: None,
        ask: format!("Which way, {name}?"),
        options: vec![engine::Way {
            does: "the short way".to_string(),
            follows: "less to read".to_string(),
        }],
        about: None,
        reasons: BTreeMap::new(),
    };
    let mut new = of_the_new_form();
    // What came back of the round is taken out and put in again otherwise: a key is inserted once.
    new.back.remove(&(RunId(1), 1));
    new.back.insert(
        (RunId(1), 1),
        std::sync::Arc::new(Back::Returned {
            dealt_with: vec![],
            handed: vec![],
            asks: vec![],
            found: vec![],
            said: Box::new(work::Said {
                questions: vec![asked("marked"), asked("marked_not"), asked("unmarked")],
                observations: vec![],
                waits_for_questions: None,
            }),
            engine: vec![],
            waits_for: None,
            read: vec![],
            seen: vec![],
            protected_reasons: Default::default(),
            expected: BTreeMap::new(),
            branch_tree: None,
        }),
    );
    let db = Db::new();
    let mut store = db.open();
    first_work(&mut store);
    let (_, work) = store
        .add(
            &first("second", "2", &[]),
            "judged",
            Time(START),
            &Work::default(),
            Dependents::default(),
        )
        .expect("the item is added");
    store.save(work, &new).expect("the work is saved");
    let row = |kept: &Connection| -> String {
        kept.query_row(
            "SELECT back FROM back WHERE work = ?1 AND run = 1 AND round = 1",
            [work.0],
            |row| row.get(0),
        )
        .expect("the row of the return")
    };
    let kept = Connection::open(&db.path).expect("the database opens");
    let mut then = row(&kept);
    for (name, mark) in [("marked", "true"), ("marked_not", "false")] {
        let now = format!(r#""name":"{name}","waits":true,"#);
        assert!(then.contains(&now), "{then}");
        then = then.replace(&now, &format!(r#"{now}"tree":{mark},"#));
    }
    kept.execute(
        "UPDATE back SET back = ?1 WHERE work = ?2 AND run = 1 AND round = 1",
        rusqlite::params![then, work.0],
    )
    .expect("the row is changed");
    assert_eq!(db.open().load(work).expect("it loads"), new);
    db.open().save(work, &new).expect("the work is saved again");
    assert_eq!(row(&kept), then);
}

#[test]
fn runs_of_the_new_form_load_back_with_what_they_dealt_with_what_was_put_in_and_what_filled_their_sessions() {
    let new = of_the_new_form();
    // They are records a work can have.
    let flow = judged();
    let decision = decide::decide(&flow.flow, &new.records);
    assert!(!matches!(decision, decide::Decision::Fault(_)), "{decision:?}");
    assert_eq!(work::filled::check(&new), Ok(()));
    let mut d = Driver::new();
    history(&mut d);
    let db = Db::new();
    let mut store = db.open();
    let before = first_work(&mut store);
    let (_, work) = store
        .add(
            &first("second", "2", &[]),
            "judged",
            Time(START),
            &Work::default(),
            Dependents::default(),
        )
        .expect("the item is added");
    store.save(before, &d.work).expect("the work is saved");
    store.save(work, &new).expect("the work is saved");
    let opened = db.open();
    assert_eq!(opened.load(work), Ok(new.clone()));
    assert_eq!(opened.load(before), Ok(d.work.clone()));

    // In the file, every run the engine finished says what it dealt with, and so does each of the new form, some naming
    // nothing.
    let rows = dump(&db.path);
    let of = |n: WorkNumber| move |row: &&Vec<String>| row[0] == format!("Integer({})", n.0);
    let dealt = |n: WorkNumber| -> Vec<String> {
        rows["finished"]
            .iter()
            .filter(of(n))
            .map(|row| row[3].clone())
            .collect()
    };
    assert!(dealt(before).iter().all(|v| v != "Null"));
    // The line of calls a round was given is kept with its end, in three columns that are null together.
    let lines: Vec<String> = (rows["returned"].iter().filter(of(work)))
        .filter(|row| row[3] != "Null")
        .map(|row| row[3..6].join(","))
        .collect();
    assert_eq!(lines, ["Integer(7),Integer(31),Integer(1)"]);
    assert!(
        rows["returned"]
            .iter()
            .filter(of(work))
            .all(|row| (row[3] == "Null") == (row[4] == "Null"))
    );
    let mut said = dealt(work);
    said.sort();
    let mut expected = [
        r#"Text("[\"request\"]")"#,
        r#"Text("[]")"#,
        r#"Text("[]")"#,
        r#"Text("[\"request\",\"opinions\"]")"#,
    ];
    expected.sort();
    assert_eq!(said, expected);
    // A version handed in as changing nothing in meaning is kept as a change that does not matter, as one was before.
    let mattering: Vec<&str> = (rows["writes"].iter().filter(of(work)))
        .filter(|row| row[3] == r#"Text("text")"#)
        .map(|row| row[4].as_str())
        .collect();
    assert_eq!(mattering, ["Integer(1)", "Integer(0)"]);
    assert_eq!(rows["put_in"].len(), 1);
    assert_eq!(rows["hurried"].len(), 1);
    assert_eq!(rows["held"].len(), 1, "the call held until a wait of the engine's");
    assert_eq!(d.work.records.held[0].obstacle, decide::Obstacle::Limit);
    // Each try that was filled, the round tried twice among them.
    assert_eq!(rows["filled"].len(), 5);
    assert!(new.filled.iter().any(|f| f.attempt == 2));
}

// A reason a return was sent back for was kept under the name it had then (`NotATrigger`, now `NotWatched`): a work kept
// before is read with the name it has now, and what is kept of it is not changed by reading it.
#[test]
fn a_reason_a_return_was_sent_back_for_that_was_kept_under_its_earlier_name_loads_under_its_name_now() {
    use decide::run::Unmet;
    let db = Db::new();
    let mut store = db.open();
    let number = first_work(&mut store);
    let mut d = Driver::new();
    reopened_after(&mut d);
    let (&(run, round), _) = (d.work.given.iter())
        .find(|(_, given)| matches!(given, Given::SentBack(_)))
        .expect("a round that was sent back");
    store.save(number, &d.work).expect("the work is saved");
    let now = Given::SentBack(vec![Unmet::NotWatched {
        name: "opinions".to_string(),
    }]);
    let then = serde_json::to_string(&now)
        .expect("it is JSON")
        .replace("NotWatched", "NotATrigger");
    assert!(then.contains("NotATrigger"), "{then}");
    let kept = Connection::open(&db.path).expect("the database opens");
    let changed = kept
        .execute(
            "UPDATE given SET given = ?1 WHERE work = ?2 AND run = ?3 AND round = ?4",
            rusqlite::params![then, number.0, run.0, round],
        )
        .expect("the row is changed");
    assert_eq!(changed, 1);
    let loaded = db.open().load(number).expect("the work loads");
    assert_eq!(loaded.given.get(&(run, round)), Some(&now));
}

// A reason a return was sent back for was kept before it named the blocks it is about: a work kept before reads it
// as it was, naming none, and one kept with them reads back as written (records are only added to, so those of before
// are read all the same).
#[test]
fn a_reason_kept_before_it_named_its_blocks_reads_back_naming_none_and_one_kept_with_them_as_written() {
    use decide::run::Unmet;
    let entry: Unmet = serde_json::from_str(r#"{"NotAnEntry":{"line":"principle x"}}"#).expect("a reason kept before");
    assert_eq!(
        entry,
        Unmet::NotAnEntry {
            block: None,
            line: "principle x".to_string(),
        }
    );
    let tree: Unmet = serde_json::from_str(r#"{"TreeUnchanged":{"name":"which"}}"#).expect("a reason kept before");
    assert_eq!(
        tree,
        Unmet::TreeUnchanged {
            name: "which".to_string(),
            blocks: Vec::new(),
        }
    );
    let named = Unmet::NotAnEntry {
        block: Some("tree_entries".into()),
        line: "principle x".to_string(),
    };
    let kept = serde_json::to_string(&named).expect("it is JSON");
    assert_eq!(serde_json::from_str::<Unmet>(&kept).expect("it reads"), named);
}

// The cause of a run's start that names the halts whose results the run is given was kept under the key `calls`: a work
// kept before reads it as its halts, and what the engine writes now is kept under `halts` (records are only added to, so
// those of before are read all the same).
#[test]
fn a_cause_kept_with_its_halts_under_the_key_calls_reads_as_its_halts_and_is_written_under_halts() {
    use decide::{Cause, HaltId};
    let before: Cause = serde_json::from_str(r#"{"Results":{"calls":[1,2]}}"#).expect("a cause kept before");
    let now = Cause::Results {
        halts: vec![HaltId(1), HaltId(2)],
    };
    assert_eq!(before, now);
    let kept = serde_json::to_string(&now).expect("it is JSON");
    assert_eq!(kept, r#"{"Results":{"halts":[1,2]}}"#);
    assert_eq!(serde_json::from_str::<Cause>(&kept).expect("it reads"), now);
}

// The kind of failure of a round that names what came back could not be read was kept as `unread`: a round kept before
// reads it as `Unreadable`, and what the engine writes now is `unreadable` (records are only added to, so those of before
// are read all the same).
#[test]
fn a_failure_kept_as_unread_reads_as_unreadable_and_is_written_as_unreadable() {
    use decide::run::Failure;
    let before: Failure = serde_json::from_str(r#""unread""#).expect("a failure kept before");
    assert_eq!(before, Failure::Unreadable);
    let kept = serde_json::to_string(&Failure::Unreadable).expect("it is JSON");
    assert_eq!(kept, r#""unreadable""#);
    assert_eq!(
        serde_json::from_str::<Failure>(&kept).expect("it reads"),
        Failure::Unreadable
    );
}

// A reason of `unanswered` kept before it named the blocks the act reads reads back naming none; a return kept before the
// carrier saw what a held branch holds reads back having seen nothing, and one kept with it, in the shape of what it
// read, reads back as written (records are only added to, so those of before are read all the same).
#[test]
fn a_return_and_its_reason_kept_before_a_held_branch_was_looked_at_read_back_with_none() {
    use decide::run::Unmet;
    let before: Unmet = serde_json::from_str(r#"{"Unanswered":{"block":"check"}}"#).expect("a reason kept before");
    assert_eq!(
        before,
        Unmet::Unanswered {
            block: "check".into(),
            runs: Vec::new(),
        }
    );
    let named = Unmet::Unanswered {
        block: "check".into(),
        runs: vec!["head".into(), "main".into()],
    };
    let kept = serde_json::to_string(&named).expect("it is JSON");
    assert_eq!(serde_json::from_str::<Unmet>(&kept).expect("it reads"), named);

    let old: Back =
        serde_json::from_str(r#"{"Returned":{"dealt_with":[],"handed":[],"asks":[]}}"#).expect("a return kept before");
    assert!(matches!(
        &old,
        Back::Returned { seen, read, protected_reasons, .. }
            if seen.is_empty() && read.is_empty() && protected_reasons.is_empty()
    ));
    let seen = engine::Handed {
        block: "head".into(),
        content: "c2".to_string(),
        matters: true,
        value: None,
    };
    let returned = |seen: Vec<engine::Handed>| Back::Returned {
        dealt_with: Vec::new(),
        handed: Vec::new(),
        asks: Vec::new(),
        found: Vec::new(),
        said: Default::default(),
        engine: Vec::new(),
        waits_for: None,
        read: Vec::new(),
        seen: work::Handed::all_held(seen),
        protected_reasons: Default::default(),
        expected: BTreeMap::new(),
        branch_tree: None,
    };
    let saw = returned(vec![seen]);
    let kept = serde_json::to_string(&saw).expect("it is JSON");
    assert_eq!(serde_json::from_str::<Back>(&kept).expect("it reads"), saw);
    let kept = serde_json::to_string(&returned(Vec::new())).expect("it is JSON");
    assert!(
        !kept.contains("seen"),
        "a return that saw nothing keeps no field of it: {kept}"
    );
    assert!(
        !kept.contains("protected_reasons"),
        "a return that gave no reason keeps no field of it: {kept}"
    );
    assert!(
        !kept.contains("branch_tree"),
        "a return with no tree of the branch keeps no field of it, and reads back as one kept before: {kept}"
    );
}

// A failed round that the host only kept from running for now is kept with what kept it and when it may be asked again,
// beside its kind, which stays a plain word in the file; one kept before it said so has none and reads back as it was
// (records are only added to, so those of before are read all the same).
#[test]
fn a_round_the_host_kept_from_running_keeps_what_kept_it_and_one_kept_before_reads_back_with_none() {
    use decide::run::Failure;
    use decide::{Hindrance, Obstacle, Retry};
    let kept = Hindrance {
        obstacle: Obstacle::Limit,
        retry: Some(Retry::In(3600)),
    };
    let mut d = Driver::saved();
    d.wrote("request", Outsider::Person, None);
    let (run, _) = d.under_way();
    let spent = d.spent();
    // The work is saved after the event and must load back as it is, with the hindrance.
    d.on(Event::Failed {
        run,
        why: "HTTP 429: rate limit".to_string(),
        failure: Failure::Held,
        resets: None,
        hindrance: Some(kept),
        spent,
        stopped_after_ms: None,
    });
    d.answer();
    assert!(
        d.work.back.values().any(|b| matches!(
            &**b,
            Back::Failed { failure: Failure::Held, hindrance: Some(h), .. } if *h == kept
        )),
        "the round kept from running keeps what kept it"
    );
    // In the file, the kind stays a word that a query reads as one, and the hindrance has its own field.
    let rows = dump(&d.saving.as_ref().expect("the work is saved").db.path);
    let held: Vec<&String> = rows["back"]
        .iter()
        .flatten()
        .filter(|v| v.contains("\\\"held\\\""))
        .collect();
    assert_eq!(held.len(), 1, "{:?}", rows["back"]);
    assert!(held[0].contains("\\\"hindrance\\\""), "{}", held[0]);
    // A round that failed before the field was kept reads with none, and one with none is kept as it was.
    let old = r#"{"Failed":{"why":"it failed","failure":"passing","resets":null}}"#;
    let read: Back = serde_json::from_str(old).expect("a return kept before reads");
    assert_eq!(
        read,
        Back::Failed {
            why: "it failed".to_string(),
            failure: Failure::Passing,
            resets: None,
            hindrance: None,
            outside: Vec::new(),
        }
    );
    let text = serde_json::to_string(&read).expect("it is JSON");
    assert!(!text.contains("hindrance"), "{text}");
}

// A cause recorded before the version the cell last worked from was recorded in it has none and reads back as it was
// kept; one recorded with it reads back as written (records are only added to, so those of before are read all the
// same).
#[test]
fn a_cause_kept_without_the_version_worked_from_reads_back_with_none_and_one_kept_with_it_as_written() {
    use decide::{Cause, Seq};
    let kept = r#"{"Changed":{"block":"plan","was":3,"behind":false}}"#;
    let old: Cause = serde_json::from_str(kept).expect("a cause kept before reads");
    assert_eq!(
        old,
        Cause::Changed {
            block: "plan".into(),
            was: Some(Seq(3)),
            worked: None,
            behind: false,
        }
    );
    let new = Cause::Changed {
        block: "plan".into(),
        was: Some(Seq(3)),
        worked: Some(Seq(5)),
        behind: true,
    };
    let text = serde_json::to_string(&new).expect("it is JSON");
    assert_eq!(serde_json::from_str::<Cause>(&text).expect("it reads back"), new);
}

// A call of run_tests whose tests the fast workflow's budget kept from their end loads back as it was kept, with its
// budget and each test in the order the request named them, what the budget did to it and its time where it has one.
#[test]
fn a_call_short_of_time_loads_back_with_its_budget_and_each_test_in_the_order_named() {
    let mut d = Driver::saved();
    d.wrote("request", Outsider::Person, None);
    let call = (d.end(Came::asks(vec![tool("a")])).into_iter())
        .find_map(|e| match e {
            Effect::Halt {
                halt: call,
                what: engine::Halt::Asked(_),
                ..
            } => Some(call),
            _ => None,
        })
        .expect("the tool is to be called");
    let short = |name: &str, how: work::ShortHow, millis: Option<u64>| work::Short {
        name: name.to_string(),
        how,
        millis,
    };
    // The driver saves the work and loads it back after the event, and compares the two.
    d.on(Event::ShortOfTime {
        call,
        budget: 600,
        tests: vec![
            short("zeta", work::ShortHow::Stopped, Some(598_500)),
            short("alpha", work::ShortHow::NotStarted, None),
        ],
    });
    d.on(Event::ShortOfTime {
        call,
        budget: 600,
        tests: vec![short("never kept", work::ShortHow::Refused, None)],
    });
    let kept = &d.work.short_of_time;
    assert_eq!(kept.len(), 1, "kept once for the call");
    let tests: Vec<(&str, work::ShortHow)> = kept[0].tests.iter().map(|t| (t.name.as_str(), t.how)).collect();
    assert_eq!(
        tests,
        [("zeta", work::ShortHow::Stopped), ("alpha", work::ShortHow::NotStarted)],
        "in the order named"
    );
}

// The commit of main a fast run stood on, with its time and the work that made it, and the seconds each step of its
// commands took, with the machine, load back as they were kept; a run that stood on no commit and took no step loads back
// with none, a base whose message named no work with none, and a step with no machine and one with a unit of a comma.
#[test]
fn the_commit_a_run_stood_on_and_the_seconds_of_its_steps_load_back_as_they_were_kept() {
    let mut d = Driver::saved();
    let step = |step: &str, unit: &str, machine: Option<&str>, millis| work::timed::Step {
        command: "rust".to_string(),
        step: step.to_string(),
        unit: unit.to_string(),
        machine: machine.map(str::to_string),
        millis,
        job: None,
        job_passed: None,
        status: None,
    };
    let reading = |asking: &str, base: Option<work::timed::Base>, steps| work::Reading {
        asking: asking.to_string(),
        source: work::Source::Fast,
        commit: "0123abc".to_string(),
        workflow: "fast.yml".to_string(),
        again: 0,
        slice: 0,
        measure: String::new(),
        base,
        steps,
        jobs: Vec::new(),
        tests: Vec::new(),
        run: None,
        picked: None,
        measured_slice: None,
    };
    let base = |work| work::timed::Base {
        commit: "89abcde".to_string(),
        time: 1_796_040_000_000,
        work,
    };
    d.on(Event::Timed {
        reading: reading(
            "call/1",
            Some(base(Some(12))),
            vec![
                work::timed::Step {
                    job: Some("test".to_string()),
                    status: Some(work::timed::Status::Ok),
                    ..step("cargo", "", Some("14900k"), 500)
                },
                work::timed::Step {
                    job: Some("test".to_string()),
                    status: Some(work::timed::Status::Failed),
                    ..step("compiling", "a, b (tests)", Some("14900k"), 3_250)
                },
                step("finding", "", None, 100),
            ],
        ),
    });
    d.on(Event::Timed {
        reading: reading("call/2", Some(base(None)), Vec::new()),
    });
    d.on(Event::Timed {
        reading: reading("call/3", None, Vec::new()),
    });
    // The commit, its time and its work; and the step, the unit, the machine and the milliseconds of each step.
    type Stood = (String, u64, Option<u64>);
    type Took = (String, String, Option<String>, u64);
    let kept: Vec<(Option<Stood>, Vec<Took>)> = (d.work.timed.iter())
        .map(|t| {
            let r = &t.reading;
            (
                r.base.as_ref().map(|b| (b.commit.clone(), b.time, b.work)),
                (r.steps.iter())
                    .map(|s| (s.step.clone(), s.unit.clone(), s.machine.clone(), s.millis))
                    .collect(),
            )
        })
        .collect();
    // The job that reported each step and what the project said of how it ended; a run with jobs keeps no job result on a
    // step, and a step that says none loads back with none.
    let said: Vec<_> = (d.work.timed[0].reading.steps.iter())
        .map(|s| (s.job.as_deref(), s.job_passed, s.status))
        .collect();
    assert_eq!(
        said,
        [
            (Some("test"), None, Some(work::timed::Status::Ok)),
            (Some("test"), None, Some(work::timed::Status::Failed)),
            (None, None, None),
        ]
    );
    let on = |work| Some(("89abcde".to_string(), 1_796_040_000_000, work));
    assert_eq!(
        kept,
        [
            (
                on(Some(12)),
                vec![
                    ("cargo".to_string(), String::new(), Some("14900k".to_string()), 500),
                    (
                        "compiling".to_string(),
                        "a, b (tests)".to_string(),
                        Some("14900k".to_string()),
                        3_250
                    ),
                    ("finding".to_string(), String::new(), None, 100),
                ]
            ),
            (on(None), Vec::new()),
            (None, Vec::new()),
        ]
    );
}

// The machine the engine placed a run on and why are kept with its reading and load back as they were: each reason the
// schema allows (`timed.picked_why`), and none for a run that says none, as a host's own command and a run kept before
// the engine placed runs. The driver saves after each event and compares what it loads, so a column that is not written
// or not read fails here.
#[test]
fn the_machine_a_run_was_placed_on_and_why_load_back_as_they_were_kept() {
    let mut d = Driver::saved();
    let reading = |n: usize, picked: Option<work::timed::Picked>| work::Reading {
        asking: format!("call/{n}"),
        source: work::Source::Fast,
        commit: "0123abc".to_string(),
        workflow: "fast.yml".to_string(),
        again: 0,
        slice: 0,
        measure: String::new(),
        base: None,
        steps: Vec::new(),
        jobs: Vec::new(),
        tests: Vec::new(),
        picked,
        run: None,
        measured_slice: None,
    };
    let reasons = ["build_here", "first", "queued", "only", "from_title"];
    for (n, why) in reasons.iter().enumerate() {
        let picked = work::timed::Picked {
            machine: "nuc".to_string(),
            why: why.to_string(),
        };
        d.on(Event::Timed {
            reading: reading(n + 1, Some(picked)),
        });
    }
    d.on(Event::Timed {
        reading: reading(reasons.len() + 1, None),
    });
    let kept: Vec<Option<(String, String)>> = (d.work.timed.iter())
        .map(|t| t.reading.picked.as_ref().map(|p| (p.machine.clone(), p.why.clone())))
        .collect();
    let want: Vec<Option<(String, String)>> = (reasons.iter())
        .map(|why| Some(("nuc".to_string(), why.to_string())))
        .chain([None])
        .collect();
    assert_eq!(kept, want);
}

// The number GitHub gives a run is kept with its reading and loads back as it was, a number above what a 32-bit integer
// holds as GitHub's are, and none for a run that has none: what tells two readings of one run apart is what the store
// gives back. The driver saves after each event and compares what it loads, so a column that is not written or not read
// fails here.
#[test]
fn the_number_github_gave_a_run_loads_back_as_it_was_kept() {
    let mut d = Driver::saved();
    let reading = |n: usize, run: Option<u64>| work::Reading {
        asking: format!("run/1/round/{n}"),
        source: work::Source::Full,
        commit: "0123abc".to_string(),
        workflow: "gate.yml".to_string(),
        again: 0,
        slice: 0,
        measure: String::new(),
        base: None,
        steps: Vec::new(),
        jobs: Vec::new(),
        tests: Vec::new(),
        picked: None,
        run,
        measured_slice: None,
    };
    for (n, run) in [Some(47_698_709_896), Some(47_698_709_896), None]
        .into_iter()
        .enumerate()
    {
        d.on(Event::Timed {
            reading: reading(n + 1, run),
        });
    }
    let kept: Vec<Option<u64>> = d.work.timed.iter().map(|t| t.reading.run).collect();
    assert_eq!(kept, [Some(47_698_709_896), Some(47_698_709_896), None]);
}

// Reference: the records a store keeps are what the work's tables give back whole (principle state-from-records), so a
// follow of each cause and each reason, with its baseline or none, an unfollow with a reason and one with none, and the
// clears, load back as they were: the driver saves after each event and compares what it loads.
#[test]
fn follows_and_clears_of_each_cause_and_reason_load_back_as_they_were() {
    let mut d = Driver::saved();
    d.wrote("request", Outsider::Person, None);
    // Added with the follow option: no baseline, no reason. Then an unfollow with a reason that is not plain text.
    d.on(Event::Followed {
        added: true,
        why: Some("not kept for an item added followed".to_string()),
    });
    d.on(Event::Unfollowed {
        why: Some("It's done, \"mostly\"; see 'ü' and\nthe next line.".to_string()),
    });
    // Asked for, with a reason, and unfollowed with none, and asked for with none.
    d.on(Event::Followed {
        added: false,
        why: Some("Look again.".to_string()),
    });
    d.on(Event::Unfollowed { why: None });
    d.on(Event::Followed {
        added: false,
        why: None,
    });
    d.wrote("request", Outsider::Person, None);
    let upto = Seq(d.work.tick().0 - 1);
    d.on(Event::Cleared { upto });
    let follows: Vec<_> = (d.work.records.follows.iter())
        .map(|f| (f.followed, f.cause.clone(), f.baseline.is_some()))
        .collect();
    assert_eq!(
        follows,
        [
            (true, decide::FollowCause::Added, false),
            (
                false,
                decide::FollowCause::Asked {
                    why: Some("It's done, \"mostly\"; see 'ü' and\nthe next line.".to_string())
                },
                false
            ),
            (
                true,
                decide::FollowCause::Asked {
                    why: Some("Look again.".to_string())
                },
                true
            ),
            (false, decide::FollowCause::Asked { why: None }, false),
            (true, decide::FollowCause::Asked { why: None }, true),
        ]
    );
    assert_eq!(d.work.records.clears.len(), 1);
    // The message of the architect, the owner's marks of it read and unread, a follow because the owner said something
    // to a cell, and a clear of everything, as one kept before the conversation was read message by message is, load
    // back as they were beside the clear of the sections the engine writes now.
    d.on(Event::Talked {
        to: work::talk::Who::Owner,
        who: work::talk::Who::Architect,
        after: 0,
        text: "Which goes first?".to_string(),
    });
    for read in [true, false] {
        d.on(Event::Marked {
            of: decide::Heard::Talk { n: 1 },
            read,
        });
    }
    let at = d.work.tick();
    d.work.records.push_follows(decide::Follow {
        at,
        followed: true,
        cause: decide::FollowCause::Said,
        baseline: Some(at),
    });
    d.check_saved();
    let at = d.work.tick();
    d.work.records.push_clears(decide::Cleared {
        at,
        upto: Seq(at.0 - 1),
        reach: decide::Reach::Everything,
    });
    d.check_saved();
    let reaches: Vec<_> = d.work.records.clears.iter().map(|c| c.reach).collect();
    assert_eq!(reaches, [decide::Reach::Sections, decide::Reach::Everything]);
    let marks: Vec<_> = d
        .work
        .records
        .read_marks
        .iter()
        .map(|m| (m.of.clone(), m.read))
        .collect();
    assert_eq!(
        marks,
        [
            (decide::Heard::Talk { n: 1 }, true),
            (decide::Heard::Talk { n: 1 }, false)
        ]
    );
}

// An entry no moment covers has no time, which readers of the work take as the start of 1970 or as now, so the store
// refuses to give such a work and says the place. The rows are made to disagree by hand, since the engine never writes
// them so. Fails where the work loads with its entries and no moments.
#[test]
fn a_work_with_an_entry_no_moment_covers_is_a_fault_naming_the_place_and_is_not_given() {
    let mut d = Driver::saved();
    d.wrote("request", Outsider::Person, None);
    let s = d.saving.as_ref().expect("saved after each event");
    let (work, db) = (s.work, &s.db);
    assert!(
        db.open().load(work).is_ok(),
        "the work loads while its moments are held"
    );
    let file = Connection::open(db.path.as_path()).expect("the database opens");
    file.execute_batch("DELETE FROM moments")
        .expect("the moments are removed by hand");
    match db.open().load(work) {
        Err(store::Fault::Value { table, message }) => {
            assert_eq!(table, "moments");
            assert!(
                message.starts_with("the entry at place ")
                    && message.ends_with(&format!("of {work} has no moment that covers it")),
                "{message}"
            );
        }
        other => panic!("not a fault of a value: {other:?}"),
    }
}

// The check before a merge runs the tests it judges for their time again on the same commit, and each run is kept
// apart by which run again it is; a test it judged over the line keeps that beside whether the run's results say it
// passed. Both load back as they were kept, and a run read again is kept once only where it is the same run again.
#[test]
fn a_run_again_of_a_commit_and_a_test_judged_over_the_line_load_back_as_kept() {
    let mut d = Driver::saved();
    let reading = |again: u32, over_line: bool| work::Reading {
        asking: "run/1/round/1".to_string(),
        source: work::Source::Fast,
        commit: "0123abc".to_string(),
        workflow: "fast.yml".to_string(),
        again,
        slice: 0,
        measure: String::new(),
        base: None,
        steps: Vec::new(),
        run: None,
        picked: None,
        jobs: Vec::new(),
        tests: vec![work::timed::Test {
            test: work::timed::NamedTest::of("carry", "tools::tests::a"),
            passed: true,
            millis: Some(300),
            over_line,
            machine: None,
        }],
        measured_slice: None,
    };
    d.on(Event::Timed {
        reading: reading(0, true),
    });
    d.on(Event::Timed {
        reading: reading(1, true),
    });
    d.on(Event::Timed {
        reading: reading(1, true),
    });
    d.on(Event::Timed {
        reading: reading(2, false),
    });
    let kept: Vec<(u32, bool, bool)> = (d.work.timed.iter())
        .map(|t| (t.reading.again, t.reading.tests[0].over_line, t.reading.tests[0].passed))
        .collect();
    assert_eq!(kept, [(0, true, true), (1, true, true), (2, false, true)]);
}

// Reference: the records a store keeps are what the work's tables give back whole (principle state-from-records): a job
// with its conclusion, whether its name was a named check and where it ran, one with a conclusion and no time, one with
// a time and no conclusion, a test the run gave no time for, and the merges the engine made, load back as they were: the
// driver saves after each event and compares what it loads. A merge said twice is kept once.
#[test]
fn a_jobs_conclusion_a_test_with_no_time_and_a_merge_load_back_as_they_were() {
    let mut d = Driver::saved();
    d.wrote("request", Outsider::Person, None);
    let job = |name: &str, millis, passed, named_check| work::timed::Job {
        name: name.to_string(),
        millis,
        queued_millis: None,
        passed,
        named_check,
        machine: None,
        runner: None,
        created_at: None,
        failed_step: None,
        cut_off: false,
        stopped_step: None,
    };
    let test = |name: &str, passed, millis| work::timed::Test {
        test: work::timed::NamedTest::of("carry", name),
        passed,
        millis,
        over_line: false,
        machine: None,
    };
    let reading = work::Reading {
        asking: "run/1/round/1".to_string(),
        source: work::Source::Fast,
        commit: "0123abc".to_string(),
        workflow: "fast.yml".to_string(),
        again: 0,
        slice: 0,
        measure: String::new(),
        base: None,
        steps: Vec::new(),
        run: None,
        picked: None,
        jobs: vec![
            // Where each job ran: a runner of the machine `14900k`, GitHub's own machine, and none the host said.
            work::timed::Job {
                machine: Some("14900k".to_string()),
                runner: Some("runner-3".to_string()),
                created_at: Some(1_700_000_000_000),
                failed_step: Some("Install the compiler".to_string()),
                ..job("lint", None, Some(false), true)
            },
            work::timed::Job {
                machine: Some("github".to_string()),
                created_at: Some(1_700_000_001_000),
                ..job("test", Some(9_000), Some(true), false)
            },
            job("cancelled", Some(2_000), None, false),
            work::timed::Job {
                cut_off: true,
                stopped_step: Some("Run the tests".to_string()),
                ..job("cut off", Some(917_000), None, false)
            },
        ],
        tests: vec![
            test("tools::tests::a", false, None),
            test("tools::tests::b", true, Some(40)),
        ],
        measured_slice: None,
    };
    d.on(Event::Timed { reading });
    let merged = || Event::Merged {
        checked: "0123abc".to_string(),
        commit: "4567def".to_string(),
    };
    d.on(merged());
    d.on(merged());
    // A merge request sent and its answer, and a second request with none, load back as they were.
    let sent = || Event::MergeSent {
        pull: 7,
        checked: "0123abc".to_string(),
    };
    d.on(sent());
    d.on(Event::MergeSettled {
        pull: 7,
        checked: "0123abc".to_string(),
        landed: false,
    });
    d.on(sent());
    let requests: Vec<(u64, &str)> = (d.work.records.merge_sent.iter())
        .map(|m| (m.pull, m.checked.as_str()))
        .collect();
    assert_eq!(requests, [(7, "0123abc"), (7, "0123abc")]);
    let answers: Vec<(decide::Seq, bool)> = (d.work.records.merge_settled.iter())
        .map(|s| (s.sent, s.landed))
        .collect();
    assert_eq!(answers, [(d.work.records.merge_sent[0].at, false)]);
    assert!(d.work.merge_may_have_landed(), "the second request has no answer");
    let kept = &d.work.timed[0].reading;
    let jobs: Vec<(&str, Option<u64>, Option<bool>, bool)> = (kept.jobs.iter())
        .map(|j| (j.name.as_str(), j.millis, j.passed, j.named_check))
        .collect();
    assert_eq!(
        jobs,
        [
            ("cancelled", Some(2_000), None, false),
            ("cut off", Some(917_000), None, false),
            ("lint", None, Some(false), true),
            ("test", Some(9_000), Some(true), false),
        ],
        "each job as it came to be, by name"
    );
    let cut: Vec<(&str, &str)> = (kept.jobs.iter())
        .filter(|j| j.cut_off)
        .filter_map(|j| Some((j.name.as_str(), j.stopped_step.as_deref()?)))
        .collect();
    assert_eq!(cut, [("cut off", "Run the tests")]);
    let ran: Vec<_> = (kept.jobs.iter())
        .map(|j| (j.name.as_str(), j.machine.as_deref(), j.runner.as_deref(), j.created_at))
        .collect();
    assert_eq!(
        ran,
        [
            ("cancelled", None, None, None),
            ("cut off", None, None, None),
            ("lint", Some("14900k"), Some("runner-3"), Some(1_700_000_000_000)),
            ("test", Some("github"), None, Some(1_700_000_001_000)),
        ],
        "each job's machine, runner and creation time as they were, none where the host said none"
    );
    let tests: Vec<(&str, bool, Option<u64>)> =
        (kept.tests.iter()).map(|t| (t.test.name, t.passed, t.millis)).collect();
    assert_eq!(
        tests,
        [("tools::tests::a", false, None), ("tools::tests::b", true, Some(40))],
        "a test with no time is kept"
    );
    let merges: Vec<(&str, &str)> = (d.work.merges.iter())
        .map(|m| (m.checked.as_str(), m.commit.as_str()))
        .collect();
    assert_eq!(merges, [("0123abc", "4567def")], "kept once");
}

// Reference: the records a store keeps are what the work's tables give back whole (principle state-from-records): the
// verdicts on the lots a work was checked in (one that passed, one held, and one whose first failing commit was another
// work's) and the time a round waited for the other works of its lot load back as they were; a verdict said again, as
// by a round tried again, is kept once. Fails where the store drops or changes either, or keeps a verdict twice.
#[test]
fn the_verdicts_on_a_works_lots_and_the_time_a_round_waited_for_its_lot_load_back_as_they_were() {
    let mut d = Driver::saved();
    d.wrote("request", Outsider::Person, None);
    let (run, _) = d.under_way();
    let checked = |works: &[u64], outcome, steps| Event::LotChecked {
        check: work::LotCheck {
            run,
            works: works.to_vec(),
            commit: "c2".to_string(),
            judged: "c3".to_string(),
            outcome,
            steps,
        },
    };
    d.on(checked(&[4, 2, 9], work::LotOutcome::Passed, 0));
    d.on(checked(&[4, 2, 9], work::LotOutcome::Passed, 0));
    d.on(checked(&[4, 2], work::LotOutcome::Held, 1));
    d.on(checked(&[4, 2, 9], work::LotOutcome::Failed { red: 9 }, 2));
    let kept: Vec<(Vec<u64>, work::LotOutcome, u32)> = (d.work.records.lot_checks.iter())
        .map(|c| (c.check.works.clone(), c.check.outcome, c.check.steps))
        .collect();
    assert_eq!(
        kept,
        [
            (vec![4, 2, 9], work::LotOutcome::Passed, 0),
            (vec![4, 2], work::LotOutcome::Held, 1),
            (vec![4, 2, 9], work::LotOutcome::Failed { red: 9 }, 2),
        ]
    );
    let mut came = hands_in(&[("text", None)]);
    came.waited = Some(1_234);
    d.end(came);
    let waited: Vec<(&(RunId, usize), &u64)> = d.work.waited.in_order().collect();
    assert_eq!(waited, [(&(run, 1), &1_234)]);
}

// Reference: the migration's own words
// (db/migrations/202612111200-keep-the-verdict-on-each-lot-and-how-long-a-round-waited-for-its-lot.sql): a file made
// before it holds a work whose round is under way; opened, the work reads as it was, and the file has the tables a new
// file has, so that a verdict on a lot and the time a round waited for its lot are kept and read back. Fails where the
// migration loses a record or leaves the file otherwise than a new one, or where either is not kept.
#[test]
fn a_file_before_the_verdicts_on_lots_were_kept_is_migrated_and_then_keeps_a_verdict_and_a_wait() {
    use super::opening::{all_migrations, done, done_before, kept_in, shape};
    let mut d = Driver::new();
    d.wrote("request", Outsider::Person, None);
    let (run, _) = d.under_way();
    let (old, new) = kept_in("202612111200", &d.work);
    assert_eq!(done(&old.path), done_before("202612111200"));
    let mut store = old.open();
    assert_eq!(done(&old.path), all_migrations());
    assert_eq!(shape(&old.path), shape(&new.path));
    assert_eq!(store.load(WorkNumber(1)), Ok(d.work.clone()));
    d.on(Event::LotChecked {
        check: work::LotCheck {
            run,
            works: vec![1, 2],
            commit: "c1".to_string(),
            judged: "c2".to_string(),
            outcome: work::LotOutcome::Passed,
            steps: 0,
        },
    });
    let mut came = hands_in(&[("text", None)]);
    came.waited = Some(1_234);
    d.end(came);
    store.save(WorkNumber(1), &d.work).expect("the work is saved");
    let kept = old.open().load(WorkNumber(1)).expect("the work loads");
    assert_eq!(kept, d.work);
    assert_eq!((kept.records.lot_checks.len(), kept.waited.len()), (1, 1));
}

#[test]
fn a_merge_checks_workflow_operations_load_back_in_order() {
    use work::CheckCiOperation::{
        Adopt, Basis, Cancel, CancelReply, Claim, Dispatch, DispatchReceipt, Listed, Rerun, RerunAccepted, Retire,
    };

    let mut driver = Driver::saved();
    driver.wrote("request", Outsider::Person, None);
    let (run, _) = driver.under_way();
    let round = driver.work.records.rounds_of(run).0;
    let repository = "https://github.com/o/r.git";
    for operation in [
        Basis(work::CheckCiBasis {
            main: "main-commit".into(),
            members: vec![work::CheckCiMember {
                work: 1,
                run,
                date_run: run,
                head: "work-head".into(),
                commit: "candidate".into(),
            }],
        }),
        Dispatch {
            workflow: "ci.yml".into(),
            call: "old-check".into(),
            commit: None,
            discovery_ms: Some(600_000),
            runner: Some("nuc".into()),
            evidence: None,
            prefix_completion: None,
        },
        Listed {
            workflow: "ci.yml".into(),
            call: "old-check".into(),
            ids: vec![42],
            confirmed: None,
        },
        Dispatch {
            workflow: "ci.yml".into(),
            call: "new-check".into(),
            commit: None,
            discovery_ms: Some(600_000),
            runner: Some("nuc".into()),
            evidence: Some(work::CheckCiDispatch {
                repository: "o/r".into(),
                reference: "main".into(),
                input_digest: "sha256:v1:4bfe".into(),
                request: None,
            }),
            prefix_completion: Some(work::PrefixCompletion {
                tail_work: 4,
                tail_run: decide::RunId(7),
                works: vec![2, 3, 4],
            }),
        },
        DispatchReceipt {
            workflow: "ci.yml".into(),
            call: "new-check".into(),
            run: work::CheckCiRun {
                repository: "o/r".into(),
                id: 43,
            },
        },
        Listed {
            workflow: "second.yml".into(),
            call: "second-check".into(),
            ids: vec![44],
            confirmed: Some(work::CheckCiRun {
                repository: "o/r".into(),
                id: 44,
            }),
        },
        Rerun { id: 43, attempt: 2 },
        RerunAccepted { id: 43, attempt: 2 },
        Cancel {
            workflow: "ci.yml".into(),
            call: "old-check".into(),
            repository: repository.into(),
            id: 42,
            attempt: 2,
        },
        CancelReply {
            repository: repository.into(),
            id: 42,
            attempt: 2,
            error: None,
        },
    ] {
        driver.on(Event::CheckCi { run, round, operation });
    }
    let mut original = driver.work.check_ci_of(run);
    let basis = work::CheckCiPlace {
        run,
        at: original.next().expect("the basis was kept").at,
    };
    let operations = original.map(|entry| work::CheckCiPlace { run, at: entry.at }).collect();
    driver.end(hands_in(&[("text", None)]));
    let (current, _) = driver.under_way();
    assert_ne!(current, run);
    let round = driver.work.records.rounds_of(current).0;
    for operation in [
        Adopt { basis, operations },
        Claim {
            workflow: "ci.yml".into(),
            call: "new-check".into(),
        },
        Retire {
            workflow: "ci.yml".into(),
            call: "new-check".into(),
        },
    ] {
        driver.on(Event::CheckCi {
            run: current,
            round,
            operation,
        });
    }
    assert_eq!(driver.work.check_ci.len(), 13);
}

#[test]
fn a_pushed_workflows_cancellation_intent_and_answer_load_back_once_each() {
    let mut d = Driver::saved();
    d.wrote("request", Outsider::Person, None);
    d.end(Came::asks(vec![tool("a")]));
    let call = d.work.records.halted.last().expect("a tool call").halt;
    let key = work::WorkflowCancelKey {
        call,
        repository: "https://github.com/o/r.git".to_string(),
        run: 71,
    };
    let intent = |key: &work::WorkflowCancelKey| Event::WorkflowCancel {
        key: key.clone(),
        state: work::WorkflowCancelState::Intent {
            time: Time(11_000),
            limit_ms: 10_000,
            queued: Some(vec!["self-hosted".to_string()]),
        },
    };
    let answer = || Event::WorkflowCancel {
        key: key.clone(),
        state: work::WorkflowCancelState::Accepted { time: Time(11_020) },
    };
    d.on(answer());
    assert_eq!(d.work.workflow_cancellations.len(), 0);
    d.on(intent(&key));
    d.on(intent(&key));
    assert_eq!(d.work.workflow_cancellations.len(), 1);
    d.on(answer());
    d.on(answer());
    assert_eq!(d.work.workflow_cancellations.len(), 2);

    let second = work::WorkflowCancelKey { run: 72, ..key };
    d.on(intent(&second));
    d.on(Event::WorkflowCancel {
        key: second,
        state: work::WorkflowCancelState::Refused {
            why: "HTTP 429: Rate limit".to_string(),
            retry_at: Some(Time(41_020)),
        },
    });
    assert_eq!(d.work.workflow_cancellations.len(), 4);
}

// Reference: the schema's own words (db/schema.sql, `measurement_columns`, `measurement_slices`, `measurement_rows`): the
// rows of each slice of a measurement load back as they were kept, a slice read again is kept once, a list of columns is
// kept once however many slices and rows have it and no row holds a name, and the query the schema gives reads a column
// of each row by its name, with the run it came from. Fails where a row is lost or kept twice, a name is kept with each
// row, or the schema's query reads another value.
#[test]
fn the_rows_of_a_measurements_slices_are_kept_once_and_read_by_column_name() {
    let mut d = Driver::saved();
    let row = |side: &str, round: u32, cells: &str| work::timed::MeasuredRow {
        side: side.to_string(),
        round,
        piece: "set".to_string(),
        took: 0.25_f64.to_bits(),
        cells: cells.to_string(),
    };
    let reading = |slice: u32, rows, rule| work::Reading {
        asking: "call/7".to_string(),
        source: work::Source::Measure,
        commit: "0123abc".to_string(),
        workflow: "measure.yml".to_string(),
        again: 0,
        slice,
        measure: "cold-build".to_string(),
        base: None,
        steps: Vec::new(),
        run: Some(900 + u64::from(slice)),
        picked: None,
        jobs: Vec::new(),
        tests: Vec::new(),
        measured_slice: Some(work::timed::MeasuredSlice {
            columns: vec!["wall".to_string(), "c_lib_flow".to_string()],
            rows,
            rule,
        }),
    };
    let rule = work::timed::MeasuredRule {
        reference: "base".to_string(),
        twin: "twin".to_string(),
        too_long_ms: 3_600_000,
        metrics: r#"{"wall":{"resolution":0.02,"unit":"s"}}"#.to_string(),
    };
    let first = reading(
        0,
        vec![row("base", 1, "[1.5,2]"), row("head", 1, "[1.25,3]")],
        Some(rule),
    );
    d.on(Event::Timed { reading: first.clone() });
    d.on(Event::Timed { reading: first });
    d.on(Event::Timed {
        reading: reading(1, vec![row("base", 2, "[1.0,4]")], None),
    });
    let path = &d.saving.as_ref().expect("saved").db.path;
    let file = Connection::open(path).expect("the database opens");
    let count = |sql: &str| -> u64 { file.query_row(sql, [], |r| r.get(0)).expect("counted") };
    assert_eq!(count("SELECT count(*) FROM measurement_columns"), 1);
    assert_eq!(count("SELECT count(*) FROM measurement_rows"), 3);
    assert_eq!(
        count("SELECT count(*) FROM measurement_rows WHERE cells LIKE '%wall%'"),
        0
    );
    let mut statement = file
        .prepare(
            "SELECT t.slice, t.run_id, r.side, r.round, json_extract(r.cells, '$[' || c.key || ']') \
             FROM timed t JOIN measurement_slices s USING (work, at) JOIN measurement_columns n ON n.list = s.columns \
             JOIN measurement_rows r USING (work, at), json_each(n.names) c WHERE c.value = 'wall' \
             ORDER BY t.slice, r.line",
        )
        .expect("the query is read");
    let read: Vec<(u32, u64, String, u32, f64)> = statement
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)))
        .expect("asked")
        .collect::<Result<_, _>>()
        .expect("read");
    let base = || "base".to_string();
    assert_eq!(
        read,
        [
            (0, 900, base(), 1, 1.5),
            (0, 900, "head".to_string(), 1, 1.25),
            (1, 901, base(), 2, 1.0),
        ]
    );
}
