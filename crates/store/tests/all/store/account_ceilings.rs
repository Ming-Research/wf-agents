//! The ceiling history, the bounded current readings, and what reopening and restoring a store keep.

use store::{
    AccountAct, AccountCeiling, AccountKind, AccountRecord, AccountTaker, CeilingReading, CeilingReason, Fault,
    ProviderRefusals, WindowAccess,
};

use super::opening::{first_schema_in, migrate_before};
use super::*;

const MIGRATION: &str = "202612161200-keep-account-usage-ceilings";
const WINDOW: &str = "seven_day";

fn account_record(name: &str, what: AccountAct, at: u64) -> AccountRecord {
    AccountRecord {
        name: name.to_string(),
        what,
        kind: (what == AccountAct::Added).then_some(AccountKind::Token),
        program: (what == AccountAct::Added).then(|| "codex".to_string()),
        at: Time(at),
        taker: AccountTaker::Owner,
        left_resets: None,
        left_ceiling: None,
    }
}

fn account(store: &mut Store, name: &str, what: AccountAct, at: u64) {
    store.keep_account(&account_record(name, what, at)).unwrap();
}

fn reading(used: f64, at: u64) -> CeilingReading {
    CeilingReading {
        used,
        at: Time(at),
        resets: Time(START + 4_000),
        deadline: Time(START + 5_000),
        length: Some(604_800_000),
        lapses: true,
        allowed: true,
        refused: false,
        access: None,
        whole_account: None,
        permitted: Vec::new(),
        served: None,
    }
}

#[test]
fn ceiling_edits_are_appended_and_a_failed_cache_write_leaves_the_previous_edit_and_reading() {
    let db = Db::new();
    let mut store = db.open();
    account(&mut store, "work", AccountAct::Added, START);
    let mut ceiling = AccountCeiling {
        account: "work".to_string(),
        window: WINDOW.to_string(),
        percent: 90.0,
        reading: Some(reading(0.89, START)),
    };
    let addition = store.keep_account_ceiling(&ceiling).unwrap();
    for used in [0.9, 0.91, 0.92] {
        let next = reading(used, START + 1_000);
        store.keep_ceiling_reading(addition, WINDOW, &next).unwrap();
        ceiling.reading = Some(next);
    }
    let file = Connection::open(&db.path).unwrap();
    let count = |table| {
        file.query_row(&format!("SELECT count(*) FROM {table}"), [], |row| {
            row.get::<_, usize>(0)
        })
        .unwrap()
    };
    assert_eq!(count("account_usage_ceiling_edits"), 1);
    assert_eq!(count("account_usage_ceilings"), 1);
    file.execute_batch(
        "CREATE TRIGGER refuse_ceiling BEFORE UPDATE OF edit ON account_usage_ceilings
        BEGIN SELECT RAISE(ABORT, 'the current reading could not be kept'); END;",
    )
    .unwrap();
    let revised = AccountCeiling {
        percent: 95.0,
        reading: Some(reading(0.93, START + 2_000)),
        ..ceiling.clone()
    };
    assert!(store.keep_account_ceiling(&revised).is_err());
    drop(store);
    let mut store = db.open();
    assert_eq!(store.account_ceilings().unwrap(), [(addition, ceiling.clone())]);
    assert_eq!(count("account_usage_ceiling_edits"), 1);
    file.execute_batch("DROP TRIGGER refuse_ceiling").unwrap();

    store.clear_account_ceiling("work", WINDOW).unwrap();
    assert_eq!(count("account_usage_ceilings"), 0);
    store.keep_account_ceiling(&ceiling).unwrap();
    let refusals = ProviderRefusals {
        windows: [(
            WINDOW.to_string(),
            WindowAccess {
                at: Time(START),
                resets: Some(Time(START + 5_000)),
                allowed: false,
                refused: true,
            },
        )]
        .into(),
        whole_account: None,
    };
    store.keep_retained_provider_limits(addition, Some(&refusals)).unwrap();
    let removal = account_record("work", AccountAct::Removed, START + 2_000);
    let accounts = store.accounts().unwrap();
    file.execute_batch(
        "CREATE TRIGGER refuse_limit_removal BEFORE DELETE ON account_retained_provider_limits
        BEGIN SELECT RAISE(ABORT, 'the retained provider limits could not be cleared'); END;",
    )
    .unwrap();
    assert!(
        store
            .keep_account(&removal)
            .unwrap_err()
            .to_string()
            .contains("the retained provider limits could not be cleared")
    );
    drop(store);
    let mut store = db.open();
    assert_eq!(store.accounts().unwrap(), accounts);
    assert_eq!(store.account_ceilings().unwrap(), [(addition, ceiling)]);
    let retained = store.retained_provider_limits().unwrap();
    assert_eq!(retained.len(), 1);
    assert_eq!((retained[0].addition, &retained[0].refusals), (addition, &refusals));
    file.execute_batch("DROP TRIGGER refuse_limit_removal").unwrap();
    store.keep_account(&removal).unwrap();
    account(&mut store, "work", AccountAct::Added, START + 2_000);
    assert_eq!(count("account_usage_ceilings"), 0);
    assert!(store.account_ceilings().unwrap().is_empty());
    assert!(store.retained_provider_limits().unwrap().is_empty());
    let mut query = file
        .prepare("SELECT account, percent FROM account_usage_ceiling_edits ORDER BY n")
        .unwrap();
    let edits = query
        .query_map([], |row| Ok((row.get::<_, u64>(0)?, row.get::<_, Option<f64>>(1)?)))
        .unwrap()
        .collect::<Result<Vec<_>, _>>()
        .unwrap();
    assert_eq!(edits, [(1, Some(90.0)), (1, None), (1, Some(90.0))]);
}

