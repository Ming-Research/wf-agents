//! What is recorded of a work, as the deciding code reads it.
//!
//! Every list here is only added to: an entry, once written, is never changed or taken out. Each entry carries its
//! place in the order of what happened to the work, and no two entries of a work share a place. A run's state is not
//! stored: whether it has a round under way, is at rest, finished or was abandoned is worked out from the entries.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::flow::{BlockId, CellId};
use crate::index::{Indexed, KeptIndex};
use crate::list::List;
use crate::lots::LotChecked;
use crate::run::Failure;

/// Whether a version holds nothing: it has no value, and its content is empty, or only whitespace. The engine records
/// it as it writes a version, and the store works it out so for a version kept before it was recorded.
pub fn holds_nothing(value: Option<&str>, content: &str) -> bool {
    value.is_none() && content.trim().is_empty()
}

/// The place of an entry in the order of what happened to a work.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct Seq(pub u64);

/// The name of a run.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct RunId(pub u64);

/// The name of a halt.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct HaltId(pub u64);

/// Everything recorded of one work: its lists of entries ([`Lists`]), read through it, and the index kept of them.
/// Its lists are only added to, by the methods that add an entry to one of them ([`Records::push_started`] and the
/// rest); an entry is changed in place only through [`Records::change_in_place`], which empties the index kept. Records
/// are built whole from their lists ([`From`]), by [`Default`] or as they are read back, each with no index kept, and
/// compare and serialize as their lists do.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Records {
    lists: Lists,
    /// The index of these records, kept with them between readings and brought up to them by the entries added since
    /// ([`KeptIndex`]): no record. Nothing sets it: a reading keeps it, [`Records::forget_index`] and
    /// [`Records::change_in_place`] empty it.
    #[serde(skip)]
    index: KeptIndex,
}

/// The lists of entries a work's records hold, each in the order its entries were added: what [`Records`] are read
/// as, and what they are built from.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Lists {
    /// Each run that started.
    pub started: List<Started>,
    /// Each round of a run that began: the agent was given something, or the engine began an act of its own.
    pub rounds: List<Round>,
    /// Each round that ended: the agent returned, or the act was done.
    pub returned: List<Returned>,
    /// Each halt a run rests at until it has its result.
    pub halted: List<Halted>,
    /// Each halt that has its result.
    pub done: List<Done>,
    /// Each time a call the host could not carry out for now was held, to be asked again once a wait of the engine's
    /// had its result. Records kept before calls were held so have none, and read so.
    #[serde(default)]
    pub held: List<Held>,
    /// Each run that handed in its return and passed everything the flow requires of it, with the blocks it wrote.
    pub finished: List<Finished>,
    /// Each run that was abandoned, leaving no record.
    pub abandoned: List<Abandoned>,
    /// Each version of a block put into a round while it was under way, which the round was told of beside those it
    /// began with. Records kept before a version reached a round so have none, and read so.
    #[serde(default)]
    pub put_in: List<PutIn>,
    /// Each time the round of a run, which was under way, was told to hand in what it has now, because the owner turned
    /// to a cell before it. The engine writes it as it begins to tell the round, so that it tells it once; whether
    /// the round was given the telling is a [`PutIn`]. Records kept before a round was told so have none, and read so.
    #[serde(default)]
    pub hurried: List<Hurried>,
    /// Every write of a block by a person or from outside the work.
    pub written: List<Written>,
    /// Each version of a question put to the owner: asked, asked anew or withdrawn under its name (design document
    /// `data-and-context`, 32, 33). Records kept before questions were data of their own have none, and read so.
    #[serde(default)]
    pub questions: List<Questioned>,
    /// Each answer the owner gave to a version of a question (34). Records kept before answers were data of their own
    /// have none, and read so.
    #[serde(default)]
    pub answers: List<Answered>,
    /// Each time the owner let a cell go on after it reached its limit.
    pub let_go: List<LetGo>,
    /// Each release of a limit on agent messages. Independent of ordinary cell limits.
    #[serde(default, skip_serializing_if = "List::is_empty")]
    pub exchange_releases: List<ExchangeRelease>,
    /// Each time the work was paused or let on again; the latest says which it is.
    pub pauses: List<Pause>,
    /// Explicit withdrawals of requests made by marked pauses.
    #[serde(default, skip_serializing_if = "List::is_empty")]
    pub owner_wait_withdrawals: List<OwnerWaitWithdrawal>,
    /// Each time the work's item was cancelled, in order. The cancel that stands is [`Records::cancelled`].
    pub cancels: List<Seq>,
    /// Each time the work's item was reopened, each after a cancel, in order: the cancel before it no longer stands.
    #[serde(default)]
    pub reopens: List<Seq>,
    /// Each time the work's item was ended as merged by a pull request outside the engine, in order. Once one stands
    /// the item is what it ended as: it is never reopened, so there is one at most. Records kept before the engine
    /// kept them have none, and read so.
    #[serde(default)]
    pub outside_merges: List<OutsideMerge>,
    /// Each time what the work held outside the engine was let go, once it had ended and nothing of it was under way:
    /// its worktree, and its pull request where it did not merge. Records kept before the engine let go of anything
    /// have none, and read so. What was let go since the work's latest reopen is [`Records::released`].
    #[serde(default)]
    pub releases: List<Seq>,
    /// Each time the work's item came to be followed or ceased to be, in order: the latest says which it is. Records kept
    /// before the engine kept follows have none, and read so: the item is not followed.
    #[serde(default)]
    pub follows: List<Follow>,
    /// Each time the owner cleared what was new in the work's item: everything written up to the place `upto` is read.
    /// Records kept before the engine kept clears have none, and read so.
    #[serde(default)]
    pub clears: List<Cleared>,
    /// Each time the owner marked a message of the item's conversation read or unread, in order. Records kept before the
    /// engine kept marks have none, and read so. Whether a message is read is worked out beside the records, from these and the messages' own places.
    #[serde(default)]
    pub read_marks: List<ReadMark>,
    /// Each merge request the engine sent for the work's pull request, in order, kept before the request was sent.
    /// Records kept before the engine kept them have none, and read so.
    #[serde(default)]
    pub merge_sent: List<MergeSent>,
    /// Each time the engine learned for certain whether a merge request it sent landed, in order. Records kept before
    /// the engine kept them have none, and read so.
    #[serde(default)]
    pub merge_settled: List<MergeSettled>,
    /// Each time the engine found a cell's gathering long enough: the earliest version it gathered had waited as long as
    /// the cell's file says, and the cell runs for what it gathered ([`crate::flow::Gathers`]). Records kept before cells
    /// gathered have none, and read so.
    #[serde(default)]
    pub gathered: List<Gathered>,
    #[serde(default)]
    pub call_progress: List<CallProgress>,
    /// Each time the engine gave the work a slot of its project, or took it back, in order: the latest says whether the
    /// work holds one. A work that has ended holds none, whatever the latest says. Records kept before the engine gave
    /// slots to works have none, and read so.
    #[serde(default)]
    pub slot_holds: List<SlotHold>,
    /// The verdicts on the lots the work was checked in, in order. Records kept before the engine checked lots have
    /// none, and read so.
    #[serde(default)]
    pub lot_checks: List<LotChecked>,
}

