//! The turn of a project to check and merge, as the driver reads it from the records of the project's works (decision
//! `a-project-checks-and-merges-a-lot-at-a-time`). The works that have it together make a lot ([`crate::lot`]).
//!
//! The deciding code says, of one work's records as they are, whether its walk stands where a hold of the turn goes on
//! and whether it comes to a cell that takes the turn ([`decide::keeps_turn`], [`decide::comes_to_turn`]). A work holds
//! the turn from the moment a round of such a cell of it began, for as long as its walk keeps it at every moment after,
//! at such cells or at an act of the engine's own;
//! once it lets go, it holds the turn again only from its next round of such a cell, which begins only where the turn
//! is given to it, so that no works of a project hold the turn at once but those of one lot. A work that comes to such a
//! cell and does not hold the turn wants it. The driver alone sees every work, so it alone says which lot has the turn
//! in a project ([`crate::lot::choose`]): the works that hold it, with the works that have wanted it longest where the
//! project lets the lot hold more, in the order of the queue ([`crate::lot::queue`]): those put first by hand ahead,
//! then those that lead ([`crate::merge_first`]), then those that have wanted it longest, the lower number first where two began to want it at one time. A work that
//! its own pause holds is passed over, and keeps the place it has wanted the turn from, a pause of its own not breaking
//! the stretch it has wanted it. Nor does the engine's look at whether the work
//! merges, which it makes again as main moves while the work waits: the stretch of wanting is broken only where the
//! work's walk leaves the cells that take the turn and the engine's own acts ([`decide::keeps_wanting`]).
//!
//! Nothing here is kept beside the records: how a work stands is worked out again each time the work grows, and each
//! stretch it held or wanted the turn, from the moments at which something happened to it, so that a driver opened on
//! the store gives the same turn as the driver that ran. The one reading of whose turn it is and since when a work has
//! wanted it ([`standing_of`]) is what the walk, what holds a run back, the page and the bars of the project's works
//! take ([`crate::time`]), kept as the work ends. What the driver keeps of the stretches of every work is only an index
//! of them by project and end ([`Turns`]), taken in as each work's stretches change, which finds the works whose
//! stretches reach a time.

use std::collections::{BTreeMap, BTreeSet};

use decide::{Flow, RunId, TurnWait, comes_to_turn_before, keeps_turn_before, keeps_wanting_before, pause_before};
use store::WorkNumber;
use work::{Stand, Time, TurnSpan, Work};

