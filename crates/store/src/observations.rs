//! The observations of the installation: what an agent came across beyond its work and wrote in the `observations` of
//! its returns, and what an architect adds. Those a run keeps as it finishes (crate `work`, module `observations`) are
//! kept with the rest of the work, and numbered as they are, so that each is kept once whatever stops between. Each is
//! kept with its text, which the return it came in holds too, so that a query reads it in the row; its cell and when it
//! was kept are read from the work's records, which hold them already. One an architect adds is kept with its text, the
//! project it is of and the project that reported it, and is numbered in the same order.
//!
//! An observation has a title and tags: those it was added with, or none for one a run kept, and each change made to it
//! since, kept with why, in the order they were made. What it stands as is worked out of them alone, as an item's is: a
//! change is a title, a tag come or gone, the item that took it in, or its being deleted, after which no change is
//! made. It is handled while an item whose work is not cancelled has taken it in.
//!
//! The observations, their initial tags and their changes are append-only records. The two tables used for page
//! reads, `current_observations` and `current_observation_tags`, are private to the store and can be rebuilt from
//! those records. Triggers maintain both tables in the transaction that adds a source record, including updating
//! or removing rows as needed.
//!
//! The owner reads observations on the page. Reads and writes beside the engine's turn open a connection of their
//! own on a file the store has already brought to the current schema. The connection waits for a lock another
//! connection holds. The engine adds and changes observations
//! on the store's own connection instead ([`crate::Storage::add_observation`],
//! [`crate::Storage::change_observations`]), so that what it writes joins a scope of the store's that is open, which a
//! connection of its own would wait for; and the engine's loop reads them there for a view an agent asks for
//! ([`crate::Storage::observations`]), so that the view sees what such a scope wrote.

use std::collections::btree_map::Entry;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use decide::RunId;
use rusqlite::types::Value;
use rusqlite::{Connection, OptionalExtension, params, params_from_iter};
use serde::{Deserialize, Serialize};
use work::Time;

use crate::{BehindCheckout, Fault, ItemNumber, UnfinishedUpdate, WorkNumber, tag_is_bad};

/// A step of a fast run that became slower on a machine from a commit of main, as the engine said it in an observation:
/// kept once, so that what was said is not said again.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct SlowStep {
    /// The commit of main the slowness began at, whole.
    pub base: String,
    pub command: String,
    pub step: String,
    pub unit: String,
    /// The machine's name.
    pub machine: String,
}

/// Which value of a project's fast requests an observation is of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FastValue {
    /// The run time of one request.
    Request,
    /// The time the project's fast jobs took of a machine in an hour.
    Hour,
}

impl FastValue {
    /// As `reported_loads.judged` names it.
    fn name(self) -> &'static str {
        match self {
            FastValue::Request => "request",
            FastValue::Hour => "hour",
        }
    }
}

/// What an observation of fast requests is about: two of one key are of the same matter.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FastRequestKey {
    pub project: String,
    pub machine: String,
    pub judged: FastValue,
    /// The checks a request's call named, joined by `,`; empty where it named none, and for an hour.
    pub checks: String,
    /// The longest job of the request, or the job that took most of the hour.
    pub job: String,
}

/// What an observation of fast requests leaves standing: the value said, the line and the median it was judged by, all
/// three in milliseconds, and, of an hour, whether the number of requests and their median run were past their lines.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FastRequestKept {
    pub millis: u64,
    pub line: u64,
    pub usual: u64,
    pub more: bool,
    pub heavier: bool,
}

/// The latest thing said under a key: by which observation, when, and what it left standing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FastRequestSaid {
    pub observation: u64,
    pub at: Time,
    pub kept: FastRequestKept,
}

/// The observation that said a step became slower.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SlowStepSaid {
    pub observation: u64,
    /// The project that reported it, whose runs were slower.
    pub project: String,
}

/// A step of a job that failed on a machine for several works of a project, as the engine said it in an observation: the
/// project, the machine, the workflow, the job and the step. What is said of one is said once while its latest
/// observation is not handled.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct MachineFaultKey {
    /// The project whose works failed, which reports the observation.
    pub project: String,
    pub machine: String,
    pub workflow: String,
    pub job: String,
    pub step: String,
}

/// Which of the two lists of a repository's runners a list is: the repository's own, or its organisation's.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum LayerKind {
    Repository,
    Organisation,
}

impl LayerKind {
    /// Its name as the table `reported_runner_layers` keeps it.
    fn name(self) -> &'static str {
        match self {
            LayerKind::Repository => "repository",
            LayerKind::Organisation => "organisation",
        }
    }
}

/// A list of runners the engine could not read, as the engine said it in an observation: which list it is and of whom,
/// the repository's full name or the organisation's name. What is said of one is said once while its latest observation
/// is not handled, and once it is handled again only for a list that observation did not name.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct RunnerLayer {
    pub kind: LayerKind,
    pub name: String,
}

/// An observation, as the owner's page shows it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Observation {
    /// Its number, given as it was kept, counting from one.
    pub number: u64,
    /// What it says, as the agent or the architect wrote it.
    pub text: String,
    /// Its title: the latest it was given, or the one it was added with; none while it has none.
    pub title: Option<String>,
    /// The tags it carries, in the order of their names: those it was added with, with each it came to carry since, but
    /// those it no longer carries.
    pub tags: Vec<String>,
    /// The project it is of, whose architect sorts it; for one a run kept, the project of its work's item. None for
    /// one kept from an item that was kept before items had projects.
    pub project: Option<String>,
    /// The project that reported it; for one a run kept, the project of its work's item, as it is.
    pub reported_by: Option<String>,
    /// Where a run kept it; none for one an architect or the engine added.
    pub round: Option<FromRound>,
    /// The work the engine added it for, a work that had ended or whose records it could not read as it started, which
    /// had no pause to say what happened to it; none for every other observation.
    pub engine_work: Option<WorkNumber>,
    /// When it was kept: as its run finished, or as it was added.
    pub kept: Time,
    /// The item that took it in, the latest to have.
    pub taken_in_by: Option<ItemNumber>,
    /// Whether an item whose work is not cancelled has taken it in.
    pub handled: bool,
}

/// Which observations a list gives, newest first unless `oldest`: those of the status and project asked for and
/// carrying any of the tags asked for. Of these it gives the first `limit` numbered from `from` down and above `after`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Selection {
    pub status: ObservationStatus,
    pub tags: Vec<String>,
    pub project: Option<String>,
    pub from: Option<u64>,
    pub limit: Option<usize>,
    /// Whether the list is the oldest first.
    pub oldest: bool,
    /// The number the observations given are above.
    pub after: Option<u64>,
}

