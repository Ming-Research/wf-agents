//! A wait every work shares, one for each service the works reach: the agents' service, and the host the engine's acts
//! reach for the project's repository. A round failed for a cause that is outside every work and the same for all of
//! them holds every round that service serves while it stands: the agents' rounds, at the account's usage limit, for a
//! command line that cannot run, without the network to the service or while the service does not serve; the acts'
//! rounds, without the network to their host. A cause of one service holds nothing of the other, and nothing that comes
//! of the other's rounds ends it. Each is one fact, worked out from the records of every work, never written on each
//! (principle `state-from-records`), and the reason the page gives for every work it holds.
//!
//! The agents' wait stands from the first round of an agent, of any work, that failed so after the last that came
//! back, until a round of an agent that began after the latest that failed so comes back, or the service answers it
//! while it is under way. A usage limit is its account's own: it stands from the first round under that account that
//! met it after the last round under it that came back, and a round under it ends it. While its account is in use it
//! holds the rounds as any cause does. An account added again under a removed name is another account: a try that
//! began before it was added sets it no limit. Once the owner takes another account, a limit met before the take holds
//! the rounds only until that account is checked, at once and not at the reset; a limit met after the take, or once the
//! engine took another account, holds none but its own round, which runs again under the account in use. Any round that
//! began after the limit and came back, or that the service answered, ends it for the accounts not in use. Taking its
//! account back holds the rounds again until it is checked, at once and not at the reset the limit's record says, since
//! the owner can reset an account before that: a record of a limit older than the take is no basis for holding the
//! rounds, nor for moving on from the account taken. From the first round that failed so, no agent's round of any work
//! begins, and no work's session is touched: the engine checks the outside by itself instead ([`Found`]), with no round, until a check finds
//! it well. A check that finds the account in use well ends every usage limit that a round met before the check began
//! ([`outage`]), the look the owner's opening of the accounts takes under an account being such a check: the
//! account answered a short request, so every round goes on at once, none goes first, and no wait
//! says the limit any more; a limit met again after it is a new failure, said from its own time. After a cause that is
//! not a usage limit, one round goes first: the first to begin, the driver giving the turn first to the work whose
//! round met the failure first in the wait. While it is under way the wait holds every other round; once it comes back,
//! or the service answers it, the wait is over and every work goes on from where it was. A round that fails so again
//! holds every round again, until the next check finds it well; one that fails for a cause of its own work lets the
//! next go first. The checks are spaced from half a minute after the latest round that failed so, each next one twice as
//! long after the one before, up to [`LONGEST_CHECK`], and counted over the whole wait ([`Outage::began`]), a limit that
//! a check ended included: a cause the check does not find, which the rounds meet again, is met no more often than the
//! checks are taken. At a usage limit whose reset was said, by the round that met it or by the latest check, none is
//! taken before the reset. A check speaks only of the account it was taken under: once the owner takes another, the
//! outside is checked at once under the account taken, and what was found under the one before is no check of it.
//! Where the owner has let the engine move, a usage limit of the account in use is also ended by the engine's taking
//! another account that a check under it found well ([`move_on`]): the others are checked one at a time, in the order
//! added, each check kept with the `began` of the wait it was taken in; none is taken until each has been checked in the
//! wait, and then the one found well whose usage resets earliest, one whose reset is not known after those known.
//!
//! The acts' wait stands from the latest act, of any work, that failed for want of the network, until an act that began
//! after it comes back, or the host answers it while it is under way: an act says so at the first of its requests that
//! the host answers without an error, as an agent's round does at the service's first message that is no error. A look
//! at the acts' host is taken every half minute: a look is what an act tries, at no cost, and once one reaches the host
//! one act goes first, as one agent's round does once a check finds the outside well. While that act is under way the
//! wait holds every other act; once the host answers it, every act goes on, however long that act runs after.
//!
//! A check of the outside, and a look at the network, is no record: it is what the outside says at a moment, which the
//! driver keeps only while its wait stands. Lost in a stop, it is taken again.
//!
//! What a wait reads of one work's rounds is caught up with the entries the work adds each time it grows, and the driver
//! keeps it with the work ([`Rounds`]): of the rounds that came back, only the latest to begin under each account, and
//! every round that did not. The wait that stands is then worked out from what every work keeps so, without reading any
//! work's records, and at a cost that does not grow with the rounds that came back.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::ops::Bound;
use std::sync::Arc;

use decide::run::Failure;
use decide::{RunId, Seq};
use engine::Refused;
use flow::Outline;
use store::{Item, WorkNumber};
use work::{Back, Time, Work};

use crate::held_all::{self, HeldChanged};

use crate::accounts::Accounts;
use crate::history::ListRead;

mod limits;
mod waits;
pub(crate) use limits::Limits;
pub(crate) use waits::Waits;

#[cfg(test)]
thread_local! {
    /// How many times a wait every work shares was worked out on this thread ([`outage`]): what a test of what a step
    /// of the driver costs reads.
    pub(crate) static WORKED_OUT: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    pub(crate) static LIMIT_LOOKUPS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// How long after the latest round that failed for a cause outside every work the outside is first checked; and how
/// often the network to the acts' host is looked at while it cannot be reached.
pub const PROBE: u64 = 30 * 1000;

/// The longest the engine waits from one check of the outside of the agents' rounds to the next.
pub const LONGEST_CHECK: u64 = 5 * 60 * 1000;

/// How long after the latest round that failed, or the latest check, whichever was later, the next check of the
/// outside of the agents' rounds is taken, `taken` checks having been taken in the wait: [`PROBE`] for the first, twice
/// as long for each next one, up to [`LONGEST_CHECK`].
pub fn spacing(taken: u32) -> u64 {
    PROBE.saturating_mul(1 << taken.min(16)).min(LONGEST_CHECK)
}

/// A service the works reach, each with its wait.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Service {
    /// The agents' service: the rounds of the cells an agent carries out.
    Agents,
    /// The host of the project's repository, as the engine's acts reach it: the rounds of the engine's own cells.
    Host,
}

/// What a check of the outside of the agents' rounds found: what the rounds need from outside every work, an account
/// in use, the network to their service and a short request the service answers, each in turn.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Found {
    /// Everything is well: an account is in use, the network reaches the service and the service answered.
    Well,
    /// What is down, as a failed round's kind of cause, and why, as the check said it; with when the account's usage
    /// limit resets, where the short request met it and said so.
    Down {
        failure: Failure,
        why: String,
        resets: Option<Time>,
    },
}

/// A check of the outside of the agents' rounds that was taken: under which account (none where none was in use), when
/// it began, and what it found. What it found speaks of the outside as it was when the check began: a check that began
/// before the latest round of a wait failed says nothing of that wait.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Check {
    pub under: Option<String>,
    pub began: Time,
    pub found: Found,
}

/// The checks of the outside of the agents' rounds taken while their wait stands: how many, and the latest, when and
/// what it found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Checked {
    pub taken: u32,
    pub at: Time,
    pub found: Found,
    /// The account the latest check was taken under.
    pub account: Option<String>,
}

/// A wait every work shares: why no round of any work that a service serves begins.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Outage {
    /// The service whose rounds it holds.
    pub service: Service,
    /// The kind of the cause the latest round that failed so met: the usage limit, a command line that cannot run, no
    /// network, or a service that does not serve.
    pub failure: Failure,
    /// Why that round failed, as whatever carried it out said.
    pub why: String,
    /// That round: of this work, this run, this number.
    pub work: WorkNumber,
    pub run: RunId,
    pub round: usize,
    /// When the first round that failed so in the wait ended and is not over, a failure that a check found its account
    /// well after not counted: since when what the rounds need is down, as it is said to people.
    pub since: Time,
    /// When the first round that failed so in the wait ended, a failure that a check found its account well after
    /// counted: what the checks of the wait are kept under, and what their spacing goes on from, so that a limit met
    /// again after such a check is not checked every half minute again.
    pub began: Time,
    /// When the latest round that failed so ended.
    pub met: Time,
    /// When the usage limit resets, where the latest round that failed so said so.
    pub resets: Option<Time>,
    /// The checks of the outside taken in the wait, where any was: the agents' wait alone is checked.
    pub checked: Option<Checked>,
    /// When the latest look at the acts' host reached it, where one did since the latest act that failed so: the acts'
    /// wait alone is looked at.
    pub reached: Option<Time>,
    /// When the owner took the account in use, where that was after the latest round that failed so: what the checks
    /// found before was of another account, and the outside is checked at once under this one. The agents' wait alone
    /// has it.
    pub switched: Option<Time>,
    /// The work whose round met the failure first in the wait: once the outside is found well, the driver gives it the
    /// first turn to go first.
    pub first: WorkNumber,
    /// The work whose round of the service is under way, begun after the latest round that failed so: the one that went
    /// first, while it has not come back. None where no such round is under way.
    pub trying: Option<WorkNumber>,
    /// Whether the owner has let the engine move to another account at a usage limit and some other account may yet be
    /// moved to in this wait ([`may_move`]); the agents' wait alone has it.
    pub may_move: bool,
    /// Whether the latest round that failed so met a usage limit that is from before the account in use was taken: the
    /// round was of another account, and the owner took this one after it ended, or of this one, taken again after the
    /// round ended; and the limit still holds the rounds, as no round began after it has come back. What the limit's
    /// record says of its reset is then no basis, and the account in use is checked at once. The agents' wait alone has
    /// it.
    pub moved: bool,
    /// The account the latest round that failed so ran under: whose usage limit it is where the cause is one.
    pub account: Option<String>,
    /// Whether it is an account's own wait ([`outage_under`]): the rounds of the items pinned to the account alone are
    /// held by it, and the others go on.
    pub own: bool,
}

/// The usage limit of an account, while it stands: since the first round under the account that met it after the last
/// round under it that came back, when the latest of those rounds met it, and when it resets, where that round said so.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Limit {
    pub since: Time,
    pub met: Time,
    pub resets: Option<Time>,
}

/// The latest round that met an account's standing usage limit and the reset time it reported.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LatestLimit {
    pub met: Time,
    pub resets: Option<Time>,
}

/// When the rounds the outage holds may begin again.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Until {
    /// Once a check of the outside of the agents' rounds, taken at this time, finds it well.
    Checked { at: Time },
    /// Now: the check taken at this time found the outside well, after the latest round that failed so. The wait
    /// stands until a round that began after that round comes back, and holds nothing meanwhile.
    Well { at: Time },
    /// Every act, once a look at the acts' host, taken from this time on every half minute, finds it reached.
    Looked { at: Time },
}

impl Outage {
    /// When the rounds it holds may begin again.
    pub fn until(&self) -> Until {
        let checked = self.latest();
        match (self.service, checked) {
            (Service::Host, _) => Until::Looked {
                at: Time(self.met.0.saturating_add(PROBE)),
            },
            (
                Service::Agents,
                Some(Checked {
                    at, found: Found::Well, ..
                }),
            ) => Until::Well { at: *at },
            (Service::Agents, checked) => {
                // default: no check taken yet means 0 taken.
                let taken = self.checked.as_ref().map_or(0, |checked| checked.taken);
                // default: with no check taken the wait's own met time is where it begins.
                let from = checked.map_or(self.met, |checked| checked.at);
                // Taken since the latest check, another account is checked at once; so is the account in use where the
                // limit that holds the rounds is another's and none was taken since it was met.
                let spaced = match self.switched {
                    Some(at) if checked.is_none_or(|checked| checked.at < at) => at,
                    _ if self.unchecked() => self.met,
                    _ => Time(from.0.saturating_add(spacing(taken))),
                };
                // The reset the later of the round and the check said: no check is taken before it.
                Until::Checked {
                    // default: a limit that names no reset time leaves the spaced time as it is.
                    at: self.reset().map_or(spaced, |reset| reset.max(spaced)),
                }
            }
        }
    }

    /// Whether it holds every round it would hold now but one, which goes first: a check of the outside found it well,
    /// or a look at the acts' host reached it, after the latest round that failed so, and that one has begun.
    pub fn goes_first(&self) -> bool {
        !self.holds() && self.trying.is_some()
    }

    /// Whether it holds the rounds of the service now: until a check of the outside finds it well, or a look at the
    /// acts' host reaches it, after the latest round that failed so; and then, while the round that goes first is
    /// under way, every other round ([`Outage::goes_first`]).
    pub fn holds_now(&self) -> bool {
        self.holds() || self.trying.is_some()
    }

    /// When the usage limit resets, as the later of the round that met it and the latest check of the outside said,
    /// where either said so.
    pub fn reset(&self) -> Option<Time> {
        match self.latest() {
            Some(Checked {
                found: Found::Down { resets, .. },
                ..
            }) => *resets,
            Some(_) => None,
            // The reset the round said is its account's, and the account in use is not.
            None => (self.resets).filter(|_| self.failure == Failure::UsageLimit && !self.moved),
        }
    }

    /// Whether the usage limit that holds the rounds is another account's than the one in use, which no check has
    /// spoken of since the latest round that failed so: the account in use is not known to be well or down.
    pub fn unchecked(&self) -> bool {
        self.moved && self.latest().is_none()
    }

    /// Whether the rounds it holds are held now: until a check of the outside finds it well, or a look at the acts'
    /// host reaches it, after the latest round that failed so.
    pub fn holds(&self) -> bool {
        match self.until() {
            Until::Well { .. } => false,
            Until::Checked { .. } => true,
            Until::Looked { .. } => self.reached.is_none_or(|at| at < self.met),
        }
    }

    /// What is down, as the latest check of the outside found it after the latest round that failed so, or else as that
    /// round met it: the kind of the cause and why. A check that found it well finds nothing down: what the round met
    /// is said.
    pub fn down(&self) -> (Failure, &str) {
        let (failure, why, _) = self.said();
        (failure, why)
    }

    /// What [`Outage::down`] gives, with the account it was found under: the check's where the check says the cause,
    /// else the round's; none where that names none.
    pub fn said(&self) -> (Failure, &str, Option<&str>) {
        match self.latest() {
            Some(Checked {
                found: Found::Down { failure, why, .. },
                account,
                ..
            }) => (*failure, why, account.as_deref()),
            _ => (self.failure, &self.why, self.account.as_deref()),
        }
    }

    /// The latest check of the outside, where it was taken after the latest round that failed so.
    fn latest(&self) -> Option<&Checked> {
        self.checked.as_ref().filter(|checked| checked.at >= self.met)
    }
}

/// What the engine does, with the owner's leave, at the usage limit of the account in use.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Move {
    /// Takes this account as the one the agents run under: a check found it well. `left_resets` is when the usage limit
    /// of the account left resets, where it was said.
    Take { name: String, left_resets: Option<Time> },
    /// Checks the outside under this account at this time: when the earliest of the accounts that are neither passed over
    /// nor found well is due.
    Check { name: String, at: Time },
    /// Does nothing: the wait is not one that moving to another account ends, or no account is left to move to.
    Stay,
}

/// Where an account other than the one in use stands, in the wait at the in-use account's usage limit, as to being
/// moved to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Candidate {
    /// No check of the outside under it has been taken in this wait, and no limit of its own is known to stand.
    Open,
    /// The latest check under it found the outside well in this wait.
    Well,
    /// The latest check under it found a cause that is not its own, or its usage limit with no reset said: checked
    /// again at this time.
    Spaced { at: Time },
    /// Its usage limit stands until this time, as its records or the latest check under it say: checked again then.
    Waiting { at: Time },
    /// The latest check under it found its token refused: passed over for the rest of the wait.
    Passed,
}

impl Candidate {
    /// Whether the account may still be moved to in this wait, unless its limit stands until a time to come.
    pub(crate) fn left(self) -> bool {
        matches!(self, Candidate::Open | Candidate::Well | Candidate::Spaced { .. })
    }
}

/// The accounts other than the one in use that are open to moves, in the order they were added, each with where it
/// stands as to being moved to in the wait: none where the wait is not the agents' service's, does not hold, or is not
/// at an account's usage limit, or none is in use. `checked` holds, by account, the checks taken in the waits, each with
/// the `began` of the wait it was taken in; the checks under an account that is not the one in use are of the account's
/// being moved to, and of this wait where that is the wait's `began`.
pub fn candidates(
    outage: &Outage,
    accounts: &Accounts,
    limit_reset: impl Fn(&str) -> Option<Time>,
    checked: &BTreeMap<Option<String>, (Time, Checked)>,
    now: Time,
) -> Vec<(String, Candidate)> {
    // Another account's limit holds the rounds until the account in use is checked: it is not moved on from before.
    if outage.service != Service::Agents
        || !outage.holds()
        || outage.down().0 != Failure::UsageLimit
        || outage.unchecked()
    {
        return Vec::new();
    }
    candidates_for(outage.began, accounts, limit_reset, checked, |_| None, now)
}