use crate::held_all::{self, HeldChanged};
use crate::lot::{Waiting, queue};
use crate::merge_first::{self, MergeReading};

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
    /// The first of `spans` changed since this was last asked ([`Turned::take_changed`]), as what holds every work keeps
    /// them by project; none where none changed.
    changed: Option<usize>,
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
    pub fn update(&mut self, flow: &Flow, work: &Work, merge: Option<&MergeReading>, going: bool) {
        let r = &work.records;
        let moments = &work.moments;
        // The versions that say whether the work leads, or held the others back as the rule before did, read where the
        // flow says when one does.
        let said = merge
            .map(|merge| merge_first::versions(work, merge.block))
            // default: a flow that does not say has no work that leads.
            .unwrap_or_default();
        if self.seen > moments.len() {
            self.clear();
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
                Stand::Holds | Stand::Out => None,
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
                // The wait goes on where the walk stands at an act of the engine's own, such as the look at whether the
                // work merges that main's move calls for: it is no giving up, and the work keeps its place in the queue.
                wanted
                    .filter(|_| keeps_wanting_before(flow, r, after))
                    .map(|since| Stand::Wants {
                        since,
                        passed_over: pause_before(r, after).is_some(),
                    })
            };
            // A work that is not going on leads and holds no more, whatever ended it.
            let says = |value| (after.is_some() || going) && merge_first::said(&said, r, after, value);
            let first = says(merge_first::OPEN);
            let leads_since = says(merge_first::LEADS)
                .then(|| merge.and_then(|merge| merge.reached))
                .flatten();
            // A stretch in which a work only held the others back is kept, as a past time is read by it.
            let stand = stand
                .or(first.then_some(Stand::Out))
                .map(|stand| (stand, first, leads_since));
            if open.map(|span| (span.stand, span.first, span.leads_since)) != stand {
                // A stretch that began at this very time lasted no time and is taken back, so that no stretch is empty
                // (the engine pauses the works going on as it opens and lets them on at the same time); the stretch
                // before it, where it ended now and stood as the work does now, goes on.
                // Each stretch from the last on may change, and one may be added after it; where the last is taken back,
                // the one before it may go on.
                self.changed_from(self.spans.len().saturating_sub(1));
                if self
                    .spans
                    .last()
                    .is_some_and(|span| span.until.is_none() && span.from == at)
                {
                    self.spans.pop();
                    self.changed_from(self.spans.len().saturating_sub(1));
                } else if let Some(last) = self.spans.last_mut().filter(|span| span.until.is_none()) {
                    last.until = Some(at);
                }
                if let Some((stand, first, leads_since)) = stand {
                    let same = |span: &&mut TurnSpan| {
                        span.until == Some(at)
                            && (span.stand, span.first, span.leads_since) == (stand, first, leads_since)
                    };
                    match (self.spans.last_mut()).filter(same) {
                        Some(before) => before.until = None,
                        None => self.spans.push(TurnSpan {
                            from: at,
                            until: None,
                            stand,
                            first,
                            leads_since,
                        }),
                    }
                }
            }
        }
        self.seen = moments.len();
        self.going = going;
    }

    /// Says the work holds and wants nothing, as a work that no flow decides now does: every stretch it had changed.
    pub fn clear(&mut self) {
        let had = !self.spans.is_empty();
        *self = Turned::default();
        if had {
            self.changed = Some(0);
        }
    }

    /// Says the stretches from this one on changed.
    fn changed_from(&mut self, from: usize) {
        // default: where none changed before, the first changed is this one.
        self.changed = Some(self.changed.map_or(from, |was| was.min(from)));
    }

    /// The first stretch changed since this was last asked, none where none did; asked, none is changed.
    pub fn take_changed(&mut self) -> Option<usize> {
        self.changed.take()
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
    let span = span_at(spans, at)?;
    match span.stand {
        Stand::Holds => Some(Stood::Holds { from: span.from }),
        Stand::Wants { since, passed_over } => Some(Stood::Wants { since, passed_over }),
        Stand::Out => None,
    }
}

/// The stretch of a time, or the one still open where no time is given.
fn span_at(spans: &[TurnSpan], at: Option<Time>) -> Option<&TurnSpan> {
    match at {
        None => spans.last().filter(|span| span.until.is_none()),
        Some(at) => {
            let after = spans.partition_point(|span| span.from <= at);
            after
                .checked_sub(1)
                .map(|last| &spans[last])
                .filter(|span| span.until.is_none_or(|until| at < until))
        }
    }
}

/// Which works had the turn to check and merge in a project at a time, from how its works stood then, as the stretches
/// they kept say, each with whether its item was put first in the queue then and since when it led, where it did: those
/// that held it, in the order they began to hold it, the works of a lot holding it together; else the one the queue let
/// in next ([`crate::lot::queue`]), a work that its own pause held passed over. None where no work held or wanted it.
/// The lists the lots were written are not in the stretches: a work that wanted the turn while others held it is read as
/// kept from it by them.
pub(crate) fn whose(
    works: impl IntoIterator<Item = (WorkNumber, Option<Stood>, bool, Option<Time>)>,
) -> Option<Vec<WorkNumber>> {
    let mut holders: Vec<(Time, WorkNumber)> = Vec::new();
    let mut waiting: Vec<Waiting> = Vec::new();
    for (number, stood, put_first, leads_since) in works {
        match stood {
            Some(Stood::Holds { from }) => holders.push((from, number)),
            Some(Stood::Wants {
                since,
                passed_over: false,
            }) => waiting.push(Waiting {
                number,
                since,
                put_first,
                leads_since,
            }),
            Some(Stood::Wants { passed_over: true, .. }) | None => {}
        }
    }
    holders.sort();
    if !holders.is_empty() {
        return Some(holders.into_iter().map(|(_, number)| number).collect());
    }
    queue(waiting).first().map(|next| vec![next.number])
}

