//! The turn of a project to check and merge, as the driver reads it from the records of the project's works (decision
//! `one-work-checks-and-merges-at-a-time`).
//!
//! The deciding code says, of one work's records as they are, whether its walk stands where a hold of the turn goes on
//! and whether it comes to a cell that takes the turn ([`decide::keeps_turn`], [`decide::comes_to_turn`]). A work holds
//! the turn from the moment a round of such a cell of it began, for as long as its walk keeps it at every moment after,
//! at such cells or at an act of the engine's own;
//! once it lets go, it holds the turn again only from its next round of such a cell, which begins only where the turn
//! is given to it, so that no two works of a project hold the turn at once. A work that comes to such a cell and does
//! not hold the turn wants it. The driver alone sees every work, so it alone says whose turn it is in a project: the
//! work that holds it; or, where none does, the one that has wanted it longest, the lower number first where two began
//! to want it at one time. A work that its own pause holds is passed over, and keeps the place it has wanted the turn
//! from, a pause of its own not breaking the stretch it has wanted it.
//!
//! Nothing here is kept beside the records: how a work stands is worked out again each time the work grows, and each
//! stretch it held or wanted the turn, from the moments at which something happened to it, so that a driver opened on
//! the store gives the same turn as the driver that ran. The one reading of whose turn it is and since when a work has
//! wanted it ([`standing_of`]) is what the walk, what holds a run back, the page and the bars of the project's works
//! take ([`crate::time`]), kept as the work ends.

use decide::{Flow, RunId, TurnWait, comes_to_turn_before, keeps_turn_before, pause_before};
use store::WorkNumber;
use work::{Stand, Time, TurnSpan, Work};

/// How a work stands as to the turn of its project, from the stretches of its records.
#[derive(Clone, Debug, Default)]
pub(crate) struct Turned {
    /// Whether the work is going on: one that is not, or that no flow decides, holds and wants nothing now.
    going: bool,
    /// Each stretch the work held the turn or wanted it, in order, the one it stands in now open: from the time of the
    /// moment after which it stood so to the time of the moment after which it did not. A stretch of wanting is not
    /// broken by the work's own pause, which it marks ([`Stand::Wants`]): the place a work has in the queue is kept
    /// whether or not the pause lets another work have the turn before it.
    pub spans: Vec<TurnSpan>,
    /// How many of the work's moments `spans` are worked out for.
    seen: usize,
}

/// How a work stood as to the turn at a time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Stood {
    /// It held the turn, from this time.
    Holds { from: Time },
    /// It wanted the turn, since this time, and its own pause held it or not.
    Wants { since: Time, passed_over: bool },
}

