//! The versions of the flows works run on: each kept once, each file once, however many versions hold it; a work's
//! entries in `on_flow` and what its time went to read back as written; the records keep every name as recorded, and a
//! work read through its moves saves as it was read (decision `a-move-is-read-through-the-renumberings`).

use decide::{BlockId, CellId, Reading};
use store::{Divergence, Entry, KeptFlow, KeptOutline};
use work::{KeptTime, OnFlow, Stand, Stretch, TurnSpan, Went};

use super::diverged::{Change, refused};
use super::opening::{
    all_migrations, before_follows_were_kept, before_held_calls, before_jobs_said_how_long_they_queued,
    before_pauses_waited_for_items, before_unpriced, done, shape,
};
use super::*;

/// A version of the judged flow as the store is given it: these files, each with a digest of its own making, and an
/// outline that is the version's name in words.
fn kept(version: &str, files: &[(&str, &str)]) -> KeptFlow {
    KeptFlow {
        version: version.to_string(),
        name: "judged".to_string(),
        files: (files.iter())
            .map(|(path, text)| (path.to_string(), (format!("digest of {text}"), text.to_string())))
            .collect(),
        outline: format!("{{\"of\": \"{version}\"}}"),
    }
}

/// The rows of a table of the file.
fn count(path: &Path, table: &str) -> u64 {
    let db = Connection::open(path).expect("the database opens");
    (db.query_row(&format!("SELECT count(*) FROM {table}"), [], |row| row.get(0))).expect("the rows are counted")
}

#[test]
fn a_version_kept_twice_is_kept_once_and_a_file_two_versions_hold_once() {
    let db = Db::new();
    let mut store = db.open();
    let a = kept("a", &[("flow.toml", "one"), ("cells/S1.toml", "start")]);
    let b = kept("b", &[("flow.toml", "two"), ("cells/S1.toml", "start")]);
    store.keep_flow(&a).expect("a is kept");
    store.keep_flow(&a).expect("a is kept again, as nothing");
    store.keep_flow(&b).expect("b is kept");
    assert_eq!(count(&db.path, "flows"), 2);
    assert_eq!(count(&db.path, "flow_files"), 3, "the file both hold is kept once");
    let outline = |version: &str| KeptOutline {
        version: version.to_string(),
        name: "judged".to_string(),
        outline: format!("{{\"of\": \"{version}\"}}"),
    };
    assert_eq!(db.open().outlines(), Ok(vec![outline("a"), outline("b")]));
}

#[test]
fn a_work_s_moves_and_what_its_time_went_to_read_back_as_written_its_records_as_recorded() {
    let db = Db::new();
    let mut store = db.open();
    store.keep_flow(&kept("a", &[("flow.toml", "one")])).expect("a is kept");
    store.keep_flow(&kept("b", &[("flow.toml", "two")])).expect("b is kept");
    let number = first_work(&mut store);
    let mut d = Driver::new();
    d.work
        .onto(Time(START).into(), Some("a".to_string()), Reading::default());
    d.wrote("request", Outsider::Person, None);
    d.end(hands_in(&[("text", None)]));
    // Saved as it was recorded, before the move; the move is then saved as the work's only new entry.
    store.save(number, &d.work).expect("the work is saved as recorded");
    let reading = Reading {
        cells: [(CellId::from("write"), CellId::from("drafting"))]
            .into_iter()
            .collect(),
        blocks: [(BlockId::from("text"), BlockId::from("draft"))].into_iter().collect(),
    };
    d.work.onto(Time(START + 60_000).into(), Some("b".to_string()), reading);
    store.save(number, &d.work).expect("the work is saved with its move");
    let stretch = Stretch {
        from: Time(START),
        until: Time(START + 1000),
        went: Went::Model,
    };
    let at = d.work.tick();
    d.work.kept_time.push(KeptTime {
        at,
        stretches: vec![stretch],
        turn: Some(vec![
            TurnSpan {
                from: Time(START),
                until: Some(Time(START + 500)),
                stand: Stand::Holds,
                first: false,
                leads_since: None,
            },
            TurnSpan {
                from: Time(START + 500),
                until: Some(Time(START + 800)),
                stand: Stand::Wants {
                    since: Time(START + 500),
                    passed_over: false,
                },
                first: false,
                leads_since: None,
            },
            TurnSpan {
                from: Time(START + 800),
                until: None,
                stand: Stand::Wants {
                    since: Time(START + 500),
                    passed_over: true,
                },
                first: false,
                leads_since: None,
            },
        ]),
        separated: true,
    });
    // A work that held the turn nowhere keeps none held, apart from one kept before they were kept, which keeps none.
    for turn in [Some(Vec::new()), None] {
        let at = d.work.tick();
        d.work.kept_time.push(KeptTime {
            at,
            stretches: Vec::new(),
            turn,
            separated: false,
        });
    }
    store
        .save(number, &d.work)
        .expect("the work read through its move saves again, with what came after");
    let loaded = db.open().load(number).expect("the work loads");
    assert_eq!(loaded.flows, d.work.flows);
    assert_eq!(
        loaded.flows,
        [
            OnFlow {
                at: Seq(1),
                version: Some("a".to_string())
            },
            OnFlow {
                at: d.work.flows[1].at,
                version: Some("b".to_string())
            }
        ]
    );
    assert_eq!(loaded.kept_time, d.work.kept_time);
    // The store keeps every name as it was recorded; read through the move, the records are the work's.
    assert!(loaded.records.started.iter().any(|s| s.cell.as_str() == "write"));
    assert!(loaded.contents.keys().any(|(block, _)| block.as_str() == "text"));
    let mut read = loaded.clone();
    read.read_through(&d.work.readings);
    assert_eq!(read.records, d.work.records);
    assert_eq!(read.contents, d.work.contents);
    assert!(read.records.started.iter().all(|s| s.cell.as_str() != "write"));
}

