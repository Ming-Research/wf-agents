//! The messages between the overseer and each project's architect: a request an architect makes of the overseer with
//! the act `tell`, kept with the batch that makes it, and the overseer's words to the architect, said as having read
//! the project's messages up to one of them. The overseer is the session outside the engine that does for the projects'
//! architects what they cannot.
//!
//! A message is numbered within its project, counting from one. What is unanswered is worked out of the messages alone:
//! the requests numbered past the furthest the overseer's words had read, so that no request is taken for answered that
//! the overseer had not read (principle `nothing-passes-for-normal`). It is read through the index of how far the
//! overseer had read (`overseer_messages_read`) and the messages after that, never every message: the messages grow for
//! as long as the projects run, and `wait` reads how they stand each time it looks.
//!
//! A request is kept in the scope of the store that keeps the batch that makes it
//! ([`crate::Storage::keep_overseer_request`]). The rows are only added to (decision `tables-only-added-to`), and are
//! read here through a connection of their own beside the engine's turn, as the talks are.

use std::path::{Path, PathBuf};

use rusqlite::{Connection, params};
use work::{Actor, Time};

use crate::{Fault, Unanswered, WorkNumber, execute};

/// The table, as a fault names it.
const TABLE: &str = "overseer_messages";

/// How the table writes the side of a request, and of the overseer's words.
const SIDE_ARCHITECT: &str = "Architect";
const SIDE_OVERSEER: &str = "Overseer";

/// Keeps a request as the project's next message.
const KEEP_REQUEST: &str = "INSERT INTO overseer_messages (project, n, at, who, by, after, text) VALUES \
     (?1, (SELECT COALESCE(MAX(n), 0) + 1 FROM overseer_messages WHERE project = ?1), ?2, 'Architect', ?3, NULL, ?4)";

/// Keeps the overseer's words as the project's message of this number, the latest it had read given.
const KEEP_WORDS: &str = "INSERT INTO overseer_messages (project, n, at, who, by, after, text) VALUES \
     (?1, ?2, ?3, 'Overseer', ?4, ?5, ?6)";

/// Each project that has a message, in the order of their names, found a project at a time by the primary key, so that
/// the messages of a project are not read to find the next.
const PROJECTS: &str = "WITH RECURSIVE named(project) AS (
    SELECT MIN(project) FROM overseer_messages
    UNION ALL
    SELECT (SELECT MIN(project) FROM overseer_messages WHERE project > named.project) FROM named
        WHERE named.project IS NOT NULL
) SELECT project FROM named WHERE project IS NOT NULL";

/// The number of the project's latest message.
const LATEST: &str = "SELECT MAX(n) FROM overseer_messages WHERE project = ?1";

/// How far the overseer had read the project's messages, the furthest of its words, by the index of how far it read:
/// none where it has said nothing.
const FURTHEST: &str = "SELECT MAX(after) FROM overseer_messages WHERE project = ?1 AND who = 'Overseer'";

/// Of the project's requests numbered past this, those the overseer has not answered: how many, when the oldest and
/// the newest were made, and the newest's number. The messages are searched by their number alone, and the side is
/// told apart among those read, so that no message the overseer had read is read: searched by the side, they would be
/// every request the project ever made.
const AFTER: &str = "SELECT COUNT(CASE WHEN who = 'Architect' THEN 1 END), \
     MIN(CASE WHEN who = 'Architect' THEN at END), MAX(CASE WHEN who = 'Architect' THEN at END), \
     MAX(CASE WHEN who = 'Architect' THEN n END) FROM overseer_messages WHERE project = ?1 AND n > ?2";

/// Who made the project's message of this number.
const MADE_BY: &str = "SELECT by FROM overseer_messages WHERE project = ?1 AND n = ?2";

/// The latest messages of the project numbered below this, at most so many, the latest first.
const PAGE: &str = "SELECT n, at, who, by, after, text FROM overseer_messages WHERE project = ?1 AND n < ?2 \
     ORDER BY n DESC LIMIT ?3";

/// A number as SQLite takes it: one past the largest SQLite holds is taken as that largest, which no message's number
/// reaches.
fn sql(n: u64) -> i64 {
    // default: a number past SQLite's largest is taken as the largest, which no message is numbered at or past.
    i64::try_from(n).unwrap_or(i64::MAX)
}

/// Who made a message, as the table writes it.
fn by_of(kept: &str) -> Result<Actor, Fault> {
    serde_json::from_str(kept).map_err(|e| Fault::Value {
        table: TABLE,
        message: e.to_string(),
    })
}

