//! A session of a line that began is recorded at its place, as what happened to the work; and what someone outside the
//! work adds as it takes something is taken before the walk decides.

use decide::Room;
use engine::{Gate, Session, Why, handle_then};

use super::*;

#[test]
fn a_new_session_of_a_line_is_recorded_at_its_place() {
    let (mut w, ..) = W::requested();
    let effects = w.on(Event::Anew {
        line: "other".to_string(),
        why: Why::Flagged,
    });
    assert_eq!(effects, [], "the round under way goes on");
    let at = w.work.tick();
    assert_eq!(
        w.work.sessions,
        [Session {
            at: Seq(at.0 - 1),
            line: "other".to_string(),
            why: Why::Flagged,
        }]
    );
}

#[test]
fn a_new_session_of_a_line_the_flow_has_no_cell_on_is_refused() {
    let (mut w, ..) = W::requested();
    let why = w.refused(Event::Anew {
        line: "elsewhere".to_string(),
        why: Why::Flagged,
    });
    assert_eq!(why, Refused::NoSuchLine("elsewhere".to_string()));
}

#[test]
fn each_try_of_the_round_under_way_is_recorded_with_what_it_ran_on() {
    let (mut w, run, _) = W::requested();
    let on = |model: &str| engine::RanOn {
        program: "claude".to_string(),
        level: "1".to_string(),
        model: model.to_string(),
        effort: None,
        directory: None,
        account: None,
    };
    let ran = |attempt, model| Event::Ran {
        run,
        attempt,
        on: on(model),
    };
    assert_eq!(w.on(ran(1, "a")), []);
    w.on(ran(2, "b"));
    let recorded: Vec<(usize, usize, &str)> = (w.work.ran.iter())
        .map(|r| (r.round, r.attempt, r.on.model.as_str()))
        .collect();
    assert_eq!(recorded, [(1, 1, "a"), (1, 2, "b")]);
    w.returns(run, hands_in(&[("text", None)]));
    let why = w.refused(ran(1, "c"));
    assert_eq!(why, Refused::NoRoundUnderWay(run), "no round of the run is under way");
}

#[test]
fn what_follows_from_outside_is_taken_before_the_walk_decides() {
    let (mut w, run, _) = W::requested();
    // As the writer's round ends, its run finishes, and then the outside writes `main`, which the writer reads: the
    // walk runs the writer again for it, where without the write the judge would run.
    let mut then = |_: &Compiled, _: &Work| vec![wrote("main", Outsider::Outside, true, None)];
    let now = w.tick();
    let came = hands_in(&[("text", None)]);
    let effects = handle_then(
        &w.flow,
        &mut w.work,
        now.into(),
        Event::Returned {
            run,
            came,
            spent: spent(1),
        },
        Room::FREE,
        Gate::Open,
        &mut then,
    )
    .expect("taken");
    assert_eq!(w.work.records.written.last().map(|w| w.block.as_str()), Some("main"));
    let (next, cell, number, given) = round(&effects);
    assert_eq!((cell.as_str(), number, given), ("write", 1, Given::Task));
    assert_ne!(next, run, "a new run of the writer");
    assert!(
        w.work.records.finished.iter().any(|f| f.run == run),
        "the run finished first"
    );
}

// What follows from outside reads the work as the step grew it at the step's time, and what it adds is of the same
// step: the step's moment is recorded before it reads the work, once. Fails where the moment comes after what follows
// read the work, which gave the step's entries the time of the moment before, or where a step records two moments.
#[test]
fn the_steps_moment_is_recorded_before_what_follows_reads_the_work_and_once() {
    let (mut w, run, _) = W::requested();
    let moments = w.work.moments.len();
    let now = w.tick();
    let latest = |work: &Work| work.time_of(Seq(work.tick().0 - 1));
    let mut read = None;
    let mut then = |_: &Compiled, work: &Work| {
        read = Some(latest(work));
        vec![wrote("main", Outsider::Outside, true, None)]
    };
    handle_then(
        &w.flow,
        &mut w.work,
        now.into(),
        Event::Returned {
            run,
            came: hands_in(&[("text", None)]),
            spent: spent(1),
        },
        Room::FREE,
        Gate::Open,
        &mut then,
    )
    .expect("taken");
    assert_eq!(
        read,
        Some(Some(now)),
        "what follows reads the step's entries at the step's time"
    );
    assert_eq!(w.work.moments.len(), moments + 1, "the step records one moment");
    assert_eq!(latest(&w.work), Some(now), "what follows added is of the step's moment");
}

// A step whose event adds nothing, where only what follows from outside adds an entry: the step's moment is recorded at
// its end, once, and what was added is of it. Fails where such a step records no moment, or two.
#[test]
fn a_steps_moment_is_recorded_at_its_end_where_only_what_follows_adds_an_entry() {
    let (mut w, ..) = W::requested();
    let moments = w.work.moments.len();
    let now = w.tick();
    let before = w.work.tick();
    let mut then = |_: &Compiled, _: &Work| vec![wrote("main", Outsider::Outside, true, None)];
    handle_then(
        &w.flow,
        &mut w.work,
        now.into(),
        Event::Look,
        Room::FREE,
        Gate::Open,
        &mut then,
    )
    .expect("taken");
    assert!(w.work.tick() > before, "what follows added an entry");
    assert_eq!(w.work.moments.len(), moments + 1, "the step records one moment");
    assert_eq!(
        w.work.time_of(Seq(w.work.tick().0 - 1)),
        Some(now),
        "what follows added is of the step's moment"
    );
}

// A session a round began or compacted is recorded even where that round is the one a safety refusal stopped, while a
// request for a new session is refused there: the requests alone are held back. Fails where a recorded session is
// refused (the compaction of a stopped round is lost), or where a request is taken by a work that is stopped.
#[test]
fn a_work_a_safety_refusal_stopped_records_the_sessions_its_rounds_began_and_refuses_the_requests_for_one() {
    let (mut w, write, _) = W::requested();
    w.on(Event::Failed {
        run: write,
        why: "the service refused".to_string(),
        failure: decide::run::Failure::Flagged,
        resets: None,
        hindrance: None,
        spent: spent(1),
    });
    assert!(w.work.safety_refusal().is_some(), "the work is stopped by the refusal");
    for why in [Why::Architect, Why::Owner] {
        let refused = w.refused(Event::Anew {
            line: "other".to_string(),
            why,
        });
        assert_eq!(refused, Refused::SafetyStop);
    }
    for why in [Why::Compacted, Why::Lost, Why::Guarded, Why::TooLong] {
        w.on(Event::Anew {
            line: "other".to_string(),
            why: why.clone(),
        });
        assert_eq!(w.work.sessions.last().map(|s| s.why.clone()), Some(why));
    }
    assert_eq!(w.work.sessions.len(), 4);
}