#[test]
fn a_file_before_the_versions_of_the_flows_were_kept_is_migrated_with_no_version_kept_no_work_on_one_and_no_time_kept()
{
    let mut d = Driver::new();
    history(&mut d);
    let mut work = d.work;
    before_pauses_waited_for_items(&mut work);
    before_held_calls(&mut work);
    before_unpriced(&mut work);
    let (old, new) = kept_before_the_versions_of_the_flows(&work);
    let store = old.open();
    // The file ends at the schema of this build, whichever migrations follow the one that makes the tables below.
    assert_eq!(done(&old.path), all_migrations());
    assert_eq!(
        shape(&old.path),
        shape(&new.path),
        "the migrated file has other tables than a new one"
    );
    // A file made before the versions of the flows were kept kept no times of the runs of the CI, which a current one keeps.
    work.timed.clear();
    assert_eq!(store.load(WorkNumber(1)), Ok(before_follows_were_kept(work)));
    for table in ["flow_files", "flows", "on_flow", "kept_time"] {
        assert_eq!(count(&old.path, table), 0, "{table} holds rows");
    }
    assert_eq!(store.outlines(), Ok(Vec::new()));
}

/// The work as a file made before the versions of the flows were kept holds it, and a current file that holds it.
fn kept_before_the_versions_of_the_flows(work: &Work) -> (Db, Db) {
    super::opening::kept_in("202611211200", work)
}

// What was kept of the stretches a work held the turn before it kept the stretches it wanted it has only the first, and
// is read as holding, which it was: the stretches kept since say each how the work stood, a pause of its own breaking
// none of wanting.
#[test]
fn stretches_kept_before_wanting_was_kept_are_read_as_holding() {
    let mut d = Driver::new();
    history(&mut d);
    let mut work = d.work;
    let at = work.tick();
    work.kept_time.push(KeptTime {
        at,
        stretches: Vec::new(),
        turn: Some(Vec::new()),
        separated: true,
    });
    let db = Db::new();
    let mut store = db.open();
    let number = first_work(&mut store);
    store.save(number, &work).expect("the work saves");
    let file = Connection::open(&db.path).expect("the database opens");
    file.execute(
        "UPDATE kept_time SET turn = '[{\"from\": 100, \"until\": 600}, {\"from\": 700, \"until\": null}]'",
        [],
    )
    .expect("the kept turn is written as it was before wanting was kept");
    let loaded = db.open().load(number).expect("the work loads");
    let held = |from: u64, until: Option<u64>| TurnSpan {
        from: Time(from),
        until: until.map(Time),
        stand: Stand::Holds,
        first: false,
        leads_since: None,
    };
    assert_eq!(
        loaded.kept_time[0].turn,
        Some(vec![held(100, Some(600)), held(700, None)])
    );
}

