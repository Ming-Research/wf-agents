//! Current account limits, indexed by the rounds that met them and the rounds that end them.

use std::collections::{BTreeMap, BTreeSet};
use std::ops::{Bound, RangeBounds};

use decide::{Map, RunId, Seq, count_read, run::Failure};
use store::WorkNumber;
use work::{Back, Time};

use super::{LatestLimit, Limit, Rounds, Taken};

mod failures;
use failures::{Failures, Key};

type Place = (usize, usize);
type Recovery = (Option<Time>, Seq);
type FailureKey = (Time, WorkNumber, Place);
type Answers = BTreeSet<(WorkNumber, RunId, usize)>;

/// The parts of a work's rounds to update, or a request to replace its contribution.
#[derive(Clone, Debug, Default)]
pub(super) struct Changes {
    pub(super) anew: bool,
    pub(super) rounds: BTreeSet<Place>,
    pub(super) returned: BTreeSet<String>,
}

#[derive(Debug, Default)]
pub(crate) struct Limits {
    works: BTreeMap<WorkNumber, WorkLimits>,
    accounts: Map<String, AccountLimits>,
    /// When the account of each name was added last: a try begun before it ran under an account since removed.
    added: BTreeMap<String, Time>,
}

#[derive(Debug, Default)]
struct WorkLimits {
    accounts: BTreeMap<String, WorkAccount>,
    rounds: BTreeMap<Place, Evidence>,
}

#[derive(Debug, Default)]
struct WorkAccount {
    returned: Option<(Time, Seq)>,
    answered_times: BTreeSet<(Time, Place)>,
    answered_places: BTreeSet<(Seq, Place)>,
    failures: Failures,
    latest: Option<Key>,
}

#[derive(Debug, Default)]
struct AccountLimits {
    recovered: BTreeSet<(Time, WorkNumber)>,
    /// The latest eligible failure of each work, before applying the account's time cutoff.
    latest: Map<FailureKey, Option<Time>>,
}

#[derive(Debug, PartialEq, Eq)]
struct Evidence {
    account: String,
    answered: Option<(Time, Seq)>,
    failed: Option<(Time, Seq, Option<Time>)>,
}

impl Evidence {
    fn of(round: &Taken, answered: &Answers, added: &BTreeMap<String, Time>) -> Option<Self> {
        let account = round.account.as_ref()?;
        if added.get(account).is_some_and(|added| round.tried < *added) {
            return None;
        }
        let answered = answered
            .contains(&(round.work, round.run, round.number))
            .then_some((round.began, round.began_at));
        let failed = match round.end() {
            Some((
                time,
                at,
                Some(Back::Failed {
                    failure: Failure::UsageLimit,
                    resets,
                    ..
                }),
            )) => Some((time, at, *resets)),
            _ => None,
        };
        (answered.is_some() || failed.is_some()).then(|| Self {
            account: account.clone(),
            answered,
            failed,
        })
    }
}

impl WorkAccount {
    fn recovery(&self) -> Recovery {
        let (time, at) = self.returned.unzip();
        (
            time.max(self.answered_times.last().map(|&(time, _)| time)),
            // default: without a recovery every failure is eligible, including one at position zero.
            at.max(self.answered_places.last().map(|&(at, _)| at)).unwrap_or(Seq(0)),
        )
    }
}

impl AccountLimits {
    fn update_work(
        &mut self,
        number: WorkNumber,
        work: &mut WorkAccount,
        change: impl FnOnce(&mut WorkAccount) -> bool,
    ) {
        let (old_time, old_at) = work.recovery();
        let failures_changed = change(work);
        let (new_time, new_at) = work.recovery();
        if old_time != new_time {
            if let Some(time) = old_time {
                self.recovered.remove(&(time, number));
            }
            if let Some(time) = new_time {
                self.recovered.insert((time, number));
            }
        }
        if old_at == new_at && !failures_changed {
            return;
        }
        if let Some((time, place)) = work.latest.take() {
            self.latest.remove(&(time, number, place));
        }
        if let Some(((time, place), resets)) = work.failures.last(new_at) {
            self.latest.insert((time, number, place), resets);
            work.latest = Some((time, place));
        }
    }

