//! What one work does to the others when it cannot take what happened to it: a work that refused what happened to it, or
//! lacks what the engine handed out for it, is paused as the engine, saying from where it came and why, and every other
//! work goes on; a work that had ended, or whose round is being stopped, has no pause to say it, and the engine adds an
//! observation of its own project instead; a save the store did not take as the work was held pauses that work, the
//! store being sound. Only the store's own failure stops the driver.

use driver::{Lacks, Paused, Source};
use engine::Refused;
use store::Storage;

use super::*;

/// The project the engine's own observations are of, in these tests.
const ENGINE: &str = "engine";

/// A work of the judged flow, let on, its writer's first round under way.
fn started() -> (H, WorkNumber) {
    let mut h = H::new();
    let (_, w) = h.add(new_item("a", &[], "judged"));
    h.let_on(w);
    (h, w)
}

/// The pause that holds the work, as its records keep it: who paused it, and what reason was given.
fn pause_of(h: &H, work: WorkNumber) -> Option<(Pauser, String)> {
    let kept = h.d().work(work).expect("the work is there");
    decide::pause(&kept.work.records).map(|pause| (pause.by, pause.why.clone().unwrap_or_default()))
}

/// How many pauses and lettings on the work's records hold.
fn pauses(h: &H, work: WorkNumber) -> usize {
    h.d().work(work).expect("the work is there").work.records.pauses.len()
}

/// The engine is told this work refused what a carrier gave of the end of this run's round.
fn refused_round(h: &mut H, work: WorkNumber, run: RunId, why: &Refused) -> Paused {
    let now = h.now();
    let from = Source::Round { run };
    let paused = h
        .dm()
        .pause_refused(now, work, &from, why, ENGINE)
        .expect("the driver goes on");
    h.check();
    paused
}

#[test]
fn a_work_that_refused_what_a_carrier_gave_is_paused_by_the_engine_saying_from_where_and_why_and_the_others_go_on() {
    let mut h = H::new();
    let (_, a) = h.add(new_item("a", &[], "judged"));
    let (_, b) = h.add(new_item("b", &[], "judged"));
    h.let_on(a);
    h.let_on(b);
    let (b_round, ..) = h.round(b);
    let paused = refused_round(&mut h, a, RunId(7), &Refused::NoRoundUnderWay(RunId(7)));
    assert_eq!(paused, Paused::default());
    // The engine paused it, and said what was refused it, from where it came and why, in the words beside the flow.
    assert_eq!(
        pause_of(&h, a),
        Some((
            Pauser::Engine,
            "What a carrier gave of a round of run 7 was refused by the work. The cause: no round of run 7 is under way."
                .to_string()
        ))
    );
    // The driver is not stopped, and the other work goes on as it was: its round is under way, and it takes what comes.
    assert!(h.d().fault().is_none());
    assert_eq!(pause_of(&h, b), None);
    assert_eq!(h.round(b).0, b_round);
    h.hands_in(b, &[("text", None)]);
    // The pause is kept, so that it stands, with its reason, after a restart.
    let kept = pause_of(&h, a);
    h.restart();
    assert_eq!(pause_of(&h, a), kept);
}

// What a person is told whose request a work refuses is the clause the pause of a work says it by where a carrier gave
// what the work refuses in the same way: one copy of the words, the flow's. Fails where the driver says a refusal in
// words of its own, or the pause says it in others.
#[test]
fn a_person_whose_request_a_work_refuses_is_told_by_the_clause_a_pause_for_the_same_refusal_gives() {
    let (mut h, w) = started();
    let call = HaltId(99);
    let got = h.refused(|d, now| {
        d.happened(
            now,
            w,
            Event::Done {
                halt: call,
                result: "late".into(),
            },
        )
        .map(drop)
    });
    let Failed::Refused { refused, said } = got else {
        panic!("the driver did not refuse what happened to the work: {got:?}");
    };
    assert_eq!(refused, Refused::NoSuchHalt(call));
    assert_eq!(said, "the work has no halt 99");
    // The same refusal, given by a carrier, pauses the work, and the pause says why in the same clause.
    refused_round(&mut h, w, RunId(7), &refused);
    let (by, why) = pause_of(&h, w).expect("the work is paused");
    assert_eq!(by, Pauser::Engine);
    assert!(why.ends_with(&format!("The cause: {said}.")), "{why}");
}

