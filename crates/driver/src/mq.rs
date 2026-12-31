//! The project's merge queue. A work offers one reviewed head. Only a work still waiting
//! at the merge can be gathered. The batch owns its snapshot until it closes.

use super::{Driver, Event, Fault, Held, Source, Standing, Time, Todo, WorkNumber, running, turn};
use decide::{BlockId, Decision, Outsider, Seq};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::collections::BTreeMap;
use work::Work;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Member {
    pub work: u64,
    pub item: u64,
    pub head: String,
    pub entry: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Admission {
    pub member: Member,
    /// The title its merge into main takes.
    pub name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Batch {
    pub number: u64,
    pub base: String,
    pub works: Vec<Member>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct Withdrawn {
    pub number: u64,
    pub reasons: BTreeMap<u64, String>,
}

pub fn encode(data: &impl Serialize) -> String {
    serde_json::to_string(data).expect("batch records have string or integer keys")
}

pub fn latest(work: &Work, block: &BlockId) -> Option<Seq> {
    decide::latest_version(&work.records, block, None)
}

pub fn read<T: DeserializeOwned>(work: &Work, block: &BlockId) -> Result<Option<T>, String> {
    let Some(at) = latest(work, block) else { return Ok(None) };
    read_at(work, block, at)
}

/// What the version of the block at this place holds.
pub fn read_at<T: DeserializeOwned>(work: &Work, block: &BlockId, at: Seq) -> Result<Option<T>, String> {
    let text = work.content(block, at)?.ok_or_else(|| format!("Missing {block}"))?;
    serde_json::from_str(&text)
        .map(Some)
        .map_err(|why| format!("Cannot read {block}: {why}"))
}

pub fn value(work: &Work, block: &BlockId) -> Option<String> {
    decide::version_view(&work.records, block, latest(work, block)?)?.value
}

pub fn source(flow: &flow::Compiled, name: &str) -> Option<BlockId> {
    flow.blocks
        .iter()
        .find(|(_, b)| b.writers.outside.as_deref() == Some(name))
        .map(|(id, _)| id.clone())
}

pub fn output(flow: &flow::Compiled, act: &str) -> Option<BlockId> {
    field(flow, act, 0)
}

pub fn field(flow: &flow::Compiled, act: &str, index: usize) -> Option<BlockId> {
    let i = flow.cells.iter().position(|c| c.act.as_deref() == Some(act))?;
    flow.flow.cells()[i].outputs.get(index).cloned()
}

pub fn batches(flow: &flow::Compiled, work: &Work) -> bool {
    source(flow, "merge_mode").is_some_and(|b| value(work, &b).as_deref() == Some("batches"))
}

pub(super) fn waits(held: &Held) -> bool {
    if held.standing != Standing::Going
        || !batches(&held.flow, &held.work)
        || !running::runs(&held.flow, &held.work)
        || decide::paused(&held.work.records)
        || running::waits_for_items(&held.flow, &held.work)
    {
        return false;
    }
    let Some(block) = output(&held.flow, "enter") else {
        return false;
    };
    if value(&held.work, &block).as_deref() != Some("yes") {
        return false;
    }
    let Decision::Wait { at, .. } = decide::decide(&held.flow.flow, &held.work.records) else {
        return false;
    };
    held.flow
        .cells
        .iter()
        .any(|c| c.id == at && c.act.as_deref() == Some("merge"))
}

pub fn open(flow: &flow::Compiled, work: &Work) -> Result<Option<Batch>, String> {
    let Some(block) = output(flow, "gather") else {
        return Ok(None);
    };
    if output(flow, "land").and_then(|closed| latest(work, &closed)) >= latest(work, &block) {
        return Ok(None);
    }
    read(work, &block)
}

/// Each version records the exits since the previous membership. Retaining the
/// heads distinguishes a new offer by the same work after a recall.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct Movement {
    pub waiting: Vec<Member>,
    pub batch: Option<u64>,
    pub inside: Vec<Member>,
    pub left: Vec<Exit>,
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Exit {
    pub member: Member,
    pub batch: Option<u64>,
    pub outcome: Outcome,
    pub reason: String,
    pub next: Next,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Next {
    Batch,
    Engineer,
    Owner,
    Dependency,
    Nobody,
}
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum Outcome {
    Gathered,
    Withdrawn,
    Landed,
}

impl Driver {
    fn departure(&self, member: &Member) -> (String, Next) {
        let Some(h) = self.whole(WorkNumber(member.work)) else {
            return ("Work no longer available.".into(), Next::Owner);
        };
        if let Standing::Ended(end) = h.standing {
            return (format!("Work ended ({end:?})."), Next::Nobody);
        }
        if let Some(why) = &h.item.hold {
            return (why.clone(), Next::Owner);
        }
        if !running::runs(&h.flow, &h.work) || decide::paused(&h.work.records) {
            return ("Work stopped or paused.".into(), Next::Owner);
        }
        if running::waits_for_items(&h.flow, &h.work) {
            return ("A dependency reopened.".into(), Next::Dependency);
        }
        (
            "The reviewed head or a condition for entry changed.".into(),
            Next::Engineer,
        )
    }

    fn mq_write(
        &mut self,
        now: Time,
        number: WorkNumber,
        name: &str,
        content: String,
        choice: Option<&str>,
        todos: &mut Vec<Todo>,
    ) -> Result<(), Fault> {
        let Some(held) = self.works.going(&number) else {
            return Ok(());
        };
        let Some(block) = source(&held.flow, name) else {
            return Ok(());
        };
        let text_queue = name == "queue";
        let content = if text_queue && choice == Some("empty") {
            String::new()
        } else {
            content
        };
        if latest(&held.work, &block)
            // default: an unreadable old copy cannot prove that the new write is redundant.
            .and_then(|at| held.work.content(&block, at).ok().flatten())
            .as_deref()
            == Some(content.as_str())
            && (text_queue || choice == value(&held.work, &block).as_deref())
        {
            return Ok(());
        }
        let from = Source::OutsideWrite { block: block.clone() };
        let event = Event::Wrote {
            block,
            content,
            by: Outsider::Outside,
            matters: choice != Some("open") && name != "reservation",
            value: choice.filter(|_| !text_queue).map(String::from),
        };
        self.step_one(now, number, (from, event), false, todos)
    }

    pub(super) fn sync_queues(&mut self, now: Time, todos: &mut Vec<Todo>) -> Result<(), Fault> {
        let roots: Vec<_> = self
            .works
            .unsettled()
            .filter(|h| h.on.root_role() == Some(flow::Root::Batch) && h.standing == Standing::Going)
            .filter_map(|h| Some((h.item.project.clone()?, h.head.number)))
            .collect();
        for (project, root) in roots {
            let of_project = |h: &&Held| h.item.project.as_deref() == Some(&project);
            // After a restart a recorded switch stands even before the declaration arrives.
            if !self.batches_started.contains(&project)
                && !self.batches_declared.contains(&project)
                && !self
                    .works
                    .unsettled()
                    .filter(of_project)
                    .any(|h| batches(&h.flow, &h.work))
            {
                continue;
            }
            // A lot already checking or pushing keeps the turn until it ends.
            if self.works.unsettled().filter(of_project).any(|h| {
                matches!(h.turned.now(), Some(turn::Stood::Holds { .. }))
                    || (h.standing == Standing::Going && h.work.merge_may_have_landed() && !batches(&h.flow, &h.work))
            }) {
                continue;
            }
            let numbers: Vec<_> = self
                .works
                .unsettled()
                .filter(of_project)
                .filter(|h| {
                    h.standing == Standing::Going
                        && !batches(&h.flow, &h.work)
                        && source(&h.flow, "merge_mode").is_some()
                })
                .map(|h| h.head.number)
                .collect();
            for number in numbers {
                self.mq_write(now, number, "merge_mode", "batches".into(), Some("batches"), todos)?;
            }
            self.batches_started.insert(project.clone());
            let fault = |why| Fault::RequiredEntryRefused { work: root, why };
            let Some(held) = self.works.going(&root) else { continue };
            // Closed with the item over it, as its works are, the open batch stays as it is until that opens again.
            let closed = !running::runs(&held.flow, &held.work);
            let batch = open(&held.flow, &held.work).map_err(fault)?;
            let landing = reservation(&held.flow, &held.work);
            let mut withdrawn = source(&held.flow, "withdrawn")
                .map(|b| read::<Withdrawn>(&held.work, &b))
                .transpose()
                .map_err(fault)?
                .flatten()
                // default: before the first withdrawal there are none.
                .unwrap_or_default();
            // default: before Gather runs nothing is assembled.
            let parts = parts(&held.flow, &held.work).map_err(fault)?.unwrap_or_default();
            let moves = source(&held.flow, "departures").ok_or_else(|| fault("Missing queue history".into()))?;
            // default: a new queue has no previous membership.
            let prior = read::<Movement>(&held.work, &moves).map_err(fault)?.unwrap_or_default();
            let places = self.places(&self.standings());
            let mut waiting = Vec::new();
            for h in self.works.unsettled().filter(of_project).filter(|h| waits(h)) {
                let block = output(&h.flow, "enter").expect("the work entered");
                let admission = read::<Admission>(&h.work, &block)
                    .map_err(fault)?
                    .ok_or_else(|| fault("Missing admission".into()))?;
                let member = admission.member;
                waiting.push((
                    (
                        !h.item.queue_first,
                        // default: a work outside the order follows the ordered works.
                        places.get(&h.head.number).copied().unwrap_or(usize::MAX),
                        member.work,
                    ),
                    member,
                ));
            }
            waiting.sort_by_key(|(k, _)| *k);
            let mut queue: Vec<_> = waiting.into_iter().map(|(_, m)| m).collect();
            let is_open = batch.is_some()
                || self.works.going(&root).is_some_and(|h| {
                    h.flow
                        .cells
                        .iter()
                        .any(|c| c.act.as_deref() == Some("gather") && h.work.run_under_way(&c.id).is_some())
                });
            let mut movement = Movement {
                batch: batch.as_ref().map(|b| b.number),
                ..Default::default()
            };
            if let Some(batch) = batch {
                if withdrawn.number != batch.number {
                    withdrawn = Withdrawn {
                        number: batch.number,
                        ..Default::default()
                    };
                }
                for m in &batch.works {
                    if withdrawn.reasons.contains_key(&m.work) {
                        continue;
                    }
                    if landing.as_deref() == Some("landed") {
                        continue;
                    }
                    if let Some(i) = queue.iter().position(|w| w == m) {
                        queue.remove(i);
                        movement.inside.push(m.clone());
                    } else if closed || landing.as_deref() == Some("reserved") {
                        // The push alone can decide the fate of a reserved work.
                        movement.inside.push(m.clone());
                    } else {
                        let (why, _) = self.departure(m);
                        withdrawn.reasons.insert(m.work, why);
                    }
                }
                if !withdrawn.reasons.is_empty() {
                    self.mq_write(now, root, "withdrawn", encode(&withdrawn), None, todos)?;
                }
            }
            if prior.waiting != queue || prior.inside != movement.inside || prior.batch != movement.batch {
                for (from, m) in prior
                    .waiting
                    .iter()
                    .map(|m| (None, m))
                    .chain(prior.inside.iter().map(|m| (prior.batch, m)))
                {
                    if (from.is_none() && queue.contains(m)) || (from.is_some() && movement.inside.contains(m)) {
                        continue;
                    }
                    let (outcome, reason, next) = if movement.inside.contains(m) {
                        (Outcome::Gathered, "Gathered for checking.".into(), Next::Batch)
                    } else if from.is_some() && landing.as_deref() == Some("landed") {
                        (Outcome::Landed, format!("On main at {}.", parts.tip), Next::Nobody)
                    } else if from == Some(withdrawn.number)
                        && let Some(why) = withdrawn.reasons.get(&m.work)
                    {
                        (Outcome::Withdrawn, why.clone(), self.departure(m).1)
                    } else {
                        let (reason, next) = self.departure(m);
                        (Outcome::Withdrawn, reason, next)
                    };
                    movement.left.push(Exit {
                        outcome,
                        member: m.clone(),
                        batch: from,
                        reason,
                        next,
                    });
                }
                movement.waiting = queue.clone();
                self.mq_write(now, root, "departures", encode(&movement), None, todos)?;
            }
            let state = if is_open {
                "open"
            } else if queue.is_empty() {
                "empty"
            } else {
                "waiting"
            };
            self.mq_write(now, root, "queue", encode(&queue), Some(state), todos)?;
        }
        Ok(())
    }
}

/// The branch of the open batch, as the rules in `flow/agents/rules/batch.md` have it. It lands as it stands.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct Parts {
    pub date: u64,
    /// The newest commit of main the branch holds: its base, or one merged into it later.
    pub main: String,
    /// The merge of each work, in the order they stand.
    pub steps: Vec<Step>,
    /// The commits after them, in the order they stand.
    pub later: Vec<Later>,
    pub tip: String,
    /// The works that did not merge, for the mender to merge onto `tip` in this order.
    pub left: Vec<Member>,
    /// The commit of main that did not merge, for the mender to merge after them.
    pub takes: Option<String>,
    /// How the mender resolved conflicts.
    pub resolved: Vec<Resolved>,
    /// Repairs to put on the branch again once every work is on it.
    pub pending: Vec<String>,
    /// Repairs that no longer apply, for the mender to make again where they are still needed.
    pub lost: Vec<String>,
    /// The tip the review last judged.
    pub judged: Option<String>,
    /// The mends handed in since a whole check passed or the architect was told, each after a failed one.
    pub failures: usize,
    /// Whether a question of the mender's was open as it was assembled, and no mend came since the answer.
    pub asked: bool,
    /// What the mender had checked again with nothing changed. It may ask that once of each.
    pub repeated: Vec<String>,
}

/// A commit after the works' merges.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Later {
    pub commit: String,
    /// The commit of main it merges. A repair merges none.
    pub main: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Step {
    pub member: Member,
    pub commit: String,
}

/// How the mender left the files of a conflict with this head, a work's or main's. It holds wherever the same sides
/// meet.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Resolved {
    pub head: String,
    pub message: String,
    pub sides: String,
    pub files: String,
}

impl Parts {
    pub fn resolved(&self, head: &str) -> Option<&Resolved> {
        self.resolved.iter().find(|r| r.head == head)
    }

    /// How the mender resolved each conflict of the branch, in the order they stand on it.
    pub fn resolutions(&self) -> Vec<&Resolved> {
        let works = self.steps.iter().map(|s| &s.member.head);
        let heads = works.chain(self.later.iter().filter_map(|l| l.main.as_ref()));
        heads.filter_map(|head| self.resolved(head)).collect()
    }

    /// Whether the mender still has something to put on the branch, or an answer to act on.
    pub fn unfinished(&self) -> bool {
        !self.left.is_empty() || self.takes.is_some() || !self.lost.is_empty() || self.asked
    }

    /// Whether the branch holds something of the mender's that the review has not judged.
    pub fn unjudged(&self) -> bool {
        let works = self.steps.iter().map(|s| (&s.commit, Some(&s.member.head)));
        let later = self.later.iter().map(|l| (&l.commit, l.main.as_ref()));
        let made: Vec<_> = works.chain(later).collect();
        let judged = made
            .iter()
            .position(|(commit, _)| Some(*commit) == self.judged.as_ref());
        // default: with no judged commit on the branch all of it is unjudged.
        made[judged.map_or(0, |at| at + 1)..]
            .iter()
            .any(|(_, head)| head.is_none_or(|head| self.resolved(head).is_some()))
    }
}

/// How many mends in a row may follow failed checks before the architect must be told what is stuck.
pub const UNTOLD: usize = 3;

pub(super) fn checked_batch(flow: &flow::Compiled, work: &Work, at: Seq) -> Option<(WorkNumber, String)> {
    let id = field(flow, "gather", 2)?;
    let place = decide::latest_version(&work.records, &id, Some(at))?;
    // default: no timing is attributed if the old assembly cannot be read.
    let text = work.content(&id, place).ok()??;
    // default: an unrecognised historical assembly gives no timing.
    let parts: Parts = serde_json::from_str(&text).ok()?;
    Some((WorkNumber(parts.steps.last()?.member.work), parts.tip))
}

pub fn parts(flow: &flow::Compiled, work: &Work) -> Result<Option<Parts>, String> {
    let Some(id) = field(flow, "gather", 2) else {
        return Ok(None);
    };
    read(work, &id)
}

pub fn text(work: &Work, block: &BlockId) -> Result<String, String> {
    let at = latest(work, block).ok_or_else(|| format!("Missing {block}"))?;
    Ok(work
        .content(block, at)?
        .ok_or_else(|| format!("Missing {block}"))?
        .to_string())
}

/// The lines of a failed whole check that each name one thing that failed.
pub const FAILED: &str = "- ";
/// What ends the name of one that `run_tests` cannot run, as a workflow of another system or a unit that did not build.
pub const UNRUN: &str = " (`run_tests` cannot run it)";

/// What the latest whole check names as failed.
pub fn failed_names(flow: &flow::Compiled, work: &Work) -> Vec<String> {
    // default: with no check there is no failure to name.
    let said = output(flow, "whole").and_then(|block| text(work, &block).ok());
    // default: as above.
    said.unwrap_or_default()
        .lines()
        .filter_map(|line| line.strip_prefix(FAILED))
        .map(str::to_owned)
        .collect()
}

/// What only the records tell of a return in the batch: what the mender may hand in, and that a point refused twice
/// goes to the architect.
pub(super) fn judge_return(held: &Held, run: decide::RunId, came: &mut engine::Came) {
    let (flow, work) = (&held.flow, &held.work);
    // Read the current queue as the close is accepted, including arrivals during the push.
    if let Some(closed) = output(flow, "land")
        && came.writes.iter().any(|w| w.block == closed)
        && let Some(queue) = source(flow, "queue")
        && text(work, &queue).is_ok_and(|q| q != "[]" && !q.is_empty())
        && let Some(next) = field(flow, "land", 1)
        // default: an unreadable batch cannot start a successor. Queue sync refuses it.
        && let Ok(Some(batch)) = open(flow, work)
    {
        came.writes.push(work::Handed {
            block: next,
            content: batch.number.to_string(),
            matters: true,
            value: None,
        });
    }
    let Some(roles) = &flow.batch else { return };
    let (mend, verdict) = (&roles.action, &roles.approval);
    let cells = flow.flow.cells();
    let Some((judge, talk)) = cells
        .iter()
        .find_map(|c| Some((&c.id, &c.verdicts.get(verdict)?.dialogue)))
    else {
        return;
    };
    let Some(cell) = work.records.started_of(run).map(|started| &started.cell) else {
        return;
    };
    let mut refuse = |why: &str| came.found.push(decide::run::Unmet::Unreadable { why: why.into() });
    let assembly = output(flow, "gather").and_then(|b| latest(work, &b));
    if cell == judge
        && came
            .writes
            .iter()
            .any(|w| &w.block == verdict && w.value.as_deref() == Some("no"))
        && decide::version_from_end(&flow.flow, &work.records, talk, 4, None) > assembly
        && !came.said.waits()
        && !work
            .records
            .questions
            .iter()
            .any(|q| &q.cell == judge && Some(q.at) > assembly)
    {
        refuse(
            "The mender disputed this point twice. Ask the architect to settle it, with a question that waits and each \
             side as an option.",
        );
        return;
    }
    if !flow.flow.place(cell).is_some_and(|i| cells[i].outputs.contains(mend)) {
        return;
    }
    let whole = output(flow, "whole");
    let checked = whole.as_ref().and_then(|b| latest(work, b));
    let red = |block: &BlockId| latest(work, block) >= assembly && value(work, block).as_deref() == Some("no");
    let failed = whole.as_ref().is_some_and(red);
    // default: Gather refuses a missing assembly before it can use a mend.
    let parts = parts(flow, work).ok().flatten().unwrap_or_default();
    let asking = asking(work, cell, &came.said.questions);
    let Some(write) = came.writes.iter_mut().find(|w| &w.block == mend) else {
        let due = failed || field(flow, "gather", 1).as_ref().is_some_and(red);
        if due && !asking && came.asks.is_empty() && !came.stopped {
            refuse(&format!(
                "Hand in `{mend}` once every conflict and failure is mended, or ask the architect a question."
            ));
        }
        return;
    };
    // A mend always calls for a new assembly, even in the same words.
    write.matters = true;
    let told = |m: &work::talk::Talked| {
        m.to == work::talk::Who::Architect && matches!(m.who, work::talk::Who::Line(_)) && Some(m.at) > checked
    };
    if failed && parts.failures >= UNTOLD && !work.talked.iter().any(told) {
        refuse(
            "Four whole checks failed in a row. First tell the architect with `conversation` what is stuck and how you \
             mean to go on.",
        );
    } else if again(&write.content) {
        let failed_before = failed_names(flow, work);
        if !failed || parts.unfinished() {
            refuse("Only a failed whole check can run again with nothing changed.");
        } else if let Some(name) = failed_before.iter().find(|name| parts.repeated.contains(name)) {
            refuse(&format!(
                "{name} was checked again before with nothing changed. Mend its cause."
            ));
        } else if let Some(name) = not_passed_again(work, &parts.tip, checked, &failed_before) {
            refuse(&format!(
                "Have `run_tests` run what failed on {}, and say which call passed. {name} has not passed since the \
                 check.",
                parts.tip
            ));
        }
    }
    // Unreadable has no block. A rejected mend must not survive into a corrected answer.
    if !came.found.is_empty() {
        came.writes.retain(|w| &w.block != mend);
    }
}

/// What a mend says that changes nothing and has the whole check run again, and what any other begins with. They are no
/// values of a choice, as the same choice made twice runs no cell again.
pub const AGAIN: &str = "check_again";
pub const DONE: &str = "done";

pub fn again(mend: &str) -> bool {
    mend.split_whitespace().next() == Some(AGAIN)
}

/// Whether a question of this cell is open: what its return asks or withdraws now stands before what it asked earlier.
pub fn asking(work: &Work, cell: &decide::CellId, now: &[work::Question]) -> bool {
    let mut asked: BTreeMap<&str, bool> = decide::questions::unanswered(&work.records, None)
        .into_iter()
        .map(|(name, one)| (name, &one.latest.cell == cell))
        .collect();
    for question in now {
        match question {
            work::Question::Asked { name, .. } => asked.insert(name, true),
            work::Question::Withdrawn { name, .. } => asked.insert(name, false),
        };
    }
    asked.into_values().any(|open| open)
}

/// Whether an answer to a question of this cell waits to be acted on: no finished run of the cell was given it.
pub fn answered(flow: &flow::Compiled, work: &Work, cell: &decide::CellId) -> bool {
    let records = &work.records;
    let Some((run, _, finished)) = records.latest_run_of([cell]) else {
        return false;
    };
    let told = engine::asked::questions_of(flow, cell)
        .filter(|_| finished)
        .and_then(|block| records.told(records.started_of(run)?, block, None));
    decide::questions::open_or_answered_since(records, Seq(u64::MAX), told)
        .values()
        .any(|one| one.stands() && &one.latest.cell == cell && one.answer.is_some_and(|a| Some(a.at) > told))
}

/// The first of what failed that no call of `run_tests` ran and passed on this commit after the whole check, though one
/// could.
fn not_passed_again<'a>(work: &Work, tip: &str, checked: Option<Seq>, failed: &'a [String]) -> Option<&'a String> {
    let calls: Vec<_> = (work.timed.iter())
        .filter(|read| Some(read.at) > checked)
        .map(|read| &read.reading)
        .filter(|read| read.commit == tip && read.asking.starts_with("call/"))
        .collect();
    let passed = |name: &String| {
        calls.iter().any(|read| {
            let jobs = || read.jobs.iter().map(|job| (&job.name, job.passed == Some(true)));
            read.tests.iter().any(|t| t.passed && t.test.name == name)
                || jobs().any(|(job, passed)| passed && job == name)
                || (&read.workflow == name && !read.jobs.is_empty() && jobs().all(|(_, passed)| passed))
        })
    };
    failed.iter().find(|name| !name.ends_with(UNRUN) && !passed(name))
}

