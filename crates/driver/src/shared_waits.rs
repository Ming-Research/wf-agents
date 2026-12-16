//! The effective changes to shared waits. The scheduler supplies the facts and the readers use their recorded times.

use std::collections::{BTreeMap, BTreeSet};

use decide::run::Failure;
use store::{SharedHold, SharedWaitRecord, WaitScope};
use work::Time;

use crate::{Driver, Fault, Outage, OutsideSpan, Service};

/// Effective times are nondecreasing in insertion order. The last change at a time is the one that applies.
#[derive(Default)]
pub struct History {
    coverage: Option<Time>,
    last: Option<(Time, u64)>,
    agents: Series,
    host: Series,
    accounts: BTreeMap<String, Series>,
    overrides: BTreeSet<String>,
}

#[derive(Default)]
struct Series {
    changes: Vec<Change>,
    last_cause: Option<(Time, Failure)>,
}

pub(crate) struct Changes {
    at: Time,
    last: u64,
    changes: Vec<(WaitScope, SharedHold)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Change {
    pub at: Time,
    pub hold: SharedHold,
}

/// A reading of the covered time and of the older records the engine can interpret.
#[derive(Clone, Copy)]
pub struct Reading<'a> {
    pub legacy: &'a [OutsideSpan],
    pub history: Option<&'a History>,
}

impl<'a> From<&'a [OutsideSpan]> for Reading<'a> {
    fn from(legacy: &'a [OutsideSpan]) -> Self {
        Self { legacy, history: None }
    }
}

/// A pin only gets a separate evaluation when it differs from the account in use.
pub fn account_override<'a>(pin: Option<&'a str>, in_use: Option<&str>) -> Option<&'a str> {
    pin.filter(|pin| Some(*pin) != in_use)
}

impl History {
    pub(crate) fn read(records: Vec<SharedWaitRecord>) -> Result<Self, store::Fault> {
        let mut history = Self::default();
        for record in records {
            if history.last.is_some_and(|(at, n)| record.at < at || record.n <= n)
                || (record.scope == WaitScope::Coverage) != history.coverage.is_none()
            {
                return Err(store::Fault::Value {
                    table: "shared_waits",
                    message: format!("change {} is out of order", record.n),
                });
            }
            history.push(record.at, record.scope, record.hold);
            history.last = Some((record.at, record.n));
        }
        Ok(history)
    }

    pub fn coverage(&self) -> Option<Time> {
        self.coverage
    }

    pub fn sequence(&self) -> u64 {
        // default: stored sequence numbers start at one, so zero means no records.
        self.last.map_or(0, |(_, n)| n)
    }

    pub(crate) fn has_holds(&self) -> bool {
        self.agents.changes.last().is_some_and(|c| c.hold != SharedHold::Open)
            || self.host.changes.last().is_some_and(|c| c.hold != SharedHold::Open)
            || !self.overrides.is_empty()
    }

    fn push(&mut self, at: Time, scope: WaitScope, hold: SharedHold) {
        let series = match scope {
            WaitScope::Coverage => {
                self.coverage = Some(at);
                return;
            }
            WaitScope::Agents => &mut self.agents,
            WaitScope::Host => &mut self.host,
            WaitScope::Account(account) => {
                if hold == SharedHold::Default {
                    self.overrides.remove(&account);
                } else {
                    self.overrides.insert(account.clone());
                }
                self.accounts.entry(account).or_default()
            }
        };
        if let SharedHold::Held(cause) | SharedHold::Recovering(cause) = hold {
            series.last_cause = Some((at, cause));
        }
        series.changes.push(Change { at, hold });
    }

    pub fn service(&self, service: Service) -> &[Change] {
        match service {
            Service::Agents => &self.agents.changes,
            Service::Host => &self.host.changes,
        }
    }

    pub fn account(&self, account: &str) -> &[Change] {
        self.accounts
            .get(account)
            // default: an account without its own records takes the default scope.
            .map_or(&[], |series| series.changes.as_slice())
    }

    /// The applicable change, including a positive decision that an account is open. No change is open by default.
    pub fn at(&self, service: Service, account: Option<&str>, at: Time) -> Option<Change> {
        self.applicable(service, account, |series| {
            let end = series.partition_point(|change| change.at <= at);
            series[..end].last().copied()
        })
    }

    /// The latest applicable change by insertion order, even if wall time has moved back.
    pub fn current(&self, service: Service, account: Option<&str>) -> Option<Change> {
        self.applicable(service, account, |series| series.last().copied())
    }

    fn applicable(
        &self,
        service: Service,
        account: Option<&str>,
        lookup: impl Fn(&[Change]) -> Option<Change>,
    ) -> Option<Change> {
        let own = account
            .filter(|_| service == Service::Agents)
            .and_then(|account| lookup(self.account(account)));
        own.filter(|change| change.hold != SharedHold::Default)
            .or_else(|| lookup(self.service(service)))
    }

