//! Calls: a return that asks ends its run, one call made for each thing asked; the cell is entered again, as a new run
//! given the results, only once all have them.

use super::*;

#[test]
fn each_tool_asked_for_is_one_call_the_engine_makes_with_nobody_to_answer_it() {
    let (mut w, write, _) = W::requested();
    let effects = w.returns(write, Came::asks(vec![tool("search"), tool("fetch")]));
    let calls = calls_of(&effects);
    assert_eq!(
        calls
            .iter()
            .map(|(_, run, what)| (*run, what.clone()))
            .collect::<Vec<_>>(),
        vec![
            (write, Halt::Asked(tool("search"))),
            (write, Halt::Asked(tool("fetch")))
        ]
    );
    let on: Vec<_> = (w.work.records.halted.iter())
        .map(|c| (c.halt, c.run, c.on.clone()))
        .collect();
    assert_eq!(on, vec![(calls[0].0, write, None), (calls[1].0, write, None)]);
    assert_eq!(w.work.halts.get(&calls[0].0), Some(&Halt::Asked(tool("search"))));
}

#[test]
fn a_return_that_asks_for_a_person_fails_its_round_and_pauses_its_work_with_the_reason_and_makes_no_call() {
    let (mut w, write, _) = W::requested();
    assert_eq!(
        w.returns(write, Came::asks(vec![tool("search"), question(Who::Owner)])),
        vec![]
    );
    let r = &w.work.records;
    assert_eq!(r.returned.iter().filter(|e| e.run == write).count(), 1);
    assert!(r.halted.is_empty());
    assert!(w.work.halts.is_empty());
    assert!(r.finished.is_empty());
    assert!(matches!(
        w.work.back.get(&(write, 1)).map(|b| &**b),
        Some(engine::Back::Failed {
            failure: decide::run::Failure::Other,
            ..
        })
    ));
    let pause = decide::pause(r).expect("the work is paused");
    assert_eq!(pause.by, Pauser::Engine);
    // The reason is the sentence of the words beside the flows for a round that failed, with the cause after a colon.
    assert_eq!(
        pause.why.as_deref(),
        Some(
            "The round failed. The cause: the carrier returned a call for a person to answer, which the engine does not make."
        )
    );
    // Let on, the run has its next round, given what the round that failed was given.
    assert_eq!(w.on(Event::Resumed), vec![round_effect(write, "write", 2, Given::Task)]);
}

#[test]
fn a_return_that_asks_ends_its_run_having_dealt_with_nothing_and_its_cell_waits_for_every_result() {
    let (mut w, write, request) = W::requested();
    let effects = w.returns(write, Came::asks(vec![tool("search"), tool("fetch")]));
    let calls: Vec<HaltId> = calls_of(&effects).iter().map(|(c, ..)| *c).collect();
    let finished = w.work.records.finished.last().expect("the run finished");
    assert_eq!((finished.run, finished.writes.clone()), (write, vec![]));
    assert_eq!(finished.dealt_with, Some(vec![]));
    // The calls were made before the finish.
    assert!(w.work.records.halted.iter().all(|c| c.at < finished.at));
    assert_eq!(w.done(calls[0]), vec![]);
    let effects = w.done(calls[1]);
    let again = w.work.records.started.last().expect("a run").run;
    assert_ne!(again, write);
    assert_eq!(
        effects,
        vec![round_effect(again, "write", 1, Given::Results(calls.clone()))]
    );
    // It is entered for the results, and for the request it has not dealt with yet.
    let because = vec![changed("request", None, false), Cause::Results { halts: calls }];
    assert_eq!(start_of(&w, again).0, because);
    let _ = request;
}

#[test]
fn a_return_that_asks_and_also_does_the_cells_work_is_sent_back() {
    let (mut w, write, _) = W::requested();
    let mixed = Came {
        dealt_with: None,
        writes: vec![handed("text", None)],
        asks: vec![tool("search")],
        ..Came::default()
    };
    let effects = w.returns(write, mixed);
    assert_eq!(
        effects,
        vec![round_effect(
            write,
            "write",
            2,
            Given::SentBack(vec![Unmet::AsksAndWorks])
        )]
    );
    assert!(w.work.records.halted.is_empty());
}

#[test]
fn a_calls_result_is_kept() {
    let (mut w, write, _) = W::requested();
    let effects = w.returns(write, Came::asks(vec![tool("search")]));
    let call = calls_of(&effects)[0].0;
    w.on(Event::Done {
        halt: call,
        result: "found it".to_string(),
    });
    assert_eq!(
        w.work.results,
        BTreeMap::from([(call, std::sync::Arc::<str>::from("found it"))])
    );
    assert_eq!(
        w.work.records.done.iter().map(|d| d.halt).collect::<Vec<_>>(),
        vec![call]
    );
}

