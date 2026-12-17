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
//! Each message is an entry of the item's work, at a place of its own in the order of what happened to it (crate
//! `work`, module `talk`): the engine's loop adds it as it adds every entry, and the store keeps it with the work
//! ([`crate::Storage::save`]). The rows are only added to (decision `tables-only-added-to`), and are read here through a
//! connection of their own beside the engine's turn, as the observations are. A connection is opened for each call, on
//! a file the store has opened already, so its migrations are done; it waits for a lock another connection holds
//! rather than failing.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use rusqlite::{Connection, OptionalExtension, Statement, params};
use work::talk::ItemQuestion;
use work::{Actor, Time};

pub use work::talk::Who;

use crate::{Fault, ItemNumber, WorkNumber};

/// How the table writes who said a message.
pub(crate) fn kept(who: Who) -> &'static str {
    match who {
        Who::Owner => "Owner",
        Who::Architect => "Architect",
    }
}

/// Who said a message, as the table writes it.
pub(crate) fn who_of(kept: &str) -> Result<Who, Fault> {
    match kept {
        "Owner" => Ok(Who::Owner),
        "Architect" => Ok(Who::Architect),
        other => Err(Fault::Value {
            table: "item_talk",
            message: format!("{other:?} is neither the owner nor the architect"),
        }),
    }
}

/// A message of a talk, with whether the other side has answered it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Message {
    /// Its number within the item's talk, counting from one.
    pub n: u64,
    pub at: Time,
    pub who: Who,
    pub actor: Option<Actor>,
    /// How far into the talk the one who said it had read: the other's messages up to this number are answered by it.
    pub after: u64,
    pub text: String,
    /// Whether a message of the other side has answered it, as that side had read the talk.
    pub answered: bool,
    pub question: Option<ItemQuestion>,
    pub option: Option<u64>,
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
    pub last_actor: Option<Actor>,
}

/// A page of an item's talk, with the item's title as it stands and the project it belongs to: the messages asked for,
/// how many the talk holds and how far each side's messages are answered, so that a page read earlier can be marked
/// answered by a later one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Talk {
    pub item: ItemNumber,
    pub title: String,
    pub project: Option<String>,
    /// The number of the talk's latest message, which is how many it holds, the messages being numbered from one with
    /// no gap; none, 0.
    pub latest: u64,
    pub answered: Answered,
    /// The messages asked for, in the order they were said.
    pub messages: Vec<Message>,
}

/// How far each side's messages are answered: those numbered this or lower, as the other side had read the talk at the
/// furthest; none, 0.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Answered {
    pub owner: u64,
    pub architect: u64,
}

impl Answered {
    /// How far the messages of this side are answered.
    pub fn of(&self, who: Who) -> u64 {
        match who {
            Who::Owner => self.owner,
            Who::Architect => self.architect,
        }
    }
}

/// The talks of the installation's items, read through connections of their own to the store's file.
#[derive(Clone, Debug)]
pub struct Talks {
    path: PathBuf,
}

/// The items that have a talk, in the order of their numbers: from the lowest, each next one found in the table's index
/// of items, so that no message is read.
const TALKED_ITEMS: &str = "WITH RECURSIVE talked(item) AS (
    SELECT MIN(item) FROM item_talk
    UNION ALL
    SELECT (SELECT MIN(item) FROM item_talk WHERE item > talked.item) FROM talked WHERE talked.item IS NOT NULL
) SELECT item FROM talked WHERE item IS NOT NULL";

/// The item's latest message: its number, when it was said and who said it.
const LATEST: &str = "SELECT n, at, who FROM item_talk WHERE item = ?1 ORDER BY n DESC LIMIT 1";

/// How far into the item's talk one side's messages had read, the furthest of them, by the index of what each side
/// read (`item_talk_read`): none where the side said nothing.
const FURTHEST: &str = "SELECT MAX(after) FROM item_talk WHERE item = ?1 AND who = ?2";

/// The item's messages numbered past this, in the order they were said: what is said after the furthest read of a side.
const AFTER: &str = "SELECT n, at, who FROM item_talk WHERE item = ?1 AND n > ?2 AND question IS NULL ORDER BY n";

/// The latest messages of the item numbered below this, at most so many, the latest first.
const PAGE: &str = "SELECT n, at, who, after, text, place, question,
    (SELECT option FROM item_talk_answers WHERE work = ?4 AND message = item_talk.n
     AND version = json_extract(item_talk.question, '$.version'))
    FROM item_talk WHERE item = ?1 AND n < ?2 ORDER BY n DESC LIMIT ?3";