    /// Change times inside these bounds, without visiting the preceding part of the series.
    pub fn boundaries(series: &[Change], from: Time, until: Time) -> impl Iterator<Item = Time> + '_ {
        let first = series.partition_point(|change| change.at < from);
        series[first..]
            .iter()
            .map(|change| change.at)
            .inspect(|_| crate::time::count_held(1))
            .take_while(move |at| *at <= until)
    }
}

fn live(outage: Option<&Outage>, last_cause: Option<(Time, Failure)>) -> SharedHold {
    match outage {
        Some(outage) if outage.holds() => SharedHold::Held(outage.down().0),
        Some(outage) if outage.goes_first() => {
            let cause = last_cause
                .filter(|(at, _)| *at >= outage.since)
                // default: coverage can begin during a retry whose failure is known only to the live outage.
                .map_or(outage.failure, |(_, cause)| cause);
            SharedHold::Recovering(cause)
        }
        _ => SharedHold::Open,
    }
}

impl Driver {
    pub(crate) fn may_hold_shared_waits(&self) -> bool {
        let (agents, host, pinned) = self.outages();
        agents.is_some() || host.is_some() || !pinned.is_empty()
    }

    pub(crate) fn read_legacy_shared_waits(&mut self, now: Time) {
        let covered = self
            .shared_waits
            .coverage()
            // default: on the first launch that keeps shared waits, coverage begins at its opening boundary.
            .unwrap_or_else(|| now.max(self.works.operation_time.get()));
        let older = self
            .works
            .values()
            .filter(|held| held.work.moments.first().is_some_and(|m| m.at < covered));
        self.legacy_shared_waits =
            crate::outage::outside_spans_before(older.map(|held| (&held.rounds, &held.work, &held.tally)), covered);
    }

    pub fn shared_wait_reading(&self) -> Reading<'_> {
        Reading {
            legacy: &self.legacy_shared_waits,
            history: Some(&self.shared_waits),
        }
    }

    /// Records what the live gate says after the operation is complete. An accepted check can open it before the
    /// first retry starts, and a service answer can open it without starting another work.
    pub(crate) fn save_shared_waits(&mut self, at: Time) -> Result<(), Fault> {
        let (agents, host, pinned) = self.outages();
        let retry_or_hold = agents.is_some() || host.is_some() || !pinned.is_empty();
        let mut changes = Vec::new();
        let history = &self.shared_waits;
        if history.coverage().is_none() {
            changes.push((WaitScope::Coverage, SharedHold::Open));
        }
        let mut change = |scope, series: &[Change], hold, default| {
            // default: a scope with no record has its implicit initial state.
            if series.last().map_or(default, |was| was.hold) != hold {
                changes.push((scope, hold));
            }
        };
        let agents = live(agents.as_ref(), history.agents.last_cause);
        let host = live(host.as_ref(), history.host.last_cause);
        change(WaitScope::Agents, &history.agents.changes, agents, SharedHold::Open);
        change(WaitScope::Host, &history.host.changes, host, SharedHold::Open);
        let accounts = self.pinned_accounts();
        for account in &accounts {
            change(
                WaitScope::Account((*account).to_string()),
                history.account(account),
                live(
                    pinned.get(*account),
                    history.accounts.get(*account).and_then(|series| series.last_cause),
                ),
                SharedHold::Default,
            );
        }
        for account in &history.overrides {
            if !accounts.contains(account.as_str()) {
                change(
                    WaitScope::Account(account.clone()),
                    history.account(account),
                    SharedHold::Default,
                    SharedHold::Default,
                );
            }
        }
        self.shared_may_change = retry_or_hold || !accounts.is_empty();
        if changes.is_empty() {
            return Ok(());
        }
        // default: without a previous change, the current time supplies the lower bound.
        let floor = history.last.map_or(at, |(at, _)| at);
        let at = at.max(floor).max(self.works.operation_time.get());
        let last = self
            .store
            .keep_shared_waits(self.launched.id, at, &changes)
            .map_err(Fault::Store)?;
        self.pending_shared_waits = Some(Changes { at, last, changes });
        Ok(())
    }

    pub(crate) fn publish_shared_waits(&mut self) {
        if let Some(Changes { at, last, changes }) = self.pending_shared_waits.take() {
            for (scope, hold) in changes {
                self.shared_waits.push(at, scope, hold);
            }
            self.shared_waits.last = Some((at, last));
            self.every.get_mut().changed.every_at(Some(at));
        }
    }

    pub fn shared_wait_sequence(&self) -> u64 {
        self.shared_waits.sequence()
    }

    pub fn shared_waits(&self) -> &History {
        &self.shared_waits
    }
}