// A file made before the turn an ended work held was kept kept no stretches a work held the turn of its project: what it kept of the time of its works is
// read as it was, with none held, which is not the same as a work that held it nowhere.
#[test]
fn a_file_before_the_turn_an_ended_work_held_was_kept_is_migrated_with_its_kept_times_read_as_holding_no_turn() {
    let mut d = Driver::new();
    history(&mut d);
    let mut work = d.work;
    before_held_calls(&mut work);
    before_unpriced(&mut work);
    before_jobs_said_how_long_they_queued(&mut work);
    let at = work.tick();
    work.kept_time.push(KeptTime {
        at,
        stretches: vec![Stretch {
            from: Time(START),
            until: Time(START + 1000),
            went: Went::Owner,
        }],
        turn: None,
        separated: false,
    });
    let (old, new) = super::opening::kept_in("202611231620", &work);
    let store = old.open();
    assert_eq!(done(&old.path), all_migrations());
    assert_eq!(
        shape(&old.path),
        shape(&new.path),
        "the migrated file has other tables than a new one"
    );
    assert_eq!(store.load(WorkNumber(1)), Ok(before_follows_were_kept(work)));
    assert_eq!(count(&old.path, "kept_time"), 1);
}

// A file made before the slots were kept told no wait for a slot apart from the others in what it kept of the time of its works, and kept
// no time a job of a run of the CI waited for a runner: what it kept is read as it was, each kept time as one that does
// not tell a wait for a slot apart, which is not the same as one that does and holds none, and each job as one that
// said nothing of it.
#[test]
fn a_file_before_the_slots_were_kept_is_migrated_with_its_kept_times_not_telling_a_slot_apart_and_its_jobs_not_saying_how_long_they_queued()
 {
    let mut d = Driver::new();
    history(&mut d);
    let mut work = d.work;
    let at = work.tick();
    work.kept_time.push(KeptTime {
        at,
        stretches: vec![Stretch {
            from: Time(START),
            until: Time(START + 1000),
            went: Went::Other,
        }],
        turn: Some(Vec::new()),
        separated: true,
    });
    for timed in &mut work.timed {
        for job in &mut timed.reading.jobs {
            job.queued_millis = Some(4_000);
        }
    }
    let mut kept_before = before_follows_were_kept(work.clone());
    kept_before.kept_time[0].separated = false;
    before_jobs_said_how_long_they_queued(&mut kept_before);
    let (old, new) = super::opening::kept_in("202611261800", &work);
    let store = old.open();
    assert_eq!(done(&old.path), all_migrations());
    assert_eq!(
        shape(&old.path),
        shape(&new.path),
        "the migrated file has other tables than a new one"
    );
    assert_eq!(store.load(WorkNumber(1)), Ok(kept_before));
    assert_eq!(count(&old.path, "slots_set"), 0, "no slots were kept before");
}

#[test]
fn a_file_before_the_forks_were_kept_is_migrated_with_no_fork_kept() {
    let mut d = Driver::new();
    history(&mut d);
    let mut work = d.work;
    before_pauses_waited_for_items(&mut work);
    before_held_calls(&mut work);
    before_unpriced(&mut work);
    let (old, new) = super::opening::kept_in("202611221500", &work);
    let store = old.open();
    assert_eq!(done(&old.path), all_migrations());
    assert_eq!(
        shape(&old.path),
        shape(&new.path),
        "the migrated file has other tables than a new one"
    );
    // A file made before the forks were kept kept no times of the runs of the CI, which a current one keeps.
    work.timed.clear();
    assert_eq!(store.load(WorkNumber(1)), Ok(before_follows_were_kept(work)));
    assert_eq!(count(&old.path, "forked"), 0, "a work kept before has no fork");
}

