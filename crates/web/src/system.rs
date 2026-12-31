//! `GET /api/v1/system`: how the whole system went over a span of time, for the System view: what was produced (works
//! merged and cancelled, items added), what was spent and on what (by week, by project, by cell, by model, by work),
//! what was wasted or went wrong (rounds sent back, rounds failed), and how well it ran: the rounds and the calls of
//! tools that went past the lines of their history, what is under way now against its own (crate `driver`, module
//! `judged`), and how often the budget of each project's fast workflow kept tests from their end, day by day. What else
//! goes on now the view reads from the items and the engine, as the bar and the works do.
//!
//! What the works waited for is in `waited`: each stretch a work stopped for, by the cause the engine keeps what a work's
//! time went to by (the owner, the items its item depends on, a slot, the turn to check and merge, a pause), how often
//! and how long over the span and in each week; how long the calls and rounds that waited for a run of the project's CI
//! took, and how long its jobs waited for a runner; and how many works held a slot and how many ran, against how many
//! slots of every project together there were. A work that ended is read from what it kept as it ended, one going on from the flow it runs on,
//! with what holds every work at once. No threshold is applied: what is past its own line is for the judgments to say.
//!
//! `GET /api/v1/system/under-way` gives, apart from it and light to read, what the calls of each agent's round under way
//! have come to so far against the lines of its history ([`Going`]): it changes with every call, which
//! no record of a work holds, and the page reads it each time the engine's stream of changes says `going`.
//!
//! `GET /api/v1/system/works-spent?days=` gives what the works that ended a round in the last days spent in all their lives
//! ([`WorksSpent`]), as the budget counts it: the figures the Settings view sets beside the budget of a work. It reads the
//! same kept parts, and a work whose flow never ends, which has no budget, is left out.
//!
//! The span is the weeks the page gives, `weeks`: when each begins, in milliseconds since 1970, the earliest first. The
//! page cuts them at Monday's midnight in the owner's time zone, which knows when its clocks change and the engine does
//! not. The span begins with the first and lasts until now; with no week given, it is all time, not cut into weeks. A
//! round counts in the span, and in the week, where it ended: what it took is known only then. Everything is worked out
//! from the works' records as the driver holds them, on the engine's loop, which alone reads the clock: what each work
//! adds is worked out as the work changes and kept between reads ([`Parts`]), and a read puts the kept parts together
//! for its span with what the driver keeps of the judgments and the merged checks.

pub(crate) mod charts;
mod checks;
#[cfg(test)]
#[path = "system/tests/fixtures.rs"]
mod fixtures;
mod part;
mod span;
mod taken;
pub mod usage;

pub(crate) use part::Part;
pub use part::Parts;
pub(crate) use taken::Taken;

use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex, PoisonError};

use axum::extract::rejection::{ExtensionRejection, QueryRejection};
use axum::extract::{Extension, Query, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Json, Response};
use decide::CellId;
use driver::{Driver, Kept};
use serde::{Deserialize, Serialize};
use service::Handle;

use crate::ended::Shown;
use crate::interface::{fail, refused};
use crate::outside::OutsideMain;
use crate::works::{Against, Broken, Failure, Judged, Line, Spent, Unmet};

/// What the view asks for: when each week of the span begins, joined by commas; none for all time.
#[derive(Clone, Debug, Default, Deserialize)]
pub struct Span {
    pub weeks: Option<String>,
}

impl Span {
    /// When each week begins, the earliest first; or why the weeks cannot be read.
    pub fn starts(&self) -> Result<Vec<u64>, String> {
        let Some(weeks) = &self.weeks else {
            return Ok(Vec::new());
        };
        let mut starts = (weeks.split(','))
            .map(|start| (start.trim().parse::<u64>()).map_err(|_| format!("{start:?} is no time in milliseconds")))
            .collect::<Result<Vec<u64>, String>>()?;
        starts.sort_unstable();
        starts.dedup();
        Ok(starts)
    }
}

/// How the system went over the span.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct System {
    /// The engine's time as it worked this out.
    pub now: u64,
    /// When the span begins: its first week; none for all time.
    pub from: Option<u64>,
    /// What every round that ended in the span took, and every keep-warm ping and fork: `rounds` counts the rounds alone.
    pub spent: Spent,
    /// What the keep-warm pings that ended in the span took, each counted as a round.
    #[serde(default)]
    pub pinged: Spent,
    /// Week by week, the latest first, each week the span was given; a week with nothing in it is there with nothing.
    pub weeks: Vec<Week>,
    /// By the project of the item whose work it was, the costliest first: what each work's rounds, keep-warm pings and
    /// forks that ended in the span took, so that the projects together took what the span did.
    #[serde(default)]
    pub by_project: Vec<ProjectSpent>,
    /// What the span's rounds took, by the cell of the flow they ran, the costliest first.
    pub by_cell: Vec<CellSpent>,
    /// By the model a round ran on, the costliest first: an agent's round's model, the engine's own acts, which run on
    /// none, and an agent's round whose model was not recorded.
    pub by_model: Vec<ModelSpent>,
    /// By the level an agent's round ran at, as its last try recorded, the levels in the order the engine keeps them in:
    /// what the span's rounds took, the engine's own acts and rounds with no level recorded left out.
    #[serde(default)]
    pub by_level: Vec<LevelSpent>,
    /// By work, the costliest first: each work a round or a keep-warm ping of which ended in the span.
    pub by_work: Vec<WorkSpent>,
    /// The works merged in the span, the latest first.
    pub merged: Vec<Merged>,
    /// The works whose items were cancelled in the span, the latest first.
    pub cancelled: Vec<Cancelled>,
    /// The items added in the span, the latest first.
    pub added: Vec<Added>,
    /// The rounds of the span given back what the round before handed in, the latest first, each with why.
    pub sent_back: Vec<SentBack>,
    /// The rounds of the span that failed, the latest first.
    pub failed: Vec<FailedRound>,
    /// What ended in the span past the line of its history, the latest first: a round whose cost or time went past
    /// its line, and a call of a tool whose time or whose result's size did.
    #[serde(default)]
    pub past: Vec<Past>,
    /// The rounds and the calls of tools under way now, the oldest first, each with how long it has taken so far
    /// against its line.
    #[serde(default)]
    pub under_way: Vec<UnderWay>,
    /// What the merged checks of each project say of how long its tests and jobs took: the tests that got slower, the
    /// CI series that grew, and the latest merges each with what its check took and what it added.
    #[serde(default)]
    pub tests: Vec<TestTimes>,
    /// The tries of the span whose program left processes running in its group as it ended, which were stopped, the
    /// latest first: what they did no one read, and what they took is counted nowhere.
    #[serde(default)]
    pub left_behind: Vec<LeftBehind>,
    /// How often the budget of each project's fast workflow kept the tests of a call of `run_tests` from their end, by
    /// project and by day, the latest day first: only the days of the span on which it did.
    #[serde(default)]
    pub short_of_time: Vec<ShortDay>,
    /// The stop the engine was asked for, while it stands, with how long it is expected to take to end.
    #[serde(default)]
    pub stopping: Option<Stop>,
    /// Each project whose main is red on a test, as the checks the engine ran on main's head say, the projects in the
    /// order of their names.
    #[serde(default)]
    pub red_main: Vec<RedMain>,
    /// Each nightly workflow of a project the engine cannot say as it is: one that has not run on main as it usually does,
    /// one that ran once, and one GitHub could not be read for, with why, in the order of the projects' names and the
    /// workflows'. A failed one is in `red_main`.
    #[serde(default)]
    pub nightly_unknown: Vec<NightlyUnknown>,
    /// Each project whose main's head the engine could not read at its latest look, in the order of the projects'
    /// names: the works of the project were told the last head that was read.
    #[serde(default)]
    pub unreadable_main: Vec<UnreadableMain>,
    /// What the works waited for over the span, how long CI took them, and how many slots they held.
    #[serde(default)]
    pub waited: WaitedFor,
    /// For each project whose main the watch of main reads, in the order of the projects' names: the commits of its main
    /// from the span that did not come in through the flow, and the merges of the span that its main does not hold, or
    /// why the engine cannot say ([`crate::outside`]).
    #[serde(default)]
    pub outside_main: Vec<OutsideMain>,
    /// How the engine's own load went over the span, day by day and route by route: the slots held and the works under
    /// way are worked out of the works' records here, and what the samples say is put in by the route that reads them.
    #[serde(default)]
    pub load: crate::load::Load,
    /// What the page shows of the long lists above as wholes, worked out from them before each is cut to its first
    /// [`LISTED`]. An engine from before the lists were cut gives none, and the lists whole.
    #[serde(default)]
    pub whole: Whole,
}

