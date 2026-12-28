//! A work that is not what the store holds where each of its tables ends, with more added, is refused, saying at which
//! entry of which table, and the database is left as it was; an entry before where its table ends is not read.

use decide::run::Limit;
use decide::{BlockId, Seq};
use engine::{Back, Given, Halt, Moment};
use store::{Divergence, Entry, Fault};
use work::Keyed;

use super::*;

/// A store holding the work of the history with a reopen after it, and that work.
fn held() -> (Db, Store, WorkNumber, Work) {
    let mut d = Driver::new();
    reopened_after(&mut d);
    // The engine merged its branch, landing a commit with the tree of the one its check judged.
    d.on(Event::Merged {
        checked: "0123abc".to_string(),
        commit: "4567def".to_string(),
    });
    // The engine sent a request to merge it, and learned that the request landed.
    d.on(Event::MergeSent {
        pull: 7,
        checked: "0123abc".to_string(),
    });
    d.on(Event::MergeSettled {
        pull: 7,
        checked: "0123abc".to_string(),
        landed: true,
    });
    // A round of its latest run took its share of a verdict on its lot, and waited for the other works of its lot.
    let run = d.work.records.started.last().expect("a run").run;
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
    d.work.waited.insert((run, 1), 1_234);
    // An answer to a query of one of its calls was taken.
    let halt = d.work.records.halted.last().expect("a call").halt;
    let at = d.work.tick();
    d.work.query_outcomes.push(work::Queried {
        at,
        halt,
        outcome: work::QueryOutcome {
            failed: false,
            reads: "{}".to_string(),
        },
    });
    // The engine found a cell's gathering long enough.
    let at = d.work.tick();
    d.work.records.push_gathered(decide::Gathered {
        cell: "write".into(),
        at,
    });
    held_as(d.work)
}

/// A store holding the work, and the work.
fn held_as(kept: Work) -> (Db, Store, WorkNumber, Work) {
    let db = Db::new();
    let mut store = db.open();
    let work = first_work(&mut store);
    store.save(work, &kept).expect("the work is saved");
    (db, store, work, kept)
}

