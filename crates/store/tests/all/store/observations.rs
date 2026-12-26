//! A run registers the first occurrence of each observation text in the work, from its returns in order.
//! An architect can add observations. Observations can be titled, tagged, taken in by an item or deleted.

use store::{
    FromRound, ItemNumber, LayerKind, MachineFaultKey, NewObservation, NotMade, Observation, ObservationChange,
    ObservationStatus, Observations, Refusal, RunnerLayer, Selection, TagCount,
};
use work::Said;

use super::*;

/// What is said beside a return's work: these observations.
pub(crate) fn observing(observations: &[&str]) -> Box<Said> {
    Box::new(Said {
        observations: observations.iter().map(|&o| o.into()).collect(),
        ..Said::default()
    })
}

/// What came back: these blocks handed in, with these observations.
fn handing_in(blocks: &[(&str, Option<&str>)], observations: &[&str]) -> Came {
    Came {
        said: observing(observations),
        ..hands_in(blocks)
    }
}

/// Every observation the file holds, as the page reads them.
pub(crate) fn kept(path: &Path) -> Vec<Observation> {
    (Observations::open(path).expect("the observations open"))
        .all()
        .expect("the observations are read")
}

/// The run whose round is under way.
fn running(d: &Driver) -> RunId {
    d.under_way().0
}

#[test]
fn each_observation_of_a_return_taken_is_kept_once_with_where_it_came_from() {
    let mut d = Driver::saved();
    d.wrote("request", Outsider::Person, None);
    let run = running(&d);
    d.end(handing_in(
        &[("text", None)],
        &["The greeting has no test.", "The lexer drops a token."],
    ));
    assert!(
        d.work.records.finished.iter().any(|f| f.run == run),
        "the writer's return was not taken"
    );
    let at = Time(d.clock);
    let s = d.saving.as_ref().expect("saved after each event");
    let (work, path) = (s.work, s.db.path.clone());
    let from = |number: u64, text: &str| Observation {
        number,
        text: text.to_string(),
        title: None,
        tags: Vec::new(),
        project: Some("one".to_string()),
        reported_by: Some("one".to_string()),
        round: Some(FromRound {
            work,
            item: ItemNumber(1),
            item_title: "the item".to_string(),
            cell: "write".to_string(),
            run,
            round: 1,
        }),
        engine_work: None,
        kept: at,
        taken_in_by: None,
        handled: false,
    };
    // The newest first.
    let both = vec![
        from(2, "The lexer drops a token."),
        from(1, "The greeting has no test."),
    ];
    assert_eq!(kept(&path), both);
    // What follows keeps them as they are: the judge's return, taken, carries none.
    d.end(hands_in(&[("opinions", None), ("verdict", Some("yes"))]));
    assert_eq!(kept(&path), both);
    // Saved again whole, the work keeps nothing more.
    let s = d.saving.as_mut().expect("saved after each event");
    s.store.save(s.work, &d.work).expect("the work is saved again");
    assert_eq!(kept(&path), both);
}

#[test]
fn each_return_of_a_run_keeps_its_own_observations_the_one_sent_back_and_the_one_taken() {
    let mut d = Driver::saved();
    d.wrote("request", Outsider::Person, None);
    let run = running(&d);
    // The writer hands in the judge's verdict, which it may not write: the return is sent back with its observation.
    let first = "Said in a return sent back.";
    let second = "Said in the return taken.";
    d.end(Came {
        said: observing(&[first]),
        ..wanting()
    });
    assert!(
        !d.work.records.finished.iter().any(|f| f.run == run),
        "the return was taken"
    );
    let s = d.saving.as_ref().expect("saved");
    let path = s.db.path.clone();
    let kept_now = |path: &Path| -> Vec<(u64, String, RunId, usize)> {
        let mut all: Vec<_> = (kept(path).into_iter())
            .map(|o| {
                let round = o.round.expect("kept from a round");
                (o.number, o.text, round.run, round.round)
            })
            .collect();
        all.reverse();
        all
    };
    // A run keeps its observations as it finishes: until then none is kept.
    assert!(
        kept_now(&path).is_empty(),
        "an observation was kept before its run finished"
    );
    d.work = s.db.open().load(s.work).expect("the unfinished run loads");
    assert_eq!(running(&d), run);
    assert_reports(&d.work, run, 1, &[first]);
    d.end(handing_in(&[("text", None)], &[first, second]));
    assert_eq!(
        kept_now(&path),
        [(1, first.to_string(), run, 1), (2, second.to_string(), run, 2)]
    );
    let s = d.saving.as_mut().expect("saved after each event");
    s.store.save(s.work, &d.work).expect("the work is saved again");
    let loaded = s.db.open().load(s.work).expect("the finished run loads");
    assert_eq!(positions(&loaded), [(run, 1, 1), (run, 2, 2)]);
    assert_reports(&loaded, run, 1, &[first]);
    assert_reports(&loaded, run, 2, &[first, second]);
}

fn assert_reports(work: &Work, run: RunId, round: usize, reports: &[&str]) {
    let work::Back::Returned { said, .. } = &*work.back[&(run, round)] else {
        panic!("round {round} did not keep its return");
    };
    assert_eq!(
        said.observations.iter().map(AsRef::as_ref).collect::<Vec<&str>>(),
        reports
    );
}

fn positions(work: &Work) -> Vec<(RunId, usize, usize)> {
    work.observed
        .positions()
        .iter()
        .map(|o| (o.run, o.round, o.n))
        .collect()
}

#[test]
fn a_loaded_work_keeps_earlier_duplicate_rows_and_registers_only_new_reports() {
    let mut d = Driver::saved();
    d.wrote("request", Outsider::Person, None);
    let writer = running(&d);
    let first = "The file format has no test.";
    let new = "The reader accepts an incomplete file.";
    d.end(handing_in(&[("text", None)], &[first, first]));
    let s = d.saving.as_ref().expect("saved");
    let path = s.db.path.clone();
    // A store written before exact comparison could number both positions.
    Connection::open(&path)
        .expect("the database opens")
        .execute(
            "INSERT INTO observations (work, run, round, n, text) VALUES (?1, ?2, 1, 2, ?3)
             ON CONFLICT (work, run, round, n) DO NOTHING",
            (s.work.0, writer.0, first),
        )
        .expect("the old duplicate row is present");
    let observations = Observations::open(&path).expect("the observations open");
    let why = "The earlier reports were handled.";
    let at = Time(d.clock);
    assert_eq!(
        observations.change(
            why,
            &[(1, ObservationChange::Deleted), (2, ObservationChange::Deleted)],
            at
        ),
        Ok(Ok(vec![true, true]))
    );
    let deletion = [(at.0, r#""Deleted""#.to_string(), why.to_string())];
    for number in [1, 2] {
        assert_eq!(kept_changes(&path, number), deletion);
    }
    d.work = s.db.open().load(s.work).expect("the old rows load");
    assert_eq!(positions(&d.work), [(writer, 1, 1), (writer, 1, 2)]);
    let judge = running(&d);
    d.end(handing_in(
        &[("opinions", None), ("verdict", Some("yes"))],
        &[first, new],
    ));
    let s = d.saving.as_ref().expect("saved");
    let loaded = s.db.open().load(s.work).expect("the new rows load");
    assert_eq!(positions(&loaded), [(writer, 1, 1), (writer, 1, 2), (judge, 1, 2)]);
    assert_eq!(
        texts_in_rows(&path),
        [(1, first.to_string()), (2, first.to_string()), (3, new.to_string())]
    );
    assert_reports(&loaded, writer, 1, &[first, first]);
    assert_reports(&loaded, judge, 1, &[first, new]);
    for number in [1, 2] {
        assert_eq!(kept_changes(&path, number), deletion);
    }
}

#[test]
fn reports_differing_only_in_edge_whitespace_keep_their_exact_text_after_restart() {
    let mut d = Driver::saved();
    d.wrote("request", Outsider::Person, None);
    let writer = running(&d);
    let padded = "\tThe reader drops a record.\u{00a0}";
    let without_tab = "The reader drops a record.\u{00a0}";
    let without_space = "\tThe reader drops a record.";
    let plain = "The reader drops a record.";
    d.end(handing_in(&[("text", None)], &[padded]));

    let s = d.saving.as_ref().expect("saved");
    d.work = s.db.open().load(s.work).expect("the writer's observation loads");
    let judge = running(&d);
    let reports = [padded, without_tab, without_space, plain];
    d.end(handing_in(&[("opinions", None), ("verdict", Some("yes"))], &reports));

    let s = d.saving.as_ref().expect("saved");
    let loaded = s.db.open().load(s.work).expect("the judge's observations load");
    assert_reports(&loaded, writer, 1, &[padded]);
    assert_reports(&loaded, judge, 1, &reports);
    assert_eq!(
        positions(&loaded),
        [(writer, 1, 1), (judge, 1, 2), (judge, 1, 3), (judge, 1, 4)]
    );
    assert_eq!(
        texts_in_rows(&s.db.path),
        [
            (1, padded.to_string()),
            (2, without_tab.to_string()),
            (3, without_space.to_string()),
            (4, plain.to_string()),
        ]
    );
}

/// The texts the rows of the observations hold, by number, as a query reads them.
fn texts_in_rows(path: &Path) -> Vec<(u64, String)> {
    let db = Connection::open(path).expect("the database opens");
    let mut query = db
        .prepare("SELECT number, text FROM observations ORDER BY number")
        .expect("the texts are read");
    let rows = query
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))
        .expect("the texts are read");
    rows.collect::<Result<_, _>>().expect("the texts are read")
}

// The row of an observation a run kept holds its text, as an architect's does, so that a query reads it where the
// return does not open to it: the one of a return sent back, which an earlier save held, and the one of the return
// taken. Fails where a row is kept without its text, as it was before.
#[test]
fn the_row_of_an_observation_a_run_kept_holds_its_text() {
    let mut d = Driver::saved();
    d.wrote("request", Outsider::Person, None);
    d.end(Came {
        said: observing(&["Said in a return sent back."]),
        ..wanting()
    });
    let path = d.saving.as_ref().expect("saved").db.path.clone();
    assert!(
        texts_in_rows(&path).is_empty(),
        "an observation was kept before its run finished"
    );
    d.end(handing_in(
        &[("text", None)],
        &["First of the return taken.", "Second of the return taken."],
    ));
    let observations = Observations::open(&path).expect("the observations open");
    observations
        .add(&adding("Added by the architect."), Time(9_000))
        .expect("an observation is added");
    assert_eq!(
        texts_in_rows(&path),
        [
            (1, "Said in a return sent back.".to_string()),
            (2, "First of the return taken.".to_string()),
            (3, "Second of the return taken.".to_string()),
            (4, "Added by the architect.".to_string()),
        ]
    );
}