/// How many rows of each long list of the span the answer gives: the first, in the list's order, which is all the
/// System view draws of one; the rest are counted (`Whole::counts`). A list grows with the works' lives, and a read of
/// the whole span answered 2.6 MB, most of it these lists (research/system-span-read-rate-measured.md).
pub const LISTED: usize = 50;

/// What the page shows of the span's long lists as wholes: how many rows each has, and what is worked out from all of
/// them, so that a list cut to its first [`LISTED`] says what the whole says.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Whole {
    pub counts: Counts,
    /// What a merged work took on average, over every work merged in the span; none where none merged.
    pub merged_average: Option<MergedAverage>,
    /// What the rounds sent back took together; a round still under way adds nothing.
    pub sent_back_spent: Spent,
    /// What the rounds that failed took together.
    pub failed_spent: Spent,
    /// The rounds sent back, by item: the items most sent back first, and of as many the one sent back latest first,
    /// the first [`LISTED`] of them (`Counts::sent_back_items` counts them all).
    pub sent_back_by_item: Vec<ItemSentBack>,
}

/// How many rows each long list of the span has.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Counts {
    pub merged: usize,
    pub cancelled: usize,
    pub added: usize,
    pub sent_back: usize,
    pub failed: usize,
    pub by_work: usize,
    pub past: usize,
    pub left_behind: usize,
    /// The items whose rounds were sent back.
    pub sent_back_items: usize,
}

/// What a work merged in the span took on average: from its first round to its merge, in milliseconds, of the works
/// whose first round is known (none where none is), and its cost over its whole life, in millionths of a dollar; each
/// rounded to the nearest whole.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MergedAverage {
    pub took_ms: Option<u64>,
    pub usd_micros: u64,
}

/// What one item's rounds sent back in the span come to: how many there were; each reason they were told, by its key
/// and what it is about, with how many of them were told it; each cell they ran, with how many ran it; what they took,
/// the rounds still under way counted in `under_way` and not in `spent`; when the latest began; and the work of the
/// latest.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ItemSentBack {
    pub item: u64,
    pub work: u64,
    pub rounds: usize,
    pub reasons: Vec<Counted>,
    pub cells: Vec<Counted>,
    pub spent: Spent,
    pub under_way: usize,
    pub latest: u64,
}

/// A name with how many of an item's rounds sent back it holds of: a reason by its key and the block or the name it is
/// about, or a cell.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Counted {
    pub name: String,
    pub rounds: usize,
}

impl System {
    /// Works out what the page shows of the long lists as wholes, and cuts each to its first [`LISTED`].
    pub(crate) fn cut(&mut self) {
        let by_item = sent_back_by_item(&self.sent_back);
        self.whole = Whole {
            counts: Counts {
                merged: self.merged.len(),
                cancelled: self.cancelled.len(),
                added: self.added.len(),
                sent_back: self.sent_back.len(),
                failed: self.failed.len(),
                by_work: self.by_work.len(),
                past: self.past.len(),
                left_behind: self.left_behind.len(),
                sent_back_items: by_item.len(),
            },
            merged_average: merged_average(&self.merged),
            sent_back_spent: summed(self.sent_back.iter().filter_map(|r| r.spent)),
            failed_spent: summed(self.failed.iter().map(|r| r.spent)),
            sent_back_by_item: by_item.into_iter().take(LISTED).collect(),
        };
        self.merged.truncate(LISTED);
        self.cancelled.truncate(LISTED);
        self.added.truncate(LISTED);
        self.sent_back.truncate(LISTED);
        self.failed.truncate(LISTED);
        self.by_work.truncate(LISTED);
        self.past.truncate(LISTED);
        self.left_behind.truncate(LISTED);
    }
}

/// What these took together.
fn summed(spent: impl Iterator<Item = Spent>) -> Spent {
    spent.fold(Spent::default(), Spent::with)
}

/// The whole divided by how many, to the nearest whole; none of none.
fn average(whole: u64, count: usize) -> Option<u64> {
    // default: a count past what a `u64` holds is not a count of rows held in memory, and averages nothing.
    let count = u64::try_from(count).ok().filter(|&count| count > 0)?;
    Some((whole + count / 2) / count)
}

/// What a work merged took on average ([`MergedAverage`]); none where none merged.
fn merged_average(merged: &[Merged]) -> Option<MergedAverage> {
    let usd_micros = average(merged.iter().map(|m| m.spent.usd_micros).sum(), merged.len())?;
    let took: Vec<u64> = (merged.iter())
        .filter_map(|m| m.from.map(|from| m.at.saturating_sub(from)))
        .collect();
    Some(MergedAverage {
        took_ms: average(took.iter().sum(), took.len()),
        usd_micros,
    })
}

/// A reason as it is counted: its key, and the block or the name it is about where it has one, as
/// `not_handed_in code`.
fn reason_of(unmet: &Unmet) -> String {
    let about =
        (unmet.values.iter().find(|v| v.name == "block")).or_else(|| unmet.values.iter().find(|v| v.name == "name"));
    match about {
        Some(about) => format!("{} {}", unmet.key, about.value),
        None => unmet.key.clone(),
    }
}

/// The names counted, the most first, and of as many the first by name.
fn counted_of(counts: BTreeMap<String, usize>) -> Vec<Counted> {
    let mut counted: Vec<Counted> = (counts.into_iter())
        .map(|(name, rounds)| Counted { name, rounds })
        .collect();
    counted.sort_by(|a, b| b.rounds.cmp(&a.rounds).then_with(|| a.name.cmp(&b.name)));
    counted
}

/// The rounds sent back, by item ([`Whole::sent_back_by_item`]), every item. A reason a round was told more than once,
/// of one block, counts that round once.
fn sent_back_by_item(rounds: &[SentBack]) -> Vec<ItemSentBack> {
    // The items in the order the list first names them, so that items alike keep that order.
    let mut order: Vec<u64> = Vec::new();
    let mut by: BTreeMap<u64, Vec<&SentBack>> = BTreeMap::new();
    for round in rounds {
        by.entry(round.item)
            .or_insert_with(|| {
                order.push(round.item);
                Vec::new()
            })
            .push(round);
    }
    let mut items: Vec<ItemSentBack> = (order.into_iter())
        .filter_map(|item| by.remove(&item).map(|rounds| (item, rounds)))
        .map(|(item, rounds)| {
            // The latest round: the first that began latest, as the list holds them.
            let latest = (rounds.iter().copied()).fold(rounds[0], |a, b| if b.began > a.began { b } else { a });
            let mut reasons: BTreeMap<String, usize> = BTreeMap::new();
            let mut cells: BTreeMap<String, usize> = BTreeMap::new();
            for round in &rounds {
                let told: BTreeSet<String> = round.unmet.iter().map(reason_of).collect();
                for reason in told {
                    *reasons.entry(reason).or_default() += 1;
                }
                *cells.entry(round.cell.clone()).or_default() += 1;
            }
            ItemSentBack {
                item,
                work: latest.work,
                rounds: rounds.len(),
                reasons: counted_of(reasons),
                cells: counted_of(cells),
                spent: summed(rounds.iter().filter_map(|r| r.spent)),
                under_way: rounds.iter().filter(|r| r.spent.is_none()).count(),
                latest: latest.began,
            }
        })
        .collect();
    items.sort_by(|a, b| b.rounds.cmp(&a.rounds).then_with(|| b.latest.cmp(&a.latest)));
    items
}

/// The head of a project's main branch could not be read: since when the looks at it have failed, and why the latest
/// did.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UnreadableMain {
    pub project: String,
    /// The time of the first look of the run of looks that could not read it, in milliseconds since the start of 1970.
    pub since: u64,
    pub why: String,
}

impl UnreadableMain {
    fn of(unread: &driver::UnreadableMain) -> UnreadableMain {
        UnreadableMain {
            project: unread.project.clone(),
            since: unread.since.0,
            why: unread.why.clone(),
        }
    }
}

