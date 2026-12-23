//! What the agents' service last said of each account's usage, which the owner reads to choose the account the agents
//! run under: the windows its latest rate limit event under the account named, each with how much of it is used and
//! when it resets, or, where that event refused the account's calls and named no window, that the account is at its
//! limit; and when that was said. Every call made under an account may say it, under the account it was handed out
//! with: a try of a round, a keep-warm ping, a fork, a check of the outside, the check of a token as its account is
//! added, and a look.
//!
//! A look is the check's short request under an account, with the program's own read of its usage where the program has
//! one, taken under each account whose usage was last heard of more than [`LOOK_AFTER_MS`] before, or never: as the
//! engine starts, which is under every account, since what is kept here is not read back from the store; and when the
//! owner opens the accounts. The looks are taken all at once, none twice at a time, with none in use as well, that
//! being when the owner chooses one. Each look that ends says whether it failed, and why.
//! Where the program says nothing of the usage in its stream, as Codex's does not, its own read is also made alone, with
//! no short request, once a call has been made under the account and its usage was last heard of more than
//! [`LOOK_AFTER_MS`] before ([`Usages::read_due`]): the usage changes as calls are made.
//!
//! The pages show when each account's usage was heard of, which is the time of the latest reading kept with it. A
//! reading that says what the last said is told to them at most once in [`LOOK_AFTER_MS`], so that a call's report of the
//! same usage does not make every page read the accounts again, and the time they show is never older than that.
//!
//! Provider access is tracked by window and observation time. A configured window's current reading carries its
//! access across a restart. Other usage is current only in memory, as where a round stands is ([`crate::along`]); the
//! store keeps each window's readings as they change, which are its history and never taken as how it stands now.
//! A reported refusal can hold dispatch while the account has an owner's ceiling. A refusal already holding dispatch
//! stays in force after the last ceiling is cleared, until it expires or the provider confirms recovery. For an
//! account that has never had a ceiling, reports update its usage, and round waits govern dispatch. The engine ranks
//! eligible accounts by the reset of the window in which unused quota lapses ([`Usages::resets_of`]). What a look found
//! of the outside, that it was well, is no usage: the driver takes it as it takes any check's, and it ends the
//! account's usage limit ([`crate::Driver::look_found`]).

use std::collections::BTreeMap;

use store::{
    CeilingAccountId, CeilingReading, ProviderRefusals, RetainedProviderLimits, UsageCoverage, WholeAccountAccess,
    WholeAccountState, WindowAccess,
};
use work::Time;

use crate::Found;
use crate::accounts::Accounts;
use crate::outage::LatestLimit;

/// How long after an account's usage was last heard of a look is taken under it as the owner opens the accounts, in
/// milliseconds: usage moves slowly, and a look costs a short request and, for some programs, a start more (judgment).
/// A look the engine took as it started is one too, so an opening soon after a start takes none again.
pub const LOOK_AFTER_MS: u64 = 5 * 60 * 1000;

/// A window of an account's usage, as the service names it.
#[derive(Clone, Debug, PartialEq)]
pub struct Window {
    /// Its name, as the service gives it.
    pub name: String,
    /// How much of it is used, from none at 0 to all at 1, where the service says.
    pub utilization: Option<f64>,
    /// When it resets, where the service says.
    pub resets: Option<Time>,
    /// Whether the service lets the account's calls through in it without a warning.
    pub allowed: bool,
    /// Whether the service refuses the account's calls in it. A window neither allowed nor refused lets them through
    /// with a warning, which is no limit.
    pub refused: bool,
    /// Whether it is the window an unused quota is lost at, as the program says it: the one the accounts are compared
    /// by where the engine chooses the account to move to.
    pub lapses: bool,
    /// How long one cycle of the window is, as the program says it: its reset names when the cycle ends, and this when
    /// it began, by which a ceiling tells whether a reading is of the cycle it holds.
    pub length: Option<u64>,
}

/// What a read of an account's usage by the program's own start found: the usage, or why it could not be read; none
/// where the program has no such read for the account.
pub type ProgramRead = Option<Result<Said, String>>;

/// What the service said of an account's usage in one rate limit event that said anything of it.
#[derive(Clone, Debug, PartialEq)]
pub enum Said {
    /// The windows it named.
    Windows(Vec<Window>),
    /// It refused the account's calls and named no window: the account is at its limit, which resets then, where it
    /// said.
    Limit { resets: Option<Time> },
    /// A whole-account limit and the measured windows reported alongside it.
    WindowsAndLimit { windows: Vec<Window>, resets: Option<Time> },
}

impl Said {
    pub fn windows(&self) -> &[Window] {
        match self {
            Self::Windows(windows) | Self::WindowsAndLimit { windows, .. } => windows,
            Self::Limit { .. } => &[],
        }
    }

    pub fn refusal(&self) -> Option<Option<Time>> {
        match self {
            Self::Limit { resets } | Self::WindowsAndLimit { resets, .. } => Some(*resets),
            Self::Windows(_) => None,
        }
    }

    pub fn with_refusal(self, resets: Option<Time>) -> Self {
        match self {
            Self::Windows(windows) | Self::WindowsAndLimit { windows, .. } => Self::WindowsAndLimit { windows, resets },
            Self::Limit { .. } => Self::Limit { resets },
        }
    }
}

/// What is known of an account's usage.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Usage {
    /// What the service last said of it, and when; none where it never said anything.
    pub seen: Option<(Time, Said)>,
    /// The latest reading of each window the service named, by its name, with when it was heard: an event names one
    /// window, so the event last heard says nothing of the others, and each keeps what it was last said as.
    windows: BTreeMap<String, (Time, Window)>,
    /// Whether a look under the account is under way.
    pub looking: bool,
    /// When the latest look under the account ended, whatever it found.
    pub looked: Option<Time>,
    /// When the latest read of its usage by the program's own start alone ended, whatever it found: made after a call
    /// under the account, for a program whose stream says nothing of the usage, apart from a look.
    pub read: Option<Time>,
    /// When the pages were last told a reading of its usage: the time of the latest hearing, look or read that said it
    /// changed. The time of a reading that says what the last said is moved without telling them, so that a page's time
    /// is never more than [`LOOK_AFTER_MS`] older than the reading ([`Usages::heard`]).
    pub told: Option<Time>,
    /// Why the latest look under the account failed, where it did.
    pub failed: Option<String>,
    /// Why the program's own read of the account's usage in the latest look could not be made or read, where the look
    /// made it and it failed: the look itself did not fail.
    pub not_read: Option<String>,
    /// How that look failed, where it did, as the failure of the round it stands for is told apart: with `failed`,
    /// which says why in words.
    pub failure: Option<decide::run::Failure>,
    /// Latest observation time and usable reset of each window in which unused quota lapses.
    quota_resets: BTreeMap<String, (Time, Time)>,
    access: BTreeMap<String, WindowAccess>,
    whole: Option<WholeAccountAccess>,
    whole_heard: Option<Time>,
    permitted: Vec<UsageCoverage>,
    served: Option<Time>,
    /// The limits already holding dispatch when the owner cleared the last ceiling.
    retained: Option<Retained>,
    /// The manual take that still needs a short request under this account.
    pub(crate) recheck_after_take: Option<Time>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Retained {
    pub addition: CeilingAccountId,
    pub refusals: ProviderRefusals,
}

