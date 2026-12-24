//! The architect's remarks on the questions put to the owner: each is an entry of its question's work, kept with it and
//! read back with it, on the version of the question it names.

use decide::Seq;
use engine::{Question, Way};
use store::{Divergence, Entry, Fault};
use work::Remark;

use super::opening::{all_migrations, done, done_before, kept_in, migration, shape};
use super::*;

/// A question that the work goes on by its recommended option without.
fn asked(name: &str) -> Question {
    let way = |does: &str| Way {
        does: does.to_string(),
        follows: "it takes less".to_string(),
    };
    Question::Asked {
        name: name.to_string(),
        waits: false,
        recommends: Some(1),
        ask: "Which way?".to_string(),
        options: vec![way("the short way"), way("the long way")],
        about: None,
        reasons: BTreeMap::new(),
    }
}

/// The writer hands in its text and asks these questions beside.
fn asks(d: &mut Driver, names: &[&str]) {
    let mut came = hands_in(&[("text", None)]);
    came.said.questions = names.iter().map(|name| asked(name)).collect();
    d.end(came);
}

/// The architect remarks this on the version of the question.
fn remark(question: &str, version: u64, text: &str) -> Event {
    Event::Remarked {
        reservation: None,
        awaits: None,
        question: question.to_string(),
        version,
        text: text.to_string(),
    }
}

/// The place of the latest version of the question.
fn version_of(d: &Driver, name: &str) -> Seq {
    (d.work.records.questions.iter())
        .rfind(|q| q.name == name)
        .expect("the question was asked")
        .at
}

// Reference: the table of the remarks in db/schema.sql: each remark is kept with the question it is on, the version of
// it by its place, its text whole and its own place, whose moment says when it was written; the last on a version
// stands, and a question asked anew has none on its new version until one is written. The driver saves after each thing
// and loads back from a store opened anew, and compares. Fails where a remark is not kept, or is read back on another
// version, out of its order or with its text changed. One text is in
// Chinese and has line breaks.
#[test]
fn a_remark_loads_back_on_its_version_and_the_last_on_a_version_stands() {
    let mut d = Driver::saved();
    d.wrote("request", Outsider::Person, None);
    // Written while the writer's round is under way, what the outside wrote runs the writer again after it.
    d.wrote("main", Outsider::Outside, None);
    asks(&mut d, &["which", "scope"]);
    let (which, scope) = (version_of(&d, "which"), version_of(&d, "scope"));
    d.on(Event::Remarked {
        question: "which".into(),
        version: 1,
        text: "建议选 1。\n\n它改得少。".into(),
        reservation: Some(work::remark::Reservation::OwnerDecision),
        awaits: None,
    });
    d.on(remark("scope", 2, "Take 2."));
    d.on(remark("which", 1, "建议选 2。"));
    // The writer asks one of them anew.
    asks(&mut d, &["which"]);
    let anew = version_of(&d, "which");
    assert!(anew > which);
    let saving = d.saving.as_ref().expect("the work is saved");
    let kept = saving.db.open().load(saving.work).expect("the work loads");
    let of = |r: &Remark| (r.question.clone(), r.version, r.text.clone());
    assert_eq!(
        kept.remarks.iter().map(of).collect::<Vec<_>>(),
        [
            ("which".to_string(), which, "建议选 1。\n\n它改得少。".to_string()),
            ("scope".to_string(), scope, "Take 2.".to_string()),
            ("which".to_string(), which, "建议选 2。".to_string()),
        ]
    );
    let stands = |version| work::remark::on_version(&kept, version).map(|r| r.text.as_str());
    assert_eq!(
        (stands(which), stands(scope), stands(anew)),
        (Some("建议选 2。"), Some("Take 2."), None)
    );
    assert_eq!(
        work::remark::reservation_on(&kept, which).map(|remark| remark.text.as_str()),
        Some("建议选 1。\n\n它改得少。")
    );
    assert!(work::remark::reservation_on(&kept, scope).is_none());
    assert!(work::remark::reservation_on(&kept, anew).is_none());
    let times: Vec<Option<Time>> = kept.remarks.iter().map(|r| kept.time_of(r.at)).collect();
    assert!(
        times.iter().all(Option::is_some) && times.windows(2).all(|two| two[0] < two[1]),
        "each was written at a time of its own, in their order: {times:?}"
    );
    // The version asked anew takes one of its own, and the one before keeps its own.
    d.on(remark("which", 3, "Take 1 now."));
    assert_eq!(
        work::remark::on_version(&d.work, anew).map(|r| r.text.as_str()),
        Some("Take 1 now.")
    );
}

/// A way of changing the work's first remark, given the place of another question's version.
type Change = fn(&mut Work, Seq);

