//! What the store keeps of the engine as a whole: the owner's pause of everything, set and lifted, the latest saying
//! whether it holds, whether the sessions of works that wait are kept warm, which the owner switches, and the accounts
//! the agents may run under, each added, removed and taken, and the stops of the engine with the starts after them; each
//! kept across an opening, and a file made before the store kept one opening as if it had never been set.

use store::{
    AccountAct, AccountRecord, AccountTaker, EverythingPaused, Fault, PauseOfEverything, SCHEMA_VERSION, SlotsRecord,
    StopAct, StopRecord, Switch,
};

use super::opening::{SCHEMA_1, columns, versions};
use super::*;

#[test]
fn the_pause_of_everything_is_kept_set_and_lifted_with_who_set_it_and_holds_across_an_opening() {
    let db = Db::new();
    let mut store = db.open();
    let paused = |at: u64, by: Pauser| {
        Ok(Some(EverythingPaused {
            since: Time(START + at),
            by,
            let_through: Vec::new(),
        }))
    };
    assert_eq!(store.everything_paused(), Ok(None));
    store
        .pause_everything(true, Pauser::Owner, Time(START))
        .expect("it is kept");
    assert_eq!(store.everything_paused(), paused(0, Pauser::Owner));
    store
        .pause_everything(false, Pauser::Owner, Time(START + 1000))
        .expect("it is kept");
    assert_eq!(store.everything_paused(), Ok(None));
    store
        .pause_everything(true, Pauser::Engine, Time(START + 2000))
        .expect("it is kept");
    assert_eq!(store.everything_paused(), paused(2000, Pauser::Engine));
    drop(store);
    assert_eq!(db.open().everything_paused(), paused(2000, Pauser::Engine));
}

// A work let through the pause of everything is kept under the row of that pause, with when, and given back with the
// pause across an opening, in the order they were let through; a pause set again or lifted holds none, though the rows of
// the earlier pause stay with it. Letting through is refused, and nothing kept, where no pause holds, where the store
// has no such work, and for a work let through that pause already. Fails where a row is read under another pause than
// its own, where a pause set again keeps the works let through before it, or where a refusal keeps a row. Milliseconds.
#[test]
fn a_work_let_through_the_pause_of_everything_is_kept_under_that_pause_and_a_pause_set_again_or_lifted_holds_none() {
    let db = Db::new();
    let mut store = db.open();
    let a = first_work(&mut store);
    let (_, b) = store
        .add(&first("another", "2", &[]), "judged", Time(START), &Work::default())
        .expect("the item is added");
    assert_eq!(
        store.let_work_through(a, Time(START)),
        Err(Fault::NoPauseOfEverything),
        "no pause holds in a new store"
    );
    store
        .pause_everything(true, Pauser::Owner, Time(START + 1000))
        .expect("it is kept");
    store.let_work_through(b, Time(START + 2000)).expect("it is kept");
    store.let_work_through(a, Time(START + 3000)).expect("it is kept");
    let held = |let_through: &[(WorkNumber, u64)]| {
        Ok(Some(EverythingPaused {
            since: Time(START + 1000),
            by: Pauser::Owner,
            let_through: let_through.iter().map(|(work, at)| (*work, Time(START + at))).collect(),
        }))
    };
    let both = [(b, 2000), (a, 3000)];
    assert_eq!(store.everything_paused(), held(&both));
    assert_eq!(
        store.let_work_through(b, Time(START + 4000)),
        Err(Fault::LetThroughAlready(b))
    );
    assert_eq!(
        store.let_work_through(WorkNumber(99), Time(START + 4000)),
        Err(Fault::NoSuchWork(WorkNumber(99)))
    );
    assert_eq!(store.everything_paused(), held(&both), "a refusal kept nothing");
    drop(store);
    let mut store = db.open();
    assert_eq!(
        store.everything_paused(),
        held(&both),
        "the works let through hold across an opening"
    );
    let pause = |paused: bool, at: u64, let_through: &[(WorkNumber, u64)]| PauseOfEverything {
        paused,
        by: Pauser::Owner,
        at: Time(START + at),
        let_through: let_through.iter().map(|(work, at)| (*work, Time(START + at))).collect(),
    };
    // The pause set again holds none, whoever was let through the one before; that one keeps them in its own row.
    store
        .pause_everything(true, Pauser::Owner, Time(START + 5000))
        .expect("it is kept");
    assert_eq!(
        store.everything_paused(),
        Ok(Some(EverythingPaused {
            since: Time(START + 5000),
            by: Pauser::Owner,
            let_through: Vec::new(),
        }))
    );
    store.let_work_through(a, Time(START + 6000)).expect("it is kept");
    assert_eq!(
        store.everything_pauses(),
        Ok(vec![pause(true, 1000, &both), pause(true, 5000, &[(a, 6000)])])
    );
    // The pause lifted holds none, and none can be let through it; a pause set after it holds none.
    store
        .pause_everything(false, Pauser::Owner, Time(START + 7000))
        .expect("it is kept");
    assert_eq!(store.everything_paused(), Ok(None));
    assert_eq!(
        store.let_work_through(b, Time(START + 8000)),
        Err(Fault::NoPauseOfEverything)
    );
    store
        .pause_everything(true, Pauser::Engine, Time(START + 9000))
        .expect("it is kept");
    assert_eq!(
        store.everything_paused(),
        Ok(Some(EverythingPaused {
            since: Time(START + 9000),
            by: Pauser::Engine,
            let_through: Vec::new(),
        }))
    );
    assert_eq!(
        store.everything_pauses().expect("the pauses are read")[..3],
        [
            pause(true, 1000, &both),
            pause(true, 5000, &[(a, 6000)]),
            pause(false, 7000, &[])
        ]
    );
}