struct Restriction<'a> {
    window: Option<&'a str>,
    at: Time,
    resets: Option<Time>,
}

impl Usage {
    /// Keeps the windows of what the service said at this time, each in place of what was last said of the window of its
    /// name unless that was said later.
    fn keep_windows(&mut self, at: Time, said: &Said) {
        for window in said.windows() {
            match self.windows.get(&window.name) {
                Some((kept, _)) if *kept > at => {}
                _ => {
                    self.windows.insert(window.name.clone(), (at, window.clone()));
                }
            }
        }
    }

    /// The windows the service named, each as last said and when, but for those whose cycle has ended by `now`: what
    /// was used in it is no reading of the next. A window that says no reset is kept.
    pub fn kept_windows(&self, now: Time) -> impl Iterator<Item = (Time, &Window)> {
        (self.windows.values())
            .filter(move |(_, window)| window.resets.is_none_or(|resets| resets > now))
            .map(|(at, window)| (*at, window))
    }

    /// Whether the service has named a window of this name, in whichever cycle.
    pub fn names_window(&self, name: &str) -> bool {
        self.windows.contains_key(name)
    }

    /// The windows the service refuses the account's calls in at `now`, by name: those whose reset is still to come or
    /// not said, in the order of their names.
    pub fn refused_windows(&self, now: Time) -> Vec<String> {
        let mut names: Vec<String> = (self.restrictions())
            .filter(|limit| limit.resets.is_none_or(|at| at > now))
            .filter_map(|limit| limit.window.map(str::to_string))
            .collect();
        names.sort();
        names.dedup();
        names
    }

    /// When the account's usage was last heard of, by a call that said it, a look that ended or a read that did.
    fn last(&self) -> Option<Time> {
        let seen = self.seen.as_ref().map(|(at, _)| *at);
        seen.max(self.looked).max(self.read).max(self.whole_heard)
    }

    /// Whether a look or a read is due at `now`: the usage was last heard of more than [`LOOK_AFTER_MS`] before, or
    /// never, and none is under way.
    fn due(&self, now: Time) -> bool {
        let stale = self.last().is_none_or(|at| now.0.saturating_sub(at.0) > LOOK_AFTER_MS);
        stale && !self.looking
    }

    pub fn window_access(&self, name: &str) -> Option<WindowAccess> {
        self.access.get(name).copied()
    }

    /// Keeps the provider's answers with a measurement without changing its observation time.
    pub(crate) fn keep_access(&self, name: &str, reading: &mut CeilingReading) {
        reading.access = self
            .window_access(name)
            .filter(|access| *access != reading.provider_access())
            .or(reading.access);
        reading.whole_account = self
            .whole
            .as_ref()
            .filter(|whole| whole.windows.iter().any(|window| window == name))
            .cloned();
        reading.permitted = self
            .permitted
            .iter()
            .filter(|report| report.windows.iter().any(|window| window == name))
            .cloned()
            .collect();
        reading.served = self.served;
    }

    fn remember_permission(&mut self, report: UsageCoverage) {
        // Only reports that cover different windows, or add a newer observation, can answer a later refusal.
        if self
            .permitted
            .iter()
            .any(|previous| previous.at >= report.at && covers(&previous.windows, &report.windows))
        {
            return;
        }
        self.permitted
            .retain(|previous| previous.at > report.at || !covers(&report.windows, &previous.windows));
        self.permitted.push(report);
    }

    fn restrictions(&self) -> impl Iterator<Item = Restriction<'_>> {
        self.access
            .iter()
            .filter(|(_, access)| access.refused)
            .map(|(window, access)| Restriction {
                window: Some(window),
                at: access.at,
                resets: access.resets,
            })
            .chain(self.whole.as_ref().and_then(|report| match report.state {
                WholeAccountState::Refused { resets } | WholeAccountState::RequestRefused { resets } => {
                    Some(Restriction {
                        window: None,
                        at: report.at,
                        resets,
                    })
                }
                WholeAccountState::Allowed => None,
            }))
            .filter(|limit| self.served.is_none_or(|served| limit.at >= served))
    }

    fn dispatch_restrictions(&self, capped: bool) -> impl Iterator<Item = Restriction<'_>> {
        self.restrictions().filter(move |limit| {
            capped
                || self
                    .retained
                    .as_ref()
                    .is_some_and(|retained| retained.refusals.contains(limit.window))
        })
    }

    fn active_refusals(&self, now: Time, keep: impl Fn(Option<&str>) -> bool) -> ProviderRefusals {
        let mut refusals = ProviderRefusals::default();
        for limit in self
            .restrictions()
            .filter(|limit| limit.resets.is_none_or(|at| at > now) && keep(limit.window))
        {
            if let Some(window) = limit.window {
                refusals.windows.insert(window.to_string(), self.access[window]);
            } else {
                refusals.whole_account = self.whole.clone();
            }
        }
        refusals
    }

    pub(crate) fn limited_at(&self, now: Time) -> Option<(Time, Limited)> {
        limit_at(now, self.restrictions())
    }

    pub(crate) fn dispatch_limit(&self, now: Time, capped: bool) -> Option<(Time, Limited)> {
        limit_at(now, self.dispatch_restrictions(capped))
    }
}

fn limit_at<'a>(now: Time, restrictions: impl Iterator<Item = Restriction<'a>>) -> Option<(Time, Limited)> {
    restrictions
        .filter(|limit| limit.resets.is_none_or(|at| at > now))
        .fold(
            None,
            |previous: Option<(Time, Limited)>, Restriction { at, resets, .. }| {
                Some(match previous {
                    Some((began, limit)) => (
                        began.max(at),
                        Limited {
                            resets: limit.resets.max(resets),
                        },
                    ),
                    None => (at, Limited { resets }),
                })
            },
        )
}

fn covers(reported: &[String], windows: &[String]) -> bool {
    !windows.is_empty() && windows.iter().all(|window| reported.contains(window))
}

/// That an account cannot run now, and until when: the latest reset among the limits that stand, where any says one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Limited {
    pub resets: Option<Time>,
}

