//! The talk between the owner and the architect in each item: what each said to the other, a message at a time, whether
//! or not the item's work goes on. It is the owner's and the architect's alone: no cell reads it, no agent is given it,
//! and the schema hides its table from the agents' queries.
//!
//! A message is numbered within its item, counting from one, and says who said it and how far into the item's talk they
//! had read when they said it (`after`): it answers the other's messages numbered `after` or lower, and each of the
//! other's messages numbered higher, said between their reading and their saying, stays unanswered. What is
//! unanswered is worked out of the messages alone, so that no message is taken for answered that its answerer had not
//! read (principle `nothing-passes-for-normal`).
//!
//! The rows are only added to (decision `tables-only-added-to`) and are read and added to through a connection of
//! their own beside the engine's turn, as the observations are. A connection is opened for each call, on a file the
//! store has opened already, so the schema is at its version; it waits for a lock another connection holds rather than
//! failing.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

use rusqlite::{Connection, OptionalExtension, TransactionBehavior, params};
use work::Time;

use crate::{Fault, ItemNumber, SCHEMA_VERSION};

/// How long a write waits for a lock another connection holds.
const WAIT: Duration = Duration::from_secs(10);

/// Who says something in a talk.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Who {
    Owner,
    Architect,
}

impl Who {
    /// The one the other side of the talk is.
    pub fn other(self) -> Who {
        match self {
            Who::Owner => Who::Architect,
            Who::Architect => Who::Owner,
        }
    }

    /// How the table writes it.
    fn kept(self) -> &'static str {
        match self {
            Who::Owner => "Owner",
            Who::Architect => "Architect",
        }
    }

    fn of(kept: &str) -> Result<Who, Fault> {
        match kept {
            "Owner" => Ok(Who::Owner),
            "Architect" => Ok(Who::Architect),
            other => Err(Fault::Value {
                table: "item_talk",
                message: format!("{other:?} is neither the owner nor the architect"),
            }),
        }
    }
}

/// A message of a talk, with whether the other side has answered it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Message {
    /// Its number within the item's talk, counting from one.
    pub n: u64,
    pub at: Time,
    pub who: Who,
    /// How far into the talk the one who said it had read: the other's messages up to this number are answered by it.
    pub after: u64,
    pub text: String,
    /// Whether a message of the other side has answered it, as that side had read the talk.
    pub answered: bool,
}

/// What one side has said that the other has not answered.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Unanswered {
    /// How many of their messages are unanswered.
    pub count: u64,
    /// When the oldest of them was said.
    pub first: Time,
    /// When the newest of them was said.
    pub last: Time,
}

/// How an item's talk stands: how long it is, who spoke last and when, and what each side has said that the other has
/// not answered.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TalkStanding {
    pub item: ItemNumber,
    pub messages: u64,
    pub last_at: Time,
    pub last_who: Who,
    /// What the owner said that the architect has not answered.
    pub owner: Option<Unanswered>,
    /// What the architect said that the owner has not answered.
    pub architect: Option<Unanswered>,
}

/// An item's talk standing, with the item's title as it stands and the project it belongs to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TalkListed {
    pub standing: TalkStanding,
    pub title: String,
    pub project: Option<String>,
}

/// An item's talk, whole, with the item's title as it stands and the project it belongs to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Talk {
    pub item: ItemNumber,
    pub title: String,
    pub project: Option<String>,
    pub messages: Vec<Message>,
}

/// Why a message is refused.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TalkRefusal {
    /// There is no item of this number.
    NoSuchItem(ItemNumber),
    /// The message says nothing.
    Blank,
    /// The message says it was said after reading further into the talk than the talk goes.
    ReadTooFar { after: u64, latest: u64 },
}

/// The talks of the installation's items, read and added to through connections of their own to the store's file.
#[derive(Clone, Debug)]
pub struct Talks {
    path: PathBuf,
}