/// The main branch of a project is red: its tests, checks and full workflows that fail on its head, since when, and the
/// works that wait for it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RedMain {
    pub project: String,
    /// When the earliest failure of the tests that are red now began, in milliseconds since the start of 1970.
    pub since: u64,
    pub tests: Vec<RedTest>,
    /// The checks the project's fast workflow runs by name that fail on its head.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub checks: Vec<RedCheck>,
    /// The full workflows that fail on its head.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub workflows: Vec<RedWorkflow>,
    /// The works of the project that have not ended and wait for main to pass, by number.
    pub waiting: Vec<u64>,
    /// The nightly workflows of the project that failed on main, which no work waits for.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub nightly: Vec<NightlyRed>,
}

/// A nightly workflow of a project that failed on main: its latest run that judged anything failed, and the engine read
/// why from the run's jobs and its JUnit results.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NightlyRed {
    pub workflow: String,
    /// Where a person sees the run that failed.
    pub url: String,
    /// The commit of main it ran on.
    pub commit: String,
    /// When it ended, in milliseconds since the start of 1970.
    pub ended: u64,
    /// The jobs that failed.
    pub jobs: Vec<NightlyJob>,
    /// Why the jobs of the run could not be read, where they could not: `jobs` then says nothing of which failed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub jobs_unreadable: Option<String>,
    /// The tests that failed, as the run's JUnit results name them.
    pub failed: Vec<NightlyTest>,
    /// The units the run did not build, so that none of their tests ran.
    pub unbuilt: Vec<NightlyUnbuilt>,
    /// How many failed tests more the run had than `failed` names.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub more: u64,
    /// Why the run's results could not be read, where they could not: the tests that failed are then not known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tests_unreadable: Option<String>,
}

fn is_zero(n: &u64) -> bool {
    *n == 0
}

/// A job of a failed nightly run that failed.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NightlyJob {
    pub name: String,
    /// Where a person sees it, where GitHub says.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    /// The end of what the step that failed it printed, where it has no failed test of its own to say why; or why that
    /// could not be read. Only the System view gets it: what `wait` says leaves it out.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tail: Option<String>,
}

/// A test of a failed nightly run: the unit it is in and its name.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NightlyTest {
    pub unit: String,
    pub name: String,
}

/// A unit a failed nightly run did not build, and the first line of why.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NightlyUnbuilt {
    pub unit: String,
    pub why: String,
}

/// What the engine cannot say of a nightly workflow of a project.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum NightlyReason {
    /// It has not run on main as it usually does, and why; when it last ran, where it did.
    NotRun {
        why: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        last: Option<u64>,
    },
    /// It ran once and passed: with one run there is no gap to tell by whether it runs as it usually does.
    CadenceUnknown,
    /// GitHub could not be read for it, and why; whether the cause passes by itself, which the engine waits out.
    Unreadable { why: String, held: bool },
}

/// A nightly workflow of a project the engine cannot say as it is, since when its latest reading says so.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NightlyUnknown {
    pub project: String,
    pub workflow: String,
    pub since: u64,
    pub reason: NightlyReason,
}

impl NightlyRed {
    /// What the driver worked out of a nightly workflow that failed, said as the System view says it: with the end of the
    /// step that failed each job. [`NightlyRed::without_tails`] is what `wait` says.
    pub(crate) fn of(failure: &driver::nightly::Failure) -> NightlyRed {
        // default: a failed reading keeps why it failed as far as it was read; one that holds none says that no test is
        // known and why, and is not taken for a run with no failed test.
        let found = failure.found.clone().unwrap_or_else(|| store::NightlyFound {
            jobs: Vec::new(),
            jobs_unreadable: None,
            tests: store::NightlyTests::Unreadable("the engine kept nothing of why the run failed".to_string()),
        });
        let (failed, unbuilt, more, tests_unreadable) = match found.tests {
            store::NightlyTests::Read { failed, unbuilt, more } => (
                failed
                    .into_iter()
                    .map(|test| NightlyTest {
                        unit: test.unit,
                        name: test.name,
                    })
                    .collect(),
                unbuilt
                    .into_iter()
                    .map(|unit| NightlyUnbuilt {
                        unit: unit.unit,
                        why: unit.why,
                    })
                    .collect(),
                more,
                None,
            ),
            store::NightlyTests::Unreadable(why) => (Vec::new(), Vec::new(), 0, Some(why)),
        };
        NightlyRed {
            workflow: failure.workflow.clone(),
            url: failure.run.url.clone(),
            commit: failure.run.commit.clone(),
            ended: failure.run.at.0,
            jobs: (found.jobs.into_iter())
                .map(|job| NightlyJob {
                    name: job.name,
                    url: job.url,
                    tail: job.tail,
                })
                .collect(),
            jobs_unreadable: found.jobs_unreadable,
            failed,
            unbuilt,
            more,
            tests_unreadable,
        }
    }

    /// The same, leaving out what a job's step printed, which `wait` does not carry.
    pub(crate) fn without_tails(mut self) -> NightlyRed {
        for job in &mut self.jobs {
            job.tail = None;
        }
        self
    }
}

impl NightlyUnknown {
    pub(crate) fn of(unknown: &driver::nightly::Unknown) -> NightlyUnknown {
        NightlyUnknown {
            project: unknown.project.clone(),
            workflow: unknown.workflow.clone(),
            since: unknown.since.0,
            reason: NightlyReason::of(&unknown.reason),
        }
    }
}

impl NightlyReason {
    pub(crate) fn of(reason: &driver::nightly::Reason) -> NightlyReason {
        match reason {
            driver::nightly::Reason::NotRun { why, last } => NightlyReason::NotRun {
                why: why.clone(),
                last: last.map(|time| time.0),
            },
            driver::nightly::Reason::CadenceUnknown => NightlyReason::CadenceUnknown,
            driver::nightly::Reason::Unreadable { why, held } => NightlyReason::Unreadable {
                why: why.clone(),
                held: *held,
            },
        }
    }
}

/// A test that is red on the head of main: its unit and name, and the head it was red on; and, where it passed there and
/// is red only as it took longer than the project's limit for one test, what it took.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RedTest {
    pub unit: String,
    pub name: String,
    pub head: String,
    /// Left out where the test failed there.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub over_limit: Option<OverLimit>,
}

/// What a test red on main only for its time took on the head, in milliseconds, and the limit for one test the project's
/// declaration writes, in milliseconds, left out where the engine read none.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OverLimit {
    pub millis: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<u64>,
}

impl RedTest {
    pub(crate) fn of(test: &driver::red_main::RedTest) -> RedTest {
        RedTest {
            unit: test.unit.clone(),
            name: test.name.clone(),
            head: test.head.clone(),
            over_limit: (test.over_limit.as_ref()).map(|over| OverLimit {
                millis: over.millis,
                limit: over.limit,
            }),
        }
    }
}

/// A check the project's fast workflow runs by name that fails on the head of main: its name and the head it failed on.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RedCheck {
    pub name: String,
    pub head: String,
}

impl RedCheck {
    pub(crate) fn of(check: &driver::red_main::RedCheck) -> RedCheck {
        RedCheck {
            name: check.name.clone(),
            head: check.head.clone(),
        }
    }
}

/// A full workflow that fails on the head of main: its name and the head it failed on.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RedWorkflow {
    pub name: String,
    pub head: String,
}

impl RedWorkflow {
    pub(crate) fn of(workflow: &driver::red_main::RedWorkflow) -> RedWorkflow {
        RedWorkflow {
            name: workflow.name.clone(),
            head: workflow.head.clone(),
        }
    }
}

impl RedMain {
    fn of(red: &driver::red_main::Red) -> RedMain {
        RedMain {
            project: red.project.clone(),
            since: red.since.0,
            tests: red.tests.iter().map(RedTest::of).collect(),
            checks: red.checks.iter().map(RedCheck::of).collect(),
            workflows: red.workflows.iter().map(RedWorkflow::of).collect(),
            waiting: red.waiting.iter().map(|work| work.0).collect(),
            nightly: red.nightly.iter().map(NightlyRed::of).collect(),
        }
    }
}

/// A stop of the engine that stands: since when it was asked for, whether at once, and how much longer the engine is
/// expected to run: the longest rest of the rounds under way, which it ends after; nothing where none is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Stop {
    pub since: u64,
    pub at_once: bool,
    pub rest: Rest,
}