#[test]
fn a_run_kept_resting_at_its_calls_from_before_a_return_that_asks_ended_its_run_finishes_making_none_again() {
    let (mut w, write, request) = W::requested();
    let asks = vec![tool("search"), tool("fetch")];
    let calls: Vec<HaltId> = calls_of(&w.returns(write, Came::asks(asks.clone())))
        .iter()
        .map(|(c, ..)| *c)
        .collect();
    // The work as an engine kept it before: the return that asked was taken without ending its run, its calls made
    // after its round ended, and the run rests at them.
    w.work
        .records
        .change_in_place(|r| r.finished.retain(|f| f.run != write));
    w.work.back.remove(&(write, 1));
    w.work.back.insert((write, 1), engine::Back::Asked(asks).into());
    assert_eq!(w.done(calls[0]), vec![]);
    let effects = w.done(calls[1]);
    // The run finishes with no call made again, and the cell is entered for the results of the calls it made.
    assert_eq!(w.work.records.halted.len(), 2);
    let finished = (w.work.records.finished.iter())
        .find(|f| f.run == write)
        .expect("the run finished");
    assert_eq!(finished.dealt_with, Some(vec![]));
    let again = w.work.records.started.last().expect("a run").run;
    assert_ne!(again, write);
    assert_eq!(
        effects,
        vec![round_effect(again, "write", 1, Given::Results(calls.clone()))]
    );
    let because = vec![changed("request", None, false), Cause::Results { halts: calls }];
    assert_eq!(start_of(&w, again).0, because);
    let _ = request;
}

#[test]
fn a_run_kept_resting_at_the_owners_word_at_the_old_limit_of_calls_makes_what_it_asked_for_once_let_go() {
    let (mut w, write, request) = W::requested();
    let asks = vec![tool("search"), tool("fetch")];
    w.returns(write, Came::asks(asks.clone()));
    // The work as an engine kept it before: the return that asked was taken without ending its run, and the owner's
    // word at the limit of calls was asked for before any of its calls was made.
    w.work.records.change_in_place(|r| {
        r.finished.retain(|f| f.run != write);
        r.halted.retain(|c| c.run != write);
    });
    w.work.halts.clear();
    // Nor did an engine of that day judge the calls of a return.
    w.work.first_asked.clear();
    w.work.back.remove(&(write, 1));
    w.work.back.insert((write, 1), engine::Back::Asked(asks.clone()).into());
    let limit = HaltId(w.work.name());
    let at = w.work.tick();
    w.work.records.push_halted(decide::Halted {
        halt: limit,
        run: write,
        on: Some(Who::Owner),
        at,
    });
    w.work.halts.insert(limit, Halt::AtLimit(Limit::Calls { made: 0 }));
    // Let go, the run finishes, making the calls it asked for.
    let made = calls_of(&w.done(limit));
    assert_eq!(
        made.iter()
            .map(|(_, run, what)| (*run, what.clone()))
            .collect::<Vec<_>>(),
        vec![
            (write, Halt::Asked(asks[0].clone())),
            (write, Halt::Asked(asks[1].clone()))
        ]
    );
    let finished = (w.work.records.finished.iter())
        .find(|f| f.run == write)
        .expect("the run finished");
    assert_eq!(finished.dealt_with, Some(vec![]));
    // Once both have their results, the cell is entered for them, after the owner's word.
    assert_eq!(w.done(made[0].0), vec![]);
    w.done(made[1].0);
    let again = w.work.records.started.last().expect("a run").run;
    assert_ne!(again, write);
    let calls = vec![limit, made[0].0, made[1].0];
    let because = vec![changed("request", None, false), Cause::Results { halts: calls }];
    assert_eq!(start_of(&w, again).0, because);
    let _ = request;
}

/// The judged flow with the work's head as a block the branch's source writes, which the judge watches in place of the
/// writer's text: what a round commits to the branch is read as that block.
fn committed() -> (W, RunId) {
    let mut source = judged_source();
    source
        .files
        .insert("blocks/head.toml".to_string(), "from = \"head\"\n".to_string());
    let judge = source.cells.get_mut("judge").expect("the judged flow has the judge");
    *judge = judge
        .replacen("watches = [\"text\"]", "watches = [\"head\"]", 1)
        .replacen("text = \"last_and_latest\"", "head = \"last_and_latest\"", 1);
    let mut w = W {
        flow: compile(&source, &has(&["main", "head"])).expect("the definition compiles"),
        work: Work::default(),
        clock: START,
    };
    let (effects, _) = w.person_writes("request");
    let (write, ..) = round(&effects);
    (w, write)
}

// What a round that asks for calls committed is not handed in with that return: no cell that watches it is run for it
// while the results are out, and the run entered for the results reads it with what that run commits and hands it in
// (decision a-version-read-at-a-rounds-end-is-that-rounds). Here the writer's commit is the head the judge watches.
#[test]
fn what_a_round_that_asks_for_calls_committed_is_handed_in_by_the_run_entered_for_the_results() {
    let (mut w, write) = committed();
    let asking = Came {
        read: vec![handed("head", None)],
        ..Came::asks(vec![tool("run_tests")])
    };
    let effects = w.returns(write, asking);
    let calls: Vec<HaltId> = calls_of(&effects).iter().map(|(c, ..)| *c).collect();
    let finished = w.work.records.finished.last().expect("the run finished");
    assert_eq!((finished.run, finished.writes.clone()), (write, vec![]));
    assert_eq!(
        w.work.records.started.len(),
        1,
        "the judge is not run for what the writer committed"
    );
    // The results are in: the writer is entered for them, and still the judge has nothing new.
    let effects = w.done(calls[0]);
    let (again, cell, ..) = round(&effects);
    assert_eq!(cell, "write");
    assert_eq!(w.work.records.started.len(), 2);
    // The run entered for the results reads the commit, and hands it in as it finishes.
    let commits = Came {
        read: vec![handed("head", None)],
        ..Came::hands_in(vec![])
    };
    let effects = w.returns(again, commits);
    assert_eq!(round(&effects).1, "judge");
    let finished = w.work.records.finished.last().expect("the run finished");
    assert_eq!((finished.run, finished.writes.len()), (again, 1));
    assert_eq!(finished.writes[0].block, BlockId::from("head"));
}