#[test]
fn the_owner_lets_a_work_the_engine_paused_for_a_refusal_go_on_and_it_is_paused_again_if_it_refuses_again() {
    let (mut h, w) = started();
    let before = pauses(&h, w);
    refused_round(&mut h, w, RunId(7), &Refused::AlreadyDone(HaltId(2)));
    assert_eq!(pause_of(&h, w).map(|(by, _)| by), Some(Pauser::Engine));
    h.on(w, Event::Resumed);
    assert_eq!(pause_of(&h, w), None);
    refused_round(&mut h, w, RunId(7), &Refused::AlreadyDone(HaltId(2)));
    assert_eq!(pause_of(&h, w).map(|(by, _)| by), Some(Pauser::Engine));
    assert_eq!(pauses(&h, w), before + 3, "a pause, a letting on, and a pause again");
}

#[test]
fn a_work_already_paused_is_given_no_second_pause_for_what_it_refused() {
    let (mut h, w) = started();
    h.on(w, engine_pause("A round of it failed."));
    let before = pauses(&h, w);
    let paused = refused_round(&mut h, w, RunId(7), &Refused::NoRoundUnderWay(RunId(7)));
    assert_eq!(paused, Paused::default());
    assert_eq!(pauses(&h, w), before);
    assert_eq!(
        pause_of(&h, w),
        Some((Pauser::Engine, "A round of it failed.".to_string()))
    );
}

#[test]
fn a_work_that_lacks_what_the_engine_handed_out_for_it_is_paused_by_the_engine_saying_what_and_why() {
    let (mut h, w) = started();
    let (run, ..) = h.round(w);
    let now = h.now();
    let todo = Effect::Stop { run };
    let paused = h
        .dm()
        .pause_stray(now, w, &todo, &Lacks::Given(run), ENGINE)
        .expect("the driver goes on");
    assert_eq!(paused, Paused::default());
    assert_eq!(
        pause_of(&h, w),
        Some((
            Pauser::Engine,
            format!(
                "The engine handed out the stopping of run {} for the work, which the work lacks. The cause: the work \
                 holds nothing that the round of run {} was given.",
                run.0, run.0
            )
        ))
    );
    assert!(h.d().fault().is_none());
}

// A work that had ended has no pause to show what was refused it: the engine adds an observation of its own project,
// reported by the work's project, marked as the engine's for that work, which says which work, from where and why.
#[test]
fn a_work_that_had_ended_and_refused_what_a_carrier_gave_is_not_paused_and_the_engine_adds_an_observation() {
    let (mut h, w) = started();
    h.on(w, Event::Cancelled { why: None });
    // It has ended once the round it is being stopped of has come back.
    h.stops(w);
    assert!(matches!(h.decision(w), Decision::Ended(End::Cancelled)));
    let before = pauses(&h, w);
    let why = Refused::NoSuchRound {
        run: RunId(1),
        round: 3,
    };
    let paused = refused_round(&mut h, w, RunId(1), &why);
    assert_eq!(
        paused,
        Paused {
            todos: Vec::new(),
            observed: true
        }
    );
    // Nothing was written to the work: it has ended, and a pause would say nothing.
    assert_eq!(pauses(&h, w), before);
    let kept = h.reader.engine_observations().expect("the observations are read");
    assert_eq!(kept.len(), 1);
    let o = &kept[0];
    assert_eq!(o.engine_work, Some(w));
    assert_eq!(o.project.as_deref(), Some(ENGINE));
    assert_eq!(o.reported_by.as_deref(), Some(PROJECT));
    assert_eq!(o.title.as_deref(), Some("A refusal for a work that had ended"));
    assert!(o.round.is_none() && o.tags.is_empty() && !o.handled);
    assert_eq!(
        o.text,
        format!(
            "What a carrier gave of a round of run 1 was refused by the work {w}, which had ended, so that nothing was \
             paused. The cause: run 1 has no round 3 that began."
        )
    );
    // Said again, it is another observation: each refusal is its own anomaly.
    refused_round(&mut h, w, RunId(1), &why);
    assert_eq!(h.reader.engine_observations().expect("read").len(), 2);
}

#[test]
fn a_work_that_had_ended_and_lacks_what_the_engine_handed_out_for_it_has_an_observation_of_the_engine_said_so() {
    let (mut h, w) = started();
    h.on(w, Event::Cancelled { why: None });
    // It has ended once the round it is being stopped of has come back.
    h.stops(w);
    let now = h.now();
    let lacks = Lacks::Cell("nowhere".into());
    let paused = h
        .dm()
        .pause_stray(now, w, &Effect::Release { end: End::Cancelled }, &lacks, ENGINE)
        .expect("the driver goes on");
    assert!(paused.observed);
    let kept = h.reader.engine_observations().expect("the observations are read");
    assert_eq!(kept.len(), 1);
    assert_eq!(
        kept[0].text,
        format!(
            "The engine handed out the letting go of what the work holds for the work {w}, which had ended and lacks \
             it, so that nothing was paused. The cause: the flow has no cell `nowhere`."
        )
    );
    assert_eq!(kept[0].engine_work, Some(w));
}