// A stop asked for, at once or once what is under way has ended, and the start after it are given back in the order
// they were kept, with when, across an opening. Well under a second alone; no other test reads the stops back.
#[test]
fn every_stop_and_the_start_after_it_is_given_back_in_order_across_an_opening() {
    let db = Db::new();
    let mut store = db.open();
    assert_eq!(store.stops(), Ok(Vec::new()), "none in a new store");
    let kept = [StopAct::Asked, StopAct::Now, StopAct::Over].map(|what| StopRecord {
        what,
        at: Time(START + what as u64),
    });
    for record in &kept {
        store.keep_stop(record).expect("it is kept");
    }
    assert_eq!(store.stops(), Ok(kept.to_vec()));
    drop(store);
    assert_eq!(db.open().stops(), Ok(kept.to_vec()));
}

// Each number the slots were set to is given back in the order it was kept, with when, across an opening, and a store
// that never kept one gives none: the engine tells from that that nothing is recorded of the slots before.
#[test]
fn every_number_the_slots_were_set_to_is_given_back_in_order_with_when_across_an_opening() {
    let db = Db::new();
    let mut store = db.open();
    assert_eq!(store.slots_set(), Ok(Vec::new()), "none in a new store");
    let kept = [(16, 0), (8, 1000), (16, 5000)].map(|(slots, at)| SlotsRecord {
        slots,
        at: Time(START + at),
    });
    for record in &kept {
        store.keep_slots(record).expect("it is kept");
    }
    assert_eq!(store.slots_set(), Ok(kept.to_vec()));
    drop(store);
    assert_eq!(db.open().slots_set(), Ok(kept.to_vec()));
}

#[test]
fn every_setting_and_lifting_of_the_pause_of_everything_is_given_back_in_order_with_who_and_when_across_an_opening() {
    let db = Db::new();
    let mut store = db.open();
    assert_eq!(store.everything_pauses(), Ok(Vec::new()));
    let kept = [
        (true, Pauser::Owner, 0),
        (false, Pauser::Owner, 1000),
        (true, Pauser::Engine, 2000),
        (false, Pauser::Owner, 3000),
    ];
    for (paused, by, at) in kept {
        store
            .pause_everything(paused, by, Time(START + at))
            .expect("it is kept");
    }
    let expected: Vec<PauseOfEverything> = (kept.iter())
        .map(|(paused, by, at)| PauseOfEverything {
            paused: *paused,
            by: *by,
            at: Time(START + at),
            let_through: Vec::new(),
        })
        .collect();
    assert_eq!(store.everything_pauses(), Ok(expected.clone()));
    drop(store);
    assert_eq!(db.open().everything_pauses(), Ok(expected));
}