/// Whether an account is at its usage limit now, and until when, as the owner reads it to choose the account to run
/// under. It is when the service's latest word refuses a window or the whole account and its reset is still to come or
/// not said, or when the engine's rounds met a limit that stands (`limit`) and the service has not spoken since the
/// latest of them without refusing: an account the service finds able to run, after the round that met its limit, is
/// not held by that record. A window the service lets calls through in with a warning is no limit.
pub fn limited(limit: Option<LatestLimit>, usage: Option<&Usage>, now: Time) -> Option<Limited> {
    let standing = |resets: Option<Time>| resets.is_none_or(|resets| resets > now);
    let provider = usage.and_then(|usage| usage.limited_at(now)).map(|(_, limit)| limit);
    let round = limit.filter(|limit| {
        let spoken_since = usage.is_some_and(|usage| {
            usage.seen.as_ref().is_some_and(|(seen, _)| *seen > limit.met)
                || usage.served.is_some_and(|served| served > limit.met)
        });
        standing(limit.resets) && (provider.is_some() || !spoken_since)
    });
    match (provider, round) {
        (Some(provider), Some(round)) => Some(Limited {
            resets: provider.resets.max(round.resets),
        }),
        (provider, round) => provider.or_else(|| round.map(|round| Limited { resets: round.resets })),
    }
}

/// The usage of every account, by its name.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Usages(BTreeMap<String, Usage>);

impl Usages {
    /// What is known of the usage of the account of this name.
    pub fn of(&self, name: &str) -> Option<&Usage> {
        self.0.get(name)
    }

    pub(crate) fn restore(&mut self, name: &str, previous: Option<Usage>) {
        if let Some(previous) = previous {
            self.0.insert(name.to_string(), previous);
        } else {
            self.0.remove(name);
        }
    }

    pub(crate) fn retained(&self, name: &str) -> Option<&Retained> {
        self.of(name)?.retained.as_ref()
    }

    pub(crate) fn retain_limits(&mut self, name: &str, addition: CeilingAccountId, now: Time) {
        if let Some(usage) = self.0.get_mut(name) {
            let refusals = usage.active_refusals(now, |_| true);
            usage.retained = (!refusals.is_empty()).then_some(Retained { addition, refusals });
        }
    }

    pub(crate) fn refresh_retained(&mut self, name: &str, now: Time) {
        if let Some(usage) = self.0.get_mut(name)
            && let Some(previous) = usage.retained.take()
        {
            let refusals = usage.active_refusals(now, |window| previous.refusals.contains(window));
            usage.retained = (!refusals.is_empty()).then_some(Retained {
                addition: previous.addition,
                refusals,
            });
        }
    }

    pub(crate) fn restore_retained(&mut self, saved: RetainedProviderLimits, now: Time) {
        let usage = self.0.entry(saved.name.clone()).or_default();
        for (window, &access) in &saved.refusals.windows {
            if access.at <= now && usage.access.get(window).is_none_or(|current| current.at < access.at) {
                usage.access.insert(window.clone(), access);
            }
        }
        if let Some(whole) = &saved.refusals.whole_account
            && whole.at <= now
            && usage.whole.as_ref().is_none_or(|current| current.at < whole.at)
        {
            usage.whole = Some(whole.clone());
        }
        usage.retained = Some(Retained {
            addition: saved.addition,
            refusals: saved.refusals,
        });
        self.refresh_retained(&saved.name, now);
    }

    /// Asks for a short request under this account at `at`, keeping an entry for an account nothing was heard of; none
    /// asks for no request.
    pub(crate) fn set_recheck(&mut self, name: &str, at: Option<Time>) {
        match at {
            Some(_) => self.0.entry(name.to_string()).or_default().recheck_after_take = at,
            None => {
                if let Some(usage) = self.0.get_mut(name) {
                    usage.recheck_after_take = None;
                }
            }
        }
    }

    pub(crate) fn next_expiry(&self, now: Time, capped: impl Fn(&str) -> bool) -> Option<Time> {
        self.0
            .iter()
            .flat_map(|(name, usage)| usage.dispatch_restrictions(capped(name)))
            .filter_map(|limit| limit.resets)
            .filter(|at| *at > now)
            .min()
    }

    pub(crate) fn retry_without_reset(&self, name: &str, capped: bool) -> Option<(Time, Time)> {
        let usage = self.of(name)?;
        let began = usage
            .dispatch_restrictions(capped)
            .filter_map(|limit| limit.resets.is_none().then_some(limit.at))
            .max()?;
        // default: a restored refusal supplies the first time to retry when no read has run since opening.
        let last = usage.last().unwrap_or(began).max(began);
        Some((Time(last.0.saturating_add(LOOK_AFTER_MS)), began))
    }

    /// A request succeeded after the provider refused the account. Keep the measured windows and their times.
    pub(crate) fn served(&mut self, name: &str, began: Time) -> bool {
        let usage = self.0.entry(name.to_string()).or_default();
        usage.served = usage.served.max(Some(began));
        let mut changed = false;
        if let Some(report) = &mut usage.whole
            && report.at <= began
            && report.state != WholeAccountState::Allowed
        {
            report.at = began;
            report.state = WholeAccountState::Allowed;
            changed = true;
        }
        for access in usage
            .access
            .values_mut()
            .filter(|access| access.refused && access.at <= began)
        {
            *access = WindowAccess {
                at: began,
                allowed: true,
                refused: false,
                ..*access
            };
            changed = true;
        }
        changed
    }

    pub(crate) fn restore_window(&mut self, name: &str, window: &str, reading: &CeilingReading) {
        let usage = self.0.entry(name.to_string()).or_default();
        if reading.lapses {
            usage
                .quota_resets
                .insert(window.to_string(), (reading.at, reading.resets));
        }
        usage.access.insert(window.to_string(), reading.provider_access());
        if let Some(whole) = &reading.whole_account
            && usage.whole.as_ref().is_none_or(|previous| previous.at < whole.at)
        {
            usage.whole = Some(whole.clone());
        }
        for coverage in &reading.permitted {
            usage.remember_permission(coverage.clone());
        }
        usage.served = usage.served.max(reading.served);
    }