// A fork kept before the tokens written to the cache were kept apart says no count of them, and reads back as saying
// none, not as none written; a later fork keeps its count. Fails where the count is read back as 0 for a fork that says
// none, or the shared columns of a fork are read at other places than they were written.
#[test]
fn a_fork_that_says_no_count_of_the_tokens_written_to_the_cache_reads_back_as_saying_none() {
    let db = Db::new();
    let mut store = db.open();
    let number = first_work(&mut store);
    let mut d = Driver::new();
    history(&mut d);
    let run = d.work.records.rounds[0].run;
    let took = |cache_written_tokens: Option<u64>| Took {
        usd_micros: 7,
        unpriced: true,
        uncounted: cache_written_tokens.is_some(),
        uncached_tokens: 3,
        cache_written_tokens,
        cache_written_long_tokens: None,
        cached_tokens: 5,
        output_tokens: 11,
    };
    for took in [took(None), took(Some(2))] {
        d.on(Event::ForkBegan {
            payer: None,
            reading: None,
            run,
            round: 1,
            n: 1,
        });
        d.on(Event::Forked {
            payer: None,
            run,
            round: 1,
            took,
            on: None,
        });
    }
    store.save(number, &d.work).expect("the work is saved with its forks");
    let loaded = db.open().load(number).expect("the work loads");
    let read: Vec<Took> = loaded.forked.iter().map(|f| f.took).collect();
    assert_eq!(read, [took(None), took(Some(2))]);
}

#[test]
fn the_forks_of_a_work_read_back_as_written_each_with_its_round_and_what_it_took() {
    let db = Db::new();
    let mut store = db.open();
    let number = first_work(&mut store);
    let mut d = Driver::new();
    history(&mut d);
    let run = d.work.records.rounds[0].run;
    let took = |usd_micros| Took {
        usd_micros,
        uncached_tokens: 120,
        cache_written_tokens: Some(100),
        cache_written_long_tokens: Some(40),
        cached_tokens: 18_100,
        output_tokens: 30,
        ..Took::NOTHING
    };
    let on = |account: Option<&str>| {
        Some(work::RanAs {
            program: "claude".to_string(),
            model: "m".to_string(),
            account: account.map(str::to_string),
        })
    };
    d.on(Event::ForkBegan {
        payer: None,
        reading: None,
        run,
        round: 1,
        n: 1,
    });
    d.on(Event::Forked {
        payer: None,
        run,
        round: 1,
        took: took(400_000),
        on: on(Some("work")),
    });
    d.on(Event::ForkPaid {
        of: number.0,
        run,
        round: 1,
        took: took(1_000),
        on: on(None),
    });
    store.save(number, &d.work).expect("the work is saved with a fork");
    d.on(Event::Forked {
        payer: None,
        run,
        round: 1,
        took: took(250_000),
        on: None,
    });
    d.on(Event::Pinged {
        line: "other".to_string(),
        session: 0,
        spent: Spent {
            took: took(3_000),
            ..Spent::NOTHING
        },
        failed: None,
        on: on(Some("work")),
    });
    // A fork the work pays for reads back with its mark of tokens not all counted.
    d.on(Event::ForkPaid {
        of: number.0,
        run,
        round: 1,
        took: Took {
            uncounted: true,
            ..took(100_000)
        },
        on: None,
    });
    store
        .save(number, &d.work)
        .expect("the work is saved with a second fork");
    assert_eq!(d.work.forked.len(), 2);
    let loaded = db.open().load(number).expect("the work loads");
    assert_eq!(loaded.forked, d.work.forked);
    assert_eq!((&loaded.paid, &loaded.pinged), (&d.work.paid, &d.work.pinged));
    assert!(loaded.paid[1].took.uncounted);
    assert_eq!(
        (loaded.forked[0].took.usd_micros, loaded.forked[1].took.usd_micros),
        (400_000, 250_000)
    );
    assert_eq!(loaded.fork_began, d.work.fork_began);
    assert_eq!(
        (
            loaded.fork_began[0].run,
            loaded.fork_began[0].round,
            loaded.fork_began[0].n
        ),
        (run, 1, 1)
    );
    assert_eq!(loaded, d.work);
    assert_eq!(count(&db.path, "forked"), 2);
    assert_eq!(count(&db.path, "fork_began"), 1);
}

