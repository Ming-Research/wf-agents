//! What the store keeps of a call's result, as the tool's file says: a call of a tool whose results are not kept
//! (`kept = false`) is kept as answered, with when, and with no text of what it came to; a call of any other tool keeps
//! its result whole, as before; a result kept before is read back as it was; a call made again is kept with the place
//! its new answer was taken; and a call whose result brought in what the records hold nowhere else keeps it, whatever
//! its tool, so that what is to be done for the work as the store keeps it gives the round given that result.

use super::opening::all_migrations;
use super::*;

/// The tools whose results the stores of these tests do not keep, as the repository's files name them.
fn reads() -> BTreeSet<String> {
    ["query".to_string(), "version".to_string()].into()
}

/// A work on the judged flow whose writer asked for a call of `query` and a call of `run_tests`, each answered: the
/// work as the engine holds it, and the calls in the order they were asked for.
fn asked_and_answered() -> (Driver, HaltId, HaltId) {
    let mut d = Driver::new();
    d.wrote("request", Outsider::Person, None);
    let effects = d.end(Came::asks(vec![tool("query"), tool("run_tests")]));
    let calls: Vec<HaltId> = (effects.iter())
        .filter_map(|e| match e {
            Effect::Halt { halt, .. } => Some(*halt),
            _ => None,
        })
        .collect();
    for call in &calls {
        let result = format!("what call {} came to", call.0);
        d.take(Event::Done { halt: *call, result });
    }
    (d, calls[0], calls[1])
}

// A query answered is kept as answered, at the place its answer was taken, with no text of its result, while a run of
// the tests answered keeps its result whole, as before; saved again as the engine holds it, with the query's result in
// memory, the work adds nothing. Fails where the store writes a result its tool's file says is not kept, drops one of a
// tool that says nothing, or takes the work held in memory for one that differs from what it keeps.
#[test]
fn a_query_answered_keeps_the_call_and_no_result_text_and_a_run_of_the_tests_keeps_its_result() {
    let (d, query, tests) = asked_and_answered();
    let db = Db::new();
    let mut store = db.open().not_keeping_results_of(reads());
    let work = first_work(&mut store);
    store.save(work, &d.work).expect("the work is saved");
    let loaded = db.open().load(work).expect("the work loads");
    assert_eq!(
        loaded.records.done, d.work.records.done,
        "both calls are kept as answered, with when"
    );
    assert_eq!(loaded.results.get(&query), None);
    assert_eq!(loaded.results.get(&tests), d.work.results.get(&tests));
    let kept = dump(&db.path)["results"].clone();
    assert_eq!(kept.len(), 1, "{kept:?}");
    store.save(work, &d.work).expect("the work is saved again");
    assert_eq!(dump(&db.path)["results"], kept);
}

// A result kept before the store kept none of its tool's is read back as it was, and stays as the work is saved by a
// store that keeps none: records are only added to. Fails where a result kept before is dropped or taken for a fault.
#[test]
fn a_result_kept_before_is_read_back_and_stays() {
    let (d, query, _) = asked_and_answered();
    let db = Db::new();
    let mut every = db.open();
    let work = first_work(&mut every);
    every.save(work, &d.work).expect("the work is saved");
    drop(every);
    let mut store = db.open().not_keeping_results_of(reads());
    let loaded = store.load(work).expect("the work loads");
    assert_eq!(loaded.results.get(&query), d.work.results.get(&query));
    store.save(work, &loaded).expect("the work is saved again");
    assert_eq!(db.open().load(work).expect("the work loads").results, d.work.results);
}

// A query whose result the store did not keep, made again once the work was read from the store again, is kept as made
// again at the place its new answer was taken, and still with no text of what it came to. Fails where the call made
// again is not kept, or its result is.
#[test]
fn a_call_made_again_is_kept_at_the_place_its_answer_was_taken_and_its_result_is_not() {
    let (d, query, _) = asked_and_answered();
    let db = Db::new();
    let mut store = db.open().not_keeping_results_of(reads());
    let work = first_work(&mut store);
    store.save(work, &d.work).expect("the work is saved");
    let mut again = Driver {
        work: db.open().load(work).expect("the work loads"),
        clock: d.clock,
        ..Driver::new()
    };
    let result = "what the call came to the second time".to_string();
    again.take(Event::Done { halt: query, result });
    let made = again.work.made_again.clone();
    assert_eq!(made.iter().map(|m| m.halt).collect::<Vec<_>>(), [query]);
    store.save(work, &again.work).expect("the work is saved");
    let loaded = db.open().load(work).expect("the work loads");
    assert_eq!(loaded.made_again, made);
    assert_eq!(loaded.time_of(made[0].at), again.work.time_of(made[0].at));
    assert_eq!(loaded.results.get(&query), None);
}