impl Turned {
    /// Works out again how the work stands, as it grew: each moment added since is decided once, and what is decided of
    /// the records now. A work that is not going on, or that no flow decides, holds and wants nothing now.
    pub fn update(&mut self, flow: &Flow, work: &Work, going: bool) {
        let r = &work.records;
        let moments = &work.moments;
        if self.seen > moments.len() {
            *self = Turned::default();
        }
        // The rounds of cells that take the turn that began in the moments to decide: those from the first such
        // moment's place on, or every one where the first moment of all is among them; each run's cell as the index
        // kept of the records finds it.
        let from = moments.get(self.seen).filter(|_| self.seen > 0).map(|m| m.from);
        let new_rounds = match from {
            Some(from) => r.rounds.since(from, |round| round.at),
            None if self.seen < moments.len() => r.rounds.as_slice(),
            None => &[],
        };
        let takes_turn =
            |run: RunId| (r.started_of(run)).is_some_and(|s| flow.place(&s.cell).is_some_and(|i| flow.cells()[i].turn));
        let rounds: Vec<_> = new_rounds.iter().filter(|round| takes_turn(round.run)).collect();
        for k in self.seen..moments.len() {
            // The records as they stood before the next moment, read through the index kept of them with no copy; the
            // last moment has no next, so the records as they are decide it.
            let after = moments.get(k + 1).map(|next| next.from);
            // A hold begins with a round of a cell that takes the turn that began in this moment, and goes on from the
            // moment before while the walk keeps it.
            let began = (rounds.iter())
                .any(|round| (k == 0 || round.at >= moments[k].from) && after.is_none_or(|after| round.at < after));
            let open = self.spans.last().filter(|span| span.until.is_none());
            let holding = open.is_some_and(|span| span.stand == Stand::Holds);
            let held = (holding || began) && keeps_turn_before(flow, r, after);
            // Not before the time the work last came to stand otherwise: the clock may be set back between two moments, and
            // the stretches stay in order and do not touch, which [`stood`] finds one by halving them by.
            // default: a stretch still open is read as ending where it began, so the next one cannot begin before it.
            let floor = self.spans.last().map(|span| span.until.unwrap_or(span.from));
            // default: where the work has no stretch before, nothing bounds the time, and the moment's own time stands.
            let at = floor.map_or(moments[k].at, |floor| moments[k].at.max(floor));
            // Since when the work has wanted the turn without a break, where it did at the moment before.
            let wanted = open.and_then(|span| match span.stand {
                Stand::Wants { since, .. } => Some(since),
                Stand::Holds => None,
            });
            let stand = if held {
                Some(Stand::Holds)
            } else if comes_to_turn_before(flow, r, after) {
                Some(Stand::Wants {
                    // default: a work that did not want the turn at the moment before comes to want it now.
                    since: wanted.unwrap_or(at),
                    passed_over: pause_before(r, after).is_some(),
                })
            } else {
                None
            };
            if open.map(|span| span.stand) != stand {
                // A stretch that began at this very time lasted no time and is taken back, so that no stretch is empty
                // (the engine pauses the works going on as it opens and lets them on at the same time); the stretch
                // before it, where it ended now and stood as the work does now, goes on.
                if self
                    .spans
                    .last()
                    .is_some_and(|span| span.until.is_none() && span.from == at)
                {
                    self.spans.pop();
                } else if let Some(last) = self.spans.last_mut().filter(|span| span.until.is_none()) {
                    last.until = Some(at);
                }
                if let Some(stand) = stand {
                    match (self.spans.last_mut()).filter(|span| span.until == Some(at) && span.stand == stand) {
                        Some(before) => before.until = None,
                        None => self.spans.push(TurnSpan {
                            from: at,
                            until: None,
                            stand,
                        }),
                    }
                }
            }
        }
        self.seen = moments.len();
        self.going = going;
    }

    /// Says the work holds and wants nothing, as a work that no flow decides now does.
    pub fn clear(&mut self) {
        *self = Turned::default();
    }

    /// How the work stands now: none where it is not going on, or stands neither holding nor wanting the turn.
    pub fn now(&self) -> Option<Stood> {
        self.going.then(|| stood(&self.spans, None)).flatten()
    }
}

/// The stretches in order and not overlapping, as [`stood`] needs them, which those made by [`Turned::update`] are: of
/// those kept as a work ended before they were made so, a stretch that began before the one before it ended is moved to
/// begin when that ended, and one that ended before it began ends where it began.
pub(crate) fn in_order(spans: Vec<TurnSpan>) -> Vec<TurnSpan> {
    let mut floor: Option<Time> = None;
    spans
        .into_iter()
        .map(|mut span| {
            if let Some(floor) = floor {
                span.from = span.from.max(floor);
            }
            span.until = span.until.map(|until| until.max(span.from));
            // default: a stretch still open is read as ending where it began, so the next one cannot begin before it.
            floor = Some(span.until.unwrap_or(span.from));
            span
        })
        .collect()
}

/// How a work stood as to the turn at a time, from its stretches in order, which do not overlap; at the stretch still
/// open where no time is given.
pub(crate) fn stood(spans: &[TurnSpan], at: Option<Time>) -> Option<Stood> {
    let span = match at {
        None => spans.last().filter(|span| span.until.is_none()),
        Some(at) => {
            let after = spans.partition_point(|span| span.from <= at);
            after
                .checked_sub(1)
                .map(|last| &spans[last])
                .filter(|span| span.until.is_none_or(|until| at < until))
        }
    }?;
    Some(match span.stand {
        Stand::Holds => Stood::Holds { from: span.from },
        Stand::Wants { since, passed_over } => Stood::Wants { since, passed_over },
    })
}

