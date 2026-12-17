//! The owner's ceilings and the measured windows that can hold new rounds.

use std::collections::BTreeMap;

use store::{AccountCeiling, CeilingAccountId, CeilingReading, CeilingReason, Storage};
use work::Time;

use crate::usage::{Usage, Window};

/// The providers report reset estimates in whole seconds.
const RESET_STEP_MS: u64 = 1_000;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CeilingHold {
    pub reason: CeilingReason,
    pub since: Time,
    pub until: Time,
}

#[derive(Clone, Copy)]
struct Threshold {
    account: CeilingAccountId,
    percent: f64,
    share: f64,
}

impl Threshold {
    fn new(account: CeilingAccountId, percent: f64) -> Self {
        let share = minimum_share(percent);
        Self {
            account,
            percent,
            share,
        }
    }
}

/// The first representable provider share whose decimal value reaches the owner's decimal percentage.
fn minimum_share(percent: f64) -> f64 {
    if percent == 0.0 {
        return 0.0;
    }
    let percent = percent.to_string();
    let nearest = format!("{percent}e-2")
        .parse::<f64>()
        .expect("a finite percentage makes a share");
    if nearest == 0.0 {
        return nearest.next_up();
    }
    // Compare the decimal values after moving the share's decimal point two places to the right.
    let rounded = nearest.to_string();
    let (share_point, share_digits) = decimal(&rounded);
    let (percent_point, percent_digits) = decimal(&percent);
    if (share_point + 2)
        .cmp(&percent_point)
        .then_with(|| share_digits.cmp(percent_digits))
        .is_lt()
    {
        nearest.next_up()
    } else {
        nearest
    }
}

/// A positive decimal's point relative to its first significant digit, and its significant digits without padding.
fn decimal(text: &str) -> (isize, impl Iterator<Item = u8> + '_) {
    // default: an integer has its decimal point after its last digit.
    let point = text.find('.').unwrap_or(text.len());
    let digits = text.trim_end_matches('0').bytes().filter(u8::is_ascii_digit);
    let leading = digits.clone().take_while(|&digit| digit == b'0').count();
    (point as isize - leading as isize, digits.skip(leading))
}

#[derive(Clone, Default)]
pub(crate) struct Measured {
    threshold: Option<Threshold>,
    reading: Option<CeilingReading>,
    since: Option<Time>,
}

impl Measured {
    fn current(&self, now: Time) -> Option<&CeilingReading> {
        self.reading.as_ref().filter(|reading| reading.deadline > now)
    }

    fn held(&self, now: Time) -> bool {
        self.threshold
            .zip(self.current(now))
            .is_some_and(|(threshold, reading)| reading.used >= threshold.share)
    }
}

pub(crate) struct Ceilings {
    at: Time,
    accounts: BTreeMap<String, BTreeMap<String, Measured>>,
}

impl Ceilings {
    pub(crate) fn opened(now: Time, kept: Vec<(CeilingAccountId, AccountCeiling)>) -> Self {
        let mut ceilings = Self {
            at: now,
            accounts: BTreeMap::new(),
        };
        for (account, saved) in kept {
            let threshold = Threshold::new(account, saved.percent);
            let reading = saved.reading.filter(|reading| reading.at <= now);
            let since = reading
                .as_ref()
                .filter(|reading| reading.deadline > now && reading.used >= threshold.share)
                .map(|reading| reading.at);
            ceilings.accounts.entry(saved.account).or_default().insert(
                saved.window,
                Measured {
                    threshold: Some(threshold),
                    reading,
                    since,
                },
            );
        }
        ceilings
    }

    pub(crate) fn time(&self) -> Time {
        self.at
    }

    /// Advances the clock and reports whether a configured window's reading expired.
    pub(crate) fn advance(&mut self, now: Time) -> bool {
        let was = self.at;
        self.at = self.at.max(now);
        self.accounts.values().flat_map(BTreeMap::values).any(|window| {
            window.threshold.is_some() && window.current(was).is_some() && window.current(self.at).is_none()
        })
    }

    pub(crate) fn contains(&self, account: &str, window: &str) -> bool {
        self.accounts
            .get(account)
            .is_some_and(|windows| windows.contains_key(window))
    }

    pub(crate) fn forget(&mut self, account: &str) {
        self.accounts.remove(account);
    }

    pub(crate) fn saved_account(&self, account: &str) -> Option<BTreeMap<String, Measured>> {
        self.accounts.get(account).cloned()
    }

    pub(crate) fn restore_account(&mut self, account: &str, previous: Option<BTreeMap<String, Measured>>) {
        if let Some(previous) = previous {
            self.accounts.insert(account.to_string(), previous);
        } else {
            self.forget(account);
        }
    }

    pub(crate) fn configured(&self, account: &str) -> impl Iterator<Item = (&str, f64, Option<&CeilingReading>)> {
        self.accounts
            .get(account)
            .into_iter()
            .flat_map(|windows| windows.iter())
            .filter_map(|(name, window)| Some((name.as_str(), window.threshold?.percent, window.current(self.at))))
    }

    pub(crate) fn addition(&self, account: &str) -> Option<CeilingAccountId> {
        self.accounts
            .get(account)?
            .values()
            .find_map(|window| window.threshold.map(|threshold| threshold.account))
    }

    /// Whether the window could still describe this cycle. Expired measurements are filtered separately from access.
    pub(crate) fn in_cycle(&self, account: &str, window: &Window) -> bool {
        let previous = self
            .accounts
            .get(account)
            .and_then(|windows| windows.get(&window.name))
            .and_then(|measured| measured.reading.as_ref());
        !previous.zip(window.resets).is_some_and(|(previous, resets)| {
            window.length.is_some()
                && window.length == previous.length
                && resets < previous.resets
                && !same_cycle(previous, resets, window.length)
        })
    }