    /// Reports on unnamed access can be superseded by a later report covering all the windows sent with it.
    /// A report naming no windows can only be cleared by a successful request or its own reset.
    pub(crate) fn provider_report(
        &mut self,
        name: &str,
        now: Time,
        at: Time,
        said: &Said,
        in_cycle: impl Fn(&Window) -> bool,
        request_windows: &[String],
    ) -> bool {
        let usage = self.0.entry(name.to_string()).or_default();
        let before_success = usage.served.is_some_and(|served| at < served);
        let current_window = |window: &Window| in_cycle(window) && window.resets.is_none_or(|resets| resets > now);
        let mut changed = false;
        for window in said.windows().iter().filter(|window| current_window(window)) {
            if window.lapses
                && let Some(resets) = window.resets
                && usage
                    .quota_resets
                    .get(&window.name)
                    .is_none_or(|(previous, _)| *previous <= at)
            {
                let previous = usage.quota_resets.insert(window.name.clone(), (at, resets));
                changed |= previous.is_none_or(|(_, reset)| reset != resets);
            }
            if before_success {
                continue;
            }
            let access = WindowAccess {
                at,
                resets: window.resets,
                allowed: window.allowed,
                refused: window.refused,
            };
            if usage.access.get(&window.name).is_none_or(|previous| previous.at <= at) {
                changed |= usage.access.get(&window.name).is_none_or(|previous| {
                    (previous.allowed, previous.refused, previous.resets)
                        != (access.allowed, access.refused, access.resets)
                });
                usage.access.insert(window.name.clone(), access);
            }
        }
        if before_success {
            return changed;
        }
        let current = usage.whole.as_ref().is_none_or(|previous| at >= previous.at);
        if let Some(resets) = said.refusal() {
            let windows = said.windows();
            let names: Vec<_> = windows.iter().map(|window| window.name.clone()).collect();
            let superseded = usage
                .permitted
                .iter()
                .any(|report| report.at > at && covers(&report.windows, &names));
            if current
                && !superseded
                // A window can be expired in a current report. Evidence of a previous cycle makes the report stale.
                && windows.iter().all(in_cycle)
                && resets.is_none_or(|reset| reset > now)
            {
                let (windows, state) = if names.is_empty() && !request_windows.is_empty() {
                    (request_windows.to_vec(), WholeAccountState::RequestRefused { resets })
                } else {
                    (names, WholeAccountState::Refused { resets })
                };
                usage.whole_heard = Some(at);
                usage.whole = Some(WholeAccountAccess { at, state, windows });
                changed = true;
            }
        } else {
            let windows: Vec<_> = said
                .windows()
                .iter()
                .filter(|window| !window.refused && current_window(window))
                .map(|window| window.name.clone())
                .collect();
            if current
                && let Some(report) = &mut usage.whole
                && matches!(report.state, WholeAccountState::Refused { .. })
                && covers(&windows, &report.windows)
            {
                report.state = WholeAccountState::Allowed;
                report.at = at;
                usage.whole_heard = Some(at);
                changed = true;
            }
            if !windows.is_empty() {
                usage.remember_permission(UsageCoverage { at, windows });
            }
        }
        changed
    }

    /// Takes what the service said of the usage of the account of this name at `now`, where it is added and not
    /// removed; gives whether it is news to tell the pages: what it says changed, or the pages were last told a reading
    /// more than [`LOOK_AFTER_MS`] before. The same said again, as each call of a round says it, moves the time it was
    /// heard at, which `due` and `limited` read, and is told only so often.
    pub fn heard(&mut self, accounts: &Accounts, now: Time, name: &str, said: Said) -> bool {
        if !accounts.is_held(name) {
            return false;
        }
        let usage = self.0.entry(name.to_string()).or_default();
        if usage.seen.as_ref().is_some_and(|(at, _)| *at > now) {
            return false;
        }
        if said.windows().is_empty() && usage.seen.as_ref().is_some_and(|(_, was)| !was.windows().is_empty()) {
            return false;
        }
        // An event names one window, so it is news where a window of it is not as it was kept, or where its refusal of
        // the whole account is not as the last said it; the windows it does not name are not said to have changed.
        let differs = said
            .windows()
            .iter()
            .any(|window| usage.windows.get(&window.name).map(|(_, kept)| kept) != Some(window))
            || said.refusal() != usage.seen.as_ref().and_then(|(_, was)| was.refusal());
        let told_long_ago = usage
            .told
            .is_none_or(|told| now.0.saturating_sub(told.0) > LOOK_AFTER_MS);
        usage.keep_windows(now, &said);
        usage.seen = Some((now, said));
        let changed = differs || told_long_ago;
        if changed {
            usage.told = Some(now);
        }
        changed
    }

    /// The accounts a look is to be taken under at `now`, each marked as being looked at: those added and not removed
    /// whose usage was last heard of more than [`LOOK_AFTER_MS`] before, or never, and under which none is under way.
    pub fn looks(&mut self, accounts: &Accounts, now: Time) -> Vec<String> {
        let mut names = Vec::new();
        for live in accounts.live() {
            let usage = self.0.entry(live.name.clone()).or_default();
            if usage.due(now) {
                usage.looking = true;
                names.push(live.name);
            }
        }
        names
    }

    /// Whether a read of the usage of the account of this name by the program's own start is due at `now`: the account is
    /// added, and its usage was last heard of more than [`LOOK_AFTER_MS`] before, or never, and no look or read is under
    /// way. Where it is due, the account is marked as being looked at.
    pub fn read_due(&mut self, accounts: &Accounts, now: Time, name: &str) -> bool {
        if !accounts.is_held(name) {
            return false;
        }
        let usage = self.0.entry(name.to_string()).or_default();
        let due = usage.due(now);
        usage.looking |= due;
        due
    }

    /// Takes what a read of the usage of the account of this name by the program's own start found at `now`: the usage
    /// it said, or why it could not be read, none where the program has no such read for the account. Gives whether
    /// what the pages show changed: a read that found the usage always does, since the time it was read at is new, even
    /// where it says what the last said; one that failed keeps the usage and its time, and changes only the reason it
    /// says; none where the program has no such read changes nothing.
    pub fn read(&mut self, accounts: &Accounts, now: Time, name: &str, read: ProgramRead) -> bool {
        if !accounts.is_held(name) {
            return self.0.remove(name).is_some();
        }
        let usage = self.0.entry(name.to_string()).or_default();
        usage.looking = false;
        usage.read = Some(now);
        match read {
            Some(Ok(said)) => {
                if usage.seen.as_ref().is_none_or(|(at, _)| *at <= now) {
                    usage.keep_windows(now, &said);
                    usage.seen = Some((now, said));
                }
                usage.not_read = None;
                usage.told = Some(now);
                true
            }
            Some(Err(why)) => {
                let changed = usage.not_read.as_ref() != Some(&why);
                usage.not_read = Some(why);
                changed
            }
            None => false,
        }
    }

    /// Takes what a look under the account of this name found at `now`, with what the service said of its usage, where
    /// it said anything; gives whether what is known changed. The look's own outcome says whether it failed: one that
    /// found the outside well, or the account at its usage limit, which is a word on its usage, failed nothing, and
    /// puts an earlier failure by.
    pub fn looked(&mut self, accounts: &Accounts, now: Time, name: &str, found: &Found, said: Option<Said>) -> bool {
        if !accounts.is_held(name) {
            return self.0.remove(name).is_some();
        }
        let usage = self.0.entry(name.to_string()).or_default();
        let was = usage.clone();
        usage.looking = false;
        usage.looked = Some(now);
        if let Some(said) = said {
            usage.keep_windows(now, &said);
            usage.seen = Some((now, said));
            usage.told = Some(now);
        }
        (usage.failed, usage.failure) = match found {
            Found::Down { failure, why, .. } if *failure != decide::run::Failure::UsageLimit => {
                (Some(why.clone()), Some(*failure))
            }
            _ => (None, None),
        };
        *usage != was
    }