/// How much longer something under way is expected to take, by its history ([`driver::judged::Rest`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum Rest {
    /// About this many milliseconds more.
    Expected { ms: u64 },
    /// It has taken longer than anything of its history.
    Longer {},
}

impl Rest {
    fn of(rest: driver::judged::Rest) -> Rest {
        match rest {
            driver::judged::Rest::Expected(ms) => Rest::Expected { ms: ms.round() as u64 },
            driver::judged::Rest::Longer => Rest::Longer {},
        }
    }

    /// The later of two rests: longer than any before where either is.
    fn latest(self, other: Rest) -> Rest {
        match (self, other) {
            (Rest::Expected { ms: a }, Rest::Expected { ms: b }) => Rest::Expected { ms: a.max(b) },
            _ => Rest::Longer {},
        }
    }
}

/// How much longer the rounds of what is under way are expected to take, all of them: the latest of their rests, a
/// round with none taken as longer than any before, and none to come where no round is under way. A stop that waits
/// for them ends then.
pub fn rest_of_rounds(under_way: &[UnderWay]) -> Rest {
    (under_way.iter())
        .filter_map(|under_way| match under_way {
            // default: a round with no rest is taken as longer than any before, which is documented and the cautious
            // end.
            UnderWay::Round { rest, .. } => Some(rest.unwrap_or(Rest::Longer {})),
            UnderWay::Call { .. } => None,
        })
        .fold(Rest::Expected { ms: 0 }, Rest::latest)
}

/// What the merged checks of a project say of the time of its tests and jobs (crate `driver`, module `timed`): each
/// work named is the one whose merge the thing was measured at.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TestTimes {
    pub project: Option<String>,
    /// How many merged checks the project has: a judgment of a machine needs [`driver::history::HISTORY_SAMPLES`] of
    /// its own, and one more for the figures of its latest.
    pub checks: usize,
    /// What each machine's merged checks say, by the machine's name.
    pub machines: Vec<MachineTime>,
    /// The latest merges, the earliest first.
    pub merges: Vec<MergeTimes>,
}

/// What the merged checks that ran tests on one machine say: how many there are, and where the latest stands against
/// the ones before it, which a work's check is judged by the same way.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MachineTime {
    pub machine: String,
    pub checks: usize,
    pub standing: LatestStanding,
}

/// What the latest merged check of a machine can be said of: that it has too few before it to be judged, that it shares
/// no test with them, or what its tests took against them.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum LatestStanding {
    /// The machine has fewer merged checks before its latest than a judgement needs.
    TooFew,
    /// It has checks enough before its latest, but none of the latest's tests is in every one of them.
    Unshared,
    Judged(LatestTime),
}

/// The tests the latest merged check of a machine shares with the ones before it: what they took in it and at the median
/// in those, and the line it is judged by, in milliseconds.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LatestTime {
    pub work: u64,
    pub sum: u64,
    pub median: u64,
    pub line: u64,
    pub tests: usize,
    /// Whether the sum was past the line.
    pub slower: bool,
}

/// What a merged check took: each job, the tests in all, and the tests it added to the check before it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MergeTimes {
    pub work: u64,
    pub jobs: Vec<JobTime>,
    pub tests_millis: u64,
    pub added: usize,
    pub added_millis: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JobTime {
    pub name: String,
    pub millis: u64,
}

impl TestTimes {
    /// What the driver worked out of a project's merged checks, as the system says it.
    fn of(tested: driver::timed::Tested) -> TestTimes {
        TestTimes {
            project: tested.project,
            checks: tested.checks,
            machines: (tested.machines.into_iter())
                .map(|m| MachineTime {
                    machine: m.machine,
                    checks: m.checks,
                    standing: match m.standing {
                        driver::timed::LatestStanding::TooFew => LatestStanding::TooFew,
                        driver::timed::LatestStanding::Unshared => LatestStanding::Unshared,
                        driver::timed::LatestStanding::Judged(l) => LatestStanding::Judged(LatestTime {
                            work: l.work.0,
                            sum: l.sum,
                            median: l.median,
                            line: l.line,
                            tests: l.tests,
                            slower: l.slower,
                        }),
                    },
                })
                .collect(),
            merges: (tested.series.into_iter())
                .map(|row| MergeTimes {
                    work: row.work.0,
                    jobs: (row.jobs.into_iter())
                        .map(|(name, millis)| JobTime { name, millis })
                        .collect(),
                    tests_millis: row.tests_millis,
                    added: row.added,
                    added_millis: row.added_millis,
                })
                .collect(),
        }
    }
}

/// A week: what its rounds took, and how many of each thing that is counted happened in it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Week {
    /// When it begins, as the page gave it.
    pub start: u64,
    /// What its rounds, its keep-warm pings and its forks took: `rounds` counts the rounds alone.
    pub spent: Spent,
    /// What the keep-warm pings that ended in it took, each counted as a round.
    #[serde(default)]
    pub pinged: Spent,
    pub merged: usize,
    pub cancelled: usize,
    pub added: usize,
    pub sent_back: usize,
    pub failed: usize,
    /// The commits of main committed in it that did not come in through the flow, of the projects the engine can say it of.
    #[serde(default)]
    pub outside_main: usize,
    /// The merges recorded in it that main does not hold, of the projects the engine can say it of.
    #[serde(default)]
    pub unreachable: usize,
    /// What the works waited for in it, how long CI took them, and how many slots they held.
    #[serde(default)]
    pub waited: WeekWaited,
}

/// What the works waited for, as the System view counts it: why a work stopped for a time.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum WaitReason {
    /// For the owner, as the one definition of what waits on the owner reads it.
    Owner,
    /// For the items its item depends on.
    Items,
    /// For a slot: the walk would have begun a round of an agent's cell, and no round began.
    Slot,
    /// For the turn of its project to check and merge.
    Turn,
    /// For a pause: the work's own, the retired pause of everything, or a stop of the engine.
    Paused,
    UsageLimit,
    Offline,
    Unavailable,
    HostLimit,
    HostFault,
    NoRunner,
}

impl WaitReason {
    /// Every cause, in the order the view lists them.
    const ALL: [WaitReason; 11] = [
        WaitReason::Owner,
        WaitReason::Items,
        WaitReason::Slot,
        WaitReason::Turn,
        WaitReason::Paused,
        WaitReason::UsageLimit,
        WaitReason::Offline,
        WaitReason::Unavailable,
        WaitReason::HostLimit,
        WaitReason::HostFault,
        WaitReason::NoRunner,
    ];
}

/// What the works waited for over the span ([`System::waited`]).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WaitedFor {
    /// By each cause, in the order of [`WaitReason`]: how many stops of the works ended in the span, and how long they
    /// took, those still going on counted up to now.
    pub by: Vec<WaitedBy>,
    /// Waits whose causes the records cannot establish, including older unseparated waits.
    pub unseparated: Stopped,
    /// How long the calls and rounds that waited for a run of the project's CI took, and how long its jobs waited for a
    /// runner.
    pub ci: CiWaited,
    /// How many works held a slot and how many ran, on average and at most, against how many slots there were.
    pub occupancy: Occupancy,
    /// How many of the works the span reaches the waits and the slots are not known of: those that ended on a version
    /// of their flow that is no longer installed and kept nothing of what they waited for, or that are on no version
    /// kept.
    pub uncounted: usize,
}

/// How many stops of one cause ended in a stretch of time, and how long they took.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WaitedBy {
    pub reason: WaitReason,
    #[serde(flatten)]
    pub stopped: Stopped,
}

/// How often and how long works stopped: the stops that ended in the stretch, and the time they took within it, a stop
/// still going on counted up to now but not as one.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Stopped {
    pub stops: usize,
    pub total_ms: u64,
    /// The median and the longest of the stops that ended, in full; none where none ended.
    pub median_ms: Option<u64>,
    pub longest_ms: Option<u64>,
}

/// How long the works waited for the project's CI.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CiWaited {
    /// The calls and rounds that waited for a run and ended in the stretch, and the time they took within it.
    #[serde(flatten)]
    pub waited: Stopped,
    /// How many jobs of those runs said how long they waited for a runner, and the median and the longest of it; none
    /// where none said.
    pub jobs: usize,
    pub queued_median_ms: Option<u64>,
    pub queued_longest_ms: Option<u64>,
}

