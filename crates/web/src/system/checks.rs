//! The checks of the works and the batches of a merge queue, as the charts place them in time. Each is read from what
//! the engine recorded of it, and of a work going on only from the start of the span on.

use std::collections::BTreeMap;

use decide::{HaltId, RunId, Seq};
use driver::history::Tally;
use driver::requests::covered;
use driver::time::Asked;
use driver::{Kept, mq};
use serde::Serialize;
use work::{Source, Work};

use super::part::{Of, Part};
use crate::works::Broken;

/// A check of a work that ended, from when it was asked for until its answer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Checked {
    pub(super) ended: u64,
    pub(super) asked: u64,
    /// How long a job of it waited for a machine while none of its jobs ran.
    pub(super) waited: u64,
    /// Whether it failed, of the whole check of a work; none of a check of what an agent named.
    pub(super) whole: Option<bool>,
}

/// What a merge queue held and what became of its batches.
#[derive(Clone, Debug, Default)]
pub(super) struct Queue {
    /// How many works waited from each time on, the first as the span began.
    pub(super) waiting: Vec<(u64, usize)>,
    pub(super) batches: Vec<Batch>,
}

/// A batch of works, from when they were gathered until it closed.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub(super) struct Batch {
    pub(super) number: u64,
    pub(super) from: u64,
    pub(super) until: Option<u64>,
    /// The works in it, each with its pull request, which the read of the charts looks up.
    pub(super) works: Vec<(u64, Option<u64>)>,
    /// What was done for it, in order, each from its start to its end where it has ended.
    pub(super) course: Vec<(u64, Option<u64>, Step)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum Step {
    /// An agent mended or reviewed it, the checks it asked for included.
    Agent,
    Passed,
    Failed,
    /// A whole check that has no verdict: it goes on, or ended without one.
    Unjudged,
}

fn time(work: &Work, at: Seq) -> Result<u64, Broken> {
    let time = work.time_of(at);
    time.map(|time| time.0)
        .ok_or_else(|| Broken(format!("The entry at place {} has no time", at.0)))
}

/// The checks of the work that ended at or after `from`: each call an agent named tests or checks in, and each run of
/// the whole check on the work alone. A check that read no run of the project's CI was answered from an earlier one, and
/// is none.
pub(super) fn checked(part: &Part, work: &Work, tally: &Tally, from: Option<u64>) -> Result<Vec<Checked>, Broken> {
    let detail = tally.detail();
    let mut asked = BTreeMap::new();
    for (at, of) in part.in_span(from).runs {
        let run = &part.runs[at];
        let id = RunId(run.run);
        let (whole, span) = match of {
            Of::Call(k) => {
                let call = HaltId(run.calls[k].call);
                let made = tally.made(call).map(|(_, made)| made);
                (false, made.zip(tally.done(call)))
            }
            Of::Round(_) => {
                let started = detail.started.get(&id).map(|&i| work.records.started[i].at);
                let finished = detail.finished.get(&id).map(|&i| work.records.finished[i].at);
                (true, started.zip(finished))
            }
        };
        if let Some((start, end)) = span {
            asked.insert((end, start), (id, whole, of));
        }
    }
    let mut out = Vec::new();
    for ((end, start), (run, whole, of)) in asked {
        let ended = time(work, end)?;
        if from.is_some_and(|from| ended < from) {
            continue;
        }
        let is_of = |reading: &work::Reading| match (Asked::of(&reading.asking), of) {
            (Some(Asked::Round(asking, _)), Of::Round(_)) => asking == run && reading.source == Source::Precheck,
            (Some(Asked::Call(call)), Of::Call(k)) => {
                call == HaltId(part.runs[part.placed[&run.0]].calls[k].call) && reading.source == Source::Fast
            }
            _ => false,
        };
        // A run made again of a workflow stands in place of the one before it.
        let mut failed = BTreeMap::new();
        let (mut ran, mut held) = (Vec::new(), Vec::new());
        let within = work.timed.since(start, |timed| timed.at);
        for timed in within.iter().take_while(|timed| timed.at <= end) {
            let reading = &timed.reading;
            if !is_of(reading) {
                continue;
            }
            failed.insert(
                &reading.workflow,
                reading.jobs.iter().any(|job| job.passed == Some(false)),
            );
            for job in &reading.jobs {
                if let (Some(created), Some(queued), Some(millis)) = (job.created_at, job.queued_millis, job.millis) {
                    let began = created.saturating_add(queued);
                    let stopped = began.saturating_add(millis);
                    ran.push((began, stopped));
                    held.push((created, stopped));
                }
            }
        }
        if failed.is_empty() {
            continue;
        }
        let asked = time(work, start)?;
        out.push(Checked {
            ended,
            asked,
            // The host's clock is not the engine's, so a wait is no longer than the check.
            waited: (covered(held) - covered(ran)).min(ended.saturating_sub(asked)),
            whole: whole.then(|| failed.values().any(|failed| *failed)),
        });
    }
    Ok(out)
}