/// Whose turn it is to check and merge in a project, from how its works stand: the work that holds it, the one that
/// began to hold it first where more than one does, as records kept before one work alone could hold it can say; else
/// the one that has wanted it longest, the lower number first where two began to want it at one time, a work that its
/// own pause holds passed over. None where no work holds or wants it.
pub(crate) fn whose(works: impl IntoIterator<Item = (WorkNumber, Option<Stood>)>) -> Option<WorkNumber> {
    let works: Vec<(WorkNumber, Stood)> = works
        .into_iter()
        .filter_map(|(number, stood)| Some((number, stood?)))
        .collect();
    let holder = (works.iter())
        .filter_map(|(number, stood)| match stood {
            Stood::Holds { from } => Some((*from, *number)),
            Stood::Wants { .. } => None,
        })
        .min();
    let next = || {
        (works.iter())
            .filter_map(|(number, stood)| match stood {
                Stood::Wants {
                    since,
                    passed_over: false,
                } => Some((*since, *number)),
                _ => None,
            })
            .min()
    };
    holder.or_else(next).map(|(_, number)| number)
}

/// What keeps the work from the turn, where `whose` is the work that has it in the work's project: that work and since
/// when the work has wanted the turn; none where the turn is the work's, or none has it, or the work stands neither
/// holding nor wanting it, which the walk of the records the work stands on does not bring to a cell that takes it. The
/// one reading of both that the walk, what holds a work back, the page and the bar of a work all take.
///
/// Where the walk is asked of records one thing ahead of how the work stands, a thing taken at `coming`, a work that
/// stands neither holding nor wanting is one that thing brings to a cell that takes the turn: it wants it from then.
pub(crate) fn standing_of(
    whose: Option<WorkNumber>,
    work: WorkNumber,
    stood: Option<Stood>,
    coming: Option<Time>,
) -> Option<TurnWait> {
    let holder = whose.filter(|holder| *holder != work)?;
    let since = match stood {
        Some(Stood::Wants { since, .. }) => since,
        // A work that holds the turn where another that began to hold it first holds it too, as records kept before one
        // work alone could hold it can say, has waited since its hold began.
        Some(Stood::Holds { from }) => from,
        None => coming?,
    };
    Some(TurnWait {
        holder: holder.0,
        since: since.0,
    })
}

/// What keeps the work from the turn at a time ([`standing_of`]), from the stretches of each work of its project, its
/// own among them.
pub(crate) fn standing_at<'a>(
    works: impl IntoIterator<Item = (WorkNumber, &'a [TurnSpan])>,
    at: Time,
    work: WorkNumber,
) -> Option<TurnWait> {
    let mut mine = None;
    let stands: Vec<(WorkNumber, Option<Stood>)> = (works.into_iter())
        .map(|(number, spans)| {
            let stood = stood(spans, Some(at));
            if number == work {
                mine = stood;
            }
            (number, stood)
        })
        .collect();
    standing_of(whose(stands), work, mine, None)
}

#[cfg(test)]
mod tests {
    //! Whose turn it is as the works stand, and that a work held at fault by the driver has none.

    use std::sync::Arc;

    use decide::Outsider;
    use engine::Event;
    use flow::{Compiled, Has, Source, compile};
    use store::{First, Item, ItemNumber, WorkHead};

    use super::*;
    use crate::{Held, On, Standing};

    /// A writer, which takes the turn, that the owner's request runs, and the merge.
    fn flow() -> Compiled {
        let text = r#"
            name = "small"
            order = ["write", "merge"]
            [limits]
            runs = 3
            returns = 2
            calls = 3
        "#;
        let write = "title = \"Write\"\nkind = \"agent\"\neffort = \"high\"\nline = \"main\"\ntask = \"Write.\"\n\
                     takes_turn = true\nwatches = [\"request\"]\noutputs = [\"text\"]\n[kinds]\nrequest = \"last_and_latest\"\n";
        let merge =
            "title = \"Merge\"\nkind = \"engine\"\nact = \"merge\"\nwatches = [\"text\"]\noutputs = [\"merged\"]\n";
        let source = Source {
            flow: text.to_string(),
            cells: [("write", write), ("merge", merge)]
                .iter()
                .map(|(id, text)| (id.to_string(), text.to_string()))
                .collect(),
            files: test_support::texts(&[
                (&flow::waits_file(), include_str!("../../../flow/agents/waits.toml")),
                (
                    &flow::act_file("merge"),
                    include_str!("../../../flow/agents/acts/merge.toml"),
                ),
                ("lines/main.toml", ""),
                ("blocks/request.toml", "from = \"owner\"\n"),
                ("blocks/text.toml", ""),
                ("blocks/merged.toml", "shown = true\n"),
            ]),
        };
        let has = Has {
            acts: ["merge".to_string()].into(),
            ..Has::default()
        };
        compile(&source, &has).expect("the definition compiles")
    }