// The head of the work each round of a line of tests began on reads back as written, with its run and its round, a round
// that began where the branch held no change of its own included; and the table is only added to, as the others are.
#[test]
fn the_heads_rounds_began_on_read_back_as_written_and_are_only_added_to() {
    let db = Db::new();
    let mut store = db.open();
    let number = first_work(&mut store);
    let mut d = Driver::new();
    d.wrote("request", Outsider::Person, None);
    let (run, _) = d.under_way();
    d.on(Event::BeganOn {
        run,
        round: 1,
        head: Some("0123abc".to_string()),
    });
    d.end(wanting());
    d.on(Event::BeganOn {
        run,
        round: 2,
        head: None,
    });
    store.save(number, &d.work).expect("the work is saved with its heads");
    let loaded = db.open().load(number).expect("the work loads");
    assert_eq!(loaded.began_on, d.work.began_on);
    let heads: Vec<(usize, Option<&str>)> = (loaded.began_on.iter()).map(|b| (b.round, b.head.as_deref())).collect();
    assert_eq!(heads, [(1, Some("0123abc")), (2, None)]);
    assert_eq!(loaded, d.work);
    assert_eq!(count(&db.path, "began_on"), 2);

    let kept = d.work;
    let changes: [Change; 1] = [|w| {
        let b = w.began_on.last_mut().expect("a head");
        b.head = Some("4567def".to_string());
        ("began_on", Entry::At(b.at))
    }];
    for change in changes {
        let mut given = kept.clone();
        let (table, entry) = change(&mut given);
        refused(&db, &mut store, number, &given, table, entry, Divergence::Changed);
    }
    let removals: [Change; 1] = [|w| ("began_on", Entry::At(w.began_on.pop().expect("a head").at))];
    for removal in removals {
        let mut given = kept.clone();
        let (table, entry) = removal(&mut given);
        refused(&db, &mut store, number, &given, table, entry, Divergence::Missing);
    }
    assert_eq!(store.load(number), Ok(kept));
}

// A table the store holds is only added to: the moves a work made onto the versions of its flow, what its time went to
// and the forks of its sessions are as refused where a save changes or lacks an entry as those of the records.
#[test]
fn a_work_changed_at_or_lacking_an_entry_of_its_moves_its_time_or_its_forks_is_refused() {
    let db = Db::new();
    let mut store = db.open();
    store.keep_flow(&kept("a", &[("flow.toml", "one")])).expect("a is kept");
    store.keep_flow(&kept("b", &[("flow.toml", "two")])).expect("b is kept");
    let number = first_work(&mut store);
    let mut d = Driver::new();
    d.work
        .onto(Time(START).into(), Some("a".to_string()), Reading::default());
    history(&mut d);
    let run = d.work.records.rounds[0].run;
    d.on(Event::ForkBegan {
        payer: None,
        reading: None,
        run,
        round: 1,
        n: 1,
    });
    d.on(Event::Forked {
        payer: None,
        run,
        round: 1,
        took: Took {
            usd_micros: 400_000,
            ..Took::NOTHING
        },
        on: None,
    });
    d.work
        .onto(Time(START + 60_000).into(), Some("b".to_string()), Reading::default());
    let stretch = Stretch {
        from: Time(START),
        until: Time(START + 1000),
        went: Went::Model,
    };
    let at = d.work.tick();
    d.work.kept_time.push(KeptTime {
        at,
        stretches: vec![stretch],
        turn: None,
        separated: false,
    });
    store.save(number, &d.work).expect("the work is saved");
    let kept = d.work;
    assert_eq!((kept.flows.len(), kept.kept_time.len(), kept.forked.len()), (2, 1, 1));
    assert_eq!(kept.fork_began.len(), 1);

    let changes: [Change; 4] = [
        |w| {
            let on = w.flows.last_mut().expect("a move");
            on.version = Some("a".to_string());
            ("on_flow", Entry::At(on.at))
        },
        |w| {
            let k = w.kept_time.last_mut().expect("a time kept");
            k.stretches.pop();
            ("kept_time", Entry::At(k.at))
        },
        |w| {
            let f = w.forked.last_mut().expect("a fork");
            f.took.usd_micros += 1;
            ("forked", Entry::At(f.at))
        },
        |w| {
            let f = w.fork_began.last_mut().expect("a fork that began");
            f.n += 1;
            ("fork_began", Entry::At(f.at))
        },
    ];
    for change in changes {
        let mut given = kept.clone();
        let (table, entry) = change(&mut given);
        refused(&db, &mut store, number, &given, table, entry, Divergence::Changed);
    }
    let removals: [Change; 4] = [
        |w| ("on_flow", Entry::At(w.flows.pop().expect("a move").at)),
        |w| ("kept_time", Entry::At(w.kept_time.pop().expect("a time kept").at)),
        |w| ("forked", Entry::At(w.forked.pop().expect("a fork").at)),
        |w| {
            (
                "fork_began",
                Entry::At(w.fork_began.pop().expect("a fork that began").at),
            )
        },
    ];
    for removal in removals {
        let mut given = kept.clone();
        let (table, entry) = removal(&mut given);
        refused(&db, &mut store, number, &given, table, entry, Divergence::Missing);
    }
    assert_eq!(store.load(number), Ok(kept));
}

