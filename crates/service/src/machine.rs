//! The last hour on each direct builder. Subscribe under the same lock as the first read.
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use serde::Serialize;
use store::WorkNumber;
use tokio::sync::broadcast;

use crate::Clock;

const HOUR: u64 = 3_600_000;
const LIMIT: usize = 1800;

#[derive(Clone, Debug, Serialize)]
pub struct Sample {
    pub at: u64,
    pub threads: u32,
    pub cpu: f64,
    pub load: f64,
    pub used: u64,
    pub total: u64,
    pub stalled: bool,
    pub wait: f64,
    pub read: u64,
    pub written: u64,
    pub free: u64,
}

/// What a check on the machine runs: what a batch's agent names while it mends, or the batch's whole check.
#[derive(Clone, Copy, Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Named,
    Whole,
}

#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct Check {
    pub work: u64,
    pub kind: Kind,
    pub asked: u64,
    pub waited: u64,
    pub ran: u64,
    /// None while it runs, and where the machine gave no verdict.
    pub passed: Option<bool>,
}

impl Check {
    fn end(&self) -> u64 {
        self.asked.saturating_add(self.waited).saturating_add(self.ran)
    }
}

#[derive(Clone, Serialize)]
pub struct Hour {
    since: u64,
    samples: VecDeque<Sample>,
    checks: VecDeque<Check>,
    running: Vec<Check>,
}

impl Hour {
    fn trim(&mut self, now: u64) {
        let start = now.saturating_sub(HOUR);
        while self.samples.front().is_some_and(|s| s.at < start) {
            self.samples.pop_front();
        }
        while self.checks.front().is_some_and(|c| c.end() < start) {
            self.checks.pop_front();
        }
    }
}

#[derive(Clone, Serialize)]
#[serde(untagged)]
pub enum Update {
    First { now: u64, machines: BTreeMap<String, Hour> },
    Load { name: String, sample: Sample },
    Span { name: String, span: Check, active: bool },
    Answer { name: String, check: Check },
}

pub struct Running<'a> {
    history: &'a History,
    name: &'a str,
    span: Check,
}

impl Drop for Running<'_> {
    fn drop(&mut self) {
        self.history.span(self.name, &self.span, false);
    }
}

pub struct History {
    clock: Arc<dyn Clock>,
    machines: Mutex<BTreeMap<String, Hour>>,
    changes: broadcast::Sender<Option<Update>>,
}

impl History {
    pub fn new(clock: Arc<dyn Clock>) -> Arc<Self> {
        Arc::new(Self {
            clock,
            machines: Mutex::default(),
            changes: broadcast::channel(128).0,
        })
    }

    fn lock(&self) -> MutexGuard<'_, BTreeMap<String, Hour>> {
        // default: each entry stands on its own after a panic.
        self.machines.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn now(&self) -> Option<u64> {
        // default: a reading without a timestamp leaves a gap. A stream without one cannot start.
        self.clock.now().ok().map(|t| t.0)
    }

    fn publish(&self, update: Option<Update>) {
        // default: no listeners. The next subscriber gets the entire hour.
        let _ = self.changes.send(update);
    }

    pub fn configure(&self, names: &BTreeSet<String>) {
        let Some(now) = self.now() else { return };
        let mut machines = self.lock();
        if machines.keys().eq(names.iter()) {
            return;
        }
        machines.retain(|name, _| names.contains(name));
        for name in names {
            machines.entry(name.clone()).or_insert_with(|| Hour {
                since: now,
                samples: VecDeque::new(),
                checks: VecDeque::new(),
                running: Vec::new(),
            });
        }
        self.publish(None);
    }

    pub fn subscribe(&self) -> Option<(Update, broadcast::Receiver<Option<Update>>)> {
        let mut machines = self.lock();
        let now = self.now()?;
        for hour in machines.values_mut() {
            hour.trim(now)
        }
        Some((
            Update::First {
                now,
                machines: machines.clone(),
            },
            self.changes.subscribe(),
        ))
    }