    /// A work whose writer's round, a cell that takes the turn, is under way, held on the flow as the driver holds it.
    fn holding() -> Held {
        let flow = flow();
        let mut work = Work::default();
        let wrote = Event::Wrote {
            block: "request".into(),
            by: Outsider::Person,
            content: "Greet.".to_string(),
            matters: true,
            value: None,
        };
        engine::handle(&flow, &mut work, Time(1000).into(), wrote).expect("the request is taken");
        let head = WorkHead {
            number: WorkNumber(1),
            item: ItemNumber(1),
            flow: "small".to_string(),
            added: Time(0),
        };
        let first = First {
            title: "Greet".to_string(),
            level: None,
            project: None,
            depends_on: Vec::new(),
            tags: Vec::new(),
            continues: None,
        };
        let item = Item::new(ItemNumber(1), Time(0), first, Vec::new());
        let on = On::installed_flow(&flow);
        Held::new(head, item, Arc::new(flow), on, Vec::new(), work, (None, None)).expect("the held work is made")
    }

    // A work the driver holds at fault, as it does where the deciding code goes round on its records without end, is
    // decided no more: it holds no turn and wants none, so the turn goes to the work that waits for it and not on
    // standing with a work that does nothing. Fails where the hold it had before stays.
    #[test]
    fn a_work_held_at_fault_holds_the_turn_no_more_and_wants_none() {
        let mut held = holding();
        assert!(
            matches!(held.turned.now(), Some(Stood::Holds { .. })),
            "its round of a cell that takes the turn is under way"
        );
        let waiting = Turned {
            going: true,
            spans: vec![TurnSpan {
                from: Time(500),
                until: None,
                stand: Stand::Wants {
                    since: Time(500),
                    passed_over: false,
                },
            }],
            seen: 0,
        };
        fn works<'a>(held: &'a Turned, waiting: &'a Turned) -> [(WorkNumber, Option<Stood>); 2] {
            [(WorkNumber(1), held.now()), (WorkNumber(2), waiting.now())]
        }
        assert_eq!(whose(works(&held.turned, &waiting)), Some(WorkNumber(1)));
        let kept = held.work.clone();
        held.hold_at_fault(kept, None);
        assert_eq!(held.standing, Standing::AtFault);
        assert_eq!(held.turned.now(), None);
        assert_eq!(whose(works(&held.turned, &waiting)), Some(WorkNumber(2)));
    }

    // A driver opened on the store works the turn out at every moment of a work, each moment but the last read before
    // the next moment's place through the index kept of the work's records, with no copy of them: the index is built
    // once for all of them, not once a moment. Fails where a moment is read on a copy of the records, each copy built an
    // index of its own.
    #[test]
    fn every_moment_of_a_work_is_read_through_one_index_of_its_records() {
        let flow = flow();
        let mut work = Work::default();
        for k in 0..20u64 {
            let wrote = Event::Wrote {
                block: "request".into(),
                by: Outsider::Person,
                content: format!("Greet {k}."),
                matters: true,
                value: None,
            };
            engine::handle(&flow, &mut work, Time(1000 + 100 * k).into(), wrote).expect("the request is taken");
        }
        assert!(work.moments.len() >= 20, "{} moments", work.moments.len());
        let built = decide::indexes_built();
        let mut turned = Turned::default();
        turned.update(&flow.flow, &work, true);
        assert!(
            decide::indexes_built() - built <= 1,
            "{} indexes built for {} moments",
            decide::indexes_built() - built,
            work.moments.len()
        );
    }

    /// A stretch of wanting, from this time, which the work's own pause holds where `passed_over` says so.
    fn wants(from: u64, until: Option<u64>, since: u64, passed_over: bool) -> TurnSpan {
        TurnSpan {
            from: Time(from),
            until: until.map(Time),
            stand: Stand::Wants {
                since: Time(since),
                passed_over,
            },
        }
    }

    // A work its own pause holds is passed over by the turn, and keeps the time it has wanted it: the turn goes to the work
    // that came to want it after, and, where a note runs the paused work's cell, the work is kept from the turn by that
    // work since the time before its pause. Fails where the pause breaks its stretch of wanting, or the turn goes to the
    // paused work.
    #[test]
    fn a_work_its_own_pause_holds_is_passed_over_and_keeps_since_when_it_wanted_the_turn() {
        let paused = [wants(100, Some(300), 100, false), wants(300, None, 100, true)];
        let later = [wants(200, None, 200, false)];
        let both = |at| [(WorkNumber(1), stood(&paused, at)), (WorkNumber(2), stood(&later, at))];
        // Before its pause the first wants it longest; once it is paused the second has the turn.
        assert_eq!(whose(both(Some(Time(250)))), Some(WorkNumber(1)));
        assert_eq!(whose(both(Some(Time(350)))), Some(WorkNumber(2)));
        // The first is kept from it by the second, since 100, whether or not its pause passes it over.
        let kept_from = |at| {
            let works = both(at);
            standing_of(whose(works), WorkNumber(1), works[0].1, None)
        };
        let since_100 = Some(TurnWait { holder: 2, since: 100 });
        assert_eq!(kept_from(Some(Time(350))), since_100);
        assert_eq!(kept_from(None), since_100);
        assert_eq!(kept_from(Some(Time(250))), None, "it has the turn itself");
        // A work that stands neither holding nor wanting is kept by nothing, and the work that has the turn by none.
        assert_eq!(standing_of(Some(WorkNumber(2)), WorkNumber(1), None, None), None);
        // Unless the thing the walk is asked ahead for, taken at 400, brings it to the turn: it wants it from then.
        assert_eq!(
            standing_of(Some(WorkNumber(2)), WorkNumber(1), None, Some(Time(400))),
            Some(TurnWait { holder: 2, since: 400 })
        );
        assert_eq!(
            standing_of(Some(WorkNumber(1)), WorkNumber(1), stood(&paused, None), None),
            None
        );
    }

    // The turn goes to the work that holds it, the one that began to hold it first where records kept before one work
    // alone could hold it have two, and else to the one that has wanted it longest, the lower number first at one time.
    #[test]
    fn the_turn_goes_to_the_holder_and_else_to_the_one_that_has_wanted_it_longest() {
        let holds = |from| Some(Stood::Holds { from: Time(from) });
        let wanting = |since, passed_over| {
            Some(Stood::Wants {
                since: Time(since),
                passed_over,
            })
        };
        let at = |works: [Option<Stood>; 3]| {
            whose([
                (WorkNumber(1), works[0]),
                (WorkNumber(2), works[1]),
                (WorkNumber(3), works[2]),
            ])
        };
        assert_eq!(
            at([wanting(1, false), holds(9), wanting(2, false)]),
            Some(WorkNumber(2))
        );
        assert_eq!(at([holds(9), holds(5), None]), Some(WorkNumber(2)));
        assert_eq!(
            at([wanting(3, false), wanting(2, false), wanting(2, false)]),
            Some(WorkNumber(2))
        );
        assert_eq!(at([wanting(1, true), None, wanting(7, false)]), Some(WorkNumber(3)));
        assert_eq!(at([wanting(1, true), None, None]), None);
    }

    // Stretches kept as a work ended before they were made in order may go back, as the clock may have been set back
    // between two moments: they are put in order, each beginning no sooner than the one before ended and ending no sooner
    // than it began, so that what a time finds in them is one stretch. Fails where they are left as they were kept, and
    // the halving finds a stretch the time is not in.
    #[test]
    fn stretches_that_go_back_in_time_are_put_in_order_so_that_a_time_finds_one_stretch() {
        let holds = |from: u64, until: Option<u64>| TurnSpan {
            from: Time(from),
            until: until.map(Time),
            stand: Stand::Holds,
        };
        let wants = TurnSpan {
            from: Time(1800),
            until: None,
            stand: Stand::Wants {
                since: Time(1800),
                passed_over: false,
            },
        };
        let ordered = in_order(vec![holds(1000, Some(3000)), holds(2000, Some(1500)), wants]);
        let wanting = TurnSpan {
            from: Time(3000),
            ..wants
        };
        assert_eq!(ordered, [holds(1000, Some(3000)), holds(3000, Some(3000)), wanting]);
        assert_eq!(
            stood(&ordered, Some(Time(2000))),
            Some(Stood::Holds { from: Time(1000) })
        );
        assert_eq!(
            stood(&ordered, Some(Time(3500))),
            Some(Stood::Wants {
                since: Time(1800),
                passed_over: false
            })
        );
        // Stretches in order are left as they are.
        let kept = [holds(1000, Some(2000)), holds(2000, None)];
        assert_eq!(in_order(kept.to_vec()), kept);
    }
}
