//! What the pages keep of a work that ended, worked out once while the driver holds its records and kept in their place
//! (decision `an-ended-works-records-are-held-only-while-read`): its item's summary, its part of the System view, what
//! the usage and the charts read of it, and what people did. A read of many works takes it, and loads no work. What
//! depends on anything but the work's own records is filled in as it is read ([`Ended::summary`]).
//!
//! The driver keeps it, not knowing what it is ([`driver::Page`]): whoever opens the engine for the pages gives
//! [`pages`] with the driver.

use std::borrow::Cow;
use std::sync::Arc;

use decide::{BlockId, Decision, End, Outsider, Seq, Writer};
use driver::{Driver, Kept, Listed, Page, PageOf};
use service::{Levels, OfWork};
use store::WorkNumber;
use work::{Actor, Text, Time, Work};

use crate::attention::first_asked;
use crate::plan::people_write;
use crate::system::{Part, Taken};
use crate::works::{
    Broken, EveryWork, Lately, Pull, Summary, actor_of, add_pause, added_by, names_pull, own_pull, read_or_why,
};

/// Works out what the pages keep of a work that ended, for the driver to keep ([`driver::Driver::open_with`]).
pub fn pages() -> PageOf {
    Box::new(|driver, number| -> Page { Arc::new(Ended::of(driver, number)) })
}

/// What the pages keep of a work that ended.
pub(crate) struct Ended {
    /// How many things have happened to the work.
    pub(crate) moments: usize,
    /// Its item's summary, at no level. What still waits in it for the owner is a question of its item's talk, which the
    /// owner alone answers.
    summary: Summary,
    /// Of each wait of the summary, when the question it waits for was first asked as it is asked now.
    pub(crate) first_asked: Vec<Result<Option<u64>, Broken>>,
    /// What the run that merged it wrote, where that names its pull request.
    merged: Option<Text>,
    /// The pull request that merged it outside the engine, where one did.
    outside: Option<u64>,
    pub(crate) people: People,
    pub(crate) reserved: Vec<Reservation>,
    pub(crate) part: Result<Arc<Part>, Broken>,
    pub(crate) taken: Result<Taken, Broken>,
    /// What the work spent, as its budget counts it.
    pub(crate) spent: driver::budget::Cost,
}

impl Ended {
    /// What is kept of the work of this number, which the driver holds whole and which ended.
    fn of(driver: &Driver, number: WorkNumber) -> Ended {
        let kept = driver
            .work(number)
            .expect("the driver holds the work it asks the page of");
        let at_once = driver.at_once();
        let every = EveryWork::with(driver, &at_once);
        // Nothing of an ended work is worked out to the time of a read: its own last moment stands for it.
        // default: a work nothing happened to has the time it was added.
        let last = kept.work.moments.last().map_or(kept.head.added, |moment| moment.at);
        let summary = Summary::worked_out(kept, driver, &every, last);
        let first_asked = (summary.waits.iter()).map(|wait| first_asked(&kept, wait)).collect();
        let part = Part::ended(driver, kept, &at_once, last).map(Arc::new);
        let taken = (part.as_ref())
            .map_err(Broken::clone)
            .and_then(|part| match driver.tally(number) {
                Some(tally) => Taken::of(part, kept, tally, None),
                None => Err(Broken(format!("the driver shows {number} and has no tally of it"))),
            });
        Ended {
            moments: kept.work.moments.len(),
            merged: names_pull(&kept, &summary).cloned(),
            outside: kept.work.records.merged_outside().map(|outside| outside.pull),
            summary,
            first_asked,
            people: People::of(kept),
            reserved: reservations(&kept),
            part,
            taken,
            spent: driver::budget::spent(kept.work),
        }
    }

    /// The work's summary as a read at `now` gives it: with the levels its rounds run at, and what a work whose flow
    /// never ends spent lately.
    pub(crate) fn summary(&self, driver: &Driver, of: &Listed<'_>, levels: &Levels, now: Time) -> Summary {
        let mut summary = self.summary.clone();
        summary.at_levels(levels, of.item, of.flow);
        summary.lately = driver
            .spent_lately(of.head.number, now)
            .map(|lately| Lately::of(&lately));
        summary
    }

    /// The work as the carrier of its project's repository is asked of it ([`crate::works::asked`]).
    pub(crate) fn asked(&self, of: &Listed<'_>) -> OfWork {
        OfWork {
            work: of.head.number,
            item: of.item.clone(),
            merged: self.merged.as_ref().map(read_or_why),
            outside: self.outside,
        }
    }
}

/// A work as the pages read it among many.
pub(crate) enum Shown<'a> {
    /// The driver holds it whole.
    Whole(Kept<'a>),
    /// It ended, and what is kept of it is in the place of its records.
    Ended(Listed<'a>, &'a Ended),
}

