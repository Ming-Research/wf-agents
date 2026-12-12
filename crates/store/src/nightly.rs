//! What the engine read of the nightly workflows of the projects (`[ci.nightly]` of a project's declaration) on the main
//! branch: one row each time the reading of a workflow of a project came to differ from the one before it. They are the
//! installation's and no work's, so that a failed nightly run is known on a night when no work is going on.

use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use work::Time;

use crate::{Fault, tables};

/// What a reading of a nightly workflow found.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum NightlyState {
    /// The latest run that judged anything passed, and no run after it ended without judging.
    Passed,
    /// The latest run that judged anything failed.
    Failed,
    /// The workflow has not run on main as it usually does: it never ran, its latest run began longer ago than the
    /// longest gap between its recent runs, or its recent runs were cancelled or skipped and judged nothing. GitHub also
    /// gives this for a workflow it shows in a state other than active, such as one disabled for inactivity or deleted:
    /// `why` then names that state.
    NotRun,
    /// The workflow ran once and passed: with one run there is no gap to tell by whether it runs as it usually does.
    CadenceUnknown,
    /// GitHub could not be read for it.
    Unreadable,
    /// The workflow is turned off by hand on GitHub: it is not expected to run, so it is not said to have not run.
    Off,
    /// The workflow has no run yet, and its first scheduled run is not due yet: `why` says when.
    NotDue,
}

/// The run of a nightly workflow a reading rests on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NightlyRun {
    /// GitHub's number of the run.
    pub id: u64,
    /// Where a person sees it.
    pub url: String,
    /// The commit of main it ran on.
    pub commit: String,
    /// When it ended where the reading is of a run that failed, and else when it began.
    pub at: Time,
}

/// Why a run failed, as far as the engine read it: each job that failed, and the tests that failed.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct NightlyFound {
    pub jobs: Vec<NightlyJob>,
    /// Why the jobs of the run could not be read, where they could not: `jobs` then holds none, and says nothing of
    /// which job failed.
    #[serde(default, skip_serializing_if = "Option::is_none", alias = "jobs_unread")]
    pub jobs_unreadable: Option<String>,
    pub tests: NightlyTests,
}

/// A job of a failed nightly run that failed.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct NightlyJob {
    pub name: String,
    /// Where a person sees it, where GitHub says.
    pub url: Option<String>,
    /// The end of what the step that failed it printed, for a job with no failed test of its own to say why; or why
    /// that could not be read.
    pub tail: Option<String>,
}

/// The tests of a failed nightly run, as its JUnit results say, or why they could not be read.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum NightlyTests {
    /// The results were read: the tests that failed, and the units that were not built, so that none of their tests ran.
    Read {
        failed: Vec<NightlyTest>,
        unbuilt: Vec<NightlyUnbuilt>,
        /// How many failed tests the list leaves out, where the run failed more than the engine keeps the names of.
        #[serde(default, skip_serializing_if = "is_zero")]
        more: u64,
    },
    /// The run uploaded no JUnit the engine reads, so no test's result is known. Kept before it was named so as
    /// `Unread`.
    #[serde(alias = "Unread")]
    Unreadable(String),
}

impl Default for NightlyTests {
    fn default() -> Self {
        NightlyTests::Read {
            failed: Vec::new(),
            unbuilt: Vec::new(),
            more: 0,
        }
    }
}

fn is_zero(n: &u64) -> bool {
    *n == 0
}

/// A test of a nightly run: the unit it is in and its name, as the results give them.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct NightlyTest {
    pub unit: String,
    pub name: String,
}

/// A unit a nightly run did not build: its name, and the first line of why.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct NightlyUnbuilt {
    pub unit: String,
    pub why: String,
}