// Reference: decision tables-only-added-to: a remark kept is never changed or left out. Fails where a work whose remark
// the store holds is saved with another text, on another version or without it.
#[test]
fn a_remark_the_store_holds_is_refused_changed_or_missing() {
    let mut d = Driver::new();
    d.wrote("request", Outsider::Person, None);
    asks(&mut d, &["which", "scope"]);
    d.on(remark("which", 1, "Take 1."));
    let db = Db::new();
    let mut store = db.open();
    let work = first_work(&mut store);
    store.save(work, &d.work).expect("the work is saved");
    let at = d.work.remarks[0].at;
    let scope = version_of(&d, "scope");
    let changes: [(Divergence, Change); 3] = [
        (Divergence::Changed, |w, _| w.remarks[0].text.push_str(" Or 2.")),
        (Divergence::Changed, |w, scope| w.remarks[0].version = scope),
        (Divergence::Missing, |w, _| w.remarks.clear()),
    ];
    for (how, change) in changes {
        let mut changed = d.work.clone();
        change(&mut changed, scope);
        assert_eq!(
            store.save(work, &changed),
            Err(Fault::Diverged {
                table: "remarks",
                entry: Entry::At(at),
                how,
            })
        );
    }
    assert_eq!(store.load(work), Ok(d.work));
}

// Reference: the table's own foreign key: a remark is on a version of a question its work has. Fails where the store
// keeps one on a version there is none of, which no page could say the number of.
#[test]
fn a_remark_on_a_version_the_work_has_no_question_of_is_refused_and_nothing_is_kept() {
    let mut d = Driver::new();
    d.wrote("request", Outsider::Person, None);
    asks(&mut d, &["which"]);
    let db = Db::new();
    let mut store = db.open();
    let work = first_work(&mut store);
    store.save(work, &d.work).expect("the work is saved");
    let mut stray = d.work.clone();
    let at = stray.tick();
    stray.remarks.push(Remark {
        reservation: None,
        awaits: None,
        at,
        question: "which".to_string(),
        version: Seq(at.0 + 100),
        text: "Take 1.".to_string(),
    });
    stray.moments.push(Moment {
        from: at,
        at: Time(START + 60_000),
        launch: None,
        applied: None,
    });
    assert!(
        matches!(store.save(work, &stray), Err(Fault::Database(_))),
        "a remark on no version was kept"
    );
    assert_eq!(store.load(work), Ok(d.work));
}

// Reference: the migration's own words
// (db/migrations/202611301130-keep-the-architects-remarks-on-the-questions-put-to-the-owner.sql): a file made before it
// has no remark; opened, it holds what it held, has the table a new file has, and its questions take a remark. Fails
// where the migration loses an entry, leaves the table out or makes it otherwise.
#[test]
fn a_file_before_the_remarks_were_kept_is_migrated_with_no_remark_and_takes_one() {
    let mut d = Driver::new();
    d.wrote("request", Outsider::Person, None);
    asks(&mut d, &["which"]);
    let (old, new) = kept_in("202611301130", &d.work);
    assert_eq!(done(&old.path), done_before("202611301130"));
    let mut store = old.open();
    assert_eq!(done(&old.path), all_migrations());
    assert_eq!(shape(&old.path), shape(&new.path));
    assert_eq!(store.load(WorkNumber(1)), Ok(d.work.clone()));
    d.on(remark("which", 1, "Take 1."));
    store.save(WorkNumber(1), &d.work).expect("the work is saved");
    let kept = old.open().load(WorkNumber(1)).expect("the work loads");
    assert_eq!(kept, d.work);
    assert_eq!(kept.remarks.len(), 1);
}

#[test]
fn a_remark_kept_before_reservations_loads_without_a_reservation_after_migration() {
    const MIGRATION: &str = "202612200000";
    const TEXT: &str = "Keep the wording.";
    let mut d = Driver::new();
    d.wrote("request", Outsider::Person, None);
    asks(&mut d, &["which"]);
    d.on(remark("which", 1, TEXT));
    let old = Db::new();
    let number = {
        let mut store = old.open();
        let number = first_work(&mut store);
        store.save(number, &d.work).expect("the work with its remark is saved");
        number
    };

    {
        // This migration adds only one nullable column. Undo it on the fixture, keeping the saved row
        // and leaving only this migration to run on the next open.
        let mut file = Connection::open(&old.path).expect("the fixture opens");
        let before = file.transaction().unwrap();
        before
            .execute("ALTER TABLE remarks DROP COLUMN reservation", [])
            .unwrap();
        assert_eq!(
            before
                .execute("DELETE FROM migrations WHERE name = ?1", [migration(MIGRATION)])
                .unwrap(),
            1
        );
        let text: String = before
            .query_row("SELECT text FROM remarks", [], |row| row.get(0))
            .unwrap();
        assert_eq!(text, TEXT);
        let columns: u64 = before
            .query_row(
                "SELECT count(*) FROM pragma_table_info('remarks') WHERE name = 'reservation'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(columns, 0);
        before.commit().unwrap();
    }

    let work = old.open().load(number).expect("the work loads after migration");
    assert_eq!(work, d.work);
    assert_eq!(work.remarks[0].reservation, None);
    assert!(work::remark::reservation_on(&work, version_of(&d, "which")).is_none());
}