/// The works that waited and the batches that were open at or after `from`; none of a work that keeps no merge queue.
pub(super) fn queue(kept: Kept<'_>, tally: &Tally, from: Option<u64>) -> Result<Option<Queue>, Broken> {
    let (flow, work) = (kept.flow, kept.work);
    if kept.on.root_role() != Some(flow::Root::Batch) {
        return Ok(None);
    }
    let block = |found: Option<decide::BlockId>, what: &str| {
        found.ok_or_else(|| Broken(format!("The flow of {} has no {what}", kept.head.number)))
    };
    let waits = block(mq::source(flow, "queue"), "queue")?;
    let gathered = block(mq::output(flow, "gather"), "batch")?;
    let closed = block(mq::output(flow, "land"), "close")?;
    let verdict = block(mq::output(flow, "whole"), "whole check")?;
    let records = &work.records;
    // The first place of the span; none where nothing was recorded in it yet.
    let first = from.and_then(|from| {
        let at = work.moments.partition_point(|moment| moment.at.0 < from);
        work.moments.get(at).map(|moment| moment.from)
    });
    let before = |block| match from {
        Some(_) => decide::latest_version(records, block, first),
        None => None,
    };
    let mut queue = Queue::default();
    // default: a queue nothing was written of holds no version.
    let versions = tally.detail().outside.get(&waits).map_or(&[][..], Vec::as_slice);
    // default: before its first version nothing is known of the queue, and every version is of the span.
    let shown = before(&waits).unwrap_or_default();
    for &(at, _) in &versions[versions.partition_point(|(at, _)| *at < shown)..] {
        // The driver writes an empty text of an empty queue.
        let members = match work
            .content(&waits, at)
            .map_err(|why| Broken(why.to_string()))?
            .as_deref()
        {
            None | Some("") => 0,
            Some(text) => (serde_json::from_str::<Vec<mq::Member>>(text))
                .map_err(|why| Broken(format!("The queue of {} at place {}: {why}", kept.head.number, at.0)))?
                .len(),
        };
        // default: a read of the whole work has no start to bring the first version up to.
        queue.waiting.push((time(work, at)?.max(from.unwrap_or(0)), members));
    }
    // A batch is open from its first gathering until the close after it, so one open as the span began was gathered after
    // the last close before that.
    // default: before the first close every batch is after it.
    let since = before(&closed).unwrap_or_default();
    let detail = tally.detail();
    for started in records.started.since(since, |started| started.at) {
        let finished = detail.finished.get(&started.run).map(|&i| &records.finished[i]);
        let stopped = detail.abandoned.get(&started.run).map(|&i| records.abandoned[i].at);
        let end = finished.map(|finished| finished.at).or(stopped);
        let ended = end.map(|at| time(work, at)).transpose()?;
        let written = |block| finished.and_then(|finished| finished.writes.iter().find(|write| &write.block == block));
        let began = time(work, started.at)?;
        if let (Some(at), Some(write)) = (end, written(&gathered)) {
            if write.empty {
                continue;
            }
            let batch: mq::Batch = mq::read_at(work, &gathered, at)
                .map_err(Broken)?
                .ok_or_else(|| Broken(format!("A batch of {} has no works", kept.head.number)))?;
            let works = batch.works.iter().map(|member| (member.work, None)).collect();
            match queue.batches.last_mut().filter(|last| last.number == batch.number) {
                Some(last) => last.works = works,
                None => queue.batches.push(Batch {
                    number: batch.number,
                    from: began,
                    until: None,
                    works,
                    course: Vec::new(),
                }),
            }
            continue;
        }
        let Some(batch) = queue.batches.last_mut().filter(|batch| batch.until.is_none()) else {
            continue;
        };
        if written(&closed).is_some() {
            batch.until = ended;
            continue;
        }
        let act = (flow.cells.iter().find(|cell| cell.id == started.cell)).and_then(|cell| cell.act.as_deref());
        let step = match act {
            None => Step::Agent,
            Some("whole") => match written(&verdict).and_then(|write| write.value.as_deref()) {
                Some("yes" | "review") => Step::Passed,
                Some("no") => Step::Failed,
                _ => Step::Unjudged,
            },
            Some(_) => continue,
        };
        match batch.course.last_mut() {
            // An agent works in several runs, and waits between them for the checks it asked for.
            Some((_, end, Step::Agent)) if step == Step::Agent => *end = ended,
            _ => batch.course.push((began, ended, step)),
        }
    }
    Ok(Some(queue))
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::system::part::tests::{Built, going_on};
    use crate::works::tests::{Stored, flow, tally_of};

    /// What a run of a workflow gave of its one job: when the job was made, how long it waited and ran, and whether it
    /// passed.
    type Ran = (u64, u64, u64, bool);

    fn reads(built: &mut Built, asking: &str, source: Source, workflow: &str, (created, queued, ran, passed): Ran) {
        let at = built.next();
        built.work.timed.push(work::Timed {
            at,
            reading: work::Reading {
                asking: asking.to_string(),
                source,
                commit: "c".to_string(),
                workflow: workflow.to_string(),
                again: 0,
                slice: 0,
                measure: String::new(),
                base: None,
                steps: Vec::new(),
                run: None,
                picked: None,
                jobs: vec![work::timed::Job {
                    name: "test".to_string(),
                    millis: Some(ran),
                    queued_millis: Some(queued),
                    passed: Some(passed),
                    named_check: false,
                    machine: None,
                    runner: None,
                    created_at: Some(created),
                    failed_step: None,
                    cut_off: false,
                    stopped_step: None,
                }],
                tests: Vec::new(),
                measured_slice: None,
            },
        });
    }

    // A check an agent named and the whole check of a work are each one check from its request to its answer, however
    // many workflows it ran: it waited where a job was held and none ran, and failed where the last run of some
    // workflow did. A call answered from an earlier check, which read no run, is none.
    #[test]
    fn each_request_is_one_check_from_when_it_was_asked_for_to_its_answer() {
        let mut built = Built::default();
        built.start(1, "write"); // 1 s
        built.round(1, "opus"); // 2 s, 3 s
        built.call(1, 100); // 4 s
        reads(
            &mut built,
            "call/100",
            Source::Fast,
            "a.yml",
            (4_100, 1_000, 2_000, false),
        );
        // The second job waited 500 ms while the first waited and 500 ms while it ran.
        reads(
            &mut built,
            "call/100",
            Source::Fast,
            "b.yml",
            (4_600, 1_000, 1_000, true),
        );
        built.done(100); // 7 s
        built.call(1, 101);
        built.done(101); // 9 s
        built.finish(1);
        built.start(2, "merge"); // 11 s
        built.round(2, "none");
        let whole = "run/2/round/1";
        reads(&mut built, whole, Source::Precheck, "a.yml", (11_000, 0, 1_000, false));
        reads(&mut built, whole, Source::Precheck, "a.yml", (12_000, 0, 1_000, true));
        reads(&mut built, whole, Source::Precheck, "b.yml", (11_000, 0, 1_000, true));
        built.finish(2); // 17 s
        let (flow, stored) = (flow(), Stored::new("small"));
        let on = driver::On::installed_flow(&flow);
        let part = going_on(&flow, &on, &built.work, 20_000);
        let tally = tally_of(stored.kept(&flow, &on, &built.work));
        let of = |from| checked(&part, &built.work, &tally, from).expect("the checks are read");
        let quick = Checked {
            ended: 7_000,
            asked: 4_000,
            waited: 1_000,
            whole: None,
        };
        let last = Checked {
            ended: 17_000,
            asked: 11_000,
            waited: 0,
            whole: Some(false),
        };
        assert_eq!(of(None), [quick, last.clone()]);
        assert_eq!(of(Some(10_000)), [last], "of a span, only what ended in it");
    }

    /// The repository's flow of a merge queue.
    fn batches() -> flow::Compiled {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../flow/batch");
        let names = |names: &[&str]| names.iter().map(|name| name.to_string()).collect();
        let has = flow::Has {
            sources: names(&[
                driver::RUNNING,
                driver::START,
                "main",
                flow::ANSWER,
                flow::CONVERSATION,
                "queue",
                "withdrawn",
                "reservation",
                "departures",
                "whole",
                "merge_mode",
            ]),
            acts: names(&["merge", "start", "gather", "whole", "land"]),
            tools: names(&["query", "version", "item_text", "run_tests", "conversation"]),
            ..Default::default()
        };
        flow::compile(&flow::read(&dir).expect("the flow is read"), &has).expect("the flow compiles")
    }

    fn members(works: &[u64]) -> Vec<mq::Member> {
        (works.iter())
            .map(|&work| mq::Member {
                work,
                item: work,
                entry: "offered".to_string(),
                head: "h".to_string(),
            })
            .collect()
    }

    /// The driver writes that these works wait.
    fn waits(built: &mut Built, block: &decide::BlockId, works: &[u64]) {
        let at = built.next();
        built.work.records.push_written(decide::Written {
            block: block.clone(),
            by: decide::Outsider::Outside,
            matters: true,
            value: None,
            empty: works.is_empty(),
            said_to: None,
            exchange: None,
            at,
        });
        let text = match works {
            [] => String::new(),
            works => mq::encode(&members(works)),
        };
        built.work.contents.insert((block.clone(), at), text.into());
    }

    /// A run of this cell from its start to its end a second later, writing this block with this value and text.
    fn ran(built: &mut Built, run: u64, cell: &str, (block, value, text): (&str, Option<&str>, &str)) {
        built.start(run, cell);
        let at = built.next();
        built.work.records.push_finished(decide::Finished {
            run: RunId(run),
            at,
            writes: vec![decide::Write {
                block: block.into(),
                meaning_unchanged: false,
                value: value.map(str::to_string),
                empty: value.is_none() && text.is_empty(),
            }],
            dealt_with: None,
            waits_for: None,
            waits_for_questions: None,
        });
        built.work.contents.insert((block.into(), at), text.into());
    }

    // The queue holds the works the driver last wrote of it, and a batch runs from its gathering to its close: a whole
    // check with its verdict, then the agents that mend and review it as one stretch, however many runs they took. A
    // span that begins within a batch gives the batch whole, and the queue as it stood then. Fails where a batch
    // gathered again after a mend is taken for another, or where the works that waited before the span are lost.
    #[test]
    fn a_batch_is_whole_from_its_gathering_to_its_close() {
        let flow = batches();
        let queued = mq::source(&flow, "queue").expect("the flow has a queue");
        let batch = |number| {
            mq::encode(&mq::Batch {
                number,
                base: "b".to_string(),
                works: members(&[7, 8]),
            })
        };
        let mut built = Built::default();
        waits(&mut built, &queued, &[7]); // 1 s
        waits(&mut built, &queued, &[7, 8]); // 2 s
        ran(&mut built, 1, "B1", ("batch", None, &batch(3))); // 3 s
        waits(&mut built, &queued, &[]); // 5 s
        ran(&mut built, 2, "B2", ("whole", Some("no"), "")); // 6 s
        ran(&mut built, 3, "B3", ("mend", None, "Mended.")); // 8 s
        ran(&mut built, 4, "B1", ("batch", None, &batch(3))); // 10 s
        ran(&mut built, 5, "B2", ("whole", Some("review"), "")); // 12 s
        ran(&mut built, 6, "B4", ("mend_ok", Some("no"), "")); // 14 s
        ran(&mut built, 7, "B3", ("mend_talk", None, "So.")); // 16 s
        ran(&mut built, 8, "B5", ("closed", Some("done"), "Closed.")); // 18 s
        waits(&mut built, &queued, &[9]); // 20 s
        ran(&mut built, 9, "B1", ("batch", None, &batch(4))); // 21 s
        built.start(10, "B2"); // 23 s
        let (stored, on) = (Stored::new("batch"), driver::On::installed_flow(&flow));
        let kept = stored.kept(&flow, &on, &built.work);
        let tally = tally_of(kept);
        let of = |from| {
            let read = queue(kept, &tally, from).expect("the queue is read");
            read.expect("the work keeps a queue")
        };
        let first = Batch {
            number: 3,
            from: 3_000,
            until: Some(19_000),
            works: vec![(7, None), (8, None)],
            course: vec![
                (6_000, Some(7_000), Step::Failed),
                (8_000, Some(9_000), Step::Agent),
                (12_000, Some(13_000), Step::Passed),
                (14_000, Some(17_000), Step::Agent),
            ],
        };
        let second = Batch {
            number: 4,
            from: 21_000,
            until: None,
            works: first.works.clone(),
            course: vec![(23_000, None, Step::Unjudged)],
        };
        let whole = of(None);
        assert_eq!(whole.waiting, [(1_000, 1), (2_000, 2), (5_000, 0), (20_000, 1)]);
        assert_eq!(whole.batches, [first.clone(), second.clone()]);
        let span = of(Some(9_500));
        assert_eq!(span.waiting, [(9_500, 0), (20_000, 1)]);
        assert_eq!(span.batches, [first, second.clone()]);
        assert_eq!(of(Some(19_500)).batches, [second]);
        // Another flow keeps no queue.
        let plain = crate::works::tests::flow();
        let on = driver::On::installed_flow(&plain);
        let kept = stored.kept(&plain, &on, &built.work);
        assert!(queue(kept, &tally, None).expect("the work is read").is_none());
    }
}