/// What the engine read of a nightly workflow of a project, and when.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NightlyRead {
    pub project: String,
    /// The workflow, by its file's name.
    pub workflow: String,
    /// When the engine read it.
    pub read_at: Time,
    pub state: NightlyState,
    /// The run it rests on: the failed run, the latest run that passed, or the run the workflow last ran; none where
    /// the workflow never ran or could not be read.
    pub run: Option<NightlyRun>,
    /// Why, for a workflow that has not run as it usually does and for one that could not be read.
    pub why: Option<String>,
    /// For a workflow that could not be read: whether the cause passes by itself (GitHub's limit, a fault of its own,
    /// the network), which the engine waits out, and no refusal of GitHub's that no wait mends.
    pub held: bool,
    /// Why the run failed, for a failed one.
    pub found: Option<NightlyFound>,
}

impl NightlyRead {
    /// Whether this reading says no more than the one before it: the same state, of the same run, with the same why.
    /// What differs only in when it was read is no new row.
    pub fn same_as(&self, before: &NightlyRead) -> bool {
        self.state == before.state
            && self.run.as_ref().map(|r| (r.id, &r.commit)) == before.run.as_ref().map(|r| (r.id, &r.commit))
            && self.why == before.why
            && self.held == before.held
            && self.found == before.found
    }
}

/// Every reading kept, in the order they were kept.
pub(crate) fn all(db: &Connection) -> Result<Vec<NightlyRead>, Fault> {
    let mut query = db.prepare(
        "SELECT project, workflow, read_at, state, run, url, head, at, why, held, found FROM nightly_reads ORDER BY n",
    )?;
    let rows = query.query_map([], |row| {
        Ok((
            row.get::<_, String>(0)?,
            row.get::<_, String>(1)?,
            row.get::<_, u64>(2)?,
            row.get::<_, String>(3)?,
            row.get::<_, Option<u64>>(4)?,
            row.get::<_, Option<String>>(5)?,
            row.get::<_, Option<String>>(6)?,
            row.get::<_, Option<u64>>(7)?,
            row.get::<_, Option<String>>(8)?,
            row.get::<_, bool>(9)?,
            row.get::<_, Option<String>>(10)?,
        ))
    })?;
    let mut reads = Vec::new();
    for row in rows {
        let (project, workflow, read_at, state, run, url, head, at, why, held, found) = row?;
        let run = match (run, url, head, at) {
            (Some(id), Some(url), Some(commit), Some(at)) => Some(NightlyRun {
                id,
                url,
                commit,
                at: Time(at),
            }),
            (None, None, None, None) => None,
            _ => {
                return Err(Fault::Value {
                    table: "nightly_reads",
                    message: "a row names part of a run, not all of it".to_string(),
                });
            }
        };
        let found = found
            .map(|text| serde_json::from_str(&text))
            .transpose()
            .map_err(|e| Fault::Value {
                table: "nightly_reads",
                message: e.to_string(),
            })?;
        reads.push(NightlyRead {
            project,
            workflow,
            read_at: Time(read_at),
            state: tables::from_name("nightly_reads", state)?,
            run,
            why,
            held,
            found,
        });
    }
    Ok(reads)
}

/// Keeps a reading.
pub(crate) fn keep(db: &Connection, read: &NightlyRead) -> Result<(), Fault> {
    let found = read
        .found
        .as_ref()
        .map(serde_json::to_string)
        .transpose()
        .map_err(|e| Fault::Value {
            table: "nightly_reads",
            message: e.to_string(),
        })?;
    let run = read.run.as_ref();
    db.execute(
        "INSERT INTO nightly_reads (project, workflow, read_at, state, run, url, head, at, why, held, found) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
        rusqlite::params![
            read.project,
            read.workflow,
            read.read_at.0,
            tables::name("nightly_reads", &read.state)?,
            run.map(|r| r.id),
            run.map(|r| r.url.as_str()),
            run.map(|r| r.commit.as_str()),
            run.map(|r| r.at.0),
            read.why,
            read.held,
            found,
        ],
    )?;
    Ok(())
}