// A call of a tool whose results are not kept, whose result brought in what the records hold nowhere else, keeps its
// result whole and is read back with it, the mark held in memory alone; a call of the same tool answered from the
// records keeps none; saved again, the work adds nothing. Fails where the result of a call that brought it in is
// dropped, which a stop of the engine would then have to read anew.
#[test]
fn a_call_whose_result_brought_in_what_the_records_do_not_hold_keeps_it_whatever_its_tool() {
    let mut d = Driver::new();
    d.wrote("request", Outsider::Person, None);
    let effects = d.end(Came::asks(vec![tool("query"), tool("query")]));
    let calls: Vec<HaltId> = (effects.iter())
        .filter_map(|e| match e {
            Effect::Halt { halt, .. } => Some(*halt),
            _ => None,
        })
        .collect();
    let brought = "what the host said".to_string();
    d.take(Event::Brought {
        halt: calls[0],
        result: brought.clone(),
    });
    d.take(Event::Done {
        halt: calls[1],
        result: "rows".to_string(),
    });
    let db = Db::new();
    let mut store = db.open().not_keeping_results_of(reads());
    let work = first_work(&mut store);
    store.save(work, &d.work).expect("the work is saved");
    let loaded = db.open().load(work).expect("the work loads");
    assert_eq!(
        loaded.records.done, d.work.records.done,
        "both calls are kept as answered"
    );
    assert_eq!(
        loaded
            .results
            .get(&calls[0])
            .map(|r| r.read().expect("held"))
            .as_deref(),
        Some(brought.as_str())
    );
    assert_eq!(loaded.results.get(&calls[1]), None);
    assert!(loaded.brought.is_empty(), "the mark is held in memory alone");
    let kept = dump(&db.path)["results"].clone();
    store.save(work, &d.work).expect("the work is saved again");
    assert_eq!(dump(&db.path)["results"], kept);
}

// What is to be done for a work as the store keeps it reads whether the store holds the text of each result a round is
// given, not what the tool's file says of keeping results: the round given a result that brought in what the records do
// not hold is to be done as the work in memory has it, while one given a result the store keeps no text of waits for
// its call to be made again. Fails where a result kept is read as lost, which would read the host again after a stop.
#[test]
fn what_is_to_be_done_as_the_store_keeps_a_work_reads_whether_it_holds_each_result_a_round_is_given() {
    for brought in [true, false] {
        let mut d = Driver::new();
        d.wrote("request", Outsider::Person, None);
        let effects = d.end(Came::asks(vec![tool("query")]));
        let call = (effects.iter())
            .find_map(|e| match e {
                Effect::Halt { halt, .. } => Some(*halt),
                _ => None,
            })
            .expect("the call is made");
        let result = "what the call came to".to_string();
        d.take(match brought {
            true => Event::Brought { halt: call, result },
            false => Event::Done { halt: call, result },
        });
        let db = Db::new();
        let mut store = db.open().not_keeping_results_of(reads());
        let work = first_work(&mut store);
        store.save(work, &d.work).expect("the work is saved");
        let loaded = db.open().load(work).expect("the work loads");
        let round = (pending(&d.flow, &d.work).into_iter())
            .find(|e| matches!(e, Effect::Round { .. }))
            .expect("a round is given the result");
        let to_do = pending(&d.flow, &loaded);
        assert_eq!(to_do.contains(&round), brought, "brought: {brought}, {to_do:?}");
        let made_again = (to_do.iter()).any(|e| matches!(e, Effect::Halt { halt, .. } if *halt == call));
        assert_eq!(made_again, !brought, "brought: {brought}, {to_do:?}");
    }
}