    /// Takes why the program's own read of the usage of the account of this name failed in the look that ended, none
    /// where the look made no read or it was read; gives whether what is known changed.
    pub fn not_read(&mut self, accounts: &Accounts, name: &str, why: Option<String>) -> bool {
        if !accounts.is_held(name) {
            return false;
        }
        let usage = self.0.entry(name.to_string()).or_default();
        let changed = usage.not_read != why;
        usage.not_read = why;
        changed
    }

    /// The latest usable reset reported for the window in which the account's unused quota lapses.
    pub fn resets_of(&self, name: &str, now: Time) -> Option<Time> {
        self.0
            .get(name)?
            .quota_resets
            .values()
            .map(|&(_, resets)| resets)
            .filter(|resets| *resets > now)
            .max()
    }

    /// What is known of each account, by its name in the order of the names.
    pub fn each(&self) -> impl Iterator<Item = (&str, &Usage)> {
        self.0.iter().map(|(name, usage)| (name.as_str(), usage))
    }

    /// Lets go of what is known of every account that is no longer added.
    pub fn keep_only(&mut self, accounts: &Accounts) {
        self.0.retain(|name, _| accounts.is_held(name));
    }
}

#[cfg(test)]
mod tests {
    use store::{AccountAct, AccountRecord, AccountTaker};

    use super::*;

    fn accounts(names: &[&str]) -> Accounts {
        Accounts::new(
            (names.iter())
                .map(|name| AccountRecord {
                    name: name.to_string(),
                    what: AccountAct::Added,
                    kind: Some(store::AccountKind::Token),
                    program: Some("claude".to_string()),
                    at: Time(0),
                    taker: AccountTaker::Owner,
                    left_resets: None,
                    left_ceiling: None,
                })
                .collect(),
            &["claude", "codex"],
        )
    }

    fn week(utilization: f64, allowed: bool) -> Said {
        Said::Windows(vec![Window {
            name: "seven_day".to_string(),
            utilization: Some(utilization),
            resets: Some(Time(9_000_000)),
            allowed,
            length: None,
            lapses: true,
            refused: !allowed,
        }])
    }

    fn down(failure: decide::run::Failure, why: &str) -> Found {
        Found::Down {
            failure,
            why: why.to_string(),
            resets: None,
        }
    }

    // Why the program's own read of an account's usage failed is kept with the account apart from why a look failed: the
    // look that made the read did not fail. It is said changed only where it differs, cleared by a look that read the
    // usage, and kept for no account that is not added. Fails where a read that failed makes the look fail, the same word
    // again is news, or an account not added is kept.
    #[test]
    fn why_a_read_of_the_usage_failed_is_kept_apart_from_why_a_look_failed() {
        let accounts = accounts(&["work"]);
        let mut usages = Usages::default();
        assert!(usages.looked(&accounts, Time(1_000), "work", &Found::Well, None));
        assert!(usages.not_read(&accounts, "work", Some("no answer".to_string())));
        assert!(
            !usages.not_read(&accounts, "work", Some("no answer".to_string())),
            "the same said again is no news"
        );
        let kept = usages.of("work").unwrap();
        assert_eq!(
            (kept.not_read.as_deref(), kept.failed.as_deref()),
            (Some("no answer"), None)
        );
        assert!(usages.not_read(&accounts, "work", None));
        assert_eq!(usages.of("work").unwrap().not_read, None);
        assert!(!usages.not_read(&accounts, "other", Some("x".to_string())));
        assert!(usages.of("other").is_none());
    }

    // The accounts added for another program are looked under too, with that program: an item pinned to one runs under it,
    // and the owner chooses it by what the look finds. Fails where a look is taken only under the accounts of the program
    // the engine runs.
    #[test]
    fn a_look_is_taken_under_the_accounts_of_every_program() {
        let mut records = accounts(&["work", "home"]).every_record().to_vec();
        records[1].program = Some("codex".to_string());
        for runs in [&["claude", "codex"][..], &["claude"], &["other"]] {
            let mut usages = Usages::default();
            assert_eq!(
                usages.looks(&Accounts::new(records.clone(), runs), Time(1_000)),
                ["work", "home"],
                "the engine can run {runs:?}"
            );
        }
        let mut usages = Usages::default();
        assert!(
            usages.heard(
                &Accounts::new(records.clone(), &["claude"]),
                Time(1_000),
                "home",
                week(0.1, true)
            ),
            "what a pinned item's round says of the usage of an account of the other program is kept"
        );
    }

    // Microseconds, nothing run: what decides when a look spends a request, and what a look leaves known.
    #[test]
    fn a_look_is_taken_under_each_account_last_heard_of_long_enough_ago_or_never_and_none_twice() {
        let accounts = accounts(&["work", "home", "away"]);
        let mut usages = Usages::default();
        assert!(usages.heard(&accounts, Time(1_000), "work", week(0.04, true)));
        assert!(
            !usages.heard(&accounts, Time(1_000), "work", week(0.04, true)),
            "said again, it is no news"
        );
        assert!(
            !usages.heard(&accounts, Time(1_000), "gone", week(0.5, true)),
            "no such account"
        );
        let at = Time(1_000 + LOOK_AFTER_MS);
        assert_eq!(
            usages.looks(&accounts, at),
            ["home", "away"],
            "work was heard of five minutes ago"
        );
        assert_eq!(
            usages.looks(&accounts, at),
            Vec::<String>::new(),
            "none twice at a time"
        );
        assert!(usages.of("home").unwrap().looking);
        // A look that failed says why, and is not taken again until it is stale.
        let offline = down(
            decide::run::Failure::Offline,
            "The network does not reach the agents' service.",
        );
        assert!(usages.looked(&accounts, at, "away", &offline, None));
        let away = usages.of("away").unwrap();
        assert_eq!((away.looking, away.seen.clone()), (false, None));
        assert_eq!(
            away.failed.as_deref(),
            Some("The network does not reach the agents' service.")
        );
        assert_eq!(away.failure, Some(decide::run::Failure::Offline));
        // A look that met the usage limit is a word on the usage, and failed nothing.
        let limit = Found::Down {
            failure: decide::run::Failure::UsageLimit,
            why: "You've hit your weekly limit".to_string(),
            resets: Some(Time(9_000_000)),
        };
        let at_limit = Said::Limit {
            resets: Some(Time(9_000_000)),
        };
        assert!(usages.looked(&accounts, at, "home", &limit, Some(at_limit.clone())));
        let home = usages.of("home").unwrap();
        assert_eq!((home.failed.clone(), home.seen.clone()), (None, Some((at, at_limit))));
        assert_eq!(home.failure, None, "a usage limit is no failure");
        let later = Time(at.0 + LOOK_AFTER_MS + 1);
        assert_eq!(usages.looks(&accounts, later), ["work", "home", "away"]);
        // A later look that finds the outside well puts the earlier failure by, though it heard nothing.
        assert!(usages.looked(&accounts, later, "away", &Found::Well, None));
        assert_eq!(usages.of("away").unwrap().failed, None);
        assert_eq!(usages.of("away").unwrap().failure, None);
        // A look that fails after one that heard the usage keeps what was heard, and says why it failed.
        usages.looks(&accounts, Time(later.0 + LOOK_AFTER_MS + 1));
        let refused = down(
            decide::run::Failure::CannotRun,
            "the token of the account work could not be read",
        );
        assert!(usages.looked(&accounts, later, "work", &refused, None));
        let work = usages.of("work").unwrap();
        assert_eq!(work.seen, Some((Time(1_000), week(0.04, true))));
        assert_eq!(
            work.failed.as_deref(),
            Some("the token of the account work could not be read")
        );
        assert_eq!(work.failure, Some(decide::run::Failure::CannotRun));
    }