/// Every request and its outcome refer to the same immutable assembly.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Landing {
    Reserve,
    Released,
    Landed,
}

pub fn reservation(flow: &flow::Compiled, work: &Work) -> Option<String> {
    let block = source(flow, "reservation")?;
    if latest(work, &block) <= output(flow, "land").and_then(|b| latest(work, &b)) {
        return None;
    }
    value(work, &block)
}

pub(super) fn in_landing(h: &Held) -> bool {
    reserved(h) || (h.work.merge_may_have_landed() && batches(&h.flow, &h.work))
}

pub(super) fn reserved(h: &Held) -> bool {
    h.on.root_role() == Some(flow::Root::Batch)
        && matches!(reservation(&h.flow, &h.work).as_deref(), Some("reserved" | "landed"))
}

impl Driver {
    /// No reply goes to the host until the store has committed the entire list.
    pub fn batch_landing(
        &mut self,
        now: Time,
        root: WorkNumber,
        run: decide::RunId,
        tip: &str,
        action: Landing,
    ) -> Result<(bool, Vec<Todo>), Fault> {
        if !self.open_watch(None)?
            && let Err(f) = self.store.open_scope()
        {
            let fault = Fault::Store(f);
            self.stop(fault.clone(), false);
            return Err(fault);
        }
        let result = self.batch_in_scope(now, root, run, tip, action);
        if let Err(f) = &result {
            self.stop(f.clone(), false);
        }
        self.close_watch_of_fault(true, result)
    }

