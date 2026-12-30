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
    pub title: String,
    pub item_title: String,
    pub dependencies: Vec<u64>,
    pub about: String,
    pub message: String,
    pub merges: bool,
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
    Architect,
    Owner,
    Overseer,
    Dependency,
    Nobody,
}
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum Outcome {
    Gathered,
    Withdrawn,
    SentBack,
    Requeued,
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

    fn mq_pause(&mut self, now: Time, number: WorkNumber, why: String, todos: &mut Vec<Todo>) -> Result<(), Fault> {
        let event = Event::Paused {
            by: decide::Pauser::Engine,
            why: Some(why),
            waits_for: vec![],
            batch: None,
        };
        self.step_one(now, number, (Source::Carrier, event), false, todos)
    }

    fn send_back(
        &mut self,
        now: Time,
        project: &str,
        (batch, number): (u64, WorkNumber),
        (why, disputed): (&str, bool),
        todos: &mut Vec<Todo>,
    ) -> Result<(), Fault> {
        let Some(h) = self.works.going(&number) else {
            return Ok(());
        };
        let Some(block) = source(&h.flow, "batch_return") else {
            return Ok(());
        };
        let prefix = format!("Batch {batch} ");
        let mut repeated = false;
        for at in decide::version_places(&h.work.records, &block, None) {
            let Some(text) = h.work.content(&block, at).map_err(|why| Fault::RequiredEntryRefused {
                work: number,
                why: why.to_string(),
            })?
            else {
                continue;
            };
            if text.starts_with(&prefix) {
                return Ok(());
            }
            repeated |= text.lines().next().is_some_and(|line| line.ends_with("left out"));
        }
        let what = if disputed { "in dispute" } else { "left out" };
        let notice = format!("{prefix}{number} {what}\n{why}");
        if repeated || disputed {
            self.mq_pause(
                now,
                number,
                format!("{notice}\nTell the engineer how to proceed before resuming."),
                todos,
            )?;
        }
        self.mq_write(now, number, "batch_return", notice.clone(), None, todos)?;
        self.write_outside(
            now,
            (project, super::entries::HAPPENED),
            super::Writing::Entry,
            &|_| notice.clone(),
            BTreeMap::new(),
            todos,
        )
        .map_err(|(f, _)| f)?;
        Ok(())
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
            let batch = open(&held.flow, &held.work).map_err(fault)?;
            let landing = reservation(&held.flow, &held.work);
            let mut withdrawn = source(&held.flow, "withdrawn")
                .map(|b| read::<Withdrawn>(&held.work, &b))
                .transpose()
                .map_err(fault)?
                .flatten()
                // default: before the first withdrawal there are none.
                .unwrap_or_default();
            // default: before Gather runs there are no omissions or mends.
            let parts = parts(&held.flow, &held.work).map_err(fault)?.unwrap_or_default();
            let moves = source(&held.flow, "departures").ok_or_else(|| fault("Missing queue history".into()))?;
            // default: a new queue has no previous membership.
            let prior = read::<Movement>(&held.work, &moves).map_err(fault)?.unwrap_or_default();
            let after_close = output(&held.flow, "land").and_then(|b| latest(&held.work, &b))
                > source(&held.flow, "queue").and_then(|b| latest(&held.work, &b));
            if after_close && let Some(why) = &parts.gave_up {
                self.mq_pause(now, root, why.clone(), todos)?;
            }
            if let Some(batch) = &batch {
                for (&n, why) in &parts.omitted {
                    self.send_back(
                        now,
                        &project,
                        (batch.number, WorkNumber(n)),
                        (why, parts.disputed.contains(&n)),
                        todos,
                    )?;
                }
            }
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
                    if withdrawn.reasons.contains_key(&m.work) || parts.omitted.contains_key(&m.work) {
                        continue;
                    }
                    if landing.as_deref() == Some("landed") {
                        continue;
                    }
                    if let Some(i) = queue.iter().position(|w| w == m) {
                        queue.remove(i);
                        movement.inside.push(m.clone());
                    } else if landing.as_deref() == Some("reserved") {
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
                    } else if from.is_some()
                        && let Some(why) = parts.omitted.get(&m.work)
                    {
                        let decide = self
                            .works
                            .going(&WorkNumber(m.work))
                            .is_some_and(|h| decide::paused(&h.work.records));
                        (
                            Outcome::SentBack,
                            why.clone(),
                            if decide && self.architect_answers() {
                                Next::Architect
                            } else if decide {
                                Next::Owner
                            } else {
                                Next::Engineer
                            },
                        )
                    } else if from.is_some()
                        && let Some(why) = &parts.gave_up
                    {
                        (Outcome::Requeued, why.clone(), Next::Overseer)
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

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct Parts {
    pub date: u64,
    pub steps: Vec<Step>,
    pub tip: String,
    pub conflict: Option<Member>,
    pub mends: Vec<Mend>,
    pub omitted: BTreeMap<u64, String>,
    pub disputed: Vec<u64>,
    pub gave_up: Option<String>,
    pub failures: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Step {
    pub member: Member,
    pub commit: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Mend {
    pub before: String,
    pub after: String,
    pub conflict: Option<Member>,
    pub why: String,
}

impl Parts {
    /// A resolution starts at the markers. Later repairs make one commit after
    /// the works, so judge their combined change from the last landing.
    pub fn repair_base(&self) -> &str {
        match (self.conflict.as_ref(), self.steps.last()) {
            (None, Some(last)) => &last.commit,
            _ => &self.tip,
        }
    }

    pub fn bounded(&self) -> bool {
        self.failures >= 4
    }
    pub fn leave(&mut self, works: &[Admission], names: &str, why: &str, dispute: bool) -> Result<(), String> {
        let mut items = Vec::new();
        for name in names.split_whitespace() {
            // default: an invalid number names no member and is refused below.
            let number = name.strip_prefix('W').and_then(|n| n.parse::<u64>().ok());
            let found = works
                .iter()
                .find(|a| Some(a.member.work) == number)
                .ok_or_else(|| format!("{name} is not in this batch"))?;
            items.push(found.member.item);
        }
        if items.is_empty() {
            return Err("Name the work to leave out".into());
        }
        loop {
            let before = items.len();
            for a in works {
                if !items.contains(&a.member.item) && a.dependencies.iter().any(|d| items.contains(d)) {
                    items.push(a.member.item)
                }
            }
            if before == items.len() {
                break;
            }
        }
        for a in works.iter().filter(|a| items.contains(&a.member.item)) {
            self.omitted.insert(a.member.work, why.to_owned());
            if dispute {
                self.disputed.push(a.member.work);
            }
        }
        self.mends.clear();
        Ok(())
    }
}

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

/// Resolve an action against the original list. A withdrawal can race a
/// previously accepted action, in which case Gather has nothing left to do for it.
pub fn remaining<'a>(
    batch: &'a Batch,
    parts: &Parts,
    removed: &Withdrawn,
    name: &str,
) -> Result<Option<&'a Member>, String> {
    let member = batch
        .works
        .iter()
        .find(|m| WorkNumber(m.work).to_string() == name)
        .ok_or_else(|| format!("{name} is not in this batch"))?;
    Ok((!parts.omitted.contains_key(&member.work)
        && !(removed.number == batch.number && removed.reasons.contains_key(&member.work)))
    .then_some(member))
}

fn present(flow: &flow::Compiled, work: &Work, name: &str) -> bool {
    let read = || -> Result<bool, String> {
        let Some(batch) = open(flow, work)? else {
            return Ok(false);
        };
        let Some(parts) = parts(flow, work)? else {
            return Ok(false);
        };
        let id = source(flow, "withdrawn").ok_or("Missing withdrawals")?;
        // default: before the first withdrawal no work was recalled.
        let removed = read::<Withdrawn>(work, &id)?.unwrap_or_default();
        Ok(remaining(&batch, &parts, &removed, name)?.is_some())
    };
    matches!(read(), Ok(true))
}

pub fn text(work: &Work, block: &BlockId) -> Result<String, String> {
    let at = latest(work, block).ok_or_else(|| format!("Missing {block}"))?;
    Ok(work
        .content(block, at)?
        .ok_or_else(|| format!("Missing {block}"))?
        .to_string())
}

/// A point, an answer, a point and another answer leave the next refusal to the architect.
/// Count only words on the present assembly. The mender's count spans the entire batch.
pub(super) fn judge_return(held: &Held, run: decide::RunId, came: &mut engine::Came) {
    let (flow, work) = (&held.flow, &held.work);
    // Read the current queue as the close is accepted, including arrivals during the push.
    if let Some(closed) = output(flow, "land")
        && came.writes.iter().any(|w| w.block == closed)
        && let Some(queue) = source(flow, "queue")
        && text(work, &queue).is_ok_and(|q| q != "[]" && !q.is_empty())
        && parts(flow, work).is_ok_and(|p| p.is_some_and(|p| p.gave_up.is_none()))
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
    let (mend, dispute, verdict) = (&roles.action, &roles.referral, &roles.approval);
    let Some(talk) = flow
        .flow
        .cells()
        .iter()
        .find_map(|c| c.verdicts.get(verdict).map(|v| v.dialogue.clone()))
    else {
        return;
    };
    let assembly = output(flow, "gather").and_then(|b| latest(work, &b));
    came.writes.retain(|w| &w.block != dispute);
    if came
        .writes
        .iter()
        .any(|w| &w.block == verdict && w.value.as_deref() == Some("no"))
        && decide::version_from_end(&flow.flow, &work.records, &talk, 4, None) > assembly
        && let Some(point) = came.writes.iter().find(|w| w.block == talk)
    {
        let name = point
            .content
            .split_whitespace()
            .next()
            // default: an empty point names no work and is sent back.
            .unwrap_or("")
            .trim_end_matches(':');
        if name != "main" && !present(flow, work, name) {
            came.found.push(decide::run::Unmet::Unreadable {
                why: "Name the disputed work or main first.".into(),
            });
            return;
        }
        came.writes.push(work::Handed {
            block: dispute.clone(),
            content: point.content.clone(),
            matters: true,
            value: None,
        });
    }
    let Some(write) = came.writes.iter_mut().find(|w| &w.block == mend) else {
        let maker = work
            .records
            .started_of(run)
            .and_then(|started| flow.flow.place(&started.cell))
            .is_some_and(|i| flow.flow.cells()[i].outputs.contains(mend));
        let red = |block: &BlockId| latest(work, block) >= assembly && value(work, block).as_deref() == Some("no");
        if maker
            && came.asks.is_empty()
            && !came.stopped
            && (field(flow, "gather", 1).as_ref().is_some_and(red) || output(flow, "whole").as_ref().is_some_and(red))
        {
            came.found.push(decide::run::Unmet::Unreadable {
                why: "Resolve the conflict or failure, leave out a work or give up.".into(),
            });
        }
        return;
    };
    // An action always calls for a new assembly, even if the explanation has not changed.
    write.matters = true;
    // default: an empty answer has no valid action.
    let first = write.content.lines().next().unwrap_or("").trim();
    let fixed = first.starts_with("fixed ");
    let bad = |why: &str| decide::run::Unmet::Unreadable { why: why.into() };
    if write.content.lines().skip(1).all(|s| s.trim().is_empty()) {
        came.found.push(bad("Give the reason below the first line."));
    }
    // default: Gather refuses a missing assembly before it can use a mend.
    let bounded = parts(flow, work).ok().flatten().is_some_and(|p| p.bounded());
    let passed = output(flow, "whole")
        .is_some_and(|b| latest(work, &b) > assembly && value(work, &b).as_deref() == Some("review"));
    if fixed && bounded && !passed {
        came.found
            .push(bad("Four mends failed. Leave out the failing works or give up."));
    } else if let Some(names) = first.strip_prefix("leave ") {
        if names.trim().is_empty() || names.split_whitespace().any(|name| !present(flow, work, name)) {
            came.found.push(bad("Name only works still in this batch."));
        }
    } else if !fixed && first != "give_up" {
        came.found.push(bad(
            "Begin the mend with fixed, leave and the work numbers, or give_up.",
        ));
    }
    // Unreadable has no block. A rejected action must not survive into a corrected answer.
    if !came.found.is_empty() {
        came.writes.retain(|w| &w.block != mend);
    }
}

/// Every request and its outcome refer to the same immutable assembly.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Landing {
    Reserve,
    Released,
    Landed,
    Recall(WorkNumber, String),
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
                .filter(|m| !parts.omitted.contains_key(&m.work) && !withdrawn.reasons.contains_key(&m.work))
                .collect();
            if !expected.into_iter().eq(parts.steps.iter().map(|s| &s.member)) {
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
                let reason = match &action {
                    Landing::Recall(work, why) if *work == n => Some(why.clone()),
                    _ if current.as_ref().is_none_or(|a| a.member != step.member) => {
                        Some("The work or its reviewed head changed.".into())
                    }
                    _ => None,
                };
                if let Some(why) = reason {
                    withdrawn.reasons.insert(n.0, why.clone());
                    self.mq_write(now, root, "withdrawn", encode(&withdrawn), None, &mut todos)?;
                    self.mq_write(
                        now,
                        n,
                        "batch_return",
                        format!("Batch {} recalled {n}\n{why}", batch.number),
                        None,
                        &mut todos,
                    )?;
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
        } else if matches!(action, Landing::Recall(..)) {
            return Ok((false, todos));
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
            // default: an unreadable assembly has no members to show.
            let parts = parts(flow, work).ok()??;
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
                .filter(|w| !parts.omitted.contains_key(w) && !removed.reasons.contains_key(w))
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
