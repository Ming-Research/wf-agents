//! What the engine told an architect about a free slot and whether it owes a follow-up.

use decide::{End, Seq};
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};

use crate::{Fault, ItemNumber, WorkNumber};

/// A work the architect could let on, and the conditions that make that possible.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SlotCandidate {
    pub item: ItemNumber,
    pub pause: Seq,
    pub waits_for: Vec<(ItemNumber, End)>,
    pub dependencies: Vec<(ItemNumber, End)>,
}

/// The last notice and whether an opening after delivery still needs to be checked on acknowledgment.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SlotNotice {
    pub version: Seq,
    pub candidates: Vec<SlotCandidate>,
    pub usable: usize,
    pub deferred: bool,
}

/// Add a fact about the notice at this version of the recipient's record.
pub enum SlotNoticeChange<'a> {
    /// The notice was written with these candidates and enough slots for this many.
    Written {
        candidates: &'a [SlotCandidate],
        usable: usize,
    },
    /// Room reopened while the recipient was dealing with the notice.
    Deferred,
    /// At acknowledgment, the opening no longer needed a follow-up.
    Resolved,
}

pub(crate) fn latest(db: &Connection, work: WorkNumber) -> Result<Option<SlotNotice>, Fault> {
    let row = db
        .prepare_cached(
            "SELECT notice, candidates, usable, (SELECT max(phase) FROM slot_notices
          WHERE work = written.work AND notice = written.notice) = 1
         FROM slot_notices AS written WHERE work = ?1 AND phase = 0 ORDER BY notice DESC LIMIT 1",
        )?
        .query_row([work.0], |row| {
            Ok((Seq(row.get(0)?), row.get::<_, String>(1)?, row.get(2)?, row.get(3)?))
        })
        .optional()?;
    row.map(|(version, candidates, usable, deferred)| {
        let candidates = serde_json::from_str(&candidates).map_err(value)?;
        Ok(SlotNotice {
            version,
            candidates,
            usable,
            deferred,
        })
    })
    .transpose()
}

pub(crate) fn keep(db: &Connection, work: WorkNumber, notice: Seq, change: SlotNoticeChange<'_>) -> Result<(), Fault> {
    let (phase, candidates, usable) = match change {
        SlotNoticeChange::Written { candidates, usable } => {
            (0, Some(serde_json::to_string(candidates).map_err(value)?), Some(usable))
        }
        SlotNoticeChange::Deferred => (1, None, None),
        SlotNoticeChange::Resolved => (2, None, None),
    };
    db.prepare_cached(
        "INSERT INTO slot_notices (work, notice, phase, candidates, usable) VALUES (?1, ?2, ?3, ?4, ?5)",
    )?
    .execute(params![work.0, notice.0, phase, candidates, usable])?;
    Ok(())
}

fn value(error: serde_json::Error) -> Fault {
    Fault::Value {
        table: "slot_notices",
        message: error.to_string(),
    }
}