/// A row of the table: the message's number, when it was said, who said it and how far it had read.
type Row = (u64, Time, Who, u64);

/// How far into the talk the other side's messages had read, the furthest of them: the messages of this side numbered
/// this or lower are answered, and none is where the other side has said nothing.
fn covered(rows: &[Row], who: Who) -> u64 {
    (rows.iter())
        .filter(|(_, _, by, _)| *by == who.other())
        .map(|(_, _, _, after)| *after)
        .max()
        .unwrap_or(0)
}

/// The messages of one side that the other has not answered: those numbered higher than the furthest any of the
/// other's messages had read.
fn unanswered(rows: &[Row], who: Who) -> Option<Unanswered> {
    let answered = covered(rows, who);
    let said: Vec<Time> = (rows.iter())
        .filter(|(n, _, by, _)| *by == who && *n > answered)
        .map(|(_, at, _, _)| *at)
        .collect();
    Some(Unanswered {
        count: said.len() as u64,
        first: *said.iter().min()?,
        last: *said.iter().max()?,
    })
}

/// How a talk of these messages, the first being the oldest, stands.
fn standing_of(item: ItemNumber, rows: &[Row]) -> Option<TalkStanding> {
    let last = rows.last()?;
    Some(TalkStanding {
        item,
        messages: rows.len() as u64,
        last_at: last.1,
        last_who: last.2,
        owner: unanswered(rows, Who::Owner),
        architect: unanswered(rows, Who::Architect),
    })
}

/// Every row of the table, the messages of each item in the order they were said.
fn rows(db: &Connection) -> Result<BTreeMap<u64, Vec<Row>>, Fault> {
    let mut found: BTreeMap<u64, Vec<Row>> = BTreeMap::new();
    let mut query = db.prepare("SELECT item, n, at, who, after FROM item_talk ORDER BY item, n")?;
    let rows = query.query_map([], |row| {
        Ok((
            row.get::<_, u64>(0)?,
            row.get::<_, u64>(1)?,
            row.get::<_, u64>(2)?,
            row.get::<_, String>(3)?,
            row.get::<_, u64>(4)?,
        ))
    })?;
    for row in rows {
        let (item, n, at, who, after) = row?;
        found
            .entry(item)
            .or_default()
            .push((n, Time(at), Who::of(&who)?, after));
    }
    Ok(found)
}

impl Talks {
    /// Opens the store's file for the talks. The file is the store's: one that is not at this version of the schema is
    /// refused.
    pub fn open(path: impl AsRef<Path>) -> Result<Talks, Fault> {
        let talks = Talks {
            path: path.as_ref().to_path_buf(),
        };
        let db = talks.connect()?;
        let found: Option<u32> = db
            .query_row("SELECT version FROM schema_version", [], |row| row.get(0))
            .optional()?;
        if found != Some(SCHEMA_VERSION) {
            return Err(Fault::Schema {
                found,
                expected: SCHEMA_VERSION,
            });
        }
        Ok(talks)
    }

    /// A connection of its own to the file.
    fn connect(&self) -> Result<Connection, Fault> {
        let db = Connection::open(&self.path)?;
        db.busy_timeout(WAIT)?;
        db.pragma_update(None, "foreign_keys", "ON")?;
        Ok(db)
    }

    /// How each item's talk stands, for the items that have one, in the order of their numbers.
    pub fn standing(&self) -> Result<Vec<TalkStanding>, Fault> {
        let db = self.connect()?;
        Ok(rows(&db)?
            .into_iter()
            .filter_map(|(item, rows)| standing_of(ItemNumber(item), &rows))
            .collect())
    }

