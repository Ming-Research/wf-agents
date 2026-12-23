//! The most a work may spend: the installation's budget of a work, with what each letting-on of it allows beyond that.
//! A work whose flow has no cell that ends it has no budget, and waits for none of its spend or its time (decision
//! a-work-that-never-ends-is-held-to-no-budget): an item over its budget stops alone, while the architect stopped stops
//! the whole project; its project's root card shows what it spent over the last 24 hours instead.
//!
//! A work whose rounds, keep-warm pings and forks have spent more than it may waits for the owner as its round ends (crate
//! `carry`). Held to its budget alone, such a work ended the round after each letting-on over the budget too and was
//! paused again, so a letting-on bought one round and no more; so each letting-on of a work the engine paused for its
//! budget allows it [`Budget::let_on`] beyond what it had spent by then. Counted beyond the bar it was paused at
//! instead, a round that spent more than the allowance left the work over its new bar the moment it was let on, and it
//! was paused again at the end of its next round.
//!
//! The bar a work is held to is worked out from its records, nothing of it being stored (principle
//! `state-from-records`): the pauses in order, a pause of the engine's where the work had spent more than it then
//! might being the one for the budget. That tells it from a pause of the owner's, and from a pause of a round that
//! failed while the work was under its bar, neither of which allows anything more.

use decide::{Pauser, RunId, Seq};
use work::Work;

/// The most a work may spend, as the installation sets it, in millionths of a dollar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Budget {
    /// The budget of a work, `agents.work_budget_usd`.
    pub work: u64,
    /// What each letting-on of a work the engine paused for its budget allows it beyond its budget,
    /// `agents.let_on_allowance_usd`.
    pub let_on: u64,
}

impl Budget {
    /// The most the work may spend now: its budget, until the owner lets it on after the engine paused it for
    /// spending more than it may; from then, what it had spent by that letting-on and the allowance more.
    pub fn bar(&self, work: &Work) -> u64 {
        let mut bar = self.work;
        // Whether the pause that holds the work now is the engine's for the budget: the letting-on that lifts such a
        // pause, and only such a one, allows the allowance more.
        let mut for_the_budget = false;
        for pause in &work.records.pauses {
            match pause.paused {
                true => {
                    for_the_budget =
                        pause.by == Pauser::Engine && pause.batch.is_none() && spent_by(work, pause.at).usd_micros > bar
                }
                false => {
                    if for_the_budget {
                        bar = spent_by(work, pause.at).usd_micros.saturating_add(self.let_on);
                    }
                    for_the_budget = false;
                }
            }
        }
        bar
    }
}

/// What a work spent: its cost in millionths of a dollar, and whether some of what it spent is not known, so that it
/// spent more than the cost says.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Cost {
    pub usd_micros: u64,
    pub unpriced: bool,
}

/// What the work has spent in all its life: what [`spent_by`] counts to the end of its records. The budget's bar is
/// held against it, and whoever tells what works spend reads it here, so that there is one count of it.
pub fn spent(work: &Work) -> Cost {
    spent_by(work, Seq(u64::MAX))
}

/// What the work had spent by this place: every round of it that had begun by then, with every keep-warm ping of it and
/// every fork it pays for that had ended, which count in its spend as its rounds do. The rounds are counted from where
/// each began, not from where it ended: the engine records the pause of a work before the return of the round whose end
/// pauses it (crate `service`), so the round that took the work over what it might spend ends after that pause, and
/// counted from its end it would be left out of what the pause was for.
fn spent_by(work: &Work, at: Seq) -> Cost {
    let r = &work.records;
    let mut counted: Vec<RunId> = Vec::new();
    let mut cost = Cost::default();
    for round in &r.rounds {
        counted.push(round.run);
        let k = counted.iter().filter(|x| **x == round.run).count();
        if round.at < at {
            // A round that began and has no spend entry yet has taken nothing known, and an unreadable cost is marked
            // unpriced on the Spent itself.
            if let Some(took) = work.spent.get(&(round.run, k)).map(|spent| spent.took) {
                cost.usd_micros += took.usd_micros;
                cost.unpriced |= took.unpriced;
            }
        }
    }
    for call in (work.spent_beside_rounds().into_iter()).filter(|call| call.at <= at) {
        cost.usd_micros += call.spent.took.usd_micros;
        cost.unpriced |= call.spent.took.unpriced;
    }
    cost
}