/// Records are read as their lists. No `DerefMut`: a list is changed only by the methods of [`Records`].
impl std::ops::Deref for Records {
    type Target = Lists;

    fn deref(&self) -> &Lists {
        &self.lists
    }
}

/// Records built whole from their lists, with no index kept.
impl From<Lists> for Records {
    fn from(lists: Lists) -> Records {
        Records {
            lists,
            index: KeptIndex::default(),
        }
    }
}

/// For each list of the records, the method that adds one entry at its end and the one that adds many, in order. A list
/// of places alone (`cancels`, `reopens`, `releases`) has methods of its own like any other, since the entry's type
/// could not say which list it goes to.
macro_rules! adding {
    ($($list:ident: $entry:ty => $one:ident, $many:ident;)*) => {
        impl Records {
            $(
                #[doc = concat!("Adds the entry at the end of the list `", stringify!($list), "`.")]
                pub fn $one(&mut self, entry: $entry) {
                    self.lists.$list.push(entry);
                }

                #[doc = concat!("Adds the entries, in their order, at the end of the list `", stringify!($list), "`.")]
                pub fn $many<E>(&mut self, entries: impl IntoIterator<Item = E>)
                where
                    List<$entry>: Extend<E>,
                {
                    self.lists.$list.extend(entries);
                }
            )*
        }
    };
}

adding! {
    started: Started => push_started, extend_started;
    rounds: Round => push_rounds, extend_rounds;
    returned: Returned => push_returned, extend_returned;
    halted: Halted => push_halted, extend_halted;
    done: Done => push_done, extend_done;
    held: Held => push_held, extend_held;
    finished: Finished => push_finished, extend_finished;
    abandoned: Abandoned => push_abandoned, extend_abandoned;
    put_in: PutIn => push_put_in, extend_put_in;
    hurried: Hurried => push_hurried, extend_hurried;
    written: Written => push_written, extend_written;
    questions: Questioned => push_questions, extend_questions;
    answers: Answered => push_answers, extend_answers;
    let_go: LetGo => push_let_go, extend_let_go;
    exchange_releases: ExchangeRelease => push_exchange_releases, extend_exchange_releases;
    pauses: Pause => push_pauses, extend_pauses;
    owner_wait_withdrawals: OwnerWaitWithdrawal => push_owner_wait_withdrawals, extend_owner_wait_withdrawals;
    cancels: Seq => push_cancels, extend_cancels;
    reopens: Seq => push_reopens, extend_reopens;
    outside_merges: OutsideMerge => push_outside_merges, extend_outside_merges;
    releases: Seq => push_releases, extend_releases;
    follows: Follow => push_follows, extend_follows;
    clears: Cleared => push_clears, extend_clears;
    read_marks: ReadMark => push_read_marks, extend_read_marks;
    merge_sent: MergeSent => push_merge_sent, extend_merge_sent;
    merge_settled: MergeSettled => push_merge_settled, extend_merge_settled;
    gathered: Gathered => push_gathered, extend_gathered;
    call_progress: CallProgress => push_call_progress, extend_call_progress;
    slot_holds: SlotHold => push_slot_holds, extend_slot_holds;
    lot_checks: LotChecked => push_lot_checks, extend_lot_checks;
}

impl Records {
    /// Empties the index kept of the records, so that the next reading builds it anew from them.
    pub fn forget_index(&mut self) {
        self.index = KeptIndex::default();
    }

    /// Changes the lists of the records in place, as `change` does, and then empties the index kept of them, so that
    /// the next reading builds it anew from the records as they then stand: the one way to change an entry once added.
    pub fn change_in_place<T>(&mut self, change: impl FnOnce(&mut Lists) -> T) -> T {
        let changed = change(&mut self.lists);
        self.forget_index();
        changed
    }

    /// Holds each list of the records from its first entry at or after the place on, but its last entry, which a list
    /// holds whatever it drops ([`List::hold_from`]): what lies before is not held. Whether the records were held: only
    /// records in order and found at no fault by their check are, as only those are read through their index alone;
    /// others are read through their whole lists, and stay whole. The index kept of the records and its check are
    /// brought up to them first, so that they have read every entry dropped; a position stays counted from each list's
    /// first entry, so the index stays as it is, and reads only the entries added after, which are checked alone. A
    /// reading that would reach before what is held is refused: one that builds the index anew, as a change in place or
    /// new entries out of order or at fault ask, and one that reads back to an entry dropped, such as the start of a
    /// run that finishes after, so the place is to lie before every entry still to be read back to.
    #[must_use]
    pub fn hold_from(&mut self, place: Seq) -> bool {
        // The index kept of the records and its check are brought up to every entry first, so that none they have not
        // read is dropped.
        if !self.with_index(|index, checked, _| index.orderly() && checked.result().is_ok()) {
            return false;
        }
        /// Holds the list from its first entry at or after the place, each entry's place as `at` gives it, read without
        /// counting.
        fn hold<T>(list: &mut List<T>, place: Seq, at: impl Fn(&T) -> Seq) {
            let from = list.held_from();
            let before = list.tail_from(from).partition_point(|entry| at(entry) < place);
            list.hold_from(from + before);
        }
        let l = &mut self.lists;
        hold(&mut l.started, place, |e| e.at);
        hold(&mut l.rounds, place, |e| e.at);
        hold(&mut l.returned, place, |e| e.at);
        hold(&mut l.halted, place, |e| e.at);
        hold(&mut l.done, place, |e| e.at);
        hold(&mut l.held, place, |e| e.at);
        hold(&mut l.finished, place, |e| e.at);
        hold(&mut l.abandoned, place, |e| e.at);
        hold(&mut l.put_in, place, |e| e.at);
        hold(&mut l.hurried, place, |e| e.at);
        hold(&mut l.written, place, |e| e.at);
        hold(&mut l.questions, place, |e| e.at);
        hold(&mut l.answers, place, |e| e.at);
        hold(&mut l.let_go, place, |e| e.at);
        hold(&mut l.exchange_releases, place, |e| e.at);
        hold(&mut l.pauses, place, |e| e.at);
        hold(&mut l.owner_wait_withdrawals, place, |e| e.at);
        hold(&mut l.cancels, place, |at| *at);
        hold(&mut l.reopens, place, |at| *at);
        hold(&mut l.outside_merges, place, |e| e.at);
        hold(&mut l.releases, place, |at| *at);
        hold(&mut l.follows, place, |e| e.at);
        hold(&mut l.clears, place, |e| e.at);
        hold(&mut l.read_marks, place, |e| e.at);
        hold(&mut l.merge_sent, place, |e| e.at);
        hold(&mut l.merge_settled, place, |e| e.at);
        hold(&mut l.gathered, place, |e| e.at);
        hold(&mut l.call_progress, place, |e| e.at);
        hold(&mut l.slot_holds, place, |e| e.at);
        hold(&mut l.lot_checks, place, |e| e.at);
        true
    }