const PLACE: &str = "SELECT place FROM item_talk WHERE item = ?1 AND n = ?2";

/// The item's work, by the index of works by item: whose entries its messages are.
const WORK_OF: &str = "SELECT number FROM works WHERE item = ?1";

/// Like `Work::acted_for`, find the moment that owns the entry before looking for an act at its start.
const ACTOR_AT: &str = "SELECT by FROM acted WHERE work = ?1 AND place = (
    SELECT place FROM moments WHERE work = ?1 AND place <= ?2 ORDER BY place DESC LIMIT 1
)";

fn actor_at(query: &mut Statement<'_>, work: WorkNumber, place: u64) -> Result<Option<Actor>, Fault> {
    let by: Option<String> = query.query_row(params![work.0, place], |row| row.get(0)).optional()?;
    by.as_deref().map(|by| crate::tables::parse("acted", by)).transpose()
}

/// What the item's message of this number says.
const MESSAGE: &str = "SELECT text FROM item_talk WHERE item = ?1 AND n = ?2";

/// A number as SQLite takes it: one past the largest SQLite holds is taken as that largest, which no message's number
/// reaches.
fn sql(n: u64) -> i64 {
    // default: a number past SQLite's largest is taken as the largest, which no message is numbered at or past.
    i64::try_from(n).unwrap_or(i64::MAX)
}

/// How far into the item's talk the messages of this side had read, the furthest of them; none, 0.
fn furthest(db: &Connection, item: u64, who: Who) -> Result<u64, Fault> {
    let read: Option<u64> = db.query_row(FURTHEST, params![sql(item), kept(who)], |row| row.get(0))?;
    // default: where the side has said nothing it has read nothing, so 0; the doc says so.
    Ok(read.unwrap_or(0))
}

/// How far each side's messages in the item's talk are answered.
fn answered(db: &Connection, item: u64) -> Result<Answered, Fault> {
    Ok(Answered {
        owner: furthest(db, item, Who::Architect)?,
        architect: furthest(db, item, Who::Owner)?,
    })
}

/// The messages of one side that the other has not answered, out of the messages said after the furthest read of
/// either side: those of this side numbered past how far they are answered.
fn unanswered(after: &[(u64, Time, Who)], who: Who, answered: u64) -> Option<Unanswered> {
    let said: Vec<Time> = (after.iter())
        .filter(|(n, _, by)| *by == who && *n > answered)
        .map(|(_, at, _)| *at)
        .collect();
    Some(Unanswered {
        count: said.len() as u64,
        first: *said.iter().min()?,
        last: *said.iter().max()?,
    })
}

/// How the item's talk stands, none where it has no message: read from its latest message, how far each side had read
/// and the messages said after the nearer of the two, so that no message both sides had read is read.
fn standing_at(db: &Connection, item: u64) -> Result<Option<TalkStanding>, Fault> {
    let latest = db
        .query_row(LATEST, params![sql(item)], |row| {
            Ok((row.get::<_, u64>(0)?, row.get::<_, u64>(1)?, row.get::<_, String>(2)?))
        })
        .optional()?;
    let Some((n, at, who)) = latest else {
        return Ok(None);
    };
    let answered = answered(db, item)?;
    let mut query = db.prepare(AFTER)?;
    let rows = query.query_map(params![sql(item), sql(answered.owner.min(answered.architect))], |row| {
        Ok((row.get::<_, u64>(0)?, row.get::<_, u64>(1)?, row.get::<_, String>(2)?))
    })?;
    let mut after = Vec::new();
    for row in rows {
        let (n, at, who) = row?;
        after.push((n, Time(at), who_of(&who)?));
    }
    Ok(Some(TalkStanding {
        item: ItemNumber(item),
        messages: n,
        last_at: Time(at),
        last_who: who_of(&who)?,
        owner: unanswered(&after, Who::Owner, answered.owner),
        architect: unanswered(&after, Who::Architect, answered.architect),
    }))
}

/// How each item's talk stands, for the items that have one, in the order of their numbers.
fn standings(db: &Connection) -> Result<Vec<TalkStanding>, Fault> {
    let mut query = db.prepare(TALKED_ITEMS)?;
    let items = query.query_map([], |row| row.get::<_, u64>(0))?;
    let mut found = Vec::new();
    for item in items {
        if let Some(standing) = standing_at(db, item?)? {
            found.push(standing);
        }
    }
    Ok(found)
}

