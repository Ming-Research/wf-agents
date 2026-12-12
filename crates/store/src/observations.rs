//! The observations of the installation: what an agent came across beyond its work and wrote in the `observations` of
//! its returns, and what an architect adds. Those a run keeps as it finishes (crate `work`, module `observations`) are
//! kept with the rest of the work, and numbered as they are, so that each is kept once whatever stops between. What it
//! says, its cell and when it was kept are read from the work's records, which hold them already. One an architect adds
//! is kept with its text, the project it is of and the project that reported it, and is numbered in the same order.
//!
//! An observation has a title and tags: those it was added with, or none for one a run kept, and each change made to it
//! since, kept with why, in the order they were made. What it stands as is worked out of them alone, as an item's is: a
//! change is a title, a tag come or gone, the item that took it in, or its being deleted, after which no change is
//! made. It is handled while an item whose work is not cancelled has taken it in.
//!
//! The owner reads them on the page. Nothing the engine decides reads them and their tables are only added to, so they
//! are read, added to and changed through connections of their own beside the engine's turn, as the records of the
//! copies are. A connection is opened for each call, on a file the store has opened already, so the schema is at its
//! version; it waits for a lock another connection holds rather than failing. The engine adds and changes observations
//! on the store's own connection instead ([`crate::Storage::add_observation`],
//! [`crate::Storage::change_observations`]), so that what it writes joins a scope of the store's that is open, which a
//! connection of its own would wait for; and the engine's loop reads them there for a view an agent asks for
//! ([`crate::Storage::observations`]), so that the view sees what such a scope wrote.

use std::collections::btree_map::Entry;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use decide::RunId;
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use work::{Back, Time};

use crate::{Fault, ItemNumber, WorkNumber, tag_is_bad};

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

/// A step of a job that failed on a machine for several works, as the engine said it in an observation: the machine, the
/// workflow, the job and the step. What is said of one is said once while its latest observation is not handled.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct MachineFaultKey {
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
    /// The project it is of, whose items may take it in; for one a run kept, the project of its work's item. None for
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

/// Which observations a list gives, in the order they were kept, the newest first, or the oldest first where `oldest`:
/// those an item that is not cancelled took in only where `all`, those carrying the tag alone where one is given, those
/// of the project alone where one is given, those numbered `from` or lower, those numbered above `after`, and the first
/// `limit` of them.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Selection {
    pub all: bool,
    pub tag: Option<String>,
    pub project: Option<String>,
    pub from: Option<u64>,
    pub limit: Option<usize>,
    /// Whether the list is the oldest first.
    pub oldest: bool,
    /// The number the observations given are above.
    pub after: Option<u64>,
}

