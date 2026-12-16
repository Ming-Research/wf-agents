//! What the store keeps of the engine as a whole: the batches of pauses, and the pause of everything the installation
//! kept before them, now retired and turned off once; whether the sessions of works that wait are kept warm, which the
//! owner switches, and the accounts the agents may run under, each added, removed and taken, and the stops of the
//! engine with the starts after them; each kept across an opening, and a file made before the store kept one opening as
//! if it had never been set.

use store::{
    AccountAct, AccountKind, AccountRecord, AccountTaker, Fault, ItemNumber, OnRestart, PauseBatch, RetiredPause,
    SlotsRecord, StopAct, StopRecord, Switch, WorkHead, migration_names,
};

use super::opening::{SCHEMA_1, all_migrations, done, done_before, migrate_before, shape};
use super::*;

#[test]
fn each_batch_of_pauses_is_numbered_from_one_with_its_time_and_given_back_in_order_across_an_opening() {
    let db = Db::new();
    let mut store = db.open();
    assert_eq!(store.pause_batches(), Ok(Vec::new()), "none in a new store");
    assert_eq!(store.keep_pause_batch(Time(START)), Ok(1));
    assert_eq!(store.keep_pause_batch(Time(START + 1000)), Ok(2));
    let expected = vec![
        PauseBatch {
            n: 1,
            time: Time(START),
        },
        PauseBatch {
            n: 2,
            time: Time(START + 1000),
        },
    ];
    assert_eq!(store.pause_batches(), Ok(expected.clone()));
    drop(store);
    let mut store = db.open();
    assert_eq!(store.pause_batches(), Ok(expected.clone()));
    assert_eq!(
        store.keep_pause_batch(Time(START + 2000)),
        Ok(3),
        "the numbers go on from the last"
    );
}

// A stop asked for, at once or once what is under way has ended, and the start after it are given back in the order
// they were kept, with when, across an opening. Well under a second alone; no other test reads the stops back.
#[test]
fn every_stop_and_the_start_after_it_is_given_back_in_order_across_an_opening() {
    let db = Db::new();
    let mut store = db.open();
    assert_eq!(store.stops(), Ok(Vec::new()), "none in a new store");
    let kept = [
        (StopAct::Asked, OnRestart::Held),
        (StopAct::Now, OnRestart::GoOn),
        (StopAct::Over, OnRestart::Held),
    ]
    .map(|(what, works)| StopRecord {
        what,
        at: Time(START + what as u64),
        works,
    });
    for record in &kept {
        store.keep_stop(record).expect("it is kept");
    }
    assert_eq!(store.stops(), Ok(kept.to_vec()));
    drop(store);
    assert_eq!(db.open().stops(), Ok(kept.to_vec()));
}