// An observation of a run whose return the work does not hold, or holds with fewer texts, is a fault of the save naming
// the observation's place, and keeps no row: a row with no text is never kept for it. Fails where the save keeps a row
// with no text, or leaves the observation out and says nothing.
#[test]
fn an_observation_whose_text_the_work_does_not_hold_is_a_fault_of_the_save_and_keeps_no_row() {
    let mut d = Driver::saved();
    d.wrote("request", Outsider::Person, None);
    let run = running(&d);
    d.end(handing_in(&[("text", None)], &["The only one."]));
    let path = d.saving.as_ref().expect("saved").db.path.clone();
    let mut changed = d.work.clone();
    let mut positions = changed.observed.positions().clone();
    positions.push(work::Observed { run, round: 1, n: 2 });
    changed.observed = work::observations::Observations::for_part(positions);
    let s = d.saving.as_mut().expect("saved after each event");
    match s.store.save(s.work, &changed) {
        Err(store::Fault::Value { table, message }) => {
            assert_eq!(table, "observations");
            assert!(
                message.starts_with("the text 2 of the observations of what came back of "),
                "{message}"
            );
        }
        other => panic!("not a fault of a value: {other:?}"),
    }
    assert_eq!(texts_in_rows(&path), [(1, "The only one.".to_string())]);
}

/// An observation an architect adds, of the project `one` and reported by it, with this text.
fn adding(text: &str) -> NewObservation {
    NewObservation {
        text: text.to_string(),
        title: None,
        tags: Vec::new(),
        project: "one".to_string(),
        reported_by: "one".to_string(),
        engine_work: None,
    }
}

/// The changes of the observation of this number the database keeps, in order: when each was made, the change as it is
/// kept, and why.
fn kept_changes(path: &Path, number: u64) -> Vec<(u64, String, String)> {
    let db = Connection::open(path).expect("the database opens");
    let mut query = db
        .prepare("SELECT at, change, why FROM observation_changes WHERE observation = ?1 ORDER BY n")
        .expect("the changes are read");
    let rows = query
        .query_map([number], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))
        .expect("the changes are read");
    rows.collect::<Result<_, _>>().expect("the changes are read")
}

/// A store with the one item and its work, and its file's path.
fn with_an_item() -> (Db, Store, WorkNumber) {
    let db = Db::new();
    let mut store = db.open();
    let work = first_work(&mut store);
    (db, store, work)
}

#[test]
fn an_added_observation_is_numbered_after_the_kept_ones_and_says_which_project_it_is_of_and_who_reported_it() {
    let mut d = Driver::saved();
    d.wrote("request", Outsider::Person, None);
    d.end(handing_in(&[("text", None)], &["From the run."]));
    let path = d.saving.as_ref().expect("saved").db.path.clone();
    let observations = Observations::open(&path).expect("the observations open");
    let new = NewObservation {
        text: "The merge cell names no tests.".to_string(),
        title: Some("Name the tests".to_string()),
        tags: vec!["tests".to_string(), "flow".to_string(), "tests".to_string()],
        project: "one".to_string(),
        reported_by: "two".to_string(),
        engine_work: None,
    };
    assert_eq!(observations.add(&new, Time(7_000)), Ok(2));
    let all = kept(&path);
    assert_eq!(all.iter().map(|o| o.number).collect::<Vec<_>>(), [2, 1]);
    assert_eq!(
        all[0],
        Observation {
            number: 2,
            text: "The merge cell names no tests.".to_string(),
            title: Some("Name the tests".to_string()),
            tags: vec!["flow".to_string(), "tests".to_string()],
            project: Some("one".to_string()),
            reported_by: Some("two".to_string()),
            round: None,
            engine_work: None,
            kept: Time(7_000),
            taken_in_by: None,
            handled: false,
        }
    );
    // One a run kept after it takes the next number, and the work's saving it again keeps nothing more.
    d.end(handing_in(
        &[("opinions", None), ("verdict", Some("yes"))],
        &["From the judge."],
    ));
    let s = d.saving.as_mut().expect("saved after each event");
    s.store.save(s.work, &d.work).expect("the work is saved again");
    let numbers: Vec<u64> = kept(&path).iter().map(|o| o.number).collect();
    assert_eq!(numbers, [3, 2, 1]);
}

#[test]
fn an_observation_the_engine_adds_says_the_work_it_was_added_for_and_no_other_does() {
    let (db, mut store, work) = with_an_item();
    let observations = Observations::open(&db.path).expect("the observations open");
    assert_eq!(observations.add(&adding("An architect's."), Time(1)), Ok(1));
    // None of the engine's is kept yet: none is read, though another is.
    assert_eq!(store.engine_observations(), Ok(Vec::new()));
    let engine = NewObservation {
        engine_work: Some(work),
        ..adding("The engine's.")
    };
    assert_eq!(store.add_observation(&engine, Time(2)), Ok(2));
    // What the engine reads back is its own alone, and says the work it was added for.
    let own = store.engine_observations().expect("the engine's observations are read");
    assert_eq!(own.len(), 1);
    assert_eq!((own[0].number, own[0].text.as_str()), (2, "The engine's."));
    assert_eq!(own[0].engine_work, Some(work));
    assert_eq!(own[0].round, None);
    assert_eq!(own[0].project.as_deref(), Some("one"));
    // The page's read gives both, the architect's with no work.
    let all = kept(&db.path);
    assert_eq!(
        all.iter().map(|o| (o.number, o.engine_work)).collect::<Vec<_>>(),
        [(2, Some(work)), (1, None)]
    );
    // It is deleted as any observation is, and is the engine's no more.
    assert_eq!(
        observations.change("Handled.", &[(2, ObservationChange::Deleted)], Time(3)),
        Ok(Ok(vec![true]))
    );
    assert_eq!(store.engine_observations(), Ok(Vec::new()));
}

// A step that became slower is said in an observation and kept as said in one transaction, so that it is read as said
// the moment its observation is kept, and a step said once cannot be said again: the same step on the same machine from
// the same commit is refused, and no second observation is kept for it, while another machine or unit is another step.
#[test]
fn an_observation_that_says_a_step_became_slower_is_kept_with_the_step_it_said_and_a_step_said_cannot_be_said_twice() {
    let (_db, mut store, work) = with_an_item();
    assert_eq!(store.slow_steps_said(), Ok(std::collections::BTreeMap::new()));
    let said = |machine: &str, unit: &str| store::SlowStep {
        base: "0123abc".to_string(),
        command: "rust".to_string(),
        step: "compiling".to_string(),
        unit: unit.to_string(),
        machine: machine.to_string(),
    };
    let engine = NewObservation {
        engine_work: Some(work),
        ..adding("A step became slower.")
    };
    assert_eq!(
        store.add_slow_step_observation(&engine, Time(2), &said("m", "carry")),
        Ok(1)
    );
    // What was said is read with the observation that said it and the project that reported it.
    let by = store::SlowStepSaid {
        observation: 1,
        project: "one".to_string(),
    };
    assert_eq!(
        store.slow_steps_said(),
        Ok(std::collections::BTreeMap::from([(said("m", "carry"), by)]))
    );
    // The same step is not said twice, and the observation of the attempt is not kept.
    assert!(
        store
            .add_slow_step_observation(&engine, Time(3), &said("m", "carry"))
            .is_err()
    );
    assert_eq!(store.engine_observations().expect("read").len(), 1);
    // Another machine, or another unit, is another step.
    assert_eq!(
        store.add_slow_step_observation(&engine, Time(4), &said("other", "carry")),
        Ok(2)
    );
    assert_eq!(
        store.add_slow_step_observation(&engine, Time(5), &said("m", "store")),
        Ok(3)
    );
    assert_eq!(store.slow_steps_said().expect("read").len(), 3);
    // One of a commit that names no work has none, and the engine still reads it as its own: it is named by the step it
    // said.
    let none = NewObservation {
        engine_work: None,
        ..adding("A step became slower from a commit of no work.")
    };
    let other = store::SlowStep {
        base: "4567def".to_string(),
        ..said("m", "carry")
    };
    assert_eq!(store.add_slow_step_observation(&none, Time(6), &other), Ok(4));
    let own = store.engine_observations().expect("read");
    assert_eq!(own.iter().map(|o| o.number).collect::<Vec<_>>(), [4, 3, 2, 1]);
    let nobody: Vec<u64> = (own.iter().filter(|o| o.engine_work.is_none()))
        .map(|o| o.number)
        .collect();
    assert_eq!(nobody, [4], "the one of a commit that names no work has no work");
}

// A machine's load said in an observation is kept with the machine and kind it said, in one transaction, and no second
// one is kept for the same machine and kind while the latest of them is not handled: an item whose work goes on has
// taken it in, or it is deleted. Another machine or kind is another. The engine reads it as its own though it names no
// work. Fails where one is kept while the latest is not handled, where one taken in by an item whose work was cancelled
// counts as handled, or where a machine and kind block another.
#[test]
fn an_observation_that_says_a_machine_is_loaded_is_kept_once_for_its_machine_and_kind_until_it_is_handled() {
    let (db, mut store, work) = with_an_item();
    let observations = Observations::open(&db.path).expect("the observations open");
    let say = |store: &mut Store, machine: &str, kind: &str, at: u64| {
        store.add_load_observation(&adding(&format!("{machine} {kind} at {at}.")), Time(at), machine, kind)
    };
    assert_eq!(say(&mut store, "14900k", "queue", 2), Ok(Some(1)));
    let own = store.engine_observations().expect("the engine's observations are read");
    assert_eq!(own.len(), 1, "the engine reads it as its own, though it names no work");
    assert_eq!((own[0].number, own[0].engine_work), (1, None));
    // The same machine and kind, while the latest is not handled, keeps nothing.
    assert_eq!(say(&mut store, "14900k", "queue", 3), Ok(None));
    assert_eq!(store.engine_observations().expect("read").len(), 1);
    // Another kind of the machine, and another machine, are others.
    assert_eq!(say(&mut store, "14900k", "hold", 4), Ok(Some(2)));
    assert_eq!(say(&mut store, "vps", "queue", 5), Ok(Some(3)));
    let change = |observation: u64, change: ObservationChange, at: u64| {
        assert_eq!(
            observations.change("Handled.", &[(observation, change)], Time(at)),
            Ok(Ok(vec![true]))
        );
    };
    // An item whose work goes on takes the first in: the next of its machine and kind is kept, and stands in its turn.
    change(1, ObservationChange::TakenIn(ItemNumber(1)), 6);
    assert_eq!(say(&mut store, "14900k", "queue", 7), Ok(Some(4)));
    assert_eq!(say(&mut store, "14900k", "queue", 8), Ok(None));
    // The item's work is cancelled: what it took in is not handled, and nothing is kept while it stands.
    change(4, ObservationChange::TakenIn(ItemNumber(1)), 9);
    assert_eq!(say(&mut store, "14900k", "queue", 10), Ok(Some(5)));
    change(5, ObservationChange::TakenIn(ItemNumber(1)), 11);
    let mut d = Driver::new();
    d.on(Event::Cancelled { why: None });
    store.save(work, &d.work).expect("the work is saved");
    assert_eq!(say(&mut store, "14900k", "queue", 12), Ok(None));
    // Deleted, it is handled for good.
    change(5, ObservationChange::Deleted, 13);
    assert_eq!(say(&mut store, "14900k", "queue", 14), Ok(Some(6)));
    // A job seen beside a measurement is a kind of its own: the latest observation of the other kinds does not hold it.
    assert_eq!(say(&mut store, "14900k", "beside", 15), Ok(Some(7)));
    assert_eq!(say(&mut store, "14900k", "beside", 16), Ok(None));
    // The fast requests of a project that took more of the machine than its history is a kind of its own too, read as the
    // engine's own, and kept once until it is handled.
    assert_eq!(say(&mut store, "14900k", "requests", 17), Ok(Some(8)));
    assert_eq!(say(&mut store, "14900k", "requests", 18), Ok(None));
    assert!(
        store.engine_observations().expect("read").iter().any(|o| o.number == 8),
        "the engine reads it as its own, so that `wait` counts it"
    );
    change(8, ObservationChange::Deleted, 19);
    assert_eq!(say(&mut store, "14900k", "requests", 20), Ok(Some(9)));
}

