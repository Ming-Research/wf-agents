//! Only the unfinished sample and checks still running live here. The loop takes the
//! sample with its own. The charts read completed checks from the works' records.
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Mutex, MutexGuard, PoisonError};

use serde::Serialize;
use store::{MachineSample, WorkNumber};

/// One reading in the units the machine sends.
pub struct Sample {
    pub threads: u32,
    pub cpu: u16,
    pub load: u32,
    pub used: u64,
    pub total: u64,
    pub stalled: bool,
    pub wait: u16,
    pub read: u64,
    pub written: u64,
    pub free: u64,
}

#[derive(Default)]
struct Minute {
    sample: MachineSample,
    // Even a single byte rate may use all 53 bits the page can read exactly.
    read: u128,
    written: u128,
}

impl Minute {
    fn add(&mut self, s: Sample) {
        let m = &mut self.sample;
        m.readings += 1;
        m.cpu += u64::from(s.cpu);
        m.peak_cpu = m.peak_cpu.max(u64::from(s.cpu));
        m.load += u64::from(s.load);
        m.threads = s.threads;
        m.used = m.used.max(s.used);
        m.total = s.total;
        m.stalled |= s.stalled;
        m.wait += u64::from(s.wait);
        m.peak_wait = m.peak_wait.max(u64::from(s.wait));
        self.read += u128::from(s.read);
        self.written += u128::from(s.written);
        m.free = s.free;
    }

    fn take(&mut self, name: &str) -> Option<MachineSample> {
        let n = self.sample.readings;
        if n == 0 {
            return None;
        }
        let Minute {
            sample: mut m,
            read,
            written,
        } = std::mem::take(self);
        m.name = name.into();
        m.cpu = (m.cpu + n / 2) / n;
        m.wait = (m.wait + n / 2) / n;
        m.load = (m.load + n / 2) / n;
        m.read = (read / u128::from(n)) as u64;
        m.written = (written / u128::from(n)) as u64;
        Some(m)
    }
}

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
    /// Only a check still running has no duration.
    pub ran: Option<u64>,
    pub passed: Option<bool>,
}

impl Check {
    pub fn of(work: u64, reading: &work::Reading) -> Option<(String, Self)> {
        if !reading.workflow.is_empty() || reading.run.is_some() {
            return None;
        }
        let [job] = reading.jobs.as_slice() else { return None };
        let name = job.machine.as_deref()?.strip_prefix("ssh/")?;
        let kind = match job.name.as_str() {
            "direct" => Kind::Named,
            "whole" => Kind::Whole,
            _ => return None,
        };
        Some((
            name.into(),
            Self {
                work,
                kind,
                asked: job.created_at?,
                waited: job.queued_millis?,
                ran: Some(job.millis?),
                passed: job.passed,
            },
        ))
    }

    pub fn overlaps(&self, from: u64, until: u64) -> bool {
        let start = self.asked.saturating_add(self.waited);
        start < until && self.ran.is_none_or(|ran| start.saturating_add(ran) >= from)
    }
}

pub struct Running<'a> {
    monitor: &'a Monitor,
    name: &'a str,
    span: Check,
}

impl Drop for Running<'_> {
    fn drop(&mut self) {
        if let Some(builder) = self.monitor.lock().get_mut(self.name) {
            builder.running.retain(|s| s != &self.span);
        }
    }
}

#[derive(Default)]
struct Builder {
    minute: Minute,
    running: Vec<Check>,
}

#[derive(Default)]
pub struct Monitor(Mutex<BTreeMap<String, Builder>>);

impl Monitor {
    fn lock(&self) -> MutexGuard<'_, BTreeMap<String, Builder>> {
        // default: each builder stands on its own after a panic.
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn configure(&self, names: &BTreeSet<String>) {
        let mut machines = self.lock();
        machines.retain(|name, _| names.contains(name));
        for name in names {
            machines.entry(name.clone()).or_default();
        }
    }

    pub fn sample(&self, name: &str, sample: Sample) {
        if let Some(builder) = self.lock().get_mut(name) {
            builder.minute.add(sample);
        }
    }

    pub(crate) fn take(&self) -> Vec<MachineSample> {
        self.lock()
            .iter_mut()
            .filter_map(|(name, b)| b.minute.take(name))
            .collect()
    }

    pub fn current(&self) -> BTreeMap<String, Vec<Check>> {
        self.lock()
            .iter()
            .map(|(name, b)| (name.clone(), b.running.clone()))
            .collect()
    }

    pub fn running<'a>(&'a self, name: &'a str, kind: Kind, work: WorkNumber, asked: u64, waited: u64) -> Running<'a> {
        let span = Check {
            work: work.0,
            kind,
            asked,
            waited,
            ran: None,
            passed: None,
        };
        if let Some(builder) = self.lock().get_mut(name) {
            builder.running.push(span.clone());
        }
        Running {
            monitor: self,
            name,
            span,
        }
    }
}