    /// Whether every list of the records holds every entry it has, none held from a position on ([`Records::hold_from`]).
    pub fn holds_every_entry(&self) -> bool {
        let l = &self.lists;
        // Each list in turn, with no array gathered first, as an unoptimised build pays for every step of one.
        l.started.held_from() == 0
            && l.rounds.held_from() == 0
            && l.returned.held_from() == 0
            && l.halted.held_from() == 0
            && l.done.held_from() == 0
            && l.held.held_from() == 0
            && l.finished.held_from() == 0
            && l.abandoned.held_from() == 0
            && l.put_in.held_from() == 0
            && l.hurried.held_from() == 0
            && l.written.held_from() == 0
            && l.questions.held_from() == 0
            && l.answers.held_from() == 0
            && l.let_go.held_from() == 0
            && l.exchange_releases.held_from() == 0
            && l.pauses.held_from() == 0
            && l.owner_wait_withdrawals.held_from() == 0
            && l.cancels.held_from() == 0
            && l.reopens.held_from() == 0
            && l.outside_merges.held_from() == 0
            && l.releases.held_from() == 0
            && l.follows.held_from() == 0
            && l.clears.held_from() == 0
            && l.read_marks.held_from() == 0
            && l.merge_sent.held_from() == 0
            && l.merge_settled.held_from() == 0
            && l.gathered.held_from() == 0
            && l.call_progress.held_from() == 0
            && l.slot_holds.held_from() == 0
            && l.lot_checks.held_from() == 0
    }

    /// The index kept of the records, which a reading takes out and puts back ([`Records::with_index`]).
    pub(crate) fn kept_index(&self) -> &KeptIndex {
        &self.index
    }
}

impl Records {
    /// Whether the entry at this place wrote a version of the block: a person's or the outside's write of it, or a run
    /// that finished there writing it.
    pub fn wrote(&self, block: &BlockId, at: Seq) -> bool {
        (self.written.iter()).any(|w| &w.block == block && w.at == at)
            || (self.finished.iter()).any(|f| f.at == at && f.writes.iter().any(|w| &w.block == block))
    }

    /// The latest version of the block that the run was told of: the one it started from, or one put in to its round
    /// after it began, as `started` (the run's start) and the records say. Only what was put in before the place
    /// `before` counts where one is given. This is the one definition of what a run was told, for the walk, the engine
    /// and the page: the walk's index gives `told_of` the versions put in to the run, which it keeps apart.
    pub fn told(&self, started: &Started, block: &BlockId, before: Option<Seq>) -> Option<Seq> {
        // The versions put in to the run, as the index kept of the records finds them.
        told_of(started, self.put_in_of(started.run), block, before)
    }

    /// The number of the block's version written at this place: its place among the block's versions, counted from one
    /// in the order they were written, so that its first version is 1 and its second 2 (decision
    /// a-version-is-numbered-within-its-datum). None where no version of it was written there. The place of an entry
    /// orders what happened inside the engine; the number is what an agent or a person is told of a version, and what
    /// they name it by.
    pub fn number(&self, block: &BlockId, at: Seq) -> Option<u64> {
        // default: none is the documented answer for a place where no version was written.
        self.with_places(block, |places| places.position(at).map(|i| i as u64 + 1))
    }

    /// The number the block's next version will have: one after its latest, 1 where it has none.
    pub fn next_number(&self, block: &BlockId) -> u64 {
        self.with_places(block, |places| places.len() as u64 + 1)
    }

    /// The place the block's version of this number was written at, the other way of [`Records::number`]; none where
    /// it has no version of that number.
    pub fn place(&self, block: &BlockId, number: u64) -> Option<Seq> {
        // default: none is the documented answer for a number that no version has.
        let i = usize::try_from(number).ok()?.checked_sub(1)?;
        self.with_places(block, |places| places.get(i))
    }