    fn cutoff(&self, well: Option<Time>) -> Bound<Time> {
        let recovered = self.recovered.last().map(|&(time, _)| time);
        let recoveries = usize::from(recovered.is_some());
        count_read(recoveries);
        crate::fork_reads::record(|reads| {
            reads.searches += 1;
            reads.recoveries += recoveries;
        });
        match (recovered, well) {
            (_, Some(well)) if recovered.is_none_or(|recovered| recovered <= well) => Bound::Excluded(well),
            (Some(recovered), _) => Bound::Included(recovered),
            (None, _) => Bound::Unbounded,
        }
    }

    fn last(&self, cutoff: Bound<Time>) -> Option<LatestLimit> {
        crate::fork_reads::record(|reads| reads.searches += 1);
        let (&(met, ..), &resets) = self.latest.last_key_value()?;
        crate::fork_reads::record(|reads| reads.failures += 1);
        (cutoff, Bound::Unbounded)
            .contains(&met)
            .then_some(LatestLimit { met, resets })
    }

    fn contributing_works(&self, cutoff: Bound<Time>) -> impl Iterator<Item = WorkNumber> {
        let start = match cutoff {
            Bound::Included(time) => Bound::Included((time, WorkNumber(0), (0, 0))),
            Bound::Excluded(time) => Bound::Excluded((time, WorkNumber(u64::MAX), (usize::MAX, usize::MAX))),
            Bound::Unbounded => Bound::Unbounded,
        };
        self.latest
            .range((start, Bound::Unbounded))
            .map(|(&(_, work, _), _)| work)
    }

    fn change_round(
        &mut self,
        local: &mut WorkAccount,
        number: WorkNumber,
        place: Place,
        before: Option<&Evidence>,
        after: Option<&Evidence>,
    ) {
        let old_failure = before.and_then(|round| round.failed);
        let new_failure = after.and_then(|round| round.failed);
        let old_answer = before.and_then(|round| round.answered);
        let new_answer = after.and_then(|round| round.answered);
        self.update_work(number, local, |local| {
            if old_answer != new_answer {
                if let Some((time, at)) = old_answer {
                    local.answered_times.remove(&(time, place));
                    local.answered_places.remove(&(at, place));
                }
                if let Some((time, at)) = new_answer {
                    local.answered_times.insert((time, place));
                    local.answered_places.insert((at, place));
                }
            }
            if old_failure == new_failure {
                return false;
            }
            if let Some((time, ..)) = old_failure {
                local.failures.remove((time, place));
            }
            if let Some((time, at, resets)) = new_failure {
                local.failures.insert((time, place), at, resets);
            }
            true
        });
    }
}

impl Limits {
    /// Takes it that the account of this name was added at this time: what a try begun before it says of the name's
    /// limit is read as the removed account's. What is indexed already stays: it ended before this, and a read of the
    /// limit leaves it out by the same time.
    pub(crate) fn added(&mut self, name: &str, at: Time) {
        self.added.insert(name.to_string(), at);
    }

    /// When the account of this name was added last; none where none of the name was ever added.
    pub(crate) fn added_at(&self, name: &str) -> Option<Time> {
        self.added.get(name).copied()
    }

    /// Updates the changed evidence from one work, replacing its contribution when its rounds were read again.
    pub(crate) fn update(&mut self, number: WorkNumber, rounds: &mut Rounds, answered: &Answers) {
        let changes = std::mem::take(&mut rounds.limit_changes);
        crate::fork_reads::record(|reads| reads.maintenance += changes.rounds.len() + changes.returned.len());
        if changes.anew {
            self.replace(number, rounds, answered);
            return;
        }
        for name in changes.returned {
            if let Some(&returned) = rounds.agents.came.get(&Some(name.clone())) {
                self.returned(number, name, returned);
            }
        }
        for place in changes.rounds {
            self.round(number, place, rounds, answered);
        }
    }