#[test]
fn a_store_snapshot_restores_the_ceiling_reading_and_the_move_that_used_it() {
    let db = Db::new();
    let mut store = db.open();
    account(&mut store, "work", AccountAct::Added, START);
    account(&mut store, "home", AccountAct::Added, START);
    account(&mut store, "work", AccountAct::Taken, START);
    let ceiling = AccountCeiling {
        account: "work".to_string(),
        window: WINDOW.to_string(),
        percent: 90.0,
        reading: Some(reading(0.91, START)),
    };
    let moved = AccountRecord {
        name: "home".to_string(),
        what: AccountAct::Taken,
        kind: None,
        program: None,
        at: Time(START + 1_000),
        taker: AccountTaker::Engine,
        left_resets: Some(Time(START + 5_000)),
        left_ceiling: Some(CeilingReason {
            window: WINDOW.to_string(),
            percent: "90".to_string(),
        }),
    };
    let addition = store.keep_account_ceiling(&ceiling).unwrap();
    store.keep_account(&moved).unwrap();
    let copy = Db::new();
    Connection::open(&db.path)
        .unwrap()
        .execute("VACUUM INTO ?1", [copy.path.to_str().unwrap()])
        .unwrap();
    store.clear_account_ceiling("work", WINDOW).unwrap();
    account(&mut store, "work", AccountAct::Removed, START + 2_000);
    account(&mut store, "work", AccountAct::Added, START + 3_000);
    assert!(store.account_ceilings().unwrap().is_empty());
    let replacement = store.keep_account_ceiling(&ceiling).unwrap();
    assert_ne!(addition, replacement);
    assert!(matches!(
        store.keep_ceiling_reading(addition, WINDOW, &reading(0.98, START + 4_000)),
        Err(Fault::Value {
            table: "account_usage_ceilings",
            ..
        })
    ));
    assert_eq!(store.account_ceilings().unwrap(), [(replacement, ceiling.clone())]);

    let mut restored = copy.open();
    let saved = restored.account_ceilings().unwrap();
    assert_eq!(saved, [(addition, ceiling)]);
    assert_eq!(restored.accounts().unwrap().last(), Some(&moved));
    assert_eq!(restored.accounts().unwrap().len(), 4);
    let next = reading(0.92, START + 2_000);
    restored.keep_ceiling_reading(saved[0].0, WINDOW, &next).unwrap();
    assert_eq!(restored.account_ceilings().unwrap()[0].1.reading.as_ref(), Some(&next));
}

#[test]
fn an_older_store_gains_empty_ceiling_tables_but_a_migrated_store_missing_them_is_refused() {
    let db = Db::new();
    let file = Connection::open(&db.path).unwrap();
    first_schema_in(&file);
    migrate_before(&file, MIGRATION);
    assert!(db.open().account_ceilings().unwrap().is_empty());
    file.execute_batch("DROP TABLE account_usage_ceilings").unwrap();
    assert!(matches!(Store::open(&db.path), Err(Fault::Database(fault)) if fault.contains("account_usage_ceilings")));
}