#[cfg(test)]
mod tests {
    use decide::{Pause, Returned, Round};
    use work::{Forked, Pinged, Spent, Took};

    use super::*;

    /// A work whose rounds, of one run, ended at these places having spent this much in millionths of a dollar, and
    /// which was paused or let on at these places: by whom, and whether it was a pause.
    fn work(rounds: &[(u64, u64)], pauses: &[(u64, Pauser, bool)]) -> Work {
        work_priced(rounds, pauses, true)
    }

    /// A work as [`work`] makes it, where the price of each round is known or is not.
    fn work_priced(rounds: &[(u64, u64)], pauses: &[(u64, Pauser, bool)], priced: bool) -> Work {
        let mut work = Work::default();
        let run = RunId(1);
        for (number, (at, usd)) in rounds.iter().enumerate() {
            work.records.push_rounds(Round { run, at: Seq(at - 1) });
            work.records.push_returned(Returned {
                run,
                at: Seq(*at),
                ended: decide::Ending::CameBack,
                calls_line: None,
                failed: None,
            });
            let spent = Spent {
                took: Took {
                    usd_micros: *usd,
                    unpriced: !priced,
                    ..Took::NOTHING
                },
                ..Spent::NOTHING
            };
            work.spent.insert((run, number + 1), spent);
        }
        for (at, by, paused) in pauses {
            work.records.push_pauses(Pause {
                paused: *paused,
                at: Seq(*at),
                by: *by,
                why: None,
                waits_for: Vec::new(),
                batch: None,
                waits_on_owner: false,
            });
        }
        work
    }

    // Tokens not all known leave the cost as it is told: only a cost not known is said of the work's spend, which the
    // engine pauses a work for. Fails where the two marks are one.
    #[test]
    fn a_round_whose_tokens_are_not_all_known_leaves_the_cost_known() {
        let mut work = Work::default();
        work.records.push_rounds(Round {
            run: RunId(1),
            at: Seq(9),
        });
        let spent_of_it = Spent {
            took: Took {
                usd_micros: 600_000,
                uncounted: true,
                ..Took::NOTHING
            },
            ..Spent::NOTHING
        };
        work.spent.insert((RunId(1), 1), spent_of_it);
        assert_eq!(
            spent(&work),
            Cost {
                usd_micros: 600_000,
                unpriced: false
            }
        );
    }

    /// A budget of a dollar, where each letting-on of a work the engine paused for it allows fifty cents more.
    const BUDGET: Budget = Budget {
        work: 1_000_000,
        let_on: 500_000,
    };

    #[test]
    fn a_work_with_no_pause_of_the_engines_for_its_budget_is_held_to_its_budget() {
        let rounds = [(10, 600_000), (20, 600_000)];
        assert_eq!(BUDGET.bar(&work(&rounds, &[])), 1_000_000, "never paused");
        // A work added paused by the owner, let on with nothing spent yet, and one the owner paused and let on again
        // over its budget: neither letting-on is after a pause of the engine's.
        let owners = [(1, Pauser::Person, true), (2, Pauser::Person, false)];
        assert_eq!(BUDGET.bar(&work(&rounds, &owners)), 1_000_000);
        let later = [(25, Pauser::Person, true), (26, Pauser::Person, false)];
        assert_eq!(BUDGET.bar(&work(&rounds, &later)), 1_000_000);
        // A pause of the engine's where the work had spent no more than it might, as of a round that failed: the
        // letting-on after it allows nothing more.
        let failed = [(15, Pauser::Engine, true), (16, Pauser::Person, false)];
        assert_eq!(BUDGET.bar(&work(&rounds, &failed)), 1_000_000, "$0.60 of its dollar");
    }