    pub(crate) fn replace(&mut self, number: WorkNumber, rounds: &mut Rounds, answered: &Answers) {
        crate::fork_reads::record(|reads| reads.maintenance += 1);
        self.remove(number);
        rounds.limit_changes = Changes::default();
        for (name, &returned) in &rounds.agents.came {
            if let Some(name) = name {
                self.returned(number, name.clone(), returned);
            }
        }
        for (&place, _) in rounds.agents.open_rounds() {
            self.round(number, place, rounds, answered);
        }
    }

    pub(crate) fn answered(
        &mut self,
        number: WorkNumber,
        run: RunId,
        round: usize,
        rounds: &Rounds,
        answered: &Answers,
    ) {
        if let Some(read) = rounds.read.runs.get(&run) {
            for &(start, agent) in &read.starts {
                if agent {
                    self.round(number, (start, round), rounds, answered);
                }
            }
        }
    }

    pub(crate) fn remove(&mut self, number: WorkNumber) {
        let Some(work) = self.works.remove(&number) else {
            return;
        };
        for (name, account) in work.accounts {
            let kept = self.accounts.get_mut(&name).expect("the account has a limit index");
            let (time, _) = account.recovery();
            if let Some(time) = time {
                kept.recovered.remove(&(time, number));
            }
            if let Some((time, place)) = account.latest {
                kept.latest.remove(&(time, number, place));
            }
        }
    }

    fn returned(&mut self, number: WorkNumber, name: String, returned: (Time, Seq)) {
        let account = self.accounts.entry(name.clone()).or_default();
        let work = self.works.entry(number).or_default().accounts.entry(name).or_default();
        account.update_work(number, work, |work| {
            work.returned = Some(returned);
            false
        });
    }

    fn round(&mut self, number: WorkNumber, place: Place, rounds: &Rounds, answered: &Answers) {
        let evidence = rounds
            .agents
            .open
            .get(&place)
            .and_then(|round| Evidence::of(round, answered, &self.added));
        count_read(1);
        let work = if evidence.is_some() {
            self.works.entry(number).or_default()
        } else {
            let Some(work) = self.works.get_mut(&number) else {
                return;
            };
            work
        };
        if work.rounds.get(&place) == evidence.as_ref() {
            return;
        }
        let mut before = work.rounds.remove(&place);
        if let Some(previous) = &before
            && evidence.as_ref().is_none_or(|after| after.account != previous.account)
        {
            let account = self
                .accounts
                .get_mut(&previous.account)
                .expect("the account has a limit index");
            let local = work
                .accounts
                .get_mut(&previous.account)
                .expect("the work has the account");
            account.change_round(local, number, place, Some(previous), None);
            before = None;
        }
        if let Some(evidence) = evidence {
            let account = self.accounts.entry(evidence.account.clone()).or_default();
            let local = work.accounts.entry(evidence.account.clone()).or_default();
            account.change_round(local, number, place, before.as_ref(), Some(&evidence));
            work.rounds.insert(place, evidence);
        }
    }

    fn account(&self, name: &str) -> Option<&AccountLimits> {
        crate::fork_reads::record(|reads| reads.searches += 1);
        self.accounts.get(name)
    }

    pub(crate) fn latest(&self, name: &str, well: Option<Time>) -> Option<LatestLimit> {
        let account = self.account(name)?;
        account.last(account.cutoff(well))
    }

    pub(crate) fn get(&self, name: &str, well: Option<Time>) -> Option<Limit> {
        let account = self.account(name)?;
        let cutoff = account.cutoff(well);
        let LatestLimit { met, resets } = account.last(cutoff)?;
        let since = account
            .contributing_works(cutoff)
            .map(|work| {
                let local = &self.works[&work].accounts[name];
                local
                    .failures
                    .first(local.recovery().1, cutoff)
                    .expect("the latest failure of this work is eligible")
            })
            .min()
            .expect("the account has an eligible failure");
        Some(Limit { since, met, resets })
    }

    pub(crate) fn names(&self) -> impl Iterator<Item = &str> {
        self.accounts.keys().map(String::as_str)
    }
}