    fn batch_in_scope(
        &mut self,
        now: Time,
        root: WorkNumber,
        run: decide::RunId,
        tip: &str,
        action: Landing,
    ) -> Result<(bool, Vec<Todo>), Fault> {
        let mut todos = vec![];
        let fault = |why| Fault::RequiredEntryRefused { work: root, why };
        let Some(h) = self.works.going(&root) else {
            return Ok((false, todos));
        };
        if h.on.root_role() != Some(flow::Root::Batch)
            || !h
                .flow
                .cells
                .iter()
                .any(|c| c.act.as_deref() == Some("land") && h.work.run_under_way(&c.id) == Some(run))
        {
            return Ok((false, todos));
        }
        let Some(batch) = open(&h.flow, &h.work).map_err(fault)? else {
            return Ok((false, todos));
        };
        let parts = parts(&h.flow, &h.work)
            .map_err(fault)?
            .ok_or_else(|| fault("Missing assembly".into()))?;
        if parts.tip != tip || parts.steps.is_empty() {
            return Ok((false, todos));
        }
        let status = reservation(&h.flow, &h.work);
        if status.as_deref() == Some("landed") {
            return Ok((action == Landing::Landed, todos));
        }
        let sent = status.as_deref() == Some("reserved");
        if sent && action == Landing::Reserve {
            return Ok((true, todos));
        }
        if !sent && action == Landing::Released {
            return Ok((true, todos));
        }
        if !sent && action == Landing::Landed {
            return Ok((false, todos));
        }
        let project = h.item.project.clone().ok_or_else(|| fault("Missing project".into()))?;
        if !sent {
            let removed = source(&h.flow, "withdrawn").ok_or_else(|| fault("Missing withdrawals".into()))?;
            let assembled = output(&h.flow, "gather").and_then(|b| latest(&h.work, &b));
            if latest(&h.work, &removed) > assembled
                || !running::runs(&h.flow, &h.work)
                || decide::paused(&h.work.records)
            {
                return Ok((false, todos));
            }
            let mut withdrawn = read::<Withdrawn>(&h.work, &removed)
                .map_err(fault)?
                .filter(|w| w.number == batch.number)
                // default: withdrawals of an earlier batch do not apply to this one.
                .unwrap_or_else(|| Withdrawn {
                    number: batch.number,
                    ..Default::default()
                });
            let expected: Vec<_> = batch
                .works
                .iter()
                .filter(|m| !withdrawn.reasons.contains_key(&m.work))
                .collect();
            let landing: Vec<_> = parts.steps.iter().map(|s| &s.member).collect();
            if expected.len() != landing.len() || expected.iter().any(|m| !landing.contains(m)) {
                return Ok((false, todos));
            }
            for step in &parts.steps {
                let n = WorkNumber(step.member.work);
                let current = self
                    .works
                    .going(&n)
                    .filter(|w| w.item.project.as_ref() == Some(&project) && waits(w))
                    .and_then(|w| output(&w.flow, "enter").map(|b| (w, b)))
                    .map(|(w, b)| read::<Admission>(&w.work, &b))
                    .transpose()
                    .map_err(fault)?
                    .flatten();
                if current.as_ref().is_none_or(|a| a.member != step.member) {
                    withdrawn
                        .reasons
                        .insert(n.0, "The work or its reviewed head changed.".into());
                    self.mq_write(now, root, "withdrawn", encode(&withdrawn), None, &mut todos)?;
                    return Ok((false, self.filled(now, todos)?));
                }
            }
            if action != Landing::Reserve {
                return Ok((false, todos));
            }
            self.mq_write(now, root, "reservation", tip.into(), Some("reserved"), &mut todos)?;
            if !self.works.going(&root).is_some_and(reserved) {
                return Err(fault("The reservation was refused.".into()));
            }
        }
        let landed = action == Landing::Landed;
        for s in parts.steps {
            let n = WorkNumber(s.member.work);
            let member = self.works.going(&n).ok_or_else(|| fault(format!("Missing {n}")))?;
            let checked = s.commit;
            let event = if sent {
                let pull = member
                    .work
                    .records
                    .merge_sent
                    .iter()
                    .rev()
                    .find(|m| m.checked == checked)
                    .ok_or_else(|| fault("Missing reservation".into()))?
                    .pull;
                Event::MergeSettled { pull, checked, landed }
            } else {
                // default: zero is the local host, which has no pull request.
                let pull = member.work.pulls.last().map_or(0, |p| p.number);
                Event::MergeSent { pull, checked }
            };
            todos.extend(
                self.happened_by_in_scope(now, n, None, event)
                    .map_err(|why| fault(format!("Cannot record landing of {n}: {why:?}")))?,
            );
            if self.whole(n).is_none_or(|h| {
                h.work.merge_may_have_landed() != (!sent || landed)
                    || (landed && h.standing != Standing::Ended(decide::End::Merged))
            }) {
                return Err(fault(format!("{n} did not keep the landing")));
            }
        }
        if sent {
            let result = if landed { "landed" } else { "released" };
            self.mq_write(now, root, "reservation", tip.into(), Some(result), &mut todos)?;
            if self
                .works
                .going(&root)
                .and_then(|h| reservation(&h.flow, &h.work))
                .as_deref()
                != Some(result)
            {
                return Err(fault("Cannot settle the reservation".into()));
            }
        }
        Ok((true, self.filled(now, todos)?))
    }
}