    /// What `read` makes of the places the versions of a block were written at, in the order they were written, each
    /// once: each write of it by a person or from outside and each run that finished writing it. Read through the
    /// index kept of the records: of records not at fault, its versions as the index keeps them, each at a place of
    /// its own, with no copy; of records at fault, where a run may have written the block twice or two entries share a
    /// place, its versions put together, each place once. What is read is counted ([`crate::entries_read`]): of
    /// records not at fault, each version given; of records at fault, every version of the block.
    fn with_places<T>(&self, block: &BlockId, read: impl FnOnce(Places<'_>) -> T) -> T {
        self.with_index(|index, checked, _| {
            if checked.result().is_ok() {
                return read(Places::One(index.version_places(block, None)));
            }
            let mut places: Vec<Seq> = index.version_places(block, None).iter().map(|v| v.at).collect();
            crate::index::count_entries(places.len() as u64);
            places.sort();
            places.dedup();
            read(Places::Deduped(places))
        })
    }

    /// The records as they stood before this place: every entry at an earlier place, and none at it or after. Records
    /// are only added to, so these are what was recorded then, and what was decided then is decided again from them.
    pub fn before(&self, place: Seq) -> Records {
        fn kept<T: Clone>(entries: &[T], at: impl Fn(&T) -> Seq, place: Seq) -> List<T> {
            entries.iter().filter(|e| at(e) < place).cloned().collect()
        }
        Records::from(Lists {
            started: kept(&self.started, |e| e.at, place),
            rounds: kept(&self.rounds, |e| e.at, place),
            returned: kept(&self.returned, |e| e.at, place),
            halted: kept(&self.halted, |e| e.at, place),
            done: kept(&self.done, |e| e.at, place),
            held: kept(&self.held, |e| e.at, place),
            finished: kept(&self.finished, |e| e.at, place),
            abandoned: kept(&self.abandoned, |e| e.at, place),
            put_in: kept(&self.put_in, |e| e.at, place),
            hurried: kept(&self.hurried, |e| e.at, place),
            written: kept(&self.written, |e| e.at, place),
            questions: kept(&self.questions, |e| e.at, place),
            answers: kept(&self.answers, |e| e.at, place),
            let_go: kept(&self.let_go, |e| e.at, place),
            exchange_releases: kept(&self.exchange_releases, |e| e.at, place),
            pauses: kept(&self.pauses, |e| e.at, place),
            owner_wait_withdrawals: kept(&self.owner_wait_withdrawals, |e| e.at, place),
            cancels: kept(&self.cancels, |at| *at, place),
            reopens: kept(&self.reopens, |at| *at, place),
            outside_merges: kept(&self.outside_merges, |e| e.at, place),
            releases: kept(&self.releases, |at| *at, place),
            follows: kept(&self.follows, |e| e.at, place),
            clears: kept(&self.clears, |e| e.at, place),
            read_marks: kept(&self.read_marks, |e| e.at, place),
            merge_sent: kept(&self.merge_sent, |e| e.at, place),
            merge_settled: kept(&self.merge_settled, |e| e.at, place),
            gathered: kept(&self.gathered, |e| e.at, place),
            call_progress: kept(&self.call_progress, |e| e.at, place),
            slot_holds: kept(&self.slot_holds, |e| e.at, place),
            lot_checks: kept(&self.lot_checks, |e| e.at, place),
        })
    }

    /// The place of every entry of the records, in no order: each entry takes a place of its own. Read without counting,
    /// by the index, which counts what it reads by hand, and by [`Records::next_place`], which counts every entry.
    pub(crate) fn entry_places(&self) -> impl Iterator<Item = Seq> + '_ {
        (self.started.tail_from(0).iter().map(|e| e.at))
            .chain(self.rounds.tail_from(0).iter().map(|e| e.at))
            .chain(self.returned.tail_from(0).iter().map(|e| e.at))
            .chain(self.halted.tail_from(0).iter().map(|e| e.at))
            .chain(self.done.tail_from(0).iter().map(|e| e.at))
            .chain(self.held.tail_from(0).iter().map(|e| e.at))
            .chain(self.finished.tail_from(0).iter().map(|e| e.at))
            .chain(self.abandoned.tail_from(0).iter().map(|e| e.at))
            .chain(self.put_in.tail_from(0).iter().map(|e| e.at))
            .chain(self.hurried.tail_from(0).iter().map(|e| e.at))
            .chain(self.written.tail_from(0).iter().map(|e| e.at))
            .chain(self.questions.tail_from(0).iter().map(|e| e.at))
            .chain(self.answers.tail_from(0).iter().map(|e| e.at))
            .chain(self.let_go.tail_from(0).iter().map(|e| e.at))
            .chain(self.pauses.tail_from(0).iter().map(|e| e.at))
            .chain(self.follows.tail_from(0).iter().map(|e| e.at))
            .chain(self.clears.tail_from(0).iter().map(|e| e.at))
            .chain(self.read_marks.tail_from(0).iter().map(|e| e.at))
            .chain(self.merge_sent.tail_from(0).iter().map(|e| e.at))
            .chain(self.merge_settled.tail_from(0).iter().map(|e| e.at))
            .chain(self.cancels.tail_from(0).iter().copied())
            .chain(self.reopens.tail_from(0).iter().copied())
            .chain(self.outside_merges.tail_from(0).iter().map(|e| e.at))
            .chain(self.releases.tail_from(0).iter().copied())
            .chain(self.gathered.tail_from(0).iter().map(|e| e.at))
            .chain(self.call_progress.tail_from(0).iter().map(|e| e.at))
            .chain(self.owner_wait_withdrawals.tail_from(0).iter().map(|e| e.at))
            .chain(self.slot_holds.tail_from(0).iter().map(|e| e.at))
            .chain(self.exchange_releases.tail_from(0).iter().map(|e| e.at))
            .chain(self.lot_checks.tail_from(0).iter().map(|e| e.at))
    }

    /// The place the next entry would take: one after the latest of every entry's, every entry counted as read.
    pub fn next_place(&self) -> Seq {
        let (read, latest) =
            (self.entry_places()).fold((0u64, None), |(read, latest), at| (read + 1, latest.max(Some(at))));
        crate::index::count_entries(read);
        // default: records with no entry give place 0, which is the first place.
        Seq(latest.map_or(0, |at| at.0 + 1))
    }

    /// The follow entry that stands: the latest, which says whether the item is followed.
    pub fn follow(&self) -> Option<&Follow> {
        // The engine adds each follow at the next place, so the latest is the last.
        self.follows.last()
    }

    /// Whether the work's item is followed: its latest follow entry says it is.
    pub fn followed(&self) -> bool {
        self.follow().is_some_and(|f| f.followed)
    }

    /// The place after which what was written is new to the owner: the later of the latest clear and where the follow
    /// that stands begins (its baseline). None where nothing is read: what a follow began with no baseline and no clear
    /// since leave new is everything.
    pub fn baseline(&self) -> Option<Seq> {
        // The engine keeps a clear only where it reaches past every one before it, so that the last reaches furthest of
        // those it kept; the clears of everything, which it writes no more, the index kept of the records keeps apart.
        let cleared = self.clears.last().map(|c| c.upto).max(self.cleared_through());
        let followed = self.follow().and_then(|f| f.baseline);
        cleared.max(followed)
    }

    /// Whether the entry at this place is new to the owner: it stands after what they have read.
    pub fn is_after_baseline(&self, place: Seq) -> bool {
        self.baseline().is_none_or(|baseline| place > baseline)
    }

    /// The cancel that stands: the latest cancel, where no reopen came after it. Read through the index kept of the
    /// records, of the last cancel and the last reopen of records in the order of their places, and of every one of
    /// others.
    pub fn cancelled(&self) -> Option<Seq> {
        self.with_index(|index, _, _| Indexed::new(self, index).cancelled())
    }

    /// The merge outside the engine that stands, if the work's item was ended by one: the latest, read as
    /// [`Records::cancelled`] reads the cancels.
    pub fn merged_outside(&self) -> Option<&OutsideMerge> {
        match self.orderly() {
            true => self.outside_merges.last(),
            false => merged_outside_of(self),
        }
    }

    /// Where the engine learned for certain that a merge request it sent for the work landed on main: the first such
    /// answer, which the index kept of the records keeps. A pull request merges once, so no other request lands after
    /// it.
    pub fn merge_landed(&self) -> Option<Seq> {
        self.with_index(|index, _, _| Indexed::new(self, index).merge_landed())
    }

    /// Where a person stopped the work from outside, so that nothing of it goes on: the cancel that stands, or the
    /// merge outside the engine that ended its item, whichever is the latest.
    pub fn stopped(&self) -> Option<Seq> {
        let outside = self.merged_outside().map(|e| e.at);
        self.cancelled().max(outside)
    }

    /// When what the work held outside was let go, where it was since the work's latest reopen: a reopened work holds
    /// its place again once it is let on, and lets it go again when it ends again. Read as [`Records::cancelled`] reads
    /// the cancels: the last release and the last reopen.
    pub fn released(&self) -> Option<Seq> {
        self.with_index(|index, _, _| Indexed::new(self, index).released())
    }
}