    // Microseconds, nothing run: a removed account's usage would otherwise stand for a new account of its name.
    #[test]
    fn what_is_known_of_an_account_removed_is_let_go_of() {
        let mut usages = Usages::default();
        usages.heard(&accounts(&["work", "home"]), Time(1), "home", week(0.1, true));
        usages.keep_only(&accounts(&["work"]));
        assert_eq!(usages.of("home"), None);
    }

    /// A window as the service names it: how it stands, and when it resets.
    fn named(name: &str, how: &str, resets: Option<u64>) -> Window {
        Window {
            name: name.to_string(),
            utilization: Some(0.5),
            resets: resets.map(Time),
            allowed: how == "allowed",
            refused: how == "rejected",
            length: None,
            lapses: name == "seven_day",
        }
    }

    fn heard_report(at: u64, said: Said) -> Usage {
        let mut usages = Usages::default();
        usages.provider_report("work", Time(at), Time(at), &said, |_| true, &[]);
        usages.heard(&accounts(&["work"]), Time(at), "work", said);
        usages.0.remove("work").unwrap()
    }

    fn heard_at(at: u64, windows: Vec<Window>) -> Usage {
        heard_report(at, Said::Windows(windows))
    }

    #[test]
    fn separate_window_reports_do_not_clear_an_account_refusal_in_either_arrival_order() {
        let weekly = named("seven_day", "allowed", Some(10_000));
        let short = named("five_hour", "allowed", Some(8_000));
        let reports = [
            (
                Time(100),
                Said::Windows(vec![weekly.clone(), short.clone()]).with_refusal(None),
            ),
            (Time(200), Said::Windows(vec![weekly.clone()])),
            (Time(300), Said::Windows(vec![short.clone()])),
            (Time(400), Said::Windows(vec![weekly, short])),
        ];
        let now = Time(500);
        let held = Some((Time(100), Limited { resets: None }));
        for (order, expected) in [
            (&[0, 1, 2][..], held),
            (&[1, 2, 0][..], held),
            (&[0, 1, 2, 3][..], None),
            (&[3, 1, 2, 0][..], None),
        ] {
            let mut usage = Usages::default();
            for index in order {
                let (at, said) = &reports[*index];
                usage.provider_report("work", now, *at, said, |_| true, &[]);
            }
            assert_eq!(usage.of("work").unwrap().limited_at(now), expected, "{order:?}");
        }
    }

    fn held(met: u64, resets: Option<u64>) -> LatestLimit {
        LatestLimit {
            met: Time(met),
            resets: resets.map(Time),
        }
    }

    // Microseconds, nothing run: what the owner reads to choose an account by. A window the service refuses is a limit
    // whichever window it is, a window it only warns of is none, and the time is the latest reset still to come. Fails
    // where only the weekly window counts, where a warning counts, or where a reset that has passed counts.
    #[test]
    fn an_account_is_at_its_limit_by_a_window_the_service_refuses_and_not_by_one_it_warns_of() {
        let now = Time(1_000);
        let at = |usage: Usage| limited(None, Some(&usage), now);
        assert_eq!(
            at(heard_at(900, vec![named("five_hour", "rejected", Some(2_000))])),
            Some(Limited {
                resets: Some(Time(2_000))
            })
        );
        assert_eq!(
            at(heard_at(
                900,
                vec![
                    named("five_hour", "rejected", Some(2_000)),
                    named("seven_day", "rejected", Some(5_000))
                ]
            )),
            Some(Limited {
                resets: Some(Time(5_000))
            }),
            "the latest reset of those that stand"
        );
        assert_eq!(
            at(heard_at(
                900,
                vec![
                    named("five_hour", "warned", Some(2_000)),
                    named("seven_day", "allowed", Some(5_000))
                ]
            )),
            None,
            "a warning lets the calls through"
        );
        assert_eq!(
            at(heard_at(900, vec![named("five_hour", "rejected", Some(500))])),
            None,
            "a reset that has passed ends it"
        );
        assert_eq!(
            at(heard_at(900, vec![named("five_hour", "rejected", None)])),
            Some(Limited { resets: None }),
            "refused with no reset said"
        );
        assert_eq!(
            at(heard_report(
                900,
                Said::Limit {
                    resets: Some(Time(3_000))
                }
            )),
            Some(Limited {
                resets: Some(Time(3_000))
            }),
            "the account refused with no window named"
        );
        assert_eq!(limited(None, None, now), None, "nothing known is no limit");
    }

    // Microseconds, nothing run: the engine's record of a limit its rounds met holds the account until the service says
    // otherwise after the latest of those rounds. Fails where a later word that lets the account run does not end it, or
    // where a word before the round does.
    #[test]
    fn a_limit_the_rounds_met_holds_until_the_service_speaks_of_the_account_after_them() {
        let now = Time(1_000);
        let limit = held(500, Some(4_000));
        let ok = |at: u64| heard_at(at, vec![named("seven_day", "allowed", Some(9_000))]);
        assert_eq!(
            limited(Some(limit), None, now),
            Some(Limited {
                resets: Some(Time(4_000))
            }),
            "the record alone"
        );
        assert_eq!(
            limited(Some(limit), Some(&ok(400)), now),
            Some(Limited {
                resets: Some(Time(4_000))
            }),
            "a word from before the round that met it says nothing of now"
        );
        assert_eq!(
            limited(Some(limit), Some(&ok(500)), now),
            Some(Limited {
                resets: Some(Time(4_000))
            }),
            "at the same time"
        );
        assert_eq!(
            limited(Some(limit), Some(&ok(600)), now),
            None,
            "a later word that lets the account run"
        );
        let refused = heard_at(600, vec![named("seven_day", "rejected", Some(7_000))]);
        assert_eq!(
            limited(Some(limit), Some(&refused), now),
            Some(Limited {
                resets: Some(Time(7_000))
            }),
            "a later word that refuses it keeps it, to the later reset"
        );
        assert_eq!(
            limited(Some(held(500, Some(900))), None, now),
            None,
            "a record whose reset has passed"
        );
        assert_eq!(
            limited(Some(held(500, None)), None, now),
            Some(Limited { resets: None }),
            "a record that names no reset"
        );
    }