// A work that had ended and was not taken by the store as the engine held it has no pause to say it either: the
// observation says which work and why, in the store's words, and the work is left as it was.
#[test]
fn a_work_that_had_ended_and_was_not_taken_by_the_store_has_an_observation_of_the_engine_said_so() {
    let (mut h, w) = started();
    h.on(w, Event::Cancelled { why: None });
    // It has ended once the round it is being stopped of has come back.
    h.stops(w);
    let before = pauses(&h, w);
    let now = h.now();
    let paused = h
        .dm()
        .pause_unsaved(now, w, &divergence(), ENGINE)
        .expect("the driver goes on");
    h.check();
    assert_eq!(
        paused,
        Paused {
            todos: Vec::new(),
            observed: true
        }
    );
    assert_eq!(pauses(&h, w), before);
    let kept = h.reader.engine_observations().expect("the observations are read");
    assert_eq!(kept.len(), 1);
    let o = &kept[0];
    assert_eq!(o.engine_work, Some(w));
    assert_eq!(o.project.as_deref(), Some(ENGINE));
    assert_eq!(o.reported_by.as_deref(), Some(PROJECT));
    assert_eq!(
        o.title.as_deref(),
        Some("A save the store did not take for a work that had ended")
    );
    let said = format!(
        "The store did not take what happened to the work {w}, which had ended, as the engine held it, so that \
         nothing was kept and nothing was paused. The cause: "
    );
    assert!(o.text.starts_with(&said), "{}", o.text);
    assert!(o.text.contains("holds something else"), "{}", o.text);
    assert!(o.text.ends_with('.'), "{}", o.text);
}

// A work whose round is being stopped has not ended, and takes no pause, as one that has ended takes none: what it
// refuses, what the engine handed out for it that it lacks and what the store did not take of it are each an
// observation of the engine that says it is being stopped, and nothing is written to the work. Fails where the pause
// the work takes adds nothing and the observation is not made.
#[test]
fn a_work_whose_round_is_being_stopped_takes_no_pause_and_the_engine_adds_an_observation_for_what_it_could_not_take() {
    let (mut h, w) = started();
    h.on(w, Event::Cancelled { why: None });
    assert!(matches!(h.decision(w), Decision::Busy { .. }));
    let before = pauses(&h, w);
    let why = Refused::NoSuchRound {
        run: RunId(1),
        round: 3,
    };
    let paused = refused_round(&mut h, w, RunId(1), &why);
    assert_eq!(
        paused,
        Paused {
            todos: Vec::new(),
            observed: true
        }
    );
    let now = h.now();
    let lacks = Lacks::Cell("nowhere".into());
    let paused = h
        .dm()
        .pause_stray(now, w, &Effect::Release { end: End::Cancelled }, &lacks, ENGINE)
        .expect("the driver goes on");
    assert!(paused.observed);
    let now = h.now();
    let paused = h
        .dm()
        .pause_unsaved(now, w, &divergence(), ENGINE)
        .expect("the driver goes on");
    h.check();
    assert!(paused.observed);
    assert_eq!(pauses(&h, w), before);
    let kept = h.reader.engine_observations().expect("the observations are read");
    // The newest is first.
    let titles: Vec<_> = kept.iter().map(|o| o.title.as_deref()).collect();
    assert_eq!(
        titles,
        [
            Some("A save the store did not take for a work that was being stopped"),
            Some("Something handed out for a work that was being stopped, which it lacks"),
            Some("A refusal for a work that was being stopped"),
        ]
    );
    for o in &kept {
        assert_eq!(o.engine_work, Some(w));
        assert_eq!(o.project.as_deref(), Some(ENGINE));
    }
    assert_eq!(
        kept[2].text,
        format!(
            "What a carrier gave of a round of run 1 was refused by the work {w}, which was being stopped, so that \
             nothing was paused. The cause: run 1 has no round 3 that began."
        )
    );
    // Once the round has come back the work has ended, and what is said of it says so.
    h.stops(w);
    refused_round(&mut h, w, RunId(1), &why);
    let kept = h.reader.engine_observations().expect("the observations are read");
    assert_eq!(kept.len(), 4);
    assert_eq!(kept[0].title.as_deref(), Some("A refusal for a work that had ended"));
}

