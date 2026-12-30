//! What is left in memory of a settled work once its records are let go, and how its records come back (decision
//! `an-ended-works-records-are-held-only-while-read`).
//!
//! Whatever keeps something of the works' records takes in a work that settled before its records are let go
//! ([`Driver::reduce`]), so that it never asks for them again: a change of the works that reaches it with the records
//! let go is one it took in. What a pass over every work reads of a work's records, and no one keeps, is in [`Left`].
//! Whoever names one work reads it whole ([`Driver::whole`]): it is then loaded from the store as the opening loads it,
//! beside its brief, which stays as it was, and is held until the works read since hold more runs than are kept
//! ([`works::WHOLE_RUNS`]).

use std::any::Any;
use std::collections::BTreeMap;
use std::sync::Arc;

use store::WorkNumber;
use work::Taken;

use crate::works::WHOLE_RUNS;
use crate::{
    Driver, Failed, Fault, Held, Kept, TextsLeft, changes, history, judged, merge_first, outage, versions, watched,
};

/// What whoever shows the works keeps of one of them, which the driver holds and does not read.
pub type Page = Arc<dyn Any + Send + Sync>;

/// Works out what is kept of the work of this number for whoever shows it, while the driver holds it whole.
pub type PageOf = Box<dyn Fn(&Driver, WorkNumber) -> Page + Send>;

/// How far the work of an item has gone, as changes of the item are judged ([`changes::Planned`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Gone {
    pub(crate) merging: bool,
    pub(crate) reserved: bool,
    pub(crate) merge_under_way: bool,
    pub(crate) merge_may_have_landed: bool,
    pub(crate) letting_go: bool,
    pub(crate) placed: bool,
}

impl Gone {
    pub(crate) fn of(held: &Held) -> Gone {
        Gone {
            merging: changes::merging(&held.flow, &held.work) || crate::mq::in_landing(held),
            reserved: crate::mq::in_landing(held),
            merge_under_way: changes::merge_under_way(&held.flow, &held.work),
            merge_may_have_landed: held.work.merge_may_have_landed() || crate::mq::reserved(held),
            letting_go: held.letting_go(),
            placed: changes::placed(&held.flow, &held.work),
        }
    }
}

/// What is left of a settled work beside its brief, worked out of its records as they were last changed.
pub(crate) struct Left {
    pub(crate) gone: Gone,
    pub(crate) texts: TextsLeft,
    /// Which tally the work's was, so that the same is read on when the work is loaded.
    tally: history::TallyId,
    /// What the waits every work shares read of its rounds, where one may still stand by them or a round of it was
    /// answered.
    pub(crate) rounds: Option<outage::Rounds>,
    /// What it adds to the judgments of its flow.
    pub(crate) part: Arc<judged::Part>,
    pub(crate) watched: watched::OfSettled,
    /// What each of its calls cost, of a work whose flow never ends: what it spent lately is worked out to the time of
    /// each read ([`Driver::spent_lately`]).
    pub(crate) spends: Vec<history::Spend>,
    /// Each version of the block [`flow::MERGE_FIRST`] written into it ([`Driver::merge_first_said_since`]).
    pub(crate) merged_first: Vec<merge_first::Written>,
    pub(crate) page: Option<Page>,
}

impl Driver {
    /// The work of this number, whole. A settled one whose records were let go is loaded, and held until they are let
    /// go again. None where the driver holds no such work, and where its records cannot be read, which is then told of
    /// ([`Driver::take_unread`]).
    pub(crate) fn whole(&self, number: WorkNumber) -> Option<&Held> {
        if let Some(held) = self.works.whole(&number) {
            return Some(held);
        }
        let held = self.load_noted(number)?;
        self.works.hold_loaded(number, held)
    }

    /// Holds the work of this number whole, so that it can be changed; a work the driver does not hold is left to
    /// whoever changes it to refuse. Fails where its records cannot be read, with nothing changed.
    pub(crate) fn make_whole(&self, work: WorkNumber) -> Result<(), Failed> {
        if !self.works.contains_key(&work) || self.whole(work).is_some() {
            return Ok(());
        }
        let fault = self.unread.borrow().get(&work).cloned();
        match fault {
            Some(fault) => Err(Failed::Unreadable { work, fault }),
            None => Err(Failed::NoSuchWork(work)),
        }
    }

    /// The settled work of this number loaded from the store and given, not held; where it cannot be read, that is told
    /// of ([`Driver::take_unread`]).
    pub(crate) fn load_noted(&self, number: WorkNumber) -> Option<Held> {
        match self.load(number)? {
            Ok(held) => Some(held),
            Err(fault) => {
                self.unread.borrow_mut().insert(number, fault);
                None
            }
        }
    }

    /// The settled work of this number as the opening loads it, with the brief held of it and all that was taken in of
    /// it said to be taken; none where no work whose records were let go has this number.
    fn load(&self, number: WorkNumber) -> Option<Result<Held, Fault>> {
        let (brief, left) = self.works.left(&number)?;
        let load = || {
            let mut work = self.store.load(number).map_err(Fault::Store)?;
            self.works.note_loaded();
            versions::read(&mut work, number, &self.outlines)?;
            let taken = Taken {
                at: brief.head.added,
                launch: Some(self.launched.id),
                applied: self.applied,
                round: None,
            };
            // A history that cannot be read was said as the engine started, and the work is held with it all the same.
            let (mut held, _) = Held::opened(
                brief.head.clone(),
                brief.item.clone(),
                brief.flow.clone(),
                brief.on.clone(),
                brief.passed.clone(),
                work,
                (self.policy.as_ref(), taken, &mut []),
            );
            held.brief = brief.clone();
            held.tally.as_before(left.tally);
            held.rounds.taken_in();
            held.part = left.part.clone().into();
            held.applied = self.applied;
            Ok(held)
        };
        Some(load())
    }