    fn window(name: &str, resets: u64, lapses: bool) -> Window {
        Window {
            name: name.to_string(),
            utilization: Some(0.5),
            resets: Some(Time(resets)),
            allowed: true,
            refused: false,
            length: None,
            lapses,
        }
    }

    // Microseconds, nothing run: what the engine compares the accounts by when it chooses which to move to. Fails where
    // a window the program does not say a quota lapses at gives the reset, or where a reset already past or a limit with
    // no window gives one.
    #[test]
    fn the_reset_of_an_account_is_that_of_the_window_a_quota_lapses_at_and_after_now() {
        let mut usages = Usages::default();
        let missing = Window {
            resets: None,
            ..window("long", 0, true)
        };
        for (account, at, said) in [
            ("work", 2, Said::Windows(vec![window("long", 8_000, true)])),
            ("work", 3, Said::Windows(vec![window("short", 2_000, false)])),
            ("work", 1, Said::Windows(vec![window("long", 9_000, true)])),
            ("work", 4, Said::Windows(vec![missing])),
            ("home", 1, Said::Windows(vec![window("short", 2_000, false)])),
            (
                "away",
                1,
                Said::Limit {
                    resets: Some(Time(5_000)),
                },
            ),
        ] {
            usages.provider_report(account, Time(5), Time(at), &said, |_| true, &[]);
        }
        assert_eq!(
            usages.resets_of("work", Time(1_000)),
            Some(Time(8_000)),
            "the latest usable reset of the window that lapses"
        );
        assert_eq!(
            usages.resets_of("work", Time(8_000)),
            None,
            "a reset not after now is no reset"
        );
        assert_eq!(
            usages.resets_of("home", Time(1_000)),
            None,
            "no window that lapses was named"
        );
        assert_eq!(usages.resets_of("away", Time(1_000)), None, "a limit names no window");
        assert_eq!(
            usages.resets_of("nobody", Time(1_000)),
            None,
            "no reports for this account"
        );
    }

    // Microseconds, nothing run: a read of the usage by the program's own start is due under an account added whose usage
    // was last heard of, by a call, a look or a read, more than the spacing before, or never, and none is under way; a
    // read that failed holds the next off as one that found the usage does, and what it found is kept as a look's is.
    // Fails where a second read is due while one is under way, the spacing is counted from nothing a read ended, an
    // account not added is read, or a read that found the usage again is not news.
    #[test]
    fn a_read_by_the_programs_own_start_is_due_after_the_spacing_and_none_is_under_way() {
        let accounts = accounts(&["work"]);
        let mut usages = Usages::default();
        assert!(usages.read_due(&accounts, Time(1_000), "work"), "never heard of");
        assert!(!usages.read_due(&accounts, Time(1_000), "work"), "one is under way");
        assert!(!usages.read_due(&accounts, Time(1_000), "gone"), "no such account");
        assert!(usages.read(&accounts, Time(2_000), "work", Some(Err("no answer".to_string()))));
        assert_eq!(usages.of("work").unwrap().not_read.as_deref(), Some("no answer"));
        assert!(
            !usages.read_due(&accounts, Time(2_000 + LOOK_AFTER_MS), "work"),
            "a failed read holds the next off as well"
        );
        assert!(usages.read_due(&accounts, Time(2_001 + LOOK_AFTER_MS), "work"));
        let at = Time(2_001 + LOOK_AFTER_MS);
        assert!(usages.read(&accounts, at, "work", Some(Ok(week(0.04, true)))));
        let kept = usages.of("work").unwrap();
        assert_eq!(
            (kept.seen.clone(), kept.not_read.clone()),
            (Some((at, week(0.04, true))), None)
        );
        assert!(!kept.looking, "the read ended");
        assert!(
            usages.read(&accounts, Time(at.0 + 1), "work", Some(Ok(week(0.04, true)))),
            "the same usage read again is news: the time it was read at is new"
        );
        assert_eq!(
            usages.of("work").unwrap().seen,
            Some((Time(at.0 + 1), week(0.04, true))),
            "and the time is the later read's"
        );
        assert!(
            !usages.read(&accounts, Time(at.0 + 2), "work", None),
            "a program with no such read says nothing"
        );
        assert!(
            !usages.read_due(&accounts, Time(at.0 + LOOK_AFTER_MS), "work"),
            "heard of at the latest read"
        );
        assert!(usages.heard(&accounts, Time(at.0 + 3 * LOOK_AFTER_MS), "work", week(0.2, true)));
        assert!(
            !usages.read_due(&accounts, Time(at.0 + 4 * LOOK_AFTER_MS), "work"),
            "a call under the account is a hearing of its usage too"
        );
    }

    // Microseconds, nothing run: a read that found the same usage as the last moves the time the usage was read at and
    // says it changed, since the page shows that time; a read that failed keeps the usage and its time, and says the
    // reason, changed only where the reason is. Fails where the time stays at the earlier read, where a read that
    // failed moves the time, or where the same failure said again is news.
    #[test]
    fn a_read_that_found_the_same_usage_moves_its_time_and_one_that_failed_keeps_both() {
        let accounts = accounts(&["work"]);
        let mut usages = Usages::default();
        assert!(usages.read(&accounts, Time(1_000), "work", Some(Ok(week(0.04, true)))));
        assert!(usages.read(&accounts, Time(2_000), "work", Some(Ok(week(0.04, true)))));
        assert_eq!(usages.of("work").unwrap().seen, Some((Time(2_000), week(0.04, true))));
        assert!(usages.read(&accounts, Time(3_000), "work", Some(Err("no answer".to_string()))));
        let kept = usages.of("work").unwrap();
        assert_eq!(
            (kept.seen.clone(), kept.not_read.as_deref()),
            (Some((Time(2_000), week(0.04, true))), Some("no answer")),
            "the usage and its time are those of the last read that found it"
        );
        assert!(
            !usages.read(&accounts, Time(4_000), "work", Some(Err("no answer".to_string()))),
            "the same failure said again is no news"
        );
        assert_eq!(usages.of("work").unwrap().seen, Some((Time(2_000), week(0.04, true))));
        assert!(
            usages.read(&accounts, Time(5_000), "work", Some(Ok(week(0.04, true)))),
            "a read that finds the usage after a failure is news, and clears the reason"
        );
        assert_eq!(usages.of("work").unwrap().not_read, None);
    }