// What an observation of a project's fast requests said is kept with its project, machine, value judged, checks and job,
// and the latest of them is read whether or not its observation was handled: the engine itself judges whether it still
// stands. Any other project, machine, value, checks or job has its own. The engine reads each as its own, with the
// project it names. Fails where one key reads another's, an earlier report is read for a later one, a handled report is
// forgotten, or a number or line is not kept.
#[test]
fn what_an_observation_of_fast_requests_said_is_kept_for_its_key_alone() {
    let (db, mut store, _) = with_an_item();
    let observations = Observations::open(&db.path).expect("the observations open");
    let key = store::FastRequestKey {
        project: "one".to_string(),
        machine: "14900k".to_string(),
        judged: store::FastValue::Request,
        checks: "lint".to_string(),
        job: "tests".to_string(),
    };
    let kept = store::FastRequestKept {
        millis: 40_000,
        line: 10_000,
        usual: 9_000,
        more: false,
        heavier: true,
    };
    assert_eq!(store.fast_request_said(&key), Ok(None));
    let new = adding("A request ran long.");
    assert_eq!(store.add_fast_request_observation(&new, Time(2), &key, &kept), Ok(1));
    let later = store::FastRequestKept {
        millis: 50_000,
        more: true,
        heavier: false,
        ..kept
    };
    assert_eq!(store.add_fast_request_observation(&new, Time(3), &key, &later), Ok(2));
    assert_eq!(
        observations.change("Handled.", &[(2, ObservationChange::Deleted)], Time(4)),
        Ok(Ok(vec![true]))
    );
    let said = store::FastRequestSaid {
        observation: 2,
        at: Time(3),
        kept: later,
    };
    assert_eq!(store.fast_request_said(&key), Ok(Some(said)));
    for other in [
        store::FastRequestKey {
            project: "two".to_string(),
            ..key.clone()
        },
        store::FastRequestKey {
            machine: "vps".to_string(),
            ..key.clone()
        },
        store::FastRequestKey {
            judged: store::FastValue::Hour,
            ..key.clone()
        },
        store::FastRequestKey {
            checks: String::new(),
            ..key.clone()
        },
        store::FastRequestKey {
            job: "proof".to_string(),
            ..key.clone()
        },
    ] {
        assert_eq!(store.fast_request_said(&other), Ok(None), "{other:?}");
    }
    let own = store.engine_observations().expect("read");
    assert_eq!(own.len(), 1, "the one not deleted");
    assert_eq!((own[0].number, own[0].engine_work), (1, None));
    assert_eq!(own[0].project, Some(new.project.clone()));
}

// A looped session said in an observation is kept with its work, line and session, in one transaction: the same session
// is said once, and no other of the work and line while the latest of them is not handled; once that is handled, the
// next looped session is said. Another line of the work is another. Fails where a session is said twice, or one while the
// latest of its work and line stands.
#[test]
fn a_looped_session_is_said_once_and_none_of_its_line_while_the_latest_is_not_handled() {
    let (db, mut store, work) = with_an_item();
    let observations = Observations::open(&db.path).expect("the observations open");
    let say = |store: &mut Store, line: &str, session: u32, at: u64| {
        let new = adding(&format!("{line} looped in session {session}."));
        store.add_loop_observation(&new, Time(at), work, line, session)
    };
    assert_eq!(say(&mut store, "architect", 3, 2), Ok(Some(1)));
    // The same session is said once, and the next while the first is not handled is not said.
    assert_eq!(say(&mut store, "architect", 3, 3), Ok(None));
    assert_eq!(say(&mut store, "architect", 4, 4), Ok(None));
    // Another line of the work is another.
    assert_eq!(say(&mut store, "engineer", 4, 5), Ok(Some(2)));
    assert_eq!(
        observations.change("Handled.", &[(1, ObservationChange::Deleted)], Time(6)),
        Ok(Ok(vec![true]))
    );
    // Handled, the next looped session of the line is said, and the one said before is not said again.
    assert_eq!(say(&mut store, "architect", 3, 7), Ok(None));
    assert_eq!(say(&mut store, "architect", 5, 8), Ok(Some(3)));
}

// The turns a measurement asked for on a machine, kept as they ended, are read back in the order they were asked for, and
// one kept twice is kept once, whatever came of it the second time: the engine that reads its history after it started
// again has each turn once, as it was first kept. One that never took the turn and has no cores is kept as it is.
#[test]
fn the_turns_asked_for_on_a_machine_are_kept_once_each_and_read_back_in_the_order_they_were_asked() {
    let (_db, mut store, work) = with_an_item();
    assert_eq!(store.machine_holds(), Ok(Vec::new()));
    let hold = |machine: &str, asked: u64, ended: u64| store::MachineHold {
        work,
        asking: "call/3".to_string(),
        measure: "rust-build".to_string(),
        again: 0,
        slice: None,
        visit: 0,
        machine: machine.to_string(),
        asked: Time(asked),
        began: Some(Time(asked + 100)),
        ended: Time(ended),
        cores: Some(1),
        how: store::HoldEnd::Finished,
        unseen: false,
        disturbed: false,
        runner_checks_complete: None,
    };
    store.keep_machine_hold(&hold("14900k", 5_000, 9_000)).expect("kept");
    let waited = store::MachineHold {
        began: None,
        cores: None,
        how: store::HoldEnd::Stopped,
        unseen: true,
        ..hold("vps", 1_000, 2_000)
    };
    store.keep_machine_hold(&waited).expect("kept");
    let again = store::MachineHold {
        how: store::HoldEnd::Failed,
        ..hold("14900k", 5_000, 9_500)
    };
    store.keep_machine_hold(&again).expect("kept again");
    assert_eq!(
        store.machine_holds(),
        Ok(vec![waited, hold("14900k", 5_000, 9_000)]),
        "the first of two turns asked at one time is kept"
    );
    // Every way a turn ends is kept and read back as it was.
    for (n, how) in store::HoldEnd::ALL.into_iter().enumerate() {
        let turn = store::MachineHold {
            how,
            again: n as u32 + 1,
            // A turn kept as one a job ran beside is read back as one, whatever way it ended.
            disturbed: n % 2 == 1,
            runner_checks_complete: None,
            ..hold("14900k", 20_000 + n as u64, 21_000)
        };
        store.keep_machine_hold(&turn).expect("kept");
        let read = store.machine_holds().expect("read");
        assert!(read.contains(&turn), "{how:?} is read back as it was kept");
    }
}

fn taken(work: WorkNumber, measure: &str, asked: u64) -> store::TurnTaken {
    store::TurnTaken {
        work,
        asking: "call/1".to_string(),
        measure: measure.to_string(),
        again: 0,
        slice: None,
        visit: 0,
        machine: "14900k".to_string(),
        asked: Time(asked),
        began: Time(asked + 200),
        cores: Some(32),
    }
}

// Reference: the schema's own words (db/schema.sql, `turns_taken`): a turn is kept as it is taken, once for each work,
// asking, measurement, entry and time asked, as it was first kept; a turn that ended has a row of `machine_holds` with the
// same work, asking, measurement, entry and time asked, and one with none is under way or was lost at a stop; only the
// turns of the work and the asking asked about are read, the earliest asked first. Fails where a turn kept twice is kept
// as the second time says, where a turn with an end is read as without one, where a turn of another work, asking,
// measurement or time asked is mistaken for it, where a turn is not read, or where the file takes a turn that began
// before it was asked.
#[test]
fn a_turn_taken_is_kept_once_and_is_read_as_without_an_end_until_a_turn_that_ended_is_kept_for_it() {
    let (db, mut store, work) = with_an_item();
    assert_eq!(store.turns_without_end(work, "call/1"), Ok(Vec::new()));
    let earlier = taken(work, "rust-build", 5_000);
    let later = taken(work, "rust-build", 9_000);
    let other = taken(work, "cold-build", 1_000);
    for turn in [&later, &earlier, &other] {
        store.keep_turn_taken(turn).expect("the turn is kept");
    }
    // Kept again with other times, it is kept as it was first kept.
    store
        .keep_turn_taken(&store::TurnTaken {
            began: Time(5_900),
            cores: None,
            ..earlier.clone()
        })
        .expect("a turn kept twice is accepted");
    assert_eq!(
        store.turns_without_end(work, "call/1"),
        Ok(vec![other.clone(), earlier.clone(), later.clone()]),
        "every turn taken, the earliest asked first, as first kept"
    );
    // The turn that ended is the one of the same time asked: a turn of the same measurement asked at another time, and
    // one of another measurement asked at the same time, stay without an end.
    let ended = |turn: &store::TurnTaken, asked: u64| store::MachineHold {
        work: turn.work,
        asking: turn.asking.clone(),
        measure: turn.measure.clone(),
        again: turn.again,
        slice: turn.slice,
        visit: turn.visit,
        machine: turn.machine.clone(),
        asked: Time(asked),
        began: Some(turn.began),
        ended: Time(20_000),
        cores: turn.cores,
        how: store::HoldEnd::Finished,
        unseen: false,
        disturbed: false,
        runner_checks_complete: None,
    };
    store
        .keep_machine_hold(&ended(&earlier, 5_000))
        .expect("the turn that ended is kept");
    store
        .keep_machine_hold(&ended(&other, 1_001))
        .expect("a turn asked at another time is kept");
    assert_eq!(
        store.turns_without_end(work, "call/1"),
        Ok(vec![other, later]),
        "the turn with a turn that ended of its own time asked is left out, and no other"
    );
    // Another work's turns are not this work's.
    let (_second, number) = store
        .add(
            &first("another item", "2", &[]),
            "judged",
            Time(START + 1),
            &Work::default(),
            Dependents::default(),
        )
        .expect("another item is added");
    store
        .keep_turn_taken(&taken(number, "rust-build", 5_000))
        .expect("another work's turn is kept");
    assert_eq!(store.turns_without_end(work, "call/1").map(|turns| turns.len()), Ok(2));
    assert_eq!(
        store.turns_without_end(number, "call/1").map(|turns| turns.len()),
        Ok(1)
    );
    // Another asking's turns of the same work are not this asking's: each is read for its own and no other.
    let elsewhere = store::TurnTaken {
        asking: "call/2".to_string(),
        ..taken(work, "rust-build", 5_000)
    };
    store
        .keep_turn_taken(&elsewhere)
        .expect("another asking's turn is kept");
    assert_eq!(store.turns_without_end(work, "call/2"), Ok(vec![elsewhere]));
    assert_eq!(store.turns_without_end(work, "call/1").map(|turns| turns.len()), Ok(2));
    assert_eq!(store.turns_without_end(work, "call/3"), Ok(Vec::new()));
    // A turn that began before it was asked is no turn.
    let backwards = store::TurnTaken {
        began: Time(100),
        ..taken(work, "rust-build", 40_000)
    };
    assert!(store.keep_turn_taken(&backwards).is_err());
    drop(store);
    assert_eq!(
        db.open().turns_without_end(work, "call/1").map(|turns| turns.len()),
        Ok(2),
        "read back from the file"
    );
}