/// Where another runnable, open account stands in this wait, including any owner ceiling that holds it.
pub(crate) fn candidates_for(
    began: Time,
    accounts: &Accounts,
    limit_reset: impl Fn(&str) -> Option<Time>,
    checked: &BTreeMap<Option<String>, (Time, Checked)>,
    restriction: impl Fn(&str) -> Option<Option<Time>>,
    now: Time,
) -> Vec<(String, Candidate)> {
    let Some(in_use) = accounts.in_use() else {
        return Vec::new();
    };
    // Read the latest recorded reset only for a candidate with no check of this wait.
    (accounts.live_runnable().into_iter())
        .filter(|live| live.name != in_use && live.open_to_moves)
        .map(|live| {
            let held = restriction(&live.name);
            if let Some(at) = held.flatten() {
                return (live.name, Candidate::Waiting { at });
            }
            let own = checked
                .get(&Some(live.name.clone()))
                .filter(|(of, _)| *of == began)
                .map(|(_, check)| check);
            let state = match own {
                Some(Checked { found: Found::Well, .. }) if held.is_none() => Candidate::Well,
                Some(Checked { found: Found::Well, .. }) => Candidate::Open,
                Some(Checked {
                    found: Found::Down { failure, resets, .. },
                    at,
                    taken,
                    ..
                }) => match (failure, resets) {
                    (Failure::CannotRun, _) => Candidate::Passed,
                    (Failure::UsageLimit, Some(reset)) if reset > at => Candidate::Waiting { at: *reset },
                    _ => Candidate::Spaced {
                        at: Time(at.0.saturating_add(spacing(*taken))),
                    },
                },
                None => match limit_reset(&live.name) {
                    Some(reset) if reset > now => Candidate::Waiting { at: reset },
                    _ => Candidate::Open,
                },
            };
            (live.name, state)
        })
        .collect()
}

/// Whether the engine may yet move to an account in this wait: some other account is not passed over, nor held by a
/// usage limit that stands until a time to come ([`candidates`]).
pub fn may_move(
    outage: &Outage,
    accounts: &Accounts,
    limit_reset: impl Fn(&str) -> Option<Time>,
    checked: &BTreeMap<Option<String>, (Time, Checked)>,
    now: Time,
) -> bool {
    (candidates(outage, accounts, limit_reset, checked, now).into_iter()).any(|(_, candidate)| candidate.left())
}

/// What the engine does in the wait at the in-use account's usage limit, the owner having let it move to another
/// account: once no other account is left that was never checked in the wait, takes of those a check found well the one
/// whose usage resets earliest (`reset_of`), one whose reset is not known after those known, ties in the order added: the
/// account whose usage resets first loses what it has left unused, at its reset. Until then, and where none was found
/// well, asks for the check of the account whose check is due first, an account never checked in the wait being due when
/// the wait began, and one that was checked being due when its check says ([`Candidate`]).
pub fn move_on(
    outage: &Outage,
    accounts: &Accounts,
    limit_reset: impl Fn(&str) -> Option<Time>,
    checked: &BTreeMap<Option<String>, (Time, Checked)>,
    reset_of: impl Fn(&str) -> Option<Time>,
    now: Time,
) -> Move {
    let candidates = candidates(outage, accounts, limit_reset, checked, now);
    choose_move(&candidates, outage.met, outage.reset(), reset_of)
}

pub(crate) fn choose_move(
    candidates: &[(String, Candidate)],
    met: Time,
    left_resets: Option<Time>,
    reset_of: impl Fn(&str) -> Option<Time>,
) -> Move {
    // Each account is checked before one is taken, so that the one taken is the one whose usage resets first of all that
    // can run: an account that is found at its limit, refused or at a cause that is not its own waits for no check.
    if !candidates.iter().any(|(_, candidate)| *candidate == Candidate::Open) {
        let best = (candidates.iter().enumerate())
            .filter(|(_, (_, candidate))| *candidate == Candidate::Well)
            // A reset not known sorts after every reset known.
            .min_by_key(|(at, (name, _))| {
                let reset = reset_of(name);
                (reset.is_none(), reset, *at)
            });
        if let Some((_, (name, _))) = best {
            return Move::Take {
                name: name.clone(),
                left_resets,
            };
        }
    }
    let due = |candidate: &Candidate| match candidate {
        Candidate::Open => Some(met),
        Candidate::Spaced { at } | Candidate::Waiting { at } => Some(*at),
        Candidate::Well | Candidate::Passed => None,
    };
    (candidates.iter())
        .filter_map(|(name, candidate)| due(candidate).map(|at| (at, name)))
        .min_by_key(|(at, _)| *at)
        // default: with no account to take or check the engine stays, which is the documented result.
        .map_or(Move::Stay, |(at, name)| Move::Check { name: name.clone(), at })
}

/// A work's rounds as the waits every work shares read them, of each service: caught up with the entries the work added
/// each time it grows ([`Rounds::catch_up`]), and kept with the work by the driver, so that a wait is worked out from
/// every work without reading any work's records again, and a step reads only the entries it added. Two are equal where
/// a wait reads the same of them, whatever they were read by.
#[derive(Clone, Debug, Default)]
pub struct Rounds {
    /// Of the cells an agent carries out.
    agents: Served,
    /// Of the engine's own acts.
    host: Served,
    /// How far the work's records were read, and what of them a later entry adds to.
    read: Read,
    /// What the rounds took in that what holds every work has not yet taken from them ([`Outside::take`]).
    fresh: RefCell<Fresh>,
    limit_changes: limits::Changes,
}

/// What a work's rounds took in since what holds every work last took it from them ([`Outside`]): each service's
/// begins and shared failures, the agents' returns under named accounts, and whether the rounds were read anew.
#[derive(Clone, Debug, Default)]
struct Fresh {
    begins: [Vec<Time>; 2],
    account_returns: Vec<(String, Time, Time)>,
    failed: [Vec<Shared>; 2],
    anew: bool,
}

/// A round that failed for a cause every work shares, as what holds every work keeps it: when it ended, the position of
/// its run's start and its number in the run, the kind of its failure and what it said.
#[derive(Clone, Debug)]
struct Shared {
    time: Time,
    start: usize,
    number: usize,
    failure: Failure,
    why: String,
    account: Option<String>,
    /// When its latest try began, and the round's beginning where it recorded none.
    tried: Time,
}

/// The failure of a round that failed for a cause every work shares, as what came back says it: the kind and what it
/// said; none of any other end.
fn shared(back: Option<&Back>) -> Option<(Failure, &String)> {
    match back {
        Some(Back::Failed { why, failure, .. }) if failure.shared() => Some((*failure, why)),
        _ => None,
    }
}

/// The place of a service among what a work's rounds took in ([`Fresh`]): the agents' first.
fn place_of(service: Service) -> usize {
    match service {
        Service::Agents => 0,
        Service::Host => 1,
    }
}

impl Fresh {
    /// Takes in a round of the service at this place that began, and failed so where it did.
    fn take(&mut self, place: usize, (began, failed): (Time, Option<Shared>)) {
        self.begins[place].push(began);
        self.failed[place].extend(failed);
    }
}

impl PartialEq for Rounds {
    fn eq(&self, other: &Rounds) -> bool {
        self.agents == other.agents && self.host == other.host
    }
}

impl Eq for Rounds {}

/// A work's rounds of the cells one service serves.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Served {
    /// Of the rounds that came back, the latest to begin under each account, by the account they ran under as their
    /// last tries recorded it, none where they ran under none: when it began, and the place of the entry of its
    /// beginning, each the latest of any of them. All that a wait reads of them.
    came: BTreeMap<Option<String>, (Time, Seq)>,
    /// Each round that did not come back: under way, failed, or dropped as its run was abandoned. By the position of the
    /// start of its run in the list of starts and its number in the run: in the order of their runs' starts, and in
    /// each run in the order of their numbers.
    open: BTreeMap<(usize, usize), Taken>,
    /// When each round began, whether or not it came back, in the order of the times: what tells when a stretch in
    /// which a cause every work shares held back was over ([`outside_spans`]).
    began: Vec<Time>,
    /// Returned rounds that can end a historical usage limit, by account.
    account_returns: BTreeMap<String, Recoveries>,
}

/// The earliest return of a round sent after any given time. A round can be dropped from the index if another was
/// sent at or after it and returned no later. This leaves both times increasing, even when rounds finish out of order.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Recoveries(BTreeMap<Time, Time>);

impl Recoveries {
    fn insert(&mut self, began: Time, returned: Time) -> bool {
        if returned < began || self.0.range(began..).next().is_some_and(|(_, &end)| end <= returned) {
            return false;
        }
        while let Some((&start, &end)) = self.0.range(..=began).next_back() {
            if end < returned {
                break;
            }
            self.0.remove(&start);
        }
        self.0.insert(began, returned);
        true
    }

    fn after(&self, failed: Time) -> Option<Time> {
        self.0
            .range((Bound::Excluded(failed), Bound::Unbounded))
            .next()
            .map(|(_, &end)| end)
    }
}

/// A round of a cell that did not come back, as the outage reads it.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Taken {
    work: WorkNumber,
    run: RunId,
    number: usize,
    /// The account its last try ran under; none where it ran under none, or recorded no try.
    account: Option<String>,
    /// Whether its work's item was pinned to the account it ran under as the round began: its usage limit is the
    /// pinned account's, which holds the rounds of the items pinned to it and no other work's rounds
    /// ([`outage_under`]). It is as the item was then, so that an item taken off the account, or put on another, is
    /// not held for the limit of an account it no longer runs under.
    pinned: bool,
    began: Time,
    /// The place of the entry of its beginning, in its work.
    began_at: Seq,
    /// When its latest try began, and the round's beginning where it recorded none: a usage limit it met is the limit of
    /// the account of its name only as that account was added by then.
    tried: Time,
    /// When it ended, and what came back; none while it is under way. What came back is none for a round whose run
    /// was abandoned, when it was dropped, and else is its failure, which the work holds and this shares.
    ended: Option<(Time, Seq, Option<Arc<Back>>)>,
}

impl Taken {
    /// When it ended, where, and what came back; none while it is under way.
    fn end(&self) -> Option<(Time, Seq, Option<&Back>)> {
        (self.ended.as_ref()).map(|(time, at, back)| (*time, *at, back.as_deref()))
    }
}

/// How far a work's records were read for its rounds, and what of them a later entry adds to.
#[derive(Clone, Debug, Default)]
struct Read {
    /// What they were read by: the version of its flow the work was on, none where none was kept, and how many
    /// readings its records were read through; none where nothing was read.
    by: Option<(Option<String>, usize)>,
    started: ListRead,
    rounds: ListRead,
    returned: ListRead,
    ran: ListRead,
    /// The latest place of the entries read.
    latest: Option<Seq>,
    /// The account of each round, by its run and number, as the latest of its tries read recorded it.
    /// The account each round's latest try ran under, and the place of the entry of that try.
    accounts: BTreeMap<(RunId, usize), (Option<String>, Seq)>,
    /// What was read of each run.
    runs: BTreeMap<RunId, RunRead>,
}

/// What was read of a run: its starts, the places its rounds began at, and the places they ended at, with whether each
/// came back.
#[derive(Clone, Debug, Default)]
struct RunRead {
    /// Each start of the run whose cell the version of the work's flow has: its position in the list of starts, and
    /// whether an agent carries its cell out.
    starts: Vec<(usize, bool)>,
    /// Where each round began, in the order of their numbers.
    began: Vec<Seq>,
    /// Where each round ended, in the order of their numbers, with whether it came back. What came back is read from
    /// the work where a round is placed, so that what is kept of a failed round is the work's own.
    ended: Vec<(Seq, bool)>,
}

/// Whether what came back says the round came back: it asked for something, or handed something in, and did not fail.
fn came_back(back: Option<&Back>) -> bool {
    matches!(back, Some(Back::Asked(_) | Back::HandedIn(_) | Back::Returned { .. }))
}

