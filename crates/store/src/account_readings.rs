//! How each window of an account's usage stood over time, as the programs said it: kept only where it changed, so that a
//! cycle of a window can be told after it ended.

use rusqlite::{Connection, params};
use work::Time;

use crate::{Fault, cached, execute};

/// What a program said of one window of an account at one time.
#[derive(Clone, Debug, PartialEq)]
pub struct AccountReading {
    /// The account, by the name the owner gave it.
    pub account: String,
    pub window: String,
    pub time: Time,
    /// How much of it is used, from none at 0 to all at 1, where the program says.
    pub utilization: Option<f64>,
    /// When it resets, where the program says.
    pub resets: Option<Time>,
    /// How long one cycle of it is, in milliseconds, where the program says.
    pub length: Option<u64>,
    /// Whether the service refused the account's calls in it.
    pub refused: bool,
}

/// Keeps the reading of the live account of its name unless the latest kept of its window says the same or is later.
/// Nothing is kept of a name that is no account.
const KEEP: &str = "INSERT INTO account_readings (account, window, time, utilization, resets, length, refused) \
    SELECT live.n, ?2, ?3, ?4, ?5, ?6, ?7 FROM ( \
        SELECT n, what FROM accounts WHERE name = ?1 AND what IN ('Added', 'Removed') ORDER BY n DESC LIMIT 1 \
    ) live WHERE live.what = 'Added' AND NOT EXISTS ( \
        SELECT 1 FROM ( \
            SELECT time, utilization, resets, length, refused FROM account_readings \
            WHERE account = live.n AND window = ?2 ORDER BY n DESC LIMIT 1 \
        ) last WHERE last.time > ?3 \
            OR (last.utilization IS ?4 AND last.resets IS ?5 AND last.length IS ?6 AND last.refused = ?7) \
    )";

const READ: &str = "SELECT a.name, r.window, r.time, r.utilization, r.resets, r.length, r.refused \
    FROM account_readings r JOIN accounts a ON a.n = r.account WHERE r.time >= ?1 ORDER BY r.time, r.n";

pub(crate) fn keep(db: &Connection, reading: &AccountReading) -> Result<(), Fault> {
    execute(
        db,
        KEEP,
        params![
            reading.account,
            reading.window,
            reading.time.0,
            reading.utilization,
            reading.resets.map(|time| time.0),
            reading.length,
            reading.refused
        ],
    )?;
    Ok(())
}

/// The readings taken from this time on, in the order of their times.
pub(crate) fn read(db: &Connection, from: Time) -> Result<Vec<AccountReading>, Fault> {
    let mut query = cached(db, READ)?;
    let rows = query.query_map([from.0], |row| {
        Ok(AccountReading {
            account: row.get(0)?,
            window: row.get(1)?,
            time: Time(row.get(2)?),
            utilization: row.get(3)?,
            resets: row.get::<_, Option<u64>>(4)?.map(Time),
            length: row.get(5)?,
            refused: row.get(6)?,
        })
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}