impl Talks {
    /// Opens the store's file for the talks. The file is the store's: one whose migrations done are not the
    /// program's is refused.
    pub fn open(path: impl AsRef<Path>) -> Result<Talks, Fault> {
        let talks = Talks {
            path: path.as_ref().to_path_buf(),
        };
        let db = talks.connect()?;
        crate::migrate::check_current(&db)?;
        Ok(talks)
    }

    /// A connection of its own to the file ([`crate::connect`]).
    fn connect(&self) -> Result<Connection, Fault> {
        crate::connect(&self.path)
    }

    /// How each item's talk stands, for the items that have one, in the order of their numbers, read in one transaction,
    /// so that a message said between two of its queries is not read in part.
    pub fn standing(&self) -> Result<Vec<TalkStanding>, Fault> {
        let mut db = self.connect()?;
        let read = db.transaction()?;
        standings(&read)
    }

    /// How each selected item's talk stands, with its title, project and last speaker, in the order of their numbers.
    /// The selected works are keyed by item. The talks and their acts are read in one transaction.
    pub fn listed(&self, works: &BTreeMap<ItemNumber, WorkNumber>) -> Result<Vec<TalkListed>, Fault> {
        let mut db = self.connect()?;
        let db = db.transaction()?;
        let talks: Vec<_> = standings(&db)?
            .into_iter()
            .filter_map(|standing| Some((*works.get(&standing.item)?, standing)))
            .collect();
        let numbers: Vec<u64> = talks.iter().map(|(_, standing)| standing.item.0).collect();
        let items: BTreeMap<ItemNumber, (String, Option<String>)> = (crate::items::items_of(&db, Some(&numbers))?
            .into_iter())
        .map(|item| (item.number, (item.title, item.project)))
        .collect();
        let mut listed = Vec::new();
        let mut place = db.prepare(PLACE)?;
        let mut actor = db.prepare(ACTOR_AT)?;
        for (work, standing) in talks {
            let Some((title, project)) = items.get(&standing.item) else {
                let item = standing.item.0;
                return Err(Fault::Value {
                    table: "item_talk",
                    message: format!("the talk of item {item} is of an item the store does not hold"),
                });
            };
            let last = place.query_row(params![standing.item.0, standing.messages], |row| row.get(0))?;
            listed.push(TalkListed {
                standing,
                title: title.clone(),
                project: project.clone(),
                last_actor: actor_at(&mut actor, work, last)?,
            });
        }
        Ok(listed)
    }

    /// What each of these messages says, by its item and its number in the item's talk, read in one transaction; a
    /// message the talk does not hold is left out.
    pub fn messages(&self, asked: &[(ItemNumber, u64)]) -> Result<BTreeMap<(ItemNumber, u64), String>, Fault> {
        let mut db = self.connect()?;
        let db = db.transaction()?;
        let mut query = db.prepare(MESSAGE)?;
        let mut found = BTreeMap::new();
        for (item, n) in asked {
            let text: Option<String> = query
                .query_row(params![sql(item.0), sql(*n)], |row| row.get(0))
                .optional()?;
            if let Some(text) = text {
                found.insert((*item, *n), text);
            }
        }
        Ok(found)
    }