#[cfg(test)]
thread_local! {
    /// How many entries of works' records the rounds kept of them read on this thread ([`Rounds::catch_up`]): what a
    /// test of what a step reads reads.
    pub(crate) static ENTRIES_READ: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

impl Rounds {
    /// The rounds of the work of this number, read whole from its records ([`Rounds::catch_up`]), with whether the
    /// work's `item` was pinned to the account each ran under as it began: none of a work on no version kept.
    pub fn of(
        number: WorkNumber,
        outline: Option<&Outline>,
        work: &Work,
        item: Option<&Item>,
    ) -> Result<Rounds, Refused> {
        let mut rounds = Rounds::default();
        rounds.catch_up(number, None, outline, work, item)?;
        Ok(rounds)
    }

    /// Catches the rounds up with the entries the work of this number added since they were last caught up, each served
    /// as `outline`, the version the work is on, named `version`, has its cell, with the account its last try ran under
    /// and whether the work's `item` was pinned to that account as the round began ([`Item::pin_at`]): none of a work
    /// on no version kept, of whose cells that version does not say which an agent carries out. They are read again
    /// from the first entry where the version or the readings the records were read through changed, where a list read
    /// no longer goes on as it was read, where an entry was added at or before a place read, and where a try names a
    /// round that already came back. Refused where the records give no time to a round of a cell the version has, which
    /// leaves nothing read.
    pub fn catch_up(
        &mut self,
        number: WorkNumber,
        version: Option<&str>,
        outline: Option<&Outline>,
        work: &Work,
        item: Option<&Item>,
    ) -> Result<(), Refused> {
        // Rounds that had read something and are read anew leave what was taken from them before theirs no longer.
        let had = self.read.by.is_some();
        let Some(outline) = outline else {
            if had {
                self.anew(had);
            }
            return Ok(());
        };
        let by = (version.map(str::to_string), work.readings.len());
        if self.read.by.as_ref() != Some(&by) || !self.goes_on(work) {
            self.anew(had);
        }
        let mut read = self.read_on(number, outline, work, item);
        if matches!(read, Ok(false)) {
            self.anew(had);
            read = self.read_on(number, outline, work, item);
            debug_assert!(
                !matches!(read, Ok(false)),
                "rounds read from the first entry have nothing read before to be out of order with"
            );
        }
        match read {
            Ok(_) => {
                self.read.by = Some(by);
                Ok(())
            }
            // A work whose records give a round no time is refused, and then held at fault, whose rounds are read whole
            // again and come to none ([`crate::Held`]'s `hold_at_fault`): emptied at once, a wait reads none of them in
            // between either.
            Err(refused) => {
                self.anew(had);
                Err(refused)
            }
        }
    }

    /// Starts the rounds over, saying they were read anew where they had read something (`had`).
    fn anew(&mut self, had: bool) {
        *self = Rounds::default();
        self.fresh.get_mut().anew = had;
        // A full read supplies the whole limit evidence, including when the work is first opened.
        self.limit_changes.anew = true;
    }

    /// Says the rounds were read anew, as where they were replaced by rounds read whole: what holds every work then
    /// takes them anew ([`Outside::take`]).
    pub fn read_anew(&mut self) {
        self.fresh.get_mut().anew = true;
        self.limit_changes.anew = true;
    }

    /// Says that all the rounds hold was taken by those who keep it, as of the rounds of a settled work read again.
    pub fn taken_in(&mut self) {
        self.fresh = RefCell::default();
        self.limit_changes = limits::Changes::default();
    }

    /// What a wait every work shares reads of the rounds of a settled work ([`outage_kept`]): when the latest that came
    /// back began, and those that did not come back.
    pub fn of_waits(&self) -> Rounds {
        let of_waits = |served: &Served| Served {
            came: served.came.clone(),
            open: served.open.clone(),
            ..Served::default()
        };
        Rounds {
            agents: of_waits(&self.agents),
            host: of_waits(&self.host),
            ..Rounds::default()
        }
    }

    /// What the rounds took in since this was last asked, which they no longer hold as fresh ([`Fresh`]).
    fn take_fresh(&self) -> Fresh {
        std::mem::take(&mut *self.fresh.borrow_mut())
    }

    /// Whether each list read goes on from where it was read.
    fn goes_on(&self, work: &Work) -> bool {
        let (m, r) = (&self.read, &work.records);
        m.started.goes_on(&r.started, |e| e.at)
            && m.rounds.goes_on(&r.rounds, |e| e.at)
            && m.returned.goes_on(&r.returned, |e| e.at)
            && m.ran.goes_on(&work.ran, |e| e.at)
    }

    /// Reads the entries after those read: the starts first, then the tries, the rounds that began and those that
    /// ended, so that each round is placed with what the entries read so far say of it. False, with nothing read,
    /// where an entry is placed at or before the latest place read; false, part read, where a try names a round that
    /// came back, whose account a wait has read already.
    fn read_on(
        &mut self,
        number: WorkNumber,
        outline: &Outline,
        work: &Work,
        item: Option<&Item>,
    ) -> Result<bool, Refused> {
        let r = &work.records;
        let Rounds {
            agents,
            host,
            read,
            fresh,
            limit_changes,
        } = self;
        let fresh = fresh.get_mut();
        let collect_limit_changes = !limit_changes.anew;
        let started = &r.started[read.started.len..];
        let rounds = &r.rounds[read.rounds.len..];
        let returned = &r.returned[read.returned.len..];
        let ran = &work.ran[read.ran.len..];
        let places: Vec<Seq> = (started.iter().map(|e| e.at))
            .chain(rounds.iter().map(|e| e.at))
            .chain(returned.iter().map(|e| e.at))
            .chain(ran.iter().map(|e| e.at))
            .collect();
        if let Some(read_last) = read.latest
            && places.iter().any(|at| *at <= read_last)
        {
            return Ok(false);
        }
        #[cfg(test)]
        ENTRIES_READ.with(|read| read.set(read.get() + started.len() + rounds.len() + returned.len() + ran.len()));
        let first = read.started.len;
        for (k, s) in started.iter().enumerate() {
            let run = read.runs.entry(s.run).or_default();
            let Some(cell) = outline.cell(&s.cell) else {
                continue;
            };
            let start = (first + k, cell.agent);
            run.starts.push(start);
            let served = if cell.agent { &mut *agents } else { &mut *host };
            let took = usize::from(!cell.agent);
            // The rounds of the run read before its start, as they stand: none in records the engine wrote.
            for (i, began_at) in run.began.iter().enumerate() {
                let (account, tried) = last_try(&read.accounts, s.run, i + 1);
                let round = (number, s.run, start.0, i + 1);
                let ended = run.ended.get(i).map(|(at, _)| *at);
                if collect_limit_changes && cell.agent {
                    limit_changes.rounds.insert((start.0, i + 1));
                    if let Some(account) = &account {
                        limit_changes.returned.insert(account.clone());
                    }
                }
                let added = served.add(
                    work,
                    round,
                    (*began_at, account, tried, item),
                    ended,
                    cell.agent.then_some(&mut fresh.account_returns),
                )?;
                fresh.take(took, added);
            }
        }
        for t in ran {
            let account = t.on.account.clone();
            if let Some(run) = read.runs.get(&t.run) {
                let ended = t.round.checked_sub(1).and_then(|i| run.ended.get(i));
                if ended.is_some_and(|(_, came)| *came) {
                    return Ok(false);
                }
                for &(start, agent) in &run.starts {
                    let served = if agent { &mut *agents } else { &mut *host };
                    if let Some(taken) = served.open.get_mut(&(start, t.round)) {
                        taken.account.clone_from(&account);
                        taken.tried = time_of(work, t.run, t.at)?;
                        taken.pinned = pinned(item, account.as_deref(), taken.began);
                        if collect_limit_changes && agent {
                            limit_changes.rounds.insert((start, t.round));
                        }
                    }
                }
            }
            read.accounts.insert((t.run, t.round), (account, t.at));
        }
        for b in rounds {
            let run = read.runs.entry(b.run).or_default();
            run.began.push(b.at);
            let n = run.began.len();
            let (account, tried) = last_try(&read.accounts, b.run, n);
            for &(start, agent) in &run.starts {
                let served = if agent { &mut *agents } else { &mut *host };
                if collect_limit_changes && agent {
                    limit_changes.rounds.insert((start, n));
                    if let Some(account) = &account {
                        limit_changes.returned.insert(account.clone());
                    }
                }
                let added = served.add(
                    work,
                    (number, b.run, start, n),
                    (b.at, account.clone(), tried, item),
                    run.ended.get(n - 1).map(|(at, _)| *at),
                    agent.then_some(&mut fresh.account_returns),
                )?;
                fresh.take(usize::from(!agent), added);
            }
        }
        for e in returned {
            let run = read.runs.entry(e.run).or_default();
            let n = run.ended.len() + 1;
            run.ended
                .push((e.at, came_back(work.back.get(&(e.run, n)).map(|back| &**back))));
            if n > run.began.len() {
                continue;
            }
            for &(start, agent) in &run.starts {
                let served = if agent { &mut *agents } else { &mut *host };
                if collect_limit_changes && agent {
                    limit_changes.rounds.insert((start, n));
                    if let Some((Some(account), _)) = read.accounts.get(&(e.run, n)) {
                        limit_changes.returned.insert(account.clone());
                    }
                }
                if let Some(failed) = served.end(
                    work,
                    e.run,
                    (start, n),
                    e.at,
                    agent.then_some(&mut fresh.account_returns),
                )? {
                    fresh.failed[usize::from(!agent)].push(failed);
                }
            }
        }
        read.started = ListRead::of(&r.started, |e| e.at);
        read.rounds = ListRead::of(&r.rounds, |e| e.at);
        read.returned = ListRead::of(&r.returned, |e| e.at);
        read.ran = ListRead::of(&work.ran, |e| e.at);
        read.latest = read.latest.max(places.into_iter().max());
        Ok(true)
    }

    /// What came back of each round that failed, as the rounds keep it, by its run and its number in the run.
    #[cfg(test)]
    pub(crate) fn failed(&self) -> Vec<(RunId, usize, &Arc<Back>)> {
        (self.agents.open.values().chain(self.host.open.values()))
            .filter_map(|taken| Some((taken.run, taken.number, taken.ended.as_ref()?.2.as_ref()?)))
            .collect()
    }

    /// The rounds of the cells the service serves.
    fn served(&self, service: Service) -> &Served {
        match service {
            Service::Agents => &self.agents,
            Service::Host => &self.host,
        }
    }
}

/// Whether the work's item was pinned to this account, the one a round ran under, as the round began at this time: none
/// where the round ran under none, or the item is not given.
fn pinned(item: Option<&Item>, account: Option<&str>, began: Time) -> bool {
    account.is_some() && item.and_then(|item| item.pin_at(began)) == account
}

/// The account the latest try of this round of the run ran under, and the place of that try's entry; neither where it
/// recorded no try.
fn last_try(
    accounts: &BTreeMap<(RunId, usize), (Option<String>, Seq)>,
    run: RunId,
    round: usize,
) -> (Option<String>, Option<Seq>) {
    match accounts.get(&(run, round)) {
        Some((account, at)) => (account.clone(), Some(*at)),
        None => (None, None),
    }
}

/// The time of the entry at this place, of a round of the run: the records time every entry, and one that has no time
/// is not the records of a work, so no round is placed at the start of 1970 for it.
fn time_of(work: &Work, run: RunId, place: Seq) -> Result<Time, Refused> {
    work.time_of(place).ok_or(Refused::RunLacks {
        run,
        what: "the time of one of its rounds",
    })
}

impl Served {
    /// Reads the retained rounds, counting each entry visited during fork preparation.
    fn open_rounds(&self) -> impl Iterator<Item = (&(usize, usize), &Taken)> {
        self.open
            .iter()
            .inspect(|_| crate::fork_reads::record(|reads| reads.rounds += 1))
    }

    /// Places a round of the work, by its work's number, its run, the position of its run's start and its number in
    /// the run, that began at this place, under this account, the work's item being this one, and ended at the place
    /// `ended` says, where it ended, with what came back as the work holds it.
    fn add(
        &mut self,
        work: &Work,
        (number, run, start, n): (WorkNumber, RunId, usize, usize),
        (began_at, account, tried, item): (Seq, Option<String>, Option<Seq>, Option<&Item>),
        ended: Option<Seq>,
        recoveries: Option<&mut Vec<(String, Time, Time)>>,
    ) -> Result<(Time, Option<Shared>), Refused> {
        let began = time_of(work, run, began_at)?;
        let tried = match tried {
            Some(at) => time_of(work, run, at)?,
            None => began,
        };
        let i = self.began.partition_point(|time| *time <= began);
        self.began.insert(i, began);
        let ended = match ended {
            Some(at) => Some((time_of(work, run, at)?, at, work.back.get(&(run, n)).cloned())),
            None => None,
        };
        let failed = (ended.as_ref()).and_then(|(time, _, back)| {
            shared(back.as_deref()).map(|(failure, why)| Shared {
                time: *time,
                start,
                number: n,
                failure,
                why: why.clone(),
                account: account.clone(),
                tried,
            })
        });
        match ended {
            Some((time, _, back)) if came_back(back.as_deref()) => {
                self.came_back(account, began, began_at, time, recoveries);
            }
            ended => {
                self.open.insert(
                    (start, n),
                    Taken {
                        work: number,
                        run,
                        number: n,
                        pinned: pinned(item, account.as_deref(), began),
                        account,
                        began,
                        began_at,
                        tried,
                        ended,
                    },
                );
            }
        }
        Ok((began, failed))
    }

    /// Ends the round placed by the position of its run's start and its number in the run, at this place, with what
    /// came back as the work holds it: one that came back leaves the rounds that did not. Gives the round where it failed
    /// for a cause every work shares.
    fn end(
        &mut self,
        work: &Work,
        run: RunId,
        (start, n): (usize, usize),
        at: Seq,
        recoveries: Option<&mut Vec<(String, Time, Time)>>,
    ) -> Result<Option<Shared>, Refused> {
        let time = time_of(work, run, at)?;
        let back = work.back.get(&(run, n));
        if came_back(back.map(|back| &**back)) {
            if let Some(taken) = self.open.remove(&(start, n)) {
                self.came_back(taken.account, taken.began, taken.began_at, time, recoveries);
            }
        } else if let Some(taken) = self.open.get_mut(&(start, n)) {
            taken.ended = Some((time, at, back.cloned()));
            let failed = shared(back.map(|back| &**back)).map(|(failure, why)| Shared {
                time,
                start,
                number: n,
                failure,
                why: why.clone(),
                account: taken.account.clone(),
                tried: taken.tried,
            });
            return Ok(failed);
        }
        Ok(None)
    }

    /// Takes a round that came back, under this account, that began at this time and place.
    fn came_back(
        &mut self,
        account: Option<String>,
        began: Time,
        at: Seq,
        returned: Time,
        recoveries: Option<&mut Vec<(String, Time, Time)>>,
    ) {
        if let (Some(name), Some(recoveries)) = (&account, recoveries)
            && self
                .account_returns
                .entry(name.clone())
                .or_default()
                .insert(began, returned)
        {
            recoveries.push((name.clone(), began, returned));
        }
        let latest = self.came.entry(account).or_insert((began, at));
        latest.0 = latest.0.max(began);
        latest.1 = latest.1.max(at);
    }

    /// Of the rounds that came back, or that the service answered while they were under way, each account with when one
    /// began and the place of the entry of one's beginning: for those that came back, the latest of each under each
    /// account.
    fn back<'s>(
        &'s self,
        answered: &'s BTreeSet<(WorkNumber, RunId, usize)>,
    ) -> impl Iterator<Item = (Option<&'s str>, Time, Seq)> + 's {
        let came = self
            .came
            .iter()
            .inspect(|_| crate::fork_reads::record(|reads| reads.rounds += 1))
            .map(|(account, (began, at))| (account.as_deref(), *began, *at));
        let answered = self
            .open_rounds()
            .map(|(_, round)| round)
            .filter(move |r| answered.contains(&(r.work, r.run, r.number)))
            .map(|r| (r.account.as_deref(), r.began, r.began_at));
        came.chain(answered)
    }
}

/// The wait of the service every work shares, from the rounds of these works ([`Rounds`]), the rounds the service
/// answered while under way, each of a work and run by its number, the account in use, if one stands, and when the
/// latest check of the outside under each account found it well (`well`). What the outside says of the wait, its checks
/// and looks, and when the account in use was taken, is the driver's to add.
///
/// A usage limit stands no more where a check taken after the round that met it found the account it was met under
/// well, or the account in use: the account answered a short request, and every round goes on. The failure stays in
/// the wait's beginning (`began`) but is no cause of it.
pub fn outage<'a>(
    service: Service,
    works: impl Iterator<Item = &'a Rounds> + Clone,
    answered: &BTreeSet<(WorkNumber, RunId, usize)>,
    (in_use, owner_took): (Option<&str>, Option<Time>),
    well: &decide::Map<Option<String>, Time>,
    added: &dyn Fn(&str) -> Option<Time>,
) -> Option<Outage> {
    outage_in(
        service,
        works,
        answered,
        (in_use, owner_took),
        (well, added),
        None,
        false,
    )
}

/// [`outage`] of the works [`Waits::may_stand`] keeps and those of the rounds answered, the latest to come back of
/// every work read from what `waits` keeps.
pub(crate) fn outage_kept<'a>(
    service: Service,
    works: impl Iterator<Item = &'a Rounds> + Clone,
    waits: &'a Waits,
    answered: &BTreeSet<(WorkNumber, RunId, usize)>,
    (in_use, owner_took): (Option<&str>, Option<Time>),
    well: &decide::Map<Option<String>, Time>,
    added: &dyn Fn(&str) -> Option<Time>,
) -> Option<Outage> {
    let latest = waits.latest(service);
    outage_in(
        service,
        works,
        answered,
        (in_use, owner_took),
        (well, added),
        Some(latest),
        false,
    )
}

/// The wait the rounds of the items pinned to an account share, which is the account's: its usage limit, and every
/// cause outside every work that holds all the agents' rounds. A usage limit of another account holds none of them, and
/// the usage limit of the account holds the rounds of the items pinned to it, and those of no other: the engine moves
/// none of them to another account, and checks the outside under the account alone ([`outage`] gives the wait the
/// rounds of every item pinned to none share).
pub fn outage_under<'a>(
    works: impl Iterator<Item = &'a Rounds> + Clone,
    answered: &BTreeSet<(WorkNumber, RunId, usize)>,
    account: &str,
    well: &decide::Map<Option<String>, Time>,
    added: &dyn Fn(&str) -> Option<Time>,
) -> Option<Outage> {
    outage_in(
        Service::Agents,
        works,
        answered,
        (Some(account), None),
        (well, added),
        None,
        true,
    )
}

/// [`outage_under`] of the works [`outage_kept`] reads.
pub(crate) fn outage_under_kept<'a>(
    works: impl Iterator<Item = &'a Rounds> + Clone,
    waits: &'a Waits,
    answered: &BTreeSet<(WorkNumber, RunId, usize)>,
    account: &str,
    well: &decide::Map<Option<String>, Time>,
    added: &dyn Fn(&str) -> Option<Time>,
) -> Option<Outage> {
    let latest = waits.latest(Service::Agents);
    outage_in(
        Service::Agents,
        works,
        answered,
        (Some(account), None),
        (well, added),
        Some(latest),
        true,
    )
}

/// What is known of the accounts beside their rounds: when a check last found each well, and when each name was added.
type OfAccounts<'a> = (&'a decide::Map<Option<String>, Time>, &'a dyn Fn(&str) -> Option<Time>);

/// The wait [`outage`] and [`outage_under`] work out, `own` saying whether it is an account's own wait.
fn outage_in<'a>(
    service: Service,
    works: impl Iterator<Item = &'a Rounds> + Clone,
    answered: &BTreeSet<(WorkNumber, RunId, usize)>,
    (in_use, owner_took): (Option<&str>, Option<Time>),
    (well, added): OfAccounts,
    latest: Option<Vec<(Option<&'a str>, Time)>>,
    own: bool,
) -> Option<Outage> {
    #[cfg(test)]
    WORKED_OUT.with(|worked_out| worked_out.set(worked_out.get() + 1));
    // A usage limit of the account in use holds the rounds until a round under it comes back. One of another account
    // holds them only where the owner took the account in use after it was met, until that account is checked and one
    // round goes first, or any round that began after it comes back. One met after the take, or where the engine took
    // the account in use, which it does only after finding it well, holds none: its round runs again under the account
    // in use, and the others need not wait for it.
    let in_use_well = well.get(&in_use.map(str::to_string)).copied();
    let cleared = |m: &Met| {
        in_use_well.is_some_and(|at| at >= m.time) || well.get(&m.round.account).is_some_and(|at| *at >= m.time)
    };
    // A usage limit met by a try that began before the account of its name was added is the removed account's.
    let removed = |m: &Met| {
        m.failure == Failure::UsageLimit
            && (m.round.account.as_deref().and_then(added)).is_some_and(|at| m.round.tried < at)
    };
    // default: a caller that gives every work's rounds gives nothing of what came back beside them.
    let latest = latest.unwrap_or_default();
    let standing: Vec<Met> = (standing(service, works.clone(), latest, answered, &cleared).into_iter())
        .filter(|m| !removed(m))
        .filter(|m| {
            m.failure != Failure::UsageLimit
                || m.round.account.as_deref() == in_use
                || (!own && !m.later && owner_took.is_some_and(|at| m.time <= at))
        })
        // The usage limit of an account an item is pinned to, which is not the one in use, holds the rounds of the items
        // pinned to it alone.
        .filter(|m| {
            own || !(m.failure == Failure::UsageLimit && m.round.pinned && m.round.account.as_deref() != in_use)
        })
        .collect();
    // The latest of those not over, which says the cause; of two that ended at one time, the later in its work, and of
    // two works, the one numbered higher, as the driver takes works in their order. Where the latest is over, every
    // earlier one is. A failure a check found its account well after says no cause.
    let key = |m: &&Met| (m.time, m.round.work, m.at);
    let began = standing.iter().map(|m| m.time).min()?;
    let causes: Vec<&Met> = standing.iter().filter(|m| !m.cleared).collect();
    let latest = causes.iter().copied().max_by_key(key)?;
    let first = causes.iter().copied().min_by_key(key)?;
    // A round under way that began after the latest: as a round that came back ends the wait, one of another work that
    // began at the same time may have begun before it ended.
    let trying = (works.flat_map(|rounds| rounds.served(service).open_rounds().map(|(_, round)| round)))
        .filter(|r| r.ended.is_none())
        .find(|r| r.began > latest.time || (r.work == latest.round.work && r.began_at > latest.at))
        .map(|r| r.work);
    Some(Outage {
        service,
        failure: latest.failure,
        why: latest.why.clone(),
        work: latest.round.work,
        run: latest.round.run,
        round: latest.round.number,
        since: first.time,
        began,
        met: latest.time,
        resets: latest.resets,
        checked: None,
        reached: None,
        switched: None,
        first: first.round.work,
        trying,
        may_move: false,
        moved: service == Service::Agents
            && latest.failure == Failure::UsageLimit
            && latest.round.account.as_deref() != in_use,
        account: latest.round.account.clone(),
        own,
    })
}