/// What keeps the work from the turn, where `lot` is the lot that has it in the work's project: the first work of that
/// lot, and since when the work has wanted the turn; none where the work is in the lot, or no lot has it, or the work
/// stands neither holding nor wanting it, which the walk of the records the work stands on does not bring to a cell
/// that takes it. The one reading of both that the walk, what holds a work back, the page and the bar of a work all
/// take.
///
/// Where the walk is asked of records one thing ahead of how the work stands, a thing taken at `coming`, a work that
/// stands neither holding nor wanting is one that thing brings to a cell that takes the turn: it wants it from then.
pub(crate) fn standing_of(
    lot: Option<&[WorkNumber]>,
    work: WorkNumber,
    stood: Option<Stood>,
    coming: Option<Time>,
) -> Option<TurnWait> {
    if lot.is_some_and(|lot| lot.contains(&work)) {
        return None;
    }
    let holder = lot.and_then(<[WorkNumber]>::first).copied()?;
    let since = match stood {
        Some(Stood::Wants { since, .. }) => since,
        // A work that holds the turn and is in no lot, as records kept before one work alone could hold it can say,
        // has waited since its hold began.
        Some(Stood::Holds { from }) => from,
        None => coming?,
    };
    Some(TurnWait {
        holder: holder.0,
        since: since.0,
    })
}

/// A work of a project as a reading of a past time is lent it: its number, each stretch it held or wanted the turn
/// ([`Turned::spans`]), and each time its item was put first in the queue or taken back ([`store::Item::queue_marks`]).
pub type Lent<'a> = (WorkNumber, &'a [TurnSpan], &'a [(Time, bool)]);

/// What keeps the work from the turn at a time ([`standing_of`]), from what each work of its project is lent with
/// ([`Lent`]), its own among them.
///
/// A stretch marked [`TurnSpan::first`] is of records of the rule before this one, under which the work that merged
/// first held every other back but those put first by hand: that time is read by that rule, here alone. With no work
/// holding the turn, only those put first then were let in, or with none of them that work, and the others waited for it
/// though it did not yet want the turn.
pub(crate) fn standing_at<'a>(
    works: impl IntoIterator<Item = Lent<'a>>,
    at: Time,
    work: WorkNumber,
) -> Option<TurnWait> {
    let mut mine = None;
    let mut firsts: Vec<(Time, WorkNumber)> = Vec::new();
    let mut stands: Vec<(WorkNumber, Option<Stood>, bool, Option<Time>)> = (works.into_iter())
        .map(|(number, spans, marks)| {
            let span = span_at(spans, Some(at));
            firsts.extend((span.filter(|span| span.first)).map(|span| (span.from, number)));
            let stood = stood(spans, Some(at));
            if number == work {
                mine = stood;
            }
            let leads_since = span.and_then(|span| span.leads_since);
            (number, stood, store::put_first_at(marks, at), leads_since)
        })
        .collect();
    let first = firsts.into_iter().min().map(|(_, number)| number);
    if let Some(first) = first {
        let wants = |stood: &Option<Stood>| matches!(stood, Some(Stood::Wants { passed_over: false, .. }));
        let by_hand = (stands.iter()).any(|(_, stood, put_first, _)| *put_first && wants(stood));
        stands.retain(|(number, stood, put_first, _)| {
            !wants(stood) || if by_hand { *put_first } else { *number == first }
        });
    }
    let lot = whose(stands).or(first.map(|first| vec![first]));
    standing_of(lot.as_deref(), work, mine, None)
}