// A clock tick can cover more than one slice or a renewed visit to the queue. Ending a wait must close the turn
// with that same slice and visit, even when the other parts of the key are identical.
#[test]
fn turns_of_different_slices_and_visits_can_share_the_same_time() {
    let (db, mut store, work) = with_an_item();
    let first = store::TurnTaken {
        slice: Some(0),
        ..taken(work, "rust-build", 5_000)
    };
    let second = store::TurnTaken {
        slice: Some(1),
        ..first.clone()
    };
    let resumed = store::TurnTaken {
        visit: 1,
        ..first.clone()
    };
    for turn in [&first, &second, &resumed] {
        store.keep_turn_taken(turn).expect("the turn is kept");
    }
    store
        .keep_machine_hold(&store::MachineHold {
            work,
            asking: first.asking,
            measure: first.measure,
            again: first.again,
            slice: first.slice,
            visit: first.visit,
            machine: first.machine,
            asked: first.asked,
            began: Some(first.began),
            ended: Time(6_000),
            cores: first.cores,
            how: store::HoldEnd::Finished,
            unseen: false,
            disturbed: false,
            runner_checks_complete: None,
        })
        .expect("the first turn ended");
    drop(store);
    assert_eq!(db.open().turns_without_end(work, "call/1"), Ok(vec![resumed, second]));
}

// What the engine reads of its own observations is read of them alone: their tags and their changes are theirs, an
// architect's observation beside them changes nothing of them, and an item that took one in handles it until its work is
// cancelled, as the page's read says. Fails where the narrower read leaves out a tag or a change of the engine's own, or
// reads an architect's change as the engine's.
#[test]
fn what_the_engine_reads_of_its_own_observations_holds_their_tags_and_changes_and_none_of_an_architects() {
    let (db, mut store, work) = with_an_item();
    let observations = Observations::open(&db.path).expect("the observations open");
    let mine = |tags: &[&str]| NewObservation {
        tags: tags.iter().map(|tag| tag.to_string()).collect(),
        ..adding("An architect's.")
    };
    assert_eq!(observations.add(&mine(&["a"]), Time(1)), Ok(1));
    let engine = NewObservation {
        engine_work: Some(work),
        title: Some("The engine's".to_string()),
        ..adding("The engine's.")
    };
    assert_eq!(store.add_observation(&engine, Time(2)), Ok(2));
    let change = |observation: u64, change: ObservationChange, at: u64| {
        assert_eq!(
            observations.change("Changed.", &[(observation, change)], Time(at)),
            Ok(Ok(vec![true]))
        );
    };
    // A tag on each: the engine's read has its own alone, and the architect's item taking in its own changes nothing.
    change(2, ObservationChange::Tagged("fault".to_string()), 3);
    change(1, ObservationChange::Tagged("other".to_string()), 4);
    change(1, ObservationChange::TakenIn(ItemNumber(1)), 5);
    let own = store.engine_observations().expect("the engine's observations are read");
    assert_eq!(own.len(), 1);
    assert_eq!(own[0].tags, ["fault".to_string()]);
    assert_eq!((own[0].taken_in_by, own[0].handled), (None, false));
    // The item takes the engine's in: it is handled, and unhandled again once the item's work is cancelled.
    change(2, ObservationChange::TakenIn(ItemNumber(1)), 6);
    let own = store.engine_observations().expect("read");
    assert_eq!((own[0].taken_in_by, own[0].handled), (Some(ItemNumber(1)), true));
    let mut d = Driver::new();
    d.on(Event::Cancelled { why: None });
    store.save(work, &d.work).expect("the work is saved");
    let own = store.engine_observations().expect("read");
    assert_eq!((own[0].taken_in_by, own[0].handled), (Some(ItemNumber(1)), false));
    // Deleted, it is read no more, and the architect's is as it was.
    change(2, ObservationChange::Deleted, 7);
    assert_eq!(store.engine_observations(), Ok(Vec::new()));
    let all = kept(&db.path);
    assert_eq!(all.len(), 1);
    assert_eq!(all[0].tags, ["a".to_string(), "other".to_string()]);
}

#[test]
fn an_observation_is_the_engines_for_a_work_the_store_has_and_for_no_run_s_row() {
    let (db, _store, work) = with_an_item();
    let file = Connection::open(&db.path).expect("the database opens");
    // For a work the store lacks, the row is refused by its key, and by nothing else: it is shaped as an architect's.
    file.pragma_update(None, "foreign_keys", "ON")
        .expect("the keys are enforced");
    let architects = |work: u64| {
        file.execute(
            "INSERT INTO observations (text, project, reported_by, added_at, engine_work) VALUES ('x', 'one', 'one', 1, ?1)",
            [work],
        )
    };
    assert!(
        architects(99).is_err(),
        "an observation was added for a work the store lacks"
    );
    assert!(architects(work.0).is_ok(), "the same row for a work it has was refused");
    // A row that is a run's holds no work of the engine's: with the keys let be, only its check can refuse it.
    file.pragma_update(None, "foreign_keys", "OFF")
        .expect("the keys are let be");
    let runs = |n: u64, engine_work: Option<u64>| {
        file.execute(
            "INSERT INTO observations (work, run, round, n, text, engine_work) VALUES (?1, 1, 1, ?2, 'x', ?3)",
            rusqlite::params![work.0, n, engine_work],
        )
    };
    assert!(
        runs(1, None).is_ok(),
        "a run's row with no work of the engine's was refused"
    );
    assert!(
        runs(2, Some(work.0)).is_err(),
        "a run's observation was kept as the engine's"
    );
}

#[test]
fn an_observation_from_a_round_is_of_and_reported_by_the_project_of_its_item() {
    let mut d = Driver::saved();
    d.wrote("request", Outsider::Person, None);
    d.end(handing_in(&[("text", None)], &["From the run."]));
    let path = d.saving.as_ref().expect("saved").db.path.clone();
    let all = kept(&path);
    assert_eq!(all.len(), 1);
    assert_eq!(all[0].project.as_deref(), Some("one"));
    assert_eq!(all[0].reported_by.as_deref(), Some("one"));
    assert!(all[0].round.is_some());
}

#[test]
fn a_title_and_tags_are_kept_as_changes_with_why_and_the_observation_reads_as_their_fold() {
    let (db, _store, _) = with_an_item();
    let observations = Observations::open(&db.path).expect("the observations open");
    let mut new = adding("Text.");
    new.title = Some("First".to_string());
    new.tags = vec!["x".to_string()];
    assert_eq!(observations.add(&new, Time(1)), Ok(1));
    let made = [
        (1, ObservationChange::Titled("Second".to_string())),
        (1, ObservationChange::Tagged("y".to_string())),
        (1, ObservationChange::Untagged("x".to_string())),
    ];
    assert_eq!(
        observations.change("Sorting.", &made, Time(9)),
        Ok(Ok(vec![true, true, true]))
    );
    let all = observations.all().expect("the observations are read");
    assert_eq!(all[0].title.as_deref(), Some("Second"));
    assert_eq!(all[0].tags, ["y"]);
    // Each is kept with the time of the call that made it, and the one reason.
    let said = |change: &str| (9, change.to_string(), "Sorting.".to_string());
    assert_eq!(
        kept_changes(&db.path, 1),
        [
            said("{\"Titled\":\"Second\"}"),
            said("{\"Tagged\":\"y\"}"),
            said("{\"Untagged\":\"x\"}")
        ]
    );
    // A change that leaves it as it is is no change, and is not kept.
    let same = [(1, ObservationChange::Titled("Second".to_string()))];
    assert_eq!(observations.change("Again.", &same, Time(10)), Ok(Ok(vec![false])));
    assert_eq!(kept_changes(&db.path, 1).len(), 3);
}

#[test]
fn a_deleted_observation_is_not_listed_and_is_kept_with_why_and_takes_no_change() {
    let (db, _store, _) = with_an_item();
    let observations = Observations::open(&db.path).expect("the observations open");
    observations.add(&adding("Out of date."), Time(1)).expect("added");
    observations.add(&adding("Still true."), Time(2)).expect("added");
    let deleted = [(1, ObservationChange::Deleted)];
    assert_eq!(
        observations.change("A fix removed it.", &deleted, Time(3)),
        Ok(Ok(vec![true]))
    );
    let texts: Vec<String> = observations.all().expect("read").into_iter().map(|o| o.text).collect();
    assert_eq!(texts, ["Still true."]);
    // Its text and why it was deleted stay in the records.
    let db_file = Connection::open(&db.path).expect("the database opens");
    let text: String = (db_file.query_row("SELECT text FROM observations WHERE number = 1", [], |row| row.get(0)))
        .expect("the text is kept");
    assert_eq!(text, "Out of date.");
    assert_eq!(
        kept_changes(&db.path, 1),
        [(3, "\"Deleted\"".to_string(), "A fix removed it.".to_string())]
    );
    // It takes no change after.
    let titled = [(1, ObservationChange::Titled("Late.".to_string()))];
    assert_eq!(
        observations.change("Late.", &titled, Time(4)),
        Ok(Err(vec![NotMade {
            at: 0,
            observation: 1,
            why: Refusal::Deleted
        }]))
    );
}