// What the work in memory holds is what the store keeps whenever a refusal ends a step: the write of whether its item
// runs, as the item is opened, calls for the write of what begins the work, which is refused; the work is left as it
// was, though the step's first event had been taken, and the engine pauses it for what it refused. Fails where the
// first event is left in memory, the next save keeping it unseen.
#[test]
fn a_refusal_after_the_first_event_of_a_step_leaves_the_work_as_the_store_keeps_it() {
    // The flow is compiled without the checks the engine runs before it runs a flow, which refuse a start that is a
    // choice: what begins a work is written with no value, which a choice refuses, as the work first comes to run.
    let choosing = choosing();
    assert!(!driver::faults(&choosing).is_empty());
    let mut h = H::with(vec![choosing]);
    let (item, w) = h.add(new_item("a", &[], "choosing"));
    h.open(item);
    // The work is the one the store kept: not started, still outside the scope as it was added, and paused.
    let kept = h.d().work(w).expect("the work");
    assert!(kept.work.records.started.is_empty());
    assert_eq!(
        decide::stop_value(&kept.flow.flow, &kept.work.records).as_deref(),
        Some(driver::OUT)
    );
    let (by, why) = pause_of(&h, w).expect("the engine paused the work");
    assert_eq!(by, Pauser::Engine);
    assert!(
        why.starts_with("The engine's write of whether the work's item runs was refused by the work."),
        "{why}"
    );
}

// A source outside the works that a work refuses pauses that work alone: the others take what it says, and the driver
// is not stopped.
#[test]
fn what_a_source_outside_the_works_says_that_a_work_refuses_pauses_that_work_and_the_others_are_written() {
    let flow = r#"
        name = "heading"
        order = ["look", "merge"]
        [limits]
        runs = 3
        returns = 2
        calls = 3
        leaves = 3
    "#;
    let parts = [
        ("lines/main.toml", ""),
        (
            "blocks/main.toml",
            "values = [\"red\", \"green\"]\ndefault = \"green\"\nfrom = \"main\"\n",
        ),
        ("blocks/seen.toml", ""),
        ("blocks/merged.toml", "shown = true\n"),
    ];
    let look = r#"
        title = "Look"
        kind = "agent"
        line = "main"
        task = "Look at main."
        watches = ["main"]
        outputs = ["seen"]

        [kinds]
        main = "last_and_latest"
    "#;
    let merge = r#"
        title = "Merge"
        kind = "engine"
        act = "merge"
        watches = ["seen"]
        outputs = ["merged"]
    "#;
    // What a source outside says is written with no value, which a block that is a choice refuses, in every work of its
    // flow: the flow is compiled without the checks the engine runs, which a block of this kind does not pass.
    let mut h = H::with(vec![
        compiled(flow, &parts, &[("look", look), ("merge", merge)]),
        short(),
    ]);
    let (_, a) = h.add(new_item("a", &[], "heading"));
    let (_, b) = h.add(new_item("b", &[], "heading"));
    let (_, other) = h.add(new_item("c", &[], "short"));
    for w in [a, b, other] {
        h.let_on(w);
    }
    h.outside("main", "red");
    let reason = |w| pause_of(&h, w);
    let said = Some((
        Pauser::Engine,
        "The write of what a source outside the works says, to the block `main` was refused by the work. The cause: the \
         block `main` is a choice, and was written with no value."
            .to_string(),
    ));
    assert_eq!((reason(a), reason(b)), (said.clone(), said));
    assert_eq!(reason(other), None);
    assert!(h.d().fault().is_none());
}

