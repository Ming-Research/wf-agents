use decide::{CellId, RunId, Seq};
use driver::history::{ForkOrigin, LaterRounds, Tally, line_now};
use work::{Ran, RanOn, SaidSession, Session, Spent, Why, Work, sessions};

const LINE: &str = "engineer";

fn append_run(work: &mut Work, cell: &CellId, at: u64, attempt: usize, id: &str) -> RunId {
    let run = RunId(work.name());
    work.records.push_started(decide::Started {
        run,
        cell: cell.clone(),
        at: Seq(at),
        because: Vec::new(),
        basis: Default::default(),
    });
    work.records.push_rounds(decide::Round { run, at: Seq(at + 1) });
    work.given.insert((run, 1), work::Given::Task);
    let tried = Seq(at + 2);
    let on = RanOn {
        program: "codex".to_string(),
        level: "1".to_string(),
        model: "model".to_string(),
        effort: None,
        account: None,
        directory: None,
    };
    work.ran.push(Ran {
        at: tried,
        run,
        round: 1,
        attempt: 1,
        on: on.clone(),
    });
    if attempt == 2 {
        work.ran.push(Ran {
            at: Seq(at + 3),
            run,
            round: 1,
            attempt,
            on,
        });
    }
    work.said_sessions.push(SaidSession {
        at: Seq(at + 4),
        run,
        round: 1,
        attempt,
        id: id.to_string(),
    });
    work.records.push_returned(decide::Returned {
        run,
        at: Seq(at + 5),
        ended: decide::Ending::CameBack,
        calls_line: None,
        failed: None,
    });
    work.spent.insert((run, 1), Spent::NOTHING);
    work.moments.push(work::Moment {
        from: tried,
        at: work::Time(at * 100),
        launch: None,
        applied: None,
    });
    run
}

// The former fork reader walked attempts in record order and deduplicated rounds. The work's session readers
// still give the original rules for round starts and reported IDs. Check each request against those rules.
fn check_origin((origin, omitted): &(ForkOrigin, LaterRounds), work: &Work, source: RunId) {
    let began = sessions::start(work, source, 1);
    let session = sessions::number_at(work, LINE, began);
    let same_session = |run, round| sessions::number_at(work, LINE, sessions::start(work, run, round)) == session;
    let mut later = Vec::new();
    for ran in work.ran.iter().filter(|r| same_session(r.run, r.round)) {
        let round = (ran.run, ran.round);
        if sessions::start(work, ran.run, ran.round) > began && !later.contains(&round) {
            later.push(round);
        }
    }
    let first = later
        .first()
        .map(|&(run, round)| sessions::first_try_at(work, run, round));
    assert_eq!(
        origin.first_later, first,
        "the first later attempt at the requested point"
    );
    assert_eq!(omitted.iter().collect::<Vec<_>>(), later);
    assert_eq!(origin.session, session);
    assert_eq!(origin.cache_next, first.and_then(|at| work.time_of(at)));
    assert_eq!(
        origin.session_id.as_deref(),
        sessions::said_id(work, LINE, |_, _| true, session)
    );
    assert_eq!(
        origin.last.as_ref(),
        work.ran.iter().rev().find(|r| same_session(r.run, r.round))
    );
}

#[test]
fn fork_snapshots_survive_round_appends_across_index_mode_switches() {
    let mut flow = repo_flows::deliver();
    flow.cells[0].line = Some(LINE.to_string());
    let outline = flow::Outline::of(&flow);
    let cell = &outline.cells[0].id;
    let model = |_: &str, model: &str| model.to_string();
    let line_of = |cell: &CellId| outline.cell(cell)?.line.clone();
    let from = |block: &decide::BlockId| outline.from.get(block).cloned();
    let mut work = Work::default();
    work.moments.push(work::Moment {
        from: Seq(1),
        at: work::Time(100),
        launch: None,
        applied: None,
    });
    let source = append_run(&mut work, cell, 2, 1, "old");
    let source_origin = |tally: &Tally, work: &Work| tally.fork_origin(work, source, 1).expect("the origin");
    let mut tally = Tally::of_installed(&flow, &work);
    tally.catch_up_outline(&outline, &work, &model);
    let before_append = (source_origin(&tally, &work), work.clone());

    append_run(&mut work, cell, 10, 2, "old");
    let indexed = tally.id();
    tally.catch_up_outline(&outline, &work, &model);
    assert_eq!(tally.id(), indexed, "ordinary appends are incremental");
    let before_switch = (source_origin(&tally, &work), work.clone());

    tally.catch_up(
        (None, work.readings.len()),
        &work,
        (&from, &line_now(&line_of)),
        &|cell| Some(cell.clone()),
        &model,
    );
    work.sessions.push(Session {
        at: Seq(16),
        line: LINE.to_string(),
        why: Why::Lost,
    });
    // Session loss preserves its number. A later recorded try belongs to that same session.
    append_run(&mut work, cell, 18, 2, "recreated");
    tally.catch_up(
        (None, work.readings.len()),
        &work,
        (&from, &line_now(&line_of)),
        &|cell| Some(cell.clone()),
        &model,
    );
    work.sessions.push(Session {
        at: Seq(24),
        line: LINE.to_string(),
        why: Why::Architect,
    });
    let new = append_run(&mut work, cell, 26, 1, "new");
    tally.catch_up_outline(&outline, &work, &model);

    let after_switch = source_origin(&tally, &work);
    check_origin(&after_switch, &work, source);
    assert!(after_switch.0.lost);
    assert_eq!(after_switch.0.session_id.as_deref(), Some("recreated"));
    let (new_session, _) = tally.fork_origin(&work, new, 1).expect("the new session");
    assert!(!new_session.lost);
    assert_eq!(new_session.session_id.as_deref(), Some("new"));
    check_origin(&before_append.0, &before_append.1, source);
    check_origin(&before_switch.0, &before_switch.1, source);
    assert!(!(before_switch.0).0.lost);
}