/// How many works held a slot and how many ran, over a stretch of time: the average, in thousandths of a work, weighted
/// by time, and the most at once; against the slots of every project together there were.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Occupancy {
    pub taking_avg: u64,
    pub taking_peak: usize,
    pub running_avg: u64,
    pub running_peak: usize,
    /// The most slots of every project together there were in the stretch, as the engine kept them, a number kept while
    /// every project shared one being that number; none where it kept none in the stretch.
    pub slots: Option<usize>,
    /// Whether the engine kept the slots from before the stretch began: where it did not, `slots` is what is known of it.
    pub recorded: bool,
}

/// What the works waited for in a week.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WeekWaited {
    /// How long the works stopped in the week for each cause, in the order of [`WaitReason`].
    pub total_ms: [u64; WaitReason::ALL.len()],
    /// How long the calls and rounds that waited for CI took in the week.
    pub ci_ms: u64,
    pub occupancy: Occupancy,
}

/// What the works of one project's items took: the project by the name the installation's settings give it, none for
/// the items kept before items had projects.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectSpent {
    pub project: Option<String>,
    /// What their rounds, keep-warm pings and forks that ended in the span took: `rounds` counts the rounds alone.
    pub spent: Spent,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CellSpent {
    pub flow: String,
    pub cell: String,
    pub spent: Spent,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelSpent {
    pub on: RanOn,
    pub spent: Spent,
}

/// What the rounds that ran at one level took.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LevelSpent {
    pub level: String,
    pub spent: Spent,
}

/// What a round ran on.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum RanOn {
    /// An agent's round, on this model, as its last try recorded it.
    Model { model: String },
    /// A round of the engine's own act, which runs on no model.
    Act,
    /// A round with no model recorded, not known to be an act's: an agent's round kept before the tries of a round were
    /// recorded, or a round of a cell the version its work is on does not tell, of a work on none kept among them.
    NotRecorded,
}

impl RanOn {
    /// What a round of a run of this cell of the work ran on: the model its last try recorded, where one did; else the
    /// engine's act, where the version the work is on has the cell as an engine's. A cell that version has not, or any
    /// of a work on none kept, is not known to be an act's, and its round is not recorded.
    fn of(kept: Kept<'_>, cell: &str, model: Option<&String>) -> RanOn {
        match model {
            Some(model) => RanOn::Model { model: model.clone() },
            None if (kept.cell(&CellId::from(cell))).is_some_and(|cell| !cell.agent) => RanOn::Act,
            None => RanOn::NotRecorded,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkSpent {
    pub work: u64,
    pub item: u64,
    /// What its rounds and keep-warm pings that ended in the span took: `rounds` counts the rounds alone.
    pub spent: Spent,
}

/// A work merged: when, when its first round began, and what all its rounds and keep-warm pings took.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Merged {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reviewed: Option<u64>,
    pub work: u64,
    pub item: u64,
    pub at: u64,
    pub from: Option<u64>,
    pub spent: Spent,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Cancelled {
    pub work: u64,
    pub item: u64,
    pub at: u64,
    pub why: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Added {
    pub work: u64,
    pub item: u64,
    pub at: u64,
}

/// A round given back what the round before it handed in: of this run of this cell, which began then; what it took,
/// none while it is under way; and why what came back was sent back, as the round was told it and the work's page gives
/// it ([`Given::SentBack`]).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SentBack {
    pub work: u64,
    pub item: u64,
    pub cell: String,
    pub run: u64,
    pub round: usize,
    pub began: u64,
    pub spent: Option<Spent>,
    pub unmet: Vec<Unmet>,
}

/// A round that failed: when it ended, of what kind of cause, and why, as what carried it out said.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FailedRound {
    pub work: u64,
    pub item: u64,
    pub cell: String,
    pub run: u64,
    pub round: usize,
    pub ended: u64,
    pub failure: Failure,
    pub why: String,
    pub spent: Spent,
}

/// A program run for a work that left processes running in its group as it ended, which were stopped then: which
/// program, and how many.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LeftBehind {
    pub work: u64,
    pub item: u64,
    pub of: LeftOf,
    pub at: u64,
    pub processes: usize,
}

/// One project's calls of `run_tests` on one day whose tests the budget of its fast workflow kept from their end
/// ([`work::ShortOfTime`]): how many calls, and how many of their tests the runs stopped as the budget ran out, the
/// runs did not start as it was used up, and the engine refused before they ran. A day begins at the start of its week
/// of the span, as the page cut it, and every 24 hours after it; with no week given, at midnight UTC. A call counts on
/// the day it was kept.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ShortDay {
    pub project: Option<String>,
    /// When the day begins, in milliseconds since 1970.
    pub day: u64,
    pub calls: usize,
    pub stopped: usize,
    pub not_started: usize,
    pub refused: usize,
}

/// What a program that left processes running was run for ([`work::Left`]), with the cell of the run it was run for.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum LeftOf {
    /// A try of a round of a run of an agent's cell.
    Try {
        cell: String,
        run: u64,
        round: usize,
        attempt: usize,
    },
    /// The project's check, run by a round of a run of an act's cell.
    Act { cell: String, run: u64, round: usize },
    /// The project's check, run for a call of the tool by a run of the cell.
    Call {
        cell: String,
        run: u64,
        call: u64,
        tool: String,
    },
    /// A keep-warm ping of the session of this number of the line.
    Ping { line: String, session: u32 },
    /// A fork of the session of a round of a run of an agent's cell.
    Fork { cell: String, run: u64, round: usize },
}

/// What ended past the line of its history.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum Past {
    /// A round of a run of the cell, which ended then, its cost or its time past its line: each as judged.
    Round {
        work: u64,
        item: u64,
        cell: String,
        run: u64,
        round: usize,
        ended: u64,
        judged: Judged,
    },
    /// A call of the tool by a run of the cell, which had its result then, its time or the size of its result past its
    /// line: each as judged.
    Call {
        work: u64,
        item: u64,
        cell: String,
        run: u64,
        call: u64,
        tool: String,
        done: u64,
        time: Option<Against>,
        size: Option<Against>,
    },
}

impl Past {
    /// When it ended.
    fn ended(&self) -> u64 {
        match self {
            Past::Round { ended, .. } => *ended,
            Past::Call { done, .. } => *done,
        }
    }
}

/// What is under way, against the lines of its history.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum UnderWay {
    /// A round of a run of the cell, which began then: how long it has taken so far against its line, where enough
    /// rounds tell one, and how much longer it is expected to take.
    Round {
        work: u64,
        item: u64,
        cell: String,
        run: u64,
        round: usize,
        began: u64,
        time: Option<Against>,
        #[serde(default)]
        rest: Option<Rest>,
    },
    /// A call of the tool by a run of the cell, made then, with no result yet: how long it has taken so far against
    /// its line, where enough calls of the tool tell one.
    Call {
        work: u64,
        item: u64,
        cell: String,
        run: u64,
        call: u64,
        tool: String,
        made: u64,
        time: Option<Against>,
    },
}

impl UnderWay {
    /// When it began.
    fn began(&self) -> u64 {
        match self {
            UnderWay::Round { began, .. } => *began,
            UnderWay::Call { made, .. } => *made,
        }
    }
}

/// What the calls to the model of an agent's round under way have come to so far, each measure none before a call
/// tells it: what `GET /api/v1/system/under-way` gives for each round. The lines are those of the
/// round as they were when it began.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Going {
    pub work: u64,
    pub run: u64,
    pub round: usize,
    /// The whole prompt of the latest call, in tokens.
    pub context: Option<u64>,
    /// What the calls cost so far, in millionths of a dollar, priced from the calls.
    pub cost: Option<Figure>,
    /// The error the round's program reported and has not gone on from.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reported: Option<Reported>,
}

/// An error the program of a round under way reported: its last message, and when it first reported one since it last
/// went on, in milliseconds since 1970.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Reported {
    pub message: String,
    pub since: u64,
}

impl Reported {
    pub(crate) fn of(reported: &driver::Reported) -> Reported {
        Reported {
            message: reported.message.clone(),
            since: reported.since,
        }
    }
}

/// A measure of a round under way, with the line it is judged by where the history gives one, and whether it is past
/// it, as the driver judges it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Figure {
    pub value: u64,
    pub line: Option<Line>,
    pub past: bool,
}