    pub fn sample(&self, name: &str, mut sample: Sample) {
        let Some(now) = self.now() else { return };
        let mut machines = self.lock();
        let Some(hour) = machines.get_mut(name) else { return };
        sample.at = now;
        hour.trim(sample.at);
        if hour.samples.len() == LIMIT {
            hour.samples.pop_front();
        }
        hour.samples.push_back(sample.clone());
        self.publish(Some(Update::Load {
            name: name.into(),
            sample,
        }));
    }

    pub fn check(&self, name: &str, check: Check) {
        let Some(now) = self.now() else { return };
        let mut machines = self.lock();
        let Some(hour) = machines.get_mut(name) else { return };
        hour.trim(now);
        if check.end() < now.saturating_sub(HOUR) {
            return;
        }
        let at = hour.checks.partition_point(|c| c.end() < check.end());
        if hour
            .checks
            .range(at..)
            .take_while(|c| c.end() == check.end())
            .any(|c| c == &check)
        {
            return;
        }
        hour.checks.insert(at, check.clone());
        self.publish(Some(Update::Answer {
            name: name.into(),
            check,
        }));
    }

    fn span(&self, name: &str, span: &Check, active: bool) {
        let mut machines = self.lock();
        let Some(hour) = machines.get_mut(name) else { return };
        if active {
            hour.running.push(span.clone())
        } else {
            hour.running.retain(|s| s != span)
        }
        self.publish(Some(Update::Span {
            name: name.into(),
            span: span.clone(),
            active,
        }));
    }

    pub fn running<'a>(&'a self, name: &'a str, kind: Kind, work: WorkNumber, asked: u64, waited: u64) -> Running<'a> {
        let span = Check {
            work: work.0,
            kind,
            asked,
            waited,
            ran: 0,
            passed: None,
        };
        self.span(name, &span, true);
        Running {
            history: self,
            name,
            span,
        }
    }

    pub fn answer(&self, work: WorkNumber, reading: &work::Reading) {
        if !reading.workflow.is_empty() || reading.run.is_some() {
            return;
        }
        let [job] = reading.jobs.as_slice() else { return };
        let Some(name) = job.machine.as_deref().and_then(|m| m.strip_prefix("ssh/")) else {
            return;
        };
        let kind = match job.name.as_str() {
            "direct" => Kind::Named,
            "whole" => Kind::Whole,
            _ => return,
        };
        if let (Some(asked), Some(waited), Some(ran)) = (job.created_at, job.queued_millis, job.millis) {
            self.check(
                name,
                Check {
                    work: work.0,
                    kind,
                    asked,
                    waited,
                    ran,
                    passed: job.passed,
                },
            );
        }
    }

    pub fn restore(&self, kept: driver::Kept<'_>) {
        let Some(now) = self.now() else { return };
        if self.lock().is_empty() {
            return;
        }
        let start = now.saturating_sub(HOUR);
        let first = kept
            .work
            .timed
            .partition_point(|timed| kept.work.time_of(timed.at).is_none_or(|t| t.0 < start));
        for timed in &kept.work.timed[first..] {
            self.answer(kept.head.number, &timed.reading);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test(start_paused = true)]
    async fn an_hour_is_bounded_even_if_lines_come_too_fast() {
        let history = History::new(Arc::new(crate::TokioClock::new(work::Time(0))));
        history.configure(&BTreeSet::from(["builder".into()]));
        for free in 0..=LIMIT {
            history.sample(
                "builder",
                Sample {
                    at: 0,
                    threads: 2,
                    load: 1.,
                    cpu: 0.,
                    used: 1,
                    total: 2,
                    stalled: false,
                    wait: 0.,
                    read: 0,
                    written: 0,
                    free: free as u64,
                },
            );
        }
        let (Update::First { machines, .. }, _) = history.subscribe().unwrap() else {
            panic!()
        };
        assert_eq!(machines["builder"].samples.len(), LIMIT);
        assert_eq!(machines["builder"].samples[0].free, 1);
        tokio::time::advance(std::time::Duration::from_millis(HOUR + 1)).await;
        let (Update::First { machines, .. }, _) = history.subscribe().unwrap() else {
            panic!()
        };
        assert!(machines["builder"].samples.is_empty());
    }
}