/// A stretch inferred from failures and later starts, shared by a service or confined to a named account.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OutsideSpan {
    pub service: Service,
    /// The account whose usage limit holds, where recorded. An unnamed usage limit has unknown scope.
    pub account: Option<String>,
    pub from: Time,
    pub until: Option<Time>,
    /// Each round that failed so in the stretch: when it ended, the kind of its failure and what it said, in the order of
    /// their times. A failure that ends before the stretch does joins it.
    pub failures: Vec<OutsideFailure>,
}

/// A round that failed in a stretch: when it ended, the kind of its failure, what it said, and when the try that met it
/// began ([`Outside`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OutsideFailure {
    pub time: Time,
    pub failure: Failure,
    pub why: String,
    pub tried: Time,
}

impl OutsideSpan {
    /// Whether the stretch holds this time.
    pub fn holds(&self, at: Time) -> bool {
        self.from <= at && self.until.is_none_or(|until| at < until)
    }

    /// What held the rounds at this time: the kind of the latest failure that ended by it, and what it said, found by
    /// halving the failures, which are in the order of their times. None where the stretch does not hold the time.
    pub fn cause_at(&self, at: Time) -> Option<(Failure, &str)> {
        self.failure_at(at, |_| true)
            .map(|failed| (failed.failure, failed.why.as_str()))
    }

    /// The latest failure that ended by this time and that `counts` takes, where the stretch holds the time.
    pub(crate) fn failure_at(&self, at: Time, counts: impl Fn(&OutsideFailure) -> bool) -> Option<&OutsideFailure> {
        if !self.holds(at) {
            return None;
        }
        let ended = self.failures.partition_point(|failed| failed.time <= at);
        self.failures[..ended].iter().rev().find(|failed| counts(failed))
    }
}

/// Each stretch in which a failure held the rounds of a service or an account,
/// kept as the works' rounds take in rounds that begin and rounds that fail ([`Outside::take`]): the stretches
/// [`outside_spans`] works out of every work's rounds at once, which a reading of them then reads none of. Each round's
/// begin and each round that failed for a cause every work shares is kept once, in the order of their times; where one
/// comes in, the stretches are worked out again from the first one it can reach, which is most often the last.
#[derive(Clone, Debug, Default)]
pub struct Outside {
    agents: Kept,
    host: Kept,
    accounts: BTreeMap<String, Kept>,
    /// The shared stretches by service, then those of each named account by name.
    spans: Vec<OutsideSpan>,
}

/// What is kept of a failure: its kind, why it failed, and when its latest try began.
type KeptFailure = (Failure, String, Time);

/// What [`Outside`] keeps for one service or account: its evidence that a wait ended, its failures in time and
/// record order, and the stretches worked out of them.
#[derive(Clone, Debug, Default)]
struct Kept {
    /// When each round began, with the work it is of, so that what one work gave can be taken back.
    begins: BTreeSet<(Time, WorkNumber)>,
    recoveries: Recoveries,
    /// What each work gave of `recoveries`.
    returned: BTreeMap<WorkNumber, Recoveries>,
    failed: BTreeMap<(Time, WorkNumber, usize, usize), KeptFailure>,
    spans: Vec<OutsideSpan>,
}

#[cfg(test)]
thread_local! {
    /// How many begins, failures and stretches keeping the outside stretches looked at on this thread ([`Outside`]):
    /// what a test of what one more round costs counts.
    pub(crate) static KEPT_READ: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// Counts what keeping the outside stretches looked at ([`KEPT_READ`]).
#[cfg(test)]
fn count_kept(n: usize) {
    KEPT_READ.with(|read| read.set(read.get() + n));
}

/// Counts nothing outside the tests.
#[cfg(not(test))]
fn count_kept(_: usize) {}

impl Outside {
    /// Takes in what the work of this number's rounds took in since it was last taken, working out again the stretches
    /// it can reach, and the earliest time they then differ into `held_changed`. Where the rounds were read anew since,
    /// what was taken of the work before is taken back first, and no other work's rounds are read.
    pub fn take(&mut self, number: WorkNumber, rounds: &Rounds, held_changed: &mut HeldChanged) {
        let fresh = rounds.take_fresh();
        if fresh.anew {
            self.take_back(number);
            self.add_whole(number, rounds);
            self.work_out_whole(held_changed);
            return;
        }
        let mut changed = false;
        let mut account_changes = BTreeMap::<String, Time>::new();
        let mut account_changed = |name: &str, at: Time| {
            let first = account_changes.entry(name.to_string()).or_insert(at);
            *first = (*first).min(at);
        };
        for (account, began, returned) in fresh.account_returns {
            let kept = self.accounts.entry(account.clone()).or_default();
            if kept.add_return(number, began, returned) && !kept.failed.is_empty() {
                account_changed(&account, began);
            }
        }
        for service in [Service::Agents, Service::Host] {
            let place = place_of(service);
            let mut from: Option<Time> = None;
            for began in &fresh.begins[place] {
                self.kept_mut(service).begins.insert((*began, number));
                // default: the first begin taken is where the change begins.
                from = Some(from.map_or(*began, |from| from.min(*began)));
            }
            for failed in &fresh.failed[place] {
                let key = (failed.time, number, failed.start, failed.number);
                let account = limit_account(service, failed.failure, failed.account.as_deref());
                self.failed_in(service, failed.failure, account)
                    .failed
                    .insert(key, (failed.failure, failed.why.clone(), failed.tried));
                if let Some(account) = account {
                    account_changed(account, failed.time);
                    continue;
                }
                // default: the first failure taken where no begin was is where the change begins.
                from = Some(from.map_or(failed.time, |from| from.min(failed.time)));
            }
            count_kept(fresh.begins[place].len() + fresh.failed[place].len());
            if let Some(from) = from {
                let differs = self.kept_mut(service).work_out(service, None, Some(from));
                held_changed.every_at(differs);
                changed |= differs.is_some();
            }
        }
        for (account, from) in account_changes {
            let differs = self
                .accounts
                .get_mut(&account)
                .and_then(|kept| kept.work_out(Service::Agents, Some(&account), Some(from)));
            held_changed.every_at(differs);
            changed |= differs.is_some();
        }
        if changed {
            self.join();
        }
    }

    /// Takes back all that was taken of the work of this number, which is no longer held.
    pub fn drop_work(&mut self, number: WorkNumber, held_changed: &mut HeldChanged) {
        self.take_back(number);
        self.work_out_whole(held_changed);
    }

    fn take_back(&mut self, number: WorkNumber) {
        for kept in [&mut self.agents, &mut self.host]
            .into_iter()
            .chain(self.accounts.values_mut())
        {
            kept.begins.retain(|(_, work)| *work != number);
            kept.failed.retain(|(_, work, ..), _| *work != number);
            if kept.returned.remove(&number).is_some() {
                kept.recoveries = Recoveries::default();
                for (&began, &returned) in kept.returned.values().flat_map(|returned| &returned.0) {
                    kept.recoveries.insert(began, returned);
                }
            }
        }
    }

    /// Adds all that the rounds of the work of this number give, none of which is held.
    fn add_whole(&mut self, number: WorkNumber, rounds: &Rounds) {
        for service in [Service::Agents, Service::Host] {
            let served = rounds.served(service);
            let begins = served.began.iter().map(|began| (*began, number));
            self.kept_mut(service).begins.extend(begins);
            for (account, recoveries) in &served.account_returns {
                let kept = self.accounts.entry(account.clone()).or_default();
                for (&began, &returned) in &recoveries.0 {
                    kept.add_return(number, began, returned);
                }
            }
            for ((start, round), taken) in served.open_rounds() {
                if let Some((time, _, back)) = taken.end()
                    && let Some((failure, why)) = shared(back)
                {
                    self.failed_in(service, failure, taken.account.as_deref())
                        .failed
                        .insert((time, number, *start, *round), (failure, why.clone(), taken.tried));
                }
            }
        }
    }

    /// Works every stretch out again, and the earliest time they then differ into `held_changed`.
    fn work_out_whole(&mut self, held_changed: &mut HeldChanged) {
        for service in [Service::Agents, Service::Host] {
            held_changed.every_at(self.kept_mut(service).work_out(service, None, None));
        }
        for (account, kept) in &mut self.accounts {
            held_changed.every_at(kept.work_out(Service::Agents, Some(account), None));
        }
        self.join();
    }

    /// Shared stretches by service, then usage limits by account name, each group in order of start.
    pub fn spans(&self) -> &[OutsideSpan] {
        &self.spans
    }

    fn kept_mut(&mut self, service: Service) -> &mut Kept {
        match service {
            Service::Agents => &mut self.agents,
            Service::Host => &mut self.host,
        }
    }

    fn failed_in(&mut self, service: Service, failure: Failure, account: Option<&str>) -> &mut Kept {
        match limit_account(service, failure, account) {
            Some(account) => self.accounts.entry(account.to_string()).or_default(),
            None => self.kept_mut(service),
        }
    }

    /// Puts the shared stretches and the accounts' in one list again.
    fn join(&mut self) {
        self.spans = self
            .agents
            .spans
            .iter()
            .chain(&self.host.spans)
            .chain(self.accounts.values().flat_map(|kept| &kept.spans))
            .cloned()
            .collect();
    }
}

fn limit_account(service: Service, failure: Failure, account: Option<&str>) -> Option<&str> {
    (service == Service::Agents && failure == Failure::UsageLimit)
        .then_some(account)
        .flatten()
}

impl Kept {
    /// Takes in a round of the work that came back, and gives whether it changes when a wait ended.
    fn add_return(&mut self, number: WorkNumber, began: Time, returned: Time) -> bool {
        self.returned.entry(number).or_default().insert(began, returned);
        self.recoveries.insert(began, returned)
    }

    /// Works the stretches out again from the first one a change at `from` can reach, all of them where none is given:
    /// those that ended before it stay, as no round that began or failed at or after it changes them. Gives the earliest
    /// time the stretches worked out again differ from those they replace, none where they are the same
    /// ([`held_all::outside_differ`]). Each stretch is made as [`Failed::spans`] makes it.
    fn work_out(&mut self, service: Service, account: Option<&str>, from: Option<Time>) -> Option<Time> {
        let k = match from {
            Some(from) => (self.spans).partition_point(|span| span.until.is_some_and(|until| until < from)),
            None => 0,
        };
        count_kept(1);
        // The failures read again: from the first stretch reached, or from the change where it reaches none.
        let start = match (self.spans.get(k), from) {
            (Some(span), Some(from)) => span.from.min(from),
            (Some(span), None) => span.from,
            (None, Some(from)) => from,
            (None, None) => Time(0),
        };
        let was = self.spans.split_off(k);
        let failures = (self.failed).range((Bound::Included((start, WorkNumber(0), 0, 0)), Bound::Unbounded));
        for ((time, ..), (failure, why, tried)) in failures {
            let failed = OutsideFailure {
                time: *time,
                failure: *failure,
                why: why.clone(),
                tried: *tried,
            };
            count_kept(1);
            let until = match account {
                Some(_) => self.recoveries.after(*time),
                None => (self.begins)
                    .range((Bound::Excluded((*time, WorkNumber(u64::MAX))), Bound::Unbounded))
                    .next()
                    .map(|(began, _)| *began),
            };
            match self.spans.last_mut() {
                Some(last) if last.until.is_none_or(|over| *time <= over) => {
                    last.until = match (last.until, until) {
                        (Some(over), Some(until)) => Some(over.max(until)),
                        _ => None,
                    };
                    last.failures.push(failed);
                }
                _ => self.spans.push(OutsideSpan {
                    service,
                    account: account.map(str::to_string),
                    from: *time,
                    until,
                    failures: vec![failed],
                }),
            }
        }
        count_kept(was.len());
        held_all::outside_differ(&was, &self.spans[k..])
    }
}

/// Each stretch in which a cause every work shares held the rounds of a service, of the agents' and of the acts', from
/// the rounds of these works ([`Rounds`]), those that are over and the one of each service that stands now.
///
/// Shared waits end at the next recorded round of the service. A named usage limit ends when a round sent after the
/// failure comes back under that account. It reads only the records of rounds, which are kept whole and only added to
/// (principle `state-from-records`): what the engine's memory holds of the wait that stands now, the checks it took and
/// the rounds the service answered under way, is what decides which rounds begin ([`outage`]), and a restart loses it,
/// so it is no part of what a bar says a work waited for.
pub fn outside_spans<'a>(works: impl Iterator<Item = &'a Rounds> + Clone) -> Vec<OutsideSpan> {
    let mut spans = Vec::new();
    for service in [Service::Agents, Service::Host] {
        spans.extend(Failed::of(works.clone(), service, None).spans(service, None));
    }
    let accounts: BTreeSet<&str> = works
        .clone()
        .flat_map(|rounds| rounds.agents.open_rounds().map(|(_, round)| round))
        .filter_map(|round| round.account.as_deref())
        .collect();
    for account in accounts {
        spans.extend(Failed::of(works.clone(), Service::Agents, Some(account)).spans(Service::Agents, Some(account)));
    }
    spans
}

/// The rounds that can end a wait, ordered by the time they end it, and the failures that start waits.
struct Failed<'a> {
    ends_wait: Vec<(Time, Time)>,
    failed: Vec<(Time, &'a String, Failure, Time)>,
}

impl<'a> Failed<'a> {
    fn of(works: impl Iterator<Item = &'a Rounds> + Clone, service: Service, account: Option<&str>) -> Failed<'a> {
        let served = works.map(move |rounds| rounds.served(service));
        let mut ends_wait: Vec<(Time, Time)> = match account {
            None => served
                .clone()
                .flat_map(|served| served.began.iter().map(|&at| (at, at)))
                .collect(),
            Some(account) => served
                .clone()
                .filter_map(|served| served.account_returns.get(account))
                .flat_map(|recoveries| recoveries.0.iter().map(|(&began, &returned)| (began, returned)))
                .collect(),
        };
        ends_wait.sort_unstable_by_key(|&(_, until)| until);
        let mut failed: Vec<(Time, &String, Failure, Time)> = (served
            .flat_map(|served| served.open_rounds().map(|(_, round)| round)))
        .filter_map(|r| match r.end() {
            Some((time, _, Some(Back::Failed { why, failure, .. })))
                if failure.shared() && limit_account(service, *failure, r.account.as_deref()) == account =>
            {
                Some((time, why, *failure, r.tried))
            }
            _ => None,
        })
        .collect();
        failed.sort_by_key(|(time, ..)| *time);
        Failed { ends_wait, failed }
    }

    /// Each stretch the failed rounds held the service's rounds, the one that stands now included.
    fn spans(&self, service: Service, account: Option<&str>) -> Vec<OutsideSpan> {
        let mut spans: Vec<OutsideSpan> = Vec::new();
        for (time, why, failure, tried) in &self.failed {
            let failed = OutsideFailure {
                time: *time,
                failure: *failure,
                why: (*why).clone(),
                tried: *tried,
            };
            let until = self
                .ends_wait
                .iter()
                .find_map(|&(began, ends)| (began > *time).then_some(ends));
            match spans.last_mut() {
                Some(last) if last.until.is_none_or(|over| *time <= over) => {
                    last.until = match (last.until, until) {
                        (Some(over), Some(until)) => Some(over.max(until)),
                        _ => None,
                    };
                    last.failures.push(failed);
                }
                _ => spans.push(OutsideSpan {
                    service,
                    account: account.map(str::to_string),
                    from: *time,
                    until,
                    failures: vec![failed],
                }),
            }
        }
        spans
    }
}

/// Each round of these works that failed for a cause every work shares and is not over, with when and where in its work
/// it ended. A failure is over where a round that began after it came back, or the service answered it: one that began
/// later, or later in the same work, a round of another work that began at the same time having perhaps begun before it
/// ended; a usage limit only where that round ran under the same account. So it is over where the latest such round of
/// any work, of the account where it is a usage limit, began later, or the latest of its own work began later in it.
/// A usage limit is also marked cleared where `cleared` says so of it: a failure that stands but that a check of the
/// outside found its account well after.
fn standing<'r>(
    service: Service,
    works: impl Iterator<Item = &'r Rounds> + Clone,
    latest: Vec<(Option<&'r str>, Time)>,
    answered: &BTreeSet<(WorkNumber, RunId, usize)>,
    cleared: &dyn Fn(&Met<'r>) -> bool,
) -> Vec<Met<'r>> {
    let served = works.map(move |rounds| rounds.served(service));
    // `latest` is when the latest round that came back, or that the service answered while under way, began under each
    // account, of any work: what the caller gives of it, and what these works say.
    let mut latest: Vec<(Option<&str>, Time)> = latest.into_iter().collect();
    for (account, began, _) in (served.clone()).flat_map(|served| served.back(answered)) {
        match (latest.iter_mut()).find(|(of, _)| *of == account) {
            Some((_, time)) => *time = (*time).max(began),
            None => latest.push((account, began)),
        }
    }
    // Whether a round of any account, of any work, that came back or was answered began after the failure: later, or
    // later in the failure's own work.
    let after = |m: &Met| {
        (latest.iter()).any(|(_, began)| *began > m.time) || (m.served.back(answered)).any(|(_, _, at)| at > m.at)
    };
    let over = |m: &Met| {
        let same = |account: Option<&str>| m.failure != Failure::UsageLimit || account == m.round.account.as_deref();
        (latest.iter()).any(|(account, began)| same(*account) && *began > m.time)
            || (m.served.back(answered)).any(|(account, _, at)| same(account) && at > m.at)
    };
    (served.flat_map(|served| served.open_rounds().map(move |(_, round)| (served, round))))
        .filter_map(|(served, round)| match round.end() {
            Some((
                time,
                at,
                Some(Back::Failed {
                    why, failure, resets, ..
                }),
            )) if failure.shared() => Some(Met {
                served,
                round,
                time,
                at,
                why,
                failure: *failure,
                resets: *resets,
                later: false,
                cleared: false,
            }),
            _ => None,
        })
        .filter(|m| !over(m))
        .map(|m| Met {
            later: after(&m),
            cleared: m.failure == Failure::UsageLimit && cleared(&m),
            ..m
        })
        .collect()
}

/// A round that failed for a cause every work shares, as the outage reads it.
struct Met<'a> {
    /// The rounds of its work of the service it failed with.
    served: &'a Served,
    round: &'a Taken,
    /// When it ended, and the place of the entry of its end in its work.
    time: Time,
    at: Seq,
    why: &'a String,
    failure: Failure,
    resets: Option<Time>,
    /// Whether a round of any account, of any work, that came back or was answered began after it: what ends the usage
    /// limit of an account that is not in use.
    later: bool,
    /// Whether it is a usage limit that a check of the outside found its account well after: it stands in the records
    /// but holds no round.
    cleared: bool,
}