#[test]
fn an_item_takes_an_observation_in_and_a_later_taking_in_changes_it() {
    let (db, mut store, _) = with_an_item();
    store
        .add(
            &first("second", "2", &[]),
            "judged",
            Time(START + 1),
            &Work::default(),
            Dependents::default(),
        )
        .expect("the item is added");
    let observations = Observations::open(&db.path).expect("the observations open");
    observations.add(&adding("Taken."), Time(1)).expect("added");
    let taken = |item: u64| [(1, ObservationChange::TakenIn(ItemNumber(item)))];
    assert_eq!(
        observations.change("Item 1 holds it.", &taken(1), Time(2)),
        Ok(Ok(vec![true]))
    );
    let now = observations.all().expect("read");
    assert_eq!((now[0].taken_in_by, now[0].handled), (Some(ItemNumber(1)), true));
    assert_eq!(
        observations.change("Item 2 is nearer.", &taken(2), Time(3)),
        Ok(Ok(vec![true]))
    );
    assert_eq!(observations.all().expect("read")[0].taken_in_by, Some(ItemNumber(2)));
    // The item that has it already is no change.
    assert_eq!(observations.change("Again.", &taken(2), Time(4)), Ok(Ok(vec![false])));
    // A number that is no item takes none in.
    assert_eq!(
        observations.change("None.", &taken(9), Time(5)),
        Ok(Err(vec![NotMade {
            at: 0,
            observation: 1,
            why: Refusal::NoSuchItem(ItemNumber(9))
        }]))
    );
}

#[test]
fn a_cancelled_item_takes_no_observation_in_and_one_it_took_in_is_unhandled_again_once_it_is_cancelled() {
    let (db, mut store, work) = with_an_item();
    let observations = Observations::open(&db.path).expect("the observations open");
    observations.add(&adding("Taken."), Time(1)).expect("added");
    let taken = [(1, ObservationChange::TakenIn(ItemNumber(1)))];
    assert_eq!(
        observations.change("Item 1 holds it.", &taken, Time(2)),
        Ok(Ok(vec![true]))
    );
    assert!(observations.all().expect("read")[0].handled);
    // The item's work is cancelled: what it took in is not handled, still says which item took it, and no more is taken.
    let mut d = Driver::new();
    d.on(Event::Cancelled { why: None });
    store.save(work, &d.work).expect("the work is saved");
    let now = observations.all().expect("read");
    assert_eq!((now[0].taken_in_by, now[0].handled), (Some(ItemNumber(1)), false));
    observations.add(&adding("Another."), Time(3)).expect("added");
    let another = [(2, ObservationChange::TakenIn(ItemNumber(1)))];
    assert_eq!(
        observations.change("Cancelled.", &another, Time(4)),
        Ok(Err(vec![NotMade {
            at: 0,
            observation: 2,
            why: Refusal::ItemCancelled(ItemNumber(1))
        }]))
    );
    // Reopened, the item holds it again.
    d.on(Event::Reopened { why: "Wanted.".into() });
    store.save(work, &d.work).expect("the work is saved");
    assert!(
        observations
            .all()
            .expect("read")
            .iter()
            .any(|o| o.number == 1 && o.handled)
    );
}

#[test]
fn a_batch_of_changes_is_all_or_none_and_names_every_refusal() {
    let (db, _store, _) = with_an_item();
    let observations = Observations::open(&db.path).expect("the observations open");
    observations.add(&adding("Text."), Time(1)).expect("added");
    let asked = [
        (1, ObservationChange::Titled("Good".to_string())),
        (99, ObservationChange::Tagged("x".to_string())),
        (1, ObservationChange::Tagged("two words".to_string())),
        (1, ObservationChange::TakenIn(ItemNumber(9))),
        (1, ObservationChange::Titled("  ".to_string())),
    ];
    let not_made = |at: usize, observation: u64, why: Refusal| NotMade { at, observation, why };
    assert_eq!(
        observations.change("Together.", &asked, Time(2)),
        Ok(Err(vec![
            not_made(1, 99, Refusal::NoSuchObservation),
            not_made(2, 1, Refusal::BadTag("two words".to_string())),
            not_made(3, 1, Refusal::NoSuchItem(ItemNumber(9))),
            not_made(4, 1, Refusal::BlankTitle),
        ]))
    );
    // The good change before them was not made either.
    assert_eq!(observations.all().expect("read")[0].title, None);
    assert_eq!(kept_changes(&db.path, 1), Vec::<(u64, String, String)>::new());
    // A number too large for the store names no observation.
    let large = [(u64::MAX, ObservationChange::Deleted)];
    assert_eq!(
        observations.change("Large.", &large, Time(3)),
        Ok(Err(vec![not_made(0, u64::MAX, Refusal::NoSuchObservation)]))
    );
}

#[test]
fn the_tags_count_the_live_observations_that_carry_them_and_those_not_handled() {
    let (db, _store, _) = with_an_item();
    let observations = Observations::open(&db.path).expect("the observations open");
    let tagged = |text: &str, tags: &[&str]| NewObservation {
        tags: tags.iter().map(|t| t.to_string()).collect(),
        ..adding(text)
    };
    observations.add(&tagged("A.", &["x", "y"]), Time(1)).expect("added");
    observations.add(&tagged("B.", &["x"]), Time(2)).expect("added");
    observations.add(&tagged("C.", &["x", "z"]), Time(3)).expect("added");
    let changes = [
        (1, ObservationChange::TakenIn(ItemNumber(1))),
        (3, ObservationChange::Deleted),
    ];
    assert_eq!(
        observations.change("Sorting.", &changes, Time(4)),
        Ok(Ok(vec![true, true]))
    );
    let count = |tag: &str, carrying: usize, unhandled: usize| TagCount {
        tag: tag.to_string(),
        carrying,
        unhandled,
    };
    // `x` is carried by A, which is handled, and B; C is deleted, and its `z` counts for nothing.
    assert_eq!(observations.tags(), Ok(vec![count("x", 2, 1), count("y", 1, 0)]));
}

/// An item of this project, or of none, as it is added.
fn an_item_of(project: Option<&str>) -> store::First {
    store::First {
        title: "another".to_string(),
        level: Some("2".to_string()),
        project: project.map(str::to_string),
        depends_on: Vec::new(),
        tags: Vec::new(),
        continues: None,
    }
}

// Which project an item is of does not bear on what it takes in: an item of another project, or of none, takes an
// observation in. Fails where the take-in is refused.
#[test]
fn an_item_of_another_project_or_of_none_takes_an_observation_in() {
    let (db, mut store, _) = with_an_item();
    for project in [Some("other"), None] {
        store
            .add(
                &an_item_of(project),
                "judged",
                Time(START + 1),
                &Work::default(),
                Dependents::default(),
            )
            .expect("the item is added");
    }
    let observations = Observations::open(&db.path).expect("the observations open");
    observations.add(&adding("Of `one`."), Time(1)).expect("added");
    for item in [2, 3] {
        let taken = [(1, ObservationChange::TakenIn(ItemNumber(item)))];
        assert_eq!(
            observations.change("Another's item.", &taken, Time(2)),
            Ok(Ok(vec![true]))
        );
    }
}

#[test]
fn an_observation_a_run_kept_is_of_its_items_project_and_taken_in_by_any_items() {
    let mut d = Driver::saved();
    d.wrote("request", Outsider::Person, None);
    d.end(handing_in(&[("text", None)], &["From the run."]));
    let s = d.saving.as_mut().expect("saved");
    let path = s.db.path.clone();
    s.store
        .add(
            &an_item_of(Some("other")),
            "judged",
            Time(START + 1),
            &Work::default(),
            Dependents::default(),
        )
        .expect("the item is added");
    // The run's item is of the project `one`, and so is the observation: it has no project of its own but that.
    assert_eq!(kept(&path)[0].project.as_deref(), Some("one"));
    let observations = Observations::open(&path).expect("the observations open");
    let by_other = [(1, ObservationChange::TakenIn(ItemNumber(2)))];
    assert_eq!(
        observations.change("Another's item.", &by_other, Time(2)),
        Ok(Ok(vec![true]))
    );
    let by_its_item = [(1, ObservationChange::TakenIn(ItemNumber(1)))];
    assert_eq!(
        observations.change("Its item.", &by_its_item, Time(3)),
        Ok(Ok(vec![true]))
    );
}

#[test]
fn an_item_number_past_what_the_store_can_number_is_no_item() {
    let (db, _store, _) = with_an_item();
    let observations = Observations::open(&db.path).expect("the observations open");
    observations.add(&adding("Text."), Time(1)).expect("added");
    for item in [i64::MAX.unsigned_abs() + 1, u64::MAX] {
        let taken = [(1, ObservationChange::TakenIn(ItemNumber(item)))];
        assert_eq!(
            observations.change("Large.", &taken, Time(2)),
            Ok(Err(vec![NotMade {
                at: 0,
                observation: 1,
                why: Refusal::NoSuchItem(ItemNumber(item))
            }])),
            "{item}"
        );
    }
}

// The tests below are the testing's own. Their references: SQLite's documented transaction and foreign-key behaviour,
// the tag rule the owner chose for observations (the one item tags have: 1 to 40 characters, no whitespace, no comma),
// and the definition of a cancelled work in `db/schema.sql` (more `cancelled` rows than `reopened` rows).

#[test]
fn changes_given_together_are_judged_in_the_order_given_each_against_those_before_it() {
    let (db, _store, _) = with_an_item();
    let observations = Observations::open(&db.path).expect("the observations open");
    observations.add(&adding("One."), Time(1)).expect("added");
    // A deletion before a title of the same batch: the title is judged against the observation as deleted.
    let late = [
        (1, ObservationChange::Deleted),
        (1, ObservationChange::Titled("Late".to_string())),
    ];
    assert_eq!(
        observations.change("Late.", &late, Time(2)),
        Ok(Err(vec![NotMade {
            at: 1,
            observation: 1,
            why: Refusal::Deleted
        }]))
    );
    // Nothing was made, so it is not deleted.
    assert_eq!(observations.all().expect("read").len(), 1);
    assert_eq!(kept_changes(&db.path, 1), Vec::<(u64, String, String)>::new());
    // A tag given and taken away in one batch is two changes, each made against what the one before left; a tag given
    // twice is one change and a no change; a title given, changed and given again is three changes.
    let made = [
        (1, ObservationChange::Tagged("x".to_string())),
        (1, ObservationChange::Untagged("x".to_string())),
        (1, ObservationChange::Tagged("y".to_string())),
        (1, ObservationChange::Tagged("y".to_string())),
        (1, ObservationChange::Titled("A".to_string())),
        (1, ObservationChange::Titled("B".to_string())),
        (1, ObservationChange::Titled("A".to_string())),
    ];
    assert_eq!(
        observations.change("Together.", &made, Time(3)),
        Ok(Ok(vec![true, true, true, false, true, true, true]))
    );
    let now = &observations.all().expect("read")[0];
    assert_eq!(
        (now.tags.clone(), now.title.clone()),
        (vec!["y".to_string()], Some("A".to_string()))
    );
    let kept: Vec<String> = kept_changes(&db.path, 1)
        .into_iter()
        .map(|(_, change, _)| change)
        .collect();
    assert_eq!(
        kept,
        [
            "{\"Tagged\":\"x\"}",
            "{\"Untagged\":\"x\"}",
            "{\"Tagged\":\"y\"}",
            "{\"Titled\":\"A\"}",
            "{\"Titled\":\"B\"}",
            "{\"Titled\":\"A\"}"
        ]
    );
}