    pub(crate) fn measurement(&self, at: Time, window: &Window) -> Option<(f64, Time)> {
        let (used, resets) = (window.utilization?, window.resets?);
        ((0.0..=1.0).contains(&used)
            && at <= self.at
            && resets > self.at
            && window.length.is_none_or(|length| {
                length > 0 && resets.0.saturating_sub(length) <= at.0.saturating_add(RESET_STEP_MS)
            }))
        .then_some((used, resets))
    }

    pub(crate) fn remember_access(
        &mut self,
        store: &mut dyn Storage,
        account: &str,
        usage: &Usage,
    ) -> Result<(), store::Fault> {
        let Some(windows) = self.accounts.get_mut(account) else {
            return Ok(());
        };
        for (name, measured) in windows {
            // The provider can confirm recovery after the measurement's deadline.
            let Some(reading) = measured.reading.as_mut() else {
                continue;
            };
            let mut updated = reading.clone();
            usage.keep_access(name, &mut updated);
            if updated == *reading {
                continue;
            }
            if let Some(threshold) = measured.threshold {
                store.keep_ceiling_reading(threshold.account, name, &updated)?;
            }
            *reading = updated;
        }
        Ok(())
    }

    pub(crate) fn hold(&self, account: &str) -> Option<CeilingHold> {
        self.accounts
            .get(account)?
            .iter()
            .filter_map(|(name, measured)| {
                let reading = measured.current(self.at)?;
                let percent = measured.threshold?.percent;
                measured.held(self.at).then(|| CeilingHold {
                    reason: CeilingReason {
                        window: name.clone(),
                        percent: percent.to_string(),
                    },
                    // default: a restored reading gives the earliest time kept for its hold.
                    since: measured.since.unwrap_or(reading.at),
                    until: reading.deadline,
                })
            })
            .max_by_key(|hold| hold.until)
    }

    pub(crate) fn next_expiry(&self) -> Option<Time> {
        self.accounts
            .values()
            .flat_map(BTreeMap::values)
            .filter(|window| window.threshold.is_some())
            .filter_map(|window| window.current(self.at).map(|reading| reading.deadline))
            .min()
    }

    pub(crate) fn set(
        &mut self,
        store: &mut dyn Storage,
        account: &str,
        name: &str,
        percent: Option<f64>,
    ) -> Result<bool, store::Fault> {
        let measured = self
            .accounts
            .entry(account.to_string())
            .or_default()
            .entry(name.to_string())
            .or_default();
        if measured.threshold.map(|threshold| threshold.percent) == percent {
            return Ok(false);
        }
        measured.threshold = if let Some(percent) = percent {
            let addition = store.keep_account_ceiling(&AccountCeiling {
                account: account.to_string(),
                window: name.to_string(),
                percent,
                reading: measured.reading.clone(),
            })?;
            Some(Threshold::new(addition, percent))
        } else {
            store.clear_account_ceiling(account, name)?;
            None
        };
        measured.since = measured.held(self.at).then_some(self.at);
        Ok(true)
    }

    pub(crate) fn observe(
        &mut self,
        store: &mut dyn Storage,
        account: &str,
        at: Time,
        windows: &[Window],
        usage: &Usage,
    ) -> Result<(), store::Fault> {
        for window in windows {
            let Some((used, resets)) = self.measurement(at, window) else {
                continue;
            };
            let measured = self
                .accounts
                .entry(account.to_string())
                .or_default()
                .entry(window.name.clone())
                .or_default();
            if measured.reading.as_ref().is_some_and(|previous| {
                previous.at > at || (resets < previous.resets && !same_cycle(previous, resets, window.length))
            }) {
                continue;
            }
            let before = measured.held(self.at);
            let same = measured
                .current(self.at)
                .filter(|previous| same_cycle(previous, resets, window.length));
            // default: with no earlier report in this cycle, the provider's reset is its deadline.
            let deadline = same.map_or(resets, |previous| resets.max(previous.deadline));
            let since = (before && same.is_some()).then_some(measured.since).flatten();
            let mut reading = CeilingReading {
                at,
                used,
                resets,
                deadline,
                length: window.length,
                lapses: window.lapses,
                allowed: window.allowed,
                refused: window.refused,
                access: None,
                whole_account: None,
                permitted: Vec::new(),
                served: None,
            };
            usage.keep_access(&window.name, &mut reading);
            if measured.reading.as_ref() == Some(&reading) {
                continue;
            }
            if let Some(threshold) = measured.threshold {
                store.keep_ceiling_reading(threshold.account, &window.name, &reading)?;
            }
            measured.reading = Some(reading);
            // default: a hold that did not already stand begins with this observation.
            measured.since = measured.held(self.at).then_some(since.unwrap_or(at));
        }
        Ok(())
    }
}

fn same_cycle(previous: &CeilingReading, resets: Time, length: Option<u64>) -> bool {
    let gap = previous.resets.0.abs_diff(resets.0);
    if gap <= RESET_STEP_MS {
        return true;
    }
    // Adjacent cycles can appear to overlap when the old reset is late and the new one early.
    // Each estimate can differ by a reset step, so overlap at the previous observation alone is insufficient.
    length.is_some_and(|length| {
        previous.length == Some(length)
            && gap < length.saturating_sub(2 * RESET_STEP_MS)
            && resets > previous.at
            && resets.0.saturating_sub(length) <= previous.at.0
    })
}