#[test]
fn whether_the_sessions_of_works_that_wait_are_kept_warm_is_switched_and_holds_across_an_opening() {
    let db = Db::new();
    let mut store = db.open();
    assert_eq!(store.keeping_warm(), Ok(true), "kept warm until it is switched off");
    store.keep_warm(false, Time(START)).expect("it is kept");
    assert_eq!(store.keeping_warm(), Ok(false));
    store.keep_warm(true, Time(START + 1000)).expect("it is kept");
    assert_eq!(store.keeping_warm(), Ok(true));
    store.keep_warm(false, Time(START + 2000)).expect("it is kept");
    drop(store);
    assert_eq!(db.open().keeping_warm(), Ok(false), "the latest switch holds");
}

#[test]
fn a_file_made_before_the_switch_of_keeping_sessions_warm_was_kept_opens_keeping_them_warm() {
    let db = Db::new();
    {
        let file = Connection::open(&db.path).expect("the database opens");
        file.execute_batch(SCHEMA_1).expect("the first schema is made");
        file.execute("INSERT INTO schema_version (version) VALUES (1)", [])
            .expect("its version is written");
    }
    let store = db.open();
    assert_eq!(store.keeping_warm(), Ok(true));
    assert_eq!(versions(&db.path), [SCHEMA_VERSION]);
}

#[test]
fn a_pause_of_everything_kept_before_it_said_who_set_it_is_read_as_the_owners() {
    // A file of the version before, holding a pause and its lifting and a pause again, each kept with no pauser.
    let db = Db::new();
    {
        let file = Connection::open(&db.path).expect("the database opens");
        file.execute_batch(SCHEMA_1).expect("the first schema is made");
        file.execute("INSERT INTO schema_version (version) VALUES (1)", [])
            .expect("its version is written");
        // The migration that says who paused everything brings a file to version 7.
        store::migrate(&file, 1, 7).expect("the migrations run");
        for (paused, at) in [(1, 0), (0, 1000), (1, 2000)] {
            file.execute(
                "INSERT INTO everything_paused (paused, time) VALUES (?1, ?2)",
                rusqlite::params![paused, START + at],
            )
            .expect("a pause is kept");
        }
    }
    let store = db.open();
    assert_eq!(
        store.everything_paused(),
        Ok(Some(EverythingPaused {
            since: Time(START + 2000),
            by: Pauser::Owner,
            let_through: Vec::new(),
        }))
    );
    assert_eq!(versions(&db.path), [SCHEMA_VERSION]);
}

#[test]
fn a_file_made_before_the_pause_of_everything_was_kept_opens_with_none() {
    // A file of the first version of the schema, which every migration since brings to this one, whatever their
    // order: what a file holds of its works through them is held by the tests of opening.
    let db = Db::new();
    {
        let file = Connection::open(&db.path).expect("the database opens");
        file.execute_batch(SCHEMA_1).expect("the first schema is made");
        file.execute("INSERT INTO schema_version (version) VALUES (1)", [])
            .expect("its version is written");
    }
    let store = db.open();
    assert_eq!(store.everything_paused(), Ok(None));
    assert_eq!(versions(&db.path), [SCHEMA_VERSION]);
    let new = Db::new();
    new.open();
    assert_eq!(
        columns(&db.path),
        columns(&new.path),
        "the migrated file has other tables than a new one"
    );
}

#[test]
fn whether_the_engine_may_move_to_another_account_at_a_limit_is_off_until_switched_and_holds_across_an_opening() {
    let db = Db::new();
    let mut store = db.open();
    assert_eq!(store.moving_on(), Ok(false), "off until it is switched on");
    store.set_moving_on(true, Time(START)).expect("it is kept");
    assert_eq!(store.moving_on(), Ok(true));
    store.set_moving_on(false, Time(START + 1000)).expect("it is kept");
    assert_eq!(store.moving_on(), Ok(false));
    store.set_moving_on(true, Time(START + 2000)).expect("it is kept");
    drop(store);
    assert_eq!(db.open().moving_on(), Ok(true), "the latest switch holds");
}