#[test]
fn a_store_with_a_ceiling_linked_to_an_edit_of_another_window_refuses_to_open() {
    let db = Db::new();
    let mut store = db.open();
    account(&mut store, "work", AccountAct::Added, START);
    let ceiling = AccountCeiling {
        account: "work".to_string(),
        window: WINDOW.to_string(),
        percent: 90.0,
        reading: Some(reading(0.91, START)),
    };
    store.keep_account_ceiling(&ceiling).unwrap();
    store
        .keep_account_ceiling(&AccountCeiling {
            window: "five_hour".to_string(),
            ..ceiling
        })
        .unwrap();
    drop(store);
    let file = Connection::open(&db.path).unwrap();
    file.execute(
        "UPDATE account_usage_ceilings SET edit = (
             SELECT edit FROM account_usage_ceilings WHERE window = 'five_hour'
         ) WHERE window = ?1",
        [WINDOW],
    )
    .unwrap();
    assert!(matches!(
        Store::open(&db.path),
        Err(Fault::Value { table: "account_usage_ceilings", message }) if message.contains(WINDOW)
    ));
}

#[test]
fn a_ceiling_cache_cannot_look_back_past_a_newer_edit_or_clear() {
    for newer in [Some(95.0), None] {
        let db = Db::new();
        let mut store = db.open();
        account(&mut store, "work", AccountAct::Added, START);
        let mut ceiling = AccountCeiling {
            account: "work".to_string(),
            window: WINDOW.to_string(),
            percent: 90.0,
            reading: Some(reading(0.91, START)),
        };
        store.keep_account_ceiling(&ceiling).unwrap();
        if let Some(percent) = newer {
            ceiling.percent = percent;
            store.keep_account_ceiling(&ceiling).unwrap();
        } else {
            store.clear_account_ceiling("work", WINDOW).unwrap();
        }
        drop(store);
        let file = Connection::open(&db.path).unwrap();
        file.execute(
            "INSERT OR REPLACE INTO account_usage_ceilings (account, window, edit, reading)
             SELECT account, window, n, NULL FROM account_usage_ceiling_edits
             WHERE window = ?1 ORDER BY n LIMIT 1",
            [WINDOW],
        )
        .unwrap();
        assert_eq!(
            file.query_row("SELECT count(*) FROM pragma_foreign_key_check", [], |row| row
                .get::<_, usize>(0))
                .unwrap(),
            0,
        );
        let opened = Store::open(&db.path);
        assert!(
            matches!(
                opened,
                Err(Fault::Value { table: "account_usage_ceilings", ref message })
                    if message.contains(WINDOW) && message.contains("latest")
            ),
            "reopening must refuse the older edit when followed by {newer:?}"
        );
    }
}

#[test]
fn a_ceiling_cache_cannot_refer_to_an_accounts_previous_addition() {
    let db = Db::new();
    let mut store = db.open();
    account(&mut store, "work", AccountAct::Added, START);
    store
        .keep_account_ceiling(&AccountCeiling {
            account: "work".to_string(),
            window: WINDOW.to_string(),
            percent: 95.0,
            reading: Some(reading(0.91, START)),
        })
        .unwrap();
    account(&mut store, "work", AccountAct::Removed, START + 1_000);
    account(&mut store, "work", AccountAct::Added, START + 2_000);
    assert!(store.account_ceilings().unwrap().is_empty());
    drop(store);

    let file = Connection::open(&db.path).unwrap();
    file.execute(
        "INSERT INTO account_usage_ceilings (account, window, edit, reading)
         SELECT account, window, n, NULL FROM account_usage_ceiling_edits WHERE window = ?1",
        [WINDOW],
    )
    .unwrap();
    assert_eq!(
        file.query_row("SELECT count(*) FROM pragma_foreign_key_check", [], |row| row
            .get::<_, usize>(0))
            .unwrap(),
        0,
    );
    assert!(matches!(
        Store::open(&db.path),
        Err(Fault::Value { table: "account_usage_ceilings", message })
            if message.contains(WINDOW) && message.contains("live account addition")
    ));
}
