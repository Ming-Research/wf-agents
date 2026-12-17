//! Ceiling edits, current readings, and provider limits that still hold after a clear.

use rusqlite::{Connection, OptionalExtension, params};

use crate::{
    AccountCeiling, CeilingAccountId, CeilingReading, Fault, ProviderRefusals, RetainedProviderLimits,
    WholeAccountState, cached, execute, tables,
};

const CURRENT: &str = "account_usage_ceilings";
const RETAINED: &str = "account_retained_provider_limits";
const READ: &str = "SELECT a.name, c.window, e.percent, c.reading, c.account, c.edit \
    FROM account_usage_ceilings c \
    LEFT JOIN accounts a ON a.n = c.account AND a.what = 'Added' \
        AND NOT EXISTS ( \
            SELECT 1 FROM accounts later \
            WHERE later.n > a.n AND later.name = a.name AND later.what IN ('Added', 'Removed') \
        ) \
    LEFT JOIN account_usage_ceiling_edits e ON e.n = c.edit AND e.account = c.account AND e.window = c.window \
        AND NOT EXISTS ( \
            SELECT 1 FROM account_usage_ceiling_edits later \
            WHERE later.n > e.n AND later.account = e.account AND later.window = e.window \
        )";

const SET: &str = r"INSERT INTO account_usage_ceilings (account, window, edit, reading) VALUES (?1, ?2, ?3, ?4)
ON CONFLICT (account, window) DO UPDATE SET edit = excluded.edit, reading = excluded.reading";
const READ_AGAIN: &str = r"UPDATE account_usage_ceilings SET reading = ?3 WHERE account = ?1 AND window = ?2";
const CLEAR: &str = r"DELETE FROM account_usage_ceilings WHERE account = ?1 AND window = ?2";
const REMOVE: &str = r"DELETE FROM account_usage_ceilings WHERE account = ?1";
const SAVE_RETAINED: &str = r"INSERT INTO account_retained_provider_limits (account, limits) VALUES (?1, ?2)
ON CONFLICT (account) DO UPDATE SET limits = excluded.limits";
const CLEAR_RETAINED: &str = r"DELETE FROM account_retained_provider_limits WHERE account = ?1";

pub(crate) fn read(db: &Connection) -> Result<Vec<(CeilingAccountId, AccountCeiling)>, Fault> {
    let mut query = cached(db, READ)?;
    let rows = query.query_map([], |row| {
        Ok((
            row.get::<_, Option<String>>(0)?,
            row.get::<_, String>(1)?,
            row.get::<_, Option<f64>>(2)?,
            row.get::<_, Option<String>>(3)?,
            row.get::<_, i64>(4)?,
            row.get::<_, i64>(5)?,
        ))
    })?;
    let mut ceilings = Vec::new();
    for row in rows {
        let (account, window, percent, reading, addition, edit) = row?;
        let Some(account) = account else {
            return Err(Fault::Value {
                table: CURRENT,
                message: format!(
                    "ceiling for window {window} refers to {addition}, which is not a live account addition"
                ),
            });
        };
        let Some(percent) = percent else {
            return Err(Fault::Value {
                table: CURRENT,
                message: format!(
                    "ceiling for {account}'s window {window} refers to edit {edit}, which is not its latest set ceiling"
                ),
            });
        };
        ceilings.push((
            CeilingAccountId(addition),
            AccountCeiling {
                account,
                window,
                percent,
                reading: reading
                    .as_deref()
                    .map(|text| tables::parse(CURRENT, text))
                    .transpose()?,
            },
        ));
    }
    Ok(ceilings)
}

pub(crate) fn set(db: &Connection, ceiling: &AccountCeiling) -> Result<CeilingAccountId, Fault> {
    let account = added(db, &ceiling.account)?;
    let edit = append(db, account, &ceiling.window, Some(ceiling.percent))?;
    let reading = ceiling
        .reading
        .as_ref()
        .map(|reading| tables::json(CURRENT, reading))
        .transpose()?;
    execute(db, SET, params![account, ceiling.window, edit, reading])?;
    Ok(CeilingAccountId(account))
}