/// The cancel that stands among every cancel and reopen of the records ([`Records::cancelled`]): what records not in
/// the order of their places are read by.
pub(crate) fn cancelled_of(records: &Records) -> Option<Seq> {
    let cancel = records.cancels.iter().max().copied()?;
    let reopened = records.reopens.iter().any(|at| *at > cancel);
    (!reopened).then_some(cancel)
}

/// The merge outside the engine that stands, among every one of the records ([`Records::merged_outside`]).
pub(crate) fn merged_outside_of(records: &Records) -> Option<&OutsideMerge> {
    records.outside_merges.iter().max_by_key(|e| e.at)
}

/// The first answer that a merge request landed, among every answer of the records ([`Records::merge_landed`]).
pub(crate) fn merge_landed_of(records: &Records) -> Option<Seq> {
    records.merge_settled.iter().filter(|s| s.landed).map(|s| s.at).min()
}

/// When what the work held outside was let go, since its latest reopen, among every release and reopen of the records
/// ([`Records::released`]).
pub(crate) fn released_of(records: &Records) -> Option<Seq> {
    let reopened = records.reopens.iter().max().copied();
    let release = records.releases.iter().max().copied()?;
    reopened.is_none_or(|reopened| release > reopened).then_some(release)
}

/// A run began.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Started {
    pub run: RunId,
    pub cell: CellId,
    pub at: Seq,
    /// Why the run was started, as the decision gave it.
    pub because: Vec<Cause>,
    /// The version the run started from, of each block that runs its cell or that it may write; `None` where there was
    /// none. Of a block that runs the cell, it is the version the round was told of as it began: the latest, or, of a
    /// block the cell takes as a queue, the last of the earliest new versions its bound lets a run be told of.
    pub basis: BTreeMap<BlockId, Option<Seq>>,
}

/// A round of a run began.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Round {
    pub run: RunId,
    pub at: Seq,
}

/// The round of the run that was under way ended.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Returned {
    pub run: RunId,
    pub at: Seq,
    /// The line the history of the run's cell gave, as the round ended, for how many of its runs in a row may each ask
    /// for calls and deal with nothing; none where the history gave none, and the flow's limit of calls stands. The
    /// walk reads it from the cell's latest run, so that what it decides is read again the same from the records alone
    /// (principle `the-past-as-it-ran`). Records kept before the engine kept it have none, and read so.
    #[serde(default)]
    pub calls_line: Option<CallsLine>,
    /// How the round ended ([`Ending`]). Records kept before the engine kept it read every round as come back.
    #[serde(default)]
    pub ended: Ending,
    /// What a round that failed is told apart as, kept beside what came back so that a query reads it without the
    /// failure's words. None for a round that came back, and for one kept before the engine kept it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub failed: Option<FailedAs>,
}

/// How a round failed: the kind of its cause, what kept the host from running it where that is the kind, and, where the
/// engine stopped it at the time limit of its cell, that limit in milliseconds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FailedAs {
    pub failure: Failure,
    pub obstacle: Option<Obstacle>,
    pub stopped_after_ms: Option<u64>,
}

/// How a round ended, as the records keep it beside where it came back. The walk read it to abandon a run whose rounds
/// the run guard stopped; the guard was removed, and nothing decides by it now.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Ending {
    /// It came back with a return.
    #[default]
    CameBack,
    /// It failed, otherwise than by the run guard.
    Failed,
    /// The run guard stopped it: only records from before the guard was removed hold it.
    Guarded,
}

impl Ending {
    /// The name the store keeps it by.
    pub fn as_str(self) -> &'static str {
        match self {
            Ending::CameBack => "came_back",
            Ending::Failed => "failed",
            Ending::Guarded => "guarded",
        }
    }

    /// The ending of this name; none where the name is no ending's.
    pub fn named(name: &str) -> Option<Ending> {
        [Ending::CameBack, Ending::Failed, Ending::Guarded]
            .into_iter()
            .find(|ending| ending.as_str() == name)
    }
}

/// How many of a cell's runs in a row may each ask for calls and deal with nothing, as the history of the cell, or of
/// the flow where the cell's own is too short, gives it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CallsLine {
    /// The most such runs in a row that the history holds as usual: the whole number the line reaches, at least one.
    /// A row as long as that is let end; the entering of the cell for the results of the call of the run past it waits
    /// for the owner.
    pub allowed: u32,
    /// How many runs in a row of this kind the history that gave it has, each the length of one such row.
    pub samples: u32,
    /// Whether the history is the flow's, every cell's, and not the cell's own.
    pub whole_flow: bool,
}

/// A halt of a run, which the run rests at until it has its result: a call of a tool its return asked for, made as the
/// return was taken and before the run finished, whose result the cell is given when it is entered again; or one the
/// engine makes for a run at rest, which goes on once it has the result, as a wait before a round is tried again or the
/// owner's word at a limit. Runs kept before a return that asks ended its run made the calls they asked for between
/// their rounds, and rested at them.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Halted {
    pub halt: HaltId,
    pub run: RunId,
    /// The person who gives the result; `None` when the engine makes the call itself, as it does a tool.
    pub on: Option<Who>,
    pub at: Seq,
}

/// What kept the host from carrying out a call for now, though it will let the call be carried out once it has passed:
/// GitHub's limit on its requests, a fault of GitHub's own, no machine of the project's CI taking the run asked for, or
/// a fault of the network.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Obstacle {
    Limit,
    Fault,
    NoRunner,
    Network,
}

/// When the host said a call may be asked for again, as it said it: in this many seconds, or at this time in seconds
/// since 1970.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Retry {
    In(u64),
    At(u64),
}

/// What keeps the host from carrying out what it was asked for now, and when it may be asked again where it says: the
/// host's refusal of a call or of an act's round that passes by itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Hindrance {
    pub obstacle: Obstacle,
    pub retry: Option<Retry>,
}

/// A call of a tool was held: the host could not carry it out for now, for this reason, and the engine made the halt
/// `wait`, which has its result once the time has come. The call is asked for again once it has.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Held {
    pub halt: HaltId,
    /// The engine's wait the call is held until.
    pub wait: HaltId,
    pub at: Seq,
    pub obstacle: Obstacle,
}

/// A wait delivered to the architect that the engine verified: the work that waited and the reference its entry gave,
/// which names the wait's occurrence (the place of its question or pause, the call of its limit, the cell's count), so
/// that a wait is counted once.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct WaitDisposition {
    pub work: u64,
    pub reference: String,
}