    /// The work of this number, or why it is not given: there is none of it, its records cannot be read, or the driver
    /// stopped. It is for whoever answers of one work and must not take one that cannot be read for none.
    pub fn work_or_why(&self, number: WorkNumber) -> Result<Kept<'_>, Failed> {
        self.going()?;
        self.make_whole(number)?;
        self.work(number).ok_or(Failed::NoSuchWork(number))
    }

    /// What `read` gives, or that a work it asked for cannot be read, the first of them, with why. What could not be
    /// read before it is no fault of this read: it stays, for whoever takes it ([`Driver::take_unread`]).
    pub fn reading<T>(&self, read: impl FnOnce() -> T) -> Result<T, Failed> {
        let before = self.take_unread();
        let given = read();
        let unread = std::mem::replace(&mut *self.unread.borrow_mut(), before).pop_first();
        match unread {
            Some((work, fault)) => Err(Failed::Unreadable { work, fault }),
            None => Ok(given),
        }
    }

    /// The works whose records a read or a change asked for since this was last asked and that could not be read, each
    /// with why.
    pub fn take_unread(&self) -> BTreeMap<WorkNumber, Fault> {
        std::mem::take(&mut self.unread.borrow_mut())
    }

    /// The works whose records are held by right: those not settled, and those that settled or changed since the records
    /// of settled works were last let go.
    pub(crate) fn held_whole(&self) -> Vec<WorkNumber> {
        (self.works.unsettled_numbered().map(|(number, _)| *number))
            .chain(self.works.unreduced())
            .collect()
    }

    /// Keeps of each work that settled, or changed while settled, only what is left of it, and lets go of the records
    /// of the settled works read longest ago: for whoever drives the driver, once it is done with one thing it asked.
    pub fn rest(&mut self) {
        self.rest_with(WHOLE_RUNS);
    }

    /// [`Driver::rest`], holding the records of settled works of at most this many runs: none of them where it is 0.
    pub fn rest_with(&mut self, runs: usize) {
        // A driver that stopped shows no work, and what it holds may be ahead of the store.
        if self.fault.is_some() {
            return;
        }
        self.reduce();
        self.works.let_go(runs);
    }

    /// Works out what is left of each settled work that changed, once all that keeps something of the works' records
    /// took it in.
    fn reduce(&mut self) {
        let numbers = self.works.unreduced();
        if numbers.is_empty() {
            return;
        }
        drop(self.held_all());
        let briefs: Vec<_> = (numbers.iter())
            .filter_map(|number| self.works.get(number))
            .map(|brief| (brief.head.flow.clone(), brief.item.project.clone()))
            .collect();
        for (flow, project) in &briefs {
            drop(self.in_order(flow));
            drop(self.checks(project.as_deref()));
        }
        drop(self.readings());
        self.bring_up_to_date();
        self.bring_settled();
        for number in numbers {
            let page = self.pages.as_ref().map(|page_of| page_of(self, number));
            let Some(left) = self.works.whole(&number).map(|held| self.left_of(held, page)) else {
                continue;
            };
            self.works.reduce(number, left);
        }
    }

    fn left_of(&self, held: &Held, page: Option<Page>) -> Left {
        let number = held.head.number;
        let mut texts = TextsLeft::default();
        texts.add(&held.work);
        Left {
            gone: Gone::of(held),
            texts,
            tally: held.tally.id(),
            rounds: self.works.waits_on(number).then(|| held.rounds.of_waits()),
            part: held.part(crate::model_of(self.policy.as_ref())).clone(),
            watched: watched::OfSettled::of(held),
            spends: match held.flow.flow.never_ends() {
                true => held.tally.spends().to_vec(),
                false => Vec::new(),
            },
            merged_first: merge_first::written(held),
            page,
        }
    }

    /// What is kept of the settled work for whoever shows it ([`Driver::open_with`]); none for a work held whole by
    /// right, and where the driver was opened with nothing to work it out.
    pub fn page(&self, number: WorkNumber) -> Option<&Page> {
        self.works.left(&number)?.1.page.as_ref()
    }

    /// How many times a work was loaded from the store since the driver opened, its opening among them, which the
    /// tests of what a read costs read.
    pub fn works_loaded(&self) -> u64 {
        self.works.loaded()
    }

    /// The settled works whose records are held now, which the tests of what is held read.
    pub fn settled_whole(&self) -> usize {
        self.works.settled_whole()
    }

    /// The most settled works whose records were held at once since the driver was made, its opening included, which
    /// the tests of what is held read.
    pub fn most_settled_whole(&self) -> usize {
        self.works.most_settled_whole()
    }

    /// How many runs the settled works whose records are held have in all, which the tests of what is held read.
    pub fn settled_runs(&self) -> usize {
        self.works.settled_runs()
    }
}