#[test]
fn the_current_observation_rows_agree_after_migration_and_live_writes() {
    let old = Db::new();
    let new = Db::new();
    drop(new.open());
    let file = Connection::open(&old.path).expect("the old database opens");
    super::opening::first_schema_in(&file);
    super::opening::bring_in_one_transaction(&file, Some("202612121500"));
    drop(file);

    for db in [&old, &new] {
        let file = Connection::open(&db.path).expect("the database opens");
        file.execute_batch(
            r#"INSERT INTO items (number, title, added, project) VALUES (1, 'First', 1, 'one'), (2, 'Second', 1, 'one');
               INSERT INTO works (number, item, flow, added) VALUES (1, 1, 'trial', 1), (2, 2, 'trial', 1);
               INSERT INTO observations (number, text, project, reported_by, added_at, title) VALUES
                   (1, 'live', 'one', 'one', 1, 'Original'), (2, 'gone', 'one', 'one', 1, NULL);
               INSERT INTO observation_tagged VALUES (1, 'flow'), (1, 'retired'), (2, 'gone');
               INSERT INTO observation_changes VALUES
                   (1, 1, 2, '{"Titled":"First title"}', 'test'),
                   (1, 2, 3, '{"Untagged":"flow"}', 'test'),
                   (1, 3, 4, '{"TakenIn":1}', 'test'),
                   (1, 4, 5, '{"Untagged":"retired"}', 'test'),
                   (1, 5, 6, '{"Tagged":"flow"}', 'test'),
                   (1, 6, 7, '{"Titled":"Latest title"}', 'test'),
                   (1, 7, 8, '{"TakenIn":2}', 'test'),
                   (2, 1, 9, '"Deleted"', 'test');
               INSERT INTO cancelled VALUES (2, 1, 'cancelled');"#,
        )
        .expect("the history is kept");
    }
    drop(old.open());
    for db in [&old, &new] {
        let observations = Observations::open(&db.path).expect("the observations open");
        let check = |handled: bool| {
            let rows = observations.all().expect("the current observations are read");
            assert_eq!(rows.len(), 1);
            let row = &rows[0];
            assert_eq!(
                (row.number, row.title.as_deref(), row.taken_in_by),
                (1, Some("Latest title"), Some(ItemNumber(2)))
            );
            assert_eq!(row.tags, ["flow"]);
            assert_eq!(row.handled, handled);
            assert_eq!(
                observations.tags(),
                Ok(vec![TagCount {
                    tag: "flow".to_string(),
                    carrying: 1,
                    unhandled: usize::from(!handled)
                }])
            );
        };
        check(false);
        let file = Connection::open(&db.path).expect("the database opens");
        let live: u64 = file
            .query_row("SELECT count(*) FROM current_observations", [], |r| r.get(0))
            .expect("there is an index of live observations");
        assert_eq!(live, 1);
        assert_eq!(
            file.execute("INSERT INTO reopened VALUES (2, 2, 'reopened')", []),
            Ok(1)
        );
        check(true);
        let bad = [
            (1, ObservationChange::Untagged("flow".to_string())),
            (2, ObservationChange::Titled("Gone".to_string())),
        ];
        assert!(
            observations
                .change("Refused.", &bad, Time(10))
                .expect("judged")
                .is_err()
        );
        check(true);
        assert_eq!(kept_changes(&db.path, 1).len(), 7);

        let added = NewObservation {
            title: Some("New title".to_string()),
            tags: vec!["initial".to_string(), "new".to_string()],
            ..adding("Added after opening.")
        };
        assert_eq!(observations.add(&added, Time(11)), Ok(3));
        let rows = observations.all().expect("the current observations are read");
        assert_eq!(rows.iter().map(|row| row.number).collect::<Vec<_>>(), [3, 1]);
        assert_eq!(rows[0].title.as_deref(), Some("New title"));
        assert_eq!(rows[0].tags, ["initial", "new"]);
        assert_eq!(
            observations.tag_names(None, 24),
            Ok((vec!["flow".to_string(), "initial".to_string(), "new".to_string()], None))
        );

        let changes = [
            (1, ObservationChange::Untagged("flow".to_string())),
            (1, ObservationChange::Tagged("reviewed".to_string())),
            (1, ObservationChange::Titled("Revised title".to_string())),
            (1, ObservationChange::TakenIn(ItemNumber(1))),
            (3, ObservationChange::Deleted),
        ];
        assert_eq!(
            observations.change("Revised.", &changes, Time(12)),
            Ok(Ok(vec![true; 5]))
        );
        let rows = observations.all().expect("the current observations are read");
        assert_eq!(rows.len(), 1);
        let row = &rows[0];
        assert_eq!(
            (row.number, row.title.as_deref(), row.taken_in_by, row.handled),
            (1, Some("Revised title"), Some(ItemNumber(1)), true)
        );
        assert_eq!(row.tags, ["reviewed"]);
        assert_eq!(
            observations.tag_names(None, 24),
            Ok((vec!["reviewed".to_string()], None))
        );
    }
}

#[test]
fn an_observation_a_run_kept_takes_a_title_tags_and_a_deletion_as_an_added_one_does() {
    let mut d = Driver::saved();
    d.wrote("request", Outsider::Person, None);
    d.end(handing_in(&[("text", None)], &["From the run.", "Also from the run."]));
    let path = d.saving.as_ref().expect("saved").db.path.clone();
    let observations = Observations::open(&path).expect("the observations open");
    let changes = [
        (1, ObservationChange::Titled("Named".to_string())),
        (1, ObservationChange::Tagged("flow".to_string())),
        (2, ObservationChange::Deleted),
    ];
    assert_eq!(
        observations.change("Sorting.", &changes, Time(START + 9)),
        Ok(Ok(vec![true, true, true]))
    );
    let all = observations.all().expect("read");
    assert_eq!(all.len(), 1);
    assert_eq!(all[0].number, 1);
    assert_eq!(all[0].text, "From the run.");
    assert_eq!(all[0].title.as_deref(), Some("Named"));
    assert_eq!(all[0].tags, ["flow"]);
    assert!(all[0].round.is_some(), "it lost where the run kept it");
    // A run that keeps another afterwards gives it the next number, past the deleted one, and the work saved again
    // keeps nothing twice.
    d.end(handing_in(
        &[("opinions", None), ("verdict", Some("yes"))],
        &["From the judge."],
    ));
    let s = d.saving.as_mut().expect("saved after each event");
    s.store.save(s.work, &d.work).expect("the work is saved again");
    let listed: Vec<(u64, String)> = (observations.all().expect("read").into_iter())
        .map(|o| (o.number, o.text))
        .collect();
    assert_eq!(
        listed,
        [(3, "From the judge.".to_string()), (1, "From the run.".to_string())]
    );
}

#[test]
fn a_tag_of_forty_characters_of_any_script_is_carried_and_one_of_forty_one_or_with_a_space_or_a_comma_is_not() {
    let (db, _store, _) = with_an_item();
    let observations = Observations::open(&db.path).expect("the observations open");
    observations.add(&adding("Text."), Time(1)).expect("added");
    let tag = |tag: String| [(1, ObservationChange::Tagged(tag))];
    // Forty Chinese characters are 120 bytes: a tag is measured in characters.
    let wide = "标".repeat(40);
    assert_eq!(
        observations.change("Wide.", &tag(wide.clone()), Time(2)),
        Ok(Ok(vec![true]))
    );
    assert_eq!(observations.all().expect("read")[0].tags, [wide]);
    for bad in [
        "标".repeat(41),
        "x".repeat(41),
        String::new(),
        "a,b".to_string(),
        "a\tb".to_string(),
        "a\u{a0}b".to_string(),
        " ".to_string(),
    ] {
        assert_eq!(
            observations.change("Bad.", &tag(bad.clone()), Time(3)),
            Ok(Err(vec![NotMade {
                at: 0,
                observation: 1,
                why: Refusal::BadTag(bad.clone())
            }])),
            "{bad:?}"
        );
    }
    assert_eq!(
        observations.change("Edge.", &tag("x".repeat(40)), Time(4)),
        Ok(Ok(vec![true]))
    );
}

#[test]
fn observations_added_from_connections_at_once_are_numbered_without_a_gap_or_a_repeat() {
    let (db, _store, _) = with_an_item();
    let path = db.path.clone();
    let threads: Vec<_> = (0..4)
        .map(|t| {
            let path = path.clone();
            std::thread::spawn(move || {
                let observations = Observations::open(&path).expect("the observations open");
                (0..8)
                    .map(|i| {
                        let mut new = adding(&format!("{t}-{i}"));
                        new.tags = vec![format!("t{t}")];
                        observations.add(&new, Time(1)).expect("added")
                    })
                    .collect::<Vec<u64>>()
            })
        })
        .collect();
    let mut numbers: Vec<u64> = threads
        .into_iter()
        .flat_map(|t| t.join().expect("the thread ends"))
        .collect();
    numbers.sort_unstable();
    assert_eq!(numbers, (1..=32).collect::<Vec<u64>>());
    let observations = Observations::open(&db.path).expect("the observations open");
    let all = observations.all().expect("read");
    assert_eq!(all.len(), 32);
    // Each carries its own tag, which the one connection that added it gave.
    assert!(
        all.iter()
            .all(|o| o.tags == [format!("t{}", o.text.split('-').next().unwrap())])
    );
}

#[test]
fn an_observation_taken_in_is_handled_only_while_its_work_is_cancelled_no_oftener_than_reopened() {
    let (db, mut store, work) = with_an_item();
    let observations = Observations::open(&db.path).expect("the observations open");
    observations.add(&adding("Taken."), Time(1)).expect("added");
    let taken = [(1, ObservationChange::TakenIn(ItemNumber(1)))];
    assert_eq!(observations.change("Held.", &taken, Time(2)), Ok(Ok(vec![true])));
    let handled = |observations: &Observations| observations.all().expect("read")[0].handled;
    let mut d = Driver::new();
    let mut says = Vec::new();
    for event in [
        Event::Cancelled { why: None },
        Event::Reopened { why: "Wanted.".into() },
        Event::Cancelled { why: None },
        Event::Reopened { why: "Again.".into() },
    ] {
        d.on(event);
        store.save(work, &d.work).expect("the work is saved");
        says.push(handled(&observations));
    }
    // Cancelled once, reopened once, cancelled twice, reopened twice.
    assert_eq!(says, [false, true, false, true]);
}