impl<'a> Shown<'a> {
    /// The work as the driver lists it. Of one the driver keeps nothing for the pages of, as where it was opened with no
    /// [`pages`], the records are read; none where they cannot be, which the driver then tells
    /// ([`Driver::take_unread`]).
    pub(crate) fn of(driver: &'a Driver, listed: &Listed<'a>) -> Option<Shown<'a>> {
        if let Some(kept) = listed.kept {
            return Some(Shown::Whole(kept));
        }
        match listed.page.and_then(|page| page.downcast_ref::<Ended>()) {
            Some(ended) => Some(Shown::Ended(*listed, ended)),
            None => driver.work(listed.head.number).map(Shown::Whole),
        }
    }

    /// The work of this number.
    pub(crate) fn number(driver: &'a Driver, number: WorkNumber) -> Option<Shown<'a>> {
        Shown::of(driver, &driver.work_listed(number)?)
    }

    pub(crate) fn item(&self) -> &'a store::Item {
        match self {
            Shown::Whole(kept) => kept.item,
            Shown::Ended(listed, _) => listed.item,
        }
    }

    pub(crate) fn head(&self) -> &'a store::WorkHead {
        match self {
            Shown::Whole(kept) => kept.head,
            Shown::Ended(listed, _) => listed.head,
        }
    }

    /// What people did to the work and its item.
    pub(crate) fn people(&self) -> Cow<'a, People> {
        match self {
            Shown::Whole(kept) => Cow::Owned(People::of(*kept)),
            Shown::Ended(_, ended) => Cow::Borrowed(&ended.people),
        }
    }

    /// Whether the owner follows the item.
    pub(crate) fn followed(&self) -> bool {
        match self {
            Shown::Whole(kept) => kept.work.records.followed(),
            Shown::Ended(_, ended) => ended.people.followed,
        }
    }

    /// The pull request the work made itself ([`own_pull`]).
    pub(crate) fn pull(&self) -> Option<Pull> {
        match self {
            Shown::Whole(kept) => own_pull(kept.work),
            Shown::Ended(_, ended) => ended.people.pull.clone(),
        }
    }

    /// How the work ended, where it has, as its walk says.
    pub(crate) fn end(&self) -> Option<End> {
        match self {
            Shown::Whole(kept) => match kept.decision() {
                Decision::Ended(end) => Some(end),
                _ => None,
            },
            Shown::Ended(listed, _) => listed.end,
        }
    }

    /// What the work spent, as its budget counts it.
    pub(crate) fn spent(&self) -> driver::budget::Cost {
        match self {
            Shown::Whole(kept) => driver::budget::spent(kept.work),
            Shown::Ended(_, ended) => ended.spent,
        }
    }

    /// The questions of the work the owner may answer that the architect left to the owner.
    pub(crate) fn reserved(&self) -> Cow<'a, [Reservation]> {
        match self {
            Shown::Whole(kept) => Cow::Owned(reservations(kept)),
            Shown::Ended(_, ended) => Cow::Borrowed(&ended.reserved),
        }
    }
}

/// How the work ended, where it has, as its walk says.
pub(crate) fn end_of(listed: &Listed<'_>) -> Option<End> {
    match listed.kept.map(|kept| kept.decision()) {
        Some(Decision::Ended(end)) => Some(end),
        Some(_) => None,
        None => listed.end,
    }
}

/// What people did to a work and to its item beside the item's changes, and how the engine ended it: what the plan's
/// changes, the searches and the view of the last days tell of it.
#[derive(Clone)]
pub(crate) struct People {
    /// Who added its item, where that was kept.
    pub(crate) added_by: Option<Actor>,
    /// Each pause and letting on of the work, in order.
    pub(crate) pauses: Vec<Did<Paused>>,
    /// Each text a person wrote with a reason, in order.
    pub(crate) wrote: Vec<Did<BlockId>>,
    pub(crate) cancels: Vec<Did<()>>,
    pub(crate) reopens: Vec<Did<()>>,
    /// Each end as merged outside the engine, with its pull request.
    pub(crate) outside: Vec<Did<u64>>,
    /// The latest version of each block people write, where a person wrote it; its text stays in the store.
    pub(crate) texts: Vec<(BlockId, Option<Text>)>,
    /// How the engine ended it, where the engine did.
    pub(crate) ended: Option<EndedAt>,
    pub(crate) followed: bool,
    pub(crate) pull: Option<Pull>,
    /// How many messages its item's talk has; their texts stay in the store.
    pub(crate) talked: usize,
}

/// A thing done to a work, by whom and why where those were kept.
#[derive(Clone)]
pub(crate) struct Did<T> {
    pub(crate) place: Seq,
    /// None of an entry kept before times were.
    pub(crate) time: Option<u64>,
    pub(crate) by: Option<Actor>,
    pub(crate) why: Option<String>,
    pub(crate) what: T,
}

impl<T> Did<T> {
    /// The same, told as `what`.
    pub(crate) fn of<U>(&self, what: U) -> Did<U> {
        Did {
            place: self.place,
            time: self.time,
            by: self.by.clone(),
            why: self.why.clone(),
            what,
        }
    }
}