#[test]
fn an_account_the_engine_took_keeps_who_took_it_and_the_reset_of_the_limit_it_left_across_an_opening() {
    let db = Db::new();
    let mut store = db.open();
    let record = |name: &str, what: AccountAct, taker: AccountTaker, left_resets: Option<u64>, at: u64| AccountRecord {
        name: name.to_string(),
        what,
        at: Time(START + at),
        taker,
        left_resets: left_resets.map(|t| Time(START + t)),
    };
    let kept = [
        record("work", AccountAct::Added, AccountTaker::Owner, None, 0),
        record("home", AccountAct::Added, AccountTaker::Owner, None, 1000),
        record("work", AccountAct::Taken, AccountTaker::Owner, None, 2000),
        record("home", AccountAct::Taken, AccountTaker::Engine, Some(900_000), 3000),
        record("work", AccountAct::Taken, AccountTaker::Engine, None, 4000),
    ];
    for record in &kept {
        store.keep_account(record).expect("it is kept");
    }
    assert_eq!(store.accounts(), Ok(kept.to_vec()));
    drop(store);
    assert_eq!(db.open().accounts(), Ok(kept.to_vec()));
}

#[test]
fn every_account_added_removed_and_taken_is_given_back_in_order_with_its_name_and_when_across_an_opening() {
    let db = Db::new();
    let mut store = db.open();
    assert_eq!(store.accounts(), Ok(Vec::new()), "no account until one is added");
    let record = |name: &str, what: AccountAct, at: u64| AccountRecord {
        name: name.to_string(),
        what,
        at: Time(START + at),
        taker: AccountTaker::Owner,
        left_resets: None,
    };
    let kept = [
        record("work", AccountAct::Added, 0),
        record("home", AccountAct::Added, 1000),
        record("work", AccountAct::Taken, 2000),
        record("home", AccountAct::Taken, 3000),
        record("work", AccountAct::Removed, 4000),
        record("work", AccountAct::Added, 5000),
    ];
    for record in &kept {
        store.keep_account(record).expect("it is kept");
    }
    assert_eq!(store.accounts(), Ok(kept.to_vec()));
    drop(store);
    assert_eq!(db.open().accounts(), Ok(kept.to_vec()));
}

/// The tables a file holds, by their names.
fn table_names(path: &Path) -> BTreeSet<String> {
    columns(path).into_keys().collect()
}

#[test]
fn the_three_switches_are_one_table_and_a_new_file_has_none_of_the_tables_that_kept_them() {
    let db = Db::new();
    db.open();
    let tables = table_names(&db.path);
    assert!(tables.contains("switches"), "{tables:?}");
    for old in ["keep_warm", "moving_on", "everything_paused"] {
        assert!(!tables.contains(old), "a new file has the table {old}");
    }
}