/// Evidence kept beside a tool-only finish or a tool result.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CallProgress {
    pub at: Seq,
    pub evidence: CallEvidence,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum CallEvidence {
    /// This finish counts once all its calls have results.
    Track {
        run: RunId,
        block: BlockId,
        from: Option<Seq>,
        through: Seq,
    },
    /// Verified dispositions kept with the result that reports them.
    Disposed { halt: HaltId, waits: Vec<WaitDisposition> },
    /// The run asked, as its return was taken, for these calls, each of a tool whose request new to its cell's row of
    /// calls is progress, and none of them as one that cell's earlier runs in that row asked: the run is not one that
    /// only asked for calls. Judged once, as the return is taken, and read so, never worked out again by the flow of
    /// a later day (principle the-past-as-it-ran).
    NewRequests { run: RunId, halts: Vec<HaltId> },
    /// The run, of a cell that may change the work, asked for calls and dealt with nothing as its round ended with the
    /// work's branch at the git tree `tree`. `new` says that the earlier runs of the cell's row of calls that kept a
    /// tree kept none equal to it: the branch moved to content the row has not had, and the run is not one that only
    /// asked for calls. Judged once, as the return is taken, and read so, as [`CallEvidence::NewRequests`] is.
    BranchTree { run: RunId, tree: String, new: bool },
}

/// A halt has its result.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Done {
    pub halt: HaltId,
    pub at: Seq,
}

/// A run handed in its return, which passed everything the flow requires. A run writes its blocks here and nowhere
/// else: nothing of a run that has not finished is a version of anything.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Finished {
    pub run: RunId,
    pub at: Seq,
    /// The blocks the run wrote. Each is a version of its block, named by this entry's place.
    pub writes: Vec<Write>,
    /// The blocks its return says it has dealt with, by name, in the order it named them, each once: each is a block of
    /// the run's `basis` or one [put in](PutIn) to it. Of each, what the run consumes is the latest version it was told
    /// of: the one it began from, or one put in to it later (design document `data-and-context`, 9). A return that
    /// dealt with nothing names none. None where the return did not say, as no return of the earlier form does and no
    /// record kept before returns said it holds: such a run dealt with every block of its `basis`. That is read from
    /// the run's own record, never from what the flow says runs its cell now, so that a run reads the same after the
    /// flow changes.
    #[serde(default)]
    pub dealt_with: Option<Vec<BlockId>>,
    /// A block a source outside the work writes, which runs the run's cell, a new version of which what the run wrote
    /// waits for: until one comes, the work waits for that source where it waits for what the cell writes. None where
    /// what the run wrote waits for nothing, as of every run but the engine's own act that says so.
    #[serde(default)]
    pub waits_for: Option<BlockId>,
    /// The questions the cell waits for by name once the run has finished, as the engine judged them from its return
    /// ([`crate::standing_waits`]): those it named, or those that stood before it where it left them out and was entered
    /// while its cell waited, of either only those with no answer then. The empty list where the return ended the wait or
    /// every question it named had its answer; none where it named none and none stood.
    #[serde(default)]
    pub waits_for_questions: Option<Vec<String>>,
}

/// A block a run wrote as it finished.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Write {
    pub block: BlockId,
    /// Whether the run hands the version in as changing nothing in meaning, compared with the version its round was
    /// last told of: the one the run started from, or one put in to it. Where it does, the version keeps that
    /// version's meaning. Not read for a block with a value: a choice changes its meaning when its value does.
    pub meaning_unchanged: bool,
    /// The block's value, where a condition reads it: a choice such as yes or no.
    pub value: Option<String>,
    /// Whether the version holds nothing: it has no value, and the content kept of it is empty, or only
    /// whitespace. A test of content reads it.
    #[serde(default)]
    pub empty: bool,
}

/// A run was abandoned.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Abandoned {
    pub run: RunId,
    pub at: Seq,
    /// Whether the walk abandoned it because the run guard stopped its round twice in a row, which the run's page says:
    /// only records from before the guard was removed say so.
    #[serde(default)]
    pub guarded: bool,
    /// Why an act's result was discarded, in the words of the flow in effect when the run was abandoned.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub why: Option<String>,
}

/// A version of a block was put into the round of the run that was under way, after the round began, so that the
/// round was told of it: what the owner says reaches a round so (design document `data-and-context`, 41). The version
/// was written before it was put in, and the round was under way then. A version the round was never told of stays
/// new to its cell, however the round ends.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PutIn {
    pub run: RunId,
    pub block: BlockId,
    /// The version put into the round, named by the place of the entry that wrote it.
    pub version: Seq,
    pub at: Seq,
    /// The carrier confirmed that this round adopted this version as the base of its check.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub adopted_main: bool,
}

/// The engine began to tell the round of the run, which was under way, to hand in what it has now, for this version of a
/// block the owner wrote: the owner turned to a cell before the run's, which is to run first (design document
/// `data-and-context`, 35). It tells a round once for a version.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Hurried {
    pub run: RunId,
    pub block: BlockId,
    /// The version of the block the owner wrote, named by the place of the entry that wrote it.
    pub version: Seq,
    pub at: Seq,
}

/// A person, or something outside the work, wrote a block.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Written {
    pub block: BlockId,
    pub by: Outsider,
    /// Whether what the outside wrote changes the block's meaning: a changed specification of a cell does when the
    /// owner says so. Not read for a person's prose, which always changes the meaning, nor for a block with a value:
    /// a choice changes its meaning when its value does, so a person confirming what was recommended changes none.
    pub matters: bool,
    /// The block's value, where a condition reads it.
    pub value: Option<String>,
    /// Whether the version holds nothing: it has no value, and the content kept of it is empty, or only whitespace. A test
    /// of content reads it.
    #[serde(default)]
    pub empty: bool,
    /// The cell what was written is said to, where it is said to one: of the owner's entry of the record of what is
    /// said, the cell the words were given to. Records kept before an entry held its cell have none, and read so.
    #[serde(default)]
    pub said_to: Option<CellId>,
    /// For a watched input of agent messages, the roles on the referenced item message.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exchange: Option<Exchange>,
    pub at: Seq,
}

/// A version of a question put to the owner, named by the place of this entry: what the walk reads of it. What it asks
/// and its options are kept with what came back from the round that brought it, or, of one the engine asked as a run
/// finished, with the work beside the records. A question has a name no other question of the work has, and belongs to
/// the cell of its latest version: one cell's alone where an agent asks it; where the engine does, the cell the flow
/// names for what the engine asks, else the cell of the round at whose end it found what it asks, and, of the question
/// a test of an answer names, the cell the test names. A version that withdraws it leaves it standing no more.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Questioned {
    pub name: String,
    /// The cell it belongs to: the cell of the run whose return asked it; of one the engine asked, the cell it was
    /// asked in, as the type says.
    pub cell: CellId,
    /// The run whose return brought it, or as whose round ended or as which finished the engine asked it.
    pub run: RunId,
    /// The engine itself asked it, and not the run's agent: from what it found of the work as the run's round ended,
    /// or, as the run finished having written a block a test of an answer reads, the question the test names.
    pub engine: bool,
    /// The cell waits for the answer: the work goes past the cell to no later one until this version is answered.
    pub waits: bool,
    /// This version withdraws the question.
    pub withdrawn: bool,
    pub at: Seq,
}