// Each number the slots of a project were set to is given back in the order it was kept, with its project and when,
// across an opening, and a store that never kept one gives none: the engine tells from that that nothing is recorded of
// the slots before.
#[test]
fn every_number_the_slots_were_set_to_is_given_back_in_order_with_when_across_an_opening() {
    let db = Db::new();
    let mut store = db.open();
    assert_eq!(store.slots_set(), Ok(Vec::new()), "none in a new store");
    let kept = [("wf", 16, 0), ("firn", 8, 1000), ("wf", 4, 5000)].map(|(project, slots, at)| SlotsRecord {
        project: Some(project.to_string()),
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

// Reference: the migration's own words (db/migrations/202612061200-keep-the-slots-of-each-project.sql): a row of the
// slots kept while every project shared one number is brought here naming no project, with the number it said, and a row
// kept after it names its project. Fails where the old row is lost, is given a project, or reads as another number.
#[test]
fn a_row_of_the_slots_every_project_shared_is_read_with_no_project_and_one_kept_after_it_with_its_own() {
    let db = Db::new();
    {
        let file = Connection::open(&db.path).expect("the database opens");
        file.execute_batch(SCHEMA_1).expect("the first schema is made");
        file.execute("INSERT INTO schema_version (version) VALUES (1)", [])
            .expect("its version is written");
        // The file as it was before the migration that keeps the project of each row of the slots.
        migrate_before(&file, "202612061200");
        assert_eq!(done(&db.path), done_before("202612061200"));
        file.execute(
            "INSERT INTO slots_set (slots, time) VALUES (?1, ?2)",
            rusqlite::params![4, START],
        )
        .expect("the slots are kept as the version kept them");
    }
    let mut store = db.open();
    assert_eq!(done(&db.path), all_migrations());
    let shared = SlotsRecord {
        project: None,
        slots: 4,
        at: Time(START),
    };
    assert_eq!(store.slots_set(), Ok(vec![shared.clone()]));
    let own = SlotsRecord {
        project: Some("wf".to_string()),
        slots: 2,
        at: Time(START + 1000),
    };
    store.keep_slots(&own).expect("it is kept");
    assert_eq!(store.slots_set(), Ok(vec![shared, own]));
}

// A pause written in a batch is read back naming it, and one of a work alone, and a letting on, name none.
#[test]
fn a_pause_written_in_a_batch_is_read_back_with_its_batch_and_one_by_hand_with_none() {
    let db = Db::new();
    let mut store = db.open();
    let work = first_work(&mut store);
    let batch = store.keep_pause_batch(Time(START)).expect("the batch is kept");
    let mut d = Driver::new();
    let paused = |why: Option<&str>, batch: Option<u64>| Event::Paused {
        by: Pauser::Person,
        why: why.map(str::to_string),
        waits_for: Vec::new(),
        batch,
        waits_on_owner: false,
    };
    d.on(paused(None, None));
    d.on(Event::Resumed);
    d.on(paused(Some("together"), Some(batch)));
    store.save(work, &d.work).expect("the work is saved");
    let loaded = db.open().load(work).expect("the work loads");
    let batches: Vec<(bool, Option<u64>)> = (loaded.records.pauses.iter())
        .map(|pause| (pause.paused, pause.batch))
        .collect();
    assert_eq!(batches, [(true, None), (false, None), (true, Some(batch))]);
    assert_eq!(loaded, d.work);
}

// The pause of everything an installation kept before the batches is read from the rows of the switch it was kept in,
// every setting and lifting in order with who and when; the store turns it off once, by the engine, and keeps no other.
#[test]
fn the_retired_pause_of_everything_is_given_back_in_order_with_who_and_when_and_is_turned_off_by_the_engine() {
    let db = Db::new();
    let mut store = db.open();
    assert_eq!(store.retired_pauses(), Ok(Vec::new()), "none in a new store");
    let kept = [(true, "Owner", 0), (false, "Owner", 1000), (true, "Engine", 2000)];
    {
        let file = Connection::open(&db.path).expect("the database opens");
        for (paused, by, at) in kept {
            file.execute(
                "INSERT INTO switches (switch, is_on, by, time) VALUES ('everything_paused', ?1, ?2, ?3)",
                rusqlite::params![paused, by, START + at],
            )
            .expect("a row of the retired pause is kept");
        }
    }
    let pause = |paused: bool, by: Pauser, at: u64| RetiredPause {
        paused,
        by,
        at: Time(START + at),
    };
    let standing = vec![
        pause(true, Pauser::Person, 0),
        pause(false, Pauser::Person, 1000),
        pause(true, Pauser::Engine, 2000),
    ];
    assert_eq!(store.retired_pauses(), Ok(standing.clone()));
    store.end_retired_pause(Time(START + 3000)).expect("it is turned off");
    let mut turned_off = standing;
    turned_off.push(pause(false, Pauser::Engine, 3000));
    assert_eq!(store.retired_pauses(), Ok(turned_off.clone()));
    drop(store);
    assert_eq!(db.open().retired_pauses(), Ok(turned_off));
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
    assert_eq!(done(&db.path), all_migrations());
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
        // The file as it was before the migration that says who paused everything.
        migrate_before(&file, "202611112000");
        for (paused, at) in [(1, 0), (0, 1000), (1, 2000)] {
            file.execute(
                "INSERT INTO everything_paused (paused, time) VALUES (?1, ?2)",
                rusqlite::params![paused, START + at],
            )
            .expect("a pause is kept");
        }
    }
    let store = db.open();
    let pause = |paused: bool, at: u64| RetiredPause {
        paused,
        by: Pauser::Person,
        at: Time(START + at),
    };
    assert_eq!(
        store.retired_pauses(),
        Ok(vec![pause(true, 0), pause(false, 1000), pause(true, 2000)])
    );
    assert_eq!(done(&db.path), all_migrations());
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
    assert_eq!(store.retired_pauses(), Ok(Vec::new()));
    assert_eq!(store.pause_batches(), Ok(Vec::new()));
    assert_eq!(done(&db.path), all_migrations());
    let new = Db::new();
    new.open();
    assert_eq!(
        shape(&db.path),
        shape(&new.path),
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
fn whether_the_architects_answer_for_the_owner_is_off_until_switched_and_holds_across_an_opening() {
    let db = Db::new();
    let mut store = db.open();
    assert_eq!(store.architect_answers(), Ok(false), "off until it is switched on");
    store.set_architect_answers(true, Time(START)).expect("it is kept");
    assert_eq!(store.architect_answers(), Ok(true));
    store
        .set_architect_answers(false, Time(START + 1000))
        .expect("it is kept");
    assert_eq!(store.architect_answers(), Ok(false));
    store
        .set_architect_answers(true, Time(START + 2000))
        .expect("it is kept");
    assert_eq!(store.moving_on(), Ok(false), "another switch is not turned with it");
    drop(store);
    assert_eq!(db.open().architect_answers(), Ok(true), "the latest switch holds");
}

#[test]
fn an_account_the_engine_took_keeps_who_took_it_and_the_reset_of_the_limit_it_left_across_an_opening() {
    let db = Db::new();
    let mut store = db.open();
    let record = |name: &str, what: AccountAct, taker: AccountTaker, left_resets: Option<u64>, at: u64| AccountRecord {
        name: name.to_string(),
        what,
        kind: (what == AccountAct::Added).then_some(AccountKind::Token),
        program: (what == AccountAct::Added).then(|| "claude".to_string()),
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
        kind: (what == AccountAct::Added).then_some(AccountKind::Token),
        program: (what == AccountAct::Added).then(|| "claude".to_string()),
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

// An account added keeps what its credential is, a token or a login directory, and one that is not added keeps none:
// the table refuses a row that adds an account with no kind, and a row that does anything else with one.
#[test]
fn an_account_added_keeps_what_its_credential_is_and_the_table_refuses_a_kind_on_any_other_row() {
    let db = Db::new();
    let mut store = db.open();
    let record = |name: &str, what: AccountAct, kind: Option<AccountKind>, at: u64| AccountRecord {
        name: name.to_string(),
        what,
        kind,
        program: (what == AccountAct::Added).then(|| "claude".to_string()),
        at: Time(START + at),
        taker: AccountTaker::Owner,
        left_resets: None,
    };
    let kept = [
        record("key", AccountAct::Added, Some(AccountKind::Token), 0),
        record("plan", AccountAct::Added, Some(AccountKind::Login), 1000),
        record("plan", AccountAct::Taken, None, 2000),
        record("plan", AccountAct::Removed, None, 3000),
    ];
    for record in &kept {
        store.keep_account(record).expect("it is kept");
    }
    assert_eq!(store.accounts(), Ok(kept.to_vec()));
    drop(store);
    assert_eq!(db.open().accounts(), Ok(kept.to_vec()));
    let mut store = db.open();
    for refused in [
        record("more", AccountAct::Added, None, 4000),
        record("plan", AccountAct::Removed, Some(AccountKind::Login), 4000),
        record("plan", AccountAct::Taken, Some(AccountKind::Token), 4000),
    ] {
        assert!(store.keep_account(&refused).is_err(), "{refused:?} is kept");
    }
    assert_eq!(store.accounts(), Ok(kept.to_vec()), "a refused row is kept as none");
}

// A file made before the kind of an account was kept holds no kind of an account: each account it added was a token, an
// API key or a token the program made, and is read as one; the rows that removed or took an account stay as they were,
// with none. The migrated file holds the tables a new file holds.
#[test]
fn an_account_added_in_a_file_made_before_its_kind_was_kept_is_read_as_a_token() {
    let db = Db::new();
    {
        let file = Connection::open(&db.path).expect("the database opens");
        file.execute_batch(SCHEMA_1).expect("the first schema is made");
        file.execute("INSERT INTO schema_version (version) VALUES (1)", [])
            .expect("its version is written");
        // The file as it was before the migration that keeps the kind of each account added.
        migrate_before(&file, "202611302100");
        for (n, name, what, taker, left_resets) in [
            (1, "work", "Added", "Owner", None),
            (2, "home", "Added", "Owner", None),
            (3, "home", "Taken", "Engine", Some(900_000)),
            (4, "work", "Removed", "Owner", None),
        ] {
            file.execute(
                "INSERT INTO accounts (n, name, what, time, taker, left_resets) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                rusqlite::params![
                    n,
                    name,
                    what,
                    START + n * 1000,
                    taker,
                    left_resets.map(|t: u64| START + t)
                ],
            )
            .expect("an account is kept as the version kept it");
        }
    }
    let store = db.open();
    let record = |name: &str, what: AccountAct, taker: AccountTaker, left_resets: Option<u64>, n: u64| AccountRecord {
        name: name.to_string(),
        what,
        kind: (what == AccountAct::Added).then_some(AccountKind::Token),
        program: (what == AccountAct::Added).then(|| "claude".to_string()),
        at: Time(START + n * 1000),
        taker,
        left_resets: left_resets.map(|t| Time(START + t)),
    };
    assert_eq!(
        store.accounts(),
        Ok(vec![
            record("work", AccountAct::Added, AccountTaker::Owner, None, 1),
            record("home", AccountAct::Added, AccountTaker::Owner, None, 2),
            record("home", AccountAct::Taken, AccountTaker::Engine, Some(900_000), 3),
            record("work", AccountAct::Removed, AccountTaker::Owner, None, 4),
        ])
    );
    assert_eq!(done(&db.path), all_migrations());
    let new = Db::new();
    new.open();
    assert_eq!(
        shape(&db.path),
        shape(&new.path),
        "the migrated file has other tables than a new one"
    );
}

// A file made before the program of an account was kept gives each account added the program of the latest launch at or
// before the account was added that kept settings, as its settings write `program` at the start of a line: a launch at
// the very moment counts, so does the first line of the settings (also where it ends in a carriage return or a comment
// follows the value), and one that kept no settings is passed over for the one before it; a name that only begins with
// `codex`, a key of another name that ends the same way, a commented line and a table written under another name do not
// stand for the key. An account of a login is the program that has logins, and `claude` is the program where no launch
// kept settings; the rows that took or removed an account keep none. The reference is the migration's own comment and
// the sample settings. Fails where the program is taken from the engine's own build, where a launch at the same moment
// is passed over, where the oldest or a later launch is read, where the line is found anywhere but at the start of a
// line, where a name that only begins with `codex` is taken for it, where a launch with no settings is read as the
// latest, or where a login is not Codex's. One old file holds both sets of launches, the second set well after the
// first, so that a file is made and migrated once, which is most of this test's time.
#[test]
fn an_account_added_in_a_file_made_before_its_program_was_kept_is_given_the_program_its_launch_named() {
    let db = Db::new();
    {
        let file = Connection::open(&db.path).expect("the database opens");
        file.execute_batch(SCHEMA_1).expect("the first schema is made");
        file.execute("INSERT INTO schema_version (version) VALUES (1)", [])
            .expect("its version is written");
        migrate_before(&file, "202612081000");
        let launches = [
            (
                1,
                START + 1000,
                Some("[owner]\nlanguage = \"Chinese\"\n\n[agents]\nprogram = \"claude\"\n"),
            ),
            (
                2,
                START + 10_000,
                Some("[agents]\n# program = \"claude\"\nprogram = \"codex\"\n"),
            ),
            (3, START + 20_000, None),
            (4, START + 30_000, Some("[agents]\nprogram=\"codex\"\n")),
            (5, START + 40_000, Some("[agents]\nslots = 2\nprogram = \"claude\"\n")),
            (6, START + 101_000, Some("program = \"codex\" # the first line\n")),
            (
                7,
                START + 110_000,
                Some("[agents]\nprogram = \"claude\"\n[agents.programs.codex]\ncommand = \"codex\"\n"),
            ),
            (8, START + 120_000, Some("[agents]\nprogram = \"codex-2\"\n")),
            (
                9,
                START + 130_000,
                Some("[agents]\nxprogram = \"codex\"\nsubprogram = \"codex\"\n"),
            ),
            (10, START + 140_000, Some("[agents]\r\nprogram = \"codex\"\r\n")),
            (11, START + 150_000, None),
            (12, START + 160_000, None),
        ];
        for (n, time, text) in launches {
            let digest = text.map(|_| format!("digest-{n}"));
            if let (Some(digest), Some(text)) = (&digest, text) {
                file.execute(
                    "INSERT INTO settings_texts (digest, text) VALUES (?1, ?2)",
                    rusqlite::params![digest, text],
                )
                .expect("settings are kept");
            }
            file.execute(
                "INSERT INTO launches (n, time, program, settings) VALUES (?1, ?2, 'wf-agents test', ?3)",
                rusqlite::params![n, time, digest],
            )
            .expect("a launch is kept");
        }
        // The accounts, each by the time it was added: before any launch, under the first (claude), under the second
        // (codex), a login under the first, under a launch that kept no settings after the second (codex), under the
        // fourth whose settings write the key another way (claude as no line is found), under the fifth (claude); then,
        // among the second set of launches, at the moment of the first (codex), under a table of another name (claude),
        // under `codex-2` (claude), under keys that only end as `program` does (claude), under a line that ends in a
        // carriage return (codex), after a launch that kept no settings (codex), and a login removed (codex, none).
        for (n, name, what, kind, time) in [
            (1, "early", "Added", Some("Token"), START),
            (2, "first", "Added", Some("Token"), START + 2000),
            (3, "second", "Added", Some("Token"), START + 11_000),
            (4, "plan", "Added", Some("Login"), START + 3000),
            (5, "script", "Added", Some("Token"), START + 21_000),
            (6, "spaced", "Added", Some("Token"), START + 31_000),
            (7, "last", "Added", Some("Token"), START + 41_000),
            (8, "second", "Taken", None, START + 50_000),
            (9, "at-first", "Added", Some("Token"), START + 101_000),
            (10, "other-table", "Added", Some("Token"), START + 110_000),
            (11, "codex-two", "Added", Some("Token"), START + 120_000),
            (12, "ends-the-same", "Added", Some("Token"), START + 130_000),
            (13, "crlf", "Added", Some("Token"), START + 140_000),
            (14, "none-after", "Added", Some("Token"), START + 155_000),
            (15, "login-removed", "Added", Some("Login"), START + 165_000),
            (16, "login-removed", "Removed", None, START + 166_000),
        ] {
            file.execute(
                "INSERT INTO accounts (n, name, what, time, kind) VALUES (?1, ?2, ?3, ?4, ?5)",
                rusqlite::params![n, name, what, time, kind],
            )
            .expect("an account is kept as the version kept it");
        }
    }
    let programs: Vec<(String, Option<String>)> = db
        .open()
        .accounts()
        .expect("the accounts are read")
        .into_iter()
        .map(|record| (record.name, record.program))
        .collect();
    let program = |name: &str, program: Option<&str>| (name.to_string(), program.map(str::to_string));
    assert_eq!(
        programs,
        [
            program("early", Some("claude")),
            program("first", Some("claude")),
            program("second", Some("codex")),
            program("plan", Some("codex")),
            program("script", Some("codex")),
            program("spaced", Some("claude")),
            program("last", Some("claude")),
            program("second", None),
            program("at-first", Some("codex")),
            program("other-table", Some("claude")),
            program("codex-two", Some("claude")),
            program("ends-the-same", Some("claude")),
            program("crlf", Some("codex")),
            program("none-after", Some("codex")),
            program("login-removed", Some("codex")),
            program("login-removed", None),
        ]
    );
}

// A row that adds an account carries the program it was added for and no other row does: the table refuses a row that
// adds an account with none, and a row that does anything else with one. Fails where either is kept.
#[test]
fn the_table_refuses_an_account_added_with_no_program_and_a_program_on_any_other_row() {
    let db = Db::new();
    let mut store = db.open();
    let record = |what: AccountAct, program: Option<&str>| AccountRecord {
        name: "work".to_string(),
        what,
        kind: (what == AccountAct::Added).then_some(AccountKind::Token),
        program: program.map(str::to_string),
        at: Time(START),
        taker: AccountTaker::Owner,
        left_resets: None,
    };
    for refused in [
        record(AccountAct::Added, None),
        record(AccountAct::Added, Some("")),
        record(AccountAct::Taken, Some("claude")),
        record(AccountAct::Removed, Some("claude")),
    ] {
        assert!(store.keep_account(&refused).is_err(), "{refused:?} is kept");
    }
    let added = record(AccountAct::Added, Some("claude"));
    store
        .keep_account(&added)
        .expect("an account added for a program is kept");
    assert_eq!(store.accounts(), Ok(vec![added]), "a refused row is kept as none");
}

#[test]
fn the_accounts_of_a_file_are_read_without_opening_it_to_write_and_the_file_is_left_as_it_was() {
    let db = Db::new();
    let mut store = db.open();
    let kept = [
        AccountRecord {
            name: "work".to_string(),
            what: AccountAct::Added,
            kind: Some(AccountKind::Token),
            program: Some("claude".to_string()),
            at: Time(START),
            taker: AccountTaker::Owner,
            left_resets: None,
        },
        AccountRecord {
            name: "work".to_string(),
            what: AccountAct::Taken,
            kind: None,
            program: None,
            at: Time(START + 1000),
            taker: AccountTaker::Engine,
            left_resets: Some(Time(START + 900_000)),
        },
    ];
    for record in &kept {
        store.keep_account(record).expect("it is kept");
    }
    drop(store);
    let before = files_beside(&db.path);
    assert!(
        !before
            .iter()
            .any(|(name, _)| name.ends_with("-wal") || name.ends_with("-shm")),
        "a store closed leaves no log: {before:?}"
    );
    let rows = dump(&db.path);
    let before = files_beside(&db.path);
    assert_eq!(read_accounts(&db.path), Ok(kept.to_vec()));
    // The files are listed before the rows are read again, which opens the database to write and may make and remove
    // files beside it.
    assert_eq!(
        files_beside(&db.path),
        before,
        "the read made or changed a file beside the database"
    );
    assert_eq!(dump(&db.path), rows, "the read changed the database");
}

// The accounts a store kept are read while a process has it open, which keeps what it wrote in its log until it is
// copied to the file: a read of the file alone would miss them. Fails where the read goes by the file and not the log.
#[test]
fn the_accounts_a_process_has_kept_in_its_log_are_read_while_it_has_the_store_open() {
    let db = Db::new();
    let mut store = db.open();
    let record = AccountRecord {
        name: "work".to_string(),
        what: AccountAct::Added,
        kind: Some(AccountKind::Login),
        program: Some("codex".to_string()),
        at: Time(START),
        taker: AccountTaker::Owner,
        left_resets: None,
    };
    store.keep_account(&record).expect("it is kept");
    let mut log = db.path.clone().into_os_string();
    log.push("-wal");
    assert!(
        std::fs::metadata(&log).is_ok_and(|log| log.len() > 0),
        "what was kept is in the log, not yet in the file"
    );
    assert_eq!(read_accounts(&db.path), Ok(vec![record]));
    drop(store);
}

// A database with no log beside it is opened as a URI, so that a path holding the characters a URI sets apart its parts
// by must have each written as the URI says. Fails where the path is cut at `?` or `#`, or where `%41` is read as `A`:
// the read then opens another file or none.
#[test]
fn the_accounts_of_a_file_whose_path_holds_the_characters_of_a_uri_are_read() {
    let dir = tempfile::tempdir().expect("a directory");
    let inside = dir.path().join("a%41?b#c");
    std::fs::create_dir(&inside).expect("a directory with those characters in its name");
    let path = inside.join("store.db");
    let record = AccountRecord {
        name: "work".to_string(),
        what: AccountAct::Added,
        kind: Some(AccountKind::Token),
        program: Some("claude".to_string()),
        at: Time(START),
        taker: AccountTaker::Owner,
        left_resets: None,
    };
    let mut store = Store::open(&path).expect("the store opens");
    store.keep_account(&record).expect("it is kept");
    drop(store);
    let mut log = path.clone().into_os_string();
    log.push("-wal");
    assert!(
        !Path::new(&log).exists(),
        "a store closed leaves no log, so the read is of a file open in no process"
    );
    assert_eq!(read_accounts(&path), Ok(vec![record]));
}

/// The files of the directory that holds the database, with the size and the time each was changed.
fn files_beside(path: &Path) -> Vec<(String, (u64, std::time::SystemTime))> {
    let dir = path.parent().expect("a directory holds the database");
    let mut files: Vec<_> = (std::fs::read_dir(dir).expect("the directory reads"))
        .map(|entry| {
            let entry = entry.expect("an entry");
            let meta = entry.metadata().expect("its metadata");
            (
                entry.file_name().to_string_lossy().into_owned(),
                (meta.len(), meta.modified().expect("its time")),
            )
        })
        .collect();
    files.sort();
    files
}

// The accounts of a file that is not there and of one that holds the name of a migration the program does not have are
// not read, each refused with the names, and nothing is made or changed: no file is made where none is, and the database
// is as it was. Fails where either is read as if it were the program's, or where the read makes or changes a file.
#[test]
fn the_accounts_of_a_file_that_is_not_there_or_is_of_other_migrations_than_the_programs_are_not_read_and_nothing_is_made()
 {
    let db = Db::new();
    assert!(read_accounts(&db.path).is_err(), "no file is there to read");
    assert!(!db.path.exists(), "the read made a file");
    db.open();
    let file = Connection::open(&db.path).expect("the database opens");
    file.execute(
        "INSERT INTO migrations (name) VALUES ('209912312359-from-a-later-program.sql')",
        [],
    )
    .expect("a name is added");
    drop(file);
    let before = dump(&db.path);
    assert_eq!(
        read_accounts(&db.path),
        Err(Fault::UnknownMigrations(vec![
            "209912312359-from-a-later-program.sql".to_string()
        ]))
    );
    assert_eq!(dump(&db.path), before, "the read changed the database");
}

/// The accounts a file made by the first schema and brought to what it was before the migration written at this minute
/// has kept, as it kept them before the migration that gave each a kind. `file` is the connection that made it.
fn keep_accounts_of_the_first_schema(file: &Connection) -> Vec<AccountRecord> {
    let mut kept = Vec::new();
    for (n, name, what, taker, left_resets) in [
        (1, "work", "Added", "Owner", None),
        (2, "home", "Added", "Owner", None),
        (3, "home", "Taken", "Engine", Some(900_000)),
        (4, "work", "Removed", "Owner", None),
    ] {
        file.execute(
            "INSERT INTO accounts (n, name, what, time, taker, left_resets) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            rusqlite::params![
                n,
                name,
                what,
                START + n * 1000,
                taker,
                left_resets.map(|t: u64| START + t)
            ],
        )
        .expect("an account is kept as the version kept it");
        kept.push(AccountRecord {
            name: name.to_string(),
            what: if what == "Added" {
                AccountAct::Added
            } else if what == "Taken" {
                AccountAct::Taken
            } else {
                AccountAct::Removed
            },
            kind: (what == "Added").then_some(AccountKind::Token),
            program: (what == "Added").then(|| "claude".to_string()),
            at: Time(START + n * 1000),
            taker: if taker == "Owner" {
                AccountTaker::Owner
            } else {
                AccountTaker::Engine
            },
            left_resets: left_resets.map(|t: u64| Time(START + t)),
        });
    }
    kept
}

// The accounts of a file that lacks migrations the program has are read as the program's opening would leave them, here
// of a file made before the kind of each account was kept and before every migration after it: the accounts added are
// tokens, as an opened file reads them. The file and its directory are as they were after the read, and the directory
// the copy is made in is empty. Fails where the file is refused for the migrations it lacks, where the accounts read are
// not those an opening gives, where the file or its directory is changed, or where the copy is left behind.
#[test]
fn the_accounts_of_a_file_that_lacks_migrations_the_program_has_are_read_as_the_opening_would_leave_them() {
    let db = Db::new();
    let kept = {
        let file = Connection::open(&db.path).expect("the database opens");
        file.execute_batch(SCHEMA_1).expect("the first schema is made");
        file.execute("INSERT INTO schema_version (version) VALUES (1)", [])
            .expect("its version is written");
        migrate_before(&file, "202611302100");
        keep_accounts_of_the_first_schema(&file)
    };
    assert!(
        done(&db.path).len() < migration_names().len() - 3,
        "the file lacks more than a few migrations"
    );
    let rows = dump(&db.path);
    let before = files_beside(&db.path);
    assert_eq!(read_accounts(&db.path), Ok(kept.clone()));
    assert_eq!(
        files_beside(&db.path),
        before,
        "the read made or changed a file beside the database"
    );
    assert_eq!(dump(&db.path), rows, "the read changed the database");
    assert_eq!(db.open().accounts(), Ok(kept), "an opening gives other accounts");
}

// The accounts of a file that lacks migrations are read as well while a process has it open, as the installing engine has
// the store open when its program is checked, the accounts kept last being in the file's log and not yet in the file. The
// file and its log are as they were after the read. Fails where the read of such a file goes by the file alone, is
// refused, or changes the file or its log.
#[test]
fn the_accounts_of_a_file_that_lacks_migrations_are_read_with_those_in_its_log_while_a_process_has_it_open() {
    let db = Db::new();
    let file = Connection::open(&db.path).expect("the database opens");
    file.execute_batch("PRAGMA journal_mode = wal").expect("a log is kept");
    file.execute_batch(SCHEMA_1).expect("the first schema is made");
    file.execute("INSERT INTO schema_version (version) VALUES (1)", [])
        .expect("its version is written");
    migrate_before(&file, "202611302100");
    let kept = keep_accounts_of_the_first_schema(&file);
    let mut log = db.path.clone().into_os_string();
    log.push("-wal");
    let log = PathBuf::from(log);
    assert!(
        std::fs::metadata(&log).is_ok_and(|log| log.len() > 0),
        "what was kept is in the log, not yet in the file"
    );
    let held = |path: &Path| std::fs::read(path).expect("the file reads");
    let (file_before, log_before) = (held(&db.path), held(&log));
    assert_eq!(read_accounts(&db.path), Ok(kept));
    assert_eq!(held(&db.path), file_before, "the read changed the file");
    assert_eq!(held(&log), log_before, "the read changed the log");
    drop(file);
}

// The works of a file that lacks migrations the program has are read as the program's opening would leave them, here of a
// file made by the first schema with two works and before every migration after the one written at 202611302100. The
// file and its directory are as they were after the read, and the directory the copy is made in is empty. Fails where the
// file is refused for the migrations it lacks, where the works read are not those an opening gives, where the file or its
// directory is changed, or where the copy is left behind.
#[test]
fn the_works_of_a_file_that_lacks_migrations_the_program_has_are_read_as_the_opening_would_leave_them() {
    let db = Db::new();
    {
        let file = Connection::open(&db.path).expect("the database opens");
        file.execute_batch(SCHEMA_1).expect("the first schema is made");
        file.execute("INSERT INTO schema_version (version) VALUES (1)", [])
            .expect("its version is written");
        migrate_before(&file, "202611302100");
        for (number, flow) in [(1, "judged"), (2, "other")] {
            file.execute(
                "INSERT INTO items (number, title, added) VALUES (?1, 'an item', ?2)",
                rusqlite::params![number, START + number],
            )
            .expect("an item is kept");
            file.execute(
                "INSERT INTO works (number, item, flow, added) VALUES (?1, ?1, ?2, ?3)",
                rusqlite::params![number, flow, START + number],
            )
            .expect("a work is kept");
        }
    }
    assert!(
        done(&db.path).len() < migration_names().len() - 3,
        "the file lacks more than a few migrations"
    );
    let kept = vec![
        WorkHead {
            number: WorkNumber(1),
            item: ItemNumber(1),
            flow: "judged".to_string(),
            added: Time(START + 1),
        },
        WorkHead {
            number: WorkNumber(2),
            item: ItemNumber(2),
            flow: "other".to_string(),
            added: Time(START + 2),
        },
    ];
    let rows = dump(&db.path);
    let before = files_beside(&db.path);
    assert_eq!(read_works(&db.path), Ok(kept.clone()));
    assert_eq!(
        files_beside(&db.path),
        before,
        "the read made or changed a file beside the database"
    );
    assert_eq!(dump(&db.path), rows, "the read changed the database");
    assert_eq!(db.open().works(), Ok(kept), "an opening gives other works");
}

/// The works of the store at this path as `Store::read_works` reads them, with a directory of its own for the copy it
/// may make, which holds nothing once the read has ended.
fn read_works(path: &Path) -> Result<Vec<WorkHead>, Fault> {
    let scratch = tempfile::tempdir().expect("a directory for the copy");
    let read = Store::read_works(path, scratch.path());
    let left: Vec<_> = (std::fs::read_dir(scratch.path()).expect("the directory reads"))
        .map(|entry| entry.expect("an entry").file_name())
        .collect();
    assert!(left.is_empty(), "the read left {left:?} in the directory of its copy");
    read
}

/// The accounts of the store at this path as `Store::read_accounts` reads them, with a directory of its own for the copy
/// it may make, which holds nothing once the read has ended.
fn read_accounts(path: &Path) -> Result<Vec<AccountRecord>, Fault> {
    let scratch = tempfile::tempdir().expect("a directory for the copy");
    let read = Store::read_accounts(path, scratch.path());
    let left: Vec<_> = (std::fs::read_dir(scratch.path()).expect("the directory reads"))
        .map(|entry| entry.expect("an entry").file_name())
        .collect();
    assert!(left.is_empty(), "the read left {left:?} in the directory of its copy");
    read
}

/// The tables a file holds, by their names.
fn table_names(path: &Path) -> BTreeSet<String> {
    shape(path).into_keys().collect()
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
fn a_file_before_the_switches_were_kept_in_one_table_keeps_the_rows_of_its_three_switch_tables_in_one_table_in_the_order_of_their_time()
 {
    let db = Db::new();
    {
        let file = Connection::open(&db.path).expect("the database opens");
        file.execute_batch(SCHEMA_1).expect("the first schema is made");
        file.execute("INSERT INTO schema_version (version) VALUES (1)", [])
            .expect("its version is written");
        migrate_before(&file, "202611291300");
        assert_eq!(done(&db.path), done_before("202611291300"));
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
    assert_eq!(done(&db.path), all_migrations());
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
    let pause = |paused: bool, by: Pauser, at: u64| RetiredPause {
        paused,
        by,
        at: Time(START + at),
    };
    assert_eq!(
        store.retired_pauses(),
        Ok(vec![
            pause(true, Pauser::Person, 500),
            pause(false, Pauser::Person, 3000),
            pause(true, Pauser::Engine, 5000),
        ])
    );
    let tables = table_names(&db.path);
    for old in ["keep_warm", "moving_on", "everything_paused"] {
        assert!(!tables.contains(old), "the migrated file still has the table {old}");
    }
    assert_eq!(
        shape(&db.path),
        shape(&new.path),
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
    // check being widened fails here; and so is the retired pause's, whose rows stay as what was.
    for switch in Switch::ALL {
        assert_eq!(keep(switch.name(), 1, "Owner"), Ok(1), "{switch:?} is refused");
    }
    assert_eq!(
        keep("everything_paused", 1, "Owner"),
        Ok(1),
        "the retired pause's name is refused"
    );
    assert_eq!(
        Switch::ALL.map(Switch::name).iter().collect::<BTreeSet<_>>().len(),
        Switch::ALL.len(),
        "two switches have one name"
    );
}

// An account marked open or closed to moves is kept as a row of its own, in order among the rows that add, take and
// remove it, and read back as it was kept across an opening; such a row carries no kind and no program, as the table
// holds for every row that does not add an account. Fails where a mark is not kept or comes back as another act, where
// the order is lost, or where a mark with a kind or a program is kept.
#[test]
fn an_account_marked_open_or_closed_to_moves_is_kept_in_order_and_read_back_across_an_opening() {
    let db = Db::new();
    let mut store = db.open();
    let record = |name: &str, what: AccountAct, at: u64| AccountRecord {
        name: name.to_string(),
        what,
        kind: (what == AccountAct::Added).then_some(AccountKind::Token),
        program: (what == AccountAct::Added).then(|| "claude".to_string()),
        at: Time(START + at),
        taker: AccountTaker::Owner,
        left_resets: None,
    };
    let kept = [
        record("work", AccountAct::Added, 0),
        record("home", AccountAct::Added, 1000),
        record("home", AccountAct::ClosedToMoves, 2000),
        record("work", AccountAct::Taken, 3000),
        record("home", AccountAct::OpenedToMoves, 4000),
    ];
    for record in &kept {
        store.keep_account(record).expect("it is kept");
    }
    assert_eq!(store.accounts(), Ok(kept.to_vec()));
    for refused in [
        AccountRecord {
            kind: Some(AccountKind::Token),
            ..record("home", AccountAct::ClosedToMoves, 5000)
        },
        AccountRecord {
            program: Some("claude".to_string()),
            ..record("home", AccountAct::OpenedToMoves, 5000)
        },
    ] {
        assert!(store.keep_account(&refused).is_err(), "{refused:?} is kept");
    }
    assert_eq!(store.accounts(), Ok(kept.to_vec()), "a refused row is kept as none");
    drop(store);
    assert_eq!(db.open().accounts(), Ok(kept.to_vec()));
}

// The accounts of a file made before an account could be marked are kept whole by the migration that makes the table
// anew, row for row and in order, and the migrated table takes the marks. Fails where a row is lost or changed by the
// migration, or where the migrated table refuses a mark.
#[test]
fn the_accounts_of_a_file_made_before_they_could_be_marked_are_kept_and_the_migrated_table_takes_the_marks() {
    let db = Db::new();
    {
        let file = Connection::open(&db.path).expect("the database opens");
        file.execute_batch(SCHEMA_1).expect("the first schema is made");
        file.execute("INSERT INTO schema_version (version) VALUES (1)", [])
            .expect("its version is written");
        migrate_before(&file, "202612111400-keep-whether-the-engine-may-move-to-each-account");
        for (n, name, what, kind, program, taker, left_resets) in [
            (1, "work", "Added", Some("Token"), Some("claude"), "Owner", None),
            (2, "plan", "Added", Some("Login"), Some("codex"), "Owner", None),
            (3, "work", "Taken", None, None, "Owner", None),
            (4, "plan", "Taken", None, None, "Engine", Some(START + 900_000)),
            (5, "plan", "Removed", None, None, "Owner", None),
        ] {
            file.execute(
                "INSERT INTO accounts (n, name, what, time, taker, left_resets, kind, program) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                rusqlite::params![n, name, what, START + n * 1000, taker, left_resets, kind, program],
            )
            .expect("an account is kept as the version kept it");
        }
    }
    let mut store = db.open();
    let read = store.accounts().expect("the accounts are read");
    let said: Vec<(String, AccountAct, Option<String>, AccountTaker)> = read
        .iter()
        .map(|r| (r.name.clone(), r.what, r.program.clone(), r.taker))
        .collect();
    assert_eq!(
        said,
        [
            (
                "work".to_string(),
                AccountAct::Added,
                Some("claude".to_string()),
                AccountTaker::Owner
            ),
            (
                "plan".to_string(),
                AccountAct::Added,
                Some("codex".to_string()),
                AccountTaker::Owner
            ),
            ("work".to_string(), AccountAct::Taken, None, AccountTaker::Owner),
            ("plan".to_string(), AccountAct::Taken, None, AccountTaker::Engine),
            ("plan".to_string(), AccountAct::Removed, None, AccountTaker::Owner),
        ]
    );
    assert_eq!(read[3].left_resets, Some(Time(START + 900_000)));
    let marked = AccountRecord {
        name: "work".to_string(),
        what: AccountAct::ClosedToMoves,
        kind: None,
        program: None,
        at: Time(START + 6000),
        taker: AccountTaker::Owner,
        left_resets: None,
    };
    store
        .keep_account(&marked)
        .expect("a mark is kept by the migrated table");
    assert_eq!(store.accounts().map(|all| all.len()), Ok(6));
}