/// Which handling status a list selects.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ObservationStatus {
    #[default]
    Open,
    Handled,
    Any,
}

impl Selection {
    /// Every observation not deleted.
    pub fn everything() -> Selection {
        Selection {
            status: ObservationStatus::Any,
            ..Selection::default()
        }
    }
}

/// The observations a [`Selection`] gives, and the counts that say what was left out of them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Listing {
    /// The observations selected, the newest first, or the oldest first where the selection said `oldest`.
    pub shown: Vec<Observation>,
    /// How many observations are kept and not deleted.
    pub kept: usize,
    /// How many match the tags, project and status, before applying either cursor or the limit.
    pub matching: usize,
    /// How many of those are numbered `from` or lower and above `after`.
    pub down: usize,
    /// The number of the first of those left out by `limit`, in the order of the list; none where it left none out.
    pub next: Option<u64>,
}

/// Where a run kept an observation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FromRound {
    /// The work whose run's return carried it.
    pub work: WorkNumber,
    /// The work's item, and its title as it stands.
    pub item: ItemNumber,
    pub item_title: String,
    /// The cell the run was of.
    pub cell: String,
    pub run: RunId,
    /// The round of the run whose return carried it, the first being one.
    pub round: usize,
}

/// An observation as an architect or the engine adds it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NewObservation {
    pub text: String,
    pub title: Option<String>,
    pub tags: Vec<String>,
    /// The project it is of.
    pub project: String,
    /// The project that reported it.
    pub reported_by: String,
    /// The work the engine adds it for; none where an architect adds it.
    pub engine_work: Option<WorkNumber>,
}

/// What a change of an observation does to it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ObservationChange {
    /// It is given this title.
    Titled(String),
    /// It comes to carry this tag.
    Tagged(String),
    /// It no longer carries this tag.
    Untagged(String),
    /// This item takes it in.
    TakenIn(ItemNumber),
    /// It is deleted: it is listed no more, and no change is made to it after.
    Deleted,
}

/// Why a change of an observation is refused.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// There is no observation of this number.
    NoSuchObservation,
    /// The observation is deleted, and takes no change.
    Deleted,
    /// There is no item of this number to take it in.
    NoSuchItem(ItemNumber),
    /// The item's work is cancelled, and an observation it took in would be lost with it.
    ItemCancelled(ItemNumber),
    /// The tag is not one that may be carried: it is empty, longer than [`crate::TAG_CHARS`], or holds a space or a
    /// comma.
    BadTag(String),
    /// The title it was to be given has no words.
    BlankTitle,
}

/// A change refused: the place it was given at among those asked together, the first being 0, the observation it names,
/// and why.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NotMade {
    pub at: usize,
    pub observation: u64,
    pub why: Refusal,
}

/// A tag, with how many observations carry it and how many of those are not handled.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TagCount {
    pub tag: String,
    pub carrying: usize,
    pub unhandled: usize,
}

/// What an observation stands as: what it was added or kept as, with each change made to it, in turn.
struct Standing {
    title: Option<String>,
    tags: BTreeSet<String>,
    taken_in_by: Option<ItemNumber>,
    deleted: bool,
}

impl Standing {
    /// Makes what the change does, keeping no change.
    fn made(&mut self, change: &ObservationChange) {
        match change {
            ObservationChange::Titled(title) => self.title = Some(title.clone()),
            ObservationChange::Tagged(tag) => {
                self.tags.insert(tag.clone());
            }
            ObservationChange::Untagged(tag) => {
                self.tags.remove(tag);
            }
            ObservationChange::TakenIn(item) => self.taken_in_by = Some(*item),
            ObservationChange::Deleted => self.deleted = true,
        }
    }

    /// Whether the change makes the observation other than it is.
    fn alters(&self, change: &ObservationChange) -> bool {
        match change {
            ObservationChange::Titled(title) => self.title.as_deref() != Some(title.as_str()),
            ObservationChange::Tagged(tag) => !self.tags.contains(tag),
            ObservationChange::Untagged(tag) => self.tags.contains(tag),
            ObservationChange::TakenIn(item) => self.taken_in_by != Some(*item),
            ObservationChange::Deleted => !self.deleted,
        }
    }
}

/// The observations, on connections of their own.
#[derive(Clone, Debug)]
pub struct Observations {
    path: PathBuf,
}

/// What is read of an observation before the title of its item is: a row of the observations, with what each change
/// made to it comes to.
struct Lean {
    number: u64,
    text: String,
    title: Option<String>,
    tags: Vec<String>,
    project: Option<String>,
    reported_by: Option<String>,
    /// Where a run kept it, none for one added.
    round: Option<LeanRound>,
    engine_work: Option<WorkNumber>,
    kept: Time,
    taken_in_by: Option<ItemNumber>,
    handled: bool,
}

/// Where a run kept an observation, before the title of its item is read: the work's item, the cell, the run and the
/// round whose return carried it.
struct LeanRound {
    work: WorkNumber,
    item: ItemNumber,
    cell: String,
    run: RunId,
    round: usize,
}

/// A selected observation before the title of its item is read.
struct Row {
    number: u64,
    text: Option<String>,
    work: Option<u64>,
    item: Option<u64>,
    item_held: bool,
    cell: Option<String>,
    run: Option<u64>,
    round: Option<usize>,
    n: Option<usize>,
    /// Whether what came back of its round is kept.
    has_back: bool,
    kept: Option<u64>,
    project: Option<String>,
    reported_by: Option<String>,
    title: Option<String>,
    title_change: Option<u64>,
    title_record: Option<String>,
    engine_work: Option<u64>,
    taken_in_by: Option<u64>,
    handled: bool,
}

/// The handling state of the observation indexed as `c`, read from the taking item's last cancellation or reopening.
const HANDLED: &str = "(c.taken_in_by IS NOT NULL AND NOT EXISTS (
    SELECT 1 FROM works taking
    WHERE taking.item = c.taken_in_by
      AND (SELECT max(at) FROM cancelled WHERE work = taking.number)
          > coalesce((SELECT max(at) FROM reopened WHERE work = taking.number), -1)
))";

/// Appends value parameters to the selection's SQL in the order the conditions are added.
fn bind(values: &mut Vec<Value>, value: impl Into<Value>) -> String {
    values.push(value.into());
    format!("?{}", values.len())
}

fn sqlite_number(number: u64) -> i64 {
    // default: no stored observation or page can exceed SQLite's signed integer range.
    i64::try_from(number).unwrap_or(i64::MAX)
}