/// The answer to a version of a question: the option taken, counted from one, and why, where whoever answered said.
/// The last answer to a question's latest version is its answer; one to an earlier version answers it no more.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Answered {
    pub question: String,
    /// The version answered, named by the place of the entry that wrote it.
    pub version: Seq,
    pub option: u64,
    pub why: Option<String>,
    pub at: Seq,
}

/// Who writes a block without running a cell.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Outsider {
    Person,
    Outside,
}

/// A person who can give what a work waits for: the owner, at a limit a cell reached.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Who {
    Owner,
}

/// A particular direction of agent messages within this work. The recipient is
/// a line and the sender can be a line or the project's architect.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Exchange {
    pub sender: String,
    pub recipient: String,
}

/// The first message that began no run of its own at one occurrence of the exchange limit.
/// The work supplies the scope of the version, even after a change of cell.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct ExchangeWait {
    pub pair: Exchange,
    pub version: Seq,
}

/// Permission to continue just this exchange, granted at this place.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExchangeRelease {
    pub wait: ExchangeWait,
    pub at: Seq,
}

/// The owner let the cell go on after it reached its limit.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LetGo {
    pub cell: CellId,
    pub at: Seq,
}

/// The engine found the cell's gathering long enough: the earliest version it gathered, before this place, had waited
/// as long as the cell's file says. What the cell gathered before this place runs it ([`crate::flow::Gathers`]).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Gathered {
    pub cell: CellId,
    pub at: Seq,
}

/// Why the work's item came to be followed, or ceased to be. Data only: the page says it in words.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum FollowCause {
    /// It was added with the follow option, which the command line sets.
    Added,
    /// Someone asked for it, and said why where they gave a reason; every unfollow.
    Asked { why: Option<String> },
    /// It was followed as the store was brought up to date, for a reply the owner had not read.
    Upgraded,
    /// The owner said something in the item's talk, a message to a line among them.
    Talked,
    /// The owner said something to one of the work's cells, in its own words, before a line took the owner's messages:
    /// read only of the records kept then.
    Said,
}

/// The work's item came to be followed, or ceased to be.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Follow {
    pub at: Seq,
    pub followed: bool,
    pub cause: FollowCause,
    /// The place after which what is written is new to the owner while this entry stands, if no clear is later: none
    /// where nothing is read, as of an item added with the follow option, whose whole text is new.
    pub baseline: Option<Seq>,
}

/// The work's item was ended as merged by a pull request outside the engine: the pull request's number on the host, and
/// why where whoever ended it said.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct OutsideMerge {
    pub at: Seq,
    pub pull: u64,
    pub why: Option<String>,
}

/// A merge request the engine sent for the work's pull request, kept before the request was sent: the pull request's
/// number on the host and the commit the check judged, which the request asks to merge. What came of it is in
/// [`MergeSettled`], once the engine knows for certain.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MergeSent {
    /// The place of the entry in the order of what happened to the work.
    pub at: Seq,
    pub pull: u64,
    /// The commit the check judged, whole.
    pub checked: String,
}

/// The engine learned for certain whether the merge request kept at `sent` landed: the host answered that it merged or
/// refused it, or a later read of the pull request found it merged, or not merged.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MergeSettled {
    /// The place of the entry in the order of what happened to the work.
    pub at: Seq,
    /// The place of the merge request it answers.
    pub sent: Seq,
    pub landed: bool,
}

/// What the owner's clear reached.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Reach {
    /// Everything written up to the place: the sections of the item's card and the conversation alike. Every clear kept
    /// before the engine told the two apart reads so, and the engine writes no other one now.
    #[default]
    Everything,
    /// The sections of the item's card alone: the conversation is read message by message ([`ReadMark`]).
    Sections,
}

/// The owner cleared what was new in the work's item: all that was written up to this place is read, of what `reach` says.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Cleared {
    pub at: Seq,
    pub upto: Seq,
    #[serde(default)]
    pub reach: Reach,
}

/// A message of the item's conversation: a cell's reply to the owner's words, by its words block and the place of the
/// entry that wrote it, or a message the architect said in the item's talk, by its number in the talk.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Heard {
    Reply { block: BlockId, at: Seq },
    Talk { n: u64 },
}

/// What the records hold that bears on whether the owner has read a message of the item's conversation, but the follow
/// that stands and the talk, which the work holds: read through the index kept of the records ([`Records::bearing_on`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Bearing {
    /// The place of the latest clear of everything that reads the message's place.
    pub cleared: Option<Seq>,
    /// Of a reply, the place of the latest version of its block that a person or the outside wrote with something in
    /// it: the owner's latest words to the cell. None of a message of the talk.
    pub spoken: Option<Seq>,
    /// The owner's latest mark on the message: its place, and whether it says the message is read.
    pub mark: Option<(Seq, bool)>,
}

/// The owner marked a message of the item's conversation read or unread, as of this place.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReadMark {
    pub at: Seq,
    pub of: Heard,
    pub read: bool,
}

/// The work was paused, or let on again.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pause {
    pub paused: bool,
    pub at: Seq,
    /// Who paused the work, or let it on. Records kept before the engine paused works itself hold only the owner's
    /// pauses, and read so.
    #[serde(default)]
    pub by: Pauser,
    /// Why the work was paused, where whoever paused it said: the engine always says, the owner where they will. None
    /// for a letting on.
    #[serde(default)]
    pub why: Option<String>,
    /// The items, by their numbers, that the pause waits for: the owner's pause says them where it is made for the
    /// items' merging or cancelling, and the work waits no more once each has ended. None for the engine's pause and
    /// for a letting on.
    #[serde(default)]
    pub waits_for: Vec<u64>,
    /// The batch this pause was written in, where it was one of the pauses of a press of Pause all, or of the engine's
    /// pause of the works going on as it starts: the number of the batch, one for each press. None for a pause of one
    /// work, and for a letting on.
    #[serde(default)]
    pub batch: Option<u64>,
    /// Whether the person who made this pause asked for the owner's decision in `why`: a wait on the owner, kept as
    /// what happened, which holds nothing back since a work is held back by its item's hold instead. Always false for
    /// an engine pause or a release.
    #[serde(default)]
    pub waits_on_owner: bool,
}

impl Pause {
    /// Whether this entry bears on whether the work is paused now: a letting on, or the engine's own pause of the work
    /// alone, as after a round that failed. A person's pause, and a pause written in a batch for every work going on,
    /// were made before a work was held back by its item's hold and the running scope instead; they stay as what
    /// happened, which the time bar draws, and hold nothing back (decision `only-the-engines-pause-holds-a-work`).
    pub fn counts(&self) -> bool {
        !self.paused || (self.by == Pauser::Engine && self.batch.is_none())
    }
}