    #[test]
    fn each_letting_on_after_a_pause_of_the_engines_for_the_budget_allows_the_allowance_beyond_what_was_spent() {
        // Two rounds of sixty cents, then two of thirty, with the engine pausing the work as one took it over what it
        // then might spend and the owner letting it on after.
        let rounds = [(10, 600_000), (20, 600_000), (30, 300_000), (40, 300_000)];
        let once = [(21, Pauser::Engine, true), (22, Pauser::Person, false)];
        assert_eq!(
            BUDGET.bar(&work(&rounds, &once)),
            1_700_000,
            "$1.20 spent, and fifty cents more"
        );
        // Its third round, at thirty cents, leaves it under the $1.70 it may now spend, and its fourth takes it over.
        let under = [
            once[0],
            once[1],
            (31, Pauser::Engine, true),
            (32, Pauser::Person, false),
        ];
        assert_eq!(
            BUDGET.bar(&work(&rounds, &under)),
            1_700_000,
            "$1.50 of its $1.70: no pause for the budget"
        );
        let twice = [
            once[0],
            once[1],
            (41, Pauser::Engine, true),
            (42, Pauser::Person, false),
        ];
        assert_eq!(
            BUDGET.bar(&work(&rounds, &twice)),
            2_300_000,
            "$1.80 of its $1.70, and fifty cents more"
        );
        // Its pause holding, the bar is the one the pause was judged by: the letting-on that lifts it raises it.
        let holding = [once[0], once[1], (41, Pauser::Engine, true)];
        assert_eq!(BUDGET.bar(&work(&rounds, &holding)), 1_700_000);
    }

    #[test]
    fn a_letting_on_after_a_round_that_spent_more_than_the_allowance_leaves_the_work_room_to_go_on() {
        // A round of a dollar and a half takes the work from sixty cents to $2.10, past its dollar by more than the
        // fifty cents a letting-on allows. Counted from the bar it was paused at, the work would still be over its
        // new bar as it was let on, and paused again at the end of its next round.
        let rounds = [(10, 600_000), (20, 1_500_000)];
        let paused = [(21, Pauser::Engine, true), (22, Pauser::Person, false)];
        let bar = BUDGET.bar(&work(&rounds, &paused));
        assert_eq!(bar, 2_600_000, "$2.10 spent, and fifty cents more");
        assert!(bar > 2_100_000, "room to go on");
    }

    #[test]
    fn the_engines_pause_in_a_batch_is_no_pause_for_the_budget_and_its_letting_on_allows_nothing() {
        // The work spent $1.20 of its dollar as it went on, and the engine paused it with every work as it started:
        // Start all after it, in records kept before the running scope, is no letting-on of a work the engine paused
        // for spending more than it may.
        let rounds = [(10, 600_000), (20, 600_000)];
        let mut batch = work(&rounds, &[(21, Pauser::Engine, true), (22, Pauser::Person, false)]);
        assert_eq!(
            BUDGET.bar(&batch),
            1_700_000,
            "paused for the budget, it is allowed fifty cents more"
        );
        batch.records.change_in_place(|r| r.pauses[0].batch = Some(1));
        assert_eq!(BUDGET.bar(&batch), 1_000_000);
    }

    #[test]
    fn the_round_whose_end_pauses_the_work_counts_in_what_it_had_spent_at_that_pause() {
        // The engine records the pause of a work before the return of the round whose end pauses it, so that round's
        // spend is recorded after the pause: counted from where the round began, it is what the pause was for.
        let mut work = Work::default();
        let run = RunId(1);
        let pause = |paused, at, by| Pause {
            paused,
            at: Seq(at),
            by,
            why: None,
            waits_for: Vec::new(),
            batch: None,
            waits_on_owner: false,
        };
        work.records.push_rounds(Round { run, at: Seq(1) });
        work.records.push_pauses(pause(true, 2, Pauser::Engine));
        work.records.push_returned(Returned {
            run,
            at: Seq(3),
            ended: decide::Ending::CameBack,
            calls_line: None,
            failed: None,
        });
        work.spent.insert(
            (run, 1),
            Spent {
                took: Took {
                    usd_micros: 1_200_000,
                    ..Took::NOTHING
                },
                ..Spent::NOTHING
            },
        );
        assert_eq!(BUDGET.bar(&work), 1_000_000, "its pause holding");
        work.records.push_pauses(pause(false, 4, Pauser::Person));
        assert_eq!(BUDGET.bar(&work), 1_700_000, "$1.20 spent, and fifty cents more");
    }