impl Figure {
    fn of(figure: &driver::Figure) -> Figure {
        Figure {
            value: figure.value.round() as u64,
            line: figure.line.as_ref().map(Line::of),
            past: figure.past(),
        }
    }
}

impl Going {
    /// What each agent's round under way has come to, by its work, run and round.
    pub fn of(driver: &Driver) -> Vec<Going> {
        let mut going: Vec<Going> = (driver.rounds_come_to().into_iter())
            .map(|(work, run, round, going)| Going {
                work: work.0,
                run: run.0,
                round,
                context: going.context,
                cost: going.cost.as_ref().map(Figure::of),
                reported: going.reported.as_ref().map(Reported::of),
            })
            .collect();
        going.sort_by_key(|g| (g.work, g.run, g.round));
        going
    }
}

/// Answers `GET /api/v1/system/under-way`: what the calls of each agent's round under way have come to so far. Read from
/// what the engine keeps in memory, so that a page reads it each time it is told it changed ([`service::Changed`]).
pub(crate) async fn under_way(State(handle): State<Handle>) -> Response {
    match handle.read(Going::of).await {
        Ok(going) => Json(going).into_response(),
        Err(refusal) => refused(&refusal),
    }
}

/// A measurement a machine fault not yet handled keeps from a machine.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Blocked {
    pub project: String,
    pub workflow: String,
    pub measure: String,
    pub machine: String,
    pub job: String,
    pub step: String,
    /// The observation that says the fault.
    pub observation: u64,
}

/// Answers `GET /api/v1/system/blocked`: every measurement a machine fault not yet handled keeps from a machine.
pub(crate) async fn blocked(State(handle): State<Handle>) -> Response {
    let engine_project = handle.engine_project().to_string();
    let read = move |driver: &Driver| driver.blocked_measurements(&engine_project);
    match handle.read(read).await {
        Ok(Ok(blocked)) => Json(
            blocked
                .into_iter()
                .map(|(project, refused)| Blocked {
                    project,
                    workflow: refused.workflow,
                    measure: refused.measure,
                    machine: refused.machine,
                    job: refused.job,
                    step: refused.step,
                    observation: refused.observation,
                })
                .collect::<Vec<_>>(),
        )
        .into_response(),
        Ok(Err(fault)) => fail(
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("The measurements kept from a machine cannot be read: {fault}."),
        ),
        Err(refusal) => refused(&refusal),
    }
}

/// What the works that ended a round lately spent in all their lives, as the budget counts it: how many they are, the
/// median, the ninth decile and the largest of what each spent, in millionths of a dollar, and how many of them have
/// calls whose price is not known, so that they spent more than that.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorksSpent {
    pub works: usize,
    pub median_usd_micros: u64,
    pub ninth_decile_usd_micros: u64,
    pub most_usd_micros: u64,
    pub unpriced_works: usize,
}

impl WorksSpent {
    /// What these works spent, each by its cost; none where there are none. A value at a rank is the one at that fraction
    /// of the sorted costs by the nearest rank: the one at place `ceil(fraction * works)` from one.
    fn of(mut costs: Vec<driver::budget::Cost>) -> Option<WorksSpent> {
        costs.sort_by_key(|cost| cost.usd_micros);
        let works = costs.len();
        let at = |tenths: usize| {
            costs
                .get((works * tenths).div_ceil(10).saturating_sub(1))
                .map(|cost| cost.usd_micros)
        };
        Some(WorksSpent {
            works,
            median_usd_micros: at(5)?,
            ninth_decile_usd_micros: at(9)?,
            most_usd_micros: at(10)?,
            unpriced_works: costs.iter().filter(|cost| cost.unpriced).count(),
        })
    }
}

/// What the page asks of what works spent: over how many days back from now.
#[derive(Clone, Debug, Deserialize)]
pub struct Days {
    pub days: u64,
}

/// The most days back a read of what works spent goes.
const MOST_DAYS: u64 = 365;

/// How long a day is, in milliseconds.
const DAY_MS: u64 = 86_400_000;

impl Parts {
    /// What the works spent in all their lives that had a round end in the last `days` days up to `now`, of the works
    /// whose flow ends: a work whose flow never ends has no budget, and what it spends is no figure to set one by
    /// (decision a-work-that-never-ends-is-held-to-no-budget). Each work is counted as the budget counts it
    /// ([`driver::budget::spent`]).
    pub fn works_spent(&mut self, driver: &Driver, now: work::Time, days: u64) -> Result<Option<WorksSpent>, Broken> {
        self.bring_up(driver, now)?;
        let from = now.0.saturating_sub(days.saturating_mul(DAY_MS));
        let costs = (self.reaching(Some(from)).into_iter())
            .filter(|number| {
                self.kept
                    .get(number)
                    .is_some_and(|(_, _, part)| part.by_time.round_ended_since(from))
            })
            .filter_map(|number| driver.work_listed(number))
            .filter(|listed| !listed.flow.flow.never_ends())
            .filter_map(|listed| Some(Shown::of(driver, &listed)?.spent()))
            .collect::<Vec<_>>();
        Ok(WorksSpent::of(costs))
    }
}

/// Answers `GET /api/v1/system/works-spent?days=`: what the works spent that ended a round in the last days, worked out
/// from the parts the system view keeps ([`Parts`]), which the engine's loop alone reads. The answer is `null` where no
/// such work spent anything; a count of days that is none of 1 to 365 is refused.
pub(crate) async fn works_spent(
    State(handle): State<Handle>,
    parts: Arc<Mutex<Parts>>,
    days: Result<Query<Days>, QueryRejection>,
) -> Response {
    let days = match days.map_err(|rejection| rejection.body_text()) {
        Ok(Query(Days { days })) if (1..=MOST_DAYS).contains(&days) => days,
        Ok(Query(Days { days })) => {
            return fail(
                StatusCode::BAD_REQUEST,
                format!("The days cannot be {days}: they are a whole number from 1 to {MOST_DAYS}."),
            );
        }
        Err(why) => return fail(StatusCode::BAD_REQUEST, format!("The days cannot be read: {why}.")),
    };
    let read = move |driver: &Driver, now| {
        // default: a poisoned lock over parts that each stand at their own revision is taken over.
        let mut parts = parts.lock().unwrap_or_else(PoisonError::into_inner);
        parts.works_spent(driver, now, days)
    };
    match handle.read_at(read).await {
        Ok(Ok(spent)) => Json(spent).into_response(),
        Ok(Err(broken)) => fail(
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("What the works spent cannot be shown: {}.", broken.0),
        ),
        Err(refusal) => refused(&refusal),
    }
}

/// Answers `GET /api/v1/system`, from the parts of the works these keep between reads ([`Parts`]): the engine's loop
/// alone reads and brings them up, one read after another. What the samples of the engine's load say is read from the
/// store's file off the loop first, through a connection of its own, and put into the answer ([`crate::load::Load`]);
/// where there is no file or it cannot be read, the answer says so and the rest of it is whole.
pub(crate) async fn system(
    State(handle): State<Handle>,
    parts: Arc<Mutex<Parts>>,
    span: Result<Query<Span>, QueryRejection>,
    samples: Result<Extension<store::Samples>, ExtensionRejection>,
) -> Response {
    let weeks = match span
        .map_err(|rejection| rejection.body_text())
        .and_then(|Query(span)| span.starts())
    {
        Ok(weeks) => weeks,
        Err(why) => return fail(StatusCode::BAD_REQUEST, format!("The span cannot be read: {why}.")),
    };
    let sampled = match samples {
        Ok(Extension(samples)) => {
            let span = weeks.clone();
            match tokio::task::spawn_blocking(move || samples.read(&span)).await {
                Ok(Ok(sampled)) => Ok(sampled),
                Ok(Err(fault)) => Err(service::store_fault_words(&fault)),
                Err(e) => Err(e.to_string()),
            }
        }
        Err(_) => Err("the engine keeps no samples of its load".to_string()),
    };
    let days: Vec<u64> = sampled
        .as_ref()
        .map(|sampled| sampled.days.iter().map(|day| day.day).collect())
        // default: where the samples cannot be read no day is known by them, and the days the weeks give are worked out.
        .unwrap_or_default();
    let read = move |driver: &Driver, now| {
        // Each part kept is that of a work at its revision, whatever a read before did, so a read goes on from them.
        // default: a poisoned lock over parts that each stand at their own revision is taken over.
        let mut parts = parts.lock().unwrap_or_else(PoisonError::into_inner);
        System::kept_with(driver, now, &weeks, &mut parts, &days)
    };
    match handle.read_at(read).await {
        Ok(Ok(mut system)) => {
            let load = std::mem::take(&mut system.load);
            system.load = match sampled {
                Ok(sampled) => load.with(sampled),
                Err(why) => load.unreadable(why),
            };
            Json(system).into_response()
        }
        Ok(Err(broken)) => fail(
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("The system cannot be shown: {}.", broken.0),
        ),
        Err(refusal) => refused(&refusal),
    }
}