/// A completion with no code still checks its evidence against today's main.
pub(super) fn quiet_main(h: &Held) -> bool {
    if reserved(h) {
        return true;
    }
    if !batches(&h.flow, &h.work) || output(&h.flow, "enter").is_none() {
        return false;
    }
    !h.flow.cells.iter().enumerate().any(|(i, c)| {
        c.act.as_deref() == Some("check_completion") && h.flow.flow.cells()[i].applies.iter().any(|cond| {
            matches!(cond, decide::Condition::Is { block, value: wanted } if value(&h.work, block).as_ref() == Some(wanted))
        })
    })
}

/// A work waiting on its own merge can be in exactly one of these places.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", tag = "kind")]
pub enum Position {
    Queue { before: usize },
    Batch { number: u64, phase: Phase, works: Vec<u64> },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Phase {
    Gathering,
    Checking,
    Mending,
    Reviewing,
    Landing,
    Waiting,
}

impl Driver {
    pub fn mq_position(&self, number: WorkNumber) -> Option<Position> {
        let work = self.works.going(&number)?;
        let own = work.on.root_role() == Some(flow::Root::Batch);
        if !own && !waits(work) {
            return None;
        }
        let project = work.item.project.as_deref()?;
        let root = self.root_for(project, flow::Root::Batch)?;
        let h = self.works.going(self.of_item.get(&root)?)?;
        let (flow, work) = (&h.flow, &h.work);
        // default: an unreadable queue has no position to show.
        if let Some(batch) = open(flow, work).ok()? {
            let removed = read::<Withdrawn>(work, &source(flow, "withdrawn")?)
                // default: a read fault hides the position.
                .ok()?
                .filter(|w| w.number == batch.number)
                // default: a new batch starts with no withdrawals.
                .unwrap_or_default();
            let works: Vec<_> = batch
                .works
                .iter()
                .map(|m| m.work)
                .filter(|w| !removed.reasons.contains_key(w))
                .collect();
            if own || works.contains(&number.0) {
                let running = flow.cells.iter().find(|c| work.run_under_way(&c.id).is_some());
                let phase = match running {
                    Some(c) => match c.act.as_deref() {
                        Some("gather") => Phase::Gathering,
                        Some("whole") => Phase::Checking,
                        Some("land") => Phase::Landing,
                        _ if c.reads_only => Phase::Reviewing,
                        _ => Phase::Mending,
                    },
                    None => Phase::Waiting,
                };
                return Some(Position::Batch {
                    number: batch.number,
                    phase,
                    works,
                });
            }
        }
        // default: there is no position to show without a readable queue.
        let queue = read::<Vec<Member>>(work, &source(flow, "queue")?).ok()??;
        let before = queue.iter().position(|w| w.work == number.0)?;
        Some(Position::Queue { before })
    }
}