/// The engine gave the work a slot of its project, or took it back: a work that has begun holds its slot while it waits
/// for a review, a check, the owner's answer or the owner's let-on after a fault, and gives it back only as its item is
/// put on hold, leaves the running scope, or comes to wait for an item it depends on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SlotHold {
    pub at: Seq,
    pub holds: bool,
}

/// A wait on the owner's pause that was withdrawn, or replaced by a question in the item's talk, without lifting the
/// pause: kept as what happened, which bears on nothing since such a pause holds nothing back.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct OwnerWaitWithdrawal {
    pub at: Seq,
    pub pause: Seq,
    /// The message of the question that took over the wait, where one did.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub item_question: Option<u64>,
}

/// Who pauses a work: a person, or the engine itself, as when a round failed or the work spent more than it may. Which
/// person, the owner, a session or the architect of a project, is kept beside the pause (`work::Work::acted_for`). Only
/// a person lets a work on again. A pause kept before who paused was kept says `Owner`, which is read as the same: a
/// person.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Pauser {
    #[default]
    #[serde(alias = "Owner")]
    Person,
    Engine,
}

/// Why a cell runs.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Cause {
    /// It had no record: a cell ran once before anything else ran it, as runs started before the walk chose by what is
    /// new say. The walk no longer gives it: a cell runs only for what is new to it.
    NoRecord,
    /// A block that runs the cell is new to it: it has a version, changing its meaning, later than the one the cell
    /// consumed, that the cell did not write itself (design document `data-and-context`, 6). `was` is the version the
    /// cell consumed, `None` where it consumed none; the run starts from the version its `basis` says: the latest, or,
    /// of a block the cell takes as a queue, the last of the earliest new ones its bound lets it be told of. `behind`
    /// says every such new version was written by a cell after this one: a judging cell's opinion on what it wrote, for
    /// one.
    /// `worked` is the version the cell last worked from as the run began: the latest of the one it consumed, one a run
    /// of it wrote and one the owner ruled on, which a message and the page name alike (design document
    /// `data-and-context`, 10). `was` stays the consumed version, the one the walk reads back. A cause recorded before
    /// `worked` was recorded has none, and is read as the version it names in `was`.
    Changed {
        block: BlockId,
        was: Option<Seq>,
        #[serde(default)]
        worked: Option<Seq>,
        behind: bool,
    },
    /// The halts the cell's earlier runs rested at, as their returns were taken, all have their results, which no
    /// run of the cell was given yet (design document `data-and-context`, 28). The run is given them. A cause kept
    /// before a halt was named keeps them under the key `calls`, and is read as it was kept.
    Results {
        #[serde(alias = "calls")]
        halts: Vec<HaltId>,
    },
}

impl Cause {
    /// Whether the cause is no way round: a first run, or a version that a person, the outside or a cell before this
    /// one wrote.
    pub fn forward(&self) -> bool {
        match self {
            Cause::NoRecord => true,
            Cause::Changed { behind, .. } => !behind,
            Cause::Results { .. } => false,
        }
    }
}

/// What is wrong with records that cannot be those of a work.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RecordFault {
    /// Two runs started with this name.
    RunTwice(RunId),
    /// An entry names a run that never started.
    UnknownRun(RunId),
    /// A result names a halt that was never made.
    UnknownHalt(HaltId),
    /// The run finished twice.
    FinishedTwice(RunId),
    /// The run wrote one block twice as it finished.
    WroteTwice(RunId),
    /// The halt has two results.
    DoneTwice(HaltId),
    /// The run both finished and was abandoned.
    FinishedAndAbandoned(RunId),
    /// More rounds of the run ended than began.
    ReturnedWithoutRound(RunId),
    /// Two entries share this place.
    PlaceTwice(Seq),
    /// What was put in at this place is no version of its block.
    PutInNoVersion(Seq),
    /// What was put in at this place is a version written at that place or after it.
    PutInBeforeWritten(Seq),
    /// What was put in at this place was put into a run that had no round under way then.
    PutInNoRound(Seq),
    /// The run's return names, as dealt with, a block that is neither in its `basis` nor was put in to it.
    DealtWithUnknown(RunId),
    /// The run's return names one block twice as dealt with.
    DealtWithTwice(RunId),
    /// The halt was made after its run had finished or was abandoned: a run makes its halts before it ends, but for the
    /// engine's wait for a call of the run that was held, which is made when the call is held.
    HaltedAfterEnd(HaltId),
    /// The answer at this place names no version of its question, asking it, written before it.
    AnswerNoVersion(Seq),
    /// The work was reopened at this place with no cancel since it was last reopened: only a cancelled item is
    /// reopened.
    ReopenedNotCancelled(Seq),
    /// The run's `basis` names a version written at or after its start.
    BasisAfterStart(RunId),
    /// A round, the finish or an abandonment of the run is before its start.
    BeforeStart(RunId),
    /// A return of the run is before the round it ends.
    ReturnedBeforeRound(RunId),
}

/// What a run was told of the block ([`Records::told`]), given its start and the versions put in to it.
pub(crate) fn told_of<'a>(
    started: &Started,
    put_in: impl IntoIterator<Item = &'a PutIn>,
    block: &BlockId,
    before: Option<Seq>,
) -> Option<Seq> {
    let began = started.basis.get(block).copied().flatten();
    let put_in = (put_in.into_iter())
        .filter(|p| &p.block == block && before.is_none_or(|place| p.at < place))
        .map(|p| p.version);
    began.into_iter().chain(put_in).max()
}

/// The places the versions of a block were written at, in the order they were written, each once ([`Records::number`]):
/// of records not at fault, its versions as the index kept of the records holds them; of records at fault, they put
/// together. In the first, each version given is counted as read ([`crate::entries_read`]); the second's were counted as
/// they were put together.
enum Places<'a> {
    One(crate::shared::Part<'a, crate::index::VersionAt>),
    Deduped(Vec<Seq>),
}

impl Places<'_> {
    /// How many there are, which reads none of them.
    fn len(&self) -> usize {
        match self {
            Places::One(versions) => versions.len(),
            Places::Deduped(places) => places.len(),
        }
    }

    /// The one at this position.
    fn get(&self, i: usize) -> Option<Seq> {
        match self {
            Places::One(versions) => {
                let found = versions.get(i).map(|v| v.at);
                crate::index::count_entries(u64::from(found.is_some()));
                found
            }
            Places::Deduped(places) => places.get(i).copied(),
        }
    }

    /// The position of this place among them, where it is one.
    fn position(&self, at: Seq) -> Option<usize> {
        let found = match self {
            Places::One(versions) => {
                let found = versions.binary_search_by_key(&at, |v| v.at);
                crate::index::count_entries(u64::from(found.is_ok()));
                found
            }
            Places::Deduped(places) => places.binary_search(&at),
        };
        // default: a place no version was written at has no position, which is the answer the caller asks for.
        found.ok()
    }
}