#[cfg(test)]
mod tests {
    //! What a round is said to have run on, as the version of the flow its work is on tells its cell.

    use super::*;
    use decide::End;
    use work::Work;

    use crate::works::UnmetValue;
    use crate::works::tests::{Stored, earlier, flow};

    /// A span with nothing in it but these lists.
    fn span_of(merged: Vec<Merged>, sent_back: Vec<SentBack>, failed: Vec<FailedRound>) -> System {
        System {
            now: 0,
            from: None,
            spent: Spent::default(),
            pinged: Spent::default(),
            weeks: Vec::new(),
            by_project: Vec::new(),
            by_cell: Vec::new(),
            by_model: Vec::new(),
            by_level: Vec::new(),
            by_work: Vec::new(),
            merged,
            cancelled: Vec::new(),
            added: Vec::new(),
            sent_back,
            failed,
            past: Vec::new(),
            under_way: Vec::new(),
            tests: Vec::new(),
            left_behind: Vec::new(),
            short_of_time: Vec::new(),
            stopping: None,
            red_main: Vec::new(),
            nightly_unknown: Vec::new(),
            unreadable_main: Vec::new(),
            waited: WaitedFor::default(),
            outside_main: Vec::new(),
            load: crate::load::Load::default(),
            whole: Whole::default(),
        }
    }

    // What works spent is read by the nearest rank: of ten works the median is the fifth by cost, the ninth decile the
    // ninth and the largest the tenth; of three, the second, the third and the third; of one, it is all three; of none,
    // there is nothing. The works with a call of an unknown price are counted. Fails where a rank is read between two
    // works or the largest stands for the ninth decile.
    #[test]
    fn what_works_spent_is_read_by_the_nearest_rank_and_is_none_where_there_are_no_works() {
        let cost = |usd_micros, unpriced| driver::budget::Cost { usd_micros, unpriced };
        let of = |costs: Vec<driver::budget::Cost>| WorksSpent::of(costs);
        assert_eq!(of(Vec::new()), None);
        let figures = |works, median, ninth, most, unpriced| {
            Some(WorksSpent {
                works,
                median_usd_micros: median,
                ninth_decile_usd_micros: ninth,
                most_usd_micros: most,
                unpriced_works: unpriced,
            })
        };
        assert_eq!(of(vec![cost(7, false)]), figures(1, 7, 7, 7, 0));
        assert_eq!(
            of(vec![cost(30, false), cost(10, true), cost(20, false)]),
            figures(3, 20, 30, 30, 1)
        );
        let ten = [9, 3, 10, 1, 7, 5, 2, 8, 4, 6].map(|n| cost(n * 1_000_000, n == 6 || n == 10));
        assert_eq!(of(ten.to_vec()), figures(10, 5_000_000, 9_000_000, 10_000_000, 2));
    }

    /// What cost this many millionths of a dollar, in one round.
    fn cost(usd_micros: u64) -> Spent {
        Spent {
            usd_micros,
            rounds: 1,
            ..Spent::default()
        }
    }

    // A span of 300 merges gives the first 50, the latest first, its count, and what a merged work took on average over
    // all 300: from its first round to its merge of the works whose first round is known, and what it cost. Fails where
    // the cut list is given whole, or the averages are of the 50 rows given.
    #[test]
    fn a_span_of_300_merges_gives_50_rows_the_count_300_and_the_averages_over_all_300() {
        let merged = (0..300u64)
            .rev()
            .map(|n| Merged {
                reviewed: None,
                work: n,
                item: n,
                at: 1_000 * n + 500,
                from: (n % 2 == 0).then_some(1_000 * n),
                spent: cost(n),
            })
            .collect();
        let mut span = span_of(merged, Vec::new(), Vec::new());
        span.cut();
        assert_eq!(span.merged.len(), LISTED);
        assert_eq!(span.merged[0].work, 299, "the latest first");
        assert_eq!(span.whole.counts.merged, 300);
        // (0 + 1 + ... + 299) / 300 = 149.5, to the nearest whole.
        assert_eq!(
            span.whole.merged_average,
            Some(MergedAverage {
                took_ms: Some(500),
                usd_micros: 150
            })
        );
        assert_eq!(span_of(Vec::new(), Vec::new(), Vec::new()).whole.merged_average, None);
    }

    // The rounds sent back are counted by item over the whole span: how many each item had, each reason once for a
    // round that was told it more than once, each cell, what they took with a round under way adding nothing, and the
    // work of the latest; the items most sent back first, and of as many the one sent back latest; the first 50 given
    // and all counted. The rounds that failed are summed whole. Fails where an item's rounds are counted from the rows
    // given, or a reason told twice counts twice.
    #[test]
    fn the_rounds_sent_back_are_counted_by_item_and_summed_over_the_whole_span() {
        let reason = |key: &str, block: &str| Unmet {
            key: key.to_string(),
            values: vec![UnmetValue {
                name: "block".to_string(),
                value: block.to_string(),
            }],
        };
        let round = |item: u64, work: u64, began: u64, cell: &str, spent: Option<Spent>, unmet: Vec<Unmet>| SentBack {
            work,
            item,
            cell: cell.to_string(),
            run: 1,
            round: 1,
            began,
            spent,
            unmet,
        };
        let mut sent_back = vec![
            round(
                7,
                70,
                30,
                "I1",
                None,
                vec![reason("not_handed_in", "code"), reason("not_handed_in", "code")],
            ),
            round(7, 71, 20, "I2", Some(cost(5)), vec![reason("not_handed_in", "code")]),
            round(8, 80, 400, "I1", Some(cost(3)), vec![reason("unexplained", "path")]),
        ];
        // Sixty items sent back once each, before them.
        sent_back.extend((100..160).map(|item| round(item, item, item - 100, "I1", Some(cost(1)), Vec::new())));
        let failed = (0..80)
            .map(|n| FailedRound {
                work: n,
                item: n,
                cell: "I1".to_string(),
                run: 1,
                round: 1,
                ended: n,
                failure: Failure::Passing,
                why: "it failed".to_string(),
                spent: cost(2),
            })
            .collect();
        let mut span = span_of(Vec::new(), sent_back, failed);
        span.cut();
        assert_eq!(span.whole.counts.sent_back, 63);
        assert_eq!(span.whole.counts.sent_back_items, 62);
        assert_eq!(span.whole.sent_back_by_item.len(), LISTED);
        assert_eq!(span.sent_back.len(), LISTED);
        let first = &span.whole.sent_back_by_item[0];
        assert_eq!(
            (first.item, first.work, first.rounds, first.under_way, first.latest),
            (7, 70, 2, 1, 30)
        );
        assert_eq!(
            first.reasons,
            [Counted {
                name: "not_handed_in code".to_string(),
                rounds: 2
            }]
        );
        assert_eq!(
            first.cells,
            [
                Counted {
                    name: "I1".to_string(),
                    rounds: 1
                },
                Counted {
                    name: "I2".to_string(),
                    rounds: 1
                }
            ]
        );
        assert_eq!(first.spent, cost(5));
        // Of the items sent back once, the one sent back latest comes first, and the latest of the sixty next.
        assert_eq!(span.whole.sent_back_by_item[1].item, 8);
        assert_eq!(span.whole.sent_back_by_item[2].item, 159);
        assert_eq!(span.whole.sent_back_spent.usd_micros, 5 + 3 + 60);
        assert_eq!(span.whole.sent_back_spent.rounds, 62);
        assert_eq!((span.whole.counts.failed, span.failed.len()), (80, LISTED));
        assert_eq!(span.whole.failed_spent.usd_micros, 160);
    }