// A save the store did not take, because the work as the engine held it differs from the rows it keeps, saved nothing
// and left the store sound: the owner's command is refused with that, the work is as the store keeps it, and whoever
// asked pauses it, as it does for a refusal; the driver goes on.
#[test]
fn a_save_the_store_did_not_take_as_the_work_was_held_pauses_that_work_and_the_driver_goes_on() {
    let mut h = H::new();
    let (_, a) = h.add(new_item("a", &[], "judged"));
    let (_, b) = h.add(new_item("b", &[], "judged"));
    h.let_on(a);
    h.let_on(b);
    h.arm(Plan::Diverge { n: 1 });
    let now = h.now();
    let event = Event::Paused {
        by: Pauser::Person,
        why: Some("Wait for me.".to_string()),
        waits_for: Vec::new(),
        batch: None,
    };
    let got = h.dm().happened(now, a, event).expect_err("the store did not take it");
    assert_eq!(got, Failed::Unsaved(divergence()));
    assert!(h.failed());
    // Nothing of what was asked was kept, and the refusal pauses nothing by itself.
    assert_eq!(pause_of(&h, a), None);
    let now = h.now();
    let paused = h
        .dm()
        .pause_unsaved(now, a, &divergence(), ENGINE)
        .expect("the driver goes on");
    assert_eq!(paused, Paused::default());
    // The work is paused, by the engine and not by the owner whose pause was not kept, saying why.
    let (by, why) = pause_of(&h, a).expect("the work is paused");
    assert_eq!(by, Pauser::Engine);
    assert!(why.contains("did not match what the store keeps"), "{why}");
    assert!(why.contains("holds something else"), "{why}");
    assert!(h.d().fault().is_none());
    // The work in memory is the work the store keeps, which the harness checks, and the other work goes on.
    assert_eq!(pause_of(&h, b), None);
    h.hands_in(b, &[("text", None)]);
    h.check();
}

// A work whose records the engine cannot hold as it starts (here, a round the records give no time) does not stop the
// engine: the driver opens, holds that work at fault, and the others go on; the engine adds an observation of its own
// project that says which work and why, once, since it reads the records again only as it starts.
#[test]
fn a_work_whose_records_the_engine_cannot_read_as_it_starts_is_held_at_fault_and_the_driver_opens() {
    let mut h = H::new();
    let (_, a) = h.add(new_item("a", &[], "judged"));
    let (_, b) = h.add(new_item("b", &[], "judged"));
    h.let_on(a);
    h.let_on(b);
    let (opened, _) = open_with_plan(&h.db, Plan::Untimed { work: a }, Time(h.clock));
    // The driver opened closes the scope in the store beside the harness's, which is not the one tested from here on.
    h.checking = false;
    let (mut driver, todos) = opened.expect("the driver opens, though the records of one work cannot be read");
    assert!(driver.fault().is_none());
    // The work whose records cannot be read is held at fault, as there is nothing to decide of it; the work that can be
    // read stands outside the running scope, which the engine closed as it started, and still has what it was to do.
    let hold = driver.fault_hold(a).expect("the driver stopped the work");
    assert_eq!(
        hold.cause,
        Some(driver::FaultCause::Refused(Refused::RunLacks {
            run: decide::RunId(1),
            what: "the time of one of its rounds",
        }))
    );
    assert!(driver.scope().is_empty());
    assert!(decide::pause(&driver.work(b).expect("the work").work.records).is_none());
    assert!(todos.iter().any(|todo| todo.work == b), "{todos:?}");
    // The observation says which work and why, in the project of the engine, reported by the project of the work.
    assert_eq!(h.reader.engine_observations().expect("read").len(), 0);
    let now = h.now();
    assert_eq!(driver.note_unreadable(now, ENGINE), Ok(true));
    let kept = h.reader.engine_observations().expect("the observations are read");
    assert_eq!(kept.len(), 1);
    let o = &kept[0];
    assert_eq!(o.engine_work, Some(a));
    assert_eq!(o.project.as_deref(), Some(ENGINE));
    assert_eq!(o.reported_by.as_deref(), Some(PROJECT));
    assert_eq!(o.title.as_deref(), Some("A work the engine could not hold"));
    assert_eq!(
        o.text,
        format!(
            "The engine's reading of the work's records as it started was refused by the work {a}, so that the engine \
             holds it at fault and decides nothing more of it until the engine starts again. The cause: the work's \
             records of run 1 lack the time of one of its rounds, so the run cannot be carried on."
        )
    );
    // Added once.
    assert_eq!(driver.note_unreadable(now, ENGINE), Ok(false));
    assert_eq!(h.reader.engine_observations().expect("read").len(), 1);
}

// A store that fails otherwise has not shown it is sound: the driver stops, as it did.
#[test]
fn a_save_the_store_failed_to_make_still_stops_the_driver() {
    let (mut h, a) = started();
    h.arm(Plan::Fail {
        op: Some(Op::Save),
        n: 1,
        on: false,
    });
    let now = h.now();
    let event = Event::Paused {
        by: Pauser::Person,
        why: None,
        waits_for: Vec::new(),
        batch: None,
    };
    let got = h.dm().happened(now, a, event).expect_err("the store failed");
    assert!(matches!(got, Failed::Stopped { .. }), "{got:?}");
    assert!(h.d().fault().is_some());
}