pub(crate) fn remember(
    db: &Connection,
    account: CeilingAccountId,
    window: &str,
    reading: &CeilingReading,
) -> Result<(), Fault> {
    let encoded = tables::json(CURRENT, reading)?;
    if execute(db, READ_AGAIN, params![account.0, window, encoded])? != 1 {
        return Err(Fault::Value {
            table: CURRENT,
            message: format!("account addition {} has no current ceiling for {window}", account.0),
        });
    }
    Ok(())
}

pub(crate) fn clear(db: &Connection, account: &str, window: &str) -> Result<(), Fault> {
    let account = added(db, account)?;
    append(db, account, window, None)?;
    execute(db, CLEAR, params![account, window])?;
    Ok(())
}

pub(crate) fn retained(db: &Connection) -> Result<Vec<RetainedProviderLimits>, Fault> {
    let mut query = cached(
        db,
        "SELECT a.name, p.account, p.limits FROM account_retained_provider_limits p
         LEFT JOIN accounts a ON a.n = p.account AND a.what = 'Added'
            AND NOT EXISTS (
                SELECT 1 FROM accounts later
                WHERE later.n > a.n AND later.name = a.name AND later.what IN ('Added', 'Removed')
            )",
    )?;
    let rows = query.query_map([], |row| {
        Ok((
            row.get::<_, Option<String>>(0)?,
            row.get::<_, i64>(1)?,
            row.get::<_, String>(2)?,
        ))
    })?;
    rows.map(|row| {
        let (name, addition, encoded) = row?;
        let name = name.ok_or_else(|| Fault::Value {
            table: RETAINED,
            message: format!("retained provider limits refer to {addition}, which is not a live account addition"),
        })?;
        let refusals: ProviderRefusals = tables::parse(RETAINED, &encoded)?;
        if refusals.is_empty()
            || refusals.windows.values().any(|access| !access.refused)
            || refusals
                .whole_account
                .as_ref()
                .is_some_and(|whole| whole.state == WholeAccountState::Allowed)
        {
            return Err(Fault::Value {
                table: RETAINED,
                message: format!("retained provider limits for {name} must record a refusal"),
            });
        }
        Ok(RetainedProviderLimits {
            name,
            addition: CeilingAccountId(addition),
            refusals,
        })
    })
    .collect()
}

pub(crate) fn keep_retained(
    db: &Connection,
    account: CeilingAccountId,
    refusals: Option<&ProviderRefusals>,
) -> Result<(), Fault> {
    if let Some(refusals) = refusals {
        let encoded = tables::json(RETAINED, refusals)?;
        execute(db, SAVE_RETAINED, params![account.0, encoded])?;
    } else {
        execute(db, CLEAR_RETAINED, [account.0])?;
    }
    Ok(())
}

/// Used in the transaction that records an account's removal.
pub(crate) fn removed(db: &Connection, account: &str) -> Result<(), Fault> {
    let mut query = cached(
        db,
        "SELECT n FROM accounts WHERE name = ?1 AND what = 'Added' ORDER BY n DESC LIMIT 1",
    )?;
    if let Some(addition) = query.query_row([account], |row| row.get::<_, i64>(0)).optional()? {
        execute(db, REMOVE, [addition])?;
        execute(db, CLEAR_RETAINED, [addition])?;
    }
    Ok(())
}

fn added(db: &Connection, account: &str) -> Result<i64, Fault> {
    let mut query = cached(
        db,
        "SELECT n FROM (
        SELECT n, what FROM accounts WHERE name = ?1 AND what IN ('Added', 'Removed') ORDER BY n DESC LIMIT 1
    ) WHERE what = 'Added'",
    )?;
    query
        .query_row([account], |row| row.get(0))
        .optional()?
        .ok_or_else(|| Fault::Value {
            table: CURRENT,
            message: format!("there is no live account named {account}"),
        })
}

fn append(db: &Connection, account: i64, window: &str, percent: Option<f64>) -> Result<i64, Fault> {
    execute(
        db,
        "INSERT INTO account_usage_ceiling_edits (account, window, percent) VALUES (?1, ?2, ?3)",
        params![account, window, percent],
    )?;
    Ok(db.last_insert_rowid())
}