/// A version of the judged flow whose outline says that the cell `write` has this block as its words, and that any
/// other block, named like the words of no cell or not, is its own: a block is a cell's words by what the outline says
/// of it and not by its name.
fn declaring_words(version: &str, block: &str) -> KeptFlow {
    KeptFlow {
        outline: format!(
            r#"{{"name": "judged", "cells": [{{"id": "write", "words": {{"block": "{block}", "writes": []}}}}, {{"id": "judge"}}]}}"#
        ),
        ..kept(version, &[("flow.toml", version)])
    }
}

/// The replies of the work in the block, each by the place of the run's finish: what a run wrote to it with something in
/// it after the first version written there from outside with something in it.
fn replies_in(work: &Work, block: &str) -> Vec<Seq> {
    let spoken = (work.records.written.iter())
        .filter(|written| written.block.as_str() == block && !written.empty)
        .map(|written| written.at)
        .min()
        .expect("the block was written from outside");
    (work.records.finished.iter())
        .filter(|finished| {
            (finished.writes.iter()).any(|write| write.block.as_str() == block && !write.empty) && finished.at > spoken
        })
        .map(|finished| finished.at)
        .collect()
}

/// The work as a file made before follows were kept holds it, with the follow the migration that keeps what the owner follows gives it for
/// the reply at this place that is the earliest the owner has not read: an entry at the first place after the work's
/// latest, just before that reply.
fn followed_for_a_reply(work: &Work, earliest: Seq) -> Work {
    let mut work = before_follows_were_kept(work.clone());
    let at = work.tick();
    work.records.push_follows(decide::Follow {
        at,
        followed: true,
        cause: decide::FollowCause::Upgraded,
        baseline: Some(Seq(earliest.0 - 1)),
    });
    work
}

// The migration that keeps what the owner follows follows a work that has a reply the owner had not read, from just before the earliest such
// reply; a work with none is not followed. A block is a cell's words by the outline of a version of the flow the work
// ran on, whatever its name, a work having the words of every version it ran on; a reply is what a run wrote there after
// the first version written from outside with something in it, so what a run wrote to a block nobody spoke to is no
// reply. A work that ran on no version that was kept has no outline and no reply.
#[test]
fn a_file_before_what_the_owner_read_was_kept_is_migrated_with_a_work_followed_for_the_replies_its_outlines_declare() {
    // Flow "a" declares a block no one speaks to in this history as the words of a cell; flow "b" declares the block the
    // history speaks to from outside, which a run then writes.
    let (flow, later) = (declaring_words("a", "text"), declaring_words("b", "verdict"));
    let mut ran_on_a = Driver::new();
    ran_on_a
        .work
        .onto(Time(START).into(), Some("a".to_string()), Reading::default());
    history(&mut ran_on_a);
    let mut ran_on_none = Driver::new();
    history(&mut ran_on_none);
    let mut ran_on_both = Driver::new();
    ran_on_both
        .work
        .onto(Time(START).into(), Some("a".to_string()), Reading::default());
    history(&mut ran_on_both);
    ran_on_both.work.onto(
        Time(START + 1_000_000).into(),
        Some("b".to_string()),
        Reading::default(),
    );
    let replies = replies_in(&ran_on_both.work, "verdict");
    assert!(
        !replies.is_empty(),
        "the history has no run that replied in the verdict"
    );
    assert!(
        (ran_on_a.work.records.finished.iter()).any(|f| f.writes.iter().any(|w| w.block.as_str() == "text")),
        "the history has no run that wrote the block flow a declares as words"
    );
    let (old, new) = super::opening::kept_in_flows(
        "202611261400",
        &[&ran_on_a.work, &ran_on_none.work, &ran_on_both.work],
        &[flow, later],
    );
    let store = old.open();
    assert_eq!(done(&old.path), all_migrations());
    assert_eq!(
        shape(&old.path),
        shape(&new.path),
        "the migrated file has other tables than a new one"
    );
    // The work that ran on flow a alone has no reply: no one spoke to the block it declares, and the verdict is no cell's
    // words by its outline. The work on no version that was kept has no outline.
    for (number, ran) in [(1, &ran_on_a.work), (2, &ran_on_none.work)] {
        let mut expected = before_follows_were_kept(ran.clone());
        before_jobs_said_how_long_they_queued(&mut expected);
        assert_eq!(store.load(WorkNumber(number)), Ok(expected));
    }
    // The work that went on with flow b has the words of both versions: the earliest reply in the verdict is where its
    // follow begins, and its place is the first after the latest entry the work has.
    let mut followed = followed_for_a_reply(&ran_on_both.work, replies[0]);
    before_jobs_said_how_long_they_queued(&mut followed);
    assert_eq!(store.load(WorkNumber(3)), Ok(followed));
    assert_eq!(count(&old.path, "follows"), 1);
    assert_eq!(count(&old.path, "clears"), 0);
}