    #[test]
    fn a_keep_warm_ping_counts_in_what_the_work_had_spent_at_a_pause() {
        // One round of ninety cents and a ping of twenty: the engine paused the work as the ping ended, over its
        // dollar, and the letting-on after allows fifty cents beyond the $1.10 spent.
        let mut work = work(
            &[(10, 900_000)],
            &[(21, Pauser::Engine, true), (22, Pauser::Person, false)],
        );
        work.pinged.push(Pinged {
            at: Seq(20),
            line: "engineer".to_string(),
            session: 0,
            spent: Spent {
                took: Took {
                    usd_micros: 200_000,
                    ..Took::NOTHING
                },
                ..Spent::NOTHING
            },
            failed: None,
            on: None,
        });
        assert_eq!(BUDGET.bar(&work), 1_600_000);
    }

    #[test]
    fn a_fork_counts_in_what_the_work_had_spent_at_a_pause_as_a_ping_does() {
        // The same work as with the ping, a fork of twenty cents at the place the ping was at: the same bar, and none
        // for a fork that ended after the pause.
        let mut work = work(
            &[(10, 900_000)],
            &[(21, Pauser::Engine, true), (22, Pauser::Person, false)],
        );
        let fork = |at, usd_micros| Forked {
            payer: None,
            reading: None,
            at: Seq(at),
            run: RunId(1),
            round: 1,
            took: Took {
                usd_micros,
                ..Took::NOTHING
            },
            on: None,
        };
        work.forked.push(fork(20, 200_000));
        assert_eq!(BUDGET.bar(&work), 1_600_000);
        // A fork of this work that another work pays for is no part of it, and one this work paid for is.
        work.forked.push(Forked {
            payer: Some(2),
            ..fork(20, 500_000)
        });
        assert_eq!(BUDGET.bar(&work), 1_600_000);
        work.paid.push(work::ForkPaid {
            at: Seq(20),
            of: 2,
            run: RunId(1),
            round: 1,
            took: fork(20, 200_000).took,
            on: None,
        });
        assert_eq!(BUDGET.bar(&work), 1_800_000);
        work.forked.push(fork(30, 700_000));
        assert_eq!(
            BUDGET.bar(&work),
            1_800_000,
            "a fork after the letting-on is not in what had been spent"
        );
    }

    #[test]
    fn the_spend_of_a_work_is_all_its_rounds_pings_and_forks_and_says_where_some_of_it_is_not_known() {
        // A round whose price is not known says so on its own, with no ping or fork beside it.
        let unknown = work_priced(&[(10, 600_000)], &[], false);
        assert_eq!(
            spent(&unknown),
            Cost {
                usd_micros: 600_000,
                unpriced: true
            },
            "a round's unknown price is said"
        );
        let mut work = work(&[(10, 600_000), (20, 300_000)], &[]);
        assert_eq!(
            spent(&work),
            Cost {
                usd_micros: 900_000,
                unpriced: false
            }
        );
        work.pinged.push(Pinged {
            at: Seq(30),
            line: "engineer".to_string(),
            session: 0,
            spent: Spent {
                took: Took {
                    usd_micros: 100_000,
                    unpriced: true,
                    ..Took::NOTHING
                },
                ..Spent::NOTHING
            },
            failed: None,
            on: None,
        });
        work.forked.push(Forked {
            payer: None,
            reading: None,
            at: Seq(40),
            run: RunId(1),
            round: 1,
            took: Took {
                usd_micros: 50_000,
                ..Took::NOTHING
            },
            on: None,
        });
        assert_eq!(
            spent(&work),
            Cost {
                usd_micros: 1_050_000,
                unpriced: true
            },
            "the ping and the fork count, and the ping's unknown price is said"
        );
        // The bar is held against the same count: a pause after the ping was judged by what it had spent by then.
        assert_eq!(spent_by(&work, Seq(35)).usd_micros, 1_000_000);
    }
}