/// Keeps a request the architect `by` makes of the overseer at `at`, these words, as its project's next message, in
/// the transaction of the connection. Refused where `by` is no project's architect: an architect alone asks the
/// overseer, by the act `tell`.
pub(crate) fn keep_request(db: &Connection, by: &Actor, text: &str, at: Time) -> Result<(), Fault> {
    let Actor::Architect { project, .. } = by else {
        return Err(Fault::Value {
            table: TABLE,
            message: format!("a request of the overseer is made by a project's architect, and not by {by:?}"),
        });
    };
    let kept = serde_json::to_string(by).map_err(|e| Fault::Value {
        table: TABLE,
        message: e.to_string(),
    })?;
    execute(db, KEEP_REQUEST, params![project, sql(at.0), kept, text])?;
    Ok(())
}

/// The overseer's words said as having read more of a project's messages than there are: the latest it said it read,
/// and the latest the project has.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PastLatest {
    pub after: u64,
    pub latest: u64,
}

/// Keeps the overseer's words to the architect of the project, said by `by` at `at` as having read the project's
/// messages up to `after`, as the project's next message, in the transaction of the connection, and gives its number.
/// Refused, nothing being kept, where `after` is past the project's latest message: the overseer cannot have read it.
pub(crate) fn keep_words(
    db: &Connection,
    (project, by): (&str, &Actor),
    after: u64,
    text: &str,
    at: Time,
) -> Result<Result<u64, PastLatest>, Fault> {
    let latest: Option<u64> = db.query_row(LATEST, params![project], |row| row.get(0))?;
    // default: a project with no message has read none, so its latest is 0, which only `after` 0 reaches.
    let latest = latest.unwrap_or(0);
    if after > latest {
        return Ok(Err(PastLatest { after, latest }));
    }
    let kept = serde_json::to_string(by).map_err(|e| Fault::Value {
        table: TABLE,
        message: e.to_string(),
    })?;
    let n = latest + 1;
    execute(
        db,
        KEEP_WORDS,
        params![project, sql(n), sql(at.0), kept, sql(after), text],
    )?;
    Ok(Ok(n))
}

/// Which side said a message.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OverseerSide {
    /// The project's architect, which asked the overseer.
    Architect,
    /// The overseer.
    Overseer,
}

fn side_of(kept: &str) -> Result<OverseerSide, Fault> {
    match kept {
        SIDE_ARCHITECT => Ok(OverseerSide::Architect),
        SIDE_OVERSEER => Ok(OverseerSide::Overseer),
        other => Err(Fault::Value {
            table: TABLE,
            message: format!("{other:?} is neither the architect nor the overseer"),
        }),
    }
}

/// A message between the overseer and a project's architect, with whether the overseer has answered it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OverseerMessage {
    /// Its number within the project, counting from one.
    pub n: u64,
    pub at: Time,
    pub side: OverseerSide,
    /// Who made it: the architect of the project with its work, run and call, or the session that said the overseer's
    /// words.
    pub by: Actor,
    /// Of the overseer's words, the latest message of the project it had read; none of a request.
    pub after: Option<u64>,
    pub text: String,
    /// Of a request, whether words of the overseer's said after reading it have answered it; of the overseer's words,
    /// true.
    pub answered: bool,
}

/// A page of a project's messages: those asked for, the latest first, how many the project has, and up to which the
/// overseer has read them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OverseerPage {
    pub messages: Vec<OverseerMessage>,
    /// The number of the project's latest message; none, 0.
    pub count: u64,
    /// The furthest the overseer had read; none, 0.
    pub read: u64,
}

/// How a project's messages stand: how many there are, and the requests the overseer has not answered, with the work
/// that made the newest of them, the architect's.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OverseerStanding {
    pub project: String,
    /// The number of the project's latest message.
    pub messages: u64,
    /// The requests numbered past the furthest the overseer had read; none where it has read every one.
    pub requests: Option<Unanswered>,
    /// The work that made the newest unanswered request; none where every request is answered.
    pub asking: Option<WorkNumber>,
}

/// How far the overseer had read the project's messages; none, 0.
fn furthest(db: &Connection, project: &str) -> Result<u64, Fault> {
    let read: Option<u64> = db.query_row(FURTHEST, params![project], |row| row.get(0))?;
    // default: where the overseer has said nothing it has read nothing, so 0; the doc says so.
    Ok(read.unwrap_or(0))
}

/// How the project's messages stand, none where it has none: read from its latest message, how far the overseer had
/// read, and the requests after that, so that no request it had read is read.
fn standing_of(db: &Connection, project: &str) -> Result<Option<OverseerStanding>, Fault> {
    let latest: Option<u64> = db.query_row(LATEST, params![project], |row| row.get(0))?;
    let Some(messages) = latest else {
        return Ok(None);
    };
    let read = furthest(db, project)?;
    let (count, first, last, newest): (u64, Option<u64>, Option<u64>, Option<u64>) =
        db.query_row(AFTER, params![project, sql(read)], |row| {
            Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?))
        })?;
    let (requests, asking) = match (first, last, newest) {
        (Some(first), Some(last), Some(newest)) => {
            let by: String = db.query_row(MADE_BY, params![project, sql(newest)], |row| row.get(0))?;
            let work = match by_of(&by)? {
                Actor::Architect { work, .. } => WorkNumber(work),
                other => {
                    return Err(Fault::Value {
                        table: TABLE,
                        message: format!("a request of {project} is not an architect's but {other:?}'s"),
                    });
                }
            };
            let requests = Unanswered {
                count,
                first: Time(first),
                last: Time(last),
            };
            (Some(requests), Some(work))
        }
        // None of the project's requests is past what the overseer read: every one is answered.
        _ => (None, None),
    };
    Ok(Some(OverseerStanding {
        project: project.to_string(),
        messages,
        requests,
        asking,
    }))
}