// A reply the owner had read in a file made before follows were kept is no reply the owner has not read: the work is followed for the
// earliest it has not, and not at all where it has none.
#[test]
fn a_file_before_what_the_owner_follows_was_kept_is_migrated_with_a_work_followed_only_for_the_replies_the_owner_had_not_read()
 {
    let flow = declaring_words("b", "verdict");
    let mut unread = Driver::new();
    unread
        .work
        .onto(Time(START).into(), Some("b".to_string()), Reading::default());
    history(&mut unread);
    let read = unread.work.clone();
    let replies = replies_in(&unread.work, "verdict");
    assert!(
        !replies.is_empty(),
        "the history has no run that replied in the verdict"
    );
    // Saving the works left their texts to the rows of the file they were saved in, `_saved`, which stays while the
    // works are compared.
    let (old, _saved) = super::opening::kept_in_flows("202611281200", &[&unread.work, &read], &[flow]);
    // The owner had read every reply of the second work, as the page marked each version it showed.
    {
        let file = Connection::open(&old.path).expect("the database opens");
        for reply in &replies {
            file.execute(
                "INSERT INTO owner_read (work, at, block, version) VALUES (2, ?1, 'verdict', ?2)",
                [reply.0 + 1, reply.0],
            )
            .expect("the read is kept");
        }
    }
    let store = old.open();
    assert_eq!(
        store.load(WorkNumber(1)),
        Ok(followed_for_a_reply(&unread.work, replies[0]))
    );
    assert_eq!(store.load(WorkNumber(2)), Ok(before_follows_were_kept(read)));
    let tables: u64 = (Connection::open(&old.path).expect("the database opens"))
        .query_row(
            "SELECT count(*) FROM sqlite_master WHERE name LIKE 'owner_read%'",
            [],
            |row| row.get(0),
        )
        .expect("the tables are counted");
    assert_eq!(tables, 0, "the table of reads was left");
}

/// A version of the judged flow whose outline says that the cell `write` has this block as its words, and that the cell
/// writes an answer of its own as `An agent:` and a blank line before it: what the item window leaves out of the talk
/// is an answer of this form that says nothing.
fn declaring_words_answered_as_an_agent(version: &str, block: &str) -> KeptFlow {
    KeptFlow {
        outline: format!(
            r#"{{"name": "judged", "cells": [{{"id": "write", "words": {{"block": "{block}", "writes": [["reply", "An agent:\n\n{{reply}}"]]}}}}, {{"id": "judge"}}]}}"#
        ),
        ..kept(version, &[("flow.toml", version)])
    }
}