#[cfg(test)]
mod tests {
    use store::{AccountAct, AccountRecord, AccountTaker};

    use super::*;

    const HOUR: u64 = 3_600_000;

    /// The wait at a usage limit, begun at 1,000 and met at 2,000, whose reset the round said.
    fn at_limit(resets: Option<Time>) -> Outage {
        Outage {
            service: Service::Agents,
            failure: Failure::UsageLimit,
            why: "You've hit your limit".to_string(),
            work: WorkNumber(1),
            run: RunId(1),
            round: 1,
            since: Time(1_000),
            began: Time(1_000),
            met: Time(2_000),
            resets,
            checked: None,
            reached: None,
            switched: None,
            first: WorkNumber(1),
            trying: None,
            may_move: false,
            moved: false,
            account: Some("home".to_string()),
            own: false,
        }
    }

    /// The accounts added in this order, the first taken.
    fn accounts(names: &[&str]) -> Accounts {
        let mut records: Vec<AccountRecord> = (names.iter())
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
            .collect();
        records.push(AccountRecord {
            name: names[0].to_string(),
            what: AccountAct::Taken,
            kind: None,
            program: None,
            at: Time(1),
            taker: AccountTaker::Owner,
            left_resets: None,
            left_ceiling: None,
        });
        Accounts::new(records, &["claude"])
    }

    /// A check under an account, taken at this time as the `taken`th of the wait.
    fn checked(found: Found, at: u64, taken: u32) -> (Time, Checked) {
        (
            Time(1_000),
            Checked {
                taken,
                account: None,
                at: Time(at),
                found,
            },
        )
    }

    fn found_down(failure: Failure, resets: Option<Time>) -> Found {
        Found::Down {
            failure,
            why: "found".to_string(),
            resets,
        }
    }

    // Microseconds, nothing run: where each account stands as to being moved to, from the checks of the wait and the
    // limits the records say.
    #[test]
    fn each_account_but_the_one_in_use_stands_as_its_check_or_its_standing_limit_says() {
        let names = [
            "use", "open", "well", "waits", "no-reset", "offline", "refused", "limit", "over", "old",
        ];
        let accounts = accounts(&names);
        let now = Time(5_000);
        let mut checks = BTreeMap::new();
        checks.insert(Some("well".to_string()), checked(Found::Well, 3_000, 1));
        let reset = Time(3_000 + HOUR);
        checks.insert(
            Some("waits".to_string()),
            checked(found_down(Failure::UsageLimit, Some(reset)), 3_000, 1),
        );
        checks.insert(
            Some("no-reset".to_string()),
            checked(found_down(Failure::UsageLimit, None), 3_000, 1),
        );
        checks.insert(
            Some("offline".to_string()),
            checked(found_down(Failure::Offline, None), 3_000, 3),
        );
        checks.insert(
            Some("refused".to_string()),
            checked(found_down(Failure::CannotRun, None), 3_000, 1),
        );
        // A check of an earlier wait is of no account's standing in this one.
        checks.insert(
            Some("old".to_string()),
            (
                Time(500),
                Checked {
                    taken: 1,
                    account: None,
                    at: Time(900),
                    found: Found::Well,
                },
            ),
        );
        let limit_reset = |name: &str| match name {
            "limit" => Some(Time(now.0 + HOUR)),
            "over" => Some(Time(now.0 - 1)),
            "open" | "old" => None,
            _ => panic!("the wait already has a check for {name}"),
        };
        let stands = candidates(&at_limit(None), &accounts, limit_reset, &checks, now);
        assert_eq!(
            stands,
            vec![
                ("open".to_string(), Candidate::Open),
                ("well".to_string(), Candidate::Well),
                ("waits".to_string(), Candidate::Waiting { at: reset }),
                (
                    "no-reset".to_string(),
                    Candidate::Spaced {
                        at: Time(3_000 + spacing(1))
                    }
                ),
                (
                    "offline".to_string(),
                    Candidate::Spaced {
                        at: Time(3_000 + spacing(3))
                    }
                ),
                ("refused".to_string(), Candidate::Passed),
                ("limit".to_string(), Candidate::Waiting { at: Time(now.0 + HOUR) }),
                ("over".to_string(), Candidate::Open),
                ("old".to_string(), Candidate::Open),
            ]
        );
    }

    // The accounts added for a program the engine cannot run (the settings give it no table) are neither checked nor
    // taken at a usage limit, whatever their checks of the wait say. Fails where an account of a program the engine
    // cannot run is asked for or taken.
    #[test]
    fn an_account_of_a_program_the_engine_cannot_run_is_neither_checked_nor_taken_at_a_usage_limit() {
        let mut records = accounts(&["use", "a", "b"]).every_record().to_vec();
        records[1].program = Some("codex".to_string());
        let accounts = Accounts::new(records, &["claude"]);
        let outage = at_limit(Some(Time(9_000)));
        let now = Time(5_000);
        let mut checks = BTreeMap::new();
        assert_eq!(
            move_on(&outage, &accounts, |_| None, &checks, |_| None, now),
            Move::Check {
                name: "b".to_string(),
                at: Time(2_000)
            },
            "`a` is of a program the engine cannot run: the account to check is `b`"
        );
        checks.insert(Some("a".to_string()), checked(Found::Well, 3_000, 1));
        checks.insert(
            Some("b".to_string()),
            checked(found_down(Failure::Offline, None), 3_000, 1),
        );
        assert!(
            !matches!(
                move_on(&outage, &accounts, |_| None, &checks, |_| None, now),
                Move::Take { .. }
            ),
            "an account found well that is of a program the engine cannot run is not taken"
        );
    }

    // The accounts added for another program that the engine can run are checked and taken at a usage limit as any
    // other, the one whose usage resets first being taken. Fails where the engine moves among the accounts of the
    // program of the account in use alone.
    #[test]
    fn an_account_of_another_program_the_engine_can_run_is_checked_and_taken_at_a_usage_limit() {
        let mut records = accounts(&["use", "a", "b"]).every_record().to_vec();
        records[1].program = Some("codex".to_string());
        let accounts = Accounts::new(records, &["claude", "codex"]);
        let outage = at_limit(Some(Time(9_000)));
        let now = Time(5_000);
        let mut checks = BTreeMap::new();
        assert_eq!(
            move_on(&outage, &accounts, |_| None, &checks, |_| None, now),
            Move::Check {
                name: "a".to_string(),
                at: Time(2_000)
            },
            "`a` is of the other program, which the engine can run: it is the first account to check"
        );
        checks.insert(Some("a".to_string()), checked(Found::Well, 3_000, 1));
        checks.insert(Some("b".to_string()), checked(Found::Well, 3_000, 1));
        let resets = |name: &str| (name == "a").then_some(Time(7_000)).or(Some(Time(8_000)));
        assert_eq!(
            move_on(&outage, &accounts, |_| None, &checks, resets, now),
            Move::Take {
                name: "a".to_string(),
                left_resets: Some(Time(9_000))
            },
            "the account of the other program whose usage resets first is taken"
        );
    }

    // Microseconds, nothing run: the first account found well in the order added is taken, with the reset the wait says;
    // else the check that is due first is asked for, an account never checked being due when the wait was met.
    #[test]
    fn the_first_account_found_well_is_taken_else_the_check_due_first_is_asked_for() {
        let accounts = accounts(&["use", "a", "b", "c"]);
        let outage = at_limit(Some(Time(9_000)));
        let now = Time(5_000);
        let mut checks = BTreeMap::new();
        assert_eq!(
            move_on(&outage, &accounts, |_| None, &checks, |_| None, now),
            Move::Check {
                name: "a".to_string(),
                at: Time(2_000)
            },
            "never checked: due when the wait was met, the first in the order added first"
        );
        checks.insert(
            Some("a".to_string()),
            checked(found_down(Failure::Offline, None), 3_000, 1),
        );
        checks.insert(Some("b".to_string()), checked(Found::Well, 3_000, 1));
        checks.insert(Some("c".to_string()), checked(Found::Well, 3_001, 1));
        assert_eq!(
            move_on(&outage, &accounts, |_| None, &checks, |_| None, now),
            Move::Take {
                name: "b".to_string(),
                left_resets: Some(Time(9_000))
            }
        );
        checks.insert(
            Some("b".to_string()),
            checked(found_down(Failure::UsageLimit, Some(Time(7_000))), 3_000, 2),
        );
        checks.insert(
            Some("c".to_string()),
            checked(found_down(Failure::CannotRun, None), 3_001, 1),
        );
        assert_eq!(
            move_on(&outage, &accounts, |_| None, &checks, |_| None, now),
            Move::Check {
                name: "b".to_string(),
                at: Time(7_000)
            },
            "the earlier of b's reset and a's spacing"
        );
        checks.insert(
            Some("b".to_string()),
            checked(found_down(Failure::CannotRun, None), 3_000, 3),
        );
        assert_eq!(
            move_on(&outage, &accounts, |_| None, &checks, |_| None, now),
            Move::Check {
                name: "a".to_string(),
                at: Time(3_000 + spacing(1))
            }
        );
        assert!(may_move(&outage, &accounts, |_| None, &checks, now));
        checks.insert(
            Some("a".to_string()),
            checked(found_down(Failure::CannotRun, None), 3_000, 2),
        );
        assert_eq!(
            move_on(&outage, &accounts, |_| None, &checks, |_| None, now),
            Move::Stay,
            "none is left"
        );
        assert!(!may_move(&outage, &accounts, |_| None, &checks, now));
    }

    // Microseconds, nothing run: no account is taken while another was never checked in the wait, which is checked
    // first; then, of those found well, the one whose usage resets earliest, one whose reset is not known after those
    // known, ties in the order added; an account at its limit, refused or met at a cause that is not its own holds none.
    // Fails where the first found well is taken whatever the others are, or an account of no known reset is taken before
    // one whose reset is known.
    #[test]
    fn of_the_accounts_found_well_the_one_whose_usage_resets_first_is_taken_once_each_was_checked() {
        let accounts = accounts(&["use", "a", "b", "c"]);
        let outage = at_limit(Some(Time(9_000)));
        let now = Time(5_000);
        let resets: BTreeMap<&str, u64> = BTreeMap::from([("a", 8_000), ("b", 6_000), ("c", 7_000)]);
        let reset_of = |name: &str| resets.get(name).map(|at| Time(*at));
        let take = |name: &str| Move::Take {
            name: name.to_string(),
            left_resets: Some(Time(9_000)),
        };
        let mut checks = BTreeMap::new();
        // Found well while another was never checked: that one is checked first, nothing is taken.
        checks.insert(Some("a".to_string()), checked(Found::Well, 3_000, 1));
        assert_eq!(
            move_on(&outage, &accounts, |_| None, &checks, reset_of, now),
            Move::Check {
                name: "b".to_string(),
                at: Time(2_000)
            }
        );
        checks.insert(Some("b".to_string()), checked(Found::Well, 3_000, 1));
        checks.insert(Some("c".to_string()), checked(Found::Well, 3_000, 1));
        assert_eq!(
            move_on(&outage, &accounts, |_| None, &checks, reset_of, now),
            take("b"),
            "of three found well, the one whose usage resets first, not the first added"
        );
        // An account whose reset is not known goes after those known; with none known, the order added.
        let some = |name: &str| (name == "c").then_some(Time(7_000));
        assert_eq!(move_on(&outage, &accounts, |_| None, &checks, some, now), take("c"));
        assert_eq!(move_on(&outage, &accounts, |_| None, &checks, |_| None, now), take("a"));
        // The same reset: the order added.
        assert_eq!(
            move_on(&outage, &accounts, |_| None, &checks, |_| Some(Time(6_500)), now),
            take("a")
        );
        // Those at their limit, refused or met at a cause that is not their own hold no account found well.
        checks.insert(
            Some("b".to_string()),
            checked(found_down(Failure::UsageLimit, Some(Time(3_000 + HOUR))), 3_000, 1),
        );
        checks.insert(
            Some("c".to_string()),
            checked(found_down(Failure::CannotRun, None), 3_000, 1),
        );
        assert_eq!(move_on(&outage, &accounts, |_| None, &checks, reset_of, now), take("a"));
        checks.insert(
            Some("c".to_string()),
            checked(found_down(Failure::Offline, None), 3_000, 1),
        );
        assert_eq!(move_on(&outage, &accounts, |_| None, &checks, reset_of, now), take("a"));
    }

    // Microseconds, nothing run: nothing moves where the wait is not at the in-use account's usage limit and holding.
    #[test]
    fn nothing_moves_unless_the_wait_is_the_agents_at_the_usage_limit_of_an_account_in_use_and_holds() {
        let accounts = accounts(&["use", "a"]);
        let (checks, now) = (BTreeMap::new(), Time(5_000));
        let moves = |outage: &Outage, accounts: &Accounts| move_on(outage, accounts, |_| None, &checks, |_| None, now);
        assert_ne!(moves(&at_limit(None), &accounts), Move::Stay);
        let offline = Outage {
            failure: Failure::Offline,
            ..at_limit(None)
        };
        assert_eq!(moves(&offline, &accounts), Move::Stay);
        let host = Outage {
            service: Service::Host,
            ..at_limit(None)
        };
        assert_eq!(moves(&host, &accounts), Move::Stay);
        // A check that found the outside well ends the hold.
        let well = Outage {
            checked: Some(Checked {
                taken: 1,
                account: None,
                at: Time(3_000),
                found: Found::Well,
            }),
            ..at_limit(None)
        };
        assert!(!well.holds());
        assert_eq!(moves(&well, &accounts), Move::Stay);
        // A check that found it at another cause says the cause is not the limit.
        let found_offline = Outage {
            checked: Some(Checked {
                taken: 1,
                account: None,
                at: Time(3_000),
                found: found_down(Failure::Offline, None),
            }),
            ..at_limit(None)
        };
        assert_eq!(moves(&found_offline, &accounts), Move::Stay);
        assert_eq!(
            moves(&at_limit(None), &Accounts::new(Vec::new(), &["claude"])),
            Move::Stay,
            "none in use"
        );
        // Nothing asks for a recorded reset where there is no move or every candidate has a check of this wait.
        let never = |_: &str| -> Option<Time> { panic!("the standing limits are not asked for") };
        for stay in [&offline, &host, &well, &found_offline] {
            assert_eq!(move_on(stay, &accounts, never, &checks, |_| None, now), Move::Stay);
            assert!(!may_move(stay, &accounts, never, &checks, now));
        }
        let spoken = BTreeMap::from([(Some("a".to_string()), checked(Found::Well, 3_000, 1))]);
        assert!(matches!(
            move_on(&at_limit(None), &accounts, never, &spoken, |_| None, now),
            Move::Take { name, .. } if name == "a"
        ));
    }