/// Each way of changing an entry the store holds: the table that holds it, and the entry it changes.
pub(super) type Change = fn(&mut Work) -> (&'static str, Entry);

/// Takes the entry that came last out of the map and puts it in again as `change` leaves it, so that it still came
/// last: a key is inserted once. Gives its key.
fn change_last<K: Ord + Clone, V>(map: &mut Keyed<K, V>, change: impl FnOnce(&mut V)) -> K {
    let key = map.last_came().expect("an entry").0.clone();
    let mut value = map.remove(&key).expect("an entry");
    change(&mut value);
    map.insert(key.clone(), value);
    key
}

/// Each way of changing the entry a table of the store ends with, one for each table but `released`, whose entries are
/// a place alone, with nothing else to change: a place changed is an entry lacking, which [`removals`] makes.
fn changes() -> Vec<Change> {
    vec![
        |w| {
            w.records.change_in_place(|r| {
                let e = r.started.last_mut().expect("an entry");
                e.cell = "elsewhere".into();
                ("started", Entry::At(e.at))
            })
        },
        |w| {
            w.records.change_in_place(|r| {
                let e = r.started.last_mut().expect("an entry");
                e.basis.insert("elsewhere".into(), None);
                ("started", Entry::At(e.at))
            })
        },
        |w| {
            w.records.change_in_place(|r| {
                let e = r.rounds.last_mut().expect("an entry");
                e.run = RunId(999);
                ("rounds", Entry::At(e.at))
            })
        },
        |w| {
            w.records.change_in_place(|r| {
                let e = r.returned.last_mut().expect("an entry");
                e.run = RunId(999);
                ("returned", Entry::At(e.at))
            })
        },
        |w| {
            w.records.change_in_place(|r| {
                let e = r.halted.last_mut().expect("an entry");
                e.on = if e.on.is_some() { None } else { Some(Who::Owner) };
                ("halted", Entry::At(e.at))
            })
        },
        |w| {
            w.records.change_in_place(|r| {
                let e = r.done.last_mut().expect("an entry");
                e.halt = HaltId(999);
                ("done", Entry::At(e.at))
            })
        },
        |w| {
            w.records.change_in_place(|r| {
                let e = r.finished.last_mut().expect("an entry");
                e.waits_for = Some("elsewhere".into());
                ("finished", Entry::At(e.at))
            })
        },
        |w| {
            w.records.change_in_place(|r| {
                let e = r.finished.last_mut().expect("an entry");
                e.dealt_with = Some(vec!["elsewhere".into()]);
                ("finished", Entry::At(e.at))
            })
        },
        |w| {
            w.records.change_in_place(|r| {
                let e = r.abandoned.last_mut().expect("an entry");
                e.run = RunId(999);
                ("abandoned", Entry::At(e.at))
            })
        },
        |w| {
            w.records.change_in_place(|r| {
                let e = r.written.last_mut().expect("an entry");
                e.matters = !e.matters;
                ("written", Entry::At(e.at))
            })
        },
        |w| {
            w.records.change_in_place(|r| {
                let e = r.questions.last_mut().expect("an entry");
                e.waits = !e.waits;
                ("questions", Entry::At(e.at))
            })
        },
        |w| {
            w.records.change_in_place(|r| {
                let e = r.answers.last_mut().expect("an entry");
                e.option += 1;
                ("answers", Entry::At(e.at))
            })
        },
        |w| {
            w.records.change_in_place(|r| {
                let e = r.let_go.last_mut().expect("an entry");
                e.cell = "elsewhere".into();
                ("let_go", Entry::At(e.at))
            })
        },
        |w| {
            w.records.change_in_place(|r| {
                let e = r.gathered.last_mut().expect("an entry");
                e.cell = "elsewhere".into();
                ("gathered", Entry::At(e.at))
            })
        },
        |w| {
            w.records.change_in_place(|r| {
                let e = r.follows.last_mut().expect("an entry");
                e.followed = !e.followed;
                ("follows", Entry::At(e.at))
            })
        },
        |w| {
            w.records.change_in_place(|r| {
                let e = r.clears.last_mut().expect("an entry");
                e.upto = Seq(e.upto.0 + 1);
                ("clears", Entry::At(e.at))
            })
        },
        |w| {
            w.records.change_in_place(|r| {
                let e = r.pauses.last_mut().expect("an entry");
                e.paused = !e.paused;
                ("pauses", Entry::At(e.at))
            })
        },
        |w| {
            // The same cancel, said for another reason.
            let at = *w.records.cancels.last().expect("a cancel");
            w.why_cancelled.insert(at, "for another reason".into());
            ("cancelled", Entry::At(at))
        },
        |w| {
            // The same reopen, said for another reason.
            let at = *w.records.reopens.last().expect("a reopen");
            w.why_reopened.insert(at, "for another reason".into());
            ("reopened", Entry::At(at))
        },
        |w| {
            let latest = *w.contents.keys().map(|(_, at)| at).max().expect("a content");
            let ((block, at), content) = (w.contents.iter_mut())
                .find(|((_, at), _)| *at == latest)
                .expect("a content");
            *content = format!("{}, changed", content.read().expect("held")).into();
            let entry = Entry::Version {
                block: block.clone(),
                at: *at,
            };
            ("contents", entry)
        },
        |w| {
            let (run, round) = change_last(&mut w.given, |given| {
                *given = match given {
                    Given::Task => Given::Results(vec![]),
                    _ => Given::Task,
                }
            });
            ("given", Entry::Round { run, round })
        },
        |w| {
            let (run, round) = change_last(&mut w.back, |back| {
                *back = std::sync::Arc::new(match &**back {
                    Back::Asked(_) => Back::HandedIn(vec![]),
                    Back::HandedIn(_) | Back::Failed { .. } | Back::Returned { .. } => Back::Asked(vec![]),
                })
            });
            ("back", Entry::Round { run, round })
        },
        |w| {
            let call = change_last(&mut w.halts, |what| *what = Halt::AtLimit(Limit::Calls { made: 99 }));
            ("halts", Entry::Halt(call))
        },
        |w| {
            let call = change_last(&mut w.results, |result| {
                *result = format!("{}, changed", result.read().expect("held")).into()
            });
            ("results", Entry::Halt(call))
        },
        |w| {
            let q = w.query_outcomes.last_mut().expect("an entry");
            q.outcome.failed = !q.outcome.failed;
            ("query_outcomes", Entry::At(q.at))
        },
        |w| {
            let (run, round) = change_last(&mut w.spent, |spent| spent.took.usd_micros += 1);
            ("spent", Entry::Round { run, round })
        },
        |w| {
            let m = w.moments.last_mut().expect("an entry");
            m.at = Time(0);
            ("moments", Entry::At(m.from))
        },
        |w| {
            let s = w.sessions.last_mut().expect("an entry");
            s.line.push_str(" again");
            ("sessions", Entry::At(s.at))
        },
        |w| {
            let r = w.ran.last_mut().expect("an entry");
            r.on.model.push_str(" again");
            ("ran", Entry::At(r.at))
        },
        |w| {
            let p = w.pulls.last_mut().expect("an entry");
            p.number += 1;
            ("pulls", Entry::At(p.at))
        },
        |w| {
            let m = w.merges.last_mut().expect("an entry");
            m.commit.push('0');
            ("merges", Entry::At(m.at))
        },
        |w| {
            w.records.change_in_place(|r| {
                let c = r.lot_checks.last_mut().expect("an entry");
                c.check.steps += 1;
                ("lot_checks", Entry::At(c.at))
            })
        },
        |w| {
            let (run, round) = change_last(&mut w.waited, |millis| *millis += 1);
            ("waited", Entry::Round { run, round })
        },
        |w| {
            w.records.change_in_place(|r| {
                let m = r.merge_sent.last_mut().expect("an entry");
                m.pull += 1;
                ("merge_sent", Entry::At(m.at))
            })
        },
        |w| {
            w.records.change_in_place(|r| {
                let s = r.merge_settled.last_mut().expect("an entry");
                s.landed = !s.landed;
                ("merge_settled", Entry::At(s.at))
            })
        },
    ]
}

/// Each way of taking out an entry the store holds: the table that holds it, and the entry taken out.
fn removals() -> Vec<Change> {
    vec![
        |w| {
            w.records
                .change_in_place(|r| ("started", Entry::At(r.started.pop().expect("a run").at)))
        },
        |w| {
            w.records
                .change_in_place(|r| ("rounds", Entry::At(r.rounds.pop().expect("a round").at)))
        },
        |w| {
            w.records
                .change_in_place(|r| ("returned", Entry::At(r.returned.pop().expect("a return").at)))
        },
        |w| {
            w.records
                .change_in_place(|r| ("halted", Entry::At(r.halted.pop().expect("a halt").at)))
        },
        |w| {
            w.records
                .change_in_place(|r| ("done", Entry::At(r.done.pop().expect("a result").at)))
        },
        |w| {
            w.records
                .change_in_place(|r| ("finished", Entry::At(r.finished.pop().expect("a finish").at)))
        },
        |w| {
            w.records
                .change_in_place(|r| ("abandoned", Entry::At(r.abandoned.pop().expect("an abandoning").at)))
        },
        |w| {
            w.records
                .change_in_place(|r| ("written", Entry::At(r.written.pop().expect("a write").at)))
        },
        |w| {
            w.records
                .change_in_place(|r| ("questions", Entry::At(r.questions.pop().expect("a question").at)))
        },
        |w| {
            w.records
                .change_in_place(|r| ("answers", Entry::At(r.answers.pop().expect("an answer").at)))
        },
        |w| {
            w.records
                .change_in_place(|r| ("let_go", Entry::At(r.let_go.pop().expect("a let-go").at)))
        },
        |w| {
            w.records
                .change_in_place(|r| ("gathered", Entry::At(r.gathered.pop().expect("a finding").at)))
        },
        |w| {
            w.records
                .change_in_place(|r| ("follows", Entry::At(r.follows.pop().expect("a follow").at)))
        },
        |w| {
            w.records
                .change_in_place(|r| ("clears", Entry::At(r.clears.pop().expect("a clear").at)))
        },
        |w| {
            w.records
                .change_in_place(|r| ("pauses", Entry::At(r.pauses.pop().expect("a pause").at)))
        },
        |w| {
            w.records
                .change_in_place(|r| ("cancelled", Entry::At(r.cancels.pop().expect("cancelled"))))
        },
        |w| {
            w.records
                .change_in_place(|r| ("released", Entry::At(r.releases.pop().expect("released"))))
        },
        |w| {
            w.records
                .change_in_place(|r| ("reopened", Entry::At(r.reopens.pop().expect("reopened"))))
        },
        |w| {
            let latest = w.contents.keys().max_by_key(|(_, at)| *at).cloned().expect("a content");
            w.contents.remove(&latest);
            let (block, at) = latest;
            ("contents", Entry::Version { block, at })
        },
        |w| {
            let (run, round) = *w.given.last_came().expect("a round given").0;
            w.given.remove(&(run, round));
            ("given", Entry::Round { run, round })
        },
        |w| {
            let (run, round) = *w.back.last_came().expect("a round come back").0;
            w.back.remove(&(run, round));
            ("back", Entry::Round { run, round })
        },
        |w| {
            let call = *w.halts.last_came().expect("a halt").0;
            w.halts.remove(&call);
            ("halts", Entry::Halt(call))
        },
        |w| {
            let call = *w.results.last_came().expect("a result").0;
            w.results.remove(&call);
            ("results", Entry::Halt(call))
        },
        |w| {
            let (run, round) = *w.spent.last_came().expect("a cost").0;
            w.spent.remove(&(run, round));
            ("spent", Entry::Round { run, round })
        },
        |w| {
            (
                "query_outcomes",
                Entry::At(w.query_outcomes.pop().expect("an outcome").at),
            )
        },
        |w| ("moments", Entry::At(w.moments.pop().expect("a moment").from)),
        |w| ("sessions", Entry::At(w.sessions.pop().expect("a session").at)),
        |w| ("ran", Entry::At(w.ran.pop().expect("a try").at)),
        |w| ("pulls", Entry::At(w.pulls.pop().expect("a pull").at)),
        |w| ("merges", Entry::At(w.merges.pop().expect("a merge").at)),
        |w| {
            w.records
                .change_in_place(|r| ("lot_checks", Entry::At(r.lot_checks.pop().expect("a verdict").at)))
        },
        |w| {
            let (run, round) = *w.waited.last_came().expect("a wait").0;
            w.waited.remove(&(run, round));
            ("waited", Entry::Round { run, round })
        },
        |w| {
            w.records
                .change_in_place(|r| ("merge_settled", Entry::At(r.merge_settled.pop().expect("an answer").at)))
        },
        |w| {
            w.records
                .change_in_place(|r| ("merge_sent", Entry::At(r.merge_sent.pop().expect("a request").at)))
        },
    ]
}

/// Saving the work is refused as diverged at the entry, and the database is as it was.
pub(super) fn refused(
    db: &Db,
    store: &mut Store,
    work: WorkNumber,
    given: &Work,
    table: &'static str,
    entry: Entry,
    how: Divergence,
) {
    let before = dump(&db.path);
    refused_against(&before, db, store, (work, given), (table, entry, how));
}

/// What the database holds, every table of it ([`dump`]).
type Dumped = BTreeMap<String, Vec<Vec<String>>>;

/// Saving the work is refused as diverged at the entry, and the database is `before`, as it was before the save: what
/// a test that saves one work refused again and again dumps once.
fn refused_against(
    before: &Dumped,
    db: &Db,
    store: &mut Store,
    (work, given): (WorkNumber, &Work),
    (table, entry, how): (&'static str, Entry, Divergence),
) {
    let fault = Fault::Diverged { table, entry, how };
    assert_eq!(store.save(work, given), Err(fault));
    assert_eq!(&dump(&db.path), before, "a refused save changed the database ({table})");
}

// A work changed at the entry a table of the store ends with is refused for that table, and nothing of it is saved, what
// is new beside the change neither: every table but `released` (see [`changes`]). Fails where a table's change is saved,
// or refused naming another table or entry. It runs in the nightly group `store-every-table` (`.config/nightly.toml`),
// and before every merge that changes what it is built from.
#[test]
fn a_work_changed_at_the_entry_a_table_ends_with_is_refused_for_every_table_and_nothing_is_saved() {
    let (db, mut store, work, kept) = held();
    let changes = changes();
    let tables: BTreeSet<&str> = changes.iter().map(|change| change(&mut kept.clone()).0).collect();
    // Every table of the records and of the work, but `released` (see [`changes`]).
    assert_eq!(tables.len(), 33, "a table has no change: {tables:?}");
    // Each save is refused and leaves the database as it was, so it is the same before every save.
    let before = dump(&db.path);
    for change in changes {
        let mut given = kept.clone();
        let (table, entry) = change(&mut given);
        // What is new beside the change is not saved either.
        given
            .contents
            .insert((BlockId::from("text"), Seq(1_000_000)), "new".into());
        given.moments.push(Moment {
            from: Seq(1_000_000),
            at: Time(START * 2),
            launch: None,
            applied: None,
        });
        refused_against(
            &before,
            &db,
            &mut store,
            (work, &given),
            (table, entry, Divergence::Changed),
        );
    }
    assert_eq!(store.load(work), Ok(kept));
}

// A work lacking the entry a table of the store ends with is refused for that table, and records with no entry at all
// for the latest start: every table. Fails where a table's loss is saved, or refused naming another table or entry. It
// runs in the nightly group `store-every-table`, as the test above.
#[test]
fn a_work_lacking_the_entry_a_table_ends_with_is_refused_for_every_table() {
    let (db, mut store, work, kept) = held();
    // Each save is refused and leaves the database as it was, so it is the same before every save.
    let before = dump(&db.path);
    for removal in removals() {
        let mut given = kept.clone();
        let (table, entry) = removal(&mut given);
        refused_against(
            &before,
            &db,
            &mut store,
            (work, &given),
            (table, entry, Divergence::Missing),
        );
    }
    let latest = Entry::At(kept.records.started.last().expect("a run").at);
    let nothing = Work::default();
    refused_against(
        &before,
        &db,
        &mut store,
        (work, &nothing),
        ("started", latest, Divergence::Missing),
    );
    assert_eq!(store.load(work), Ok(kept));
}

// Reference: decision a-save-writes-what-comes-after-where-the-store-ends: a save reads of the store only where each
// table ends, so that an entry before it, changed in the work, is not looked at, and what the work adds after is kept.
// In memory the engine changes no entry once added. Fails where a save reads what the store holds before where a table
// ends, as the reading of the whole work did.
#[test]
fn an_entry_changed_before_where_its_table_ends_is_not_read_and_what_comes_after_is_kept() {
    let (db, mut store, work, kept) = held();
    assert!(kept.records.started.len() > 1, "the first run is not the latest");
    let mut given = kept.clone();
    given.records.change_in_place(|r| r.started[0].cell = "judge".into());
    let added = (BlockId::from("text"), Seq(1_000_000));
    given.contents.insert(added.clone(), "new".into());
    store.save(work, &given).expect("the work is saved");
    let mut expected = kept.clone();
    expected.contents.insert(added, "new".into());
    assert_eq!(db.open().load(work), Ok(expected));
}

#[test]
fn a_work_the_store_does_not_have_is_neither_saved_nor_loaded() {
    let mut store = Store::in_memory().expect("the store opens");
    first_work(&mut store);
    let none = WorkNumber(2);
    assert_eq!(store.save(none, &Work::default()), Err(Fault::NoSuchWork(none)));
    assert_eq!(store.load(none), Err(Fault::NoSuchWork(none)));
}

#[test]
fn a_work_of_the_new_form_changed_at_or_lacking_the_entry_a_table_ends_with_is_refused() {
    let (db, mut store, work, kept) = held_as(of_the_new_form());
    let changes: Vec<Change> = vec![
        |w| {
            w.records.change_in_place(|r| {
                let e = r.finished.last_mut().expect("an entry");
                e.dealt_with = None;
                ("finished", Entry::At(e.at))
            })
        },
        |w| {
            w.records.change_in_place(|r| {
                let e = r.finished.last_mut().expect("an entry");
                e.writes[0].meaning_unchanged = !e.writes[0].meaning_unchanged;
                ("finished", Entry::At(e.at))
            })
        },
        |w| {
            w.records.change_in_place(|r| {
                let e = r.put_in.last_mut().expect("an entry");
                e.run = RunId(999);
                ("put_in", Entry::At(e.at))
            })
        },
        |w| {
            w.records.change_in_place(|r| {
                let e = r.hurried.last_mut().expect("an entry");
                e.version = Seq(e.version.0 + 1);
                ("hurried", Entry::At(e.at))
            })
        },
        |w| {
            let e = w.filled.last_mut().expect("a filling");
            e.fills.pop();
            ("filled", Entry::At(e.at))
        },
        |w| {
            let e = w.filled.last_mut().expect("a filling");
            e.attempt += 1;
            ("filled", Entry::At(e.at))
        },
    ];
    for change in changes {
        let mut given = kept.clone();
        let (table, entry) = change(&mut given);
        refused(&db, &mut store, work, &given, table, entry, Divergence::Changed);
    }
    let removals: Vec<Change> = vec![
        |w| {
            w.records
                .change_in_place(|r| ("put_in", Entry::At(r.put_in.pop().expect("a version put in").at)))
        },
        |w| {
            w.records.change_in_place(|r| {
                (
                    "hurried",
                    Entry::At(r.hurried.pop().expect("a round told to hand in").at),
                )
            })
        },
        |w| ("filled", Entry::At(w.filled.pop().expect("a filling").at)),
    ];
    for removal in removals {
        let mut given = kept.clone();
        let (table, entry) = removal(&mut given);
        refused(&db, &mut store, work, &given, table, entry, Divergence::Missing);
    }
    assert_eq!(store.load(work), Ok(kept));
}