    /// A page of an item's talk: its latest messages numbered below `before` (all where none), at most `count` of them,
    /// in the order they were said, each with who said it as the item's work kept it; none where there is no item of
    /// this number. An item with no message has a talk of none. It is read in one transaction, the item's work found in
    /// it, so that how far each side is answered and the page agree and no engine takes part in the read.
    pub fn part(&self, item: ItemNumber, before: Option<u64>, count: u64) -> Result<Option<Talk>, Fault> {
        let mut db = self.connect()?;
        let db = db.transaction()?;
        let Some(found) = crate::items::items_of(&db, Some(&[item.0]))?.into_iter().next() else {
            return Ok(None);
        };
        let work: Option<u64> = db
            .query_row(WORK_OF, params![sql(item.0)], |row| row.get(0))
            .optional()?;
        let Some(work) = work.map(WorkNumber) else {
            return Err(Fault::Value {
                table: "works",
                message: format!("the item {item} has no work"),
            });
        };
        let latest: Option<u64> = db
            .query_row(LATEST, params![sql(item.0)], |row| row.get(0))
            .optional()?;
        let answered = answered(&db, item.0)?;
        let mut query = db.prepare(PAGE)?;
        let mut actor = db.prepare(ACTOR_AT)?;
        // default: with no `before` the page is of the latest messages, which no number reaches past.
        let below = before.map_or(i64::MAX, sql);
        let kept = query.query_map(params![sql(item.0), below, sql(count), work.0], |row| {
            Ok((
                row.get::<_, u64>(0)?,
                row.get::<_, u64>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, u64>(3)?,
                row.get::<_, String>(4)?,
                row.get::<_, u64>(5)?,
                row.get::<_, Option<String>>(6)?,
                row.get::<_, Option<u64>>(7)?,
            ))
        })?;
        let mut messages = Vec::new();
        for row in kept {
            let (n, at, who, after, text, place, question, option) = row?;
            let who = who_of(&who)?;
            let question = question
                .as_deref()
                .map(|text| crate::tables::parse("item_talk", text))
                .transpose()?;
            messages.push(Message {
                n,
                at: Time(at),
                who,
                actor: actor_at(&mut actor, work, place)?,
                after,
                text,
                answered: if question.is_some() {
                    option.is_some()
                } else {
                    n <= answered.of(who)
                },
                question,
                option,
            });
        }
        messages.reverse();
        Ok(Some(Talk {
            item,
            title: found.title,
            project: found.project,
            // default: a talk with no message has latest number 0, documented as none.
            latest: latest.unwrap_or(0),
            answered,
            messages,
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What SQLite plans for a query on the schema: each step of the plan, in words.
    fn plan(query: &str) -> Vec<String> {
        let db = Connection::open_in_memory().expect("a database in memory");
        db.execute_batch(crate::SCHEMA).expect("the schema is made");
        let mut asked = db
            .prepare(&format!("EXPLAIN QUERY PLAN {query}"))
            .expect("the plan is asked for");
        // The plan is asked for with no value bound to the query's parameters: it does not depend on them.
        let mut rows = asked.raw_query();
        let mut steps = Vec::new();
        while let Some(row) = rows.next().expect("the plan is read") {
            steps.push(row.get::<_, String>(3).expect("a step of the plan"));
        }
        steps
    }

    // Each read of a talk finds its rows by an index of the table, never by reading the table through: what `wait`,
    // `talks` and the page read of the talks then does not grow with what was said in them. Fails where a query reads
    // the whole table, as the reading of every row did, or where the index of what each side read is missing, which
    // makes the furthest read of a side read all its messages.
    #[test]
    fn every_read_of_a_talk_searches_an_index_and_reads_no_table_through() {
        for query in [TALKED_ITEMS, LATEST, FURTHEST, AFTER, PAGE, MESSAGE, PLACE] {
            let steps = plan(query);
            assert!(
                steps.iter().any(|step| step.starts_with("SEARCH item_talk")),
                "{query} searches the table: {steps:?}"
            );
            assert!(
                !steps.iter().any(|step| step.starts_with("SCAN item_talk")),
                "{query} reads no table through: {steps:?}"
            );
        }
        assert!(
            plan(FURTHEST).iter().any(|step| step.contains("item_talk_read")),
            "the furthest read of a side is found by the index of what each side read"
        );
    }

    // The work a page's messages belong to is found by the index of works by item, not by reading the works through.
    #[test]
    fn the_work_of_a_talk_is_found_by_the_index_of_works_by_item() {
        let steps = plan(WORK_OF);
        assert!(
            steps
                .iter()
                .any(|step| step.starts_with("SEARCH works") && step.contains("works_by_item")),
            "{steps:?}"
        );
        assert!(!steps.iter().any(|step| step.starts_with("SCAN works")), "{steps:?}");
    }

    #[test]
    fn a_talk_author_seeks_to_the_moment_and_its_act() {
        let steps = plan(ACTOR_AT);
        for table in ["moments", "acted"] {
            assert!(
                steps.iter().any(|step| step.starts_with(&format!("SEARCH {table}"))),
                "{steps:?}"
            );
            assert!(
                !steps.iter().any(|step| step.starts_with(&format!("SCAN {table}"))),
                "{steps:?}"
            );
        }
        assert!(!steps.iter().any(|step| step.contains("TEMP B-TREE")), "{steps:?}");
    }
}