// The calls of a tool are kept with their tools' names, a name no tool has left out, and the call that first asked each
// one's request, and an answer to a query with whether it failed and what it named, a call made again adding its own:
// all read back as the engine holds them. Fails where a row is lost or written otherwise, or where words that are no
// tool's name are kept as one.
#[test]
fn the_calls_of_tools_and_what_came_of_each_query_are_kept_and_read_back() {
    let mut d = Driver::new();
    d.wrote("request", Outsider::Person, None);
    let effects = d.end(Came::asks(vec![tool("query"), tool("query"), tool("/home/somebody")]));
    let calls: Vec<HaltId> = (effects.iter())
        .filter_map(|e| match e {
            Effect::Halt { halt, .. } => Some(*halt),
            _ => None,
        })
        .collect();
    let outcome = |failed| work::QueryOutcome {
        failed,
        reads: r#"{"items":["number"]}"#.to_string(),
    };
    d.take(Event::Queried {
        halt: calls[0],
        result: "rows".to_string(),
        outcome: outcome(true),
    });
    for call in &calls[1..] {
        let result = "rows".to_string();
        d.take(Event::Done { halt: *call, result });
    }
    let db = Db::new();
    let mut store = db.open().not_keeping_results_of(reads());
    let work = first_work(&mut store);
    store.save(work, &d.work).expect("the work is saved");
    let mut again = Driver {
        work: db.open().load(work).expect("the work loads"),
        clock: d.clock,
        ..Driver::new()
    };
    assert_eq!(again.work.first_asked, d.work.first_asked);
    assert_eq!(again.work.query_outcomes, d.work.query_outcomes);
    // The call is made again after the work was read from the store, and its new answer is kept beside the first.
    again.take(Event::Queried {
        halt: calls[0],
        result: "rows".to_string(),
        outcome: outcome(false),
    });
    store.save(work, &again.work).expect("the work is saved");
    let loaded = db.open().load(work).expect("the work loads");
    assert_eq!(
        loaded
            .query_outcomes
            .iter()
            .map(|q| q.outcome.failed)
            .collect::<Vec<_>>(),
        [true, false]
    );
    assert_eq!(loaded.query_outcomes[1].at, loaded.made_again[0].at);
    let file = Connection::open(&db.path).expect("the database opens");
    let mut query = file
        .prepare("SELECT halt, tool, first_asked FROM tool_calls ORDER BY halt")
        .expect("the calls are queried");
    let rows: Vec<(u64, Option<String>, Option<u64>)> = query
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))
        .expect("the calls are read")
        .collect::<Result<_, _>>()
        .expect("the calls are read");
    assert_eq!(
        rows,
        [
            (calls[0].0, Some("query".to_string()), Some(calls[0].0)),
            (calls[1].0, Some("query".to_string()), Some(calls[0].0)),
            (calls[2].0, None, Some(calls[2].0)),
        ]
    );
}

// Reference: the migration's own words (db/migrations/202612221500-keep-the-calls-of-tools-and-what-came-of-each-query.sql):
// a file made before it is opened with the tool of each call read from its halt, the calls its new requests were kept of
// as first asking themselves, the others not judged, and no outcome. Fails where a call is left out, a name that is no
// tool's is kept, or a call not judged is kept as new.
#[test]
fn a_file_before_the_calls_were_kept_is_migrated_with_their_tools_and_its_new_requests() {
    let mut d = Driver::new();
    d.wrote("request", Outsider::Person, None);
    let effects = d.end(Came::asks(vec![tool("query"), tool("query"), tool("/home/somebody")]));
    let calls: Vec<HaltId> = (effects.iter())
        .filter_map(|e| match e {
            Effect::Halt { halt, .. } => Some(*halt),
            _ => None,
        })
        .collect();
    let at = d.work.tick();
    d.work.records.push_call_progress(decide::records::CallProgress {
        at,
        evidence: decide::records::CallEvidence::NewRequests {
            run: d.work.records.halted[0].run,
            halts: vec![calls[0]],
        },
    });
    let db = Db::new();
    let mut store = db.open();
    let work = first_work(&mut store);
    store.save(work, &d.work).expect("the work is saved");
    drop(store);
    let name = (all_migrations().into_iter())
        .find(|name| name.starts_with("202612221500"))
        .expect("the migration is there");
    Connection::open(&db.path)
        .expect("the database opens")
        .execute_batch(&format!(
            "DROP TABLE tool_calls; DROP TABLE query_outcomes; DELETE FROM migrations WHERE name = '{name}'"
        ))
        .expect("the file is as it was before");
    let loaded = db.open().load(work).expect("the work loads");
    assert_eq!(
        loaded.first_asked.in_order().collect::<Vec<_>>(),
        [(&calls[0], &calls[0])]
    );
    assert!(loaded.query_outcomes.is_empty());
    let file = Connection::open(&db.path).expect("the database opens");
    let mut query = file
        .prepare("SELECT tool FROM tool_calls ORDER BY halt")
        .expect("the calls are queried");
    let tools: Vec<Option<String>> = query
        .query_map([], |row| row.get(0))
        .expect("the calls are read")
        .collect::<Result<_, _>>()
        .expect("the calls are read");
    let query_tool = Some("query".to_string());
    assert_eq!(tools, [query_tool.clone(), query_tool, None]);
}