    /// How each item's talk stands, with the item's title and project, for the items that have one, in the order of
    /// their numbers. Only the rows of the items that have a talk are read of the items.
    pub fn listed(&self) -> Result<Vec<TalkListed>, Fault> {
        let db = self.connect()?;
        let talks = rows(&db)?;
        let numbers: Vec<u64> = talks.keys().copied().collect();
        let items: BTreeMap<ItemNumber, (String, Option<String>)> = (crate::items::items_of(&db, Some(&numbers))?
            .into_iter())
        .map(|item| (item.number, (item.title, item.project)))
        .collect();
        let mut listed = Vec::new();
        for (item, rows) in talks {
            let number = ItemNumber(item);
            let (Some(standing), Some((title, project))) = (standing_of(number, &rows), items.get(&number)) else {
                continue;
            };
            listed.push(TalkListed {
                standing,
                title: title.clone(),
                project: project.clone(),
            });
        }
        Ok(listed)
    }

    /// An item's talk, whole; none where there is no item of this number. An item with no message has a talk of none.
    pub fn whole(&self, item: ItemNumber) -> Result<Option<Talk>, Fault> {
        let db = self.connect()?;
        let Some(found) = crate::items::items_of(&db, Some(&[item.0]))?.into_iter().next() else {
            return Ok(None);
        };
        let mut query = db.prepare("SELECT n, at, who, after, text FROM item_talk WHERE item = ?1 ORDER BY n")?;
        let kept = query.query_map(params![item.0], |row| {
            Ok((
                row.get::<_, u64>(0)?,
                row.get::<_, u64>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, u64>(3)?,
                row.get::<_, String>(4)?,
            ))
        })?;
        let mut said = Vec::new();
        for row in kept {
            let (n, at, who, after, text) = row?;
            said.push(((n, Time(at), Who::of(&who)?, after), text));
        }
        let rows: Vec<Row> = said.iter().map(|(row, _)| *row).collect();
        let (owner, architect) = (covered(&rows, Who::Owner), covered(&rows, Who::Architect));
        let messages = said
            .into_iter()
            .map(|((n, at, who, after), text)| {
                let answered = match who {
                    Who::Owner => owner,
                    Who::Architect => architect,
                };
                Message {
                    n,
                    at,
                    who,
                    after,
                    text,
                    answered: n <= answered,
                }
            })
            .collect();
        Ok(Some(Talk {
            item,
            title: found.title,
            project: found.project,
            messages,
        }))
    }

    /// Adds a message to an item's talk, said at this time by this one, who had read the talk up to the message
    /// numbered `after`: it has the next number. A message is refused where there is no such item, where it says nothing,
    /// and where `after` is more than the messages there are; nothing is then kept.
    pub fn say(
        &self,
        item: ItemNumber,
        who: Who,
        after: u64,
        text: &str,
        at: Time,
    ) -> Result<Result<u64, TalkRefusal>, Fault> {
        if text.trim().is_empty() {
            return Ok(Err(TalkRefusal::Blank));
        }
        // The store numbers items within what its integer column holds: a number past that is no item, as it is where
        // an item's talk is read.
        if item.0 > i64::MAX as u64 {
            return Ok(Err(TalkRefusal::NoSuchItem(item)));
        }
        let mut db = self.connect()?;
        let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let there: Option<u64> = tx
            .query_row("SELECT number FROM items WHERE number = ?1", params![item.0], |row| {
                row.get(0)
            })
            .optional()?;
        if there.is_none() {
            return Ok(Err(TalkRefusal::NoSuchItem(item)));
        }
        let latest: u64 = tx.query_row(
            "SELECT COALESCE(MAX(n), 0) FROM item_talk WHERE item = ?1",
            params![item.0],
            |row| row.get(0),
        )?;
        if after > latest {
            return Ok(Err(TalkRefusal::ReadTooFar { after, latest }));
        }
        let n = latest + 1;
        tx.execute(
            "INSERT INTO item_talk (item, n, at, who, after, text) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![item.0, n, at.0, who.kept(), after, text],
        )?;
        tx.commit()?;
        Ok(Ok(n))
    }
}