// A row of the observations whose run has no time is a fault that names the work as a work's number is written
// everywhere (`W1`), not bare. The rows are made to disagree by hand, since the engine never writes them so. Reference: the one writer of a work's number, `WorkNumber`'s `Display`.
#[test]
fn an_observation_whose_run_has_no_time_is_a_fault_naming_its_work_as_a_works_number_is_written() {
    let mut d = Driver::saved();
    d.wrote("request", Outsider::Person, None);
    d.end(handing_in(&[("text", None)], &["The only one."]));
    let s = d.saving.as_ref().expect("saved after each event");
    let (work, path) = (s.work, s.db.path.clone());
    let named = work.to_string();
    assert!(named.starts_with('W') && named.len() > 1, "{named}");
    let fault = |path: &Path| match Observations::open(path).expect("the observations open").all() {
        Err(store::Fault::Value { table, message }) => (table, message),
        other => panic!("not a fault of a value: {other:?}"),
    };
    let tamper = |sql: &str| {
        let file = Connection::open(path.as_path()).expect("the database opens");
        file.execute_batch(sql).expect("the rows are changed by hand");
    };
    // The run's finish has no time in the work's moments.
    tamper("DELETE FROM moments");
    let (_, message) = fault(&path);
    assert!(
        message.starts_with(&format!("O1: {named} has no time for its run ")),
        "{message}"
    );
}

// An observation of a run whose work's item the store does not hold is a fault naming the observation and the item, and
// not an observation of an item with no title and no project. The rows are made to disagree by hand, since the engine
// never writes them so. Fails where a missing item is read as an empty title.
#[test]
fn an_observation_of_a_works_item_the_store_does_not_hold_is_a_fault_and_not_an_item_with_no_title() {
    let mut d = Driver::saved();
    d.wrote("request", Outsider::Person, None);
    d.end(handing_in(&[("text", None)], &["The only one."]));
    let path = d.saving.as_ref().expect("saved after each event").db.path.clone();
    assert_eq!(kept(&path).len(), 1, "the observation reads while its item is held");
    let file = Connection::open(path.as_path()).expect("the database opens");
    file.pragma_update(None, "foreign_keys", "OFF")
        .expect("the foreign keys are let be");
    file.execute_batch("DELETE FROM items")
        .expect("the items are removed by hand");
    match Observations::open(&path).expect("the observations open").all() {
        Err(store::Fault::Value { table, message }) => {
            assert_eq!(table, "observations");
            assert!(
                message.starts_with("O1: its item ") && message.ends_with(" is not held"),
                "{message}"
            );
        }
        other => panic!("not a fault of a value: {other:?}"),
    }
}

// A list reads only the observations it gives: one the selection leaves out, whose row disagrees with the work's
// records, is counted and no fault, while a list that gives it, and every one of them, is a fault that names it. The row
// is made to disagree with its run by hand, since the engine never writes it so. Fails where a list reads every
// observation, as `all` does. The tag catalogue needs none of these observations.
#[test]
fn a_list_reads_only_the_observations_it_gives() {
    let mut d = Driver::saved();
    d.wrote("request", Outsider::Person, None);
    d.end(handing_in(&[("text", None)], &["The first.", "The second."]));
    let path = d.saving.as_ref().expect("saved after each event").db.path.clone();
    let file = Connection::open(path.as_path()).expect("the database opens");
    // O1 is now of a run the work never started.
    file.pragma_update(None, "foreign_keys", "OFF")
        .expect("the foreign keys are let be");
    file.execute_batch("UPDATE observations SET run = 99 WHERE number = 1")
        .expect("the row is changed by hand");
    let observations = Observations::open(&path).expect("the observations open");
    assert!(observations.tags().expect("tag counts need no observation").is_empty());
    let one = Selection {
        limit: Some(1),
        ..Selection::everything()
    };
    let listing = observations.list(&one).expect("the newest alone is read");
    let numbers: Vec<u64> = listing.shown.iter().map(|o| o.number).collect();
    assert_eq!(numbers, [2]);
    assert_eq!(
        (listing.kept, listing.matching, listing.down, listing.next),
        (2, 2, 2, Some(1))
    );
    for fault in [
        observations.list(&Selection::everything()).map(|_| ()),
        observations.all().map(|_| ()),
    ] {
        match fault {
            Err(store::Fault::Value { table, message }) => {
                assert_eq!(table, "observations");
                assert!(
                    message.starts_with("O1: ") && message.ends_with(" holds no item, run or return it is of"),
                    "{message}"
                );
            }
            other => panic!("not a fault of a value: {other:?}"),
        }
    }
}

// A list gives, for every way of selecting, the observations and the order that taking those of `all` by hand gives,
// and counts what each step of the selection left: those kept, those that are of the tag and the project and not
// handled unless all, those numbered from or lower, and where the limit cut; then, the oldest first, those above a
// number and those between two. The observations are of two projects, a run's and added ones, tagged, taken in by an
// item and deleted. The oracle is `all`, read as the command line did.
#[test]
fn a_list_gives_what_taking_the_observations_of_all_by_hand_gives_for_every_selection() {
    let mut d = Driver::saved();
    d.wrote("request", Outsider::Person, None);
    d.end(handing_in(
        &[("text", None)],
        &["From the run.", "Also from it.", "And a third."],
    ));
    let path = d.saving.as_ref().expect("saved after each event").db.path.clone();
    let observations = Observations::open(&path).expect("the observations open");
    let added = |text: &str, project: &str, tags: &[&str]| NewObservation {
        project: project.to_string(),
        tags: tags.iter().map(|t| t.to_string()).collect(),
        ..adding(text)
    };
    observations
        .add(&added("Four.", "two", &["x"]), Time(1))
        .expect("added");
    observations
        .add(&added("Five.", "one", &["x", "y"]), Time(2))
        .expect("added");
    observations.add(&added("Six.", "two", &[]), Time(3)).expect("added");
    let changes = [
        (1, ObservationChange::Tagged("y".to_string())),
        (2, ObservationChange::TakenIn(ItemNumber(1))),
        (5, ObservationChange::TakenIn(ItemNumber(1))),
        (3, ObservationChange::Deleted),
    ];
    assert_eq!(
        observations.change("Sorting.", &changes, Time(4)),
        Ok(Ok(vec![true, true, true, true]))
    );
    let all = observations.all().expect("read");
    assert_eq!(all.len(), 5, "one is deleted");
    assert!(all.iter().any(|o| o.handled) && all.iter().any(|o| !o.handled));
    let mut tried = 0;
    for every in [true, false] {
        for tag in [None, Some("x"), Some("y")] {
            for project in [None, Some("one"), Some("two")] {
                for from in [None, Some(4)] {
                    for limit in [None, Some(0), Some(2)] {
                        let selection = Selection {
                            status: if every {
                                ObservationStatus::Any
                            } else {
                                ObservationStatus::Open
                            },
                            tags: tag.into_iter().map(str::to_string).collect(),
                            project: project.map(str::to_string),
                            from,
                            limit,
                            ..Selection::default()
                        };
                        let kept: Vec<&Observation> = all.iter().collect();
                        let matching: Vec<&Observation> = (kept.iter().copied())
                            .filter(|o| every || !o.handled)
                            .filter(|o| tag.is_none_or(|tag| o.tags.iter().any(|t| t == tag)))
                            .filter(|o| project.is_none_or(|project| o.project.as_deref() == Some(project)))
                            .collect();
                        let down: Vec<&Observation> = (matching.iter().copied())
                            .filter(|o| from.is_none_or(|from| o.number <= from))
                            .collect();
                        let cut = limit.unwrap_or(usize::MAX);
                        let listing = observations.list(&selection).expect("the list is read");
                        let shown: Vec<&Observation> = listing.shown.iter().collect();
                        assert_eq!(
                            shown,
                            down.iter().copied().take(cut).collect::<Vec<_>>(),
                            "{selection:?}"
                        );
                        assert_eq!(
                            (listing.kept, listing.matching, listing.down, listing.next),
                            (kept.len(), matching.len(), down.len(), down.get(cut).map(|o| o.number)),
                            "{selection:?}"
                        );
                        tried += 1;
                    }
                }
            }
        }
    }
    assert_eq!(tried, 2 * 3 * 3 * 2 * 3);
    // The oldest first, from above a number and from a number down, gives the same observations the other way round.
    let mut oldest = 0;
    for every in [true, false] {
        for tag in [None, Some("x")] {
            for (from, after) in [(None, None), (None, Some(2)), (Some(4), Some(2))] {
                for limit in [None, Some(2)] {
                    let selection = Selection {
                        status: if every {
                            ObservationStatus::Any
                        } else {
                            ObservationStatus::Open
                        },
                        tags: tag.into_iter().map(str::to_string).collect(),
                        project: None,
                        from,
                        limit,
                        oldest: true,
                        after,
                    };
                    let matching: Vec<&Observation> = (all.iter())
                        .filter(|o| every || !o.handled)
                        .filter(|o| tag.is_none_or(|tag| o.tags.iter().any(|t| t == tag)))
                        .collect();
                    let mut down: Vec<&Observation> = (matching.iter().copied())
                        .filter(|o| from.is_none_or(|from| o.number <= from))
                        .filter(|o| after.is_none_or(|after| o.number > after))
                        .collect();
                    down.reverse();
                    let cut = limit.unwrap_or(usize::MAX);
                    let listing = observations.list(&selection).expect("the list is read");
                    let shown: Vec<&Observation> = listing.shown.iter().collect();
                    assert_eq!(
                        shown,
                        down.iter().copied().take(cut).collect::<Vec<_>>(),
                        "{selection:?}"
                    );
                    assert_eq!(
                        (listing.matching, listing.down, listing.next),
                        (matching.len(), down.len(), down.get(cut).map(|o| o.number)),
                        "{selection:?}"
                    );
                    oldest += 1;
                }
            }
        }
    }
    assert_eq!(oldest, 2 * 2 * 3 * 2);
}

