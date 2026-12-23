//! How the windows of an account's usage stood over time: what of the readings is kept.

use store::{AccountAct, AccountKind, AccountReading, AccountRecord, AccountTaker};

use super::*;

fn act(store: &mut Store, name: &str, what: AccountAct, at: u64) {
    let added = what == AccountAct::Added;
    store
        .keep_account(&AccountRecord {
            name: name.to_string(),
            what,
            kind: added.then_some(AccountKind::Token),
            program: added.then(|| "claude".to_string()),
            at: Time(at),
            taker: AccountTaker::Owner,
            left_resets: None,
            left_ceiling: None,
        })
        .unwrap();
}

fn reading(account: &str, window: &str, time: u64, used: f64, refused: bool) -> AccountReading {
    AccountReading {
        account: account.to_string(),
        window: window.to_string(),
        time: Time(time),
        utilization: Some(used),
        resets: Some(Time(START + 10_000)),
        length: Some(20_000),
        refused,
    }
}

// The schema of `account_readings`: a row is kept where the utilization, reset, length or refusal differs from the row
// before of the account addition and the window, so each window is told apart, and a refusal alone is a change. A reading
// older than the latest kept, one of a name that is no account, and one of a removed account are not kept; an account
// added again under the name begins its own history.
#[test]
fn a_reading_is_kept_only_where_its_own_window_of_a_held_account_changed() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = Store::open(dir.path().join("store.sqlite")).unwrap();
    act(&mut store, "a", AccountAct::Added, START);
    let kept = |store: &mut Store, one: AccountReading| store.keep_account_readings(&[one]).unwrap();
    kept(&mut store, reading("a", "five_hour", START + 10, 0.5, false));
    kept(&mut store, reading("a", "seven_day", START + 11, 0.5, false));
    kept(&mut store, reading("a", "five_hour", START + 12, 0.5, false));
    kept(&mut store, reading("a", "five_hour", START + 13, 0.5, true));
    kept(&mut store, reading("a", "five_hour", START + 9, 0.9, false));
    kept(&mut store, reading("nobody", "five_hour", START + 14, 0.5, false));
    act(&mut store, "a", AccountAct::Removed, START + 15);
    kept(&mut store, reading("a", "five_hour", START + 16, 0.7, false));
    act(&mut store, "a", AccountAct::Added, START + 17);
    kept(&mut store, reading("a", "five_hour", START + 18, 0.5, true));
    let read: Vec<_> = (store.account_readings(Time(0)).unwrap().into_iter())
        .map(|one| (one.account, one.window, one.time.0 - START, one.refused))
        .collect();
    let row = |window: &str, time, refused| ("a".to_string(), window.to_string(), time, refused);
    assert_eq!(
        read,
        [
            row("five_hour", 10, false),
            row("seven_day", 11, false),
            row("five_hour", 13, true),
            row("five_hour", 18, true),
        ]
    );
    let from = store.account_readings(Time(START + 13)).unwrap();
    assert_eq!(from.len(), 2, "from the time asked on: {from:?}");
}