// Reference: the item window and the card's count of replies the owner had not read, as they stood in the code before the
// follows (crates/driver/src/unread.rs at 259bec390, `replies_of`): a cell's version is a reply to the owner only where
// the answer it holds says something, and the upgrade follows an item for a reply the owner had not read. So the
// migration follows no work whose only replies not read say nothing, and for one whose first replies say nothing, and
// who has read none else, it begins just before the earliest reply that says something. A reply the owner had read does
// not count either, however many replies stand after it: of two replies, the first read, the follow begins just before
// the second.
#[test]
fn a_file_before_what_the_owner_follows_was_kept_is_migrated_with_a_work_followed_for_the_earliest_reply_not_read_that_says_something()
 {
    let flow = declaring_words_answered_as_an_agent("b", "text");
    let made = || {
        let mut d = Driver::new();
        d.work
            .onto(Time(START).into(), Some("b".to_string()), Reading::default());
        history(&mut d);
        d.work
    };
    // The first work has read the first of its replies; the second has none that says something; the third has a first
    // reply that says nothing and a second that does.
    let (partly_read, silent, mut silent_first) = (made(), made(), made());
    // The latest outline has a different prefix and a suffix. Only the whitespace between them is the answer.
    let later = KeptFlow {
        outline: r#"{"name":"judged","cells":[{"id":"write","words":{"block":"text","writes":[["reply","Reply 「{reply}」"]]}}]}"#.to_string(),
        ..kept("c", &[("flow.toml", "c")])
    };
    silent_first.onto(
        Time(START + 1_000_000).into(),
        Some("c".to_string()),
        Reading::default(),
    );
    let (old, _) =
        super::opening::kept_in_flows("202611281200", &[&partly_read, &silent, &silent_first], &[flow, later]);
    let file = Connection::open(&old.path).expect("the database opens");
    let replies: Vec<i64> = {
        let mut query = file
            .prepare(
                "SELECT f.at FROM writes w JOIN finished f ON f.work = w.work AND f.run = w.run \
                 WHERE w.work = 1 AND w.block = 'text' AND w.empty = 0 ORDER BY f.at",
            )
            .expect("the replies are asked for");
        query
            .query_map([], |row| row.get(0))
            .expect("the replies are read")
            .collect::<Result<_, _>>()
            .expect("the replies are read")
    };
    assert!(
        replies.len() >= 2,
        "the history has fewer than two runs that wrote the text"
    );
    // Someone spoke to the block before any of its replies, in each work.
    for work in 1..=3 {
        file.execute(
            "INSERT INTO written (work, at, block, writer, matters, value, said_to, empty) \
             VALUES (?1, 0, 'text', 'Outside', 1, NULL, NULL, 0)",
            [work],
        )
        .expect("the owner's words are kept");
    }
    file.execute(
        "INSERT INTO owner_read (work, at, block, version) VALUES (1, ?1, 'text', ?2)",
        [replies[0] + 1, replies[0]],
    )
    .expect("the read is kept");
    for (work, said_nothing, content) in [
        (2, &replies[..], "An agent:\n\n"),
        (3, &replies[..1], "Reply 「\t\u{3000}」"),
    ] {
        for at in said_nothing {
            let changed = file
                .execute(
                    "UPDATE contents SET content = ?3 WHERE work = ?1 AND block = 'text' AND version = ?2",
                    rusqlite::params![work, *at, content],
                )
                .expect("the answer is made to say nothing");
            assert_eq!(changed, 1, "the work {work} has no content of the reply at {at}");
        }
    }
    drop(file);
    let _store = old.open();
    let file = Connection::open(&old.path).expect("the database opens");
    let mut query = file
        .prepare("SELECT work, followed, cause, baseline FROM follows ORDER BY work")
        .expect("the follows are asked for");
    let follows: Vec<(i64, bool, String, i64)> = query
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)))
        .expect("the follows are read")
        .collect::<Result<_, _>>()
        .expect("the follows are read");
    let begin = replies[1] - 1;
    assert_eq!(
        follows,
        [
            (1, true, "upgraded".to_string(), begin),
            (3, true, "upgraded".to_string(), begin)
        ],
        "work 2, whose replies not read all say nothing, is followed"
    );
}

// A version of a cell's words that has no content kept is no reply: the page, which draws a reply by what its answer
// says, had none to show, so the migration follows no work for it.
#[test]
fn a_file_before_what_the_owner_follows_was_kept_is_migrated_with_no_follow_for_replies_that_have_no_content_kept() {
    let flow = declaring_words("b", "verdict");
    let mut d = Driver::new();
    d.work
        .onto(Time(START).into(), Some("b".to_string()), Reading::default());
    history(&mut d);
    let replies = replies_in(&d.work, "verdict");
    assert!(
        !replies.is_empty(),
        "the history has no run that replied in the verdict"
    );
    let (old, _) = super::opening::kept_in_flows("202611281200", &[&d.work], &[flow]);
    {
        let file = Connection::open(&old.path).expect("the database opens");
        for reply in &replies {
            let removed = file
                .execute(
                    "DELETE FROM contents WHERE work = 1 AND block = 'verdict' AND version = ?1",
                    [reply.0],
                )
                .expect("the content is taken out");
            assert_eq!(removed, 1, "the reply at {} had no content kept", reply.0);
        }
    }
    let _store = old.open();
    assert_eq!(count(&old.path, "follows"), 0);
}