#[test]
fn a_file_of_version_45_keeps_the_rows_of_its_three_switch_tables_in_one_table_in_the_order_of_their_time() {
    let db = Db::new();
    {
        let file = Connection::open(&db.path).expect("the database opens");
        file.execute_batch(SCHEMA_1).expect("the first schema is made");
        file.execute("INSERT INTO schema_version (version) VALUES (1)", [])
            .expect("its version is written");
        store::migrate(&file, 1, 45).expect("the migrations run");
        assert_eq!(versions(&db.path), [45]);
        // Each table is written in its own order, the times of the three interleaved, and two rows of two tables at one
        // time, which are carried in the order the switches are named in.
        for (warm, at) in [(0, 1000), (1, 4000), (0, 6000)] {
            file.execute(
                "INSERT INTO keep_warm (warm, time) VALUES (?1, ?2)",
                rusqlite::params![warm, START + at],
            )
            .expect("a row is kept");
        }
        for (moving, at) in [(1, 2000), (0, 6000)] {
            file.execute(
                "INSERT INTO moving_on (moving, time) VALUES (?1, ?2)",
                rusqlite::params![moving, START + at],
            )
            .expect("a row is kept");
        }
        for (paused, pauser, at) in [(1, "Owner", 500), (0, "Owner", 3000), (1, "Engine", 5000)] {
            file.execute(
                "INSERT INTO everything_paused (paused, pauser, time) VALUES (?1, ?2, ?3)",
                rusqlite::params![paused, pauser, START + at],
            )
            .expect("a row is kept");
        }
    }
    let new = Db::new();
    new.open();
    let store = db.open();
    assert_eq!(versions(&db.path), [SCHEMA_VERSION]);
    let file = Connection::open(&db.path).expect("the database opens");
    let mut query = file
        .prepare("SELECT n, switch, is_on, by, time FROM switches ORDER BY n")
        .expect("the switches are read");
    let rows: Vec<(u64, String, bool, String, u64)> = (query.query_map([], |row| {
        Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?, row.get(4)?))
    }))
    .expect("the switches are read")
    .collect::<Result<_, _>>()
    .expect("the switches are read");
    let row =
        |n: u64, switch: &str, on: bool, by: &str, at: u64| (n, switch.to_string(), on, by.to_string(), START + at);
    assert_eq!(
        rows,
        [
            row(1, "everything_paused", true, "Owner", 500),
            row(2, "keep_warm", false, "Owner", 1000),
            row(3, "moving_on", true, "Owner", 2000),
            row(4, "everything_paused", false, "Owner", 3000),
            row(5, "keep_warm", true, "Owner", 4000),
            row(6, "everything_paused", true, "Engine", 5000),
            row(7, "keep_warm", false, "Owner", 6000),
            row(8, "moving_on", false, "Owner", 6000),
        ]
    );
    // What each switch stood at is what its latest row said before.
    assert_eq!(store.keeping_warm(), Ok(false));
    assert_eq!(store.moving_on(), Ok(false));
    assert_eq!(
        store.everything_paused(),
        Ok(Some(EverythingPaused {
            since: Time(START + 5000),
            by: Pauser::Engine,
            let_through: Vec::new(),
        }))
    );
    let pause = |paused: bool, by: Pauser, at: u64| PauseOfEverything {
        paused,
        by,
        at: Time(START + at),
        let_through: Vec::new(),
    };
    assert_eq!(
        store.everything_pauses(),
        Ok(vec![
            pause(true, Pauser::Owner, 500),
            pause(false, Pauser::Owner, 3000),
            pause(true, Pauser::Engine, 5000),
        ])
    );
    let tables = table_names(&db.path);
    for old in ["keep_warm", "moving_on", "everything_paused"] {
        assert!(!tables.contains(old), "the migrated file still has the table {old}");
    }
    assert_eq!(
        columns(&db.path),
        columns(&new.path),
        "the migrated file has other tables than a new one"
    );
}

#[test]
fn the_table_of_the_switches_refuses_a_name_a_person_and_a_state_it_has_not_each_for_its_own_check() {
    let db = Db::new();
    db.open();
    let file = Connection::open(&db.path).expect("the database opens");
    let keep = |switch: &str, on: i64, by: &str| {
        file.execute(
            "INSERT INTO switches (switch, is_on, by, time) VALUES (?1, ?2, ?3, ?4)",
            rusqlite::params![switch, on, by, START],
        )
    };
    for (refused, check) in [
        (keep("keep_cool", 1, "Owner"), "switch IN"),
        (keep("keep_warm", 2, "Owner"), "is_on IN"),
        (keep("keep_warm", 1, "Architect"), "by IN"),
    ] {
        let message = refused.expect_err("the row is refused").to_string();
        assert!(
            message.contains("CHECK constraint failed") && message.contains(check),
            "{message}"
        );
    }
    // The name of every switch the code has is one the table takes, so that one added to the code without the table's
    // check being widened fails here.
    for switch in Switch::ALL {
        assert_eq!(keep(switch.name(), 1, "Owner"), Ok(1), "{switch:?} is refused");
    }
    assert_eq!(
        Switch::ALL.map(Switch::name).iter().collect::<BTreeSet<_>>().len(),
        Switch::ALL.len(),
        "two switches have one name"
    );
}