/// The overseer's messages of the store's file, read beside the engine's turn.
#[derive(Clone, Debug)]
pub struct OverseerMessages {
    path: PathBuf,
}

impl OverseerMessages {
    /// Opens the store's file for the overseer's messages. The file is the store's: one whose migrations done are not
    /// the program's is refused.
    pub fn open(path: impl AsRef<Path>) -> Result<OverseerMessages, Fault> {
        let messages = OverseerMessages {
            path: path.as_ref().to_path_buf(),
        };
        let db = messages.connect()?;
        crate::migrate::check_current(&db)?;
        Ok(messages)
    }

    /// A connection of its own to the file ([`crate::connect`]).
    fn connect(&self) -> Result<Connection, Fault> {
        crate::connect(&self.path)
    }

    /// How each project's messages stand, for the projects that have one, in the order of their names, read in one
    /// transaction, so that a message kept between two of its queries is not read in part.
    pub fn standing(&self) -> Result<Vec<OverseerStanding>, Fault> {
        let mut db = self.connect()?;
        let read = db.transaction()?;
        let mut query = read.prepare(PROJECTS)?;
        let projects = query.query_map([], |row| row.get::<_, String>(0))?;
        let mut found = Vec::new();
        for project in projects {
            if let Some(standing) = standing_of(&read, &project?)? {
                found.push(standing);
            }
        }
        Ok(found)
    }

    /// The project's latest messages numbered below `before`, at most `count` of them, the latest first, with how many
    /// it has and how far the overseer had read them, read in one transaction.
    pub fn page(&self, project: &str, before: u64, count: u64) -> Result<OverseerPage, Fault> {
        let mut db = self.connect()?;
        let read = db.transaction()?;
        let latest: Option<u64> = read.query_row(LATEST, params![project], |row| row.get(0))?;
        let furthest = furthest(&read, project)?;
        let mut query = read.prepare(PAGE)?;
        let rows = query.query_map(params![project, sql(before), sql(count)], |row| {
            Ok((
                row.get::<_, u64>(0)?,
                row.get::<_, u64>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, String>(3)?,
                row.get::<_, Option<u64>>(4)?,
                row.get::<_, String>(5)?,
            ))
        })?;
        let mut messages = Vec::new();
        for row in rows {
            let (n, at, side, by, after, text) = row?;
            let side = side_of(&side)?;
            messages.push(OverseerMessage {
                n,
                at: Time(at),
                side,
                by: by_of(&by)?,
                after,
                text,
                answered: side == OverseerSide::Overseer || n <= furthest,
            });
        }
        Ok(OverseerPage {
            messages,
            // default: a project with no message has none, the doc's 0.
            count: latest.unwrap_or(0),
            read: furthest,
        })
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

    // Each read of the overseer's messages finds its rows by an index of the table, never by reading the table through:
    // what `wait` reads of them each time it looks then does not grow with what was said. Fails where a query reads the
    // whole table, or where the index of how far the overseer read is missing, which makes its furthest read read all
    // its words.
    #[test]
    fn every_read_of_the_overseers_messages_searches_an_index_and_reads_no_table_through() {
        for query in [
            KEEP_REQUEST,
            KEEP_WORDS,
            PROJECTS,
            LATEST,
            FURTHEST,
            AFTER,
            MADE_BY,
            PAGE,
        ] {
            let steps = plan(query);
            assert!(
                steps.iter().any(|step| step.starts_with("SEARCH overseer_messages")),
                "{query} searches the table: {steps:?}"
            );
            assert!(
                !steps.iter().any(|step| step.starts_with("SCAN overseer_messages")),
                "{query} reads no table through: {steps:?}"
            );
        }
        assert!(
            plan(FURTHEST)
                .iter()
                .any(|step| step.contains("overseer_messages_read")),
            "the furthest the overseer read is found by the index of how far it read"
        );
        // The requests the overseer has not answered are found by their numbers past what it read, so that what `wait`
        // reads does not grow with the requests answered; searched by the side alone, it would read every request.
        for query in [AFTER, MADE_BY] {
            let steps = plan(query);
            assert!(
                steps.iter().any(|step| step.contains("n>?") || step.contains("n=?")),
                "{query} searches by the number: {steps:?}"
            );
        }
    }
}