/// What makes an observation the engine's, as a condition of a query on the table `observations`, in its own name
/// `number`: it was added for a work, it says that a step became slower, it says that a CI machine's load went past
/// the line of its own history, it says that a step of a job failed on a machine for several works, it says that a
/// declaration of main cannot be used, it says that lists of a machine's runners could not be read, it says that a
/// move of a checkout was left unfinished, or it says that a checkout's local main stays behind (the last seven name no
/// work).
const ENGINE_OBSERVATION: &str = "(engine_work IS NOT NULL OR number IN (SELECT observation FROM reported_slow_steps) \
     OR number IN (SELECT observation FROM reported_loads) \
     OR number IN (SELECT observation FROM reported_machine_faults) \
     OR number IN (SELECT observation FROM reported_runner_layers) \
     OR number IN (SELECT observation FROM reported_unfinished_updates) \
     OR number IN (SELECT observation FROM reported_behind_checkouts) \
     OR number IN (SELECT observation FROM declaration_readings WHERE observation IS NOT NULL))";

/// Adds the observation with its tags, unless `latest`, the latest observation said of the same thing, is not handled yet:
/// not deleted, and not taken in by an item that is not cancelled. Gives its number, or none where `latest` stands.
fn insert_unless_standing(
    db: &Connection,
    new: &NewObservation,
    at: Time,
    latest: Option<u64>,
) -> Result<Option<u64>, Fault> {
    if let Some(latest) = latest {
        let handled = match standing_of(db, latest)? {
            // An observation that was deleted stands no more: it is not waiting for anyone.
            Some(standing) if !standing.deleted => match standing.taken_in_by {
                Some(item) => !cancelled_items(db)?.contains(&item.0),
                None => false,
            },
            _ => true,
        };
        if !handled {
            return Ok(None);
        }
    }
    db.execute(
        "INSERT INTO observations (text, project, reported_by, added_at, title, engine_work)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![
            new.text,
            new.project,
            new.reported_by,
            at.0,
            new.title,
            new.engine_work.map(|work| work.0)
        ],
    )?;
    let number = u64::try_from(db.last_insert_rowid()).map_err(|e| Fault::Value {
        table: "observations",
        message: e.to_string(),
    })?;
    let tags: BTreeSet<&String> = new.tags.iter().collect();
    for tag in tags {
        db.execute(
            "INSERT INTO observation_tagged (observation, tag) VALUES (?1, ?2)",
            params![number, tag],
        )?;
    }
    Ok(Some(number))
}

impl Observations {
    /// Opens the store's file for the observations. The file is the store's: one whose migrations done are not the
    /// program's is refused.
    pub fn open(path: impl AsRef<Path>) -> Result<Observations, Fault> {
        let observations = Observations {
            path: path.as_ref().to_path_buf(),
        };
        let db = observations.connect()?;
        crate::migrate::check_current(&db)?;
        Ok(observations)
    }

    /// A connection of its own to the file ([`crate::connect`]).
    fn connect(&self) -> Result<Connection, Fault> {
        crate::connect(&self.path)
    }

    /// Every observation not deleted, the newest first: in the order they were kept, the last first.
    pub fn all(&self) -> Result<Vec<Observation>, Fault> {
        Ok(self.list(&Selection::everything())?.shown)
    }

    /// The observations this selection gives, with the counts that say what it left out. The title of an item is read
    /// only for the observations given.
    pub fn list(&self, selection: &Selection) -> Result<Listing, Fault> {
        Observations::read_kept(&self.connect()?, false, selection)
    }

    /// [`Observations::list`] on a connection of the caller's, the store's own, through which the engine reads the
    /// observations it added: only those, as `engine` says, which are not read at all where there are none.
    ///
    /// The counts and page come from the same read snapshot, or from the caller's transaction where one is open.
    pub(crate) fn read_kept(db: &Connection, engine: bool, selection: &Selection) -> Result<Listing, Fault> {
        let snapshot = db.is_autocommit().then(|| db.unchecked_transaction()).transpose()?;
        let listing = Self::read_page(db, engine, selection)?;
        if let Some(snapshot) = snapshot {
            snapshot.commit()?;
        }
        Ok(listing)
    }