/// A pause, or a letting on.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct Paused {
    pub(crate) paused: bool,
    /// The engine paused it, and not a person.
    pub(crate) engine: bool,
    /// It is the pause the work's add wrote ([`add_pause`]).
    pub(crate) adds: bool,
}

/// The end the engine brought a work to.
#[derive(Clone)]
pub(crate) struct EndedAt {
    pub(crate) time: u64,
    /// Whether a merge landed; else the work ended at the cell of its last run that finished.
    pub(crate) landed: bool,
    /// That cell, where the records name it, with its title where the version the work is on names that.
    pub(crate) cell: Option<(String, Option<String>)>,
}

impl People {
    pub(crate) fn of(kept: Kept<'_>) -> People {
        let work = kept.work;
        let records = &work.records;
        fn did<T>(work: &Work, place: Seq, why: Option<String>, what: T) -> Did<T> {
            Did {
                place,
                time: work.time_of(place).map(|time| time.0),
                by: actor_of(work, place),
                why,
                what,
            }
        }
        let acted_why = |at: Seq| work.acted_for(at).and_then(|acted| acted.why.clone());
        let adds = usize::from(add_pause(work).is_some());
        let pauses = (records.pauses.iter().enumerate())
            .map(|(i, pause)| {
                let why = match pause.paused {
                    true => pause.why.clone(),
                    false => acted_why(pause.at),
                };
                let what = Paused {
                    paused: pause.paused,
                    engine: pause.by == decide::Pauser::Engine,
                    adds: i < adds,
                };
                did(work, pause.at, why, what)
            })
            .collect();
        let wrote = (records.written.iter())
            .filter(|written| written.by == Outsider::Person)
            .filter_map(|written| {
                let why = acted_why(written.at)?;
                Some(did(work, written.at, Some(why), written.block.clone()))
            })
            .collect();
        let texts = (decide::versions(records).into_iter())
            .filter_map(|(block, versions)| {
                let latest = versions.last().filter(|version| version.by == Writer::Person)?;
                people_write(kept, &block).then(|| {
                    let text = work.contents.get(&(block.clone(), latest.at)).cloned();
                    (block, text)
                })
            })
            .collect();
        let cancelled = |at: &Seq| did(work, *at, work.why_cancelled.get(at).cloned(), ());
        let reopened = |at: &Seq| did(work, *at, work.why_reopened.get(at).cloned(), ());
        People {
            added_by: added_by(work),
            pauses,
            wrote,
            cancels: records.cancels.iter().map(cancelled).collect(),
            reopens: records.reopens.iter().map(reopened).collect(),
            outside: (records.outside_merges.iter())
                .map(|merge| did(work, merge.at, merge.why.clone(), merge.pull))
                .collect(),
            texts,
            ended: EndedAt::of(kept),
            followed: records.followed(),
            pull: own_pull(work),
            talked: work.talked.len(),
        }
    }
}

impl EndedAt {
    fn of(kept: Kept<'_>) -> Option<EndedAt> {
        if !matches!(kept.decision(), Decision::Ended(End::Merged)) {
            return None;
        }
        let records = &kept.work.records;
        let at = decide::ended_at(End::Merged, records)?;
        let last = records.finished.iter().max_by_key(|finished| finished.at);
        let started = last.and_then(|last| records.started.iter().find(|started| started.run == last.run));
        Some(EndedAt {
            time: kept.work.time_of(at)?.0,
            landed: records.merge_landed().is_some(),
            // A cell the version the work is on does not name, or of a work on none kept, has no title.
            cell: started.map(|started| {
                let title = kept.cell(&started.cell).map(|cell| cell.title.clone());
                (started.cell.to_string(), title)
            }),
        })
    }
}

/// A question the owner may answer that the architect left to the owner, by the block of its cell's questions and its
/// version, with what the architect said.
#[derive(Clone)]
pub(crate) struct Reservation {
    pub(crate) block: BlockId,
    pub(crate) version: u64,
    pub(crate) question: String,
    pub(crate) said: String,
}

/// The questions of the work the owner may answer that the architect left to the owner, in the order of their blocks and
/// versions; none of a work on a version no longer installed that ended.
pub(crate) fn reservations(kept: &Kept<'_>) -> Vec<Reservation> {
    if kept.on.end().is_some() {
        return Vec::new();
    }
    let mut reservations: Vec<Reservation> = decide::questions::unanswered(&kept.work.records, None)
        .into_iter()
        .filter_map(|(name, question)| {
            let at = question.latest.at;
            let remark = work::remark::reservation_on(kept.work, at)?;
            Some(Reservation {
                block: kept.cell(&question.latest.cell)?.questions.clone()?,
                version: kept.question_version(&question.latest.cell, at)?,
                question: name.to_string(),
                said: remark.text.clone(),
            })
        })
        .collect();
    reservations.sort_by(|a, b| (&a.block, a.version).cmp(&(&b.block, b.version)));
    reservations
}