    // Microseconds, nothing run: where the limit that holds the rounds is the account left's, the account in use is checked
    // when it was taken, not at the left account's reset, and the engine moves on from it only once a check has spoken
    // of it.
    #[test]
    fn at_another_accounts_limit_the_account_in_use_is_checked_at_once_and_moved_on_from_only_once_checked() {
        let accounts = accounts(&["use", "a"]);
        let now = Time(5_000);
        let reset = Time(9_000);
        let moved = Outage {
            moved: true,
            switched: Some(Time(3_000)),
            ..at_limit(Some(reset))
        };
        assert!(moved.holds() && moved.unchecked());
        assert_eq!(moved.until(), Until::Checked { at: Time(3_000) }, "not at the reset");
        assert_eq!(moved.reset(), None, "the reset is the account left's");
        // Taken before the round that met the limit ended, it is checked when the round ended.
        let before = Outage {
            switched: None,
            ..moved.clone()
        };
        assert_eq!(before.until(), Until::Checked { at: before.met });
        let never = |_: &str| -> Option<Time> { panic!("the standing limits are not asked for") };
        assert_eq!(
            move_on(&moved, &accounts, never, &BTreeMap::new(), |_| None, now),
            Move::Stay
        );
        assert!(!may_move(&moved, &accounts, never, &BTreeMap::new(), now));
        // Once a check found the account in use at its own limit, it is read as any wait at the limit of the account in
        // use, and the engine moves on: the next account is checked.
        let at_its_own = Outage {
            checked: Some(Checked {
                taken: 1,
                account: None,
                at: Time(3_500),
                found: found_down(Failure::UsageLimit, Some(Time(9_500))),
            }),
            ..moved.clone()
        };
        assert!(!at_its_own.unchecked());
        assert_eq!(at_its_own.reset(), Some(Time(9_500)));
        assert_eq!(
            move_on(&at_its_own, &accounts, |_| None, &BTreeMap::new(), |_| None, now),
            Move::Check {
                name: "a".to_string(),
                at: at_its_own.met
            }
        );
        // A check that found it well ends the hold: nothing moves.
        let well = Outage {
            checked: Some(Checked {
                taken: 1,
                account: None,
                at: Time(3_500),
                found: Found::Well,
            }),
            ..moved
        };
        assert!(!well.holds());
        assert_eq!(
            move_on(&well, &accounts, never, &BTreeMap::new(), |_| None, now),
            Move::Stay
        );
    }

    /// The accounts a round's try runs under in these tests.
    const ACCOUNTS: [Option<&str>; 3] = [None, Some("p"), Some("q")];

    /// The kinds of cause a round fails for in these tests: those every work shares, and two of a work's own.
    const KINDS: [Failure; 6] = [
        Failure::UsageLimit,
        Failure::CannotRun,
        Failure::Offline,
        Failure::Unavailable,
        Failure::Passing,
        Failure::Other,
    ];

    /// The draws of a test, the same for the same seed.
    struct Draw(u64);

    impl Draw {
        fn new(seed: u64) -> Draw {
            Draw(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1)
        }

        /// A number below `n`.
        fn below(&mut self, n: u64) -> u64 {
            self.0 ^= self.0 >> 12;
            self.0 ^= self.0 << 25;
            self.0 ^= self.0 >> 27;
            (self.0.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 32) % n
        }

        fn pick<T: Copy>(&mut self, of: &[T]) -> T {
            of[self.below(of.len() as u64) as usize]
        }
    }

    /// A version with the agent's cell `a` and the engine's act `e`; a run of `x` is of a cell it does not have.
    fn outline() -> Outline {
        let cell = |id: &str, agent: bool| flow::outline::OutlinedCell {
            id: id.into(),
            title: id.to_string(),
            line: agent.then(|| "main".to_string()),
            messages_only: false,
            agent,
            given: Vec::new(),
            watches: Vec::new(),
            reads: Vec::new(),
            words: None,
            questions: None,
            ends: None,
            completes: false,
            completion_proof: None,
        };
        Outline {
            name: "small".to_string(),
            cells: vec![cell("a", true), cell("e", false)],
            lines: Vec::new(),
            groups: Vec::new(),
            card: Vec::new(),
            earlier_ids: Vec::new(),
            own: Vec::new(),
            from: BTreeMap::new(),
            root: false,
            page: BTreeMap::new(),
        }
    }

    /// What a round that ended with a return came back with.
    fn returned() -> Back {
        Back::Returned {
            dealt_with: Vec::new(),
            handed: Vec::new(),
            asks: Vec::new(),
            found: Vec::new(),
            said: Default::default(),
            engine: Vec::new(),
            waits_for: None,
            read: Vec::new(),
            seen: Vec::new(),
            expected: BTreeMap::new(),
            protected_reasons: Default::default(),
            branch_tree: None,
        }
    }

    /// A work's records as they grow: each entry at the place after the last, at the time it is given.
    #[derive(Default)]
    struct Growing {
        work: Work,
        next: u64,
    }

    impl Growing {
        /// The next place, for an entry of what happened at this time.
        fn place(&mut self, at: u64) -> Seq {
            self.next += 1;
            let place = Seq(self.next);
            if self.work.moments.last().is_none_or(|moment| moment.at != Time(at)) {
                self.work.moments.push(work::Moment {
                    from: place,
                    at: Time(at),
                    launch: None,
                    applied: None,
                });
            }
            place
        }

        /// A run of the cell starts at this time.
        fn start(&mut self, cell: &str, at: u64) -> RunId {
            let run = RunId(self.work.records.started.len() as u64 + 1);
            let at = self.place(at);
            self.work.records.push_started(decide::Started {
                run,
                cell: cell.into(),
                at,
                because: Vec::new(),
                basis: BTreeMap::new(),
            });
            run
        }

        /// The run's next round begins at this time, its tries under these accounts in turn; gives its number.
        fn begin(&mut self, run: RunId, tries: &[Option<&str>], at: u64) -> usize {
            let place = self.place(at);
            self.work.records.push_rounds(decide::Round { run, at: place });
            let round = (self.work.records.rounds.iter()).filter(|r| r.run == run).count();
            for (attempt, account) in tries.iter().enumerate() {
                self.attempt(run, round, attempt + 1, *account, at);
            }
            round
        }

        /// A try of a round, under an account or under none.
        fn attempt(&mut self, run: RunId, round: usize, attempt: usize, account: Option<&str>, at: u64) {
            let at = self.place(at);
            self.work.ran.push(work::Ran {
                at,
                run,
                round,
                attempt,
                on: work::RanOn {
                    program: "claude".to_string(),
                    level: "1".to_string(),
                    model: "model".to_string(),
                    effort: None,
                    directory: None,
                    account: account.map(str::to_string),
                },
            });
        }

        /// The round of the run under way ends at this time, with what came back; none where its run was abandoned.
        fn end(&mut self, run: RunId, round: usize, back: Option<Back>, at: u64) {
            let place = self.place(at);
            self.work.records.push_returned(decide::Returned {
                run,
                at: place,
                ended: decide::Ending::CameBack,
                calls_line: None,
                failed: None,
            });
            if let Some(back) = back {
                self.work.back.insert((run, round), back.into());
            }
        }
    }

    #[test]
    fn an_account_limit_ends_when_a_later_round_returns_with_service() {
        let mut growing = Growing::default();
        let mut rounds = Rounds::default();
        let mut outside = Outside::default();
        let outline = outline();
        let mut read = |work: &Work| {
            rounds
                .catch_up(WorkNumber(1), Some("one"), Some(&outline), work, None)
                .unwrap();
            outside.take(WorkNumber(1), &rounds, &mut HeldChanged::default());
            assert_eq!(outside.spans(), outside_spans(std::iter::once(&rounds)).as_slice());
            outside
                .spans()
                .iter()
                .map(|span| (span.from, span.until))
                .collect::<Vec<_>>()
        };
        let failure = || {
            Some(Back::Failed {
                why: "usage limit".into(),
                failure: Failure::UsageLimit,
                resets: None,
                hindrance: None,
                outside: Vec::new(),
            })
        };
        let first = growing.start("a", 1_000);
        let first_round = growing.begin(first, &[Some("p")], 1_001);
        let second = growing.start("a", 1_010);
        let second_round = growing.begin(second, &[], 1_011);
        growing.end(first, first_round, failure(), 1_020);
        assert_eq!(read(&growing.work), [(Time(1_020), None)]);
        growing.attempt(second, second_round, 1, Some("p"), 1_030);
        assert_eq!(read(&growing.work), [(Time(1_020), None)]);
        growing.end(second, second_round, failure(), 1_040);
        let next = growing.start("a", 1_050);
        let next_round = growing.begin(next, &[Some("p")], 1_051);
        assert_eq!(read(&growing.work), [(Time(1_020), None)]);
        growing.end(next, next_round, Some(Back::HandedIn(Vec::new())), 1_060);
        assert_eq!(read(&growing.work), [(Time(1_020), Some(Time(1_060)))]);
    }

    /// Works whose rounds began and ended at times of one clock, often at the same time as another's; of the agent's
    /// cell, of the act and of a cell their version does not have; each try under an account drawn, the last try of a
    /// round under another than the one before at times; each round come back, failed for a cause of any kind, dropped
    /// with its run, or under way, a round of another run of the same work at times under way beside it; and one work
    /// in five on no version kept.
    fn drawn(draw: &mut Draw) -> Vec<(WorkNumber, Option<Outline>, Work)> {
        let count = 1 + draw.below(4) as usize;
        let mut works: Vec<(Growing, Vec<(RunId, usize)>)> = (0..count).map(|_| Default::default()).collect();
        let mut clock = 1_000;
        for _ in 0..draw.below(60) {
            clock += draw.below(3);
            let (work, under_way) = &mut works[draw.below(count as u64) as usize];
            let ends = !under_way.is_empty() && draw.below(3) != 0;
            match ends.then(|| under_way.remove(draw.below(under_way.len() as u64) as usize)) {
                Some((run, round)) => {
                    let back = match draw.below(6) {
                        0 => Some(Back::HandedIn(Vec::new())),
                        1 => Some(Back::Asked(Vec::new())),
                        2 => Some(returned()),
                        3 => None,
                        _ => Some(Back::Failed {
                            why: format!("failed at {clock}"),
                            failure: draw.pick(&KINDS),
                            resets: (draw.below(2) == 0).then_some(Time(clock + 100)),
                            hindrance: None,
                            outside: Vec::new(),
                        }),
                    };
                    work.end(run, round, back, clock);
                }
                None => {
                    // A run has one round under way at a time.
                    let runs: Vec<RunId> = (work.work.records.started.iter())
                        .map(|s| s.run)
                        .filter(|run| under_way.iter().all(|(busy, _)| busy != run))
                        .collect();
                    let run = match runs.is_empty() || draw.below(3) == 0 {
                        true => work.start(draw.pick(&["a", "a", "e", "x"]), clock),
                        false => draw.pick(&runs),
                    };
                    let tries: Vec<Option<&str>> = (0..=draw.below(2)).map(|_| draw.pick(&ACCOUNTS)).collect();
                    let round = work.begin(run, &tries, clock);
                    under_way.push((run, round));
                }
            }
        }
        (works.into_iter().enumerate())
            .map(|(i, (work, _))| {
                let on = (draw.below(5) != 0).then(outline);
                (WorkNumber(i as u64 + 1), on, work.work)
            })
            .collect()
    }

    /// The rounds their service answered while under way, as drawn: one round in four of these works, an act as an
    /// agent's round, and one of no work.
    fn answered_of(
        draw: &mut Draw,
        works: &[(WorkNumber, Option<Outline>, Work)],
    ) -> BTreeSet<(WorkNumber, RunId, usize)> {
        let mut answered = BTreeSet::from([(WorkNumber(99), RunId(1), 1)]);
        for (number, _, work) in works {
            for started in &work.records.started {
                let rounds = (work.records.rounds.iter()).filter(|r| r.run == started.run).count();
                for round in 1..=rounds {
                    if draw.below(4) == 0 {
                        answered.insert((*number, started.run, round));
                    }
                }
            }
        }
        answered
    }

    /// A round of a cell the service serves, as the waits are defined on the records alone.
    struct Plain {
        work: WorkNumber,
        run: RunId,
        number: usize,
        account: Option<String>,
        began: Time,
        began_at: Seq,
        tried: Time,
        ended: Option<(Time, Seq, Option<Back>)>,
    }