impl Selection {
    /// Every observation not deleted.
    pub fn everything() -> Selection {
        Selection {
            all: true,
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
    /// How many of them are of the tag, of the project, and not handled unless `all`.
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
    /// The item is of another project than the observation: only an item of the project an observation is of takes it
    /// in.
    ItemOfAnotherProject(ItemNumber),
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

/// What is read of an observation before its text and the title of its item are: a row of the observations, with what
/// each change made to it comes to.
struct Lean {
    number: u64,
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

/// Where a run kept an observation, before its text and the title of its item are read: the work's item, the cell, the
/// run and the round whose return carried it, and the place of its text among the observations of that return.
struct LeanRound {
    work: WorkNumber,
    item: ItemNumber,
    cell: String,
    run: RunId,
    round: usize,
    n: usize,
}

/// A row of the observations, as the first read has it: all but its text and what came back.
struct Row {
    number: u64,
    work: Option<u64>,
    item: Option<u64>,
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
    engine_work: Option<u64>,
}

/// What makes an observation the engine's, as a condition of a query on the table `observations`, in its own name
/// `number`: it was added for a work, it says that a step became slower, it says that a CI machine's load went past
/// the line of its own history, it says that a step of a job failed on a machine for several works, it says that a
/// declaration of main cannot be used, or it says that lists of a machine's runners could not be read (the last five
/// name no work).
const ENGINE_OBSERVATION: &str = "(engine_work IS NOT NULL OR number IN (SELECT observation FROM reported_slow_steps) \
     OR number IN (SELECT observation FROM reported_loads) \
     OR number IN (SELECT observation FROM reported_machine_faults) \
     OR number IN (SELECT observation FROM reported_runner_layers) \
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
            Some((standing, _)) if !standing.deleted => match standing.taken_in_by {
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

    /// The observations this selection gives, with the counts that say what it left out. What came back is read, and
    /// the title of an item, only for the observations given.
    pub fn list(&self, selection: &Selection) -> Result<Listing, Fault> {
        Observations::read_kept(&self.connect()?, false, selection)
    }

    /// [`Observations::list`] on a connection of the caller's, the store's own, through which the engine reads the
    /// observations it added: only those, as `engine` says, which are not read at all where there are none.
    ///
    /// It reads in two passes. The first reads what every observation not deleted is: its row, its tags and its changes,
    /// and the project of its item, with which the selection is made. The second reads, for the observations the
    /// selection gives alone, the text of each and the title of its item: what came back of a round is decoded once for
    /// the observations given that it carries.
    pub(crate) fn read_kept(db: &Connection, engine: bool, selection: &Selection) -> Result<Listing, Fault> {
        let empty = Listing {
            shown: Vec::new(),
            kept: 0,
            matching: 0,
            down: 0,
            next: None,
        };
        if engine {
            let any: bool = db.query_row(
                &format!("SELECT EXISTS (SELECT 1 FROM observations WHERE {ENGINE_OBSERVATION})"),
                [],
                |row| row.get(0),
            )?;
            if !any {
                return Ok(empty);
            }
        }
        let lean = Observations::read_lean(db, engine)?;
        let kept = lean.len();
        let matching: Vec<Lean> = (lean.into_iter())
            .filter(|o| selection.all || !o.handled)
            .filter(|o| selection.tag.as_ref().is_none_or(|tag| o.tags.contains(tag)))
            .filter(|o| {
                selection
                    .project
                    .as_ref()
                    .is_none_or(|project| o.project.as_ref() == Some(project))
            })
            .collect();
        let matched = matching.len();
        let mut down: Vec<Lean> = (matching.into_iter())
            .filter(|o| selection.from.is_none_or(|from| o.number <= from))
            .filter(|o| selection.after.is_none_or(|after| o.number > after))
            .collect();
        if selection.oldest {
            // The lean list is the newest first, so the oldest first is its reverse.
            down.reverse();
        }
        let counted = down.len();
        // default: no limit asked means every observation down to `from` is given, which no count of them exceeds.
        let limit = selection.limit.unwrap_or(usize::MAX);
        let next = down.get(limit).map(|o| o.number);
        let given: Vec<Lean> = down.into_iter().take(limit).collect();
        Ok(Listing {
            shown: Observations::fill(db, given)?,
            kept,
            matching: matched,
            down: counted,
            next,
        })
    }

    /// What every observation not deleted is, the newest first, but its text and the title of its item: the first pass
    /// of [`Observations::read_kept`].
    fn read_lean(db: &Connection, engine: bool) -> Result<Vec<Lean>, Fault> {
        let mut cancelled: Option<BTreeSet<u64>> = None;
        let mut tags: BTreeMap<u64, BTreeSet<String>> = BTreeMap::new();
        let mut query = db.prepare(&format!(
            "SELECT observation, tag FROM observation_tagged
             WHERE ?1 = 0 OR observation IN (SELECT number FROM observations WHERE {ENGINE_OBSERVATION})"
        ))?;
        for row in query.query_map([engine], |row| Ok((row.get::<_, u64>(0)?, row.get::<_, String>(1)?)))? {
            let (observation, tag) = row?;
            tags.entry(observation).or_default().insert(tag);
        }
        let mut changes: BTreeMap<u64, Vec<ObservationChange>> = BTreeMap::new();
        let mut query = db.prepare(&format!(
            "SELECT observation, change FROM observation_changes
             WHERE ?1 = 0 OR observation IN (SELECT number FROM observations WHERE {ENGINE_OBSERVATION})
             ORDER BY observation, n"
        ))?;
        for row in query.query_map([engine], |row| Ok((row.get::<_, u64>(0)?, row.get::<_, String>(1)?)))? {
            let (observation, change) = row?;
            changes.entry(observation).or_default().push(parse(&change)?);
        }
        let mut query = db.prepare(
            "SELECT o.number, o.work, w.item, s.cell, o.run, o.round, o.n, b.round IS NOT NULL,
                 CASE WHEN o.work IS NULL THEN o.added_at
                      ELSE (SELECT m.time FROM moments m WHERE m.work = o.work AND m.place <= f.at
                            ORDER BY m.place DESC LIMIT 1)
                 END,
                 o.project, o.reported_by, o.title, o.engine_work
             FROM observations o
             LEFT JOIN works w ON w.number = o.work
             LEFT JOIN started s ON s.work = o.work AND s.run = o.run
             LEFT JOIN finished f ON f.work = o.work AND f.run = o.run
             LEFT JOIN back b ON b.work = o.work AND b.run = o.run AND b.round = o.round
             WHERE ?1 = 0 OR (o.engine_work IS NOT NULL OR o.number IN (SELECT observation FROM reported_slow_steps)
                 OR o.number IN (SELECT observation FROM reported_loads)
                 OR o.number IN (SELECT observation FROM reported_machine_faults)
                 OR o.number IN (SELECT observation FROM reported_runner_layers)
                 OR o.number IN (SELECT observation FROM declaration_readings WHERE observation IS NOT NULL))
             ORDER BY o.number DESC",
        )?;
        let rows = query
            .query_map([engine], |row| {
                Ok(Row {
                    number: row.get(0)?,
                    work: row.get(1)?,
                    item: row.get(2)?,
                    cell: row.get(3)?,
                    run: row.get(4)?,
                    round: row.get(5)?,
                    n: row.get(6)?,
                    has_back: row.get(7)?,
                    kept: row.get(8)?,
                    project: row.get(9)?,
                    reported_by: row.get(10)?,
                    title: row.get(11)?,
                    engine_work: row.get(12)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        // What the engine added is no run's, and says no item: the projects of the items are read for the observations
        // of runs alone, and only where there is one, and each is read as the item's row holds it.
        let mut projects: Option<BTreeMap<u64, Option<String>>> = None;
        let mut out = Vec::with_capacity(rows.len());
        for row in rows {
            let mut standing = Standing {
                title: row.title.clone(),
                // default: an observation with no rows of tags has none, which is a legal list.
                tags: tags.remove(&row.number).unwrap_or_default(),
                taken_in_by: None,
                deleted: false,
            };
            // default: an observation with no rows of changes has none, which is a legal list.
            for change in changes.remove(&row.number).unwrap_or_default() {
                standing.made(&change);
            }
            if standing.deleted {
                continue;
            }
            let (round, project, reported_by, kept) =
                match row.work {
                    None => {
                        let kept = row.kept.ok_or_else(|| Fault::Value {
                            table: "observations",
                            message: format!("O{}: it is no run's and has no time it was added", row.number),
                        })?;
                        (None, row.project.clone(), row.reported_by.clone(), kept)
                    }
                    Some(work) => {
                        let (Some(item), Some(cell), Some(run), Some(round), Some(n), true) =
                            (row.item, row.cell.clone(), row.run, row.round, row.n, row.has_back)
                        else {
                            return Err(Fault::Value {
                                table: "observations",
                                message: format!(
                                    "O{}: {} holds no item, run or return it is of",
                                    row.number,
                                    WorkNumber(work)
                                ),
                            });
                        };
                        let kept = row.kept.ok_or_else(|| Fault::Value {
                            table: "observations",
                            message: format!(
                                "O{}: {} has no time for its run {run}'s finish",
                                row.number,
                                WorkNumber(work)
                            ),
                        })?;
                        if projects.is_none() {
                            projects = Some(Observations::item_projects(db)?);
                        }
                        let project = (projects.as_ref().and_then(|projects| projects.get(&item)).cloned())
                            .ok_or_else(|| Fault::Value {
                                table: "observations",
                                message: format!("O{}: its item {item} is not held", row.number),
                            })?;
                        let from = LeanRound {
                            work: WorkNumber(work),
                            item: ItemNumber(item),
                            cell,
                            run: RunId(run),
                            round,
                            n,
                        };
                        (Some(from), project.clone(), project, kept)
                    }
                };
            // Which items are cancelled is read once, and only where an observation was taken in.
            let handled = match standing.taken_in_by {
                None => false,
                Some(item) => {
                    if cancelled.is_none() {
                        cancelled = Some(cancelled_items(db)?);
                    }
                    !cancelled.as_ref().is_some_and(|cancelled| cancelled.contains(&item.0))
                }
            };
            out.push(Lean {
                number: row.number,
                title: standing.title,
                tags: standing.tags.into_iter().collect(),
                project,
                reported_by,
                round,
                engine_work: row.engine_work.map(WorkNumber),
                kept: Time(kept),
                taken_in_by: standing.taken_in_by,
                handled,
            });
        }
        Ok(out)
    }

    /// The project each item's row holds, which is the project of the observations a run of its work kept.
    fn item_projects(db: &Connection) -> Result<BTreeMap<u64, Option<String>>, Fault> {
        let mut query = db.prepare("SELECT number, project FROM items")?;
        let projects = query
            .query_map([], |row| Ok((row.get::<_, u64>(0)?, row.get::<_, Option<String>>(1)?)))?
            .collect::<Result<BTreeMap<_, _>, _>>()?;
        Ok(projects)
    }

    /// These observations with their text and the title of their items: the second pass of
    /// [`Observations::read_kept`]. What came back of a round is read and decoded once, however many of them it carries.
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
        let mut backs: BTreeMap<(u64, u64, usize), Vec<String>> = BTreeMap::new();
        let mut out = Vec::with_capacity(lean.len());
        for o in lean {
            let (text, round) = match o.round {
                None => {
                    let text: Option<String> = crate::cached(db, "SELECT text FROM observations WHERE number = ?1")?
                        .query_row([o.number], |row| row.get(0))?;
                    let text = text.ok_or_else(|| Fault::Value {
                        table: "observations",
                        message: format!("O{}: it is no run's and has no text", o.number),
                    })?;
                    (text, None)
                }
                Some(r) => {
                    let texts = match backs.entry((r.work.0, r.run.0, r.round)) {
                        Entry::Occupied(texts) => texts.into_mut(),
                        Entry::Vacant(texts) => {
                            let back: String =
                                crate::cached(db, "SELECT back FROM back WHERE work = ?1 AND run = ?2 AND round = ?3")?
                                    .query_row(params![r.work.0, r.run.0, r.round], |row| row.get(0))?;
                            texts.insert(said(&back)?)
                        }
                    };
                    let text = (r.n.checked_sub(1).and_then(|i| texts.get(i)).cloned()).ok_or_else(|| Fault::Value {
                        table: "observations",
                        message: format!(
                            "O{} is the text {} of the observations of what came back of {}, run {}, round {}, which \
                             has fewer",
                            o.number, r.n, r.work, r.run.0, r.round
                        ),
                    })?;
                    let item_title = titles.get(&r.item).cloned().ok_or_else(|| Fault::Value {
                        table: "observations",
                        message: format!("O{}: its item {item} is not held", o.number, item = r.item.0),
                    })?;
                    let from = FromRound {
                        work: r.work,
                        item: r.item,
                        item_title,
                        cell: r.cell,
                        run: r.run,
                        round: r.round,
                    };
                    (text, Some(from))
                }
            };
            out.push(Observation {
                number: o.number,
                text,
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
    /// transaction of the caller's, that it was said, unless the latest observation kept for this machine, workflow,
    /// job and step is not handled yet, or is handled and no failure of the step was created after it was handled:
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
                 WHERE r.machine = ?1 AND r.workflow = ?2 AND r.job = ?3 AND r.step = ?4
                 ORDER BY r.observation DESC LIMIT 1",
                params![key.machine, key.workflow, key.job, key.step],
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

    /// Each machine, workflow, job and step the engine said a fault of whose latest observation is not handled, with
    /// that observation's number.
    pub(crate) fn unhandled_machine_faults(db: &Connection) -> Result<Vec<(MachineFaultKey, u64)>, Fault> {
        let mut query = db.prepare(
            "SELECT machine, workflow, job, step, MAX(observation) FROM reported_machine_faults
             GROUP BY machine, workflow, job, step ORDER BY machine, workflow, job, step",
        )?;
        let rows = query.query_map([], |row| {
            Ok((
                MachineFaultKey {
                    machine: row.get(0)?,
                    workflow: row.get(1)?,
                    job: row.get(2)?,
                    step: row.get(3)?,
                },
                row.get::<_, u64>(4)?,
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

    /// The steps the engine said became slower, each as it was kept.
    pub(crate) fn said_slow(db: &Connection) -> Result<BTreeSet<SlowStep>, Fault> {
        let mut query = db.prepare("SELECT base, command, step, unit, machine FROM reported_slow_steps")?;
        let rows = query.query_map([], |row| {
            Ok(SlowStep {
                base: row.get(0)?,
                command: row.get(1)?,
                step: row.get(2)?,
                unit: row.get(3)?,
                machine: row.get(4)?,
            })
        })?;
        let mut said = BTreeSet::new();
        for row in rows {
            said.insert(row?);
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
        let mut standing: BTreeMap<u64, Option<(Standing, Option<String>)>> = BTreeMap::new();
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
                Some((standing, project)) => judge(db, standing, project.as_deref(), change)?,
            };
            match judged {
                Ok(alters) => {
                    if alters && let Some((standing, _)) = state.as_mut() {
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
        let mut counts: BTreeMap<String, (usize, usize)> = BTreeMap::new();
        for observation in self.all()? {
            for tag in observation.tags {
                let count = counts.entry(tag).or_default();
                count.0 += 1;
                count.1 += usize::from(!observation.handled);
            }
        }
        Ok(counts
            .into_iter()
            .map(|(tag, (carrying, unhandled))| TagCount {
                tag,
                carrying,
                unhandled,
            })
            .collect())
    }
}

/// What the observation of this number stands as, with the project it is of; none where there is no such observation. The
/// project of one a run kept is its work's item's, and is none for an item kept before items had projects.
fn standing_of(db: &Connection, number: u64) -> Result<Option<(Standing, Option<String>)>, Fault> {
    if i64::try_from(number).is_err() {
        return Ok(None);
    }
    let added: Option<(Option<String>, Option<String>)> = db
        .query_row(
            "SELECT o.title, COALESCE(o.project, i.project)
             FROM observations o
             LEFT JOIN works w ON w.number = o.work
             LEFT JOIN items i ON i.number = w.item
             WHERE o.number = ?1",
            [number],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()?;
    let Some((title, project)) = added else {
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
    Ok(Some((standing, project)))
}

/// Whether the change makes the observation other than it stands, or why it is refused.
fn judge(
    db: &Connection,
    standing: &Standing,
    project: Option<&str>,
    change: &ObservationChange,
) -> Result<Result<bool, Refusal>, Fault> {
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
            let of: Option<String> = db.query_row("SELECT project FROM items WHERE number = ?1", [item.0], |row| {
                row.get(0)
            })?;
            if of.as_deref() != project {
                return Ok(Err(Refusal::ItemOfAnotherProject(*item)));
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
        Some((standing, _)) if !standing.deleted => match standing.taken_in_by {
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

/// The texts of the observations of what came back, as the store keeps it.
fn said(back: &str) -> Result<Vec<String>, Fault> {
    match serde_json::from_str::<Back>(back) {
        Ok(Back::Returned { said, .. }) => Ok(said.observations),
        Ok(_) => Ok(Vec::new()),
        Err(e) => Err(Fault::Value {
            table: "back",
            message: e.to_string(),
        }),
    }
}