    // Microseconds, nothing run: a look that brought a reading is the last time the pages were told one, as a hearing and a
    // read are, and one that brought none is not. A report of the same usage within the spacing after the look is no news,
    // and one after it is; a look that brought none leaves the spacing counted from the reading told before it. Fails where
    // a look leaves the time the pages were told as it was (the report after it is told again at once), or where a look
    // that brought no reading moves it.
    #[test]
    fn a_look_that_brought_a_reading_counts_as_the_pages_last_telling_and_one_that_brought_none_does_not() {
        let accounts = accounts(&["work", "home"]);
        let mut usages = Usages::default();
        assert!(usages.looked(&accounts, Time(1_000), "work", &Found::Well, Some(week(0.04, true))));
        assert!(
            !usages.heard(&accounts, Time(1_000 + LOOK_AFTER_MS), "work", week(0.04, true)),
            "within the spacing since the look told the pages"
        );
        assert!(
            usages.heard(&accounts, Time(1_001 + LOOK_AFTER_MS), "work", week(0.04, true)),
            "past the spacing since the look, the same said again is news"
        );
        // A look that brought no reading is a look, and tells nothing of the usage.
        assert!(usages.heard(&accounts, Time(1_000), "home", week(0.1, true)));
        assert!(usages.looked(&accounts, Time(1_000 + LOOK_AFTER_MS - 1), "home", &Found::Well, None));
        assert!(
            usages.heard(&accounts, Time(1_001 + LOOK_AFTER_MS), "home", week(0.1, true)),
            "the spacing is counted from the reading the pages were told, not from a look that brought none"
        );
    }

    // Microseconds, nothing run: what a call's report of the same usage tells the pages. The usage as the service said
    // it is told as it changes, and the same said again within the spacing since the pages were last told is no news,
    // while the time `due` and `limited` read moves with every report; once the spacing has passed since the pages were
    // told, the same said again is news, so that the time the pages show stays within the spacing of the latest report.
    // Fails where a report within the spacing is told, one after it is not, or the time of a report that is not told
    // stays at the earlier one.
    #[test]
    fn the_same_usage_said_again_is_told_to_the_pages_once_in_the_spacing_and_moves_its_time_always() {
        let accounts = accounts(&["work"]);
        let mut usages = Usages::default();
        assert!(usages.heard(&accounts, Time(1_000), "work", week(0.04, true)));
        assert!(
            !usages.heard(&accounts, Time(1_000 + LOOK_AFTER_MS), "work", week(0.04, true)),
            "within the spacing since the pages were told"
        );
        assert_eq!(
            usages.of("work").unwrap().seen,
            Some((Time(1_000 + LOOK_AFTER_MS), week(0.04, true))),
            "yet the time a report was heard at is the latest"
        );
        assert!(
            usages.heard(&accounts, Time(1_001 + LOOK_AFTER_MS), "work", week(0.04, true)),
            "past the spacing since the pages were told, the same said again is news"
        );
        assert!(
            !usages.heard(&accounts, Time(1_002 + LOOK_AFTER_MS), "work", week(0.04, true)),
            "and the spacing is counted from there"
        );
        assert!(
            usages.heard(&accounts, Time(1_003 + LOOK_AFTER_MS), "work", week(0.05, true)),
            "a usage that changed is news at once"
        );
        // What the pages were told by a read counts too: a call's report of the same usage soon after is no news.
        assert!(usages.read(&accounts, Time(9_000_000), "work", Some(Ok(week(0.05, true)))));
        assert!(
            !usages.heard(&accounts, Time(9_000_000 + LOOK_AFTER_MS), "work", week(0.05, true)),
            "within the spacing since a read told the pages"
        );
        assert!(usages.heard(&accounts, Time(9_000_001 + LOOK_AFTER_MS), "work", week(0.05, true)));
    }

    // Microseconds, nothing run: an event that names one window, as Claude's stream gives them, leaves the windows heard
    // before as they were, each with the time it was heard at, and the windows whose cycle has ended by now are not
    // given. Fails where a later event wipes the earlier windows (the week is gone once a five-hour event follows it), where
    // an older event replaces a newer one, or where an ended window is given as a reading.
    #[test]
    fn an_event_that_names_one_window_leaves_the_windows_heard_before_as_they_were() {
        let accounts = accounts(&["work"]);
        let mut usages = Usages::default();
        let five = named("five_hour", "allowed", Some(8_000_000));
        assert!(usages.heard(&accounts, Time(1_000), "work", week(0.95, true)));
        assert!(usages.heard(&accounts, Time(2_000), "work", Said::Windows(vec![five.clone()])));
        let usage = usages.of("work").unwrap();
        let kept: Vec<_> = (usage.kept_windows(Time(3_000)))
            .map(|(at, window)| (at, window.name.as_str(), window.utilization))
            .collect();
        assert_eq!(
            kept,
            [
                (Time(2_000), "five_hour", Some(0.5)),
                (Time(1_000), "seven_day", Some(0.95))
            ]
        );
        assert!(
            usage.names_window("seven_day"),
            "the week is still named after the later event"
        );
        let later: Vec<_> = usage
            .kept_windows(Time(8_500_000))
            .map(|(_, w)| w.name.as_str())
            .collect();
        assert_eq!(later, ["seven_day"], "the five-hour window's cycle has ended");
        // The same window said again within the spacing is no news, and moves only its own time.
        assert!(!usages.heard(&accounts, Time(3_000), "work", Said::Windows(vec![five])));
        // An event older than the latest heard is ignored.
        assert!(!usages.heard(&accounts, Time(1_500), "work", week(0.1, true)));
        // A read takes the windows it says as a hearing does.
        assert!(usages.read(&accounts, Time(4_000), "work", Some(Ok(week(0.96, true)))));
        let usage = usages.of("work").unwrap();
        let week_kept: Vec<_> = usage
            .kept_windows(Time(5_000))
            .filter(|(_, window)| window.lapses)
            .map(|(at, window)| (at, window.utilization))
            .collect();
        assert_eq!(week_kept, [(Time(4_000), Some(0.96))]);
    }

    // Microseconds, nothing run: the windows the service refuses calls in are named, those whose reset is still to come
    // or not said, and none where no window is refused. Fails where an allowed window is named, or one whose reset has
    // passed.
    #[test]
    fn the_windows_the_service_refuses_calls_in_are_named_until_their_reset() {
        let usage = heard_at(
            100,
            vec![
                named("seven_day", "rejected", Some(10_000)),
                named("five_hour", "allowed", Some(8_000)),
            ],
        );
        assert_eq!(usage.refused_windows(Time(200)), ["seven_day".to_string()]);
        assert!(usage.refused_windows(Time(10_000)).is_empty(), "its reset has come");
        let allowed = heard_at(100, vec![named("seven_day", "allowed", Some(10_000))]);
        assert!(allowed.refused_windows(Time(200)).is_empty());
    }
}