    /// A round that failed for a cause every work shares and that nothing came back after, as the waits are defined.
    struct PlainMet<'r> {
        round: &'r Plain,
        time: Time,
        at: Seq,
        why: &'r String,
        failure: Failure,
        resets: Option<Time>,
    }

    /// When the entry at this place was added: the time of the latest moment that begins at or before it.
    fn when(work: &Work, place: Seq) -> Time {
        (work.moments.iter().rev())
            .find(|moment| moment.from <= place)
            .map_or(Time::default(), |moment| moment.at)
    }

    /// Every round of the works on a version kept of the cells the service serves there, in the order of the works, of
    /// their runs' starts and of the rounds' numbers, with the account its last try ran under.
    fn plain(service: Service, works: &[(WorkNumber, Option<Outline>, Work)]) -> Vec<Plain> {
        let mut rounds = Vec::new();
        for (number, on, work) in works {
            let Some(outline) = on else {
                continue;
            };
            for started in &work.records.started {
                let agent = service == Service::Agents;
                if !outline.cell(&started.cell).is_some_and(|cell| cell.agent == agent) {
                    continue;
                }
                let ends: Vec<Seq> = (work.records.returned.iter())
                    .filter(|end| end.run == started.run)
                    .map(|end| end.at)
                    .collect();
                let begins = (work.records.rounds.iter()).filter(|round| round.run == started.run);
                for (i, round) in begins.enumerate() {
                    let ran = (work.ran.iter().rev()).find(|ran| ran.run == started.run && ran.round == i + 1);
                    let account = ran.and_then(|ran| ran.on.account.clone());
                    let tried = ran.map_or_else(|| when(work, round.at), |ran| when(work, ran.at));
                    let back = work.back.get(&(started.run, i + 1)).map(|back| (**back).clone());
                    rounds.push(Plain {
                        work: *number,
                        run: started.run,
                        number: i + 1,
                        account,
                        began: when(work, round.at),
                        began_at: round.at,
                        tried,
                        ended: ends.get(i).map(|at| (when(work, *at), *at, back)),
                    });
                }
            }
        }
        rounds
    }

    /// Whether the round came back, or the service answered it while it was under way.
    fn plain_back(r: &Plain, answered: &BTreeSet<(WorkNumber, RunId, usize)>) -> bool {
        let came = matches!(
            &r.ended,
            Some((_, _, Some(Back::Asked(_) | Back::HandedIn(_) | Back::Returned { .. })))
        );
        came || answered.contains(&(r.work, r.run, r.number))
    }

    /// Each round that failed for a cause every work shares, with no round that came back, or that the service
    /// answered, beginning after it: later, or later in its own work; under the same account, for a usage limit.
    fn plain_standing<'r>(rounds: &'r [Plain], answered: &BTreeSet<(WorkNumber, RunId, usize)>) -> Vec<PlainMet<'r>> {
        let back = |r: &Plain| plain_back(r, answered);
        (rounds.iter())
            .filter_map(|round| match &round.ended {
                Some((
                    time,
                    at,
                    Some(Back::Failed {
                        why, failure, resets, ..
                    }),
                )) if failure.shared() => Some(PlainMet {
                    round,
                    time: *time,
                    at: *at,
                    why,
                    failure: *failure,
                    resets: *resets,
                }),
                _ => None,
            })
            .filter(|m| {
                !(rounds.iter()).filter(|b| back(b)).any(|b| {
                    let same = m.failure != Failure::UsageLimit || b.account == m.round.account;
                    same && (b.began > m.time || (b.work == m.round.work && b.began_at > m.at))
                })
            })
            .collect()
    }

    /// The wait of the service, as it is defined on the records alone: a usage limit that a check found the account in
    /// use, or the account it was met under, well after (`well`) is no cause of it, though it began it.
    fn plain_outage(
        service: Service,
        works: &[(WorkNumber, Option<Outline>, Work)],
        answered: &BTreeSet<(WorkNumber, RunId, usize)>,
        (in_use, owner_took): (Option<&str>, Option<Time>),
        well: &BTreeMap<Option<String>, Time>,
    ) -> Option<Outage> {
        let rounds = plain(service, works);
        // A usage limit of the account in use stands as `plain_standing` says; one of another account stands only where
        // the owner took the account in use at or after it was met, and while no round of any account that came back, or
        // that the service answered, began after it.
        let standing: Vec<PlainMet> = (plain_standing(&rounds, answered).into_iter())
            .filter(|m| {
                m.failure != Failure::UsageLimit
                    || m.round.account.as_deref() == in_use
                    || (owner_took.is_some_and(|at| m.time <= at)
                        && !(rounds.iter())
                            .filter(|b| plain_back(b, answered))
                            .any(|b| b.began > m.time || (b.work == m.round.work && b.began_at > m.at)))
            })
            .collect();
        let began = standing.iter().map(|m| m.time).min()?;
        let causes: Vec<&PlainMet> = (standing.iter())
            .filter(|m| {
                let ended = |account: &Option<String>| well.get(account).is_some_and(|at| *at >= m.time);
                m.failure != Failure::UsageLimit || !(ended(&in_use.map(str::to_string)) || ended(&m.round.account))
            })
            .collect();
        let key = |m: &&&PlainMet| (m.time, m.round.work, m.at);
        let latest = causes.iter().max_by_key(key)?;
        let first = causes.iter().min_by_key(key)?;
        let trying = (rounds.iter())
            .filter(|r| r.ended.is_none())
            .find(|r| r.began > latest.time || (r.work == latest.round.work && r.began_at > latest.at))
            .map(|r| r.work);
        Some(Outage {
            service,
            failure: latest.failure,
            why: latest.why.clone(),
            work: latest.round.work,
            run: latest.round.run,
            round: latest.round.number,
            since: first.time,
            began,
            met: latest.time,
            resets: latest.resets,
            checked: None,
            reached: None,
            switched: None,
            first: first.round.work,
            trying,
            may_move: false,
            moved: service == Service::Agents
                && latest.failure == Failure::UsageLimit
                && latest.round.account.as_deref() != in_use,
            account: latest.round.account.clone(),
            own: false,
        })
    }

    /// The usage limits that stand, as they are defined on the records alone: from the first round under the account
    /// that met it, with the reset the latest said, of two at one time the later in the order of the rounds; a round
    /// that met it before a check found the account well (`well`) does not count.
    fn plain_limits(
        works: &[(WorkNumber, Option<Outline>, Work)],
        answered: &BTreeSet<(WorkNumber, RunId, usize)>,
        well: &BTreeMap<String, Time>,
    ) -> BTreeMap<String, Limit> {
        let rounds = plain(Service::Agents, works);
        let mut limits: BTreeMap<String, Limit> = BTreeMap::new();
        for m in plain_standing(&rounds, answered) {
            let Some(account) = m.round.account.clone().filter(|_| m.failure == Failure::UsageLimit) else {
                continue;
            };
            if well.get(&account).is_some_and(|at| *at >= m.time) {
                continue;
            }
            let limit = limits.entry(account).or_insert(Limit {
                since: m.time,
                met: m.time,
                resets: m.resets,
            });
            limit.since = limit.since.min(m.time);
            if m.time >= limit.met {
                (limit.resets, limit.met) = (m.resets, m.time);
            }
        }
        limits
    }

    /// The stretches in which a cause every work shares held the rounds of a service, those that stand included, as they
    /// are defined on the records alone: the rounds of the service of every work, those that failed so each holding the
    /// service's rounds until the first round of it that began after, and the stretches that touch joined.
    fn plain_spans(
        works: &[(WorkNumber, Option<Outline>, Work)],
        service: Service,
        account: Option<&str>,
    ) -> Vec<OutsideSpan> {
        let rounds = plain(service, works);
        let mut failures: Vec<(Time, &String, Failure, Time)> = (rounds.iter())
            .filter_map(|r| match &r.ended {
                Some((time, _, Some(Back::Failed { why, failure, .. }))) if failure.shared() => {
                    let scope = match (service, failure) {
                        (Service::Agents, Failure::UsageLimit) => r.account.as_deref(),
                        _ => None,
                    };
                    (scope == account).then_some((*time, why, *failure, r.tried))
                }
                _ => None,
            })
            .collect();
        failures.sort_by_key(|(time, ..)| *time);
        let mut spans: Vec<OutsideSpan> = Vec::new();
        for (time, why, failure, tried) in failures {
            let failed = OutsideFailure {
                time,
                failure,
                why: why.clone(),
                tried,
            };
            let until = rounds
                .iter()
                .filter(|r| r.began > time)
                .filter_map(|r| match (account, &r.ended) {
                    (None, _) => Some(r.began),
                    (Some(name), Some((end, _, Some(Back::Asked(_) | Back::HandedIn(_) | Back::Returned { .. }))))
                        if r.account.as_deref() == Some(name) && *end >= r.began =>
                    {
                        Some(*end)
                    }
                    _ => None,
                })
                .min();
            match spans.last_mut() {
                Some(last) if last.until.is_none_or(|over| time <= over) => {
                    last.until = match (last.until, until) {
                        (Some(over), Some(until)) => Some(over.max(until)),
                        _ => None,
                    };
                    last.failures.push(failed);
                }
                _ => spans.push(OutsideSpan {
                    service,
                    account: account.map(str::to_owned),
                    from: time,
                    until,
                    failures: vec![failed],
                }),
            }
        }
        spans
    }

    // Milliseconds in all, nothing run: in each of 400 drawn histories of a few works, with acts and agents' rounds that
    // their service answered while under way, the wait of each service under each account in use, the usage limits that
    // stand and the stretches in which a cause every work shares held a service's rounds, worked out from what each work keeps of its rounds,
    // are those the works' records define.
    #[test]
    fn the_waits_worked_out_from_what_each_work_keeps_are_those_its_records_define() {
        for seed in 0..400 {
            let mut draw = Draw::new(seed);
            let works = drawn(&mut draw);
            let answered = answered_of(&mut draw, &works);
            let mut kept: Vec<Rounds> = (works.iter())
                .map(|(number, on, work)| Rounds::of(*number, on.as_ref(), work, None).expect("the rounds are timed"))
                .collect();
            // When a check under each account found it well, as drawn: in none of the histories, in some, in all.
            let mut well = decide::Map::new();
            for account in ACCOUNTS {
                if draw.below(2) == 0 {
                    well.insert(account.map(str::to_string), Time(1_000 + draw.below(60)));
                }
            }
            let named: BTreeMap<String, Time> = (well.iter())
                .filter_map(|(account, at)| account.clone().map(|account| (account, *at)))
                .collect();
            // When the owner took the account in use, as drawn: the engine took it where none.
            let owner_took = (draw.below(2) == 0).then(|| Time(1_000 + draw.below(60)));
            for service in [Service::Agents, Service::Host] {
                for account in ACCOUNTS {
                    let in_use = (account, owner_took);
                    assert_eq!(
                        outage(service, kept.iter(), &answered, in_use, &well, &|_| None),
                        plain_outage(service, &works, &answered, in_use, &well),
                        "seed {seed}, {service:?}, {account:?} in use, the owner took it {owner_took:?}, well {well:?}"
                    );
                }
            }
            let mut indexed = Limits::default();
            for ((number, _, _), rounds) in works.iter().zip(&mut kept) {
                indexed.replace(*number, rounds, &answered);
            }
            for checks in [&BTreeMap::new(), &named] {
                let values = indexed
                    .names()
                    .filter_map(|name| {
                        indexed
                            .get(name, checks.get(name).copied())
                            .map(|limit| (name.to_string(), limit))
                    })
                    .collect::<BTreeMap<_, _>>();
                assert_eq!(
                    values,
                    plain_limits(&works, &answered, checks),
                    "seed {seed}, checks {checks:?}"
                );
            }
            let mut expected = plain_spans(&works, Service::Agents, None);
            expected.extend(plain_spans(&works, Service::Host, None));
            for account in ACCOUNTS.into_iter().flatten() {
                expected.extend(plain_spans(&works, Service::Agents, Some(account)));
            }
            assert_eq!(outside_spans(kept.iter()), expected, "seed {seed}");
        }
    }

    /// A named limit failure whose reset is known.
    fn meet_limit(work: &mut Growing, account: &str, at: u64, resets: u64) {
        let run = work.start("a", at);
        let round = work.begin(run, &[Some(account)], at);
        work.end(
            run,
            round,
            Some(Back::Failed {
                why: "at the usage limit".to_string(),
                failure: Failure::UsageLimit,
                resets: Some(Time(resets)),
                hindrance: None,
                outside: Vec::new(),
            }),
            at,
        );
    }

    #[test]
    fn a_forks_account_choice_reads_a_fixed_number_of_records_as_history_grows() {
        fn count_maintenance(update: impl FnOnce()) -> u64 {
            let before = decide::entries_read();
            let (_, work) = crate::fork_reads::count(update);
            assert!(work.tree_probes <= work.tree_probe_bound, "{work:?}");
            decide::entries_read() - before
        }

        let read = |failures, unrelated| {
            let (mut driver, _) = crate::Driver::open(
                Box::new(store::Store::in_memory().expect("the store")),
                Vec::new(),
                BTreeMap::new(),
                None,
                Time(0),
                crate::Launch::new("test", &["claude"]),
            )
            .expect("the driver opens");
            for name in ["p", "q"] {
                driver
                    .add_account(Time(1), name, "claude")
                    .expect("the account is added");
            }
            for i in 0..unrelated {
                let name = format!("other-{i}");
                driver
                    .add_account(Time(1), &name, "claude")
                    .expect("the account is added");
                driver.well.insert(Some(name), Time(1_000));
            }
            driver.take_account(Time(2), "q").expect("the fallback is taken");
            driver.well.insert(Some("p".to_string()), Time(500));
            let mut growing = Growing::default();
            let on = outline();
            meet_limit(&mut growing, "p", 1_000, 3_000);
            meet_limit(&mut growing, "p", 2_000, 4_000);
            for _ in 0..failures {
                meet_limit(&mut growing, "p", 1_500, 3_500);
            }
            let mut rounds = Rounds::of(WorkNumber(1), Some(&on), &growing.work, None).expect("timed rounds");
            let mut answered = BTreeSet::new();
            driver.works.limits.replace(WorkNumber(1), &mut rounds, &answered);
            for i in 0..unrelated {
                let mut other = Growing::default();
                meet_limit(&mut other, &format!("other-{i}"), 1_999, 6_000);
                let number = WorkNumber(i + 2);
                let mut rounds = Rounds::of(number, Some(&on), &other.work, None).expect("timed rounds");
                driver.works.limits.replace(number, &mut rounds, &answered);
            }
            // The newest failure is in the middle of the limit by time, after the clock moved back.
            meet_limit(&mut growing, "p", 1_750, 3_750);
            rounds
                .catch_up(WorkNumber(1), None, Some(&on), &growing.work, None)
                .expect("timed rounds");
            driver.works.limits.update(WorkNumber(1), &mut rounds, &answered);
            let before = decide::entries_read();
            let lookups = LIMIT_LOOKUPS.with(std::cell::Cell::get);
            let choices = driver.fork_accounts("claude", Some("p"), None);
            let reads = decide::entries_read() - before;
            assert_eq!(LIMIT_LOOKUPS.with(std::cell::Cell::get) - lookups, 1);
            assert_eq!(choices.resets, Some(Time(4_000)));
            assert_eq!(
                choices.preferred.as_ref().map(|account| account.name.as_str()),
                Some("p")
            );
            assert_eq!(
                choices.fallback.as_ref().map(|account| account.name.as_str()),
                Some("q")
            );
            let lookups = LIMIT_LOOKUPS.with(std::cell::Cell::get);
            assert!(driver.fork_accounts("claude", Some("p"), Some("p")).fallback.is_none());
            assert!(driver.fork_accounts("claude", Some("q"), None).fallback.is_none());
            assert!(driver.fork_accounts("codex", Some("p"), None).fallback.is_none());
            assert_eq!(LIMIT_LOOKUPS.with(std::cell::Cell::get), lookups);
            let run = growing.start("a", 2_500);
            let round = growing.begin(run, &[Some("p")], 2_500);
            let number = WorkNumber(1);
            rounds
                .catch_up(number, None, Some(&on), &growing.work, None)
                .expect("timed rounds");
            driver.works.limits.update(number, &mut rounds, &answered);
            answered.insert((number, run, round));
            let answer_reads =
                count_maintenance(|| driver.works.limits.answered(number, run, round, &rounds, &answered));
            assert_eq!(driver.limit_of("p"), None, "the answer ends the earlier limits");

            growing.attempt(run, round, 2, Some("q"), 2_501);
            rounds
                .catch_up(number, None, Some(&on), &growing.work, None)
                .expect("timed retry");
            let retry_reads = count_maintenance(|| driver.works.limits.update(number, &mut rounds, &answered));
            assert_eq!(
                driver.limit_of("p").map(|limit| limit.resets),
                Some(Some(Time(4_000))),
                "the original account's limit returns when the answer moves"
            );

            growing.attempt(run, round, 3, Some("p"), 2_502);
            rounds
                .catch_up(number, None, Some(&on), &growing.work, None)
                .expect("timed retry");
            driver.works.limits.update(number, &mut rounds, &answered);
            let failed = Back::Failed {
                why: "at the usage limit".to_string(),
                failure: Failure::UsageLimit,
                resets: Some(Time(4_500)),
                hindrance: None,
                outside: Vec::new(),
            };
            growing.end(run, round, Some(failed), 2_600);
            rounds
                .catch_up(number, None, Some(&on), &growing.work, None)
                .expect("timed rounds");
            let update_reads = count_maintenance(|| driver.works.limits.update(number, &mut rounds, &answered));
            assert_eq!(driver.limit_of("p").map(|limit| limit.resets), Some(Some(Time(4_500))));
            (choices, reads, (answer_reads, retry_reads, update_reads))
        };
        let short = read(2, 2);
        assert!(short.1 <= 9, "the fork reads {} entries", short.1);
        assert_eq!(read(2, 40), short, "unrelated accounts, checks and works");
        let long = read(120, 2);
        assert_eq!(
            long, short,
            "the original account's failures changed reads for answer, retry and end from {:?} to {:?}",
            short.2, long.2
        );
    }

    #[test]
    fn a_limit_follows_live_answers_and_recovers_its_evidence_on_replacement() {
        let number = WorkNumber(1);
        let mut growing = Growing::default();
        let on = outline();
        let mut kept = Rounds::default();
        let mut limits = Limits::default();
        meet_limit(&mut growing, "p", 1_010, 2_000);
        let earlier = Some(Limit {
            since: Time(1_010),
            met: Time(1_010),
            resets: Some(Time(2_000)),
        });
        let run = growing.start("a", 1_000);
        let round = growing.begin(run, &[Some("p")], 1_000);
        let mut answered = BTreeSet::new();
        kept.catch_up(number, None, Some(&on), &growing.work, None)
            .expect("timed rounds");
        limits.update(number, &mut kept, &answered);
        assert_eq!(limits.get("p", None), earlier);
        answered.insert((number, run, round));
        limits.answered(number, run, round, &kept, &answered);
        assert_eq!(
            limits.get("p", None),
            None,
            "the later position ends the limit after the clock went back"
        );

        growing.attempt(run, round, 2, Some("q"), 1_001);
        kept.catch_up(number, None, Some(&on), &growing.work, None)
            .expect("timed rounds");
        limits.update(number, &mut kept, &answered);
        assert_eq!(
            limits.get("p", None),
            earlier,
            "the answer now belongs to the other account's try"
        );
        assert_eq!(
            limits.get("p", Some(Time(1_010))),
            None,
            "a check at the failure time clears it"
        );

        kept.catch_up(number, None, None, &growing.work, None)
            .expect("no outline");
        limits.update(number, &mut kept, &answered);
        assert_eq!(limits.get("p", None), None);
        kept.catch_up(number, Some("2"), Some(&on), &growing.work, None)
            .expect("timed rounds");
        limits.update(number, &mut kept, &answered);
        assert_eq!(
            limits.get("p", None),
            earlier,
            "rebuilding the work restores its contribution"
        );
        let mut reopened = Limits::default();
        reopened.replace(number, &mut kept, &BTreeSet::new());
        assert_eq!(reopened.get("p", None), earlier);
    }

    #[test]
    fn an_answer_in_another_work_clears_only_earlier_limits_until_its_account_changes() {
        let failed = WorkNumber(1);
        let trying = WorkNumber(2);
        let on = outline();
        let mut first = Growing::default();
        meet_limit(&mut first, "p", 1_100, 2_100);
        meet_limit(&mut first, "p", 1_200, 2_200);
        let mut second = Growing::default();
        meet_limit(&mut second, "p", 1_200, 2_400);
        let run = second.start("a", 1_200);
        let round = second.begin(run, &[Some("p")], 1_200);
        let mut indexed = Limits::default();
        let mut kept = Rounds::of(failed, Some(&on), &first.work, None).expect("timed failures");
        let mut next = Rounds::of(trying, Some(&on), &second.work, None).expect("timed attempt");
        let mut answered = BTreeSet::new();
        indexed.replace(failed, &mut kept, &answered);
        indexed.replace(trying, &mut next, &answered);
        let check = |limits: &Limits, second: &Work, answered: &BTreeSet<_>, since, resets| {
            let works = [
                (failed, Some(on.clone()), first.work.clone()),
                (trying, Some(on.clone()), second.clone()),
            ];
            let expected = plain_limits(&works, answered, &BTreeMap::new());
            assert_eq!(
                expected.get("p"),
                Some(&Limit {
                    since,
                    met: Time(1_200),
                    resets: Some(Time(resets))
                })
            );
            assert_eq!(limits.get("p", None).as_ref(), expected.get("p"));
        };
        check(&indexed, &second.work, &answered, Time(1_100), 2_400);
        answered.insert((trying, run, round));
        indexed.answered(trying, run, round, &next, &answered);
        check(&indexed, &second.work, &answered, Time(1_200), 2_200);

        second.attempt(run, round, 2, Some("q"), 1_201);
        next.catch_up(trying, None, Some(&on), &second.work, None)
            .expect("timed retry");
        indexed.update(trying, &mut next, &answered);
        check(&indexed, &second.work, &answered, Time(1_100), 2_400);
    }

    // Microseconds, nothing run: a round that its service answered while under way, after one that failed for want of
    // the network, ends its service's wait, as the records define it: the host answering an act ends the acts' wait as
    // the agents' service answering an agent's round ends theirs. Unanswered, the round is the one that goes first.
    #[test]
    fn an_act_the_host_answered_ends_the_acts_wait_as_an_answered_round_ends_the_agents() {
        for (cell, service) in [("e", Service::Host), ("a", Service::Agents)] {
            let mut growing = Growing::default();
            let run = growing.start(cell, 1_000);
            let round = growing.begin(run, &[None], 1_000);
            let offline = Back::Failed {
                why: "offline".to_string(),
                failure: Failure::Offline,
                resets: None,
                hindrance: None,
                outside: Vec::new(),
            };
            growing.end(run, round, Some(offline), 1_001);
            let round = growing.begin(run, &[None], 1_002);
            let works = vec![(WorkNumber(1), Some(outline()), growing.work)];
            let kept = [Rounds::of(WorkNumber(1), Some(&outline()), &works[0].2, None).expect("the rounds are timed")];
            for answered in [BTreeSet::new(), BTreeSet::from([(WorkNumber(1), run, round)])] {
                let wait = outage(
                    service,
                    kept.iter(),
                    &answered,
                    (None, None),
                    &decide::Map::new(),
                    &|_| None,
                );
                assert_eq!(
                    wait,
                    plain_outage(service, &works, &answered, (None, None), &BTreeMap::new()),
                    "{service:?}"
                );
                let trying = wait.map(|wait| wait.trying);
                let expected = answered.is_empty().then_some(Some(WorkNumber(1)));
                assert_eq!(trying, expected, "{service:?}, answered: {answered:?}");
            }
        }
    }

    // Microseconds, nothing run: of a work's two hundred rounds that came back, under two accounts, it keeps for the
    // waits the latest to begin under each, and each round that did not come back, so that what a wait reads of every
    // work does not grow with the rounds that came back.
    #[test]
    fn a_work_keeps_of_its_rounds_that_came_back_only_the_latest_under_each_account() {
        let mut growing = Growing::default();
        let run = growing.start("a", 1_000);
        for i in 0..200 {
            let round = growing.begin(run, &[ACCOUNTS[1 + i % 2]], 1_000 + 10 * i as u64);
            growing.end(run, round, Some(Back::HandedIn(Vec::new())), 1_005 + 10 * i as u64);
        }
        let round = growing.begin(run, &[Some("p")], 3_000);
        let failed = Back::Failed {
            why: "offline".to_string(),
            failure: Failure::Offline,
            resets: None,
            hindrance: None,
            outside: Vec::new(),
        };
        growing.end(run, round, Some(failed.clone()), 3_001);
        let work = growing.work;
        let rounds = Rounds::of(WorkNumber(1), Some(&outline()), &work, None).expect("the rounds are timed");
        let latest = |account: &str, nth: usize| {
            let at = work.records.rounds[nth].at;
            (Some(account.to_string()), (when(&work, at), at))
        };
        assert_eq!(rounds.agents.came, BTreeMap::from([latest("p", 198), latest("q", 199)]));
        let open: Vec<(usize, Option<&str>, Option<&Back>)> = (rounds.agents.open.values())
            .map(|r| (r.number, r.account.as_deref(), r.end().and_then(|e| e.2)))
            .collect();
        assert_eq!(open, vec![(201, Some("p"), Some(&failed))]);
        assert_eq!(rounds.agents.began.len(), 201);
        assert_eq!(rounds.host, Served::default());
        assert_eq!(
            Rounds::of(WorkNumber(1), None, &work, None),
            Ok(Rounds::default()),
            "on no version kept"
        );
    }

    // The records time every entry; a round the records give no time is refused, naming the run, and is not placed at the
    // start of 1970, where every wait that counts from when a round began would count a century.
    #[test]
    fn a_round_the_records_give_no_time_is_refused_and_not_placed_at_the_start_of_1970() {
        let mut growing = Growing::default();
        let run = growing.start("a", 1_000);
        growing.begin(run, &[None], 1_001);
        let mut work = growing.work;
        assert!(Rounds::of(WorkNumber(1), Some(&outline()), &work, None).is_ok());
        work.moments.clear();
        assert_eq!(
            Rounds::of(WorkNumber(1), Some(&outline()), &work, None),
            Err(Refused::RunLacks {
                run,
                what: "the time of one of its rounds"
            })
        );
        // A work on no version kept has no rounds to place, and is let be.
        assert_eq!(Rounds::of(WorkNumber(1), None, &work, None), Ok(Rounds::default()));
    }

    /// The work as its records stood once the entry at this place was added: each entry at or before it, and what came
    /// back of each round whose end is among them.
    fn upto(work: &Work, place: Seq) -> Work {
        let r = &work.records;
        let mut grown = Work::default();
        grown
            .records
            .extend_started((r.started.iter()).filter(|e| e.at <= place).cloned());
        grown
            .records
            .extend_rounds((r.rounds.iter()).filter(|e| e.at <= place).cloned());
        grown
            .records
            .extend_returned((r.returned.iter()).filter(|e| e.at <= place).cloned());
        grown.ran = (work.ran.iter()).filter(|e| e.at <= place).cloned().collect();
        grown.moments = (work.moments.iter()).filter(|m| m.from <= place).cloned().collect();
        let ends = |run: RunId| (grown.records.returned.iter()).filter(|e| e.run == run).count();
        grown.back = (work.back.in_order())
            .filter(|((run, n), _)| *n <= ends(*run))
            .map(|(key, back)| (*key, back.clone()))
            .collect();
        grown
    }

    /// The place of the work's last entry.
    fn last_place(work: &Work) -> u64 {
        let r = &work.records;
        (r.started.iter().map(|e| e.at))
            .chain(r.rounds.iter().map(|e| e.at))
            .chain(r.returned.iter().map(|e| e.at))
            .chain(work.ran.iter().map(|e| e.at))
            .map(|at| at.0)
            .max()
            .unwrap_or(0)
    }

    // Milliseconds in all, nothing run: in each of 25 drawn histories, the rounds of each work, caught up after each
    // entry the work adds, are those read whole from its records as they stand then. Fails where a round is placed with
    // less than what the entries read so far say of it: a try read before its round, the end of a round under way, a
    // round that came back leaving those that did not.
    #[test]
    fn the_rounds_caught_up_after_each_entry_are_those_read_whole() {
        for seed in 0..25 {
            let mut draw = Draw::new(seed);
            for (number, on, work) in drawn(&mut draw) {
                let mut kept = Rounds::default();
                for place in 0..=last_place(&work) {
                    let grown = upto(&work, Seq(place));
                    kept.catch_up(number, Some("1"), on.as_ref(), &grown, None)
                        .expect("the rounds are timed");
                    let whole = Rounds::of(number, on.as_ref(), &grown, None).expect("the rounds are timed");
                    assert_eq!(kept, whole, "seed {seed}, work {}, place {place}", number.0);
                }
            }
        }
    }

    // Tens of milliseconds in all (0.18 s with 40 installations in CI run 48011445433), nothing run: in each of 12 drawn
    // installations of a few works, the outside stretches kept as each work's rounds take in its entries, one place at
    // a time across the works, and again one work after another, so that a work's rounds come in at times before those
    // already taken, are after every entry those worked out of every work's rounds at once. The first work moves to another version midway, which reads its rounds anew, and what
    // it gave before is then taken back alone. Fails where a begin or a failure taken in leaves a stretch as it was, a
    // stretch a later begin ends stays open, or rounds read anew leave what they gave before or take what another gave.
    #[test]
    fn the_outside_stretches_kept_as_rounds_come_in_are_those_worked_out_of_every_work_at_once() {
        for seed in 0..12 {
            let mut draw = Draw::new(seed);
            let works = drawn(&mut draw);
            // default: an installation of no entry has none last.
            let last = works.iter().map(|(_, _, work)| last_place(work)).max().unwrap_or(0);
            for by_work in [false, true] {
                let steps: Vec<(usize, u64)> = match by_work {
                    false => (0..=last)
                        .flat_map(|place| (0..works.len()).map(move |i| (i, place)))
                        .collect(),
                    true => (0..works.len())
                        .flat_map(|i| (0..=last).map(move |place| (i, place)))
                        .collect(),
                };
                let mut kept: Vec<Rounds> = works.iter().map(|_| Rounds::default()).collect();
                let mut outside = Outside::default();
                for (i, place) in steps {
                    let (number, on, work) = &works[i];
                    let version = if i == 0 && place > last / 2 { "2" } else { "1" };
                    (kept[i].catch_up(*number, Some(version), on.as_ref(), &upto(work, Seq(place)), None))
                        .expect("the rounds are timed");
                    let before = outside.spans().to_vec();
                    let mut changed = HeldChanged::default();
                    outside.take(*number, &kept[i], &mut changed);
                    assert_eq!(
                        changed.every,
                        held_all::outside_differ(&before, outside.spans()),
                        "seed {seed}, one work after another {by_work}, work {}, place {place}: when they changed",
                        number.0
                    );
                    assert_eq!(
                        outside.spans(),
                        outside_spans(kept.iter()).as_slice(),
                        "seed {seed}, one work after another {by_work}, work {}, place {place}",
                        number.0
                    );
                }
            }
        }
    }

    // Microseconds, nothing run: one more round that fails for a cause every work shares, which ends the stretch the
    // round before it opened and opens one of its own, is taken in visiting as many begins, failures and stretches after
    // a year of such stretches, one a day, as after a week. Fails where taking a round in works every stretch out again.
    #[test]
    fn one_more_stretch_is_kept_visiting_as_much_of_a_year_as_of_a_week() {
        let visited = |days: u64| {
            let mut growing = Growing::default();
            let fail = |growing: &mut Growing, at: u64| {
                let run = growing.start("a", at);
                let round = growing.begin(run, &[None], at);
                let failed = Back::Failed {
                    why: format!("no network at {at}"),
                    failure: Failure::Offline,
                    resets: None,
                    hindrance: None,
                    outside: Vec::new(),
                };
                growing.end(run, round, Some(failed), at + 10);
            };
            for day in 0..days {
                fail(&mut growing, 1_000 + day * 1_000);
            }
            let mut rounds = Rounds::default();
            let mut outside = Outside::default();
            let on = outline();
            (rounds.catch_up(WorkNumber(1), Some("1"), Some(&on), &growing.work, None)).expect("the rounds are timed");
            outside.take(WorkNumber(1), &rounds, &mut HeldChanged::default());
            assert_eq!(outside.spans().len(), days as usize);
            fail(&mut growing, 1_000 + days * 1_000);
            (rounds.catch_up(WorkNumber(1), Some("1"), Some(&on), &growing.work, None)).expect("the rounds are timed");
            let before = KEPT_READ.with(std::cell::Cell::get);
            outside.take(WorkNumber(1), &rounds, &mut HeldChanged::default());
            assert_eq!(outside.spans(), outside_spans(std::iter::once(&rounds)).as_slice());
            KEPT_READ.with(std::cell::Cell::get) - before
        };
        assert_eq!(visited(7), visited(365));
    }

    // Microseconds, nothing run: the rounds are read again whole where a try names a round that came back, whose
    // account a wait read already, where an entry is placed before the latest read, and where the work is put on
    // another version, whose cells another service carries out. Fails where what was read so stays.
    #[test]
    fn the_rounds_are_read_again_where_what_was_read_no_longer_holds() {
        let mut growing = Growing::default();
        let run = growing.start("a", 1_000);
        let round = growing.begin(run, &[Some("p")], 1_001);
        growing.end(run, round, Some(Back::HandedIn(Vec::new())), 1_002);
        let mut kept = Rounds::of(WorkNumber(1), Some(&outline()), &growing.work, None).expect("the rounds are timed");
        let rebuilt = |rounds: &Rounds| {
            assert!(
                rounds.limit_changes.rounds.is_empty() && rounds.limit_changes.returned.is_empty(),
                "a full read leaves its limit evidence in the rounds themselves"
            );
            assert!(
                rounds.limit_changes.anew,
                "the driver replaces the work's limit evidence"
            );
        };
        rebuilt(&kept);
        Limits::default().replace(WorkNumber(1), &mut kept, &BTreeSet::new());
        // A try of the round that came back, under another account.
        growing.begin(run, &[], 1_003);
        let mut late = growing.work.ran[0].clone();
        late.at = Seq(growing.next + 1);
        late.on.account = Some("q".to_string());
        growing.next += 1;
        growing.work.ran.push(late);
        let whole =
            |work: &Work, outline: &Outline| Rounds::of(WorkNumber(1), Some(outline), work, None).expect("timed");
        kept.catch_up(WorkNumber(1), None, Some(&outline()), &growing.work, None)
            .expect("the rounds are timed");
        rebuilt(&kept);
        assert_eq!(
            kept,
            whole(&growing.work, &outline()),
            "a try of a round that came back"
        );
        assert_eq!(kept.agents.came.keys().collect::<Vec<_>>(), [&Some("q".to_string())]);
        // An end placed before the latest entry read.
        let mut early = growing.work.records.returned[0].clone();
        early.at = Seq(growing.next - 1);
        growing.work.records.push_returned(early);
        kept.catch_up(WorkNumber(1), None, Some(&outline()), &growing.work, None)
            .expect("the rounds are timed");
        assert_eq!(
            kept,
            whole(&growing.work, &outline()),
            "an entry placed before one read"
        );
        // Another version, on which an act carries the cell out.
        let mut other = outline();
        other.cells[0].agent = false;
        kept.catch_up(WorkNumber(1), Some("2"), Some(&other), &growing.work, None)
            .expect("the rounds are timed");
        assert_eq!(kept, whole(&growing.work, &other), "another version");
        assert_eq!(kept.agents, Served::default());
        // The records read through one more reading, which names the cell otherwise: a cell the version does not have.
        // The version is the same, and every list goes on as it was read.
        let at = growing.place(1_004);
        let reading = decide::Reading {
            cells: BTreeMap::from([("a".into(), "x".into())]),
            blocks: BTreeMap::new(),
        };
        growing.work.read(at, reading);
        kept.catch_up(WorkNumber(1), Some("2"), Some(&other), &growing.work, None)
            .expect("the rounds are timed");
        assert_eq!(kept, whole(&growing.work, &other), "one more reading");
        assert_eq!(kept, Rounds::default(), "no round is of a cell the version has");
        // A list that no longer goes on as it was read: the round read last is now at a later place, of a later time.
        let mut growing = Growing::default();
        let run = growing.start("a", 1_000);
        growing.begin(run, &[None], 1_001);
        kept.catch_up(WorkNumber(1), Some("1"), Some(&outline()), &growing.work, None)
            .expect("the rounds are timed");
        let at = growing.place(1_005);
        growing
            .work
            .records
            .change_in_place(|r| r.rounds.last_mut().expect("a round").at = at);
        kept.catch_up(WorkNumber(1), Some("1"), Some(&outline()), &growing.work, None)
            .expect("the rounds are timed");
        assert_eq!(kept, whole(&growing.work, &outline()), "a list that no longer goes on");
        assert_eq!(kept.agents.began, [Time(1_005)]);
    }

    // Microseconds, nothing run: in records the engine does not write, a round read before its run's start and the end of
    // a round read before the round began are each placed as a whole reading places them. Fails where a round read before
    // its run's start is left out, or an end read before its round is lost.
    #[test]
    fn a_round_read_before_its_start_and_an_end_before_its_round_are_placed_as_read_whole() {
        let mut growing = Growing::default();
        let mut kept = Rounds::default();
        let mut caught_up = |work: &Work, what: &str| {
            kept.catch_up(WorkNumber(1), None, Some(&outline()), work, None)
                .expect("the rounds are timed");
            let whole = Rounds::of(WorkNumber(1), Some(&outline()), work, None).expect("the rounds are timed");
            assert_eq!(kept, whole, "{what}");
            kept.agents.clone()
        };
        let run = RunId(1);
        let at = growing.place(1_000);
        growing.work.records.push_rounds(decide::Round { run, at });
        caught_up(&growing.work, "a round before its start");
        growing.start("a", 1_001);
        let placed = caught_up(&growing.work, "its start");
        assert_eq!(placed.open.len(), 1, "the round read before its start is placed");
        let at = growing.place(1_002);
        growing.work.records.push_returned(decide::Returned {
            run,
            at,
            ended: decide::Ending::CameBack,
            calls_line: None,
            failed: None,
        });
        let at = growing.place(1_003);
        growing.work.records.push_returned(decide::Returned {
            run,
            at,
            ended: decide::Ending::CameBack,
            calls_line: None,
            failed: None,
        });
        caught_up(&growing.work, "an end before its round began");
        growing.begin(run, &[None], 1_004);
        let placed = caught_up(&growing.work, "the round the end was read before");
        let ended: Vec<Option<Seq>> = (placed.open.values()).map(|r| r.end().map(|(_, at, _)| at)).collect();
        assert_eq!(ended, [Some(Seq(3)), Some(Seq(4))]);
    }

    // Microseconds, nothing run: one more round, its try and its end read as many entries of a work of a thousand rounds
    // as of a work of ten, as the driver catches the rounds up after each step. Fails where catching up reads the
    // work's records whole.
    #[test]
    fn one_more_round_reads_as_many_entries_of_a_long_history_as_of_a_short_one() {
        let read_for_one_more = |rounds: u64| {
            let mut growing = Growing::default();
            let run = growing.start("a", 1_000);
            for i in 0..rounds {
                let round = growing.begin(run, &[Some("p")], 1_000 + 2 * i);
                growing.end(run, round, Some(Back::HandedIn(Vec::new())), 1_001 + 2 * i);
            }
            let mut kept =
                Rounds::of(WorkNumber(1), Some(&outline()), &growing.work, None).expect("the rounds are timed");
            let round = growing.begin(run, &[Some("q")], 5_000);
            growing.end(run, round, Some(Back::HandedIn(Vec::new())), 5_001);
            let before = ENTRIES_READ.with(std::cell::Cell::get);
            kept.catch_up(WorkNumber(1), None, Some(&outline()), &growing.work, None)
                .expect("the rounds are timed");
            ENTRIES_READ.with(std::cell::Cell::get) - before
        };
        assert_eq!(read_for_one_more(10), 3, "a round, its try and its end");
        assert_eq!(read_for_one_more(1_000), 3);
    }
}
