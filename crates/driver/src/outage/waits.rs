//! The works whose rounds a wait every work shares still reads, and when the latest round came back under each account:
//! what is kept of each work as it changes, so that working out a wait reads no work whose failures are all over.

use std::collections::{BTreeMap, BTreeSet};

use decide::run::Failure;
use store::WorkNumber;
use work::Time;

use super::{Back, Rounds, Service, place_of};

/// Of one service, by the account, when the latest round of each work that came back under it began.
type Came = BTreeMap<Option<String>, BTreeSet<(Time, WorkNumber)>>;

/// What of [`Came`] one work put there, of one service.
type Put = Vec<(Option<String>, Time)>;

/// When each account's latest round came back, of each work, and the works whose rounds may still hold a wait or be
/// under way.
#[derive(Debug, Default)]
pub(crate) struct Waits {
    /// What came back, of each service.
    came: [Came; 2],
    /// What each work put there.
    of_work: BTreeMap<WorkNumber, [Put; 2]>,
    may: BTreeSet<WorkNumber>,
}

impl Waits {
    /// Takes in what the work of this number's rounds are now.
    pub(crate) fn update(&mut self, number: WorkNumber, rounds: &Rounds) {
        let now = [Service::Agents, Service::Host].map(|service| rounds.came(service));
        let was = self.of_work.get(&number);
        if was != Some(&now) {
            if let Some(was) = was {
                for (came, was) in self.came.iter_mut().zip(was) {
                    for (account, began) in was {
                        if let Some(works) = came.get_mut(account) {
                            works.remove(&(*began, number));
                            if works.is_empty() {
                                came.remove(account);
                            }
                        }
                    }
                }
            }
            for (came, now) in self.came.iter_mut().zip(&now) {
                for (account, began) in now {
                    came.entry(account.clone()).or_default().insert((*began, number));
                }
            }
            self.of_work.insert(number, now);
        }
        match rounds.may_stand() {
            true => self.may.insert(number),
            false => self.may.remove(&number),
        };
    }

    #[cfg(test)]
    pub(crate) fn remove(&mut self, number: WorkNumber) {
        self.update(number, &Rounds::default());
        self.of_work.remove(&number);
    }

    /// The works whose rounds a wait may read beside when the latest came back.
    pub(crate) fn may_stand(&self) -> &BTreeSet<WorkNumber> {
        &self.may
    }

    /// When the latest round that came back under each account of the service began, of any work.
    pub(crate) fn latest(&self, service: Service) -> Vec<(Option<&str>, Time)> {
        (self.came[place_of(service)].iter())
            .filter_map(|(account, works)| Some((account.as_deref(), works.last()?.0)))
            .collect()
    }
}

impl Rounds {
    /// Each account a round of the service came back under, with when the latest of them began.
    fn came(&self, service: Service) -> Put {
        (self.served(service).came.iter())
            .map(|(account, (began, _))| (account.clone(), *began))
            .collect()
    }

    /// Whether a wait may yet read more of these rounds than when the latest came back: a round is under way or was
    /// dropped, or one failed for a cause every work shares and no later round of its own work came back, under its
    /// account where it met a usage limit. A failure such a round is over stays over, as records are only added to.
    fn may_stand(&self) -> bool {
        [Service::Agents, Service::Host].into_iter().any(|service| {
            let served = self.served(service);
            served.open.values().any(|round| match &round.ended {
                None => true,
                Some((_, at, back)) => match back.as_deref() {
                    Some(Back::Failed { failure, .. }) if failure.shared() => {
                        !(served.came.iter()).any(|(account, (_, came_at))| {
                            came_at > at && (*failure != Failure::UsageLimit || *account == round.account)
                        })
                    }
                    _ => false,
                },
            })
        })
    }
}