    /// Counts and selects the current keys before reading the returned observations.
    fn read_page(db: &Connection, engine: bool, selection: &Selection) -> Result<Listing, Fault> {
        let mut from = String::from("FROM current_observations c WHERE 1");
        if engine {
            from.push_str(&format!(
                " AND c.observation IN (SELECT number FROM observations WHERE {ENGINE_OBSERVATION})"
            ));
        }
        let count = |from: &str, args: &[Value]| {
            db.query_row(&format!("SELECT count(*) {from}"), params_from_iter(args), |row| {
                row.get(0)
            })
        };
        let kept = count(&from, &[])?;
        let unfiltered = from.len();
        let mut args = Vec::new();
        match selection.status {
            ObservationStatus::Any => {}
            ObservationStatus::Open => from.push_str(&format!(" AND NOT {HANDLED}")),
            ObservationStatus::Handled => from.push_str(&format!(" AND {HANDLED}")),
        }
        if !selection.tags.is_empty() {
            let names = serde_json::to_string(&selection.tags).map_err(|fault| Fault::Value {
                table: "current_observation_tags",
                message: fault.to_string(),
            })?;
            let tags = bind(&mut args, names);
            from.push_str(&format!(
                " AND c.observation IN (SELECT observation FROM current_observation_tags
                                        WHERE tag IN (SELECT value FROM json_each({tags})))"
            ));
        }
        if let Some(project) = &selection.project {
            let project = bind(&mut args, project.clone());
            from.push_str(&format!(
                " AND (SELECT CASE WHEN o.work IS NULL THEN o.project ELSE i.project END
                       FROM observations o LEFT JOIN works w ON w.number = o.work
                       LEFT JOIN items i ON i.number = w.item WHERE o.number = c.observation) = {project}"
            ));
        }
        let matching = if from.len() == unfiltered {
            kept
        } else {
            count(&from, &args)?
        };
        if let Some(cursor) = selection.from {
            from.push_str(&format!(
                " AND c.observation <= {}",
                bind(&mut args, sqlite_number(cursor))
            ));
        }
        if let Some(cursor) = selection.after {
            from.push_str(&format!(
                " AND c.observation > {}",
                bind(&mut args, sqlite_number(cursor))
            ));
        }
        let down = if selection.from.is_some() || selection.after.is_some() {
            count(&from, &args)?
        } else {
            matching
        };
        let direction = if selection.oldest { "ASC" } else { "DESC" };
        let mut sql = format!("SELECT c.observation {from} ORDER BY c.observation {direction}");
        if let Some(limit) = selection.limit {
            sql.push_str(&format!(
                " LIMIT {}",
                bind(&mut args, sqlite_number(limit.saturating_add(1) as u64))
            ));
        }
        let mut query = db.prepare(&sql)?;
        let mut numbers = query
            .query_map(params_from_iter(&args), |row| row.get(0))?
            .collect::<Result<Vec<u64>, _>>()?;
        let next = if selection.limit.is_some_and(|limit| numbers.len() > limit) {
            numbers.pop()
        } else {
            None
        };
        let lean = Self::read_lean(db, &numbers)?;
        Ok(Listing {
            shown: Self::fill(db, lean)?,
            kept,
            matching,
            down,
            next,
        })
    }

    /// The selected observations with their text, current tags, title and provenance, before the titles of their items are
    /// read.
    fn read_lean(db: &Connection, numbers: &[u64]) -> Result<Vec<Lean>, Fault> {
        if numbers.is_empty() {
            return Ok(Vec::new());
        }
        let mut row_query = db.prepare(&format!(
            "SELECT o.number, o.work, w.item, i.number IS NOT NULL, s.cell, o.run, o.round, o.n,
                 b.round IS NOT NULL, o.text,
                 CASE WHEN o.work IS NULL THEN o.added_at
                      ELSE (SELECT m.time FROM moments m WHERE m.work = o.work AND m.place <= f.at
                            ORDER BY m.place DESC LIMIT 1)
                 END,
                 CASE WHEN o.work IS NULL THEN o.project ELSE i.project END,
                 CASE WHEN o.work IS NULL THEN o.reported_by ELSE i.project END,
                 o.title, c.title_change, title.change, o.engine_work, c.taken_in_by, {HANDLED}
             FROM current_observations c
             JOIN observations o ON o.number = c.observation
             LEFT JOIN works w ON w.number = o.work
             LEFT JOIN items i ON i.number = w.item
             LEFT JOIN started s ON s.work = o.work AND s.run = o.run
             LEFT JOIN finished f ON f.work = o.work AND f.run = o.run
             LEFT JOIN back b ON b.work = o.work AND b.run = o.run AND b.round = o.round
             LEFT JOIN observation_changes title ON title.observation = c.observation AND title.n = c.title_change
             WHERE c.observation = ?1"
        ))?;
        let mut tag_query =
            db.prepare("SELECT tag FROM current_observation_tags WHERE observation = ?1 ORDER BY tag")?;
        let mut out = Vec::with_capacity(numbers.len());
        for &number in numbers {
            let row = row_query.query_row([number], |row| {
                Ok(Row {
                    number: row.get(0)?,
                    work: row.get(1)?,
                    item: row.get(2)?,
                    item_held: row.get(3)?,
                    cell: row.get(4)?,
                    run: row.get(5)?,
                    round: row.get(6)?,
                    n: row.get(7)?,
                    has_back: row.get(8)?,
                    text: row.get(9)?,
                    kept: row.get(10)?,
                    project: row.get(11)?,
                    reported_by: row.get(12)?,
                    title: row.get(13)?,
                    title_change: row.get(14)?,
                    title_record: row.get(15)?,
                    engine_work: row.get(16)?,
                    taken_in_by: row.get(17)?,
                    handled: row.get(18)?,
                })
            })?;
            let round = match row.work {
                None => None,
                Some(work) => {
                    let (Some(item), Some(cell), Some(run), Some(round), Some(_), true) =
                        (row.item, row.cell, row.run, row.round, row.n, row.has_back)
                    else {
                        return Err(Fault::Value {
                            table: "observations",
                            message: format!("O{number}: {} holds no item, run or return it is of", WorkNumber(work)),
                        });
                    };
                    if !row.item_held {
                        return Err(Fault::Value {
                            table: "observations",
                            message: format!("O{number}: its item {item} is not held"),
                        });
                    }
                    Some(LeanRound {
                        work: WorkNumber(work),
                        item: ItemNumber(item),
                        cell,
                        run: RunId(run),
                        round,
                    })
                }
            };
            let text = row.text.ok_or_else(|| Fault::Value {
                table: "observations",
                message: format!("O{number}: it has no text"),
            })?;
            let kept = row.kept.ok_or_else(|| Fault::Value {
                table: "observations",
                message: match &round {
                    Some(r) => format!("O{number}: {} has no time for its run {}'s finish", r.work, r.run.0),
                    None => format!("O{number}: it is no run's and has no time it was added"),
                },
            })?;
            let title = match row.title_change {
                None => row.title,
                Some(n) => match row.title_record.as_deref().map(parse).transpose()? {
                    Some(ObservationChange::Titled(title)) => Some(title),
                    _ => {
                        return Err(Fault::Value {
                            table: "observation_changes",
                            message: format!("O{number}: its change {n} holds no title"),
                        });
                    }
                },
            };
            let tags = tag_query
                .query_map([number], |row| row.get(0))?
                .collect::<Result<Vec<_>, _>>()?;
            out.push(Lean {
                number: row.number,
                text,
                title,
                tags,
                project: row.project,
                reported_by: row.reported_by,
                round,
                engine_work: row.engine_work.map(WorkNumber),
                kept: Time(kept),
                taken_in_by: row.taken_in_by.map(ItemNumber),
                handled: row.handled,
            });
        }
        Ok(out)
    }

    /// These observations with the title of their items: the second pass of [`Observations::read_kept`].
    fn fill(db: &Connection, lean: Vec<Lean>) -> Result<Vec<Observation>, Fault> {
        let items: Vec<u64> = (lean.iter())
            .filter_map(|o| o.round.as_ref().map(|r| r.item.0))
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect();
        let titles: BTreeMap<ItemNumber, String> = match items.is_empty() {
            true => BTreeMap::new(),
            false => (crate::items::items_of(db, Some(&items))?.into_iter())
                .map(|item| (item.number, item.title))
                .collect(),
        };
        let mut out = Vec::with_capacity(lean.len());
        for o in lean {
            let round = match o.round {
                None => None,
                Some(r) => {
                    let item_title = titles.get(&r.item).cloned().ok_or_else(|| Fault::Value {
                        table: "observations",
                        message: format!("O{}: its item {item} is not held", o.number, item = r.item.0),
                    })?;
                    Some(FromRound {
                        work: r.work,
                        item: r.item,
                        item_title,
                        cell: r.cell,
                        run: r.run,
                        round: r.round,
                    })
                }
            };
            out.push(Observation {
                number: o.number,
                text: o.text,
                title: o.title,
                tags: o.tags,
                project: o.project,
                reported_by: o.reported_by,
                round,
                engine_work: o.engine_work,
                kept: o.kept,
                taken_in_by: o.taken_in_by,
                handled: o.handled,
            });
        }
        Ok(out)
    }

    /// Adds an observation, and gives its number: the next, after every one kept so far.
    pub fn add(&self, new: &NewObservation, at: Time) -> Result<u64, Fault> {
        crate::alone(&mut self.connect()?, |db| Observations::insert(db, new, at))
    }

    /// [`Observations::add`] in a transaction of the caller's: on the store's own connection, through which the engine
    /// adds the observations it makes, in a scope of the store's where one is open.
    pub(crate) fn insert(db: &Connection, new: &NewObservation, at: Time) -> Result<u64, Fault> {
        db.execute(
            "INSERT INTO observations (text, project, reported_by, added_at, title, engine_work)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                new.text,
                new.project,
                new.reported_by,
                at.0,
                new.title,
                new.engine_work.map(|work| work.0)
            ],
        )?;
        let number = u64::try_from(db.last_insert_rowid()).map_err(|e| Fault::Value {
            table: "observations",
            message: e.to_string(),
        })?;
        let tags: BTreeSet<&String> = new.tags.iter().collect();
        for tag in tags {
            db.execute(
                "INSERT INTO observation_tagged (observation, tag) VALUES (?1, ?2)",
                params![number, tag],
            )?;
        }
        Ok(number)
    }

    /// Adds an observation that says a step became slower, and, in the same transaction of the caller's, that it was
    /// said: the step is kept as said once. Gives the observation's number.
    pub(crate) fn insert_saying(
        db: &Connection,
        new: &NewObservation,
        at: Time,
        said: &SlowStep,
    ) -> Result<u64, Fault> {
        db.execute(
            "INSERT INTO observations (text, project, reported_by, added_at, title, engine_work)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                new.text,
                new.project,
                new.reported_by,
                at.0,
                new.title,
                new.engine_work.map(|work| work.0)
            ],
        )?;
        let number = u64::try_from(db.last_insert_rowid()).map_err(|e| Fault::Value {
            table: "observations",
            message: e.to_string(),
        })?;
        let tags: BTreeSet<&String> = new.tags.iter().collect();
        for tag in tags {
            db.execute(
                "INSERT INTO observation_tagged (observation, tag) VALUES (?1, ?2)",
                params![number, tag],
            )?;
        }
        db.execute(
            "INSERT INTO reported_slow_steps (base, command, step, unit, machine, observation)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![said.base, said.command, said.step, said.unit, said.machine, number],
        )?;
        Ok(number)
    }

    /// Adds an observation that says a move of a checkout was left unfinished, and, in the same transaction of the
    /// caller's, that it was said, unless an observation was kept for this checkout and commit already, handled or not.
    /// Gives the observation's number, or none where one was said.
    pub(crate) fn insert_unfinished(
        db: &Connection,
        new: &NewObservation,
        at: Time,
        unfinished: &UnfinishedUpdate,
    ) -> Result<Option<u64>, Fault> {
        // default: a move whose commit cannot be read is kept under the empty name, which no commit has.
        let candidate = unfinished.commit.as_deref().unwrap_or_default();
        let said = db
            .query_row(
                "SELECT 1 FROM reported_unfinished_updates WHERE checkout = ?1 AND candidate = ?2",
                params![unfinished.checkout, candidate],
                |_| Ok(()),
            )
            .optional()?;
        if said.is_some() {
            return Ok(None);
        }
        // default: no observation stands of this checkout and commit, as none was said of them.
        let number = insert_unless_standing(db, new, at, None)?;
        if let Some(number) = number {
            db.execute(
                "INSERT INTO reported_unfinished_updates (checkout, candidate, observation) VALUES (?1, ?2, ?3)",
                params![unfinished.checkout, candidate, number],
            )?;
        }
        Ok(number)
    }

    /// Adds an observation that says a checkout's local main stays behind, and, in the same transaction of the
    /// caller's, that it was said, unless an observation was kept for this checkout and head already, handled or not.
    /// Gives the observation's number, or none where one was said.
    pub(crate) fn insert_behind(
        db: &Connection,
        new: &NewObservation,
        at: Time,
        behind: &BehindCheckout,
    ) -> Result<Option<u64>, Fault> {
        let said = db
            .query_row(
                "SELECT 1 FROM reported_behind_checkouts WHERE checkout = ?1 AND head = ?2",
                params![behind.checkout, behind.head],
                |_| Ok(()),
            )
            .optional()?;
        if said.is_some() {
            return Ok(None);
        }
        // default: no observation stands of this checkout and head, as none was said of them.
        let number = insert_unless_standing(db, new, at, None)?;
        if let Some(number) = number {
            db.execute(
                "INSERT INTO reported_behind_checkouts (checkout, head, observation) VALUES (?1, ?2, ?3)",
                params![behind.checkout, behind.head, number],
            )?;
        }
        Ok(number)
    }

    /// Adds an observation that says a machine's load went past the line of its own history, and, in the same
    /// transaction of the caller's, that it was said, unless the latest observation kept for this machine and kind is not
    /// handled yet: the engine says it once while whoever plans the work has not taken it in. Gives the observation's
    /// number, or none where that one stands.
    pub(crate) fn insert_loading(
        db: &Connection,
        new: &NewObservation,
        at: Time,
        machine: &str,
        kind: &str,
    ) -> Result<Option<u64>, Fault> {
        let latest: Option<u64> = db
            .query_row(
                "SELECT observation FROM reported_loads WHERE machine = ?1 AND kind = ?2
                 ORDER BY observation DESC LIMIT 1",
                params![machine, kind],
                |row| row.get(0),
            )
            .optional()?;
        let Some(number) = insert_unless_standing(db, new, at, latest)? else {
            return Ok(None);
        };
        db.execute(
            "INSERT INTO reported_loads (machine, kind, observation) VALUES (?1, ?2, ?3)",
            params![machine, kind, number],
        )?;
        Ok(Some(number))
    }

    /// Adds an observation of a project's fast requests and, in the same transaction of the caller's, what it said.
    /// Whether it is to be said is judged by whoever calls, from what was said before ([`Observations::said_of_fast`]):
    /// one not handled holds none back. Gives the observation's number.
    pub(crate) fn insert_fast_requests(
        db: &Connection,
        new: &NewObservation,
        at: Time,
        key: &FastRequestKey,
        kept: &FastRequestKept,
    ) -> Result<u64, Fault> {
        let number = insert_unless_standing(db, new, at, None)?.ok_or_else(|| Fault::Value {
            table: "observations",
            message: "an observation that nothing holds back was not added".to_string(),
        })?;
        db.execute(
            "INSERT INTO reported_loads
                 (machine, kind, observation, project, judged, checks, job, millis, line, usual, more, heavier)
             VALUES (?1, 'requests', ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
            params![
                key.machine,
                number,
                key.project,
                key.judged.name(),
                key.checks,
                key.job,
                sqlite_number(kept.millis),
                sqlite_number(kept.line),
                sqlite_number(kept.usual),
                kept.more,
                kept.heavier
            ],
        )?;
        Ok(number)
    }

    /// The latest thing said of fast requests under this key; none where nothing was.
    pub(crate) fn said_of_fast(db: &Connection, key: &FastRequestKey) -> Result<Option<FastRequestSaid>, Fault> {
        Ok(db
            .query_row(
                "SELECT r.observation, o.added_at, r.millis, r.line, r.usual, r.more, r.heavier
                 FROM reported_loads r JOIN observations o ON o.number = r.observation
                 WHERE r.project = ?1 AND r.machine = ?2 AND r.judged = ?3 AND r.checks = ?4 AND r.job = ?5
                 ORDER BY r.observation DESC LIMIT 1",
                params![key.project, key.machine, key.judged.name(), key.checks, key.job],
                |row| {
                    Ok(FastRequestSaid {
                        observation: row.get(0)?,
                        at: Time(row.get(1)?),
                        kept: FastRequestKept {
                            millis: row.get(2)?,
                            line: row.get(3)?,
                            usual: row.get(4)?,
                            more: row.get(5)?,
                            heavier: row.get(6)?,
                        },
                    })
                },
            )
            .optional()?)
    }

    /// Adds an observation that says the work's line looped in its session of this number, and, in the same transaction
    /// of the caller's, that it was said, unless that session was said already, or the latest observation kept for this
    /// work and line is not handled yet: the engine says each looped session once, and none while whoever plans the work
    /// has not taken the last in. Gives the observation's number, or none where it says nothing.
    pub(crate) fn insert_looping(
        db: &Connection,
        new: &NewObservation,
        at: Time,
        work: WorkNumber,
        (line, session): (&str, u32),
    ) -> Result<Option<u64>, Fault> {
        let said = db
            .query_row(
                "SELECT 1 FROM reported_loops WHERE work = ?1 AND line = ?2 AND session = ?3",
                params![work.0, line, session],
                |_| Ok(()),
            )
            .optional()?;
        if said.is_some() {
            return Ok(None);
        }
        let latest: Option<u64> = db
            .query_row(
                "SELECT observation FROM reported_loops WHERE work = ?1 AND line = ?2
                 ORDER BY observation DESC LIMIT 1",
                params![work.0, line],
                |row| row.get(0),
            )
            .optional()?;
        let Some(number) = insert_unless_standing(db, new, at, latest)? else {
            return Ok(None);
        };
        db.execute(
            "INSERT INTO reported_loops (work, line, session, observation) VALUES (?1, ?2, ?3, ?4)",
            params![work.0, line, session, number],
        )?;
        Ok(Some(number))
    }

    /// Adds an observation that says a step of a job failed on a machine for several works, and, in the same
    /// transaction of the caller's, that it was said, unless the latest observation kept for this project, machine,
    /// workflow, job and step is not handled yet, or is handled and no failure of the step was created after it was handled:
    /// `failed_at` is when the newest failed job was created, in milliseconds since 1970. The engine says it once while
    /// whoever plans the work has not taken it in, and again only for a failure after it was: a job that failed while
    /// the observation stood, placed before it kept the measurement from the machine, is no probe of the fault once it
    /// is handled. Gives the observation's number, or none where nothing was added.
    pub(crate) fn insert_machine_fault(
        db: &Connection,
        new: &NewObservation,
        at: Time,
        key: &MachineFaultKey,
        failed_at: u64,
    ) -> Result<Option<u64>, Fault> {
        let latest: Option<(u64, i64)> = db
            .query_row(
                "SELECT r.observation, o.added_at FROM reported_machine_faults r
                 JOIN observations o ON o.number = r.observation
                 WHERE r.machine = ?1 AND r.workflow = ?2 AND r.job = ?3 AND r.step = ?4 AND o.reported_by = ?5
                 ORDER BY r.observation DESC LIMIT 1",
                params![key.machine, key.workflow, key.job, key.step, key.project],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()?;
        if let Some((latest, added)) = latest {
            if !is_handled(db, latest)? {
                return Ok(None);
            }
            // default: a handled observation was taken in or deleted by a change that has its time; the time it was
            // added stands where it has none.
            let handled = handled_at(db, latest)?.unwrap_or(added);
            if i64::try_from(failed_at).is_ok_and(|failed| failed <= handled) {
                return Ok(None);
            }
        }
        let number = Self::insert(db, new, at)?;
        db.execute(
            "INSERT INTO reported_machine_faults (machine, workflow, job, step, observation)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![key.machine, key.workflow, key.job, key.step, number],
        )?;
        Ok(Some(number))
    }

    /// Adds an observation that says lists of a machine's runners could not be read, and, in the same transaction of
    /// the caller's, which lists, unless the latest observation kept for this machine is not handled yet, or is handled
    /// and every list in `layers` is among those it named: the engine says it once while whoever plans the work has not
    /// taken it in, and again only for a list that observation did not name, so that a list that is never to be read,
    /// which is a choice of the installation's, is not said again once it was taken in. A list is told by its kind and
    /// name, never by the words of the observation. Gives the observation's number, or none where nothing was added.
    pub(crate) fn insert_unread_runners(
        db: &Connection,
        new: &NewObservation,
        at: Time,
        machine: &str,
        layers: &[RunnerLayer],
    ) -> Result<Option<u64>, Fault> {
        let latest: Option<u64> = db
            .query_row(
                "SELECT MAX(observation) FROM reported_runner_layers WHERE machine = ?1",
                params![machine],
                |row| row.get(0),
            )
            .optional()?
            .flatten();
        if let Some(latest) = latest {
            if !is_handled(db, latest)? {
                return Ok(None);
            }
            let mut named = db.prepare("SELECT layer, name FROM reported_runner_layers WHERE observation = ?1")?;
            let named: BTreeSet<(String, String)> = named
                .query_map(params![latest], |row| Ok((row.get(0)?, row.get(1)?)))?
                .collect::<Result<_, _>>()?;
            if layers
                .iter()
                .all(|layer| named.contains(&(layer.kind.name().to_string(), layer.name.clone())))
            {
                return Ok(None);
            }
        }
        let number = Self::insert(db, new, at)?;
        let layers: BTreeSet<(&str, &String)> = layers.iter().map(|layer| (layer.kind.name(), &layer.name)).collect();
        for (kind, name) in layers {
            db.execute(
                "INSERT INTO reported_runner_layers (machine, layer, name, observation) VALUES (?1, ?2, ?3, ?4)",
                params![machine, kind, name, number],
            )?;
        }
        Ok(Some(number))
    }

    /// Each project, machine, workflow, job and step of which a fault said was handled, with when the latest of them
    /// was, in milliseconds since 1970.
    pub(crate) fn handled_machine_faults(db: &Connection) -> Result<Vec<(MachineFaultKey, u64)>, Fault> {
        let mut query = db.prepare(
            "SELECT o.reported_by, r.machine, r.workflow, r.job, r.step, r.observation, o.added_at
             FROM reported_machine_faults r JOIN observations o ON o.number = r.observation
             ORDER BY o.reported_by, r.machine, r.workflow, r.job, r.step",
        )?;
        let rows = query.query_map([], |row| {
            Ok((
                MachineFaultKey {
                    project: row.get(0)?,
                    machine: row.get(1)?,
                    workflow: row.get(2)?,
                    job: row.get(3)?,
                    step: row.get(4)?,
                },
                row.get::<_, u64>(5)?,
                row.get::<_, i64>(6)?,
            ))
        })?;
        let mut latest: BTreeMap<MachineFaultKey, i64> = BTreeMap::new();
        for row in rows {
            let (key, observation, added) = row?;
            if !is_handled(db, observation)? {
                continue;
            }
            // default: a handled observation was taken in or deleted by a change that has its time; the time it was
            // added stands where it has none.
            let at = handled_at(db, observation)?.unwrap_or(added);
            let kept = latest.entry(key).or_insert(at);
            *kept = (*kept).max(at);
        }
        Ok((latest.into_iter())
            // default: a time before 1970 is none of the times the engine keeps; 0 leaves every failure counted.
            .map(|(key, at)| (key, u64::try_from(at).unwrap_or(0)))
            .collect())
    }

    /// Each project, machine, workflow, job and step the engine said a fault of whose latest observation is not handled,
    /// with that observation's number.
    pub(crate) fn unhandled_machine_faults(db: &Connection) -> Result<Vec<(MachineFaultKey, u64)>, Fault> {
        let mut query = db.prepare(
            "SELECT o.reported_by, r.machine, r.workflow, r.job, r.step, MAX(r.observation)
             FROM reported_machine_faults r JOIN observations o ON o.number = r.observation
             GROUP BY o.reported_by, r.machine, r.workflow, r.job, r.step
             ORDER BY o.reported_by, r.machine, r.workflow, r.job, r.step",
        )?;
        let rows = query.query_map([], |row| {
            Ok((
                MachineFaultKey {
                    project: row.get(0)?,
                    machine: row.get(1)?,
                    workflow: row.get(2)?,
                    job: row.get(3)?,
                    step: row.get(4)?,
                },
                row.get::<_, u64>(5)?,
            ))
        })?;
        let mut unhandled = Vec::new();
        for row in rows {
            let (key, observation) = row?;
            if !is_handled(db, observation)? {
                unhandled.push((key, observation));
            }
        }
        Ok(unhandled)
    }

    /// The steps the engine said became slower, each as it was kept, with the observation that said it.
    pub(crate) fn said_slow(db: &Connection) -> Result<BTreeMap<SlowStep, SlowStepSaid>, Fault> {
        let mut query = db.prepare(
            "SELECT s.base, s.command, s.step, s.unit, s.machine, s.observation, o.reported_by \
             FROM reported_slow_steps s JOIN observations o ON o.number = s.observation",
        )?;
        let rows = query.query_map([], |row| {
            let step = SlowStep {
                base: row.get(0)?,
                command: row.get(1)?,
                step: row.get(2)?,
                unit: row.get(3)?,
                machine: row.get(4)?,
            };
            let said = SlowStepSaid {
                observation: row.get(5)?,
                project: row.get(6)?,
            };
            Ok((step, said))
        })?;
        let mut said = BTreeMap::new();
        for row in rows {
            let (step, by) = row?;
            said.insert(step, by);
        }
        Ok(said)
    }

    /// Makes changes of observations, for this reason, all of them or none, and says whether each made its observation
    /// other than it was, in the order given; or every change that is refused, none then being made. The changes are
    /// judged in turn, each against the observations as the changes before it that were not refused would leave them,
    /// so that every refusal is said at once. A change that leaves an observation as it is, a title or a tag it has, or
    /// an item that took it in already, is no change: it is not refused, and not kept.
    pub fn change(
        &self,
        why: &str,
        changes: &[(u64, ObservationChange)],
        at: Time,
    ) -> Result<Result<Vec<bool>, Vec<NotMade>>, Fault> {
        crate::alone(&mut self.connect()?, |db| Observations::alter(db, why, changes, at))
    }

    /// [`Observations::change`] in a transaction of the caller's: on the store's own connection, through which the
    /// engine changes observations, in a scope of the store's where one is open.
    pub(crate) fn alter(
        db: &Connection,
        why: &str,
        changes: &[(u64, ObservationChange)],
        at: Time,
    ) -> Result<Result<Vec<bool>, Vec<NotMade>>, Fault> {
        let mut standing: BTreeMap<u64, Option<Standing>> = BTreeMap::new();
        let mut flags = Vec::new();
        let mut refused = Vec::new();
        let mut made: Vec<(u64, &ObservationChange)> = Vec::new();
        for (place, (number, change)) in changes.iter().enumerate() {
            let state = match standing.entry(*number) {
                Entry::Occupied(state) => state.into_mut(),
                Entry::Vacant(state) => state.insert(standing_of(db, *number)?),
            };
            let judged = match state.as_ref() {
                None => Err(Refusal::NoSuchObservation),
                Some(standing) => judge(db, standing, change)?,
            };
            match judged {
                Ok(alters) => {
                    if alters && let Some(standing) = state.as_mut() {
                        standing.made(change);
                        made.push((*number, change));
                    }
                    flags.push(alters);
                }
                Err(why) => refused.push(NotMade {
                    at: place,
                    observation: *number,
                    why,
                }),
            }
        }
        if !refused.is_empty() {
            return Ok(Err(refused));
        }
        for (number, change) in made {
            let what = serde_json::to_string(change).map_err(|e| Fault::Value {
                table: "observation_changes",
                message: e.to_string(),
            })?;
            let n: u64 = db.query_row(
                "SELECT count(*) FROM observation_changes WHERE observation = ?1",
                [number],
                |row| row.get(0),
            )?;
            db.execute(
                "INSERT INTO observation_changes (observation, n, at, change, why) VALUES (?1, ?2, ?3, ?4, ?5)",
                params![number, n + 1, at.0, what, why],
            )?;
        }
        Ok(Ok(flags))
    }

    /// Each tag some observation not deleted carries, in the order of the names, with how many carry it and how many
    /// of those are not handled.
    pub fn tags(&self) -> Result<Vec<TagCount>, Fault> {
        let db = self.connect()?;
        let mut query = db.prepare(&format!(
            "SELECT t.tag, count(*), sum(NOT {HANDLED})
             FROM current_observation_tags t JOIN current_observations c ON c.observation = t.observation
             GROUP BY t.tag ORDER BY t.tag"
        ))?;
        Ok(query
            .query_map([], |row| {
                Ok(TagCount {
                    tag: row.get(0)?,
                    carrying: row.get(1)?,
                    unhandled: row.get(2)?,
                })
            })?
            .collect::<Result<_, _>>()?)
    }

    /// Up to `limit` current tag names after the given name, in name order, and the last name shown if more follow.
    pub fn tag_names(&self, after: Option<&str>, limit: usize) -> Result<(Vec<String>, Option<String>), Fault> {
        let db = self.connect()?;
        let snapshot = db.unchecked_transaction()?;
        let mut names = Vec::new();
        {
            // A strict seek skips every observation carrying the previous name in one step.
            let mut seek =
                snapshot.prepare("SELECT tag FROM current_observation_tags WHERE tag > ?1 ORDER BY tag LIMIT 1")?;
            for _ in 0..=limit {
                // default: the empty string sorts before all allowed tag names.
                let after = names.last().map(String::as_str).or(after).unwrap_or("");
                let Some(name) = seek.query_row([after], |row| row.get(0)).optional()? else {
                    break;
                };
                names.push(name);
            }
        }
        snapshot.commit()?;
        let next = if names.len() > limit {
            names.pop();
            names.last().cloned()
        } else {
            None
        };
        Ok((names, next))
    }
}

/// What the observation of this number stands as; none where there is no such observation.
fn standing_of(db: &Connection, number: u64) -> Result<Option<Standing>, Fault> {
    if i64::try_from(number).is_err() {
        return Ok(None);
    }
    let added: Option<Option<String>> = db
        .query_row("SELECT title FROM observations WHERE number = ?1", [number], |row| {
            row.get(0)
        })
        .optional()?;
    let Some(title) = added else {
        return Ok(None);
    };
    let mut standing = Standing {
        title,
        tags: BTreeSet::new(),
        taken_in_by: None,
        deleted: false,
    };
    let mut query = db.prepare("SELECT tag FROM observation_tagged WHERE observation = ?1")?;
    for tag in query.query_map([number], |row| row.get::<_, String>(0))? {
        standing.tags.insert(tag?);
    }
    let mut query = db.prepare("SELECT change FROM observation_changes WHERE observation = ?1 ORDER BY n")?;
    for change in query.query_map([number], |row| row.get::<_, String>(0))? {
        standing.made(&parse(&change?)?);
    }
    Ok(Some(standing))
}

/// Whether the change makes the observation other than it stands, or why it is refused.
fn judge(db: &Connection, standing: &Standing, change: &ObservationChange) -> Result<Result<bool, Refusal>, Fault> {
    if standing.deleted {
        return Ok(Err(Refusal::Deleted));
    }
    match change {
        ObservationChange::Titled(title) if title.trim().is_empty() => return Ok(Err(Refusal::BlankTitle)),
        ObservationChange::Tagged(tag) if tag_is_bad(tag) => return Ok(Err(Refusal::BadTag(tag.clone()))),
        ObservationChange::TakenIn(item) => {
            // A number the store cannot number is the number of no item.
            if i64::try_from(item.0).is_err() || !has(db, "SELECT 1 FROM items WHERE number = ?1", item.0)? {
                return Ok(Err(Refusal::NoSuchItem(*item)));
            }
            if cancelled_items(db)?.contains(&item.0) {
                return Ok(Err(Refusal::ItemCancelled(*item)));
            }
        }
        _ => {}
    }
    Ok(Ok(standing.alters(change)))
}

/// Whether the query finds a row for the number.
fn has(db: &Connection, sql: &str, number: u64) -> Result<bool, Fault> {
    Ok(db.query_row(sql, [number], |_| Ok(())).optional()?.is_some())
}

/// Whether the observation is handled: whoever plans the work took it in by an item that is not cancelled, or it was
/// deleted, or there is none of the number. One that is not stands waiting for them.
fn is_handled(db: &Connection, observation: u64) -> Result<bool, Fault> {
    Ok(match standing_of(db, observation)? {
        // An observation that was deleted stands no more: it is not waiting for anyone.
        Some(standing) if !standing.deleted => match standing.taken_in_by {
            Some(item) => !cancelled_items(db)?.contains(&item.0),
            None => false,
        },
        _ => true,
    })
}

/// When the observation was handled, in milliseconds since 1970: the time of the latest change that took it in or deleted
/// it; none where no change did.
fn handled_at(db: &Connection, observation: u64) -> Result<Option<i64>, Fault> {
    let mut query = db.prepare("SELECT at, change FROM observation_changes WHERE observation = ?1 ORDER BY n")?;
    let rows = query.query_map([observation], |row| {
        Ok((row.get::<_, i64>(0)?, row.get::<_, String>(1)?))
    })?;
    let mut handled = None;
    for row in rows {
        let (at, change) = row?;
        if matches!(
            parse(&change)?,
            ObservationChange::TakenIn(_) | ObservationChange::Deleted
        ) {
            handled = Some(at);
        }
    }
    Ok(handled)
}

/// The items whose work is cancelled: a work is cancelled while it has been cancelled more often than it was reopened.
fn cancelled_items(db: &Connection) -> Result<BTreeSet<u64>, Fault> {
    let mut query = db.prepare(
        "SELECT w.item FROM works w
         WHERE (SELECT count(*) FROM cancelled c WHERE c.work = w.number)
             > (SELECT count(*) FROM reopened r WHERE r.work = w.number)",
    )?;
    let items = query
        .query_map([], |row| row.get::<_, u64>(0))?
        .collect::<Result<BTreeSet<_>, _>>()?;
    Ok(items)
}

/// A change, read out of what the store keeps.
fn parse(change: &str) -> Result<ObservationChange, Fault> {
    serde_json::from_str(change).map_err(|e| Fault::Value {
        table: "observation_changes",
        message: e.to_string(),
    })
}
