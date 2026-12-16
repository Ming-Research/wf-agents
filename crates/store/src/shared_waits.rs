//! Changes to the rounds a shared service wait holds. A row describes an effective change in one scope.

use decide::run::Failure;
use rusqlite::{Connection, params};
use work::{LaunchId, Time};

use crate::{Fault, cached, execute};

/// The service or account whose wait changed, or the boundary from which the engine keeps changes.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum WaitScope {
    Coverage,
    Agents,
    Host,
    Account(String),
}

/// Whether rounds in a scope are held, and why.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SharedHold {
    Open,
    Default,
    Held(Failure),
    Recovering(Failure),
}

/// A change, as accepted by the store.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SharedWaitRecord {
    pub n: u64,
    pub launch: LaunchId,
    pub at: Time,
    pub scope: WaitScope,
    pub hold: SharedHold,
}

const TABLE: &str = "shared_waits";

fn invalid(message: String) -> Fault {
    Fault::Value { table: TABLE, message }
}

fn cause_name(failure: Failure) -> Result<&'static str, Fault> {
    match failure {
        Failure::UsageLimit => Ok("UsageLimit"),
        Failure::CannotRun => Ok("CannotRun"),
        Failure::Offline => Ok("Offline"),
        Failure::Unavailable => Ok("Unavailable"),
        _ => Err(invalid(format!("{failure:?} is not a shared wait cause"))),
    }
}

fn cause(name: Option<&str>) -> Result<Failure, Fault> {
    match name {
        Some("UsageLimit") => Ok(Failure::UsageLimit),
        Some("CannotRun") => Ok(Failure::CannotRun),
        Some("Offline") => Ok(Failure::Offline),
        Some("Unavailable") => Ok(Failure::Unavailable),
        _ => Err(invalid(format!("unknown shared wait cause {name:?}"))),
    }
}

pub(crate) fn read(db: &Connection) -> Result<Vec<SharedWaitRecord>, Fault> {
    let mut read = cached(
        db,
        "SELECT n, launch, time, scope, account, state, cause FROM shared_waits ORDER BY n",
    )?;
    let mut rows = read.query([])?;
    let mut records = Vec::new();
    while let Some(row) = rows.next()? {
        let name: String = row.get(3)?;
        let account: Option<String> = row.get(4)?;
        let scope = match (name.as_str(), account) {
            ("Coverage", None) => WaitScope::Coverage,
            ("Agents", None) => WaitScope::Agents,
            ("Host", None) => WaitScope::Host,
            ("Account", Some(account)) => WaitScope::Account(account),
            _ => return Err(invalid(format!("invalid shared wait scope {name}"))),
        };
        let state: String = row.get(5)?;
        let failure: Option<String> = row.get(6)?;
        let hold = match (state.as_str(), failure.as_deref()) {
            ("Open", None) => SharedHold::Open,
            ("Default", None) => SharedHold::Default,
            ("Held", failure) => SharedHold::Held(cause(failure)?),
            ("Recovering", failure) => SharedHold::Recovering(cause(failure)?),
            _ => return Err(invalid(format!("invalid shared wait state {state}"))),
        };
        records.push(SharedWaitRecord {
            n: row.get(0)?,
            launch: LaunchId(row.get(1)?),
            at: Time(row.get(2)?),
            scope,
            hold,
        });
    }
    Ok(records)
}

pub(crate) fn keep(
    db: &Connection,
    launch: LaunchId,
    at: Time,
    changes: &[(WaitScope, SharedHold)],
) -> Result<u64, Fault> {
    for (scope, hold) in changes {
        let (scope, account) = match scope {
            WaitScope::Coverage => ("Coverage", None),
            WaitScope::Agents => ("Agents", None),
            WaitScope::Host => ("Host", None),
            WaitScope::Account(account) => ("Account", Some(account)),
        };
        let (state, cause) = match hold {
            SharedHold::Open => ("Open", None),
            SharedHold::Default => ("Default", None),
            SharedHold::Held(failure) => ("Held", Some(cause_name(*failure)?)),
            SharedHold::Recovering(failure) => ("Recovering", Some(cause_name(*failure)?)),
        };
        execute(
            db,
            "INSERT INTO shared_waits (launch, time, scope, account, state, cause) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![launch.0, at.0, scope, account, state, cause],
        )?;
    }
    u64::try_from(db.last_insert_rowid()).map_err(|error| invalid(error.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{LaunchRecord, Storage, Store};

    #[test]
    fn shared_wait_changes_at_one_time_keep_insertion_order_and_roll_back_together() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("store.sqlite");
        let mut store = Store::open(&path).unwrap();
        let launch = store
            .keep_launch(&LaunchRecord {
                at: Time(1),
                program: "test".to_string(),
                settings: None,
                flows: Vec::new(),
            })
            .unwrap();
        assert_eq!(
            store
                .keep_shared_waits(launch, Time(1), &[(WaitScope::Coverage, SharedHold::Open)])
                .unwrap(),
            1
        );
        let changes = [
            (WaitScope::Agents, SharedHold::Held(Failure::Offline)),
            (WaitScope::Agents, SharedHold::Open),
        ];
        store.open_scope().unwrap();
        assert_eq!(store.keep_shared_waits(launch, Time(2), &changes).unwrap(), 3);
        store.roll_back_scope().unwrap();
        assert_eq!(store.shared_waits().unwrap().len(), 1);
        store.open_scope().unwrap();
        store.keep_shared_waits(launch, Time(2), &changes).unwrap();
        store.commit_scope().unwrap();
        drop(store);
        let store = Store::open(&path).unwrap();
        let rows = store.shared_waits().unwrap();
        assert_eq!(
            rows[1..]
                .iter()
                .map(|row| (row.n, row.launch, row.at, row.hold))
                .collect::<Vec<_>>(),
            [
                (2, launch, Time(2), SharedHold::Held(Failure::Offline)),
                (3, launch, Time(2), SharedHold::Open),
            ]
        );
    }
}