    // A project whose main is red is said to the page and the command line with its tests, the head each was red on, what
    // a test red only for its time took there with the limit, when it began and the works that wait, in the names the page
    // reads. Milliseconds; the one test of this wire shape.
    #[test]
    fn a_red_main_is_said_as_the_page_and_the_command_line_read_it() {
        let red = driver::red_main::Red {
            project: "Firn-wf".to_string(),
            since: work::Time(1_700_000_000_000),
            tests: vec![
                driver::red_main::RedTest {
                    unit: "carry".to_string(),
                    name: "tools::tests::b".to_string(),
                    head: "9f8e7d6c".to_string(),
                    over_limit: None,
                },
                driver::red_main::RedTest {
                    unit: "carry".to_string(),
                    name: "tools::tests::slow".to_string(),
                    head: "9f8e7d6c".to_string(),
                    over_limit: Some(driver::red_main::OverLimit {
                        millis: 535,
                        limit: Some(200),
                    }),
                },
            ],
            checks: vec![driver::red_main::RedCheck {
                name: "lint".to_string(),
                head: "9f8e7d6c".to_string(),
            }],
            workflows: Vec::new(),
            occurrences: Default::default(),
            runs: Default::default(),
            waiting: vec![store::WorkNumber(184)],
            nightly: Vec::new(),
        };
        let said = serde_json::to_value(RedMain::of(&red)).expect("it is said");
        assert_eq!(
            said,
            serde_json::json!({
                "project": "Firn-wf",
                "since": 1_700_000_000_000u64,
                "tests": [
                    { "unit": "carry", "name": "tools::tests::b", "head": "9f8e7d6c" },
                    {
                        "unit": "carry",
                        "name": "tools::tests::slow",
                        "head": "9f8e7d6c",
                        "overLimit": { "millis": 535, "limit": 200 },
                    },
                ],
                "checks": [{ "name": "lint", "head": "9f8e7d6c" }],
                "waiting": [184],
            })
        );
        let back: RedMain = serde_json::from_value(said).expect("it is read");
        assert_eq!(back, RedMain::of(&red));
    }

    // A nightly workflow that failed is said with the run it rests on, why it failed as far as the engine read it, and, for
    // the System view alone, the end of what the step that failed each job printed: what `wait` carries leaves that out. A
    // workflow the engine cannot say as it is is said with its reason. Milliseconds; the one test of these wire shapes.
    #[test]
    fn a_nightly_workflow_that_failed_and_one_not_known_are_said_as_the_page_and_the_command_line_read_them() {
        let failure = driver::nightly::Failure {
            workflow: "nightly.yml".to_string(),
            run: store::NightlyRun {
                id: 77,
                url: "https://github.example/actions/runs/77".to_string(),
                commit: "9f8e7d6c".to_string(),
                at: work::Time(1_700_000_100_000),
            },
            found: Some(store::NightlyFound {
                jobs: vec![store::NightlyJob {
                    name: "lint".to_string(),
                    url: None,
                    tail: Some("error: this `if` statement can be collapsed".to_string()),
                }],
                jobs_unreadable: None,
                tests: store::NightlyTests::Read {
                    failed: vec![store::NightlyTest {
                        unit: "io".to_string(),
                        name: "reads::a_file".to_string(),
                    }],
                    unbuilt: Vec::new(),
                    more: 2,
                },
            }),
            since: work::Time(1_700_000_000_000),
            occurrence: "failure".to_string(),
        };
        let red = NightlyRed::of(&failure);
        let expected = serde_json::json!({
            "workflow": "nightly.yml",
            "url": "https://github.example/actions/runs/77",
            "commit": "9f8e7d6c",
            "ended": 1_700_000_100_000u64,
            "jobs": [{ "name": "lint", "tail": "error: this `if` statement can be collapsed" }],
            "failed": [{ "unit": "io", "name": "reads::a_file" }],
            "unbuilt": [],
            "more": 2,
        });
        assert_eq!(serde_json::to_value(&red).expect("it is said"), expected);
        let mut for_wait = expected.clone();
        for_wait["jobs"] = serde_json::json!([{ "name": "lint" }]);
        assert_eq!(
            serde_json::to_value(red.clone().without_tails()).expect("it is said"),
            for_wait,
            "what a job's step printed is left out of what `wait` carries"
        );
        assert_eq!(serde_json::from_value::<NightlyRed>(expected).expect("it is read"), red);
        // A failed run whose results could not be read says no test failed in no way: that they are not known, and why.
        let mut unread = failure.clone();
        unread.found = Some(store::NightlyFound {
            jobs: Vec::new(),
            jobs_unreadable: Some("HTTP 404: Not Found".to_string()),
            tests: store::NightlyTests::Unreadable("the run uploaded no artifact test-results".to_string()),
        });
        let said = serde_json::to_value(NightlyRed::of(&unread)).expect("it is said");
        assert_eq!(said["jobsUnreadable"], "HTTP 404: Not Found");
        assert_eq!(said["testsUnreadable"], "the run uploaded no artifact test-results");
        assert_eq!(said["failed"], serde_json::json!([]));
        let unknown = driver::nightly::Unknown {
            project: "Firn-wf".to_string(),
            workflow: "nightly.yml".to_string(),
            reason: driver::nightly::Reason::Unreadable {
                why: "HTTP 502: Bad Gateway".to_string(),
                held: true,
            },
            since: work::Time(1_700_000_000_000),
        };
        let said = serde_json::to_value(NightlyUnknown::of(&unknown)).expect("it is said");
        assert_eq!(
            said,
            serde_json::json!({
                "project": "Firn-wf",
                "workflow": "nightly.yml",
                "since": 1_700_000_000_000u64,
                "reason": { "kind": "unreadable", "why": "HTTP 502: Bad Gateway", "held": true },
            })
        );
        let not_run = driver::nightly::Unknown {
            reason: driver::nightly::Reason::NotRun {
                why: "it has no run on main".to_string(),
                last: None,
            },
            ..unknown
        };
        let said = serde_json::to_value(NightlyUnknown::of(&not_run)).expect("it is said");
        assert_eq!(
            said["reason"],
            serde_json::json!({ "kind": "notRun", "why": "it has no run on main" })
        );
    }

    // A project whose main's head could not be read is said to the page and the command line with since when and why,
    // in the names the page reads. Milliseconds; the one test of this wire shape.
    #[test]
    fn a_head_of_main_that_cannot_be_read_is_said_as_the_page_and_the_command_line_read_it() {
        let unread = driver::UnreadableMain {
            project: "Firn-wf".to_string(),
            since: work::Time(1_700_000_000_000),
            why: "GitHub answered 502".to_string(),
        };
        let said = serde_json::to_value(UnreadableMain::of(&unread)).expect("it is said");
        assert_eq!(
            said,
            serde_json::json!({ "project": "Firn-wf", "since": 1_700_000_000_000u64, "why": "GitHub answered 502" })
        );
        let back: UnreadableMain = serde_json::from_value(said).expect("it is read");
        assert_eq!(back, UnreadableMain::of(&unread));
    }

    // A round with no model recorded is an act's where the version its work is on has its cell as an engine's, and is
    // not recorded otherwise. The flow installed has the merge as an act and no cell `check`; the earlier version has
    // the merge as an agent's and `check` as an act, so that a reading of the flow installed fails each case, and the
    // work on none kept too. Milliseconds.
    #[test]
    fn a_round_with_no_model_is_an_acts_as_the_version_its_work_is_on_has_its_cell() {
        let installed = flow();
        let mut outline = flow::Outline::of(&installed);
        let merge = (outline.cells.iter_mut())
            .find(|c| c.id.as_str() == "merge")
            .expect("the merge");
        let mut check = merge.clone();
        merge.agent = true;
        check.id = CellId::from("check");
        outline.cells.push(check);
        let on = earlier(outline);
        let work = Work::default();
        let stored = Stored::new(&installed.name);
        let kept = stored.kept(&installed, &on, &work);
        assert_eq!(RanOn::of(kept, "check", None), RanOn::Act);
        assert_eq!(RanOn::of(kept, "merge", None), RanOn::NotRecorded);
        let model = "a-model".to_string();
        assert_eq!(RanOn::of(kept, "merge", Some(&model)), RanOn::Model { model });
        let none = driver::On::NotKept { end: End::Merged };
        let kept = stored.kept(&installed, &none, &work);
        assert_eq!(RanOn::of(kept, "merge", None), RanOn::NotRecorded);
    }
}