/// Each stretch of each work of each project that held or wanted the turn, kept by its project in the order of the
/// stretches' ends, an open one last, as the works change ([`Turns::take`]): what finds the works of a project with a
/// stretch that reaches a time by halving ([`Turns::reaching`]), not by visiting every work the project ever had. A work
/// none of whose stretches reaches a time stands as to the turn at no time from then on, and is no part of whose turn
/// it is then.
#[derive(Clone, Debug, Default)]
pub(crate) struct Turns {
    /// Of each project, by its name, each stretch by its end, the latest time where it is open, its work and its place
    /// among the work's own.
    ends: BTreeMap<Option<String>, BTreeSet<(Time, WorkNumber, usize)>>,
    /// Of each work, its project and its stretches, as they were taken in: what a change of them is compared with.
    of_work: BTreeMap<WorkNumber, (Option<String>, Vec<TurnSpan>)>,
}

/// The end a stretch is kept by: its end, the latest time of all where it is open.
fn end_of(span: &TurnSpan) -> Time {
    // default: a stretch still open reaches every time from its start on, and is kept as ending last.
    span.until.unwrap_or(Time(u64::MAX))
}

#[cfg(test)]
thread_local! {
    /// How many stretches keeping and finding the works' turns looked at on this thread ([`Turns`]): what a test of what
    /// one more step costs counts.
    pub(crate) static TURNS_READ: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// Counts stretches keeping and finding the works' turns looked at ([`TURNS_READ`]).
#[cfg(test)]
fn count_turns(n: usize) {
    TURNS_READ.with(|read| read.set(read.get() + n));
}

/// Counts nothing outside the tests.
#[cfg(not(test))]
fn count_turns(_: usize) {}

impl Turns {
    /// Takes in the stretches of the work of this number, of this project, as they are now, those from `changed` on
    /// changed since they were last taken; all of them where the work is new to this or its project is another. The
    /// earliest time the project's stretches then differ goes into `held_changed`, of each project the work's stretches left
    /// or came to.
    pub(crate) fn take(
        &mut self,
        number: WorkNumber,
        project: Option<&str>,
        spans: &[TurnSpan],
        changed: Option<usize>,
        held_changed: &mut HeldChanged,
    ) {
        let same = (self.of_work.get(&number)).is_some_and(|(of, _)| of.as_deref() == project);
        let from = match (same, changed) {
            (true, None) => return,
            (true, Some(from)) => from,
            (false, _) => {
                self.drop_work(number, held_changed);
                0
            }
        };
        let (of, kept) = (self.of_work)
            .entry(number)
            .or_insert_with(|| (project.map(str::to_string), Vec::new()));
        let ends = self.ends.entry(of.clone()).or_default();
        let was = kept.split_off(from.min(kept.len()));
        for (i, span) in was.iter().enumerate() {
            ends.remove(&(end_of(span), number, from + i));
        }
        // default: where the stretches changed from one past the last, the work has none from there on.
        let now = spans.get(from..).unwrap_or_default();
        held_changed.project_at(project, held_all::turns_differ(&was, now));
        for (i, span) in now.iter().enumerate() {
            ends.insert((end_of(span), number, from + i));
            kept.push(*span);
        }
        count_turns(was.len() + now.len() + 1);
    }

    /// Takes out every stretch of the work of this number, as of a work the driver no longer holds or that is now of
    /// another project: the project's stretches then differ from the first of them, which goes into `held_changed`.
    pub(crate) fn drop_work(&mut self, number: WorkNumber, held_changed: &mut HeldChanged) {
        let Some((of, spans)) = self.of_work.remove(&number) else {
            return;
        };
        if let Some(ends) = self.ends.get_mut(&of) {
            for (i, span) in spans.iter().enumerate() {
                ends.remove(&(end_of(span), number, i));
            }
        }
        held_changed.project_at(of.as_deref(), spans.iter().map(|span| span.from).min());
    }

    /// The works of the project with a stretch that ends at or after `since`, or is still open, in the order of their
    /// numbers: found by halving the project's stretches by their ends, and reading only those that reach `since`.
    pub(crate) fn reaching(&self, project: Option<&str>, since: Time) -> BTreeSet<WorkNumber> {
        let Some(kept) = self.ends.get(&project.map(str::to_string)) else {
            return BTreeSet::new();
        };
        (kept.range((since, WorkNumber(0), 0)..))
            .map(|(_, work, _)| *work)
            .inspect(|_| count_turns(1))
            .collect()
    }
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
            leaves = 3
        "#;
        let write = "title = \"Write\"\nkind = \"agent\"\nline = \"main\"\ntask = \"Write.\"\n\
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
        let on = On::installed_flow(&flow);
        holding_on(flow, on).expect("the held work is made")
    }

    /// The work of [`holding`], held on this version of the flow, or refused as the driver refuses a work it cannot
    /// read.
    fn holding_on(flow: Compiled, on: On) -> Result<Held, engine::Refused> {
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
        Held::new(head, item, Arc::new(flow), on, Vec::new(), work, (None, None))
    }

    // A round is read on the line the version the work was on as it began puts its cell on, kept by the tally: the
    // writer's, on the line `main`. Fails where the round is on none.
    #[test]
    fn a_round_of_an_agents_cell_is_on_the_line_its_version_puts_the_cell_on() {
        let held = holding();
        let run = held.work.records.rounds.first().expect("the writer's round began").run;
        assert_eq!(held.tally.line_of_round(run, 1), Some("main"));
    }

    // A work with a round whose cell the version the work is on has none of is no history the engine can read: it is
    // refused, as the engine holds it at fault as it starts, naming the run, where it was read on none and said nothing.
    // Fails where the work is held, its round read on no line.
    #[test]
    fn a_work_with_a_round_whose_cell_its_version_has_none_of_is_refused() {
        let flow = flow();
        let mut outline = flow::Outline::of(&flow);
        outline.cells.retain(|cell| cell.id.as_str() != "write");
        let on = On::Installed {
            version: "without-the-writer".to_string(),
            outline: Arc::new(outline),
        };
        let refused = holding_on(flow, on).err();
        assert!(
            matches!(refused, Some(engine::Refused::RunLacks { run, .. }) if run == RunId(1)),
            "{refused:?}"
        );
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
                first: false,
                leads_since: None,
            }],
            seen: 0,
            changed: None,
        };
        fn works<'a>(held: &'a Turned, waiting: &'a Turned) -> [(WorkNumber, Option<Stood>, bool, Option<Time>); 2] {
            [
                (WorkNumber(1), held.now(), false, None),
                (WorkNumber(2), waiting.now(), false, None),
            ]
        }
        assert_eq!(whose(works(&held.turned, &waiting)), Some(vec![WorkNumber(1)]));
        let kept = held.work.clone();
        held.hold_at_fault(kept, None, Time(2000), None);
        assert!(matches!(held.standing, Standing::AtFault(Some(_))));
        assert_eq!(held.turned.now(), None);
        assert_eq!(whose(works(&held.turned, &waiting)), Some(vec![WorkNumber(2)]));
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
        turned.update(&flow.flow, &work, None, true);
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
            first: false,
            leads_since: None,
        }
    }

    // A work its own pause holds is passed over by the turn, and keeps the time it has wanted it: the turn goes to the work
    // that came to want it after, and, where the owner's words run the paused work's cell, the work is kept from the turn by that
    // work since the time before its pause. Fails where the pause breaks its stretch of wanting, or the turn goes to the
    // paused work.
    #[test]
    fn a_work_its_own_pause_holds_is_passed_over_and_keeps_since_when_it_wanted_the_turn() {
        let paused = [wants(100, Some(300), 100, false), wants(300, None, 100, true)];
        let later = [wants(200, None, 200, false)];
        let both = |at| {
            [
                (WorkNumber(1), stood(&paused, at), false, None),
                (WorkNumber(2), stood(&later, at), false, None),
            ]
        };
        // Before its pause the first wants it longest; once it is paused the second has the turn.
        assert_eq!(whose(both(Some(Time(250)))), Some(vec![WorkNumber(1)]));
        assert_eq!(whose(both(Some(Time(350)))), Some(vec![WorkNumber(2)]));
        // The first is kept from it by the second, since 100, whether or not its pause passes it over.
        let kept_from = |at| {
            let works = both(at);
            standing_of(whose(works).as_deref(), WorkNumber(1), works[0].1, None)
        };
        let since_100 = Some(TurnWait { holder: 2, since: 100 });
        assert_eq!(kept_from(Some(Time(350))), since_100);
        assert_eq!(kept_from(None), since_100);
        assert_eq!(kept_from(Some(Time(250))), None, "it has the turn itself");
        // A work that stands neither holding nor wanting is kept by nothing, and the work that has the turn by none.
        let second = [WorkNumber(2)];
        assert_eq!(standing_of(Some(&second), WorkNumber(1), None, None), None);
        // Unless the thing the walk is asked ahead for, taken at 400, brings it to the turn: it wants it from then.
        assert_eq!(
            standing_of(Some(&second), WorkNumber(1), None, Some(Time(400))),
            Some(TurnWait { holder: 2, since: 400 })
        );
        assert_eq!(
            standing_of(Some(&[WorkNumber(1)]), WorkNumber(1), stood(&paused, None), None),
            None
        );
    }

    // As the stretches read, the turn is the works' that hold it, in the order they began to hold it, as the works of a
    // lot hold it together, and else the one's that has wanted it longest, the lower number first at one time. Fails
    // where a work that holds the turn is read as kept from it by another that holds it too.
    #[test]
    fn the_turn_is_the_holders_and_else_the_one_that_has_wanted_it_longest() {
        let holds = |from| Some(Stood::Holds { from: Time(from) });
        let wanting = |since, passed_over| {
            Some(Stood::Wants {
                since: Time(since),
                passed_over,
            })
        };
        let at = |works: [Option<Stood>; 3]| {
            whose([
                (WorkNumber(1), works[0], false, None),
                (WorkNumber(2), works[1], false, None),
                (WorkNumber(3), works[2], false, None),
            ])
        };
        assert_eq!(
            at([wanting(1, false), holds(9), wanting(2, false)]),
            Some(vec![WorkNumber(2)])
        );
        let both = at([holds(9), holds(5), None]);
        assert_eq!(both, Some(vec![WorkNumber(2), WorkNumber(1)]));
        assert_eq!(
            standing_of(both.as_deref(), WorkNumber(1), holds(9), None),
            None,
            "it holds the turn too"
        );
        assert_eq!(
            at([wanting(3, false), wanting(2, false), wanting(2, false)]),
            Some(vec![WorkNumber(2)])
        );
        assert_eq!(
            at([wanting(1, true), None, wanting(7, false)]),
            Some(vec![WorkNumber(3)])
        );
        assert_eq!(at([wanting(1, true), None, None]), None);
    }

    // With no work holding the turn, the one put first then is the one read as next, ahead of one that wanted it
    // longer, and ahead of the work that merged first; before it was put first, and after it was taken back, the
    // order is by the time wanted. Fails where the past is read by the time wanted alone, or by the mark as it is now.
    #[test]
    fn a_past_time_reads_the_work_put_first_then_as_next_in_the_queue() {
        let older = [wants(100, None, 100, false)];
        let newer = [wants(200, None, 200, false)];
        let marks = [(Time(300), true), (Time(400), false)];
        let kept_from = |at, first: bool| {
            let mut older = older;
            older[0].first = first;
            let works: [Lent<'_>; 3] = [
                (WorkNumber(1), &older, &[]),
                (WorkNumber(2), &newer, &marks),
                (WorkNumber(3), &[], &[]),
            ];
            standing_at(works, Time(at), WorkNumber(1)).map(|wait| wait.holder)
        };
        for first in [false, true] {
            assert_eq!(kept_from(250, first), None, "it wanted the turn longest");
            assert_eq!(kept_from(350, first), Some(2), "the other is put first");
            assert_eq!(kept_from(450, first), None, "the other was taken back");
        }
    }

    // Records of the rule before this one say a work merged first, which held the others back though it did not yet
    // want the turn: that time is read so still, with a work put first then let in all the same. Fails where the past
    // is read by the rule of today, under which no work is held back.
    #[test]
    fn a_past_time_under_the_rule_before_reads_the_others_as_held_by_the_work_that_merged_first() {
        let first = [TurnSpan {
            from: Time(100),
            until: None,
            stand: Stand::Out,
            first: true,
            leads_since: None,
        }];
        let other = [wants(200, None, 200, false)];
        let marks = [(Time(300), true)];
        let kept_from = |at, by_hand: bool| {
            let marks: &[(Time, bool)] = if by_hand { &marks } else { &[] };
            let works: [Lent<'_>; 2] = [(WorkNumber(1), &first, &[]), (WorkNumber(2), &other, marks)];
            standing_at(works, Time(at), WorkNumber(2)).map(|wait| wait.holder)
        };
        assert_eq!(kept_from(250, false), Some(1));
        assert_eq!(kept_from(350, true), None, "the one put first was let in");
    }

    // With no work holding the turn at a past time, a work that led then is the one read as next, ahead of one that had
    // wanted it longer; of two that led, the one that reached the count first. Fails where the past is read by the time
    // wanted alone.
    #[test]
    fn a_past_time_reads_the_work_that_led_then_as_next_in_the_queue() {
        let leading = |from, reached| {
            [TurnSpan {
                leads_since: Some(Time(reached)),
                ..wants(from, None, from, false)
            }]
        };
        let older = [wants(100, None, 100, false)];
        let (later, sooner) = (leading(200, 90), leading(300, 80));
        let works: [Lent<'_>; 3] = [
            (WorkNumber(1), &older, &[]),
            (WorkNumber(2), &later, &[]),
            (WorkNumber(3), &sooner, &[]),
        ];
        let kept_from = |at| standing_at(works, Time(at), WorkNumber(1)).map(|wait| wait.holder);
        assert_eq!(kept_from(150), None);
        assert_eq!(kept_from(250), Some(2));
        assert_eq!(kept_from(350), Some(3));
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
            first: false,
            leads_since: None,
        };
        let wants = TurnSpan {
            from: Time(1800),
            until: None,
            stand: Stand::Wants {
                since: Time(1800),
                passed_over: false,
            },
            first: false,
            leads_since: None,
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

    /// A stretch of holding the turn from `from` to `until`, open where none.
    fn held(from: u64, until: Option<u64>) -> TurnSpan {
        TurnSpan {
            from: Time(from),
            until: until.map(Time),
            stand: Stand::Holds,
            first: false,
            leads_since: None,
        }
    }

    /// Of each work, its project and its stretches of the turn.
    type Stretches = BTreeMap<WorkNumber, (Option<String>, Vec<TurnSpan>)>;

    /// A change of a work's stretches: what it is, the work, its project, its stretches, and the first of them changed.
    type Step<'a> = (&'a str, u64, Option<&'a str>, Vec<TurnSpan>, Option<usize>);

    /// The works of the project with a stretch that reaches `since`, by a scan of every work's stretches.
    fn scanned(works: &Stretches, project: Option<&str>, since: u64) -> BTreeSet<WorkNumber> {
        (works.iter())
            .filter(|(_, (of, spans))| {
                of.as_deref() == project && spans.iter().any(|span| span.until.is_none_or(|until| until.0 >= since))
            })
            .map(|(number, _)| *number)
            .collect()
    }

    // Microseconds, nothing run: the works of a project whose stretches of the turn reach a time, kept as each work's
    // stretches change, a stretch added, the last one ended or opened again, every one worked out anew, as each moves to
    // another project and as one is no longer held, are those a scan of every work's stretches finds, at every time of
    // the history; and the earliest time each project's stretches changed, taken as they change, is where a copy of
    // them before and after first differs. Fails where a changed stretch is kept as it was, a work is kept under a
    // project it left, or a change is said later or earlier than it is.
    #[test]
    fn the_works_whose_turns_reach_a_time_kept_as_they_change_are_those_a_scan_finds() {
        let mut turns = Turns::default();
        let mut works = Stretches::new();
        let check = |turns: &Turns, works: &Stretches, step: &str| {
            for project in [None, Some("p")] {
                for since in (0..200).step_by(5) {
                    assert_eq!(
                        turns.reaching(project, Time(since)),
                        scanned(works, project, since),
                        "{step}, {project:?} from {since}"
                    );
                }
            }
        };
        let steps: Vec<Step<'_>> = vec![
            ("a first stretch", 1, Some("p"), vec![held(10, None)], Some(0)),
            ("another work's", 2, Some("p"), vec![held(20, Some(30))], Some(0)),
            ("the first ended", 1, Some("p"), vec![held(10, Some(40))], Some(0)),
            (
                "one added",
                1,
                Some("p"),
                vec![held(10, Some(40)), held(60, None)],
                Some(1),
            ),
            (
                "the last ended",
                1,
                Some("p"),
                vec![held(10, Some(40)), held(60, Some(90))],
                Some(1),
            ),
            (
                "the last open again",
                1,
                Some("p"),
                vec![held(10, Some(40)), held(60, None)],
                Some(1),
            ),
            ("nothing changed", 2, Some("p"), vec![held(20, Some(30))], None),
            (
                "worked out anew",
                2,
                Some("p"),
                vec![held(25, Some(35)), held(100, Some(120))],
                Some(0),
            ),
            ("a work of no project", 3, None, vec![held(50, Some(150))], Some(0)),
            ("moved to the project", 3, Some("p"), vec![held(50, Some(150))], None),
        ];
        // What holds every work as far as its turns go, whose comparing says when each project's turns changed.
        let all = |works: &Stretches| crate::HeldAll {
            turns: (works.iter())
                .map(|(number, (project, spans))| (project.clone(), *number, spans.clone()))
                .collect(),
            ..crate::HeldAll::default()
        };
        for (step, number, project, spans, changed) in steps {
            let before = all(&works);
            let mut taken = HeldChanged::default();
            turns.take(WorkNumber(number), project, &spans, changed, &mut taken);
            works.insert(WorkNumber(number), (project.map(str::to_string), spans));
            check(&turns, &works, step);
            assert_eq!(
                taken,
                all(&works).changed_from(&before),
                "{step}: when the turns changed"
            );
        }
        let before = all(&works);
        let mut taken = HeldChanged::default();
        turns.drop_work(WorkNumber(1), &mut taken);
        works.remove(&WorkNumber(1));
        check(&turns, &works, "no longer held");
        assert_eq!(
            taken,
            all(&works).changed_from(&before),
            "no longer held: when the turns changed"
        );
    }

    // Microseconds, nothing run: the works of a project whose stretches reach the latest days are found visiting the
    // stretches that reach them alone, as many after a thousand works that held the turn long before as after ten.
    // Fails where finding them visits every stretch the project ever had.
    #[test]
    fn the_works_whose_turns_reach_a_time_are_found_visiting_as_much_of_a_long_history_as_of_a_short_one() {
        let visited = |works: u64| {
            let mut turns = Turns::default();
            for n in 0..works {
                let spans = [held(n * 10, Some(n * 10 + 5))];
                turns.take(WorkNumber(n), Some("p"), &spans, Some(0), &mut HeldChanged::default());
            }
            let open = [held(works * 10, None)];
            turns.take(
                WorkNumber(works),
                Some("p"),
                &open,
                Some(0),
                &mut HeldChanged::default(),
            );
            let before = TURNS_READ.with(std::cell::Cell::get);
            let reaching = turns.reaching(Some("p"), Time(works * 10));
            assert_eq!(reaching, BTreeSet::from([WorkNumber(works)]));
            TURNS_READ.with(std::cell::Cell::get) - before
        };
        assert_eq!(visited(10), visited(1_000));
    }
}