#[test]
fn a_file_of_version_46_opens_at_the_next_version_with_its_switches_as_they_were_and_no_work_let_through() {
    let db = Db::new();
    {
        let file = Connection::open(&db.path).expect("the database opens");
        file.execute_batch(SCHEMA_1).expect("the first schema is made");
        file.execute("INSERT INTO schema_version (version) VALUES (1)", [])
            .expect("its version is written");
        store::migrate(&file, 1, 46).expect("the migrations run");
        assert_eq!(versions(&db.path), [46]);
        for (switch, is_on, by, at) in [
            ("keep_warm", 0, "Owner", 1000),
            ("everything_paused", 1, "Owner", 2000),
            ("moving_on", 1, "Owner", 3000),
            ("everything_paused", 0, "Owner", 4000),
            ("everything_paused", 1, "Engine", 5000),
        ] {
            file.execute(
                "INSERT INTO switches (switch, is_on, by, time) VALUES (?1, ?2, ?3, ?4)",
                rusqlite::params![switch, is_on, by, START + at],
            )
            .expect("a row is kept");
        }
    }
    let new = Db::new();
    new.open();
    let mut store = db.open();
    assert_eq!(versions(&db.path), [SCHEMA_VERSION]);
    let file = Connection::open(&db.path).expect("the database opens");
    let mut query = file
        .prepare("SELECT n, switch, is_on, by, time FROM switches ORDER BY n")
        .expect("the switches are read");
    let rows: Vec<(u64, String, bool, String, u64)> = (query.query_map([], |row| {
        Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?, row.get(4)?))
    }))
    .expect("the switches are read")
    .collect::<Result<_, _>>()
    .expect("the switches are read");
    let row =
        |n: u64, switch: &str, on: bool, by: &str, at: u64| (n, switch.to_string(), on, by.to_string(), START + at);
    assert_eq!(
        rows,
        [
            row(1, "keep_warm", false, "Owner", 1000),
            row(2, "everything_paused", true, "Owner", 2000),
            row(3, "moving_on", true, "Owner", 3000),
            row(4, "everything_paused", false, "Owner", 4000),
            row(5, "everything_paused", true, "Engine", 5000),
        ]
    );
    let work = first_work(&mut store);
    assert_eq!(
        store.everything_paused(),
        Ok(Some(EverythingPaused {
            since: Time(START + 5000),
            by: Pauser::Engine,
            let_through: Vec::new(),
        })),
        "no work is let through a pause of a file made before"
    );
    // A work can be let through the pause the file held, which the new table keeps under that row.
    store.let_work_through(work, Time(START + 6000)).expect("it is kept");
    let held = store.everything_paused().expect("the pause is read").expect("it holds");
    assert_eq!(held.let_through, [(work, Time(START + 6000))]);
    assert_eq!(
        columns(&db.path),
        columns(&new.path),
        "the migrated file has other tables than a new one"
    );
    let later = rows_of(&db.path, "let_through");
    assert_eq!(
        later,
        [format!("5|{}|{}", work.0, START + 6000)],
        "the row is under the number of the pause"
    );
}

/// The rows of a table as text, each column separated by a bar, in the order of the file.
fn rows_of(path: &Path, table: &str) -> Vec<String> {
    let file = Connection::open(path).expect("the database opens");
    let mut query = file
        .prepare(&format!("SELECT * FROM {table} ORDER BY rowid"))
        .expect("the table is read");
    let columns = query.column_count();
    let rows = (query.query_map([], |row| {
        (0..columns)
            .map(|i| row.get::<_, i64>(i).map(|value| value.to_string()))
            .collect::<Result<Vec<_>, _>>()
            .map(|values| values.join("|"))
    }))
    .expect("the table is read");
    rows.collect::<Result<_, _>>().expect("the table is read")
}