// Reference: the schema's own words (db/schema.sql, `reported_machine_faults`): the engine adds no second observation of
// a machine, workflow, job and step while the latest of them is not handled; and the decision's: once it is handled,
// another is added only for a failure after it was handled, a failure created while the first stood being one that the
// handling answered. Handled is deleted, as the observations' own change says. A fault of another step is a key of its
// own. Fails where it is said twice while unhandled, where a handled one is followed at once by another for a failure
// that was created before the handling, where a newer failure after the handling is not said, or where the unhandled
// faults list a handled one.
#[test]
fn a_machine_fault_is_said_once_while_it_stands_unhandled_and_again_only_for_a_failure_after_it_was_handled() {
    let (db, mut store, _) = with_an_item();
    let observations = Observations::open(&db.path).expect("the observations open");
    let key = |step: &str| MachineFaultKey {
        project: "one".to_string(),
        machine: "nuc".to_string(),
        workflow: "measure.yml".to_string(),
        job: "measure".to_string(),
        step: step.to_string(),
    };
    let fault = adding("The step failed for two works.");
    assert_eq!(store.unhandled_machine_faults(), Ok(Vec::new()));
    // Said at time 10_000, for a failure created at 9_000.
    assert_eq!(
        store.add_machine_fault_observation(&fault, Time(10_000), &key("Prepare"), 9_000),
        Ok(Some(1))
    );
    // The same step, unhandled, is not said again, a newer failure or not; another step is a key of its own.
    assert_eq!(
        store.add_machine_fault_observation(&fault, Time(11_000), &key("Prepare"), 10_500),
        Ok(None)
    );
    assert_eq!(
        store.add_machine_fault_observation(&fault, Time(11_000), &key("Link"), 10_500),
        Ok(Some(2))
    );
    assert_eq!(
        store.unhandled_machine_faults(),
        Ok(vec![(key("Link"), 2), (key("Prepare"), 1)])
    );
    // Handled, the first lists no more; with no failure after it was handled, nothing is said again: not one created
    // before it was said, nor one created while it stood (the job a measurement of another name ran meanwhile), nor one
    // created at the very time it was handled; one created after it was handled is said, as a new observation.
    assert_eq!(
        observations.change("Handled.", &[(1, ObservationChange::Deleted)], Time(12_000)),
        Ok(Ok(vec![true]))
    );
    assert_eq!(store.unhandled_machine_faults(), Ok(vec![(key("Link"), 2)]));
    for failed_at in [9_500, 10_000, 11_500, 12_000] {
        assert_eq!(
            store.add_machine_fault_observation(&fault, Time(13_000), &key("Prepare"), failed_at),
            Ok(None),
            "a failure created at {failed_at}"
        );
    }
    assert_eq!(
        store.add_machine_fault_observation(&fault, Time(13_000), &key("Prepare"), 12_500),
        Ok(Some(3))
    );
    assert_eq!(
        store.unhandled_machine_faults(),
        Ok(vec![(key("Link"), 2), (key("Prepare"), 3)])
    );
    // The engine's own observations list them, though they name no work.
    let numbers: Vec<u64> = (store.engine_observations().expect("read").iter())
        .map(|o| o.number)
        .collect();
    assert_eq!(numbers, [3, 2]);

    // Taken in by an item is handled too, from the time of the taking in: a failure created before it is the same as one
    // created while the observation stood, and one after it is said.
    assert_eq!(
        observations.change(
            "Taken in.",
            &[(2, ObservationChange::TakenIn(ItemNumber(1)))],
            Time(14_000)
        ),
        Ok(Ok(vec![true]))
    );
    for failed_at in [10_500, 13_500, 14_000] {
        assert_eq!(
            store.add_machine_fault_observation(&fault, Time(15_000), &key("Link"), failed_at),
            Ok(None),
            "a failure created at {failed_at}"
        );
    }
    assert_eq!(
        store.add_machine_fault_observation(&fault, Time(15_000), &key("Link"), 14_500),
        Ok(Some(4))
    );
}

// Reference: the item's need that each project's architect handles the machine faults of its own measurements. A fault is
// one project's: its observation is reported by that project, and the same machine, workflow, job and step in another
// project's measurements is another fault. A row said before the observation was of the failing works' project, under
// the engine's project and reported by the works', stays that project's handled fault. Fails where one project's
// unhandled fault keeps another's from being said, where handling one project's answers another's failures, or where a
// fault handled under the old form is said again.
#[test]
fn a_machine_fault_of_one_project_neither_keeps_back_nor_answers_another_projects_at_the_same_step() {
    let (db, mut store, _) = with_an_item();
    let observations = Observations::open(&db.path).expect("the observations open");
    let key = |project: &str| MachineFaultKey {
        project: project.to_string(),
        machine: "nuc".to_string(),
        workflow: "measure.yml".to_string(),
        job: "measure".to_string(),
        step: "Prepare".to_string(),
    };
    // As the engine said it before: of its own project `engine`, reported by the works'.
    let of = |project: &str| NewObservation {
        project: "engine".to_string(),
        reported_by: project.to_string(),
        ..adding("The step failed for two works.")
    };
    let said = |store: &mut Store, project: &str, at: u64, failed_at: u64| {
        store.add_machine_fault_observation(&of(project), Time(at), &key(project), failed_at)
    };
    assert_eq!(said(&mut store, "alpha", 10_000, 9_000), Ok(Some(1)));
    assert_eq!(
        said(&mut store, "beta", 11_000, 9_500),
        Ok(Some(2)),
        "alpha's stands, beta's is its own"
    );
    assert_eq!(
        store.unhandled_machine_faults(),
        Ok(vec![(key("alpha"), 1), (key("beta"), 2)]),
        "each project is refused by its own observation"
    );
    assert_eq!(
        observations.change("Handled.", &[(1, ObservationChange::Deleted)], Time(12_000)),
        Ok(Ok(vec![true]))
    );
    assert_eq!(
        observations.change("Handled.", &[(2, ObservationChange::Deleted)], Time(20_000)),
        Ok(Ok(vec![true]))
    );
    assert_eq!(
        store.handled_machine_faults(),
        Ok(vec![(key("alpha"), 12_000), (key("beta"), 20_000)]),
        "each project's failures are counted from its own handling"
    );
    // Alpha's failure after alpha's was handled is said, though beta's was handled later.
    assert_eq!(said(&mut store, "alpha", 21_000, 15_000), Ok(Some(3)));
    assert_eq!(
        said(&mut store, "beta", 21_000, 15_000),
        Ok(None),
        "beta's handling answered it"
    );
}

/// A list of runners the engine could not read, of this kind and name.
fn unread(kind: LayerKind, name: &str) -> RunnerLayer {
    RunnerLayer {
        kind,
        name: name.to_string(),
    }
}

// Reference: the schema's own words (db/schema.sql, `reported_runner_layers`): the engine adds no second observation of a
// machine's unread lists of runners while the latest of them is not handled, and, once it is handled, adds another only
// for a list that latest observation did not name; a list is told by its kind and name, so that an organisation whose
// name is the front of a repository's full name is a list of its own, and the lists of another machine are another key.
// Each observation names every list that was unread when it was said, and counts among the engine's. Fails where it is
// said twice while unhandled, where a handled one is followed at once by another for the lists it named, where a list is
// taken for one already named because its name is part of a name said, where another machine's lists are taken for this
// one's, where a list is left out of the rows kept, or where the observation is not the engine's.
#[test]
fn unread_lists_of_a_machines_runners_are_said_once_and_again_only_for_a_list_not_named() {
    let (db, mut store, _) = with_an_item();
    let observations = Observations::open(&db.path).expect("the observations open");
    let said = adding("A list of runners could not be read.");
    let repository = || unread(LayerKind::Repository, "acme/widgets");
    let organisation = || unread(LayerKind::Organisation, "acme");
    assert_eq!(
        store.add_unreadable_runners_observation(&said, Time(10_000), "14900k", &[repository()]),
        Ok(Some(1))
    );
    // Unhandled, nothing is said again, a list more or not.
    assert_eq!(
        store.add_unreadable_runners_observation(&said, Time(11_000), "14900k", &[repository()]),
        Ok(None)
    );
    assert_eq!(
        store.add_unreadable_runners_observation(&said, Time(11_000), "14900k", &[repository(), organisation()]),
        Ok(None)
    );
    // Another machine is a key of its own.
    assert_eq!(
        store.add_unreadable_runners_observation(&said, Time(11_000), "nuc", &[repository()]),
        Ok(Some(2))
    );
    // Handled, the lists it named are not said again, the whole of them or a part.
    assert_eq!(
        observations.change("Handled.", &[(1, ObservationChange::Deleted)], Time(12_000)),
        Ok(Ok(vec![true]))
    );
    assert_eq!(
        store.add_unreadable_runners_observation(&said, Time(13_000), "14900k", &[repository()]),
        Ok(None)
    );
    // The organisation's list is not the repository's: its name is the front of the repository's full name, which a
    // search of the text of the observation would find, and it is said, with every list not read now.
    assert_eq!(
        store.add_unreadable_runners_observation(&said, Time(13_000), "14900k", &[repository(), organisation()]),
        Ok(Some(3))
    );
    // That one names both, so that the repository's list alone is no new list, and one of another repository is.
    assert_eq!(
        observations.change("Handled.", &[(3, ObservationChange::Deleted)], Time(14_000)),
        Ok(Ok(vec![true]))
    );
    assert_eq!(
        store.add_unreadable_runners_observation(&said, Time(15_000), "14900k", &[organisation()]),
        Ok(None)
    );
    assert_eq!(
        store.add_unreadable_runners_observation(
            &said,
            Time(15_000),
            "14900k",
            &[unread(LayerKind::Repository, "acme/other")]
        ),
        Ok(Some(4))
    );
    // The reverse: after an observation that named only the organisation, the repository whose full name begins with it is
    // a new list.
    assert_eq!(
        store.add_unreadable_runners_observation(&said, Time(16_000), "third", &[organisation()]),
        Ok(Some(5))
    );
    assert_eq!(
        observations.change("Handled.", &[(5, ObservationChange::Deleted)], Time(17_000)),
        Ok(Ok(vec![true]))
    );
    assert_eq!(
        store.add_unreadable_runners_observation(&said, Time(18_000), "third", &[repository()]),
        Ok(Some(6))
    );
    // Every list an observation named is kept, with its machine, by its kind and name.
    let rows = |sql: &str| -> Vec<(String, String, String, u64)> {
        let file = Connection::open(&db.path).expect("the database opens");
        let mut query = file.prepare(sql).expect("the query is made");
        let rows = query
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)))
            .expect("the rows are read");
        rows.map(|row| row.expect("a row")).collect()
    };
    assert_eq!(
        rows("SELECT machine, layer, name, observation FROM reported_runner_layers ORDER BY observation, layer, name"),
        [
            ("14900k", "repository", "acme/widgets", 1),
            ("nuc", "repository", "acme/widgets", 2),
            ("14900k", "organisation", "acme", 3),
            ("14900k", "repository", "acme/widgets", 3),
            ("14900k", "repository", "acme/other", 4),
            ("third", "organisation", "acme", 5),
            ("third", "repository", "acme/widgets", 6),
        ]
        .map(|(machine, layer, name, observation)| (
            machine.to_string(),
            layer.to_string(),
            name.to_string(),
            observation
        ))
    );
    // The engine's own observations list them, though they name no work: the ones not handled.
    let numbers: Vec<u64> = (store.engine_observations().expect("read").iter())
        .map(|o| o.number)
        .collect();
    assert_eq!(numbers, [6, 4, 2]);
}
